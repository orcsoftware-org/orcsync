use super::PeerTargetServer;
use crate::domain::{CoreError, ErrorCode};
use crate::identity::{
    compute_sas_code, DeviceIdentity, PendingPairingMode, PendingPairingRequest,
    PendingPairingStatus,
};
use crate::management::CoreEventPayload;
use crate::protocol::{read_frame, write_frame, PeerRequest, PeerResponse};
use chrono::Utc;
use std::net::SocketAddr;
use tokio::net::TcpStream;

impl PeerTargetServer {
    pub(super) async fn handle_untrusted_pairing_connection(
        &self,
        mut stream: tokio_rustls::server::TlsStream<TcpStream>,
        remote_tcp_addr: SocketAddr,
        local_identity: &DeviceIdentity,
        peer_fp: String,
        peer_cert_pem: String,
    ) -> Result<(), CoreError> {
        let Some(ref pairing_mgr) = self.pairing_sessions else {
            let _ = write_frame(
                &mut stream,
                &PeerResponse::Error {
                    error: CoreError::new(
                        ErrorCode::Unauthorized,
                        "Untrusted peer certificate",
                    ),
                },
            )
            .await;
            return Ok(());
        };

        let host_fp = local_identity.metadata.cert_fingerprint_blake3.clone();
        let host_name = self
            .identity_mgr
            .ensure_identity(None, &local_identity.metadata.display_name)
            .await
            .map(|id| id.metadata.display_name)
            .unwrap_or_else(|_| local_identity.metadata.display_name.clone());

        // Strictly isolated pairing-only frame loop: zero access to sync/contract/storage commands!
        while let Some(req) = read_frame::<_, PeerRequest>(&mut stream).await? {
            match req {
                PeerRequest::PairV2Submit {
                    device_id,
                    display_name,
                    proof_hex,
                    sender_peer_port,
                } => {
                    if let Err(error) =
                        pairing_mgr.consume_and_verify_qr_token(&host_fp, &peer_fp, &proof_hex)
                    {
                        write_frame(&mut stream, &PeerResponse::Error { error }).await?;
                        break;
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
                        peer_display_name: display_name,
                        peer_cert_pem: peer_cert_pem.clone(),
                        peer_cert_fingerprint_blake3: peer_fp.clone(),
                        peer_endpoint_addr: peer_ep,
                        sas_code: sas_code.clone(),
                        status: PendingPairingStatus::Pending,
                        created_at: now,
                        expires_at: now + chrono::Duration::minutes(5),
                    };
                    pairing_mgr.register_pending_request(pending);
                    self.emit_event(
                        "trust",
                        "pairing_request_received",
                        CoreEventPayload::PairingRequestsChanged {
                            pending_count: pairing_mgr.list_pending_requests().len(),
                        },
                    );
                    write_frame(
                        &mut stream,
                        &PeerResponse::PairV2Pending {
                            request_id: req_id,
                            sas_code,
                            host_device_id: self.local_device_id().await,
                            host_display_name: host_name.clone(),
                        },
                    )
                    .await?;
                }
                PeerRequest::PairV2SasHello {
                    device_id,
                    display_name,
                    sender_peer_port,
                } => {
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
                        peer_display_name: display_name,
                        peer_cert_pem: peer_cert_pem.clone(),
                        peer_cert_fingerprint_blake3: peer_fp.clone(),
                        peer_endpoint_addr: peer_ep,
                        sas_code: sas_code.clone(),
                        status: PendingPairingStatus::Pending,
                        created_at: now,
                        expires_at: now + chrono::Duration::minutes(5),
                    };
                    pairing_mgr.register_pending_request(pending);
                    self.emit_event(
                        "trust",
                        "pairing_request_received",
                        CoreEventPayload::PairingRequestsChanged {
                            pending_count: pairing_mgr.list_pending_requests().len(),
                        },
                    );
                    write_frame(
                        &mut stream,
                        &PeerResponse::PairV2Pending {
                            request_id: req_id,
                            sas_code,
                            host_device_id: self.local_device_id().await,
                            host_display_name: host_name.clone(),
                        },
                    )
                    .await?;
                }
                PeerRequest::PairV2PollStatus { request_id } => {
                    let status = pairing_mgr
                        .get_request_status(&request_id)
                        .unwrap_or(PendingPairingStatus::Expired);
                    write_frame(
                        &mut stream,
                        &PeerResponse::PairV2Status { request_id, status },
                    )
                    .await?;
                }
                _ => {
                    let _ = write_frame(
                        &mut stream,
                        &PeerResponse::Error {
                            error: CoreError::new(
                                ErrorCode::Unauthorized,
                                "Untrusted device may only access pairing endpoints",
                            ),
                        },
                    )
                    .await;
                    break;
                }
            }
        }
        Ok(())
    }

    pub(super) async fn handle_trusted_pair_v2_poll(
        &self,
        stream: &mut tokio_rustls::server::TlsStream<TcpStream>,
        request_id: String,
    ) -> Result<(), CoreError> {
        let status = self
            .pairing_sessions
            .as_ref()
            .and_then(|mgr| mgr.get_request_status(&request_id))
            .unwrap_or(PendingPairingStatus::Approved);
        write_frame(stream, &PeerResponse::PairV2Status { request_id, status }).await
    }

    pub(super) async fn handle_trusted_pair_v2_already_trusted(
        &self,
        stream: &mut tokio_rustls::server::TlsStream<TcpStream>,
        local_identity: &DeviceIdentity,
        peer_fp: &str,
    ) -> Result<(), CoreError> {
        write_frame(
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
        )
        .await
    }
}
