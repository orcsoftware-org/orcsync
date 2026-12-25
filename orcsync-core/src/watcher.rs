//! Cross-platform OS filesystem watcher manager with per-collection debouncing,
//! `.orcsync_internal` filtering, `EMFILE`/`ENOSPC` graceful fallback, and deferred
//! retry support for locked files (ADR-0008 Phase 4).
//!
//! Desktop (`Linux` / `Windows` / `macOS`) uses `notify` (`inotify` / `ReadDirectoryChangesW` /
//! `FSEvents`). Android compiles a zero-overhead stub and receives change hints via
//! Kotlin `ContentObserver` (`NotifySourceHint` in Phase 5).

use crate::domain::CollectionId;
use crate::management::OrcsyncAgent;
use crate::platform::CancellationFlag;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Arc, Weak};

/// Above this many distinct dirty paths in one debounce window, escalate cleanly to a full scan.
pub const MAX_DIRTY_PATHS_BEFORE_FULL_SCAN: usize = 256;
/// Maximum coalescing latency before flushing a continuous burst of edits (milliseconds).
pub const MAX_COALESCE_LATENCY_MS: u64 = 5_000;
/// Delay before retrying transiently locked files (e.g., Windows `ERROR_SHARING_VIOLATION`).
pub const DEFERRED_RETRY_DELAY_MS: u64 = 1_500;
/// Maximum deferred retries per dirty path burst.
pub const MAX_DEFERRED_RETRIES: u8 = 5;

/// Normalizes a filesystem path relative to `root` into a POSIX-style logical path,
/// returning `None` if outside `root` or inside ignored internal/temp namespaces.
pub fn normalize_watched_rel_path(root: &Path, path: &Path) -> Option<String> {
    let rel = path.strip_prefix(root).ok()?;
    let mut parts = Vec::new();
    for comp in rel.components() {
        let s = comp.as_os_str().to_str()?;
        if s.is_empty() || s == "." {
            continue;
        }
        if s == ".." {
            return None;
        }
        parts.push(s);
    }
    if parts.is_empty() {
        return Some(String::new());
    }
    let joined = parts.join("/");
    if should_ignore_rel_path(&joined) {
        return None;
    }
    Some(joined)
}

/// Returns `true` for internal Orcsync staging/recovery paths and temporary write files
/// that MUST NOT trigger spurious watcher syncs.
pub fn should_ignore_rel_path(rel_path: &str) -> bool {
    let normalized = rel_path.replace('\\', "/");
    for segment in normalized.split('/') {
        if segment == crate::platform::RESERVED_INTERNAL_NAMESPACE {
            return true;
        }
        if segment.starts_with(".orcsync_tmp_") || segment.ends_with(".orcsync_tmp") {
            return true;
        }
    }
    false
}

