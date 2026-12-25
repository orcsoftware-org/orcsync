use super::progress::{short_file_name, ActiveTransferGuard, ActiveTransferTracker};
use super::{configure_tcp_socket_keepalive, TransferEngine, TransferFaultInjection};
use crate::archive::{ArchiveManager, ManifestAdmissionOutcome};
use crate::contracts::{
    AutoActivationOutcome, ContractManager, ReceivingCapabilityManifest, TargetOperationalStatus,
};
use crate::discovery::{is_wifi_direct_ipv4, EphemeralPeerEndpoints};
use crate::domain::{
    ContractId, ContractState, CoreError, DeliveryId, DeviceId, ErrorCode, PeerReachabilityState,
    SessionId,
};
use crate::management::{CoreEventPayload, EventHub};
use crate::scheduler::PeerReachabilityTracker;
use crate::identity::{
    compute_sas_code, extract_peer_cert_fingerprint, extract_peer_cert_pem, DeviceIdentity,
    IdentityManager, PairingSessionManager, PendingPairingMode, PendingPairingRequest,
    PendingPairingStatus,
};
use crate::migration::{IncomingSessionGuard, MigrationCoordinator};
use crate::persistence::{PersistenceStore, StoredContractRevision};
use crate::platform::CancellationFlag;
use crate::protocol::{
    read_frame, write_frame, ContractStateSummary, PeerRequest, PeerResponse,
    PendingRefreshNotice, RefreshItemDescriptor, DEFAULT_TRANSFER_CHUNK_BYTES,
    STREAM_IO_BUFFER_BYTES,
};
use chrono::Utc;
use std::collections::{BTreeSet, HashMap};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::RwLock;
use tokio_rustls::TlsAcceptor;

/// Target peer mTLS server handling capability queries, contract negotiation, and source-initiated ingestion (Section 13).
#[derive(Clone)]
pub struct PeerTargetServer {
    target_device_id: DeviceId,
    shared_identity: Option<Arc<RwLock<DeviceIdentity>>>,
    store: PersistenceStore,
    identity_mgr: Arc<IdentityManager>,
    archive: ArchiveManager,
    capabilities: Arc<RwLock<ReceivingCapabilityManifest>>,
    min_free_bytes: u64,
    fault_injection: Arc<RwLock<Option<TransferFaultInjection>>>,
    active_transfers: Arc<ActiveTransferTracker>,
    pairing_sessions: Option<Arc<PairingSessionManager>>,
    migration_coordinator: MigrationCoordinator,
    transfer_engine: Option<Arc<TransferEngine>>,
    ephemeral_peer_endpoints: Option<EphemeralPeerEndpoints>,
    event_hub: Option<Arc<EventHub>>,
    reachability_tracker: Option<Arc<PeerReachabilityTracker>>,
}

impl PeerTargetServer {
    pub fn new(
        target_device_id: DeviceId,
        store: PersistenceStore,
        identity_mgr: Arc<IdentityManager>,
        archive: ArchiveManager,
        capabilities: ReceivingCapabilityManifest,
        min_free_bytes: u64,
    ) -> Self {
        let migration_coordinator = archive.migration_coordinator().clone();
        Self {
            target_device_id,
            shared_identity: None,
            store,
            identity_mgr,
            archive,
            capabilities: Arc::new(RwLock::new(capabilities)),
            min_free_bytes,
            fault_injection: Arc::new(RwLock::new(None)),
            active_transfers: Arc::new(ActiveTransferTracker::new()),
            pairing_sessions: None,
            migration_coordinator,
            transfer_engine: None,
            ephemeral_peer_endpoints: None,
            event_hub: None,
            reachability_tracker: None,
        }
    }

    pub fn with_event_hub(mut self, event_hub: Arc<EventHub>) -> Self {
        self.event_hub = Some(event_hub);
        self
    }

    pub fn with_reachability_tracker(
        mut self,
        tracker: Arc<PeerReachabilityTracker>,
    ) -> Self {
        self.reachability_tracker = Some(tracker);
        self
    }

    fn emit_event(&self, kind: &str, summary: &str, payload: CoreEventPayload) {
        if let Some(ref hub) = self.event_hub {
            let _ = hub.emit(kind, summary, payload);
        }
    }

    async fn emit_feed_updated(&self) {
        if self.event_hub.is_none() {
            return;
        }
        let open_count = self
            .store
            .count_open_sync_feed_attention()
            .await
            .unwrap_or(0);
        self.emit_event(
            "feed",
            "sync_feed_updated",
            CoreEventPayload::SyncFeedUpdated {
                latest_seq: None,
                open_attention_count: open_count,
            },
        );
    }

    pub fn with_shared_identity(mut self, identity: Arc<RwLock<DeviceIdentity>>) -> Self {
        self.shared_identity = Some(identity);
        self
    }

    async fn local_device_id(&self) -> DeviceId {
        if let Some(ref lock) = self.shared_identity {
            lock.read().await.metadata.device_id.clone()
        } else {
            self.target_device_id.clone()
        }
    }

    pub fn with_active_transfers(mut self, tracker: Arc<ActiveTransferTracker>) -> Self {
        self.active_transfers = tracker;
        self
    }

    pub fn with_pairing_sessions(mut self, sessions: Arc<PairingSessionManager>) -> Self {
        self.pairing_sessions = Some(sessions);
        self
    }

    pub fn with_migration_coordinator(mut self, coordinator: MigrationCoordinator) -> Self {
        self.migration_coordinator = coordinator;
        self
    }

    pub fn with_transfer_engine(mut self, engine: Arc<TransferEngine>) -> Self {
        self.transfer_engine = Some(engine);
        self
    }

    pub fn with_ephemeral_peer_endpoints(mut self, endpoints: EphemeralPeerEndpoints) -> Self {
        self.ephemeral_peer_endpoints = Some(endpoints);
        self
    }

    pub fn active_transfers(&self) -> &Arc<ActiveTransferTracker> {
        &self.active_transfers
    }

    pub async fn set_fault_injection(&self, fault: Option<TransferFaultInjection>) {
        *self.fault_injection.write().await = fault;
    }

    pub async fn update_capabilities(
        &self,
        new_caps: ReceivingCapabilityManifest,
    ) -> Result<Vec<ContractId>, CoreError> {
        *self.capabilities.write().await = new_caps.clone();
        let cm = ContractManager::new(self.store.clone());
        cm.revalidate_contracts_against_capabilities(&new_caps)
            .await
    }

