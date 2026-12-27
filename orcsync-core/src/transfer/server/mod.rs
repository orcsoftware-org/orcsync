mod control_plane;
mod ingestion;
mod pairing;

use super::progress::ActiveTransferTracker;
use super::{configure_tcp_socket_keepalive, TransferEngine, TransferFaultInjection};
use crate::archive::ArchiveManager;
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
use crate::protocol::{read_frame_with_timeout, write_frame, PeerRequest, PeerResponse};
use crate::scheduler::{PeerReachabilityTracker, SchedulerState};
use chrono::Utc;
use ingestion::IngestionSessionState;
use std::collections::{HashMap, HashSet, VecDeque};
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{RwLock, Semaphore};
use tokio_rustls::TlsAcceptor;

/// Maximum concurrent inbound TCP connections accepted by `PeerTargetServer` (ADR-0010 D3).
const MAX_CONCURRENT_PEER_CONNECTIONS: usize = 32;
/// Maximum concurrent untrusted pairing connections (ADR-0010 D3).
const MAX_CONCURRENT_UNTRUSTED_PAIRING: usize = 6;
/// Idle read timeout for frames on authenticated peer connections (ADR-0010 D3).
const TRUSTED_FRAME_IDLE_TIMEOUT: Duration = Duration::from_secs(60);
/// Per-IP rate limit for untrusted pairing submissions (`PairV2Submit` / `PairV2SasHello`).
const UNTRUSTED_PAIRING_MAX_PER_WINDOW: usize = 10;
const UNTRUSTED_PAIRING_RATE_WINDOW: Duration = Duration::from_secs(60);
const MAX_TRACKED_RATE_LIMIT_IPS: usize = 256;

/// Outcome of handling a single authenticated peer frame.
pub(super) enum FrameAction {
    Continue,
    Break,
    ReturnOk,
}

/// Target peer mTLS server handling pings, Protocol v2 contract handshake, and source-initiated ingestion (ADR-0009).
#[derive(Clone)]
pub struct PeerTargetServer {
    target_device_id: DeviceId,
    shared_identity: Option<Arc<RwLock<DeviceIdentity>>>,
    pub(super) store: PersistenceStore,
    pub(super) identity_mgr: Arc<IdentityManager>,
    pub(super) archive: ArchiveManager,
    pub(super) min_free_bytes: u64,
    pub(super) fault_injection: Arc<RwLock<Option<TransferFaultInjection>>>,
    pub(super) active_transfers: Arc<ActiveTransferTracker>,
    pub(super) pairing_sessions: Option<Arc<PairingSessionManager>>,
    pub(super) migration_coordinator: MigrationCoordinator,
    pub(super) transfer_engine: Option<Arc<TransferEngine>>,
    pub(super) ephemeral_peer_endpoints: Option<EphemeralPeerEndpoints>,
    event_hub: Option<Arc<EventHub>>,
    reachability_tracker: Option<Arc<PeerReachabilityTracker>>,
    pub(super) scheduler_state: Option<Arc<SchedulerState>>,
    connection_semaphore: Arc<Semaphore>,
    pub(super) untrusted_pairing_semaphore: Arc<Semaphore>,
    untrusted_ip_rate_limiter: Arc<Mutex<HashMap<IpAddr, VecDeque<Instant>>>>,
    pub(super) active_refresh_contracts: Arc<Mutex<HashSet<ContractId>>>,
}

impl PeerTargetServer {
    pub fn new(
        target_device_id: DeviceId,
        store: PersistenceStore,
        identity_mgr: Arc<IdentityManager>,
        archive: ArchiveManager,
        min_free_bytes: u64,
    ) -> Self {
        let migration_coordinator = archive.migration_coordinator().clone();
        Self {
            target_device_id,
            shared_identity: None,
            store,
            identity_mgr,
            archive,
            min_free_bytes,
            fault_injection: Arc::new(RwLock::new(None)),
            active_transfers: Arc::new(ActiveTransferTracker::new()),
            pairing_sessions: None,
            migration_coordinator,
            transfer_engine: None,
            ephemeral_peer_endpoints: None,
            event_hub: None,
            reachability_tracker: None,
            scheduler_state: None,
            connection_semaphore: Arc::new(Semaphore::new(MAX_CONCURRENT_PEER_CONNECTIONS)),
            untrusted_pairing_semaphore: Arc::new(Semaphore::new(MAX_CONCURRENT_UNTRUSTED_PAIRING)),
            untrusted_ip_rate_limiter: Arc::new(Mutex::new(HashMap::new())),
            active_refresh_contracts: Arc::new(Mutex::new(HashSet::new())),
        }
    }

