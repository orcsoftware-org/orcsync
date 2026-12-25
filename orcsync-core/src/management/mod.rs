mod events;
mod handlers_backup;
mod handlers_catalog;
mod handlers_contracts;
mod handlers_feed;
mod handlers_migration;
pub(crate) mod handlers_peers;
mod handlers_scheduler;
mod handlers_transfers;
pub(crate) mod location;
mod server;
mod types;

pub use events::{
    CoreEventPayload, EventHub, EventReplayResult, DEFAULT_EVENT_BROADCAST_CAPACITY,
    DEFAULT_EVENT_REPLAY_CAPACITY,
};
pub use location::{normalize_location_key, normalized_file_location_key, roots_overlap, OverlapKind};
pub use server::LoopbackManagementServer;
pub use types::{
    AgentDiagnosticsReport, AuthenticatedManagementEnvelope, ContractRefreshStatusSummary,
    EphemeralPeerEndpointEntry, ManagementRequest, ManagementResponse,
    PeerDirectCredentialsSummary, ReceivedDestinationSummary, SequencedManagementEvent,
    SourceCollectionOverview,
};

use crate::archive::ArchiveManager;
use crate::discovery::{EphemeralPeerEndpoints, LocalDiscoveryInfo};
use crate::domain::{
    CollectionId, ContentDigest, CoreError, DeviceId, ErrorCode, SchedulePolicy, SchedulerConfig,
    TokenId,
};
use crate::identity::{DeviceIdentity, IdentityManager, PairingSessionManager};
use crate::logging::RuntimeLogBuffer;
use crate::migration::{MigrationCoordinator, MigrationEngine};
use crate::observation::{ObservationEngine, ScanAndCaptureOptions, ScanSummary};
use crate::persistence::PersistenceStore;
use crate::platform::{
    resolve_advertised_peer_addr, AndroidSafSourceAdapter, AndroidStorageProviderBridge,
    CancellationFlag, CredentialStore, DiscoveryAdapter, LanAndManualDiscoveryAdapter,
    LocalFilesystemSourceAdapter, PeerDiscoveryBeacon, PinnedFilesSourceAdapter, PinnedSourceFile,
    SourceAdapter, TargetAdapter,
};
use crate::scheduler::{SchedulerState, SchedulerWakeEvent, SyncScheduler};
use crate::transfer::{ActiveTransferTracker, TransferEngine};
use crate::watcher::WatcherManager;
use chrono::Utc;
use std::collections::{BTreeMap, HashMap};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock as StdRwLock, Weak};
use tokio::sync::{broadcast, RwLock};
use types::required_scope_for_request;

pub const OBSERVATION_LIMITATION_DISCLOSURE: &str = "An archive captures observed and successfully read versions. Files created and removed, or modified repeatedly, between observations may not be captured.";
const SETTING_KEY_LOCAL_SOURCE_PATHS: &str = "local_source_collection_paths";
const SETTING_KEY_PINNED_FILE_COLLECTIONS: &str = "pinned_file_collections";
const SETTING_KEY_DEFAULT_DESTINATION_ROOT: &str = "default_destination_root";

struct ActiveTransferCancelGuard {
    registry: Arc<StdRwLock<HashMap<u64, CancellationFlag>>>,
    id: u64,
    parent_forwarder: Option<tokio::task::JoinHandle<()>>,
}

impl Drop for ActiveTransferCancelGuard {
    fn drop(&mut self) {
        if let Some(handle) = self.parent_forwarder.take() {
            handle.abort();
        }
        if let Ok(mut guard) = self.registry.write() {
            guard.remove(&self.id);
        }
    }
}

/// Optional platform-specific initialization flags for [`OrcsyncAgent`].
#[derive(Debug, Clone, Copy)]
pub struct AgentInitOptions {
    /// Whether to automatically spawn pending migration resume tasks during `initialize`.
    /// Android embedded callers defer this until after the loopback SAF target bridge is attached.
    pub auto_resume_migrations: bool,
    /// When `true` (Android), new receiver approvals, destination changes, presets, and default
    /// destinations MUST be Android SAF `content://` URIs — never app-private POSIX storage.
    pub require_saf_targets_only: bool,
}

impl Default for AgentInitOptions {
    fn default() -> Self {
        Self {
            auto_resume_migrations: true,
            require_saf_targets_only: false,
        }
    }
}

