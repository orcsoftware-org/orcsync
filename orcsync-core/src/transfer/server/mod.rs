mod control_plane;
mod ingestion;
mod pairing;

use super::progress::ActiveTransferTracker;
use super::{configure_tcp_socket_keepalive, TransferEngine, TransferFaultInjection};
use crate::archive::ArchiveManager;
use crate::contracts::{ContractManager, ReceivingCapabilityManifest};
use crate::discovery::{is_wifi_direct_ipv4, EphemeralPeerEndpoints};
use crate::domain::{ContractId, CoreError, DeviceId, ErrorCode, PeerReachabilityState};
use crate::identity::{
    extract_peer_cert_fingerprint, extract_peer_cert_pem, DeviceIdentity, IdentityManager,
    PairingSessionManager,
};
use crate::management::{CoreEventPayload, EventHub};
use crate::migration::MigrationCoordinator;
use crate::persistence::PersistenceStore;
use crate::platform::CancellationFlag;
use crate::protocol::{read_frame, write_frame, PeerRequest, PeerResponse};
use crate::scheduler::PeerReachabilityTracker;
use chrono::Utc;
use ingestion::IngestionSessionState;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::RwLock;
use tokio_rustls::TlsAcceptor;

/// Outcome of handling a single authenticated peer frame.
pub(super) enum FrameAction {
    Continue,
    Break,
    ReturnOk,
}

/// Target peer mTLS server handling capability queries, contract negotiation, and source-initiated ingestion (Section 13).
#[derive(Clone)]
pub struct PeerTargetServer {
    target_device_id: DeviceId,
    shared_identity: Option<Arc<RwLock<DeviceIdentity>>>,
    pub(super) store: PersistenceStore,
    pub(super) identity_mgr: Arc<IdentityManager>,
    pub(super) archive: ArchiveManager,
    pub(super) capabilities: Arc<RwLock<ReceivingCapabilityManifest>>,
    pub(super) min_free_bytes: u64,
    pub(super) fault_injection: Arc<RwLock<Option<TransferFaultInjection>>>,
    pub(super) active_transfers: Arc<ActiveTransferTracker>,
    pub(super) pairing_sessions: Option<Arc<PairingSessionManager>>,
    pub(super) migration_coordinator: MigrationCoordinator,
    pub(super) transfer_engine: Option<Arc<TransferEngine>>,
    pub(super) ephemeral_peer_endpoints: Option<EphemeralPeerEndpoints>,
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

    pub fn with_reachability_tracker(mut self, tracker: Arc<PeerReachabilityTracker>) -> Self {
        self.reachability_tracker = Some(tracker);
        self
    }

    pub(super) fn emit_event(&self, kind: &str, summary: &str, payload: CoreEventPayload) {
        if let Some(ref hub) = self.event_hub {
            let _ = hub.emit(kind, summary, payload);
        }
    }

