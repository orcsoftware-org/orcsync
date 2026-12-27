use super::PeerTargetServer;
use crate::domain::{CoreError, DeviceId, ErrorCode};
use crate::identity::{
    compute_sas_code, validate_pairing_display_name, DeviceIdentity, PendingPairingMode,
    PendingPairingRequest, PendingPairingStatus, PENDING_PAIRING_TTL_SECS,
};
use crate::management::CoreEventPayload;
use crate::protocol::{
    read_frame_bounded_with_timeout, write_frame_with_timeout, PeerRequest, PeerResponse,
    MAX_PAIRING_FRAME_BYTES,
};
use chrono::Utc;
use std::net::SocketAddr;
use std::time::Duration;
use tokio::net::TcpStream;

const UNTRUSTED_PAIRING_DEADLINE: Duration = Duration::from_secs(10);
const UNTRUSTED_PAIRING_WRITE_TIMEOUT: Duration = Duration::from_secs(5);

impl PeerTargetServer {
    async fn validate_inbound_pairing_identity(
        &self,
        local_device_id: &DeviceId,
        peer_device_id: &DeviceId,
        peer_fp: &str,
        raw_display_name: &str,
    ) -> Result<String, CoreError> {
        let clean_name = validate_pairing_display_name(raw_display_name)?;
        if peer_device_id == local_device_id {
            return Err(CoreError::new(
                ErrorCode::Unauthorized,
                "Incoming pairing request claimed this device's own ID",
            ));
        }
        if let Some(existing) = self.store.get_trusted_peer(peer_device_id).await? {
            if !existing.revoked
                && !existing
                    .cert_fingerprint_blake3
                    .eq_ignore_ascii_case(peer_fp)
            {
                return Err(CoreError::new(
                    ErrorCode::Unauthorized,
                    "A trusted device with this ID already exists using a different security key. Remove the existing device first before pairing again.",
                ));
            }
        }
        Ok(clean_name)
    }

