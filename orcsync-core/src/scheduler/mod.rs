//! Core-owned background sync scheduler, peer reachability tracker, and batched sync runner
//! (ADR-0008 Phase 3).

mod reachability;
mod sync_runner;

pub use reachability::{PeerReachabilitySnapshot, PeerReachabilityTracker, PEER_BACKOFF_STEPS_SECS};
pub use sync_runner::{SyncRunRequest, SyncRunResult, SyncRunner};

use crate::discovery::ORCSYNC_DISCOVERY_PORT;
use crate::domain::{
    CollectionId, ContractId, ContractState, CoreError, NetworkTransportKind, SchedulerConfig,
    SchedulerStatusSummary,
};
use crate::management::{CoreEventPayload, EventHub, OrcsyncAgent};
use crate::platform::CancellationFlag;
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock as StdRwLock};
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};

/// Default periodic auto-sync interval when no OS filesystem watcher is active (seconds).
const FALLBACK_POLL_INTERVAL_SECS: u64 = 45;

/// Asynchronous trigger events sent into the running [`SyncScheduler`] loop.
pub enum SchedulerWakeEvent {
    TriggerSyncNow {
        contract_id: ContractId,
        revision: u64,
        respond: Option<oneshot::Sender<Result<Option<SyncRunResult>, CoreError>>>,
    },
    TriggerSyncAll,
    DirtyCollection {
        collection_id: CollectionId,
        dirty_paths: Vec<String>,
        full_scan: bool,
    },
    NetworkStateChanged {
        online: bool,
        transport: NetworkTransportKind,
    },
    AppForegroundChanged {
        foreground: bool,
    },
    ConfigUpdated,
    ContractsUpdated,
    ReconcileNow,
}

/// Shared scheduler state embedded inside [`OrcsyncAgent`].
pub struct SchedulerState {
    event_hub: Arc<EventHub>,
    config: StdRwLock<SchedulerConfig>,
    online: AtomicBool,
    transport: StdRwLock<NetworkTransportKind>,
    app_foreground: AtomicBool,
    has_active_outgoing: AtomicBool,
    watcher_active_collections: AtomicUsize,
    next_reconcile_at: StdRwLock<Option<DateTime<Utc>>>,
    wake_tx: StdRwLock<Option<mpsc::UnboundedSender<SchedulerWakeEvent>>>,
    reachability: Arc<PeerReachabilityTracker>,
    runner: Arc<SyncRunner>,
}

impl SchedulerState {
    pub fn new(event_hub: Arc<EventHub>, initial_config: SchedulerConfig) -> Self {
        let reachability = Arc::new(PeerReachabilityTracker::new(Arc::clone(&event_hub)));
        let runner = Arc::new(SyncRunner::new());
        Self {
            event_hub,
            config: StdRwLock::new(initial_config),
            online: AtomicBool::new(true),
            transport: StdRwLock::new(NetworkTransportKind::Wifi),
            app_foreground: AtomicBool::new(true),
            has_active_outgoing: AtomicBool::new(false),
            watcher_active_collections: AtomicUsize::new(0),
            next_reconcile_at: StdRwLock::new(None),
            wake_tx: StdRwLock::new(None),
            reachability,
            runner,
        }
    }