    /// Starts an mTLS listener on `bind_addr` (e.g. `127.0.0.1:0`) and returns the bound `SocketAddr` and a join handle.
    pub async fn spawn_listener(
        &self,
        identity: &DeviceIdentity,
        bind_addr: SocketAddr,
        cancel: CancellationFlag,
    ) -> Result<(SocketAddr, tokio::task::JoinHandle<()>), CoreError> {
        // Validate TLS config once at startup
        let _ = self.identity_mgr.build_mtls_server_config(identity).await?;
        let listener = TcpListener::bind(bind_addr).await?;
        let local_addr = listener.local_addr()?;
        let server = self.clone();
        let identity_clone = identity.clone();

        let handle = tokio::spawn(async move {
            loop {
                let accept_res = tokio::select! {
                    biased;
                    _ = cancel.cancelled() => break,
                    res = listener.accept() => res,
                };
                let Ok((tcp, peer_addr)) = accept_res else {
                    continue;
                };
                configure_tcp_socket_keepalive(&tcp);
                let srv = server.clone();
                let id_fallback = identity_clone.clone();
                tokio::spawn(async move {
                    let id_for_conn = if let Some(ref lock) = srv.shared_identity {
                        lock.read().await.clone()
                    } else {
                        id_fallback
                    };
                    let cfg_res = if srv.pairing_sessions.is_some() {
                        srv.identity_mgr
                            .build_pairing_aware_server_config(&id_for_conn)
                            .await
                    } else {
                        srv.identity_mgr
                            .build_mtls_server_config(&id_for_conn)
                            .await
                    };
                    if let Ok(server_cfg) = cfg_res {
                        let acc = TlsAcceptor::from(server_cfg);
                        if let Ok(Ok(tls_stream)) =
                            tokio::time::timeout(Duration::from_secs(10), acc.accept(tcp)).await
                        {
                            let _ = srv
                                .handle_connection(tls_stream, peer_addr, &id_for_conn)
                                .await;
                        }
                    }
                });
            }
        });

        Ok((local_addr, handle))
    }

