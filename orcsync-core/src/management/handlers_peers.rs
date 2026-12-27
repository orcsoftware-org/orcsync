use super::{
    AgentDiagnosticsReport, EphemeralPeerEndpointEntry, ManagementRequest, ManagementResponse,
    OrcsyncAgent, PeerDirectCredentialsSummary, OBSERVATION_LIMITATION_DISCLOSURE,
};
use crate::discovery::{
    is_wifi_direct_ipv4, run_bounded_lan_discovery_burst_verified, send_unicast_discovery_beacon,
    spawn_lan_discovery_responder_verified, DiscoveryRunSummary, TrustedEndpointVerifier,
    ORCSYNC_DISCOVERY_PORT,
};
use crate::domain::{CoreError, DeviceId, ErrorCode, TargetPlatform};
use crate::identity::{
    compute_pairing_v2_proof, compute_sas_code, PairingOffer, PendingPairingStatus,
};
use crate::platform::{CancellationFlag, CredentialStore, PeerDiscoveryBeacon};
use crate::protocol::{DirectLinkCredentialPair, PeerRequest, PeerResponse};
use chrono::Utc;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

pub(super) const CRED_KEY_DIRECT_LINK_LOCAL: &str = "direct_link_local";
const CRED_KEY_DIRECT_LINK_PEER_PREFIX: &str = "direct_link_peer:";
const DIRECT_PASSPHRASE_ALPHABET: &[u8] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LocalDirectLinkCredentialsRecord {
    ssid: String,
    passphrase: String,
}

pub(super) fn direct_peer_cred_key(peer_device_id: &DeviceId) -> String {
    format!("{CRED_KEY_DIRECT_LINK_PEER_PREFIX}{}", peer_device_id.as_str())
}

pub(crate) fn is_valid_direct_link_pair(ssid: &str, passphrase: &str) -> bool {
    let clean_ssid = ssid.trim();
    clean_ssid.starts_with("DIRECT-")
        && clean_ssid.len() <= 32
        && passphrase.len() >= 8
        && passphrase.len() <= 63
}

/// Loads local Direct Link credentials from `credentials`, optionally generating and persisting
/// them when `auto_create` is `true` (used on Android so both peers exchange Direct Link
/// credentials automatically on first mTLS reconciliation even before hosting).
pub(crate) async fn load_local_direct_link_credentials(
    credentials: &dyn CredentialStore,
    auto_create: bool,
) -> Result<Option<DirectLinkCredentialPair>, CoreError> {
    if let Some(raw) = credentials.get_secret(CRED_KEY_DIRECT_LINK_LOCAL).await? {
        if let Ok(rec) = serde_json::from_slice::<LocalDirectLinkCredentialsRecord>(&raw) {
            if is_valid_direct_link_pair(&rec.ssid, &rec.passphrase) {
                return Ok(Some(DirectLinkCredentialPair {
                    ssid: rec.ssid,
                    passphrase: rec.passphrase,
                }));
            }
        }
    }
    if !auto_create {
        return Ok(None);
    }
    let generated = generate_direct_link_credentials();
    let encoded = serde_json::to_vec(&generated).map_err(|e| {
        CoreError::new(
            ErrorCode::InternalFailure,
            format!("Failed to encode Direct Link credentials: {e}"),
        )
    })?;
    credentials
        .put_secret(CRED_KEY_DIRECT_LINK_LOCAL, &encoded)
        .await?;
    Ok(Some(DirectLinkCredentialPair {
        ssid: generated.ssid,
        passphrase: generated.passphrase,
    }))
}

/// Validates and stores a trusted peer's Direct Link credentials in `credentials` if valid and
/// changed (avoids redundant writes during routine mTLS reconciliations).
pub(crate) async fn save_peer_direct_link_credentials_if_changed(
    credentials: &dyn CredentialStore,
    peer_device_id: &DeviceId,
    pair: &DirectLinkCredentialPair,
) -> Result<bool, CoreError> {
    let clean_ssid = pair.ssid.trim().to_string();
    if !is_valid_direct_link_pair(&clean_ssid, &pair.passphrase) {
        return Ok(false);
    }
    let key = direct_peer_cred_key(peer_device_id);
    if let Some(existing_raw) = credentials.get_secret(&key).await? {
        if let Ok(existing) = serde_json::from_slice::<PeerDirectCredentialsSummary>(&existing_raw)
        {
            if existing.ssid == clean_ssid && existing.passphrase == pair.passphrase {
                return Ok(false);
            }
        }
    }
    let record = PeerDirectCredentialsSummary {
        peer_device_id: peer_device_id.clone(),
        ssid: clean_ssid,
        passphrase: pair.passphrase.clone(),
        updated_at: Utc::now(),
    };
    let encoded = serde_json::to_vec(&record).map_err(|e| {
        CoreError::new(
            ErrorCode::InternalFailure,
            format!("Failed to encode peer Direct Link credentials: {e}"),
        )
    })?;
    credentials.put_secret(&key, &encoded).await?;
    Ok(true)
}

fn generate_direct_link_credentials() -> LocalDirectLinkCredentialsRecord {
    let mut ssid_bytes = [0u8; 4];
    rand::rngs::OsRng.fill_bytes(&mut ssid_bytes);
    let ssid = format!(
        "DIRECT-OR-{:02X}{:02X}{:02X}{:02X}",
        ssid_bytes[0], ssid_bytes[1], ssid_bytes[2], ssid_bytes[3]
    );

    // Rejection sampling over 62 alphanumeric chars (248 = 62 * 4) for uniform CSPRNG selection.
    let mut passphrase = String::with_capacity(20);
    let mut buf = [0u8; 32];
    while passphrase.len() < 20 {
        rand::rngs::OsRng.fill_bytes(&mut buf);
        for &b in &buf {
            if b < 248 {
                passphrase.push(DIRECT_PASSPHRASE_ALPHABET[(b % 62) as usize] as char);
                if passphrase.len() == 20 {
                    break;
                }
            }
        }
    }

    LocalDirectLinkCredentialsRecord { ssid, passphrase }
}