    pub fn config(&self) -> SchedulerConfig {
        self.config.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn set_config(&self, config: SchedulerConfig) {
        *self.config.write().unwrap_or_else(|e| e.into_inner()) = config;
    }

    pub fn reachability(&self) -> &Arc<PeerReachabilityTracker> {
        &self.reachability
    }

    pub fn runner(&self) -> &Arc<SyncRunner> {
        &self.runner
    }

    pub fn is_online(&self) -> bool {
        self.online.load(Ordering::SeqCst)
    }

    pub fn transport(&self) -> NetworkTransportKind {
        *self.transport.read().unwrap_or_else(|e| e.into_inner())
    }

    pub fn is_app_foreground(&self) -> bool {
        self.app_foreground.load(Ordering::SeqCst)
    }

    pub fn set_has_active_outgoing(&self, has_outgoing: bool) {
        self.has_active_outgoing.store(has_outgoing, Ordering::SeqCst);
    }

    pub fn set_watcher_active_collections(&self, count: usize) {
        self.watcher_active_collections
            .store(count, Ordering::SeqCst);
    }

    pub fn watcher_active_collections(&self) -> usize {
        self.watcher_active_collections.load(Ordering::SeqCst)
    }

    pub fn set_next_reconcile_at(&self, at: Option<DateTime<Utc>>) {
        *self
            .next_reconcile_at
            .write()
            .unwrap_or_else(|e| e.into_inner()) = at;
    }

    pub fn status_summary(&self) -> SchedulerStatusSummary {
        let cfg = self.config();
        SchedulerStatusSummary {
            auto_sync_enabled: cfg.auto_sync_enabled,
            active_sync_count: self.runner.active_sync_count(),
            watcher_active_collections: self.watcher_active_collections(),
            next_reconcile_at: *self
                .next_reconcile_at
                .read()
                .unwrap_or_else(|e| e.into_inner()),
        }
    }

    pub fn emit_scheduler_status(&self) {
        let status = self.status_summary();
        self.event_hub.emit(
            "scheduler",
            "scheduler_state_changed",
            CoreEventPayload::SchedulerStateChanged { status },
        );
    }

    /// Emits an idle/low-power `PowerRequirementChanged` event reflecting current scheduler config,
    /// active outgoing contracts, and Direct Link transport state.
    pub fn emit_idle_power_requirement(&self) {
        if self.runner.is_high_power_active() {
            return;
        }
        let cfg = self.config();
        let has_outgoing = self.has_active_outgoing.load(Ordering::SeqCst);
        let direct_active = self.transport() == NetworkTransportKind::DirectLink;
        let keep_alive = direct_active || (cfg.auto_sync_enabled && has_outgoing);
        let status_text = if direct_active {
            "Direct Link active".to_string()
        } else if !self.is_online() {
            "Waiting for Wi-Fi (low power)".to_string()
        } else if keep_alive {
            "Ready for automatic sync (low power)".to_string()
        } else {
            "Idle".to_string()
        };
        self.event_hub.emit(
            "power",
            "power_requirement_idle",
            CoreEventPayload::PowerRequirementChanged {
                keep_alive,
                high_power: false,
                status_text,
            },
        );
    }

    pub fn notify_wake(&self, event: SchedulerWakeEvent) -> bool {
        let guard = self.wake_tx.read().unwrap_or_else(|e| e.into_inner());
        if let Some(ref tx) = *guard {
            tx.send(event).is_ok()
        } else {
            false
        }
    }

    pub fn apply_network_state_immediate(
        &self,
        agent: &OrcsyncAgent,
        online: bool,
        transport: NetworkTransportKind,
    ) {
        self.online.store(online, Ordering::SeqCst);
        *self.transport.write().unwrap_or_else(|e| e.into_inner()) = transport;
        if !online && transport != NetworkTransportKind::DirectLink {
            let _ = agent.cancel_active_transfers();
            self.reachability.mark_all_offline_on_network_loss(false);
            self.emit_idle_power_requirement();
            self.emit_scheduler_status();
        } else if online {
            self.reachability.reset_all_backoffs();
            self.emit_idle_power_requirement();
            self.emit_scheduler_status();
        }
    }

    pub fn apply_app_foreground_immediate(&self, foreground: bool) {
        let was_fg = self.app_foreground.swap(foreground, Ordering::SeqCst);
        if foreground && !was_fg {
            self.reachability.reset_all_backoffs();
        }
    }

    fn install_wake_sender(&self, tx: mpsc::UnboundedSender<SchedulerWakeEvent>) {
        *self.wake_tx.write().unwrap_or_else(|e| e.into_inner()) = Some(tx);
    }

    fn clear_wake_sender(&self) {
        *self.wake_tx.write().unwrap_or_else(|e| e.into_inner()) = None;
    }

    fn effective_periodic_interval(&self) -> Duration {
        let cfg = self.config();
        let configured_secs = cfg.full_reconcile_interval_secs.max(1);
        if self.watcher_active_collections() > 0 {
            Duration::from_secs(configured_secs)
        } else {
            Duration::from_secs(configured_secs.min(FALLBACK_POLL_INTERVAL_SECS).max(1))
        }
    }
}

/// Autonomous background sync scheduler running inside `orcsync-daemon` and Android embedded core.
pub struct SyncScheduler;

impl SyncScheduler {
    /// Spawns the scheduler background loop tied to `cancel`. Never blocks the caller.
    pub fn spawn(agent: Arc<OrcsyncAgent>, cancel: CancellationFlag) -> tokio::task::JoinHandle<()> {
        let (tx, mut rx) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            agent.scheduler_state().install_wake_sender(tx);
            let _watcher_handle = agent.watcher_manager().start(cancel.clone());
            agent.watcher_manager().sync_watched_collections().await;
            Self::refresh_active_outgoing_flag(&agent).await;
            agent.scheduler_state().emit_idle_power_requirement();
            agent.scheduler_state().emit_scheduler_status();

            // Startup pass (asynchronous after init): reconcile peers first, then run auto-sync.
            if !cancel.is_cancelled()
                && agent.scheduler_state().is_online()
                && agent.scheduler_state().config().auto_sync_enabled
            {
                Self::run_reconcile_then_auto_sync(&agent, &cancel).await;
            }

            let mut next_tick = Self::compute_next_deadline(&agent);

            loop {
                tokio::select! {
                    biased;
                    _ = cancel.cancelled() => break,
                    maybe_ev = rx.recv() => {
                        let Some(ev) = maybe_ev else { break; };
                        Self::handle_wake_event(&agent, ev, &cancel).await;
                        next_tick = Self::compute_next_deadline(&agent);
                    }
                    _ = tokio::time::sleep_until(next_tick) => {
                        if agent.scheduler_state().is_online()
                            && agent.scheduler_state().config().auto_sync_enabled
                        {
                            Self::run_reconcile_then_auto_sync(&agent, &cancel).await;
                        }
                        next_tick = Self::compute_next_deadline(&agent);
                    }
                }
            }

            agent.watcher_manager().shutdown();
            agent.scheduler_state().clear_wake_sender();
            agent.scheduler_state().set_next_reconcile_at(None);
        })
    }

    fn compute_next_deadline(agent: &Arc<OrcsyncAgent>) -> tokio::time::Instant {
        let state = agent.scheduler_state();
        let interval = state.effective_periodic_interval();
        let now_utc = Utc::now();
        let periodic_utc = now_utc + ChronoDuration::from_std(interval).unwrap_or(ChronoDuration::seconds(45));
        let next_utc = match state.reachability().earliest_retry_at() {
            Some(retry_at) if retry_at < periodic_utc => {
                if retry_at <= now_utc {
                    now_utc + ChronoDuration::seconds(1)
                } else {
                    retry_at
                }
            }
            _ => periodic_utc,
        };
        state.set_next_reconcile_at(Some(next_utc));
        let wait_std = (next_utc - now_utc)
            .to_std()
            .unwrap_or_else(|_| Duration::from_secs(1))
            .max(Duration::from_millis(250));
        tokio::time::Instant::now() + wait_std
    }

    async fn refresh_active_outgoing_flag(agent: &Arc<OrcsyncAgent>) {
        let local_id = agent.current_identity().await.metadata.device_id;
        let has_outgoing = agent
            .store()
            .list_all_active_contracts()
            .await
            .map(|list| list.iter().any(|c| c.source_device_id == local_id))
            .unwrap_or(false);
        agent.scheduler_state().set_has_active_outgoing(has_outgoing);
    }

    async fn handle_wake_event(
        agent: &Arc<OrcsyncAgent>,
        event: SchedulerWakeEvent,
        cancel: &CancellationFlag,
    ) {
        match event {
            SchedulerWakeEvent::TriggerSyncNow {
                contract_id,
                revision,
                respond,
            } => {
                if let Ok(Some(stored)) = agent
                    .store()
                    .get_contract_revision(&contract_id, revision)
                    .await
                {
                    agent
                        .scheduler_state()
                        .reachability()
                        .reset_peer_backoff(&stored.target_device_id);
                }
                agent
                    .scheduler_state()
                    .runner()
                    .mark_contract_dirty(&contract_id, revision);
                let ag = Arc::clone(agent);
                let c = cancel.clone();
                tokio::spawn(async move {
                    let res = ag
                        .scheduler_state()
                        .runner()
                        .run_contract_sync(
                            &ag,
                            SyncRunRequest {
                                contract_id,
                                revision,
                                is_background_auto_sync: false,
                                dirty_paths: None,
                            },
                            &c,
                        )
                        .await;
                    if let Some(tx) = respond {
                        let _ = tx.send(res);
                    }
                });
            }
            SchedulerWakeEvent::TriggerSyncAll => {
                agent.scheduler_state().reachability().reset_all_backoffs();
                agent.scheduler_state().runner().mark_all_dirty();
                let ag = Arc::clone(agent);
                let c = cancel.clone();
                tokio::spawn(async move {
                    Self::run_outgoing_contracts_sync(&ag, false, &c).await;
                });
            }
            SchedulerWakeEvent::DirtyCollection {
                collection_id,
                dirty_paths,
                full_scan,
            } => {
                if !agent.scheduler_state().is_online()
                    || !agent.scheduler_state().config().auto_sync_enabled
                {
                    return;
                }
                let paths = if full_scan { None } else { Some(dirty_paths) };
                Self::run_contracts_for_collection(agent, &collection_id, paths, cancel).await;
            }
            SchedulerWakeEvent::NetworkStateChanged { online, transport } => {
                let state = agent.scheduler_state();
                state.online.store(online, Ordering::SeqCst);
                *state.transport.write().unwrap_or_else(|e| e.into_inner()) = transport;

                if !online && transport != NetworkTransportKind::DirectLink {
                    let cancelled = agent.cancel_active_transfers();
                    if cancelled > 0 {
                        agent.record_runtime_log(
                            "INFO",
                            "scheduler",
                            format!("Network offline: cancelled {cancelled} active transfer(s)"),
                        );
                    }
                    state.reachability().mark_all_offline_on_network_loss(false);
                    state.emit_idle_power_requirement();
                    state.emit_scheduler_status();
                } else if online {
                    state.reachability().reset_all_backoffs();
                    state.emit_idle_power_requirement();
                    let cfg = state.config();
                    if transport == NetworkTransportKind::Wifi
                        && (state.is_app_foreground()
                            || cfg.allow_background_lan_discovery
                            || !cfg!(target_os = "android"))
                    {
                        let _ = agent
                            .run_lan_discovery_burst_internal(1200, ORCSYNC_DISCOVERY_PORT)
                            .await;
                    }
                    // Strictly await control-plane reconciliation before auto-sync on reconnect.
                    Self::reconcile_eligible_peers(agent, cancel).await;
                    if cfg.auto_sync_enabled {
                        Self::run_outgoing_contracts_sync(agent, true, cancel).await;
                    }
                }
            }
            SchedulerWakeEvent::AppForegroundChanged { foreground } => {
                let state = agent.scheduler_state();
                let was_fg = state.app_foreground.swap(foreground, Ordering::SeqCst);
                if foreground && !was_fg {
                    state.reachability().reset_all_backoffs();
                    if state.is_online() {
                        Self::reconcile_eligible_peers(agent, cancel).await;
                        if state.config().auto_sync_enabled {
                            Self::run_outgoing_contracts_sync(agent, true, cancel).await;
                        }
                    }
                }
            }
            SchedulerWakeEvent::ConfigUpdated => {
                agent.watcher_manager().sync_watched_collections().await;
                Self::refresh_active_outgoing_flag(agent).await;
                agent.scheduler_state().emit_idle_power_requirement();
                agent.scheduler_state().emit_scheduler_status();
                if agent.scheduler_state().is_online()
                    && agent.scheduler_state().config().auto_sync_enabled
                {
                    Self::run_reconcile_then_auto_sync(agent, cancel).await;
                }
            }
            SchedulerWakeEvent::ContractsUpdated => {
                agent.watcher_manager().sync_watched_collections().await;
                Self::refresh_active_outgoing_flag(agent).await;
                agent.scheduler_state().runner().mark_all_dirty();
                agent.scheduler_state().emit_idle_power_requirement();
                agent.scheduler_state().emit_scheduler_status();
                if agent.scheduler_state().is_online()
                    && agent.scheduler_state().config().auto_sync_enabled
                {
                    Self::run_outgoing_contracts_sync(agent, true, cancel).await;
                }
            }
            SchedulerWakeEvent::ReconcileNow => {
                if agent.scheduler_state().is_online() {
                    Self::reconcile_eligible_peers(agent, cancel).await;
                }
            }
        }
    }

    async fn run_reconcile_then_auto_sync(agent: &Arc<OrcsyncAgent>, cancel: &CancellationFlag) {
        if cancel.is_cancelled() {
            return;
        }
        Self::refresh_active_outgoing_flag(agent).await;
        Self::reconcile_eligible_peers(agent, cancel).await;
        if cancel.is_cancelled() || !agent.scheduler_state().is_online() {
            return;
        }
        if agent.scheduler_state().config().auto_sync_enabled {
            Self::run_outgoing_contracts_sync(agent, true, cancel).await;
        }
    }

    async fn reconcile_eligible_peers(agent: &Arc<OrcsyncAgent>, cancel: &CancellationFlag) {
        let Ok(peers) = agent.store().list_trusted_peers().await else {
            return;
        };
        let now = Utc::now();
        let reachability = agent.scheduler_state().reachability();
        for peer in peers {
            if cancel.is_cancelled() || !agent.scheduler_state().is_online() {
                break;
            }
            if peer.revoked {
                continue;
            }
            if !reachability.is_peer_eligible(&peer.device_id, now) {
                continue;
            }
            // Only probe peers that have a known persisted or ephemeral endpoint.
            if agent.resolve_peer_socket_addr(&peer.device_id).await.is_err() {
                continue;
            }
            let _ = agent.reconcile_contracts_with_peer(&peer.device_id).await;
        }
    }

    async fn run_outgoing_contracts_sync(
        agent: &Arc<OrcsyncAgent>,
        is_background_auto_sync: bool,
        cancel: &CancellationFlag,
    ) {
        let local_id = agent.current_identity().await.metadata.device_id;
        let Ok(active_contracts) = agent.store().list_all_active_contracts().await else {
            return;
        };
        let now = Utc::now();
        let reachability = agent.scheduler_state().reachability();
        let runner = agent.scheduler_state().runner();

        for contract in active_contracts {
            if cancel.is_cancelled() || !agent.scheduler_state().is_online() {
                break;
            }
            if contract.source_device_id != local_id || contract.state != ContractState::Active {
                continue;
            }
            if is_background_auto_sync
                && !reachability.is_peer_eligible(&contract.target_device_id, now)
            {
                continue;
            }
            let _ = runner
                .run_contract_sync(
                    agent,
                    SyncRunRequest {
                        contract_id: contract.contract_id,
                        revision: contract.revision,
                        is_background_auto_sync,
                        dirty_paths: None,
                    },
                    cancel,
                )
                .await;
        }
    }

    async fn run_contracts_for_collection(
        agent: &Arc<OrcsyncAgent>,
        collection_id: &CollectionId,
        dirty_paths: Option<Vec<String>>,
        cancel: &CancellationFlag,
    ) {
        let local_id = agent.current_identity().await.metadata.device_id;
        let Ok(active_contracts) = agent.store().list_all_active_contracts().await else {
            return;
        };
        let now = Utc::now();
        let reachability = agent.scheduler_state().reachability();
        let runner = agent.scheduler_state().runner();
        let mut target_contracts = Vec::new();
        let mut seen = BTreeSet::new();

        for contract in active_contracts {
            if contract.source_device_id != local_id || contract.state != ContractState::Active {
                continue;
            }
            let Ok(bindings) = agent
                .store()
                .list_contract_local_bindings(&contract.contract_id)
                .await
            else {
                continue;
            };
            let uses_collection = bindings
                .iter()
                .any(|(_, src, _)| src.as_ref() == Some(collection_id));
            if uses_collection && seen.insert((contract.contract_id.clone(), contract.revision)) {
                target_contracts.push(contract);
            }
        }

        for contract in target_contracts {
            if cancel.is_cancelled() || !agent.scheduler_state().is_online() {
                break;
            }
            if !reachability.is_peer_eligible(&contract.target_device_id, now) {
                continue;
            }
            runner.mark_contract_dirty(&contract.contract_id, contract.revision);
            let _ = runner
                .run_contract_sync(
                    agent,
                    SyncRunRequest {
                        contract_id: contract.contract_id,
                        revision: contract.revision,
                        is_background_auto_sync: true,
                        dirty_paths: dirty_paths.clone(),
                    },
                    cancel,
                )
                .await;
        }
    }
}