#[cfg(not(target_os = "android"))]
mod desktop_impl {
    use super::*;
    use crate::domain::ContractState;
    use crate::scheduler::SchedulerWakeEvent;
    use notify::event::ModifyKind;
    use notify::{Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
    use std::collections::{BTreeMap, HashMap};
    use std::path::PathBuf;
    use std::sync::Mutex as StdMutex;
    use std::time::{Duration, Instant};
    use tokio::sync::mpsc;

    struct ActiveWatch {
        root_path: PathBuf,
        _watcher: RecommendedWatcher,
    }

    struct RawFsEvent {
        collection_id: CollectionId,
        root_path: PathBuf,
        event: notify::Result<Event>,
    }

    struct PendingDirtyBatch {
        dirty_paths: BTreeSet<String>,
        needs_full_scan: bool,
        first_event_at: Instant,
        last_event_at: Instant,
    }

    pub struct WatcherManager {
        agent_weak: Weak<OrcsyncAgent>,
        watches: StdMutex<BTreeMap<CollectionId, ActiveWatch>>,
        failed_collections: StdMutex<BTreeSet<CollectionId>>,
        raw_tx: StdMutex<Option<mpsc::UnboundedSender<RawFsEvent>>>,
        retry_counts: Arc<StdMutex<HashMap<(CollectionId, String), u8>>>,
    }

    impl WatcherManager {
        pub fn new(agent_weak: Weak<OrcsyncAgent>) -> Self {
            Self {
                agent_weak,
                watches: StdMutex::new(BTreeMap::new()),
                failed_collections: StdMutex::new(BTreeSet::new()),
                raw_tx: StdMutex::new(None),
                retry_counts: Arc::new(StdMutex::new(HashMap::new())),
            }
        }

        /// Starts the background debounce task that bridges `notify` OS events into `SyncScheduler`.
        pub fn start(self: &Arc<Self>, cancel: CancellationFlag) -> tokio::task::JoinHandle<()> {
            let (tx, mut rx) = mpsc::unbounded_channel::<RawFsEvent>();
            *self.raw_tx.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);
            let mgr = Arc::clone(self);

            tokio::spawn(async move {
                let mut pending: BTreeMap<CollectionId, PendingDirtyBatch> = BTreeMap::new();

                loop {
                    let next_flush_instant = mgr.earliest_flush_deadline(&pending);

                    tokio::select! {
                        biased;
                        _ = cancel.cancelled() => break,
                        maybe_raw = rx.recv() => {
                            let Some(raw) = maybe_raw else { break; };
                            mgr.ingest_raw_event(&mut pending, raw);
                        }
                        _ = async {
                            match next_flush_instant {
                                Some(deadline) => tokio::time::sleep_until(tokio::time::Instant::from_std(deadline)).await,
                                None => std::future::pending::<()>().await,
                            }
                        } => {
                            mgr.flush_due_batches(&mut pending);
                        }
                    }
                }

                mgr.shutdown();
            })
        }

        fn debounce_and_max_durations(&self) -> (Duration, Duration) {
            let debounce_ms = self
                .agent_weak
                .upgrade()
                .map(|a| a.scheduler_state().config().watcher_debounce_ms)
                .unwrap_or(1_500)
                .clamp(100, 30_000);
            let max_ms = MAX_COALESCE_LATENCY_MS.max(debounce_ms);
            (
                Duration::from_millis(debounce_ms),
                Duration::from_millis(max_ms),
            )
        }

        fn earliest_flush_deadline(
            &self,
            pending: &BTreeMap<CollectionId, PendingDirtyBatch>,
        ) -> Option<Instant> {
            let (debounce_dur, max_dur) = self.debounce_and_max_durations();
            pending
                .values()
                .map(|b| (b.last_event_at + debounce_dur).min(b.first_event_at + max_dur))
                .min()
        }

        fn ingest_raw_event(
            &self,
            pending: &mut BTreeMap<CollectionId, PendingDirtyBatch>,
            raw: RawFsEvent,
        ) {
            let now = Instant::now();
            match raw.event {
                Err(err) => {
                    if let Some(agent) = self.agent_weak.upgrade() {
                        agent.record_runtime_log(
                            "WARN",
                            "watcher",
                            format!(
                                "OS watcher error for collection {}: {err}; escalating to full scan",
                                raw.collection_id
                            ),
                        );
                    }
                    let batch = pending
                        .entry(raw.collection_id)
                        .or_insert_with(|| PendingDirtyBatch {
                            dirty_paths: BTreeSet::new(),
                            needs_full_scan: true,
                            first_event_at: now,
                            last_event_at: now,
                        });
                    batch.needs_full_scan = true;
                    batch.dirty_paths.clear();
                    batch.last_event_at = now;
                }
                Ok(ev) => {
                    // Ignore pure Access events (reading files during upload or AV scan MUST NOT re-trigger sync).
                    if matches!(ev.kind, EventKind::Access(_)) {
                        return;
                    }

                    let mut matched_any = false;
                    let mut escalate_full = ev.need_rescan();
                    let mut collected_rels: Vec<String> = Vec::new();

                    if !escalate_full {
                        for path in &ev.paths {
                            let Some(rel) = normalize_watched_rel_path(&raw.root_path, path) else {
                                continue;
                            };
                            if rel.is_empty() {
                                if matches!(
                                    ev.kind,
                                    EventKind::Create(_)
                                        | EventKind::Remove(_)
                                        | EventKind::Modify(ModifyKind::Name(_))
                                ) {
                                    escalate_full = true;
                                    matched_any = true;
                                }
                                continue;
                            }
                            if path.is_dir() {
                                // Directory created, moved, or removed -> escalate to full scan to catch nested files.
                                if matches!(
                                    ev.kind,
                                    EventKind::Create(_)
                                        | EventKind::Remove(_)
                                        | EventKind::Modify(ModifyKind::Name(_))
                                ) {
                                    escalate_full = true;
                                    matched_any = true;
                                }
                                // Plain directory metadata/mtime ripple from a child file write is ignored.
                                continue;
                            }
                            collected_rels.push(rel);
                            matched_any = true;
                        }
                    } else {
                        matched_any = true;
                    }

                    if !matched_any {
                        return;
                    }

                    let batch = pending
                        .entry(raw.collection_id)
                        .or_insert_with(|| PendingDirtyBatch {
                            dirty_paths: BTreeSet::new(),
                            needs_full_scan: false,
                            first_event_at: now,
                            last_event_at: now,
                        });
                    batch.last_event_at = now;
                    if escalate_full {
                        batch.needs_full_scan = true;
                        batch.dirty_paths.clear();
                    } else if !batch.needs_full_scan {
                        for rel in collected_rels {
                            batch.dirty_paths.insert(rel);
                            if batch.dirty_paths.len() > MAX_DIRTY_PATHS_BEFORE_FULL_SCAN {
                                batch.needs_full_scan = true;
                                batch.dirty_paths.clear();
                                break;
                            }
                        }
                    }
                }
            }
        }

        fn flush_due_batches(&self, pending: &mut BTreeMap<CollectionId, PendingDirtyBatch>) {
            let now = Instant::now();
            let (debounce_dur, max_dur) = self.debounce_and_max_durations();
            let due_keys: Vec<CollectionId> = pending
                .iter()
                .filter_map(|(cid, batch)| {
                    let deadline =
                        (batch.last_event_at + debounce_dur).min(batch.first_event_at + max_dur);
                    if now >= deadline {
                        Some(cid.clone())
                    } else {
                        None
                    }
                })
                .collect();

            let Some(agent) = self.agent_weak.upgrade() else {
                pending.clear();
                return;
            };

            for cid in due_keys {
                let Some(batch) = pending.remove(&cid) else {
                    continue;
                };
                let dirty_paths: Vec<String> = batch.dirty_paths.into_iter().collect();
                let full_scan = batch.needs_full_scan || dirty_paths.is_empty();
                let _ = agent.scheduler_state().notify_wake(
                    SchedulerWakeEvent::DirtyCollection {
                        collection_id: cid,
                        dirty_paths,
                        full_scan,
                    },
                );
            }
        }

        /// Reconciles active OS directory watches against the current set of `Active` outgoing
        /// POSIX source collections. Detaches watches for paused/revoked/deleted contracts.
        pub async fn sync_watched_collections(&self) {
            let Some(agent) = self.agent_weak.upgrade() else {
                return;
            };
            let local_id = agent.current_identity().await.metadata.device_id;
            let active_contracts = match agent.store().list_all_active_contracts().await {
                Ok(c) => c,
                Err(_) => return,
            };

            let mut desired: BTreeMap<CollectionId, PathBuf> = BTreeMap::new();
            for contract in active_contracts {
                if contract.source_device_id != local_id || contract.state != ContractState::Active
                {
                    continue;
                }
                let Ok(bindings) = agent
                    .store()
                    .list_contract_local_bindings(&contract.contract_id)
                    .await
                else {
                    continue;
                };
                for (_, src_col, _) in bindings {
                    let Some(col_id) = src_col else { continue };
                    if desired.contains_key(&col_id) {
                        continue;
                    }
                    if let Some(path_str) = agent.local_source_path_for_collection(&col_id).await {
                        let trimmed = path_str.trim();
                        if !trimmed.is_empty() && !trimmed.starts_with("content://") {
                            let pb = PathBuf::from(trimmed);
                            if pb.is_dir() {
                                desired.insert(col_id, pb);
                            }
                        }
                    }
                }
            }

            let raw_tx_opt = self.raw_tx.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let active_count;
            {
                let mut watches = self.watches.lock().unwrap_or_else(|e| e.into_inner());
                let mut failed = self
                    .failed_collections
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());

                // Detach handles for any collection no longer bound to an Active outgoing contract
                // or whose root path changed.
                watches.retain(|cid, w| desired.get(cid).is_some_and(|p| p == &w.root_path));
                failed.retain(|cid| desired.contains_key(cid));

                if let Some(ref tx) = raw_tx_opt {
                    for (col_id, root_path) in desired {
                        if watches.contains_key(&col_id) {
                            continue;
                        }
                        let tx_clone = tx.clone();
                        let cid_clone = col_id.clone();
                        let root_clone = root_path.clone();
                        let watcher_res = RecommendedWatcher::new(
                            move |res| {
                                let _ = tx_clone.send(RawFsEvent {
                                    collection_id: cid_clone.clone(),
                                    root_path: root_clone.clone(),
                                    event: res,
                                });
                            },
                            Config::default(),
                        )
                        .and_then(|mut watcher| {
                            watcher.watch(&root_path, RecursiveMode::Recursive)?;
                            Ok(watcher)
                        });

                        match watcher_res {
                            Ok(watcher) => {
                                failed.remove(&col_id);
                                watches.insert(
                                    col_id.clone(),
                                    ActiveWatch {
                                        root_path,
                                        _watcher: watcher,
                                    },
                                );
                                agent.record_runtime_log(
                                    "INFO",
                                    "watcher",
                                    format!("Started OS filesystem watcher for collection {col_id}"),
                                );
                            }
                            Err(err) => {
                                failed.insert(col_id.clone());
                                agent.record_runtime_log(
                                    "WARN",
                                    "watcher",
                                    format!(
                                        "Could not start OS watcher for collection {col_id} ({err}); falling back to periodic scan"
                                    ),
                                );
                            }
                        }
                    }
                }
                active_count = watches.len();
            }

            agent
                .scheduler_state()
                .set_watcher_active_collections(active_count);
            agent.scheduler_state().emit_scheduler_status();
        }