/// Top-level autonomous core agent orchestrator shared across Ubuntu, Windows, macOS, and Android.
pub struct OrcsyncAgent {
    self_weak: Weak<OrcsyncAgent>,
    store: PersistenceStore,
    credentials: Arc<dyn CredentialStore>,
    identity_mgr: Arc<IdentityManager>,
    identity: Arc<RwLock<DeviceIdentity>>,
    ephemeral_peer_endpoints: EphemeralPeerEndpoints,
    observation: Arc<ObservationEngine>,
    transfer: Arc<TransferEngine>,
    active_transfers: Arc<ActiveTransferTracker>,
    active_transfer_cancels: Arc<StdRwLock<HashMap<u64, CancellationFlag>>>,
    next_transfer_cancel_id: AtomicU64,
    token_cache: StdRwLock<HashMap<String, (TokenId, Vec<String>)>>,
    pairing_sessions: Arc<PairingSessionManager>,
    archive: ArchiveManager,
    fallback_archive_dir: String,
    require_saf_targets_only: bool,
    migration_coordinator: MigrationCoordinator,
    migration: MigrationEngine,
    discovery: Arc<dyn DiscoveryAdapter>,
    saf_bridge: RwLock<Option<Arc<dyn AndroidStorageProviderBridge>>>,
    source_adapters: Arc<RwLock<BTreeMap<CollectionId, Arc<dyn SourceAdapter>>>>,
    local_source_paths: RwLock<BTreeMap<CollectionId, String>>,
    pinned_file_collections: RwLock<BTreeMap<CollectionId, Vec<PinnedSourceFile>>>,
    peer_listen_addr: RwLock<Option<String>>,
    peer_bound_addr: RwLock<Option<SocketAddr>>,
    discovery_responder_cancel: RwLock<Option<CancellationFlag>>,
    shutdown_cancel: RwLock<Option<CancellationFlag>>,
    schedule_policy: RwLock<SchedulePolicy>,
    log_buffer: Arc<RuntimeLogBuffer>,
    event_hub: Arc<EventHub>,
    scheduler_state: Arc<SchedulerState>,
    watcher_manager: Arc<WatcherManager>,
}

impl OrcsyncAgent {
    pub async fn initialize(
        store: PersistenceStore,
        credentials: Arc<dyn CredentialStore>,
        target_adapter: Arc<dyn TargetAdapter>,
        spool_root: PathBuf,
        preferred_device_id: Option<DeviceId>,
        display_name: &str,
    ) -> Result<Arc<Self>, CoreError> {
        Self::initialize_with_options(
            store,
            credentials,
            target_adapter,
            spool_root,
            preferred_device_id,
            display_name,
            AgentInitOptions::default(),
        )
        .await
    }