    pub(super) async fn handle_untrusted_pairing_connection(
        &self,
        mut stream: tokio_rustls::server::TlsStream<TcpStream>,
        remote_tcp_addr: SocketAddr,
        local_identity: &DeviceIdentity,
        peer_fp: String,
        peer_cert_pem: String,
    ) -> Result<(), CoreError> {
        // Bound concurrent untrusted pairing sockets so pairing floods cannot starve trusted peers (ADR-0010 D3).
        let Ok(_pairing_permit) = self.untrusted_pairing_semaphore.clone().try_acquire_owned()
        else {
            return Ok(());
        };

        let Some(ref pairing_mgr) = self.pairing_sessions else {
            let _ = write_frame_with_timeout(
                &mut stream,
                &PeerResponse::Error {
                    error: CoreError::new(ErrorCode::Unauthorized, "Untrusted peer certificate"),
                },
                UNTRUSTED_PAIRING_WRITE_TIMEOUT,
            )
            .await;
            return Ok(());
        };

        let host_device_id = self.local_device_id().await;
        let host_fp = local_identity.metadata.cert_fingerprint_blake3.clone();
        let host_name = self
            .identity_mgr
            .ensure_identity(None, &local_identity.metadata.display_name)
            .await
            .map(|id| id.metadata.display_name)
            .unwrap_or_else(|_| local_identity.metadata.display_name.clone());

        // Strictly isolated pairing-only single-request handler with bounded frame size and deadline (ADR-0010 D2/D3).
        let req = match read_frame_bounded_with_timeout::<_, PeerRequest>(
            &mut stream,
            MAX_PAIRING_FRAME_BYTES,
            UNTRUSTED_PAIRING_DEADLINE,
        )
        .await
        {
            Ok(Some(req)) => req,
            Ok(None) | Err(_) => return Ok(()),
        };

        match req {
            PeerRequest::PairV2Submit {
                device_id,
                display_name,
                proof_hex,
                sender_peer_port,
            } => {
                if !self.check_untrusted_pairing_rate_limit(remote_tcp_addr.ip()) {
                    let _ = write_frame_with_timeout(
                        &mut stream,
                        &PeerResponse::Error {
                            error: CoreError::new(
                                ErrorCode::Unauthorized,
                                "Too many pairing attempts from this address; please wait a moment",
                            ),
                        },
                        UNTRUSTED_PAIRING_WRITE_TIMEOUT,
                    )
                    .await;
                    return Ok(());
                }
                let clean_name = match self
                    .validate_inbound_pairing_identity(
                        &host_device_id,
                        &device_id,
                        &peer_fp,
                        &display_name,
                    )
                    .await
                {
                    Ok(n) => n,
                    Err(error) => {
                        let _ = write_frame_with_timeout(
                            &mut stream,
                            &PeerResponse::Error { error },
                            UNTRUSTED_PAIRING_WRITE_TIMEOUT,
                        )
                        .await;
                        return Ok(());
                    }
                };
                if let Err(error) =
                    pairing_mgr.consume_and_verify_qr_token(&host_fp, &peer_fp, &proof_hex)
                {
                    let _ = write_frame_with_timeout(
                        &mut stream,
                        &PeerResponse::Error { error },
                        UNTRUSTED_PAIRING_WRITE_TIMEOUT,
                    )
                    .await;
                    return Ok(());
                }
                let sas_code = compute_sas_code(&host_fp, &peer_fp);
                let req_id = format!("pair_{}", uuid::Uuid::new_v4().simple());
                let now = Utc::now();
                let peer_ep = sender_peer_port
                    .filter(|p| *p > 0)
                    .map(|p| format!("{}:{p}", remote_tcp_addr.ip()));
                let pending = PendingPairingRequest {
                    request_id: req_id.clone(),
                    mode: PendingPairingMode::QrToken,
                    peer_device_id: device_id,
                    peer_display_name: clean_name,
                    peer_cert_pem: peer_cert_pem.clone(),
                    peer_cert_fingerprint_blake3: peer_fp.clone(),
                    peer_endpoint_addr: peer_ep,
                    sas_code: sas_code.clone(),
                    status: PendingPairingStatus::Pending,
                    created_at: now,
                    expires_at: now + chrono::Duration::seconds(PENDING_PAIRING_TTL_SECS),
                };
                if let Err(error) = pairing_mgr.register_pending_request(pending) {
                    let _ = write_frame_with_timeout(
                        &mut stream,
                        &PeerResponse::Error { error },
                        UNTRUSTED_PAIRING_WRITE_TIMEOUT,
                    )
                    .await;
                    return Ok(());
                }
                self.emit_event(
                    "trust",
                    "pairing_request_received",
                    CoreEventPayload::PairingRequestsChanged {
                        pending_count: pairing_mgr.list_pending_requests().len(),
                    },
                );
                let _ = write_frame_with_timeout(
                    &mut stream,
                    &PeerResponse::PairV2Pending {
                        request_id: req_id,
                        sas_code,
                        host_device_id,
                        host_display_name: host_name,
                    },
                    UNTRUSTED_PAIRING_WRITE_TIMEOUT,
                )
                .await;
            }
            PeerRequest::PairV2SasHello {
                device_id,
                display_name,
                sender_peer_port,
            } => {
                if !self.check_untrusted_pairing_rate_limit(remote_tcp_addr.ip()) {
                    let _ = write_frame_with_timeout(
                        &mut stream,
                        &PeerResponse::Error {
                            error: CoreError::new(
                                ErrorCode::Unauthorized,
                                "Too many pairing attempts from this address; please wait a moment",
                            ),
                        },
                        UNTRUSTED_PAIRING_WRITE_TIMEOUT,
                    )
                    .await;
                    return Ok(());
                }
                if !pairing_mgr.is_pairing_window_open() {
                    let _ = write_frame_with_timeout(
                        &mut stream,
                        &PeerResponse::Error {
                            error: CoreError::new(
                                ErrorCode::Unauthorized,
                                "Target device is not currently accepting pairing requests. Open Pair Device on the other device and try again.",
                            ),
                        },
                        UNTRUSTED_PAIRING_WRITE_TIMEOUT,
                    )
                    .await;
                    return Ok(());
                }
                let clean_name = match self
                    .validate_inbound_pairing_identity(
                        &host_device_id,
                        &device_id,
                        &peer_fp,
                        &display_name,
                    )
                    .await
                {
                    Ok(n) => n,
                    Err(error) => {
                        let _ = write_frame_with_timeout(
                            &mut stream,
                            &PeerResponse::Error { error },
                            UNTRUSTED_PAIRING_WRITE_TIMEOUT,
                        )
                        .await;
                        return Ok(());
                    }
                };
                let sas_code = compute_sas_code(&host_fp, &peer_fp);
                let req_id = format!("pair_{}", uuid::Uuid::new_v4().simple());
                let now = Utc::now();
                let peer_ep = sender_peer_port
                    .filter(|p| *p > 0)
                    .map(|p| format!("{}:{p}", remote_tcp_addr.ip()));
                let pending = PendingPairingRequest {
                    request_id: req_id.clone(),
                    mode: PendingPairingMode::LanSas,
                    peer_device_id: device_id,
                    peer_display_name: clean_name,
                    peer_cert_pem: peer_cert_pem.clone(),
                    peer_cert_fingerprint_blake3: peer_fp.clone(),
                    peer_endpoint_addr: peer_ep,
                    sas_code: sas_code.clone(),
                    status: PendingPairingStatus::Pending,
                    created_at: now,
                    expires_at: now + chrono::Duration::seconds(PENDING_PAIRING_TTL_SECS),
                };
                if let Err(error) = pairing_mgr.register_pending_request(pending) {
                    let _ = write_frame_with_timeout(
                        &mut stream,
                        &PeerResponse::Error { error },
                        UNTRUSTED_PAIRING_WRITE_TIMEOUT,
                    )
                    .await;
                    return Ok(());
                }
                self.emit_event(
                    "trust",
                    "pairing_request_received",
                    CoreEventPayload::PairingRequestsChanged {
                        pending_count: pairing_mgr.list_pending_requests().len(),
                    },
                );
                let _ = write_frame_with_timeout(
                    &mut stream,
                    &PeerResponse::PairV2Pending {
                        request_id: req_id,
                        sas_code,
                        host_device_id,
                        host_display_name: host_name,
                    },
                    UNTRUSTED_PAIRING_WRITE_TIMEOUT,
                )
                .await;
            }
            PeerRequest::PairV2PollStatus { request_id } => {
                let status = pairing_mgr
                    .get_request_status_for_peer(&request_id, &peer_fp)
                    .unwrap_or(PendingPairingStatus::Expired);
                let _ = write_frame_with_timeout(
                    &mut stream,
                    &PeerResponse::PairV2Status { request_id, status },
                    UNTRUSTED_PAIRING_WRITE_TIMEOUT,
                )
                .await;
            }
            _ => {
                let _ = write_frame_with_timeout(
                    &mut stream,
                    &PeerResponse::Error {
                        error: CoreError::new(
                            ErrorCode::Unauthorized,
                            "Untrusted device may only access pairing endpoints",
                        ),
                    },
                    UNTRUSTED_PAIRING_WRITE_TIMEOUT,
                )
                .await;
            }
        }
        Ok(())
    }