struct AgentMtlsEndpointVerifier {
    identity_mgr: std::sync::Arc<crate::identity::IdentityManager>,
    identity: std::sync::Arc<tokio::sync::RwLock<crate::identity::DeviceIdentity>>,
    transfer: std::sync::Arc<crate::transfer::TransferEngine>,
}

#[async_trait::async_trait]
impl TrustedEndpointVerifier for AgentMtlsEndpointVerifier {
    async fn verify_peer_endpoint(
        &self,
        peer_device_id: &DeviceId,
        candidate_addr: SocketAddr,
    ) -> bool {
        let local_id = self.identity.read().await.clone();
        matches!(
            self.transfer
                .send_peer_request_with_timeout(
                    &self.identity_mgr,
                    &local_id,
                    peer_device_id,
                    candidate_addr,
                    &PeerRequest::Ping,
                    Duration::from_secs(2),
                )
                .await,
            Ok(PeerResponse::Pong { device_id, .. }) if device_id == *peer_device_id
        )
    }
}

impl OrcsyncAgent {
    /// Returns a pinned-mTLS verifier used by UDP discovery before updating any trusted peer's
    /// persisted or ephemeral socket address (ADR-0010 D4).
    pub fn endpoint_verifier(&self) -> std::sync::Arc<dyn TrustedEndpointVerifier> {
        std::sync::Arc::new(AgentMtlsEndpointVerifier {
            identity_mgr: self.identity_mgr.clone(),
            identity: self.identity.clone(),
            transfer: self.transfer.clone(),
        })
    }

    pub(crate) async fn run_lan_discovery_burst_internal(
        &self,
        timeout_ms: u64,
        discovery_port: u16,
    ) -> Result<DiscoveryRunSummary, CoreError> {
        let dur = Duration::from_millis(timeout_ms.clamp(300, 10000));
        let local_info = self.local_discovery_info().await.ok_or_else(|| {
            CoreError::new(ErrorCode::InternalFailure, "Local device identity unavailable")
        })?;
        let verifier = self.endpoint_verifier();
        let mut summary = run_bounded_lan_discovery_burst_verified(
            discovery_port,
            dur,
            local_info,
            &self.store,
            &self.discovery,
            &self.log_buffer,
            Some(&self.ephemeral_peer_endpoints),
            Some(verifier.as_ref()),
            &[],
        )
        .await?;
        let cutoff = Utc::now() - chrono::Duration::minutes(5);
        if let Ok(cached) = self.discovery.list_discovered_peers().await {
            let mut by_id: BTreeMap<DeviceId, PeerDiscoveryBeacon> = summary
                .peers_discovered
                .into_iter()
                .map(|b| (b.device_id.clone(), b))
                .collect();
            for b in cached {
                if b.observed_at >= cutoff {
                    by_id.entry(b.device_id.clone()).or_insert(b);
                }
            }
            summary.peers_discovered = by_id.into_values().collect();
        }
        if summary.trusted_endpoints_updated > 0 {
            for beacon in &summary.peers_discovered {
                let _ = self.reconcile_contracts_with_peer(&beacon.device_id).await;
            }
            self.emit_event("discovery", "lan_peers_updated");
        }
        Ok(summary)
    }