        /// Re-queues transiently locked paths (e.g. Windows `ERROR_SHARING_VIOLATION`) after a
        /// bounded delay without polluting Sync Feed with false errors.
        pub fn schedule_deferred_retry(
            self: &Arc<Self>,
            collection_id: CollectionId,
            paths: Vec<String>,
        ) {
            if paths.is_empty() {
                return;
            }
            let mut eligible = Vec::new();
            {
                let mut counts = self.retry_counts.lock().unwrap_or_else(|e| e.into_inner());
                for p in paths {
                    let count = counts.entry((collection_id.clone(), p.clone())).or_insert(0);
                    if *count < MAX_DEFERRED_RETRIES {
                        *count += 1;
                        eligible.push(p);
                    }
                }
            }
            if eligible.is_empty() {
                return;
            }
            let weak = self.agent_weak.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(DEFERRED_RETRY_DELAY_MS)).await;
                if let Some(agent) = weak.upgrade() {
                    let _ = agent.scheduler_state().notify_wake(
                        SchedulerWakeEvent::DirtyCollection {
                            collection_id,
                            dirty_paths: eligible,
                            full_scan: false,
                        },
                    );
                }
            });
        }

        pub fn clear_deferred_retries(&self, collection_id: &CollectionId, paths: &[String]) {
            if let Ok(mut counts) = self.retry_counts.lock() {
                for p in paths {
                    counts.remove(&(collection_id.clone(), p.clone()));
                }
            }
        }

        pub fn is_watching(&self, collection_id: &CollectionId) -> bool {
            self.watches
                .lock()
                .map(|w| w.contains_key(collection_id))
                .unwrap_or(false)
        }

        pub fn active_watch_count(&self) -> usize {
            self.watches.lock().map(|w| w.len()).unwrap_or(0)
        }

        pub fn shutdown(&self) {
            *self.raw_tx.lock().unwrap_or_else(|e| e.into_inner()) = None;
            self.watches.lock().unwrap_or_else(|e| e.into_inner()).clear();
            self.failed_collections
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clear();
            if let Some(agent) = self.agent_weak.upgrade() {
                agent.scheduler_state().set_watcher_active_collections(0);
            }
        }
    }
}