    pub(super) async fn handle_trusted_pair_v2_poll(
        &self,
        stream: &mut tokio_rustls::server::TlsStream<TcpStream>,
        request_id: String,
        peer_fp: &str,
    ) -> Result<(), CoreError> {
        let status = self
            .pairing_sessions
            .as_ref()
            .and_then(|mgr| mgr.get_request_status_for_peer(&request_id, peer_fp))
            .unwrap_or(PendingPairingStatus::Approved);
        write_frame_with_timeout(
            stream,
            &PeerResponse::PairV2Status { request_id, status },
            UNTRUSTED_PAIRING_WRITE_TIMEOUT,
        )
        .await
    }

    pub(super) async fn handle_trusted_pair_v2_already_trusted(
        &self,
        stream: &mut tokio_rustls::server::TlsStream<TcpStream>,
        local_identity: &DeviceIdentity,
        peer_fp: &str,
    ) -> Result<(), CoreError> {
        write_frame_with_timeout(
            stream,
            &PeerResponse::PairV2Pending {
                request_id: "already_trusted".to_string(),
                sas_code: compute_sas_code(
                    &local_identity.metadata.cert_fingerprint_blake3,
                    peer_fp,
                ),
                host_device_id: self.local_device_id().await,
                host_display_name: local_identity.metadata.display_name.clone(),
            },
            UNTRUSTED_PAIRING_WRITE_TIMEOUT,
        )
        .await
    }
}