    pub async fn initialize_with_options(
        store: PersistenceStore,
        credentials: Arc<dyn CredentialStore>,
        target_adapter: Arc<dyn TargetAdapter>,
        spool_root: PathBuf,
        preferred_device_id: Option<DeviceId>,
        display_name: &str,
        options: AgentInitOptions,
    ) -> Result<Arc<Self>, CoreError> {
        let identity_mgr = Arc::new(IdentityManager::new(store.clone(), credentials.clone()));
        let identity = identity_mgr
            .ensure_identity(preferred_device_id, display_name)
            .await?;

        let observation = Arc::new(ObservationEngine::new(store.clone(), spool_root));
        let migration_coordinator = MigrationCoordinator::new();
        let fallback_archive_dir = target_adapter.root_identifier();
        let archive = ArchiveManager::with_migration_coordinator(
            store.clone(),
            target_adapter.clone(),
            migration_coordinator.clone(),
        );

        // Restore any previously configured POSIX default destination root from node_settings (ADR-0003 D3).
        // Android SAF `content://` default roots are activated once `set_android_saf_target_bridge` attaches.
        if !options.require_saf_targets_only {
            if let Some(saved_default) = store
                .get_node_setting::<Option<String>>(SETTING_KEY_DEFAULT_DESTINATION_ROOT)
                .await?
                .flatten()
            {
                let trimmed = saved_default.trim();
                if !trimmed.is_empty() && !trimmed.starts_with("content://") {
                    if let Ok(custom_adapter) = archive.adapter_for_root(trimmed).await {
                        archive.set_default_target_adapter(custom_adapter);
                    }
                }
            }
        }

        // Perform crash recovery for incomplete target publications and any missing sidecar records (Section 14)
        let _ = archive.recover_on_startup().await?;

        // Idempotent post-Migration-7 backfill of policy history and archive provenance (ADR-0002 D1)
        let default_archive_root = if fallback_archive_dir.trim().is_empty() {
            "default_archive".to_string()
        } else {
            fallback_archive_dir.clone()
        };
        let _ = store
            .backfill_storage_policy_history_and_archive_provenance(&default_archive_root)
            .await?;

        let event_hub = Arc::new(EventHub::new());
        let saved_scheduler_config: SchedulerConfig = store
            .get_node_setting(handlers_scheduler::SETTING_KEY_SCHEDULER_CONFIG)
            .await?
            .unwrap_or_default();
        let scheduler_state = Arc::new(SchedulerState::new(
            Arc::clone(&event_hub),
            saved_scheduler_config,
        ));
        let schedule_policy_default = SchedulePolicy::default();
        let migration = MigrationEngine::new(
            store.clone(),
            archive.clone(),
            migration_coordinator.clone(),
            schedule_policy_default.min_archive_free_bytes,
        )
        .with_event_hub(Arc::clone(&event_hub));
        // Automatically resume any interrupted or pending destination migrations on startup (ADR-0002 D2.1)
        if options.auto_resume_migrations {
            let _ = migration.resume_pending_migrations_on_startup().await?;
        }
        // Idempotently backfill open Sync Feed actionable items for pending proposals / missing files (ADR-0006 D5)
        let _ = store
            .backfill_open_sync_feed_items(&identity.metadata.device_id)
            .await;

        // Reload any persisted local source collection paths and pinned-files one-time collections
        let persisted_paths: BTreeMap<CollectionId, String> = store
            .get_node_setting(SETTING_KEY_LOCAL_SOURCE_PATHS)
            .await?
            .unwrap_or_default();
        let persisted_pinned: BTreeMap<CollectionId, Vec<PinnedSourceFile>> = store
            .get_node_setting(SETTING_KEY_PINNED_FILE_COLLECTIONS)
            .await?
            .unwrap_or_default();
        let mut adapters: BTreeMap<CollectionId, Arc<dyn SourceAdapter>> = BTreeMap::new();
        for (col_id, path_str) in &persisted_paths {
            if !path_str.starts_with("content://") {
                adapters.insert(
                    col_id.clone(),
                    Arc::new(LocalFilesystemSourceAdapter::new(path_str)),
                );
            }
        }
        for (col_id, entries) in &persisted_pinned {
            let needs_saf = entries
                .iter()
                .any(|e| e.source_uri_or_path.starts_with("content://"));
            if !needs_saf {
                adapters.insert(
                    col_id.clone(),
                    Arc::new(PinnedFilesSourceAdapter::new(entries.clone(), None)),
                );
            }
        }
        let shared_source_adapters = Arc::new(RwLock::new(adapters));
        let active_transfers = Arc::new(ActiveTransferTracker::with_event_hub(Arc::clone(
            &event_hub,
        )));
        let transfer = Arc::new(TransferEngine::with_shared_state(
            store.clone(),
            observation.clone(),
            shared_source_adapters.clone(),
            active_transfers.clone(),
        ));

        let log_buffer = Arc::new(RuntimeLogBuffer::default());
        log_buffer.push(
            "INFO",
            "agent",
            format!(
                "Agent initialized: device_id={} display_name={}",
                identity.metadata.device_id, identity.metadata.display_name
            ),
        );

        Ok(Arc::new_cyclic(|self_weak| Self {
            self_weak: self_weak.clone(),
            store,
            credentials,
            identity_mgr,
            identity: Arc::new(RwLock::new(identity)),
            ephemeral_peer_endpoints: Arc::new(RwLock::new(HashMap::new())),
            observation,
            transfer,
            active_transfers,
            active_transfer_cancels: Arc::new(StdRwLock::new(HashMap::new())),
            next_transfer_cancel_id: AtomicU64::new(1),
            token_cache: StdRwLock::new(HashMap::new()),
            pairing_sessions: Arc::new(PairingSessionManager::new()),
            archive,
            fallback_archive_dir,
            require_saf_targets_only: options.require_saf_targets_only,
            migration_coordinator,
            migration,
            discovery: Arc::new(LanAndManualDiscoveryAdapter::new()),
            saf_bridge: RwLock::new(None),
            source_adapters: shared_source_adapters,
            local_source_paths: RwLock::new(persisted_paths),
            pinned_file_collections: RwLock::new(persisted_pinned),
            peer_listen_addr: RwLock::new(None),
            peer_bound_addr: RwLock::new(None),
            discovery_responder_cancel: RwLock::new(None),
            shutdown_cancel: RwLock::new(None),
            schedule_policy: RwLock::new(SchedulePolicy::default()),
            log_buffer,
            event_hub,
            scheduler_state,
            watcher_manager: Arc::new(WatcherManager::new(self_weak.clone())),
        }))
    }