#[cfg(target_os = "android")]
mod android_stub {
    use super::*;

    pub struct WatcherManager;

    impl WatcherManager {
        pub fn new(_agent_weak: Weak<OrcsyncAgent>) -> Self {
            Self
        }

        pub fn start(self: &Arc<Self>, cancel: CancellationFlag) -> tokio::task::JoinHandle<()> {
            tokio::spawn(async move {
                cancel.cancelled().await;
            })
        }

        pub async fn sync_watched_collections(&self) {}

        pub fn schedule_deferred_retry(
            self: &Arc<Self>,
            _collection_id: CollectionId,
            _paths: Vec<String>,
        ) {
        }

        pub fn clear_deferred_retries(&self, _collection_id: &CollectionId, _paths: &[String]) {}

        pub fn is_watching(&self, _collection_id: &CollectionId) -> bool {
            false
        }

        pub fn active_watch_count(&self) -> usize {
            0
        }

        pub fn shutdown(&self) {}
    }
}

#[cfg(not(target_os = "android"))]
pub use desktop_impl::WatcherManager;
#[cfg(target_os = "android")]
pub use android_stub::WatcherManager;

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn filters_internal_and_temp_paths_and_normalizes_separators() {
        assert!(should_ignore_rel_path(".orcsync_internal/staging/abc.part"));
        assert!(should_ignore_rel_path("sub/.orcsync_internal/recovery.json"));
        assert!(should_ignore_rel_path("photos/.orcsync_tmp_1234"));
        assert!(should_ignore_rel_path("photos/file.orcsync_tmp"));
        assert!(!should_ignore_rel_path("photos/IMG_0001.jpg"));

        let root = PathBuf::from("/tmp/orcsync_watch_root");
        assert_eq!(
            normalize_watched_rel_path(&root, &root.join("sub/photo.jpg")),
            Some("sub/photo.jpg".to_string())
        );
        assert_eq!(
            normalize_watched_rel_path(&root, &root.join(".orcsync_internal/stage.tmp")),
            None
        );
        assert_eq!(
            normalize_watched_rel_path(&root, &PathBuf::from("/etc/passwd")),
            None
        );
    }
}