    pub(super) async fn dispatch_peers(
        &self,
        req: ManagementRequest,
        actor: &str,
    ) -> Result<ManagementResponse, CoreError> {
        match req {
            ManagementRequest::GetDiagnostics => {
                let id = self.identity.read().await;
                let total_spool = self.store.total_spool_bytes().await?;
                let avail_archive = self
                    .archive
                    .target_adapter()
                    .available_space_bytes()
                    .await?;
                let active_contracts = self.store.list_all_active_contracts().await?;
                let peers = self.store.list_trusted_peers().await?;
                let catalog = self.store.list_archive_entries().await?;
                let policy = self.schedule_policy.read().await.clone();
                let peer_listen = self.current_peer_listen_addr().await;
                let (default_dest, is_configured, is_app_private) =
                    self.default_destination_info().await?;

                Ok(ManagementResponse::Diagnostics(AgentDiagnosticsReport {
                    device_id: id.metadata.device_id.clone(),
                    display_name: id.metadata.display_name.clone(),
                    cert_fingerprint_blake3: id.metadata.cert_fingerprint_blake3.clone(),
                    peer_listen_addr: peer_listen,
                    platform: TargetPlatform::current(),
                    observation_limitation_notice: OBSERVATION_LIMITATION_DISCLOSURE.to_string(),
                    total_spool_bytes: total_spool,
                    max_spool_bytes: policy.max_spool_bytes,
                    available_archive_bytes: avail_archive,
                    active_contracts_count: active_contracts.len(),
                    trusted_peers_count: peers.iter().filter(|p| !p.revoked).count(),
                    archive_entries_count: catalog.len(),
                    schedule_policy: policy,
                    core_version: crate::CORE_VERSION.to_string(),
                    default_destination_root: default_dest,
                    default_destination_is_configured: is_configured,
                    default_destination_is_app_private: is_app_private,
                    require_saf_targets_only: self.require_saf_targets_only,
                    watcher_active_collections: self.watcher_manager.active_watch_count(),
                }))
            }
            ManagementRequest::GetPairingOffer { endpoint_addr } => {
                let ep = match endpoint_addr {
                    Some(addr) if !addr.trim().is_empty() => Some(addr),
                    _ => self.current_peer_listen_addr().await,
                };
                let id = self.identity.read().await;
                let offer = self.identity_mgr.create_pairing_offer(&id, ep);
                Ok(ManagementResponse::PairingOffer(offer))
            }
            ManagementRequest::StartPairingSessionV2 {
                endpoint_addr,
                ttl_secs,
            } => {
                let ep = match endpoint_addr {
                    Some(addr) if !addr.trim().is_empty() => addr.trim().to_string(),
                    _ => self
                        .current_peer_listen_addr()
                        .await
                        .unwrap_or_else(|| "127.0.0.1:49210".to_string()),
                };
                let id = self.identity.read().await.clone();
                let offer =
                    self.pairing_sessions
                        .start_qr_session(&id, ep, ttl_secs.unwrap_or(300));
                self.emit_event("trust", "pairing_v2_session_started");
                Ok(ManagementResponse::PairingOfferV2(offer))
            }
            ManagementRequest::CancelPairingSessionV2 => {
                self.pairing_sessions.cancel_qr_session();
                Ok(ManagementResponse::PairingSessionCancelled)
            }
            ManagementRequest::ListPendingPairingRequests => {
                let items = self.pairing_sessions.list_pending_requests();
                Ok(ManagementResponse::PendingPairingRequests { items })
            }
            ManagementRequest::ApprovePendingPairing { request_id } => {
                // Pre-check peer identity immutability before transitioning request state (ADR-0010 D1).
                if let Some(peek) = self.pairing_sessions.get_pending_request(&request_id) {
                    if let Some(existing) = self.store.get_trusted_peer(&peek.peer_device_id).await? {
                        if !existing.revoked
                            && !existing
                                .cert_fingerprint_blake3
                                .eq_ignore_ascii_case(&peek.peer_cert_fingerprint_blake3)
                        {
                            let _ = self.pairing_sessions.mark_rejected(&request_id);
                            return Err(CoreError::new(
                                ErrorCode::Unauthorized,
                                "A trusted device with this ID already exists using a different security key. Remove the existing device first before pairing again.",
                            ));
                        }
                    }
                }
                let pending = self.pairing_sessions.mark_approved(&request_id)?;
                let (persisted_ep, ephemeral_ep) = self
                    .split_persisted_and_ephemeral_endpoint(
                        &pending.peer_device_id,
                        pending.peer_endpoint_addr.clone(),
                    )
                    .await;
                let offer = PairingOffer {
                    device_id: pending.peer_device_id.clone(),
                    display_name: pending.peer_display_name.clone(),
                    cert_pem: pending.peer_cert_pem.clone(),
                    cert_fingerprint_blake3: pending.peer_cert_fingerprint_blake3.clone(),
                    endpoint_addr: persisted_ep,
                };
                let rec = self
                    .identity_mgr
                    .approve_and_pair_peer(
                        &offer,
                        &pending.peer_cert_fingerprint_blake3,
                        &actor,
                    )
                    .await?;
                if let Some(ep) = ephemeral_ep {
                    self.ephemeral_peer_endpoints
                        .write()
                        .await
                        .insert(pending.peer_device_id.clone(), ep);
                }
                self.emit_event("trust", "peer_paired_v2");
                Ok(ManagementResponse::PeerPaired(rec))
            }
            ManagementRequest::RejectPendingPairing { request_id } => {
                self.pairing_sessions.mark_rejected(&request_id)?;
                self.emit_event("trust", "pairing_v2_rejected");
                Ok(ManagementResponse::PendingPairingRejected { request_id })
            }
            ManagementRequest::InitiateQrPairingV2 { offer } => {
                if offer.version != 2 {
                    return Err(CoreError::new(
                        ErrorCode::ValidationError,
                        format!("Unsupported pairing offer version: {}", offer.version),
                    ));
                }
                if Utc::now() > offer.expires_at {
                    return Err(CoreError::new(
                        ErrorCode::Unauthorized,
                        "Pairing QR code has expired",
                    ));
                }
                let target_addr: SocketAddr = offer.endpoint_addr.parse().map_err(|e| {
                    CoreError::new(
                        ErrorCode::ValidationError,
                        format!("Invalid host endpoint '{}': {e}", offer.endpoint_addr),
                    )
                })?;
                let local_id = self.identity.read().await.clone();
                if offer.device_id == local_id.metadata.device_id {
                    return Err(CoreError::new(
                        ErrorCode::ValidationError,
                        "Cannot pair this device with itself",
                    ));
                }
                if let Some(existing) = self.store.get_trusted_peer(&offer.device_id).await? {
                    if !existing.revoked
                        && !existing
                            .cert_fingerprint_blake3
                            .eq_ignore_ascii_case(&offer.cert_fingerprint_blake3)
                    {
                        return Err(CoreError::new(
                            ErrorCode::Unauthorized,
                            "A trusted device with this ID already exists using a different security key. Remove the existing device first before pairing again.",
                        ));
                    }
                }
                let proof_hex = compute_pairing_v2_proof(
                    &offer.pairing_token,
                    &offer.cert_fingerprint_blake3,
                    &local_id.metadata.cert_fingerprint_blake3,
                );
                let sender_peer_port = self.current_peer_port().await;
                let (resp, host_cert_pem, host_fp) = self
                    .transfer
                    .send_pairing_request_with_tls(
                        &self.identity_mgr,
                        &local_id,
                        target_addr,
                        Some(&offer.cert_fingerprint_blake3),
                        &PeerRequest::PairV2Submit {
                            device_id: local_id.metadata.device_id.clone(),
                            display_name: local_id.metadata.display_name.clone(),
                            proof_hex,
                            sender_peer_port,
                        },
                        Duration::from_secs(8),
                    )
                    .await?;
                match resp {
                    PeerResponse::PairV2Pending {
                        request_id,
                        sas_code,
                        host_device_id,
                        host_display_name,
                    } => {
                        if host_device_id != offer.device_id
                            || !host_fp.eq_ignore_ascii_case(&offer.cert_fingerprint_blake3)
                        {
                            return Err(CoreError::new(
                                ErrorCode::Unauthorized,
                                "Remote device identity does not match the scanned QR offer",
                            ));
                        }
                        let already_trusted = request_id == "already_trusted";
                        Ok(ManagementResponse::OutboundPairingInitiated {
                            request_id,
                            sas_code,
                            peer_device_id: host_device_id,
                            peer_display_name: host_display_name,
                            peer_cert_pem: host_cert_pem,
                            peer_cert_fingerprint_blake3: host_fp,
                            endpoint_addr: offer.endpoint_addr,
                            already_trusted,
                        })
                    }
                    _ => Err(CoreError::new(
                        ErrorCode::PeerUnavailable,
                        "Unexpected response to PairV2Submit",
                    )),
                }
            }
            ManagementRequest::InitiateSasPairingV2 { endpoint_addr } => {
                let target_addr: SocketAddr = endpoint_addr.trim().parse().map_err(|e| {
                    CoreError::new(
                        ErrorCode::ValidationError,
                        format!("Invalid peer address '{}': {e}", endpoint_addr),
                    )
                })?;
                let local_id = self.identity.read().await.clone();
                let sender_peer_port = self.current_peer_port().await;
                let (resp, host_cert_pem, host_fp) = self
                    .transfer
                    .send_pairing_request_with_tls(
                        &self.identity_mgr,
                        &local_id,
                        target_addr,
                        None,
                        &PeerRequest::PairV2SasHello {
                            device_id: local_id.metadata.device_id.clone(),
                            display_name: local_id.metadata.display_name.clone(),
                            sender_peer_port,
                        },
                        Duration::from_secs(8),
                    )
                    .await?;
                match resp {
                    PeerResponse::PairV2Pending {
                        request_id,
                        sas_code,
                        host_device_id,
                        host_display_name,
                    } => {
                        if host_device_id == local_id.metadata.device_id {
                            return Err(CoreError::new(
                                ErrorCode::Unauthorized,
                                "Remote device claimed this device's own ID",
                            ));
                        }
                        if let Some(existing) = self.store.get_trusted_peer(&host_device_id).await? {
                            if !existing.revoked
                                && !existing
                                    .cert_fingerprint_blake3
                                    .eq_ignore_ascii_case(&host_fp)
                            {
                                return Err(CoreError::new(
                                    ErrorCode::Unauthorized,
                                    "A trusted device with this ID already exists using a different security key. Remove the existing device first before pairing again.",
                                ));
                            }
                        }
                        let expected_sas =
                            compute_sas_code(&local_id.metadata.cert_fingerprint_blake3, &host_fp);
                        if sas_code != expected_sas {
                            return Err(CoreError::new(
                                ErrorCode::IntegrityFailure,
                                "SAS verification code mismatch during LAN pairing",
                            ));
                        }
                        let already_trusted = request_id == "already_trusted";
                        Ok(ManagementResponse::OutboundPairingInitiated {
                            request_id,
                            sas_code: expected_sas,
                            peer_device_id: host_device_id,
                            peer_display_name: host_display_name,
                            peer_cert_pem: host_cert_pem,
                            peer_cert_fingerprint_blake3: host_fp,
                            endpoint_addr: endpoint_addr.trim().to_string(),
                            already_trusted,
                        })
                    }
                    _ => Err(CoreError::new(
                        ErrorCode::PeerUnavailable,
                        "Unexpected response to PairV2SasHello",
                    )),
                }
            }
            ManagementRequest::PollOutboundPairingV2 {
                endpoint_addr,
                expected_fingerprint_blake3,
                request_id,
                peer_device_id,
                peer_display_name,
                peer_cert_pem,
                auto_trust_on_approved,
            } => {
                let target_addr: SocketAddr = endpoint_addr.trim().parse().map_err(|e| {
                    CoreError::new(
                        ErrorCode::ValidationError,
                        format!("Invalid peer address '{}': {e}", endpoint_addr),
                    )
                })?;
                let local_id = self.identity.read().await.clone();
                let (resp, _, _) = self
                    .transfer
                    .send_pairing_request_with_tls(
                        &self.identity_mgr,
                        &local_id,
                        target_addr,
                        Some(&expected_fingerprint_blake3),
                        &PeerRequest::PairV2PollStatus {
                            request_id: request_id.clone(),
                        },
                        Duration::from_secs(5),
                    )
                    .await?;
                match resp {
                    PeerResponse::PairV2Status { status, .. } => {
                        let paired_peer = if status == PendingPairingStatus::Approved
                            && auto_trust_on_approved
                        {
                            let (persisted_ep, ephemeral_ep) = self
                                .split_persisted_and_ephemeral_endpoint(
                                    &peer_device_id,
                                    Some(endpoint_addr),
                                )
                                .await;
                            let offer = PairingOffer {
                                device_id: peer_device_id.clone(),
                                display_name: peer_display_name,
                                cert_pem: peer_cert_pem,
                                cert_fingerprint_blake3: expected_fingerprint_blake3.clone(),
                                endpoint_addr: persisted_ep,
                            };
                            let rec = self
                                .identity_mgr
                                .approve_and_pair_peer(
                                    &offer,
                                    &expected_fingerprint_blake3,
                                    &actor,
                                )
                                .await?;
                            if let Some(ep) = ephemeral_ep {
                                self.ephemeral_peer_endpoints
                                    .write()
                                    .await
                                    .insert(peer_device_id, ep);
                            }
                            self.emit_event("trust", "peer_paired_v2");
                            Some(rec)
                        } else {
                            None
                        };
                        Ok(ManagementResponse::OutboundPairingStatus {
                            request_id,
                            pairing_status: status,
                            paired_peer,
                        })
                    }
                    _ => Err(CoreError::new(
                        ErrorCode::PeerUnavailable,
                        "Unexpected response to PairV2PollStatus",
                    )),
                }
            }
            ManagementRequest::ApprovePeerPairing {
                mut offer,
                expected_fingerprint_blake3,
            } => {
                let (persisted_ep, ephemeral_ep) = self
                    .split_persisted_and_ephemeral_endpoint(
                        &offer.device_id,
                        offer.endpoint_addr.clone(),
                    )
                    .await;
                offer.endpoint_addr = persisted_ep;
                let rec = self
                    .identity_mgr
                    .approve_and_pair_peer(&offer, &expected_fingerprint_blake3, &actor)
                    .await?;
                if let Some(ep) = ephemeral_ep {
                    self.ephemeral_peer_endpoints
                        .write()
                        .await
                        .insert(offer.device_id, ep);
                }
                self.emit_event("trust", "peer_paired");
                Ok(ManagementResponse::PeerPaired(rec))
            }
            ManagementRequest::RevokePeerTrust { peer_device_id } => {
                let _gate = self.archive.commit_revocation_gate().lock().await;
                self.identity_mgr
                    .revoke_peer_trust(&peer_device_id, &actor)
                    .await?;
                self.ephemeral_peer_endpoints
                    .write()
                    .await
                    .remove(&peer_device_id);
                let _ = self
                    .credentials
                    .delete_secret(&direct_peer_cred_key(&peer_device_id))
                    .await;
                self.emit_event("trust", "peer_revoked");
                Ok(ManagementResponse::PeerRevoked)
            }
            ManagementRequest::DeleteTrustedPeer { peer_device_id } => {
                let _gate = self.archive.commit_revocation_gate().lock().await;
                let existing_peer = self
                    .store
                    .get_trusted_peer(&peer_device_id)
                    .await?
                    .ok_or_else(|| {
                        CoreError::new(
                            ErrorCode::NotFound,
                            format!("Trusted peer {peer_device_id} not found"),
                        )
                    })?;
                if !existing_peer.revoked {
                    return Err(CoreError::new(
                        ErrorCode::ValidationError,
                        "Remove trust for this device before deleting it",
                    ));
                }

                // Delete all incoming and sending sync contracts associated with this peer
                // (preserving committed archive_entries on disk and recording tombstones).
                let peer_contracts = self.store.list_contracts_for_peer(&peer_device_id).await?;
                let mut previously_bound_cols = Vec::new();
                let mut deleted_contract_ids = Vec::new();
                for rec in &peer_contracts {
                    deleted_contract_ids.push(rec.contract_id.clone());
                    if self
                        .migration_coordinator
                        .is_contract_migrating(&rec.contract_id)
                        .await
                    {
                        self.migration_coordinator
                            .cancel_and_wait_for_idle(&rec.contract_id, Duration::from_secs(5))
                            .await;
                    }
                    if let Ok(Some((Some(c), _))) =
                        self.store.get_contract_binding(&rec.contract_id).await
                    {
                        previously_bound_cols.push(c);
                    }
                }
                for mut rec in peer_contracts {
                    if !matches!(
                        rec.state,
                        crate::domain::ContractState::Revoked
                            | crate::domain::ContractState::Rejected
                            | crate::domain::ContractState::Completed
                    ) {
                        rec.state = crate::domain::ContractState::Revoked;
                    }
                    let removed_stagings = self
                        .store
                        .delete_contract_with_tombstone(&rec)
                        .await?;
                    self.archive
                        .remove_staging_files_for_contract(&rec.contract_id, &removed_stagings)
                        .await;
                }
                self.cleanup_duplicate_source_collections(&previously_bound_cols)
                    .await;
                let _ = self
                    .store
                    .resolve_sync_feed_for_peer_and_contracts(
                        &peer_device_id,
                        &deleted_contract_ids,
                    )
                    .await;

                self.identity_mgr
                    .delete_revoked_peer(&peer_device_id, &actor)
                    .await?;
                let _ = self.discovery.remove_peer(&peer_device_id).await;
                self.scheduler_state.reachability().remove_peer(&peer_device_id);
                self.ephemeral_peer_endpoints
                    .write()
                    .await
                    .remove(&peer_device_id);
                let _ = self
                    .credentials
                    .delete_secret(&direct_peer_cred_key(&peer_device_id))
                    .await;
                if !deleted_contract_ids.is_empty() {
                    self.emit_event("contract", "peer_contracts_deleted");
                }
                self.emit_event("trust", "peer_deleted");
                Ok(ManagementResponse::PeerDeleted { peer_device_id })
            }
            ManagementRequest::ListTrustedPeers => {
                let items = self.store.list_trusted_peers().await?;
                Ok(ManagementResponse::TrustedPeers { items })
            }
            ManagementRequest::RotateDeviceCredentials => {
                let new_id = self.identity_mgr.rotate_device_credentials().await?;
                let fp = new_id.metadata.cert_fingerprint_blake3.clone();
                let key_gen = new_id.metadata.key_generation;
                *self.identity.write().await = new_id;
                self.emit_event("identity", "credentials_rotated");
                Ok(ManagementResponse::CredentialsRotated {
                    new_fingerprint_blake3: fp,
                    key_generation: key_gen,
                })
            }
            ManagementRequest::RevokeManagementToken {
                token_id: target_tok,
            } => {
                self.store.revoke_management_token(&target_tok).await?;
                if let Ok(mut cache) = self.token_cache.write() {
                    cache.retain(|_, (tid, _)| tid != &target_tok);
                }
                self.store
                    .append_audit_event(
                        "security",
                        "revoke_management_token",
                        &actor,
                        &serde_json::json!({ "revoked_token_id": target_tok }),
                    )
                    .await?;
                self.emit_event("security", "token_revoked");
                Ok(ManagementResponse::TokenRevoked)
            }
            ManagementRequest::DiscoverLanPeers {
                timeout_ms,
                discovery_port,
            } => {
                let port = discovery_port.unwrap_or(ORCSYNC_DISCOVERY_PORT);
                let summary = self
                    .run_lan_discovery_burst_internal(timeout_ms.unwrap_or(1800), port)
                    .await?;
                Ok(ManagementResponse::LanPeersDiscovered(summary))
            }
            ManagementRequest::SetLanDiscoveryResponder {
                enabled,
                discovery_port,
            } => {
                let port = discovery_port.unwrap_or(ORCSYNC_DISCOVERY_PORT);
                if enabled {
                    let mut guard = self.discovery_responder_cancel.write().await;
                    if guard.as_ref().is_none_or(|c| c.is_cancelled()) {
                        let resp_cancel = CancellationFlag::new();
                        let store_clone = self.store.clone();
                        let disc_clone = self.discovery.clone();
                        let log_clone = self.log_buffer.clone();
                        let eph_clone = self.ephemeral_peer_endpoints.clone();
                        let verifier = self.endpoint_verifier();
                        let local_info_static = self.local_discovery_info().await;
                        let _ = spawn_lan_discovery_responder_verified(
                            port,
                            store_clone,
                            disc_clone,
                            log_clone,
                            Some(eph_clone),
                            Some(verifier),
                            move || {
                                let info = local_info_static.clone();
                                async move { info }
                            },
                            resp_cancel.clone(),
                        )
                        .await?;
                        *guard = Some(resp_cancel);
                    }
                    Ok(ManagementResponse::LanDiscoveryResponderState { enabled: true })
                } else {
                    if let Some(prev) = self.discovery_responder_cancel.write().await.take() {
                        prev.cancel();
                        self.record_runtime_log(
                            "INFO",
                            "discovery",
                            "Stopped foreground LAN discovery responder",
                        );
                    }
                    Ok(ManagementResponse::LanDiscoveryResponderState { enabled: false })
                }
            }
            ManagementRequest::ListDiscoveredPeers => {
                let cutoff = Utc::now() - chrono::Duration::minutes(5);
                let items = self
                    .discovery
                    .list_discovered_peers()
                    .await?
                    .into_iter()
                    .filter(|b| b.observed_at >= cutoff)
                    .collect();
                Ok(ManagementResponse::DiscoveredPeers { items })
            }
            ManagementRequest::UpdateDisplayName { display_name } => {
                let updated = self
                    .identity_mgr
                    .update_display_name(&display_name)
                    .await?;
                *self.identity.write().await = updated.clone();
                self.emit_event("identity", "display_name_updated");
                Ok(ManagementResponse::DisplayNameUpdated {
                    display_name: updated.metadata.display_name,
                })
            }
            ManagementRequest::UpdatePeerEndpoint {
                peer_device_id,
                endpoint_addr,
            } => {
                let mut peer = self
                    .store
                    .get_trusted_peer(&peer_device_id)
                    .await?
                    .ok_or_else(|| {
                        CoreError::new(
                            ErrorCode::NotFound,
                            format!("Trusted peer {peer_device_id} not found"),
                        )
                    })?;
                let normalized = endpoint_addr
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());
                if let Some(ref addr) = normalized {
                    let _: SocketAddr = addr.parse().map_err(|e| {
                        CoreError::new(
                            ErrorCode::ValidationError,
                            format!("Invalid peer address '{addr}': {e}"),
                        )
                    })?;
                }
                peer.endpoint_addr = normalized.clone();
                self.store.upsert_trusted_peer(&peer).await?;
                self.store
                    .append_audit_event(
                        "peer",
                        "update_peer_endpoint",
                        &actor,
                        &serde_json::json!({
                            "peer_device_id": peer_device_id.as_str(),
                            "endpoint_addr": normalized,
                        }),
                    )
                    .await?;
                self.emit_event("peer", "peer_endpoint_updated");
                Ok(ManagementResponse::PeerEndpointUpdated(peer))
            }
            ManagementRequest::SetPeerAlias {
                peer_device_id,
                alias,
            } => {
                let normalized_alias: Option<String> = match alias {
                    Some(raw) => {
                        let trimmed = raw.trim();
                        if trimmed.is_empty() {
                            None
                        } else {
                            if trimmed.chars().count() > 64 {
                                return Err(CoreError::new(
                                    ErrorCode::ValidationError,
                                    "Peer alias must be at most 64 characters",
                                ));
                            }
                            if trimmed.chars().any(|c| c.is_control()) {
                                return Err(CoreError::new(
                                    ErrorCode::ValidationError,
                                    "Peer alias cannot contain control characters",
                                ));
                            }
                            Some(trimmed.to_string())
                        }
                    }
                    None => None,
                };

                let prev_peer = self
                    .store
                    .get_trusted_peer(&peer_device_id)
                    .await?
                    .ok_or_else(|| {
                        CoreError::new(
                            ErrorCode::NotFound,
                            format!("Trusted peer {peer_device_id} not found"),
                        )
                    })?;
                let prev_effective = prev_peer.effective_display_name().to_string();

                let updated_peer = self
                    .store
                    .set_peer_local_alias(&peer_device_id, normalized_alias.as_deref())
                    .await?;
                let new_effective = updated_peer.effective_display_name().to_string();

                // Detect non-terminal receiving contracts from this peer whose routing rule uses `{peer_name}`
                // and record a storage policy history snapshot so ADR-0002 migration can relocate existing files on demand.
                let mut affected_contract_ids = Vec::new();
                if prev_effective != new_effective {
                    let all_contracts = self.store.list_all_contracts().await?;
                    let now = Utc::now();
                    let local_id = self.identity.read().await.metadata.device_id.clone();
                    for rec in all_contracts {
                        let cid = rec.contract_id.clone();
                        if rec.source_device_id != peer_device_id
                            || rec.target_device_id != local_id
                            || rec.one_time
                            || matches!(
                                rec.state,
                                crate::domain::ContractState::Rejected
                                    | crate::domain::ContractState::Revoked
                                    | crate::domain::ContractState::Completed
                            )
                            || rec.is_expired(now)
                        {
                            continue;
                        }
                        let local_pol = self
                            .store
                            .get_contract_local_routing_policy(&cid)
                            .await?;
                        let rule = local_pol
                            .as_ref()
                            .map(|p| p.routing_rule.clone())
                            .unwrap_or_default();
                        if crate::routing::routing_rule_uses_peer_name(&rule) {
                            let target_root = self
                                .migration
                                .resolve_active_destination_root(&cid)
                                .await?;
                            let preset_id = local_pol.as_ref().and_then(|p| p.preset_id.clone());
                            // Ensure old effective_peer_name is captured in history before appending new one.
                            let _ = self
                                .store
                                .record_storage_policy_history_with_peer_if_changed(
                                    &cid,
                                    &target_root,
                                    preset_id.as_deref(),
                                    &rule,
                                    Some(&prev_effective),
                                )
                                .await;
                            let _ = self
                                .store
                                .record_storage_policy_history_with_peer_if_changed(
                                    &cid,
                                    &target_root,
                                    preset_id.as_deref(),
                                    &rule,
                                    Some(&new_effective),
                                )
                                .await;
                            affected_contract_ids.push(cid);
                        }
                    }
                }

                self.store
                    .append_audit_event(
                        "peer",
                        "set_peer_alias",
                        &actor,
                        &serde_json::json!({
                            "peer_device_id": peer_device_id.as_str(),
                            "local_alias": normalized_alias,
                            "affected_contracts": affected_contract_ids.len(),
                        }),
                    )
                    .await?;
                if prev_effective != new_effective {
                    let _ = self
                        .store
                        .record_sync_feed_event(&crate::persistence::NewSyncFeedEvent {
                            event_kind: "peer_alias_changed".to_string(),
                            direction: crate::domain::SyncFeedDirection::System,
                            severity: crate::domain::SyncFeedSeverity::Info,
                            action_state: crate::domain::SyncFeedActionState::None,
                            dedup_key: None,
                            peer_device_id: Some(peer_device_id.clone()),
                            contract_id: None,
                            mapping_label: None,
                            title: format!("Renamed device to \"{new_effective}\""),
                            detail: Some(format!("Previously \"{prev_effective}\"")),
                            payload_json: serde_json::json!({
                                "previous_name": prev_effective,
                                "new_name": new_effective,
                                "affected_contracts": affected_contract_ids.len(),
                            })
                            .to_string(),
                        })
                        .await;
                }
                self.emit_event("peer", "peer_alias_updated");
                Ok(ManagementResponse::PeerAliasUpdated {
                    peer: updated_peer,
                    affected_contract_ids,
                })
            }
            ManagementRequest::SetEphemeralPeerEndpoint {
                peer_device_id,
                endpoint_addr,
            } => {
                let peer = self
                    .store
                    .get_trusted_peer(&peer_device_id)
                    .await?
                    .ok_or_else(|| {
                        CoreError::new(
                            ErrorCode::NotFound,
                            format!("Trusted peer {peer_device_id} not found"),
                        )
                    })?;
                if peer.revoked {
                    return Err(CoreError::new(
                        ErrorCode::Unauthorized,
                        format!("Trusted peer {peer_device_id} is revoked"),
                    ));
                }
                let trimmed = endpoint_addr.trim();
                let parsed: SocketAddr = trimmed.parse().map_err(|e| {
                    CoreError::new(
                        ErrorCode::ValidationError,
                        format!("Invalid ephemeral peer address '{trimmed}': {e}"),
                    )
                })?;
                self.ephemeral_peer_endpoints
                    .write()
                    .await
                    .insert(peer_device_id.clone(), parsed);
                self.emit_event("peer", "ephemeral_peer_endpoint_updated");
                Ok(ManagementResponse::EphemeralPeerEndpointUpdated {
                    peer_device_id,
                    endpoint_addr: parsed.to_string(),
                })
            }
            ManagementRequest::ClearEphemeralPeerEndpoints { peer_device_id } => {
                let mut map = self.ephemeral_peer_endpoints.write().await;
                let cleared_count = if let Some(pid) = peer_device_id {
                    usize::from(map.remove(&pid).is_some())
                } else {
                    let count = map.len();
                    map.clear();
                    count
                };
                drop(map);
                if cleared_count > 0 {
                    self.emit_event("peer", "ephemeral_peer_endpoints_cleared");
                }
                Ok(ManagementResponse::EphemeralPeerEndpointsCleared { cleared_count })
            }
            ManagementRequest::ListEphemeralPeerEndpoints => {
                let map = self.ephemeral_peer_endpoints.read().await;
                let mut items: Vec<EphemeralPeerEndpointEntry> = map
                    .iter()
                    .map(|(peer_device_id, addr)| EphemeralPeerEndpointEntry {
                        peer_device_id: peer_device_id.clone(),
                        endpoint_addr: addr.to_string(),
                    })
                    .collect();
                items.sort_by(|a, b| a.peer_device_id.as_str().cmp(b.peer_device_id.as_str()));
                Ok(ManagementResponse::EphemeralPeerEndpoints { items })
            }
            ManagementRequest::GetOrCreateDirectLinkCredentials => {
                if let Some(raw) = self
                    .credentials
                    .get_secret(CRED_KEY_DIRECT_LINK_LOCAL)
                    .await?
                {
                    if let Ok(rec) =
                        serde_json::from_slice::<LocalDirectLinkCredentialsRecord>(&raw)
                    {
                        if rec.ssid.starts_with("DIRECT-") && rec.passphrase.len() >= 8 {
                            return Ok(ManagementResponse::DirectLinkCredentials {
                                ssid: rec.ssid,
                                passphrase: rec.passphrase,
                            });
                        }
                    }
                }
                let generated = generate_direct_link_credentials();
                let encoded = serde_json::to_vec(&generated).map_err(|e| {
                    CoreError::new(
                        ErrorCode::InternalFailure,
                        format!("Failed to encode Direct Link credentials: {e}"),
                    )
                })?;
                self.credentials
                    .put_secret(CRED_KEY_DIRECT_LINK_LOCAL, &encoded)
                    .await?;
                self.emit_event("direct_link", "direct_link_credentials_created");
                Ok(ManagementResponse::DirectLinkCredentials {
                    ssid: generated.ssid,
                    passphrase: generated.passphrase,
                })
            }
            ManagementRequest::RotateDirectLinkCredentials => {
                let generated = generate_direct_link_credentials();
                let encoded = serde_json::to_vec(&generated).map_err(|e| {
                    CoreError::new(
                        ErrorCode::InternalFailure,
                        format!("Failed to encode Direct Link credentials: {e}"),
                    )
                })?;
                self.credentials
                    .put_secret(CRED_KEY_DIRECT_LINK_LOCAL, &encoded)
                    .await?;
                self.emit_event("direct_link", "direct_link_credentials_rotated");
                Ok(ManagementResponse::DirectLinkCredentials {
                    ssid: generated.ssid,
                    passphrase: generated.passphrase,
                })
            }
            ManagementRequest::SavePeerDirectCredentials {
                peer_device_id,
                ssid,
                passphrase,
            } => {
                let peer = self
                    .store
                    .get_trusted_peer(&peer_device_id)
                    .await?
                    .ok_or_else(|| {
                        CoreError::new(
                            ErrorCode::NotFound,
                            format!("Trusted peer {peer_device_id} not found"),
                        )
                    })?;
                if peer.revoked {
                    return Err(CoreError::new(
                        ErrorCode::Unauthorized,
                        format!("Trusted peer {peer_device_id} is revoked"),
                    ));
                }
                let clean_ssid = ssid.trim().to_string();
                if !clean_ssid.starts_with("DIRECT-") || clean_ssid.len() > 32 {
                    return Err(CoreError::new(
                        ErrorCode::ValidationError,
                        "Direct Link SSID must start with 'DIRECT-' and be at most 32 characters",
                    ));
                }
                if passphrase.len() < 8 || passphrase.len() > 63 {
                    return Err(CoreError::new(
                        ErrorCode::ValidationError,
                        "Direct Link passphrase must be between 8 and 63 characters",
                    ));
                }
                let record = PeerDirectCredentialsSummary {
                    peer_device_id: peer_device_id.clone(),
                    ssid: clean_ssid,
                    passphrase,
                    updated_at: Utc::now(),
                };
                let encoded = serde_json::to_vec(&record).map_err(|e| {
                    CoreError::new(
                        ErrorCode::InternalFailure,
                        format!("Failed to encode peer Direct Link credentials: {e}"),
                    )
                })?;
                self.credentials
                    .put_secret(&direct_peer_cred_key(&peer_device_id), &encoded)
                    .await?;
                self.emit_event("direct_link", "peer_direct_credentials_saved");
                Ok(ManagementResponse::PeerDirectCredentialsSaved { peer_device_id })
            }
            ManagementRequest::GetPeerDirectCredentials { peer_device_id } => {
                let peer = self.store.get_trusted_peer(&peer_device_id).await?;
                let credentials = if peer.as_ref().is_some_and(|p| !p.revoked) {
                    match self
                        .credentials
                        .get_secret(&direct_peer_cred_key(&peer_device_id))
                        .await?
                    {
                        Some(raw) => serde_json::from_slice::<PeerDirectCredentialsSummary>(&raw)
                            .ok(),
                        None => None,
                    }
                } else {
                    None
                };
                Ok(ManagementResponse::PeerDirectCredentials {
                    peer_device_id,
                    credentials,
                })
            }
            ManagementRequest::ListPeerDirectCredentialIds => {
                let peers = self.store.list_trusted_peers().await?;
                let mut items = Vec::new();
                for peer in peers {
                    if peer.revoked {
                        continue;
                    }
                    if self
                        .credentials
                        .get_secret(&direct_peer_cred_key(&peer.device_id))
                        .await?
                        .is_some()
                    {
                        items.push(peer.device_id);
                    }
                }
                Ok(ManagementResponse::PeerDirectCredentialIds { items })
            }
            ManagementRequest::AnnounceDirectPresence {
                target_host_ip,
                discovery_port,
            } => {
                let trimmed = target_host_ip.trim();
                let target_ip: IpAddr = trimmed.parse().map_err(|e| {
                    CoreError::new(
                        ErrorCode::ValidationError,
                        format!("Invalid Direct Link host IP '{trimmed}': {e}"),
                    )
                })?;
                let port = discovery_port.unwrap_or(ORCSYNC_DISCOVERY_PORT);
                if port == 0 {
                    return Err(CoreError::new(
                        ErrorCode::ValidationError,
                        "Discovery port must be greater than 0",
                    ));
                }
                let local_info = self.local_discovery_info().await.ok_or_else(|| {
                    CoreError::new(ErrorCode::InternalFailure, "Local device identity unavailable")
                })?;
                let target = SocketAddr::new(target_ip, port);
                send_unicast_discovery_beacon(target, &local_info, true).await?;
                Ok(ManagementResponse::DirectPresenceAnnounced {
                    target_addr: target.to_string(),
                })
            }
            ManagementRequest::ShutdownDaemon => {
                self.cancel_active_transfers();
                self.log_buffer.push(
                    "INFO",
                    "daemon",
                    "Received ShutdownDaemon command; shutting down cleanly",
                );
                self.log_buffer.flush();
                if let Some(flag) = self.shutdown_cancel.read().await.clone() {
                    tokio::spawn(async move {
                        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                        flag.cancel();
                    });
                }
                Ok(ManagementResponse::DaemonShuttingDown)
            }
            _ => unreachable!("non-peer request routed to dispatch_peers"),
        }
    }

    async fn split_persisted_and_ephemeral_endpoint(
        &self,
        peer_device_id: &DeviceId,
        raw_endpoint: Option<String>,
    ) -> (Option<String>, Option<SocketAddr>) {
        if let Some(ref ep) = raw_endpoint {
            if let Ok(sa) = ep.trim().parse::<SocketAddr>() {
                if is_wifi_direct_ipv4(sa.ip()) {
                    let preserved = self
                        .store
                        .get_trusted_peer(peer_device_id)
                        .await
                        .ok()
                        .flatten()
                        .and_then(|p| p.endpoint_addr)
                        .filter(|existing| {
                            existing
                                .parse::<SocketAddr>()
                                .map(|esa| !is_wifi_direct_ipv4(esa.ip()))
                                .unwrap_or(true)
                        });
                    return (preserved, Some(sa));
                }
            }
        }
        (raw_endpoint, None)
    }

    pub(crate) async fn resolve_peer_socket_addr(&self, peer_device_id: &DeviceId) -> Result<SocketAddr, CoreError> {
        let peer = self
            .store
            .get_trusted_peer(peer_device_id)
            .await?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::NotFound,
                    format!("Trusted peer {peer_device_id} not found"),
                )
            })?;
        if !peer.revoked {
            if let Some(ephemeral) = self
                .ephemeral_peer_endpoints
                .read()
                .await
                .get(peer_device_id)
                .copied()
            {
                return Ok(ephemeral);
            }
        }
        let addr_str = peer.endpoint_addr.ok_or_else(|| {
            CoreError::new(
                ErrorCode::PeerUnavailable,
                format!("Trusted peer {peer_device_id} has no configured endpoint_addr"),
            )
        })?;
        addr_str.parse().map_err(|e| {
            CoreError::new(
                ErrorCode::ValidationError,
                format!("Invalid peer endpoint address '{addr_str}': {e}"),
            )
        })
    }
}