    pub fn shared_identity(&self) -> Arc<RwLock<DeviceIdentity>> {
        Arc::clone(&self.identity)
    }

    /// Registers the daemon's main cancellation flag so `ShutdownDaemon` triggers a clean exit.
    pub async fn set_shutdown_flag(&self, cancel: CancellationFlag) {
        *self.shutdown_cancel.write().await = Some(cancel);
    }

    /// Cancels all active in-flight remote/local transfer operations and returns how many were signalled.
    pub fn cancel_active_transfers(&self) -> usize {
        let Ok(guard) = self.active_transfer_cancels.read() else {
            return 0;
        };
        let mut cancelled_count = 0usize;
        for flag in guard.values() {
            if !flag.is_cancelled() {
                flag.cancel();
                cancelled_count += 1;
            }
        }
        cancelled_count
    }

    fn register_active_transfer_cancel(
        &self,
        parent: &CancellationFlag,
    ) -> (CancellationFlag, ActiveTransferCancelGuard) {
        let transfer_cancel = CancellationFlag::new();
        let id = self.next_transfer_cancel_id.fetch_add(1, Ordering::Relaxed);
        if parent.is_cancelled() {
            transfer_cancel.cancel();
        }
        if let Ok(mut guard) = self.active_transfer_cancels.write() {
            guard.insert(id, transfer_cancel.clone());
        }
        let parent_forwarder = if !parent.is_cancelled() {
            let parent_clone = parent.clone();
            let child_clone = transfer_cancel.clone();
            Some(tokio::spawn(async move {
                parent_clone.cancelled().await;
                child_clone.cancel();
            }))
        } else {
            None
        };
        (
            transfer_cancel,
            ActiveTransferCancelGuard {
                registry: Arc::clone(&self.active_transfer_cancels),
                id,
                parent_forwarder,
            },
        )
    }

    pub async fn verify_management_token_cached(
        &self,
        raw_secret_token: &str,
        required_scope: &str,
    ) -> Result<TokenId, CoreError> {
        let verifier = ContentDigest::blake3_from_bytes(raw_secret_token.as_bytes()).value;
        if let Ok(cache) = self.token_cache.read() {
            if let Some((token_id, scopes)) = cache.get(&verifier) {
                if scopes.iter().any(|s| s == "*" || s == required_scope) {
                    return Ok(token_id.clone());
                }
                return Err(CoreError::new(
                    ErrorCode::Unauthorized,
                    format!("Management token lacks required scope '{required_scope}'"),
                ));
            }
        }

        let (token_id, scopes) = self
            .store
            .verify_management_token_with_scopes(raw_secret_token, required_scope)
            .await?;
        if let Ok(mut cache) = self.token_cache.write() {
            if cache.len() >= 64 {
                cache.clear();
            }
            cache.insert(verifier, (token_id.clone(), scopes));
        }
        Ok(token_id)
    }

    pub fn log_buffer(&self) -> &Arc<RuntimeLogBuffer> {
        &self.log_buffer
    }

    pub fn active_transfers(&self) -> &Arc<ActiveTransferTracker> {
        &self.active_transfers
    }

    pub fn pairing_sessions(&self) -> &Arc<PairingSessionManager> {
        &self.pairing_sessions
    }

    pub fn record_runtime_log(&self, level: &str, target: &str, message: impl Into<String>) {
        self.log_buffer.push(level, target, message);
    }

    /// Attaches an Android SAF provider bridge and activates any persisted `content://` source collections.
    pub async fn set_android_saf_bridge(&self, bridge: Arc<dyn AndroidStorageProviderBridge>) {
        *self.saf_bridge.write().await = Some(bridge.clone());
        let paths = self.local_source_paths.read().await.clone();
        let pinned = self.pinned_file_collections.read().await.clone();
        let mut adapters = self.source_adapters.write().await;
        for (col_id, path_str) in paths {
            if path_str.starts_with("content://") {
                adapters.insert(
                    col_id,
                    Arc::new(AndroidSafSourceAdapter::new(path_str, bridge.clone())),
                );
            }
        }
        for (col_id, entries) in pinned {
            if entries
                .iter()
                .any(|e| e.source_uri_or_path.starts_with("content://"))
            {
                adapters.insert(
                    col_id,
                    Arc::new(PinnedFilesSourceAdapter::new(entries, Some(bridge.clone()))),
                );
            }
        }
    }