    pub(super) fn check_untrusted_pairing_rate_limit(&self, ip: IpAddr) -> bool {
        let now = Instant::now();
        let mut map = self
            .untrusted_ip_rate_limiter
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if map.len() >= MAX_TRACKED_RATE_LIMIT_IPS {
            map.retain(|_, times| {
                while let Some(front) = times.front() {
                    if now.duration_since(*front) > UNTRUSTED_PAIRING_RATE_WINDOW {
                        times.pop_front();
                    } else {
                        break;
                    }
                }
                !times.is_empty()
            });
            if map.len() >= MAX_TRACKED_RATE_LIMIT_IPS && !map.contains_key(&ip) {
                return false;
            }
        }
        let entries = map.entry(ip).or_default();
        while let Some(front) = entries.front() {
            if now.duration_since(*front) > UNTRUSTED_PAIRING_RATE_WINDOW {
                entries.pop_front();
            } else {
                break;
            }
        }
        if entries.len() >= UNTRUSTED_PAIRING_MAX_PER_WINDOW {
            return false;
        }
        entries.push_back(now);
        true
    }

    pub fn with_event_hub(mut self, event_hub: Arc<EventHub>) -> Self {
        self.event_hub = Some(event_hub);
        self
    }

    pub fn with_reachability_tracker(mut self, tracker: Arc<PeerReachabilityTracker>) -> Self {
        self.reachability_tracker = Some(tracker);
        self
    }

    pub fn with_scheduler_state(mut self, scheduler_state: Arc<SchedulerState>) -> Self {
        self.scheduler_state = Some(scheduler_state);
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
                let Ok(conn_permit) = server.connection_semaphore.clone().try_acquire_owned()
                else {
                    drop(tcp);
                    continue;
                };
                configure_tcp_socket_keepalive(&tcp);
                let srv = server.clone();
                let id_fallback = identity_clone.clone();
                tokio::spawn(async move {
                    let _permit = conn_permit;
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

        while let Some(req) =
            read_frame_with_timeout::<_, PeerRequest>(&mut stream, TRUSTED_FRAME_IDLE_TIMEOUT)
                .await?
        {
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
                PeerRequest::Ping => {
                    self.handle_ping(&mut stream).await?;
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
                PeerRequest::AcceptContract {
                    protocol_version,
                    contract_id,
                    shared_layout_preview,
                } => {
                    self.handle_accept_contract(
                        &mut stream,
                        &authenticated_peer.device_id,
                        protocol_version,
                        contract_id,
                        shared_layout_preview,
                    )
                    .await?;
                    FrameAction::Continue
                }
                PeerRequest::NotifyContractState { contract_id, state } => {
                    self.handle_notify_contract_state(
                        &mut stream,
                        &authenticated_peer.device_id,
                        contract_id,
                        state,
                    )
                    .await?;
                    FrameAction::Continue
                }
                PeerRequest::ReconcileContracts {
                    protocol_version,
                    contracts,
                    sender_peer_port,
                    direct_link_credentials,
                } => {
                    self.handle_reconcile_contracts(
                        &mut stream,
                        remote_tcp_addr,
                        &authenticated_peer.device_id,
                        protocol_version,
                        contracts,
                        sender_peer_port,
                        direct_link_credentials,
                    )
                    .await?;
                    FrameAction::Continue
                }
                PeerRequest::RequestContractRefresh {
                    protocol_version,
                    refresh_request_id,
                    contract_id,
                    missing_items,
                } => {
                    self.handle_request_contract_refresh(
                        &mut stream,
                        local_identity,
                        &authenticated_peer.device_id,
                        protocol_version,
                        refresh_request_id,
                        contract_id,
                        missing_items,
                    )
                    .await?;
                    FrameAction::Continue
                }
                PeerRequest::BeginIngestionSession {
                    protocol_version,
                    contract_id,
                } => {
                    self.handle_begin_ingestion_session(
                        &mut stream,
                        &authenticated_peer.device_id,
                        &mut session,
                        protocol_version,
                        contract_id,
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
                    self.handle_trusted_pair_v2_poll(&mut stream, request_id, &peer_fp)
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