    pub(super) async fn emit_feed_updated(&self) {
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

    pub(super) async fn local_device_id(&self) -> DeviceId {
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

        let mut session = IngestionSessionState::new();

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

            let action = match req {
                PeerRequest::GetCapabilities => {
                    self.handle_get_capabilities(&mut stream).await?;
                    FrameAction::Continue
                }
                PeerRequest::SubmitContractProposal { proposal } => {
                    self.handle_submit_contract_proposal(
                        &mut stream,
                        &authenticated_peer.device_id,
                        proposal,
                    )
                    .await?;
                    FrameAction::Continue
                }
                PeerRequest::FetchContractRevision {
                    contract_id,
                    revision,
                } => {
                    self.handle_fetch_contract_revision(
                        &mut stream,
                        &authenticated_peer.device_id,
                        contract_id,
                        revision,
                    )
                    .await?;
                    FrameAction::Continue
                }
                PeerRequest::NotifyContractState {
                    contract_id,
                    revision,
                    state,
                } => {
                    self.handle_notify_contract_state(
                        &mut stream,
                        &authenticated_peer.device_id,
                        contract_id,
                        revision,
                        state,
                    )
                    .await?;
                    FrameAction::Continue
                }
                PeerRequest::ReconcileContracts {
                    contracts,
                    sender_peer_port,
                    direct_link_credentials,
                } => {
                    self.handle_reconcile_contracts(
                        &mut stream,
                        remote_tcp_addr,
                        &authenticated_peer.device_id,
                        contracts,
                        sender_peer_port,
                        direct_link_credentials,
                    )
                    .await?;
                    FrameAction::Continue
                }
                PeerRequest::RequestContractRefresh {
                    refresh_request_id,
                    contract_id,
                    contract_revision,
                    contract_digest,
                    missing_items,
                } => {
                    self.handle_request_contract_refresh(
                        &mut stream,
                        local_identity,
                        &authenticated_peer.device_id,
                        refresh_request_id,
                        contract_id,
                        contract_revision,
                        contract_digest,
                        missing_items,
                    )
                    .await?;
                    FrameAction::Continue
                }
                PeerRequest::ConfirmContractRevision {
                    contract_id,
                    revision,
                    confirmed_digest,
                } => {
                    self.handle_confirm_contract_revision(
                        &mut stream,
                        &authenticated_peer.device_id,
                        contract_id,
                        revision,
                        confirmed_digest,
                    )
                    .await?;
                    FrameAction::Continue
                }
                PeerRequest::PushTargetApproval {
                    completed_document,
                    target_digest,
                    ..
                } => {
                    self.handle_push_target_approval(
                        &mut stream,
                        &authenticated_peer.device_id,
                        completed_document,
                        target_digest,
                    )
                    .await?;
                    FrameAction::Continue
                }
                PeerRequest::BeginIngestionSession {
                    contract_id,
                    contract_revision,
                    contract_digest,
                } => {
                    self.handle_begin_ingestion_session(
                        &mut stream,
                        &authenticated_peer.device_id,
                        &mut session,
                        contract_id,
                        contract_revision,
                        contract_digest,
                    )
                    .await?;
                    FrameAction::Continue
                }
                PeerRequest::OfferManifests {
                    session_id,
                    manifests,
                } => {
                    self.handle_offer_manifests(
                        &mut stream,
                        &authenticated_peer.device_id,
                        &mut session,
                        session_id,
                        manifests,
                    )
                    .await?
                }
                PeerRequest::StreamDelivery {
                    session_id,
                    delivery_id,
                    offset,
                    byte_len,
                } => {
                    self.handle_stream_delivery(
                        &mut stream,
                        &mut session,
                        session_id,
                        delivery_id,
                        offset,
                        byte_len,
                    )
                    .await?
                }
                PeerRequest::TransferChunk {
                    session_id,
                    delivery_id,
                    offset,
                    data,
                } => {
                    self.handle_transfer_chunk(
                        &mut stream,
                        &mut session,
                        session_id,
                        delivery_id,
                        offset,
                        data,
                    )
                    .await?
                }
                PeerRequest::FinalizeDelivery {
                    session_id,
                    delivery_id,
                } => {
                    self.handle_finalize_delivery(
                        &mut stream,
                        &mut session,
                        session_id,
                        delivery_id,
                    )
                    .await?
                }
                PeerRequest::PairV2PollStatus { request_id } => {
                    self.handle_trusted_pair_v2_poll(&mut stream, request_id)
                        .await?;
                    FrameAction::Continue
                }
                PeerRequest::PairV2Submit { .. } | PeerRequest::PairV2SasHello { .. } => {
                    self.handle_trusted_pair_v2_already_trusted(
                        &mut stream,
                        local_identity,
                        &peer_fp,
                    )
                    .await?;
                    FrameAction::Continue
                }
            };

            match action {
                FrameAction::Continue => {}
                FrameAction::Break => break,
                FrameAction::ReturnOk => return Ok(()),
            }
        }

        self.finish_ingestion_session_summary(&authenticated_peer.device_id, session)
            .await;
        Ok(())
    }
}