    /// Attaches an Android SAF receiver target bridge (ADR-0003 D2), configures local POSIX staging
    /// and recovery directories, and restores any persisted `content://` default destination folder.
    pub async fn set_android_saf_target_bridge(
        &self,
        bridge: Arc<dyn crate::saf_bridge::AndroidSafTargetBridge>,
        local_staging_root: PathBuf,
        local_recovery_root: PathBuf,
    ) {
        self.archive
            .configure_saf_target(bridge, local_staging_root, local_recovery_root);
        if let Ok(Some(Some(saved_default))) = self
            .store
            .get_node_setting::<Option<String>>(SETTING_KEY_DEFAULT_DESTINATION_ROOT)
            .await
        {
            let trimmed = saved_default.trim();
            if trimmed.starts_with("content://") {
                match self.archive.adapter_for_root(trimmed).await {
                    Ok(saf_adapter) => {
                        self.archive.set_default_target_adapter(saf_adapter);
                    }
                    Err(e) => {
                        self.log_buffer.push(
                            "WARN",
                            "saf",
                            format!("Could not restore saved Android SAF default destination: {}", e.message),
                        );
                    }
                }
            }
        }
        // Run missing-sidecar SAF crash recovery asynchronously so startup never blocks on SAF I/O.
        let archive = self.archive.clone();
        tokio::spawn(async move {
            let _ = archive.recover_on_startup().await;
        });
    }

    /// Spawns background resume tasks for any interrupted or pending destination migrations.
    /// Called by Android FFI *after* `set_android_saf_target_bridge` attaches the SAF bridge.
    pub async fn resume_pending_migrations(&self) -> Result<usize, CoreError> {
        self.migration.resume_pending_migrations_on_startup().await
    }

    pub async fn set_peer_listen_addr(&self, addr: Option<String>) {
        *self.peer_listen_addr.write().await = addr;
    }

    /// Stores the bound peer listener `SocketAddr` so LAN IP changes (e.g. DHCP / Wi-Fi roaming)
    /// are reflected dynamically whenever diagnostics, pairing offers, or discovery packets are built.
    pub async fn set_peer_bound_addr(&self, bound: SocketAddr) {
        *self.peer_bound_addr.write().await = Some(bound);
        *self.peer_listen_addr.write().await = Some(resolve_advertised_peer_addr(bound));
    }

    pub async fn current_peer_listen_addr(&self) -> Option<String> {
        if let Some(bound) = *self.peer_bound_addr.read().await {
            let fresh = resolve_advertised_peer_addr(bound);
            *self.peer_listen_addr.write().await = Some(fresh.clone());
            return Some(fresh);
        }
        self.peer_listen_addr.read().await.clone()
    }

    pub async fn current_peer_port(&self) -> Option<u16> {
        if let Some(bound) = *self.peer_bound_addr.read().await {
            return Some(bound.port());
        }
        self.peer_listen_addr
            .read()
            .await
            .as_deref()
            .and_then(|s| s.parse::<SocketAddr>().ok())
            .map(|sa| sa.port())
    }

    pub async fn local_discovery_info(&self) -> Option<LocalDiscoveryInfo> {
        let port = self.current_peer_port().await.unwrap_or(0);
        let id = self.identity.read().await;
        Some(LocalDiscoveryInfo {
            device_id: id.metadata.device_id.clone(),
            display_name: id.metadata.display_name.clone(),
            cert_fingerprint_blake3: id.metadata.cert_fingerprint_blake3.clone(),
            peer_port: port,
        })
    }

    pub fn store(&self) -> &PersistenceStore {
        &self.store
    }

    pub fn identity_manager(&self) -> &Arc<IdentityManager> {
        &self.identity_mgr
    }

    pub async fn current_identity(&self) -> DeviceIdentity {
        self.identity.read().await.clone()
    }

    pub fn archive_manager(&self) -> &ArchiveManager {
        &self.archive
    }

    pub fn migration_coordinator(&self) -> &MigrationCoordinator {
        &self.migration_coordinator
    }

    pub fn migration_engine(&self) -> &MigrationEngine {
        &self.migration
    }

    pub fn observation_engine(&self) -> &Arc<ObservationEngine> {
        &self.observation
    }

    pub fn transfer_engine(&self) -> &Arc<TransferEngine> {
        &self.transfer
    }

    pub fn discovery(&self) -> &Arc<dyn DiscoveryAdapter> {
        &self.discovery
    }

    pub fn ephemeral_peer_endpoints(&self) -> &EphemeralPeerEndpoints {
        &self.ephemeral_peer_endpoints
    }