    async fn handle_untrusted_pairing_connection(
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

    async fn handle_connection(
        &self,
        mut stream: tokio_rustls::server::TlsStream<TcpStream>,
        remote_tcp_addr: SocketAddr,
        local_identity: &DeviceIdentity,
    ) -> Result<(), CoreError> {
        // Identify peer device from TLS client certificate
        let (peer_fp, peer_cert_pem) = {
            let (_, server_conn) = stream.get_ref();
            let fp = extract_peer_cert_fingerprint(server_conn, &()).ok_or_else(|| {
                CoreError::new(ErrorCode::Unauthorized, "Missing client peer certificate")
            })?;
            let pem = extract_peer_cert_pem(server_conn).ok_or_else(|| {
                CoreError::new(ErrorCode::Unauthorized, "Missing client peer certificate PEM")
            })?;
            (fp, pem)
        };
        let trusted_peers = self.store.list_trusted_peers().await?;
        let Some(authenticated_peer) = trusted_peers
            .into_iter()
            .find(|p| !p.revoked && p.cert_fingerprint_blake3.eq_ignore_ascii_case(&peer_fp))
        else {
            return self
                .handle_untrusted_pairing_connection(
                    stream,
                    remote_tcp_addr,
                    local_identity,
                    peer_fp,
                    peer_cert_pem,
                )
                .await;
        };

        let reachability = if is_wifi_direct_ipv4(remote_tcp_addr.ip()) {
            PeerReachabilityState::OnlineDirect
        } else {
            PeerReachabilityState::OnlineWifi
        };
        if let Some(ref tracker) = self.reachability_tracker {
            tracker.record_verified_online(
                &authenticated_peer.device_id,
                reachability,
                authenticated_peer.endpoint_addr.clone(),
            );
        } else {
            self.emit_event(
                "peer",
                "peer_verified_inbound_mtls",
                CoreEventPayload::PeerReachabilityChanged {
                    peer_device_id: authenticated_peer.device_id.clone(),
                    reachability,
                    endpoint_addr: authenticated_peer.endpoint_addr.clone(),
                    last_verified_at: Some(Utc::now()),
                },
            );
        }

        let mut active_session: Option<(SessionId, ContractId, u64)> = None;
        let mut _incoming_session_guard: Option<IncomingSessionGuard> = None;
        let mut session_cancel: Option<CancellationFlag> = None;
        let mut offered_deliveries: BTreeSet<DeliveryId> = BTreeSet::new();
        let mut offered_meta: HashMap<DeliveryId, (String, u64)> = HashMap::new();
        let mut download_guard: Option<ActiveTransferGuard> = None;
        let mut session_committed_files: u64 = 0;
        let mut session_committed_bytes: u64 = 0;
        let mut session_sample_files: Vec<String> = Vec::new();
        let mut session_recorded: bool = false;
        let mut stream_buf = vec![0u8; STREAM_IO_BUFFER_BYTES];

        while let Some(req) = read_frame::<_, PeerRequest>(&mut stream).await? {
            // Re-verify peer trust on every request in case trust was revoked mid-session (Section 13)
            let fresh_peer = self
                .store
                .get_trusted_peer(&authenticated_peer.device_id)
                .await?;
            if fresh_peer.map(|p| p.revoked).unwrap_or(true) {
                write_frame(
                    &mut stream,
                    &PeerResponse::Error {
                        error: CoreError::new(ErrorCode::Revoked, "Peer trust revoked"),
                    },
                )
                .await?;
                break;
            }

            match req {
                PeerRequest::GetCapabilities => {
                    let caps = self.capabilities.read().await.clone();
                    let avail = self
                        .archive
                        .target_adapter()
                        .available_space_bytes()
                        .await
                        .ok()
                        .flatten();
                    write_frame(
                        &mut stream,
                        &PeerResponse::Capabilities {
                            target_device_id: self.local_device_id().await,
                            manifest: caps,
                            operational_status: TargetOperationalStatus {
                                available_capacity_bytes: avail,
                                temporarily_paused_background: false,
                            },
                        },
                    )
                    .await?;
                }
                PeerRequest::SubmitContractProposal { proposal } => {
                    if proposal.source_device_id != authenticated_peer.device_id
                        || proposal.target_device_id != self.local_device_id().await
                    {
                        write_frame(
                            &mut stream,
                            &PeerResponse::Error {
                                error: CoreError::new(
                                    ErrorCode::Unauthorized,
                                    "Proposal participant device IDs do not match authenticated session",
                                ),
                            },
                        )
                        .await?;
                        continue;
                    }
                    match proposal.validate_proposal() {
                        Ok(()) => {
                            let now = Utc::now();
                            let digest = proposal.canonical_digest()?;
                            let stored = StoredContractRevision {
                                contract_id: proposal.contract_id.clone(),
                                revision: proposal.revision,
                                source_device_id: proposal.source_device_id.clone(),
                                target_device_id: proposal.target_device_id.clone(),
                                document_json: proposal.canonical_json()?,
                                document_digest: digest.clone(),
                                state: ContractState::Proposed,
                                source_approved_at: Some(now),
                                target_approved_at: None,
                                source_confirmed_at: None,
                                activated_at_seq_no: 0,
                                updated_at: now,
                                local_alias: None,
                            };
                            self.store.upsert_contract_revision(&stored).await?;
                            let mapping_label =
                                proposal.source_mappings.first().map(|m| m.label.clone());
                            let _ = self
                                .store
                                .record_sync_feed_event(&crate::persistence::NewSyncFeedEvent {
                                    event_kind: "proposal_incoming".to_string(),
                                    direction: crate::domain::SyncFeedDirection::Incoming,
                                    severity: crate::domain::SyncFeedSeverity::Warning,
                                    action_state: crate::domain::SyncFeedActionState::Open,
                                    dedup_key: Some(format!(
                                        "proposal:{}",
                                        proposal.contract_id.as_str()
                                    )),
                                    peer_device_id: Some(proposal.source_device_id.clone()),
                                    contract_id: Some(proposal.contract_id.clone()),
                                    mapping_label: mapping_label.clone(),
                                    title: format!(
                                        "Invited to receive \"{}\"",
                                        mapping_label.as_deref().unwrap_or("Folder")
                                    ),
                                    detail: Some(
                                        "Pick a destination folder to start receiving.".to_string(),
                                    ),
                                    payload_json: serde_json::json!({
                                        "contract_id": proposal.contract_id.as_str(),
                                        "revision": proposal.revision,
                                    })
                                    .to_string(),
                                })
                                .await;
                            self.emit_event(
                                "contract",
                                "proposal_received",
                                CoreEventPayload::ContractsChanged {
                                    contract_id: Some(proposal.contract_id.clone()),
                                    reason: "proposal_received".to_string(),
                                },
                            );
                            self.emit_feed_updated().await;
                            write_frame(
                                &mut stream,
                                &PeerResponse::ContractProposalRecorded {
                                    contract_id: proposal.contract_id,
                                    revision: proposal.revision,
                                    digest,
                                },
                            )
                            .await?;
                        }
                        Err(error) => {
                            write_frame(&mut stream, &PeerResponse::Error { error }).await?;
                        }
                    }
                }
                PeerRequest::FetchContractRevision {
                    contract_id,
                    revision,
                } => {
                    match self.store.get_contract_revision(&contract_id, revision).await {
                        Ok(Some(stored)) => {
                            if stored.source_device_id != authenticated_peer.device_id
                                && stored.target_device_id != authenticated_peer.device_id
                            {
                                write_frame(
                                    &mut stream,
                                    &PeerResponse::Error {
                                        error: CoreError::new(
                                            ErrorCode::Unauthorized,
                                            "Not a participant in requested contract",
                                        ),
                                    },
                                )
                                .await?;
                                continue;
                            }
                            match ContractManager::parse_stored_document(&stored) {
                                Ok(doc) => {
                                    // Only include an informational layout preview if the receiver explicitly enabled opt-in sharing!
                                    let shared_layout_preview = if stored.target_device_id
                                        == self.local_device_id().await
                                    {
                                        if let Ok(policies) = self
                                            .store
                                            .list_contract_local_routing_policies(
                                                &stored.contract_id,
                                            )
                                            .await
                                        {
                                            policies
                                                .into_iter()
                                                .find(|p| p.share_layout_preview_with_sender)
                                                .map(|p| p.routing_rule.template)
                                        } else {
                                            None
                                        }
                                    } else {
                                        None
                                    };
                                    write_frame(
                                        &mut stream,
                                        &PeerResponse::ContractRevisionState {
                                            contract_id: stored.contract_id,
                                            revision: stored.revision,
                                            state: stored.state,
                                            document: doc,
                                            digest: stored.document_digest,
                                            shared_layout_preview,
                                        },
                                    )
                                    .await?;
                                }
                                Err(error) => {
                                    write_frame(&mut stream, &PeerResponse::Error { error }).await?;
                                }
                            }
                        }
                        Ok(None) => {
                            if let Ok(Some(tombstone)) = self
                                .store
                                .get_contract_tombstone(&contract_id, revision)
                                .await
                            {
                                if tombstone.source_device_id == authenticated_peer.device_id
                                    || tombstone.target_device_id == authenticated_peer.device_id
                                {
                                    let code = if tombstone.terminal_state == ContractState::Revoked {
                                        ErrorCode::Revoked
                                    } else {
                                        ErrorCode::ContractMismatch
                                    };
                                    write_frame(
                                        &mut stream,
                                        &PeerResponse::Error {
                                            error: CoreError::new(
                                                code,
                                                format!(
                                                    "Contract revision was {} and removed on peer",
                                                    tombstone.terminal_state.as_str()
                                                ),
                                            ),
                                        },
                                    )
                                    .await?;
                                    continue;
                                }
                            }
                            write_frame(
                                &mut stream,
                                &PeerResponse::Error {
                                    error: CoreError::new(
                                        ErrorCode::NotFound,
                                        "Contract revision not found on peer",
                                    ),
                                },
                            )
                            .await?;
                        }
                        Err(error) => {
                            write_frame(&mut stream, &PeerResponse::Error { error }).await?;
                        }
                    }
                }
                PeerRequest::NotifyContractState {
                    contract_id,
                    revision,
                    state,
                } => {
                    let _gate = self.archive.commit_revocation_gate().lock().await;
                    let cm = ContractManager::new(self.store.clone());
                    match cm
                        .apply_remote_terminal_state(
                            &contract_id,
                            revision,
                            &authenticated_peer.device_id,
                            state,
                            authenticated_peer.device_id.as_str(),
                        )
                        .await
                    {
                        Ok(_) => {
                            self.emit_event(
                                "contract",
                                "contract_state_notified",
                                CoreEventPayload::ContractsChanged {
                                    contract_id: Some(contract_id.clone()),
                                    reason: "contract_state_notified".to_string(),
                                },
                            );
                            self.emit_feed_updated().await;
                            write_frame(
                                &mut stream,
                                &PeerResponse::ContractStateAcknowledged {
                                    contract_id,
                                    revision,
                                    state,
                                },
                            )
                            .await?;
                        }
                        Err(error) => {
                            write_frame(&mut stream, &PeerResponse::Error { error }).await?;
                        }
                    }
                }
                PeerRequest::ReconcileContracts {
                    contracts,
                    sender_peer_port,
                    direct_link_credentials,
                } => {
                    // 0. Passive address learning: update mTLS-authenticated peer's live IP:port
                    // Guard Wi-Fi Direct (`192.168.49.0/24`) addresses into ephemeral routing only
                    // so Direct Link sessions never clobber persisted home-Wi-Fi endpoints.
                    if let Some(port) = sender_peer_port.filter(|&p| p > 0) {
                        if is_wifi_direct_ipv4(remote_tcp_addr.ip()) {
                            if let Some(ref ephemeral) = self.ephemeral_peer_endpoints {
                                if let Ok(Some(peer_rec)) = self
                                    .store
                                    .get_trusted_peer(&authenticated_peer.device_id)
                                    .await
                                {
                                    if !peer_rec.revoked {
                                        let observed_sock =
                                            SocketAddr::new(remote_tcp_addr.ip(), port);
                                        ephemeral
                                            .write()
                                            .await
                                            .insert(authenticated_peer.device_id.clone(), observed_sock);
                                    }
                                }
                            }
                        } else {
                            let observed = format!("{}:{}", remote_tcp_addr.ip(), port);
                            if let Ok(Some(mut peer_rec)) = self
                                .store
                                .get_trusted_peer(&authenticated_peer.device_id)
                                .await
                            {
                                if !peer_rec.revoked
                                    && peer_rec.endpoint_addr.as_deref() != Some(observed.as_str())
                                {
                                    peer_rec.endpoint_addr = Some(observed);
                                    let _ = self.store.upsert_trusted_peer(&peer_rec).await;
                                }
                            }
                        }
                    }

                    // 0b. Bidirectional Direct Link credential exchange over pinned mTLS (ADR-0005):
                    // Save authenticated peer's Direct Link credentials so either phone can become
                    // Host with 1-tap reconnect after a single QR scan (or normal Wi-Fi pairing).
                    if let Some(ref peer_direct_creds) = direct_link_credentials {
                        let _ = crate::management::handlers_peers::save_peer_direct_link_credentials_if_changed(
                            self.identity_mgr.credentials().as_ref(),
                            &authenticated_peer.device_id,
                            peer_direct_creds,
                        )
                        .await;
                    }
                    let local_direct_creds = crate::management::handlers_peers::load_local_direct_link_credentials(
                        self.identity_mgr.credentials().as_ref(),
                        cfg!(target_os = "android"),
                    )
                    .await
                    .ok()
                    .flatten();

                    // 1. Apply any authoritative terminal states reported by the authenticated peer
                    let cm = ContractManager::new(self.store.clone());
                    for remote in &contracts {
                        if matches!(remote.state, ContractState::Revoked | ContractState::Rejected) {
                            let _gate = self.archive.commit_revocation_gate().lock().await;
                            let _ = cm
                                .apply_remote_terminal_state(
                                    &remote.contract_id,
                                    remote.revision,
                                    &authenticated_peer.device_id,
                                    remote.state,
                                    authenticated_peer.device_id.as_str(),
                                )
                                .await;
                        }
                    }

                    // 2. Reply with all local contracts + tombstones shared with this peer
                    let mut local_states = Vec::new();
                    if let Ok(revs) = self
                        .store
                        .list_contract_revisions_for_peer(&authenticated_peer.device_id)
                        .await
                    {
                        for rev in revs {
                            local_states.push(ContractStateSummary {
                                contract_id: rev.contract_id,
                                revision: rev.revision,
                                state: rev.state,
                                document_digest: rev.document_digest,
                            });
                        }
                    }
                    if let Ok(tombstones) = self
                        .store
                        .list_contract_tombstones_for_peer(&authenticated_peer.device_id)
                        .await
                    {
                        for t in tombstones {
                            local_states.push(ContractStateSummary {
                                contract_id: t.contract_id,
                                revision: t.revision,
                                state: t.terminal_state,
                                document_digest: t.document_digest,
                            });
                        }
                    }

                    // 3. Include any queued receiver-initiated refresh requests targeting this sender
                    //    so offline/Android senders pick them up automatically on Wi-Fi reconnect (ADR-0002 D5.2 Step 4).
                    let mut pending_refresh_requests = Vec::new();
                    if let Ok(queued) = self
                        .store
                        .list_queued_refresh_requests_for_peer(&authenticated_peer.device_id)
                        .await
                    {
                        for (req, items) in queued {
                            if let Ok(Some(rev)) = self
                                .store
                                .get_contract_revision(&req.contract_id, req.contract_revision)
                                .await
                            {
                                let missing_items = items
                                    .into_iter()
                                    .filter(|i| {
                                        !matches!(
                                            i.state,
                                            crate::domain::RefreshItemState::Refreshed
                                        )
                                    })
                                    .map(|i| RefreshItemDescriptor {
                                        original_delivery_id: i.original_delivery_id,
                                        mapping_id: i.mapping_id,
                                        archive_entry_id: i.archive_entry_id,
                                        expected_content_digest: i.expected_content_digest,
                                        expected_byte_len: i.expected_byte_len,
                                    })
                                    .collect::<Vec<_>>();
                                if !missing_items.is_empty() {
                                    pending_refresh_requests.push(PendingRefreshNotice {
                                        refresh_request_id: req.refresh_request_id,
                                        contract_id: req.contract_id,
                                        contract_revision: req.contract_revision,
                                        contract_digest: rev.document_digest,
                                        missing_items,
                                    });
                                }
                            }
                        }
                    }

                    write_frame(
                        &mut stream,
                        &PeerResponse::ReconcileContractsResult {
                            contracts: local_states,
                            pending_refresh_requests,
                            direct_link_credentials: local_direct_creds,
                        },
                    )
                    .await?;
                }
                PeerRequest::RequestContractRefresh {
                    refresh_request_id,
                    contract_id,
                    contract_revision,
                    contract_digest,
                    missing_items,
                } => {
                    let Some(ref transfer_engine) = self.transfer_engine else {
                        write_frame(
                            &mut stream,
                            &PeerResponse::Error {
                                error: CoreError::new(
                                    ErrorCode::UnsupportedCapability,
                                    "Sender refresh fulfillment is not enabled on this peer",
                                ),
                            },
                        )
                        .await?;
                        continue;
                    };
                    match transfer_engine
                        .assess_refresh_request_as_sender(
                            &authenticated_peer.device_id,
                            &refresh_request_id,
                            &contract_id,
                            contract_revision,
                            &contract_digest,
                            &missing_items,
                        )
                        .await
                    {
                        Ok((report, prepared)) => {
                            write_frame(&mut stream, &report).await?;
                            if !prepared.is_empty() {
                                // Resolve receiver's mTLS listening address from trusted_peers
                                let receiver_addr_opt = self
                                    .store
                                    .get_trusted_peer(&authenticated_peer.device_id)
                                    .await
                                    .ok()
                                    .flatten()
                                    .and_then(|p| p.endpoint_addr)
                                    .and_then(|s| s.parse::<SocketAddr>().ok());
                                if let Some(receiver_addr) = receiver_addr_opt {
                                    let engine = transfer_engine.clone();
                                    let id_mgr = self.identity_mgr.clone();
                                    let local_id = local_identity.clone();
                                    let peer_id = authenticated_peer.device_id.clone();
                                    tokio::spawn(async move {
                                        if let Err(err) = engine
                                            .run_refresh_mtls_delivery_session(
                                                &id_mgr,
                                                &local_id,
                                                &peer_id,
                                                receiver_addr,
                                                &prepared,
                                                &CancellationFlag::new(),
                                            )
                                            .await
                                        {
                                            tracing::warn!(
                                                peer_id = %peer_id,
                                                error = %err.message,
                                                "Background sender refresh delivery session failed"
                                            );
                                        }
                                    });
                                }
                            }
                        }
                        Err(error) => {
                            write_frame(&mut stream, &PeerResponse::Error { error }).await?;
                        }
                    }
                }
                PeerRequest::ConfirmContractRevision {
                    contract_id,
                    revision,
                    confirmed_digest,
                } => {
                    let cm = ContractManager::new(self.store.clone());
                    match cm
                        .target_activate_confirmed_revision(
                            &contract_id,
                            revision,
                            &confirmed_digest,
                            authenticated_peer.device_id.as_str(),
                        )
                        .await
                    {
                        Ok(stored) => {
                            write_frame(
                                &mut stream,
                                &PeerResponse::ContractRevisionActivated {
                                    contract_id: stored.contract_id,
                                    revision: stored.revision,
                                    digest: stored.document_digest,
                                },
                            )
                            .await?;
                        }
                        Err(error) => {
                            write_frame(&mut stream, &PeerResponse::Error { error }).await?;
                        }
                    }
                }
                PeerRequest::PushTargetApproval {
                    completed_document,
                    target_digest,
                    ..
                } => {
                    if completed_document.target_device_id != authenticated_peer.device_id
                        || completed_document.source_device_id != self.local_device_id().await
                    {
                        write_frame(
                            &mut stream,
                            &PeerResponse::Error {
                                error: CoreError::new(
                                    ErrorCode::Unauthorized,
                                    "Target approval device IDs do not match authenticated session",
                                ),
                            },
                        )
                        .await?;
                        continue;
                    }
                    let cm = ContractManager::new(self.store.clone());
                    let caps = self.capabilities.read().await.clone();
                    match cm
                        .source_process_target_approval(
                            &completed_document,
                            &target_digest,
                            &caps,
                            authenticated_peer.device_id.as_str(),
                        )
                        .await
                    {
                        Ok(AutoActivationOutcome::Activated(stored)) => {
                            if let Some(ref te) = self.transfer_engine {
                                let _ = te
                                    .capture_activation_baseline_if_needed(
                                        &stored.contract_id,
                                        stored.revision,
                                        &CancellationFlag::new(),
                                    )
                                    .await;
                            }
                            self.emit_event(
                                "contract",
                                "contract_activated_by_target",
                                CoreEventPayload::ContractsChanged {
                                    contract_id: Some(stored.contract_id.clone()),
                                    reason: "contract_activated_by_target".to_string(),
                                },
                            );
                            self.emit_feed_updated().await;
                            write_frame(
                                &mut stream,
                                &PeerResponse::TargetApprovalOutcome {
                                    contract_id: stored.contract_id,
                                    revision: stored.revision,
                                    activated: true,
                                    confirmed_digest: Some(stored.document_digest),
                                    state: stored.state,
                                },
                            )
                            .await?;
                        }
                        Ok(AutoActivationOutcome::NeedsConfirmation(stored)) => {
                            self.emit_event(
                                "contract",
                                "contract_needs_confirmation",
                                CoreEventPayload::ContractsChanged {
                                    contract_id: Some(stored.contract_id.clone()),
                                    reason: "contract_needs_confirmation".to_string(),
                                },
                            );
                            self.emit_feed_updated().await;
                            write_frame(
                                &mut stream,
                                &PeerResponse::TargetApprovalOutcome {
                                    contract_id: stored.contract_id,
                                    revision: stored.revision,
                                    activated: false,
                                    confirmed_digest: None,
                                    state: stored.state,
                                },
                            )
                            .await?;
                        }
                        Err(error) => {
                            write_frame(&mut stream, &PeerResponse::Error { error }).await?;
                        }
                    }
                }
                PeerRequest::BeginIngestionSession {
                    contract_id,
                    contract_revision,
                    contract_digest,
                } => {
                    match self
                        .validate_session_admission(
                            &authenticated_peer.device_id,
                            &contract_id,
                            contract_revision,
                            &contract_digest,
                        )
                        .await
                    {
                        Ok(()) => {
                            let session_id = SessionId::generate();
                            let new_session_cancel = CancellationFlag::new();
                            // Release previous session guard first if switching contracts on same socket.
                            let _ = _incoming_session_guard.take();
                            match self
                                .migration_coordinator
                                .register_incoming_session(
                                    contract_id.clone(),
                                    session_id.clone(),
                                    new_session_cancel.clone(),
                                )
                                .await
                            {
                                Ok(guard) => {
                                    if let Some((_, prev_cid, _)) = active_session.take() {
                                        if !session_recorded {
                                            let _ = self
                                                .store
                                                .record_receive_session_progress(
                                                    &prev_cid,
                                                    0,
                                                    Utc::now(),
                                                )
                                                .await;
                                        }
                                    }
                                    _incoming_session_guard = Some(guard);
                                    session_cancel = Some(new_session_cancel);
                                    active_session =
                                        Some((session_id.clone(), contract_id, contract_revision));
                                    offered_deliveries.clear();
                                    offered_meta.clear();
                                    download_guard = None;
                                    session_committed_files = 0;
                                    session_committed_bytes = 0;
                                    session_sample_files.clear();
                                    session_recorded = false;
                                    write_frame(
                                        &mut stream,
                                        &PeerResponse::IngestionSessionAdmitted { session_id },
                                    )
                                    .await?;
                                }
                                Err(error) => {
                                    write_frame(&mut stream, &PeerResponse::Error { error })
                                        .await?;
                                }
                            }
                        }
                        Err(error) => {
                            write_frame(&mut stream, &PeerResponse::Error { error }).await?;
                        }
                    }
                }
                PeerRequest::OfferManifests {
                    session_id,
                    manifests,
                } => {
                    let Some((ref active_sid, ref active_cid, active_rev)) = active_session else {
                        write_frame(
                            &mut stream,
                            &PeerResponse::Error {
                                error: CoreError::new(
                                    ErrorCode::ValidationError,
                                    "No active ingestion session",
                                ),
                            },
                        )
                        .await?;
                        continue;
                    };
                    if &session_id != active_sid {
                        write_frame(
                            &mut stream,
                            &PeerResponse::Error {
                                error: CoreError::new(
                                    ErrorCode::ValidationError,
                                    "Session ID mismatch",
                                ),
                            },
                        )
                        .await?;
                        continue;
                    }

                    if session_cancel.as_ref().is_some_and(|c| c.is_cancelled()) {
                        write_frame(
                            &mut stream,
                            &PeerResponse::Error {
                                error: CoreError::new(
                                    ErrorCode::UnavailableSource,
                                    "Target destination migration in progress; retry shortly",
                                ),
                            },
                        )
                        .await?;
                        break;
                    }
                    let mut fatal_err = None;
                    for m in &manifests {
                        if m.source_device_id != authenticated_peer.device_id
                            || &m.contract_id != active_cid
                            || m.contract_revision != active_rev
                        {
                            fatal_err = Some(CoreError::new(
                                ErrorCode::ContractMismatch,
                                "Manifest contract/device identity does not match admitted session",
                            ));
                            break;
                        }
                    }

                    if let Some(error) = fatal_err {
                        write_frame(&mut stream, &PeerResponse::Error { error }).await?;
                    } else {
                        match self
                            .archive
                            .admit_delivery_offers_batch(&manifests, self.min_free_bytes)
                            .await
                        {
                            Ok(outcomes) => {
                                let mut added_files = 0u64;
                                let mut added_bytes = 0u64;
                                for (m, (_, outcome)) in manifests.iter().zip(outcomes.iter()) {
                                    if let ManifestAdmissionOutcome::AcceptedForTransfer {
                                        resume_offset,
                                        ..
                                    } = outcome
                                    {
                                        offered_deliveries.insert(m.delivery_id.clone());
                                        offered_meta.insert(
                                            m.delivery_id.clone(),
                                            (short_file_name(&m.source_relative_path), m.byte_len),
                                        );
                                        added_files += 1;
                                        added_bytes = added_bytes
                                            .saturating_add(m.byte_len.saturating_sub(*resume_offset));
                                    }
                                }
                                if added_files > 0 {
                                    if let Some(ref g) = download_guard {
                                        g.add_batch_totals(added_files, added_bytes);
                                    } else {
                                        download_guard = Some(self.active_transfers.begin(
                                            "downloading",
                                            active_cid.clone(),
                                            active_rev,
                                            authenticated_peer.device_id.clone(),
                                            added_files,
                                            added_bytes,
                                        ));
                                    }
                                }
                                write_frame(
                                    &mut stream,
                                    &PeerResponse::ManifestAdmissionReport { outcomes },
                                )
                                .await?;
                            }
                            Err(error) => {
                                tracing::warn!(
                                    code = ?error.code,
                                    message = %error.message,
                                    "Incoming OfferManifests failed"
                                );
                                write_frame(&mut stream, &PeerResponse::Error { error }).await?;
                            }
                        }
                    }
                }
                PeerRequest::StreamDelivery {
                    session_id,
                    delivery_id,
                    offset,
                    byte_len,
                } => {
                    let Some((ref active_sid, _, _)) = active_session else {
                        write_frame(
                            &mut stream,
                            &PeerResponse::Error {
                                error: CoreError::new(
                                    ErrorCode::ValidationError,
                                    "No active ingestion session",
                                ),
                            },
                        )
                        .await?;
                        break;
                    };
                    if &session_id != active_sid || !offered_deliveries.contains(&delivery_id) {
                        write_frame(
                            &mut stream,
                            &PeerResponse::Error {
                                error: CoreError::new(
                                    ErrorCode::ValidationError,
                                    "StreamDelivery delivery_id was not offered in this session",
                                ),
                            },
                        )
                        .await?;
                        break;
                    }

                    let (target_adapter, mut staging_rec, mut open_file) = match self
                        .archive
                        .prepare_staging_stream(&delivery_id, offset, byte_len)
                        .await
                    {
                        Ok(res) => res,
                        Err(error) => {
                            tracing::warn!(
                                code = ?error.code,
                                message = %error.message,
                                "Incoming StreamDelivery staging setup failed"
                            );
                            write_frame(&mut stream, &PeerResponse::Error { error }).await?;
                            // Stream position is now desynchronized because raw bytes follow; close cleanly.
                            break;
                        }
                    };

                    let file_name = offered_meta
                        .get(&delivery_id)
                        .map(|(n, _)| n.clone())
                        .unwrap_or_else(|| short_file_name(&staging_rec.source_relative_path));
                    if let Some(ref g) = download_guard {
                        g.start_file(file_name, staging_rec.byte_len, offset);
                    }

                    let mut remaining = byte_len;
                    let mut write_offset = offset;
                    let drop_after_first = *self.fault_injection.read().await
                        == Some(TransferFaultInjection::DropConnectionAfterFirstChunk);
                    let mut stream_err: Option<CoreError> = None;

                    while remaining > 0 {
                        let max_read = if drop_after_first {
                            let to_drop_boundary = (DEFAULT_TRANSFER_CHUNK_BYTES as u64)
                                .saturating_sub(write_offset.saturating_sub(offset));
                            (remaining.min(to_drop_boundary.max(1)) as usize).min(stream_buf.len())
                        } else {
                            (remaining as usize).min(stream_buf.len())
                        };
                        let n = match stream.read(&mut stream_buf[..max_read]).await {
                            Ok(0) => {
                                stream_err = Some(CoreError::new(
                                    ErrorCode::PeerUnavailable,
                                    "Source closed connection mid-stream",
                                ));
                                break;
                            }
                            Ok(n) => n,
                            Err(e) => {
                                stream_err = Some(CoreError::from(e));
                                break;
                            }
                        };

                        let write_res = if let Some(ref mut f) = open_file {
                            f.write_all(&stream_buf[..n]).await.map_err(CoreError::from)
                        } else {
                            target_adapter
                                .append_staging_chunk(
                                    &staging_rec.staging_id,
                                    write_offset,
                                    &stream_buf[..n],
                                )
                                .await
                                .map(|_| ())
                        };

                        if let Err(e) = write_res {
                            stream_err = Some(e);
                            break;
                        }

                        write_offset += n as u64;
                        remaining -= n as u64;
                        if let Some(ref g) = download_guard {
                            g.record_bytes(n as u64);
                        }

                        if drop_after_first
                            && write_offset.saturating_sub(offset) >= DEFAULT_TRANSFER_CHUNK_BYTES as u64
                        {
                            if let Some(ref mut f) = open_file {
                                let _ = f.flush().await;
                            }
                            let _ = self
                                .archive
                                .record_staging_bytes_received(&mut staging_rec, write_offset)
                                .await;
                            *self.fault_injection.write().await = None;
                            return Ok(());
                        }
                    }

                    if let Some(ref mut f) = open_file {
                        if let Err(e) = f.flush().await {
                            if stream_err.is_none() {
                                stream_err = Some(CoreError::from(e));
                            }
                        }
                    }
                    drop(open_file);

                    if let Some(error) = stream_err {
                        tracing::warn!(
                            code = ?error.code,
                            message = %error.message,
                            "Incoming StreamDelivery interrupted"
                        );
                        let _ = self
                            .archive
                            .record_staging_bytes_received(&mut staging_rec, write_offset)
                            .await;
                        let _ = write_frame(&mut stream, &PeerResponse::Error { error }).await;
                        break;
                    }

                    if let Err(error) = self
                        .archive
                        .record_staging_bytes_received(&mut staging_rec, write_offset)
                        .await
                    {
                        write_frame(&mut stream, &PeerResponse::Error { error }).await?;
                        continue;
                    }

                    if let Some(ref g) = download_guard {
                        g.set_phase("finalizing");
                    }

                    match self.archive.finalize_and_publish_delivery(&delivery_id).await {
                        Ok(acknowledgement) => {
                            session_committed_files += 1;
                            if let Some((fname, blen)) = offered_meta.get(&delivery_id) {
                                session_committed_bytes =
                                    session_committed_bytes.saturating_add(*blen);
                                if session_sample_files.len() < 3 {
                                    session_sample_files.push(fname.clone());
                                }
                            }
                            session_recorded = true;
                            let _ = self
                                .store
                                .record_receive_session_progress(
                                    &acknowledgement.contract_id,
                                    session_committed_files,
                                    Utc::now(),
                                )
                                .await;
                            if *self.fault_injection.read().await
                                == Some(TransferFaultInjection::DropAcknowledgementAfterCommit)
                            {
                                *self.fault_injection.write().await = None;
                                return Ok(());
                            }
                            if let Some(ref g) = download_guard {
                                g.finish_file();
                            }
                            write_frame(
                                &mut stream,
                                &PeerResponse::DeliveryCommitted { acknowledgement },
                            )
                            .await?;
                        }
                        Err(error) => {
                            tracing::warn!(
                                code = ?error.code,
                                message = %error.message,
                                "Incoming delivery finalization failed"
                            );
                            write_frame(&mut stream, &PeerResponse::Error { error }).await?;
                        }
                    }
                }
                PeerRequest::TransferChunk {
                    session_id,
                    delivery_id,
                    offset,
                    data,
                } => {
                    let Some((ref active_sid, _, _)) = active_session else {
                        write_frame(
                            &mut stream,
                            &PeerResponse::Error {
                                error: CoreError::new(
                                    ErrorCode::ValidationError,
                                    "No active ingestion session",
                                ),
                            },
                        )
                        .await?;
                        continue;
                    };
                    if &session_id != active_sid || !offered_deliveries.contains(&delivery_id) {
                        write_frame(
                            &mut stream,
                            &PeerResponse::Error {
                                error: CoreError::new(
                                    ErrorCode::ValidationError,
                                    "Chunk delivery_id was not offered in this session",
                                ),
                            },
                        )
                        .await?;
                        continue;
                    }

                    match self
                        .archive
                        .receive_delivery_chunk(&delivery_id, offset, &data)
                        .await
                    {
                        Ok(bytes_received) => {
                            if *self.fault_injection.read().await
                                == Some(TransferFaultInjection::DropConnectionAfterFirstChunk)
                            {
                                // Clear one-shot fault and drop connection to test resumability
                                *self.fault_injection.write().await = None;
                                return Ok(());
                            }
                            write_frame(
                                &mut stream,
                                &PeerResponse::ChunkReceived {
                                    delivery_id,
                                    bytes_received,
                                },
                            )
                            .await?;
                        }
                        Err(error) => {
                            write_frame(&mut stream, &PeerResponse::Error { error }).await?;
                        }
                    }
                }
                PeerRequest::FinalizeDelivery {
                    session_id,
                    delivery_id,
                } => {
                    let Some((ref active_sid, _, _)) = active_session else {
                        write_frame(
                            &mut stream,
                            &PeerResponse::Error {
                                error: CoreError::new(
                                    ErrorCode::ValidationError,
                                    "No active ingestion session",
                                ),
                            },
                        )
                        .await?;
                        continue;
                    };
                    if &session_id != active_sid || !offered_deliveries.contains(&delivery_id) {
                        write_frame(
                            &mut stream,
                            &PeerResponse::Error {
                                error: CoreError::new(
                                    ErrorCode::ValidationError,
                                    "FinalizeDelivery refers to unoffered delivery_id",
                                ),
                            },
                        )
                        .await?;
                        continue;
                    }

                    match self.archive.finalize_and_publish_delivery(&delivery_id).await {
                        Ok(acknowledgement) => {
                            session_committed_files += 1;
                            if let Some((fname, blen)) = offered_meta.get(&delivery_id) {
                                session_committed_bytes =
                                    session_committed_bytes.saturating_add(*blen);
                                if session_sample_files.len() < 3 {
                                    session_sample_files.push(fname.clone());
                                }
                            }
                            session_recorded = true;
                            let _ = self
                                .store
                                .record_receive_session_progress(
                                    &acknowledgement.contract_id,
                                    session_committed_files,
                                    Utc::now(),
                                )
                                .await;
                            if *self.fault_injection.read().await
                                == Some(TransferFaultInjection::DropAcknowledgementAfterCommit)
                            {
                                // Clear one-shot fault and drop connection BEFORE sending ack (Section 14 & 17)
                                *self.fault_injection.write().await = None;
                                return Ok(());
                            }
                            write_frame(
                                &mut stream,
                                &PeerResponse::DeliveryCommitted { acknowledgement },
                            )
                            .await?;
                        }
                        Err(error) => {
                            write_frame(&mut stream, &PeerResponse::Error { error }).await?;
                        }
                    }
                }
                PeerRequest::PairV2PollStatus { request_id } => {
                    let status = self
                        .pairing_sessions
                        .as_ref()
                        .and_then(|mgr| mgr.get_request_status(&request_id))
                        .unwrap_or(PendingPairingStatus::Approved);
                    write_frame(
                        &mut stream,
                        &PeerResponse::PairV2Status { request_id, status },
                    )
                    .await?;
                }
                PeerRequest::PairV2Submit { .. } | PeerRequest::PairV2SasHello { .. } => {
                    write_frame(
                        &mut stream,
                        &PeerResponse::PairV2Pending {
                            request_id: "already_trusted".to_string(),
                            sas_code: compute_sas_code(
                                &local_identity.metadata.cert_fingerprint_blake3,
                                &peer_fp,
                            ),
                            host_device_id: self.local_device_id().await,
                            host_display_name: local_identity.metadata.display_name.clone(),
                        },
                    )
                    .await?;
                }
            }
        }
        if let Some((_, cid, _)) = active_session {
            if !session_recorded {
                let _ = self
                    .store
                    .record_receive_session_progress(&cid, 0, Utc::now())
                    .await;
            } else if session_committed_files > 0 {
                let mapping_label = self
                    .store
                    .get_latest_contract_revision(&cid)
                    .await
                    .ok()
                    .flatten()
                    .and_then(|r| crate::contracts::ContractManager::parse_stored_document(&r).ok())
                    .and_then(|d| d.source_mappings.into_iter().next().map(|m| m.label));
                let target_endpoint = self
                    .store
                    .list_contract_local_bindings(&cid)
                    .await
                    .ok()
                    .and_then(|rows| rows.into_iter().find_map(|(_, _, tgt)| tgt))
                    .map(|ep| {
                        let t = ep.trim();
                        if t.is_empty() || t == "default_archive" {
                            self.archive.default_root_identifier()
                        } else {
                            t.to_string()
                        }
                    })
                    .unwrap_or_else(|| self.archive.default_root_identifier());
                let folder_name =
                    crate::management::location::folder_name_from_location(&target_endpoint)
                        .or_else(|| mapping_label.clone());
                let mut payload = serde_json::json!({
                    "files_count": session_committed_files,
                    "total_bytes": session_committed_bytes,
                    "sample_files": session_sample_files,
                });
                if let Some(ref fname) = folder_name {
                    payload["folder_name"] = serde_json::Value::String(fname.clone());
                }
                let _ = self
                    .store
                    .record_sync_feed_event(&crate::persistence::NewSyncFeedEvent {
                        event_kind: "transfer_batch_received".to_string(),
                        direction: crate::domain::SyncFeedDirection::Incoming,
                        severity: crate::domain::SyncFeedSeverity::Success,
                        action_state: crate::domain::SyncFeedActionState::None,
                        dedup_key: None,
                        peer_device_id: Some(authenticated_peer.device_id.clone()),
                        contract_id: Some(cid.clone()),
                        mapping_label,
                        title: format!(
                            "Received {} {}",
                            session_committed_files,
                            if session_committed_files == 1 {
                                "file"
                            } else {
                                "files"
                            }
                        ),
                        detail: Some("Saved cleanly • BLAKE3 verified".to_string()),
                        payload_json: payload.to_string(),
                    })
                    .await;
                self.emit_event(
                    "collection",
                    "received_files_updated",
                    CoreEventPayload::CollectionsChanged {
                        collection_id: None,
                        reason: "received_files_updated".to_string(),
                    },
                );
                self.emit_feed_updated().await;
            }
        }
        Ok(())
    }

    async fn validate_session_admission(
        &self,
        peer_device_id: &DeviceId,
        contract_id: &ContractId,
        contract_revision: u64,
        contract_digest: &crate::domain::ContentDigest,
    ) -> Result<(), CoreError> {
        let stored = match self
            .store
            .get_contract_revision(contract_id, contract_revision)
            .await?
        {
            Some(s) => s,
            None => {
                if let Some(tombstone) = self
                    .store
                    .get_contract_tombstone(contract_id, contract_revision)
                    .await?
                {
                    if tombstone.source_device_id == *peer_device_id
                        && tombstone.terminal_state == ContractState::Revoked
                    {
                        return Err(CoreError::new(
                            ErrorCode::Revoked,
                            "Contract revision was revoked and deleted on target",
                        ));
                    }
                }
                return Err(CoreError::new(
                    ErrorCode::ContractMismatch,
                    "Contract revision not found on target",
                ));
            }
        };
        if stored.source_device_id != *peer_device_id {
            return Err(CoreError::new(
                ErrorCode::Unauthorized,
                "Peer device is not the authorized source for this contract",
            ));
        }
        if &stored.document_digest != contract_digest {
            return Err(CoreError::new(
                ErrorCode::ContractMismatch,
                "Session contract digest does not match target's stored digest",
            ));
        }
        match stored.state {
            ContractState::Active => Ok(()),
            ContractState::Revoked => Err(CoreError::new(
                ErrorCode::Revoked,
                "Contract revision has been revoked",
            )),
            other => Err(CoreError::new(
                ErrorCode::ContractMismatch,
                format!("Contract is not active (state={other:?})"),
            )),
        }
    }
}