    pub fn event_hub(&self) -> &Arc<EventHub> {
        &self.event_hub
    }

    pub fn scheduler_state(&self) -> &Arc<SchedulerState> {
        &self.scheduler_state
    }

    pub fn watcher_manager(&self) -> &Arc<WatcherManager> {
        &self.watcher_manager
    }

    pub(crate) async fn local_source_path_for_collection(
        &self,
        collection_id: &CollectionId,
    ) -> Option<String> {
        self.local_source_paths
            .read()
            .await
            .get(collection_id)
            .cloned()
    }

    pub(crate) fn self_arc(&self) -> Option<Arc<OrcsyncAgent>> {
        self.self_weak.upgrade()
    }

    /// Spawns the core-owned background [`SyncScheduler`] loop tied to `cancel`.
    /// Never blocks initialization; runs startup reconciliation and auto-sync asynchronously.
    pub fn start_scheduler(
        self: &Arc<Self>,
        cancel: CancellationFlag,
    ) -> tokio::task::JoinHandle<()> {
        SyncScheduler::spawn(Arc::clone(self), cancel)
    }

    pub(crate) async fn source_adapter_for_collection(
        &self,
        collection_id: &CollectionId,
    ) -> Option<Arc<dyn SourceAdapter>> {
        self.source_adapters
            .read()
            .await
            .get(collection_id)
            .cloned()
    }

    pub fn subscribe_events(&self) -> broadcast::Receiver<SequencedManagementEvent> {
        self.event_hub.subscribe()
    }

    /// Registers a source collection and its platform `SourceAdapter`.
    pub async fn register_source_collection(
        &self,
        collection_id: CollectionId,
        label: &str,
        adapter: Arc<dyn SourceAdapter>,
    ) -> Result<(), CoreError> {
        self.store
            .register_source_collection(&collection_id, label, adapter.adapter_kind())
            .await?;
        self.source_adapters
            .write()
            .await
            .insert(collection_id, adapter);
        Ok(())
    }

    /// Creates a scoped management token and stores only its BLAKE3 verification hash (Section 10).
    pub async fn create_management_token(
        &self,
        label: &str,
        raw_secret: &str,
        scopes: &[String],
    ) -> Result<TokenId, CoreError> {
        let token_id = TokenId::generate();
        self.store
            .insert_management_token(&token_id, label, raw_secret, scopes)
            .await?;
        let verifier = ContentDigest::blake3_from_bytes(raw_secret.as_bytes()).value;
        if let Ok(mut cache) = self.token_cache.write() {
            if cache.len() >= 64 {
                cache.clear();
            }
            cache.insert(verifier, (token_id.clone(), scopes.to_vec()));
        }
        Ok(token_id)
    }

    /// Advertises minimal identification and protocol info on the LAN discovery adapter (Section 10).
    pub async fn advertise_on_lan(&self, endpoint_addr: &str) -> Result<PeerDiscoveryBeacon, CoreError> {
        let id = self.identity.read().await;
        let beacon = PeerDiscoveryBeacon {
            device_id: id.metadata.device_id.clone(),
            display_name: id.metadata.display_name.clone(),
            protocol_version: crate::contracts::CURRENT_PROTOCOL_VERSION,
            endpoint_addr: endpoint_addr.to_string(),
            cert_fingerprint_blake3: id.metadata.cert_fingerprint_blake3.clone(),
            observed_at: Utc::now(),
        };
        self.discovery.advertise_self(beacon.clone()).await?;
        Ok(beacon)
    }

    /// Bounded execution session for Android WorkManager / foreground-service or scheduled desktop ticks (Section 4).
    /// Runs scan + capture across registered collections and executes local/remote deliveries cooperatively until `cancel` is triggered.
    pub async fn run_bounded_background_session(
        &self,
        cancel: &CancellationFlag,
    ) -> Result< Vec<ScanSummary>, CoreError> {
        cancel.check()?;
        let policy = self.schedule_policy.read().await.clone();
        let adapters: Vec<(CollectionId, Arc<dyn SourceAdapter>)> = self
            .source_adapters
            .read()
            .await
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();

        let mut summaries = Vec::new();
        for (col_id, adapter) in adapters {
            if cancel.is_cancelled() {
                break;
            }
            let scan_opts = ScanAndCaptureOptions {
                force_content_verification: false,
                max_spool_bytes: policy.max_spool_bytes,
                capture_enabled: policy.capture_enabled,
                rename_policy: Default::default(),
                pause_capture_when_spool_full: true,
                direct_stream_no_spool: false,
                max_capture_entries: None,
                max_capture_bytes: None,
                reuse_cached_enumeration: false,
            };
            let summary = self
                .observation
                .run_scan_and_capture(&col_id, adapter.as_ref(), &scan_opts, cancel)
                .await?;
            summaries.push(summary);
        }
        Ok(summaries)
    }

    /// Processes an authenticated management command, enforcing token scope and recording management audit events (Section 10 & 16).
    pub async fn execute_authenticated(
        &self,
        envelope: AuthenticatedManagementEnvelope,
        cancel: &CancellationFlag,
    ) -> ManagementResponse {
        match self.dispatch_authenticated(envelope, cancel).await {
            Ok(resp) => resp,
            Err(err) => {
                self.log_buffer.push(
                    "WARN",
                    "management",
                    format!("Command error [{:?}]: {}", err.code, err.message),
                );
                ManagementResponse::Error(err)
            }
        }
    }

    async fn dispatch_authenticated(
        &self,
        envelope: AuthenticatedManagementEnvelope,
        cancel: &CancellationFlag,
    ) -> Result<ManagementResponse, CoreError> {
        let required_scope = required_scope_for_request(&envelope.request);
        let token_id = self
            .verify_management_token_cached(&envelope.auth_token, required_scope)
            .await?;
        let actor = format!("token:{}", token_id.as_str());

        match envelope.request {
            r @ (ManagementRequest::GetDiagnostics
            | ManagementRequest::GetPairingOffer { .. }
            | ManagementRequest::StartPairingSessionV2 { .. }
            | ManagementRequest::CancelPairingSessionV2
            | ManagementRequest::ListPendingPairingRequests
            | ManagementRequest::ApprovePendingPairing { .. }
            | ManagementRequest::RejectPendingPairing { .. }
            | ManagementRequest::InitiateQrPairingV2 { .. }
            | ManagementRequest::InitiateSasPairingV2 { .. }
            | ManagementRequest::PollOutboundPairingV2 { .. }
            | ManagementRequest::ApprovePeerPairing { .. }
            | ManagementRequest::RevokePeerTrust { .. }
            | ManagementRequest::DeleteTrustedPeer { .. }
            | ManagementRequest::ListTrustedPeers
            | ManagementRequest::RotateDeviceCredentials
            | ManagementRequest::RevokeManagementToken { .. }
            | ManagementRequest::DiscoverLanPeers { .. }
            | ManagementRequest::SetLanDiscoveryResponder { .. }
            | ManagementRequest::ListDiscoveredPeers
            | ManagementRequest::UpdateDisplayName { .. }
            | ManagementRequest::UpdatePeerEndpoint { .. }
            | ManagementRequest::SetPeerAlias { .. }
            | ManagementRequest::SetEphemeralPeerEndpoint { .. }
            | ManagementRequest::ClearEphemeralPeerEndpoints { .. }
            | ManagementRequest::ListEphemeralPeerEndpoints
            | ManagementRequest::GetOrCreateDirectLinkCredentials
            | ManagementRequest::RotateDirectLinkCredentials
            | ManagementRequest::SavePeerDirectCredentials { .. }
            | ManagementRequest::GetPeerDirectCredentials { .. }
            | ManagementRequest::ListPeerDirectCredentialIds
            | ManagementRequest::AnnounceDirectPresence { .. }
            | ManagementRequest::ShutdownDaemon) => {
                self.dispatch_peers(r, &actor).await
            }
            r @ (ManagementRequest::RegisterLocalSourceCollection { .. }
            | ManagementRequest::ListSourceCollections
            | ManagementRequest::ListIndexedFiles { .. }
            | ManagementRequest::PreviewRouting { .. }
            | ManagementRequest::ListFileTypeMappings
            | ManagementRequest::UpsertFileTypeMapping { .. }
            | ManagementRequest::DeleteFileTypeMapping { .. }
            | ManagementRequest::RestoreDefaultFileTypeMappings
            | ManagementRequest::ListOrganizationPresets
            | ManagementRequest::UpsertOrganizationPreset { .. }
            | ManagementRequest::DeleteOrganizationPreset { .. }
            | ManagementRequest::RestoreDefaultOrganizationPresets
            | ManagementRequest::ListArchiveCatalog
            | ManagementRequest::QueryReceivedDestinationSummaries
            | ManagementRequest::ExportArchiveEntry { .. }
            | ManagementRequest::EvictSpoolObject { .. }
            | ManagementRequest::QueryAuditEvents { .. }
            | ManagementRequest::GetRecentLogs { .. }) => {
                self.dispatch_catalog(r).await
            }
            r @ (ManagementRequest::PingPeer { .. }
            | ManagementRequest::ListContracts
            | ManagementRequest::SubmitProposalToPeer { .. }
            | ManagementRequest::GetContractLocalPolicy { .. }
            | ManagementRequest::UpdateContractLocalPolicy { .. }
            | ManagementRequest::ProposeContract { .. }
            | ManagementRequest::ProposeOneTimeSend { .. }
            | ManagementRequest::TargetApproveContract { .. }
            | ManagementRequest::TargetRejectContract { .. }
            | ManagementRequest::PauseContract { .. }
            | ManagementRequest::ResumeContract { .. }
            | ManagementRequest::RevokeContract { .. }
            | ManagementRequest::DeleteContract { .. }
            | ManagementRequest::ReconcilePeerContracts { .. }
            | ManagementRequest::GetContractBindings { .. }
            | ManagementRequest::SetContractAlias { .. }) => {
                self.dispatch_contracts(r, &actor, cancel).await
            }
            r @ (ManagementRequest::GetActiveTransfers
            | ManagementRequest::CancelActiveTransfers
            | ManagementRequest::RunScanAndCapture { .. }
            | ManagementRequest::RunLocalIngestion { .. }
            | ManagementRequest::RunRemoteIngestion { .. }
            | ManagementRequest::GetContractProgress { .. }
            | ManagementRequest::ListDeliveries { .. }
            | ManagementRequest::RequestContractRefresh { .. }
            | ManagementRequest::GetContractRefreshStatus { .. }) => {
                self.dispatch_transfers(r, cancel).await
            }
            r @ (ManagementRequest::UpdateContractTargetRoot { .. }
            | ManagementRequest::ValidateContractDestination { .. }
            | ManagementRequest::AcknowledgeMissingEntries { .. }
            | ManagementRequest::CancelContractMigration { .. }
            | ManagementRequest::GetContractMigrationStatus { .. }
            | ManagementRequest::ListMigrationStatuses
            | ManagementRequest::GetDefaultDestinationRoot
            | ManagementRequest::SetDefaultDestinationRoot { .. }
            | ManagementRequest::ResolveSafSubfolder { .. }) => {
                self.dispatch_migration(r, &actor).await
            }
            r @ (ManagementRequest::QuerySyncFeed { .. }
            | ManagementRequest::DismissFeedEvent { .. }) => {
                self.dispatch_feed(r, &actor).await
            }
            r @ (ManagementRequest::ExportDatabaseBackup { .. }
            | ManagementRequest::ImportDatabaseBackup { .. }) => {
                self.dispatch_backup(r, &actor).await
            }
            ManagementRequest::SubscribeEvents { .. } => {
                Ok(ManagementResponse::EventSubscriptionStarted {
                    current_seq: self.event_hub.current_seq(),
                })
            }
            r @ (ManagementRequest::GetSchedulerStatus
            | ManagementRequest::UpdateSchedulerConfig { .. }
            | ManagementRequest::TriggerSyncNow { .. }
            | ManagementRequest::TriggerSyncAll
            | ManagementRequest::NotifyNetworkState { .. }
            | ManagementRequest::SetAppForeground { .. }
            | ManagementRequest::NotifySourceHint { .. }) => {
                self.dispatch_scheduler(r, cancel).await
            }
        }
    }

    pub(super) fn emit_typed_event(&self, kind: &str, summary: &str, payload: CoreEventPayload) {
        self.log_buffer.push("INFO", kind, summary);
        let _ = self.event_hub.emit(kind, summary, payload);
    }

    pub(super) fn emit_event(&self, kind: &str, summary: &str) {
        let payload = match kind {
            "contract" => {
                let _ = self
                    .scheduler_state
                    .notify_wake(SchedulerWakeEvent::ContractsUpdated);
                CoreEventPayload::ContractsChanged {
                    contract_id: None,
                    reason: summary.to_string(),
                }
            }
            "peer" | "trust" | "direct_link" => CoreEventPayload::PeersChanged {
                peer_device_id: None,
                reason: summary.to_string(),
            },
            "collection" | "observation" => CoreEventPayload::CollectionsChanged {
                collection_id: None,
                reason: summary.to_string(),
            },
            "feed" => CoreEventPayload::SyncFeedUpdated {
                latest_seq: None,
                open_attention_count: 0,
            },
            _ => CoreEventPayload::Generic {
                detail: summary.to_string(),
            },
        };
        self.emit_typed_event(kind, summary, payload);
    }

}
