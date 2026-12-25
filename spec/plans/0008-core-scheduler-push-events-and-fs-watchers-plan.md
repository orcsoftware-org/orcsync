# Implementation Plan — ADR-0008: Core-Owned Sync Scheduler, Push Event Stream & OS Filesystem Watchers

- **Status**: Completed (Phases 1–5)
- **Scope**: Move auto-sync scheduling, peer reachability tracking, and batched sync orchestration from Flutter into `orcsync-core`; replace UI polling loops with a typed push event stream over IPC and Android FFI; add OS filesystem watchers (`notify` on desktop, `ContentObserver` hints on Android) with targeted dirty-path scanning in `ObservationEngine`.
- **Verification Gate**: Run `make gen-contracts` whenever management wire DTOs/commands/events change, and verify every phase independently with `make check` (`flutter analyze`, `check-contracts`, `cargo test`, `flutter test`) and `make daemon` before committing.

---

## Architecture & Design Decisions

### D1. Core-Owned Sync Orchestration & Scheduler
- **Single source of truth for syncing**: Both manual **Sync Now** and background auto-sync execute the same batched pipeline inside `orcsync-core` (`SyncRunner`), preserving the fast-start batch ramp (`5 files / 16 MiB` → `50 files / 256 MiB`, `direct_stream_no_spool: true`, `reuse_cached_enumeration: batch > 1`), zero-work TCP short-circuit (skip mTLS connect when 0 pending deliveries), and automatic transient reconnect/resume.
- **Autonomous headless desktop daemon**: `orcsync-daemon` spawns `SyncScheduler` on startup so closing the desktop GUI window no longer pauses outgoing auto-sync or bilateral contract reconciliation.
- **Persistent scheduler config**: `auto_sync_enabled`, `full_reconcile_interval_secs`, and `watcher_debounce_ms` live in SQLite `node_settings` (migrating one-time from Flutter's `app_prefs.json` on first upgrade).
- **Peer reachability invariant preserved**: Only verified mTLS TCP contacts (`ReconcileContracts`, `QueryPeerCapabilities`, active ingestion, or authenticated inbound peer connections on `PeerTargetServer`) promote a peer to `online_wifi` / `online_direct`. UDP `42024` discovery beacons remain untrusted endpoint hints only — preventing Green → Offline blinking when UDP succeeds but inbound TCP is firewalled. Keep peers on their last known reachability state during background/tab-switch probes (never flickering to `"Checking…"`), and always await control-plane reconciliation before triggering auto-sync on startup or Wi-Fi reconnect.
- **Explicit daemon stop preserved**: Desktop tray `"Quit ORCSync (Stop Background Sync)"` (Windows/Linux/macOS) and Settings shutdown continue stopping `orcsync-daemon` cleanly via `ShutdownDaemon`, while merely closing the UI window lets `orcsync-daemon` continue headless background sync.

### D2. Typed Push Event Stream (IPC + Android FFI)
- **Upgrade existing `OrcsyncAgent::event_tx`**: Evolve `SequencedManagementEvent` to carry a typed, schema-exported `payload: CoreEventPayload` (`#[serde(tag = "type", rename_all = "snake_case")]`) emitted by `ActiveTransferTracker` (throttled ~250 ms + immediate start/finish), `PeerTargetServer`, `MigrationEngine`, `SyncScheduler`, and management handlers.
- **Desktop IPC streaming**: `LoopbackManagementServer` supports `ManagementRequest::SubscribeEvents { after_seq }` on a dedicated persistent loopback TCP socket that stays open and pushes 4-byte BE length-prefixed JSON `SequencedManagementEvent` frames (with 30 s keepalive and `ResyncRequired` on lag/reconnect).
- **Android FFI long-poll streaming**: Export `orcsync_core_poll_events(auth_token, after_seq, timeout_ms, max_events) -> *mut c_char` backed by `tokio::select!` on `event_rx.recv()`, `cancel.cancelled()`, and timeout. A dedicated lightweight Dart event isolate consumes batched events without unsafe C-to-Dart callbacks (`NativeCallable`) and wakes immediately on `orcsync_core_shutdown()` (preserving deadlock-free shutdown).
- **Android power invariant preserved**: `SyncScheduler` emits `PowerRequirementChanged { keep_alive, high_power, status_text }`. `OrcsyncSyncService` holds `PARTIAL_WAKE_LOCK` + `WIFI_MODE_FULL_LOW_LATENCY` **strictly** when `high_power == true` (active transfers or migrations) and releases them immediately when idle.

### D3. OS Filesystem Watchers & Targeted Dirty-Path Observation
- **Desktop (`notify` crate)**: `WatcherManager` watches only `source_collections` bound to at least one `Active` outgoing contract (attaching/detaching dynamically on contract lifecycle changes). Filters out `.orcsync_internal/` and symlinks, coalesces bursts (`1500 ms` quiet debounce, `5000 ms` max latency), and caps dirty path sets (`MAX_DIRTY_PATHS_BEFORE_FULL_SCAN = 256`) before escalating to a full scan.
- **Targeted scanning in `ObservationEngine`**: `run_targeted_scan_and_capture()` stats and reconciles only dirty relative paths (plus indexed entries under dirty directory prefixes) instead of walking the full tree. Properly respects `FromActivation` baselines (escalating to one `Complete` scan if baseline status is still `pending`).
- **Write-stability guard**: Files whose `(size, mtime)` keep changing or fail open on Windows with `ERROR_SHARING_VIOLATION` are re-deferred with short retry backoff rather than emitting false transfer errors.
- **Android change hints (`ContentObserver`)**: Kotlin registers lightweight, debounced `ContentObserver`s on active SAF tree URIs and `MediaStore` external content (active only while foregrounded or while `OrcsyncSyncService` is running for active outgoing contracts), calling `NotifySourceHint` into Rust to invalidate `enumeration_cache` and wake `SyncScheduler` after a `2500 ms` burst coalesce.
- **Periodic safety-net reconciliation**: Full tree walk remains as a low-frequency fallback (`15 min` when watcher/observer is healthy, `5 min` when unavailable) so missed OS events never cause silent drift.

---

## Phase Overview

| Phase | Scope | Key Deliverables & Verification |
| --- | --- | --- |
| **Phase 1** | Typed `CoreEventPayload` Bus & Multi-Subsystem Event Producers | Extend `SequencedManagementEvent` with typed `CoreEventPayload`; wire emission hooks in `ActiveTransferTracker`, `PeerTargetServer`, `MigrationEngine`, and `OrcsyncAgent`; add `ResyncRequired` lag handling + ring buffer replay; export schema/goldens & unit tests. |
| **Phase 2** | Push Event Transport (Desktop IPC Stream + Android FFI Long-Poll) & Dart `backend.events` | Add `SubscribeEvents` streaming mode in `LoopbackManagementServer`, `orcsync_core_poll_events` in `ffi.rs`, unified `Stream<SequencedManagementEvent> get events` on `OrcsyncBackend`, reconnect/lag handling, and cross-layer integration tests. |
| **Phase 3** | Core-Owned `SyncRunner`, `SyncScheduler` & Peer Reachability Monitor | Move batched sync loop, auto-sync backoff (`45s`→`600s`), peer reachability state machine, control-plane reconciliation, and `PowerRequirementChanged` into `orcsync-core/src/scheduler/`; add `GetSchedulerStatus`, `UpdateSchedulerConfig`, `TriggerSyncNow`, `NotifyNetworkState`, `SetAppForeground`; spawn scheduler in `orcsync-daemon` and `ffi.rs`. |
| **Phase 4** | Desktop OS Filesystem Watchers (`notify`) & Targeted Dirty-Path Observation | Add exact-pinned `notify` dependency (MSRV 1.85 verified); implement `WatcherManager` (`src/watcher.rs`) with debounce/coalescing/overflow fallback + `.orcsync_internal` filtering; add `ObservationEngine::run_targeted_scan_and_capture()` with `FromActivation` & Windows sharing-violation guards; connect watcher triggers to `SyncScheduler`. |
| **Phase 5** | Android `ContentObserver` Source Hints & Flutter Migration off Polling | Add Kotlin `SourceChangeObserver.kt` + `NotifySourceHint` command; replace Flutter polling timers (`_pollTimer`, `_liveTransferTimer`, `_migrationPollTimer`, `_autoSyncTimer`, `batchProgressTimer`) with reactive `backend.events` handlers in `AppController` & slimmed `SyncLifecycleCoordinator`; update docs & end-to-end tests. |

---

## Phase 1: Typed `CoreEventPayload` Bus & Event Producers

### Files to Modify / Create
- `orcsync-core/src/management/events.rs` *(new)*:
  - Define `CoreEventPayload` (`#[serde(tag = "type", rename_all = "snake_case")]`, `#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]`):
    - `TransferProgress { transfers: Vec<ActiveTransferSnapshot> }`
    - `ContractSyncStateChanged { contract_id: ContractId, revision: u64, phase: SyncRunPhase, status_text: String, error: Option<CoreError> }`
    - `ContractsChanged { contract_id: Option<ContractId>, reason: String }`
    - `PeersChanged { peer_device_id: Option<DeviceId>, reason: String }`
    - `PeerReachabilityChanged { peer_device_id: DeviceId, reachability: PeerReachabilityState, endpoint_addr: Option<String>, last_verified_at: Option<DateTime<Utc>> }`
    - `SyncFeedUpdated { latest_seq: Option<i64>, open_attention_count: u64 }`
    - `MigrationProgress { contract_id: ContractId, summary: ContractMigrationStatusSummary }`
    - `PairingRequestsChanged { pending_count: usize }`
    - `CollectionsChanged { collection_id: Option<CollectionId>, reason: String }`
    - `SchedulerStateChanged { status: SchedulerStatusSummary }`
    - `PowerRequirementChanged { keep_alive: bool, high_power: bool, status_text: String }`
    - `ResyncRequired { reason: String }`
    - `Generic { detail: String }` *(backward-compatible fallback)*
  - Define `EventHub` wrapping `broadcast::Sender<SequencedManagementEvent>` (capacity `512`) + bounded in-memory replay `VecDeque<SequencedManagementEvent>` (last `256` events) so a reconnecting client passing `after_seq` receives missed events without losing bursts, or gets `ResyncRequired` if `after_seq` is older than the replay window.
- `orcsync-core/src/management/types.rs` & `orcsync-core/src/management/mod.rs`:
  - Add `#[serde(default, skip_serializing_if = "Option::is_none")] pub payload: Option<CoreEventPayload>` to `SequencedManagementEvent` (keeping `seq_no`, `event_kind`, `summary`, `occurred_at` intact).
  - Replace raw `event_seq` / `event_tx` on `OrcsyncAgent` with `Arc<EventHub>` and `emit_typed_event(kind, summary, payload)`.
- `orcsync-core/src/transfer/progress.rs`:
  - Allow attaching an optional `Arc<EventHub>` (or callback) to `ActiveTransferTracker`.
  - Emit `CoreEventPayload::TransferProgress` immediately on `begin`, `complete_file`, and `Drop`, and throttled (at most once per `250 ms`) on `add_bytes`.
- `orcsync-core/src/transfer/server.rs`:
  - Attach `Arc<EventHub>` via `.with_event_hub(...)` in both `orcsync_daemon.rs` and `ffi.rs`.
  - Emit:
    - `PeerReachabilityChanged` when an authenticated peer connects or completes `ReconcileContracts` / `BeginIngestionSession`.
    - `ContractsChanged` + `SyncFeedUpdated` on inbound `SubmitContractProposal`, `PushTargetApproval`, `ConfirmContractRevision`, `NotifyContractState`, and `ReconcileContracts` mutations.
    - `SyncFeedUpdated` + `CollectionsChanged` when an inbound transfer batch commits.
    - `PairingRequestsChanged` when `PairV2Submit` or `PairV2SasHello` creates a pending pairing request.
- `orcsync-core/src/migration/mod.rs`, `validator.rs`, `executor_posix.rs`, `executor_saf.rs`:
  - Attach `Arc<EventHub>` to `MigrationEngine`; emit throttled (~250 ms) `MigrationProgress` during active moves and immediate events on validation/completion/failure/cancellation.
- `orcsync-core/src/bin/export_contracts.rs`:
  - Export `SequencedManagementEvent` and `CoreEventPayload` into `spec/contracts/management.schema.json` + golden samples in `management_golden.json`.

### Phase 1 Verification
- Rust unit tests for `EventHub` replay window, `after_seq` catch-up, lag → `ResyncRequired`, and `ActiveTransferTracker` 250 ms throttling + immediate start/stop emission.
- Rust integration test verifying inbound mTLS proposal, transfer commit, and pairing request emit typed events without any management RPC poll.
- `make gen-contracts && make check`.

---

## Phase 2: Push Event Transport (Desktop IPC Stream & Android FFI Long-Poll)

### Files to Modify / Create
- `orcsync-core/src/management/types.rs` & `orcsync-core/src/management/server.rs`:
  - Add `ManagementRequest::SubscribeEvents { #[serde(default)] after_seq: Option<i64> }` and `ManagementResponse::EventSubscriptionStarted { current_seq: i64 }`.
  - In `LoopbackManagementServer`: authenticate `SubscribeEvents` with standard `"read"` scope, reply with `ManagementResponse::EventSubscriptionStarted`, replay any buffered events `> after_seq` (or send `ResyncRequired` if behind window), then enter a push loop:
    - `tokio::select!` on `rx.recv()`, `cancel.cancelled()`, and a `30 s` keepalive heartbeat frame (or `Heartbeat` event / `EventStreamFrame` envelope so dead sockets are detected cleanly).
    - Break cleanly on write error / client disconnect without affecting other IPC connections.
- `orcsync-core/src/ffi.rs`:
  - Export `orcsync_core_poll_events(auth_token_ptr: *const c_char, after_seq: i64, timeout_ms: u64, max_events: u32) -> *mut c_char`:
    - Validates `auth_token` against cached/DB `"read"` scope.
    - Reads immediately available events `> after_seq` from `EventHub`; if none, awaits `tokio::select!` on `event_rx.recv()`, `cancel.cancelled()`, and `Duration::from_millis(timeout_ms.min(30_000))`.
    - Once the first event arrives, drains up to `max_events` (e.g., 32) non-blockingly so rapid bursts cross FFI in a single JSON batch `{"ok": true, "events": [...], "last_seq": N, "closed": false}`.
    - Returns `"closed": true` immediately when `cancel` fires during `orcsync_core_shutdown()` so the Dart event isolate exits cleanly without blocking shutdown.
- `orcsync-app/tool/gen_contracts.dart`:
  - Ensure `SequencedManagementEventDto` and sealed `CoreEventPayloadDto` are generated cleanly in `wire_models.g.dart` (note `SubscribeEvents` is handled at the transport layer in `OrcsyncBackend`, not a request-response helper on `OrcsyncApiClient`, or skipped cleanly in `gen_contracts.dart`).
- `orcsync-app/lib/backend/orcsync_backend.dart`:
  - Add `Stream<SequencedManagementEventDto> get events;` to `OrcsyncBackend` (defaulting to `const Stream.empty()` for simple test doubles unless overridden).
- `orcsync-app/lib/backend/desktop_ipc_backend.dart`:
  - Maintain a dedicated `_eventSocket` loop started after `initialize()`:
    - Connects to `($_host, $_port)`, sends authenticated `SubscribeEvents { after_seq: _lastEventSeq }`, decodes framed `SequencedManagementEventDto`s, updates `_lastEventSeq`, and pushes onto a broadcast `StreamController`.
    - On socket drop/error (e.g., daemon restarted), backs off (`500 ms` → `1 s` → `2 s` → `5 s`), reconnects using latest `_port`/`_authToken`, and emits a synthetic `ResyncRequired` if reconnection succeeded after downtime.
    - Cleanly closes `_eventSocket` in `dispose()` and restarts it in `restartWithPeerPort()`.
- `orcsync-app/lib/backend/android_core_backend.dart`:
  - Add a dedicated single lightweight event-loop isolate (separate from the 3-worker RPC pool so it never consumes a command worker slot!) calling `orcsync_core_poll_events(authToken, lastSeq, 15000, 32)` in a loop until stopped or `closed == true`, forwarding decoded `SequencedManagementEventDto`s to `events`.
  - Pause/resume awareness: when Android app is backgrounded and UI is detached, keep the poll loop cheap (e.g., `25 s` timeout, waking only on actual core events such as `PowerRequirementChanged`!).

### Phase 2 Verification
- Rust integration test for `LoopbackManagementServer` `SubscribeEvents` (live push, `after_seq` replay, lag → `ResyncRequired`, clean cancel on daemon shutdown).
- Rust FFI test (`lan_and_app_enablers.rs` or new `event_stream_tests.rs`) for `orcsync_core_poll_events` (immediate wakeup on event, batch drain, instant unblocking on `orcsync_core_shutdown()`).
- Flutter unit/e2e test verifying `DesktopIpcBackend.events` receives live events from `orcsync-daemon` and reconnects cleanly after daemon restart.
- `make gen-contracts && make check`.

---

## Phase 3: Core-Owned `SyncRunner`, `SyncScheduler` & Peer Reachability

### Files to Modify / Create
- `orcsync-core/src/domain.rs`:
  - Add `PeerReachabilityState` (`Unknown`, `OnlineWifi`, `OnlineDirect`, `Offline`, `AuthFailed`), `SyncRunPhase` (`Idle`, `Scanning`, `Uploading`, `Retrying`, `WaitingForWifi`, `Completed`, `Failed`), `NetworkTransportKind` (`None`, `Wifi`, `Ethernet`, `DirectLink`), `SchedulerConfig` (`auto_sync_enabled: bool`, `full_reconcile_interval_secs: u64`, `watcher_debounce_ms: u64`, `allow_background_lan_discovery: bool`), and `SchedulerStatusSummary`.
- `orcsync-core/src/scheduler/` *(new module)*:
  - `mod.rs`: `SyncScheduler` lifecycle (`spawn(agent, cancel)`), wake channel (`Notify` / `mpsc` for dirty collections, manual sync triggers, network changes, foreground state, and config changes), periodic safety-net timer, and per-peer exponential backoff (`45s, 90s, 180s, 300s, 600s`).
  - `sync_runner.rs`: `SyncRunner::run_contract_sync(...)` — exact Rust port of the proven batched pipeline currently in `AppController.syncNow()`:
    - Single-flight lock per `(contract_id, revision)` (deduplicating concurrent manual/auto/watcher requests).
    - Batch 1: `5 files / 16 MiB`, batches 2..500: `50 files / 256 MiB`, `direct_stream_no_spool: true`, `reuse_cached_enumeration: batch > 1`.
    - Zero-work check before opening mTLS connection or requesting `high_power = true`.
    - Emits `PowerRequirementChanged { keep_alive: true, high_power: true, ... }` strictly right before mTLS upload and releases `high_power: false` in a RAII drop guard (guaranteed release even on error/cancellation!).
    - Automatic retry/resume on transient network drops; bounded UDP 42024 recovery burst only when `is_foreground || is_desktop` (never unsolicited background multicast on Android!).
  - `reachability.rs`: `PeerReachabilityTracker` storing per-peer live state (`online_wifi` / `online_direct` / `offline` / `unknown`, `last_verified_at`, `consecutive_failures`, `next_retry_at`):
    - **Strict invariant**: UDP beacons only update cached endpoint hints; **only** verified mTLS sessions (`ReconcileContracts`, `QueryPeerCapabilities`, ingestion, or inbound `PeerTargetServer` TLS auth) set `OnlineWifi` / `OnlineDirect`.
    - Runs lightweight peer control-plane reconciliation on startup, network reconnect (`NotifyNetworkState { online: true }`), foreground resume, and periodic intervals (respecting backoff for offline peers), delivering un-sent local proposals and picking up pending `Refresh` notices.
- `orcsync-core/src/management/types.rs`, `mod.rs`, `handlers_scheduler.rs` *(new)*:
  - Persist `SchedulerConfig` in `node_settings` (key `"scheduler_config"`, default `auto_sync_enabled: true`, `full_reconcile_interval_secs: 900`, `watcher_debounce_ms: 1500`).
  - Add management commands:
    - `GetSchedulerStatus` → `SchedulerStatus { status, peer_reachability }`
    - `UpdateSchedulerConfig { config }` → `SchedulerStatus { status, peer_reachability }`
    - `TriggerSyncNow { contract_id, revision }` → `SyncTriggered { contract_id, revision, already_running }` *(returns immediately while streaming progress via `CoreEventPayload`, OR optionally `await_completion: bool` for CLI/tests!)*
    - `TriggerSyncAll` → `SyncAllTriggered { contract_ids }`
    - `NotifyNetworkState { online: bool, transport: NetworkTransportKind }` → `Ok` *(on `online == false` while not on Direct Link: immediately cancels active transfers, marks peers offline, releases `high_power`; on `online == true`: resets backoff, runs bounded discovery burst, reconciles peers, wakes scheduler)*
    - `SetAppForeground { foreground: bool }` → `Ok` *(gates Android foreground discovery responder and watcher/reconcile cadence)*
- `orcsync-core/src/bin/orcsync_daemon.rs` & `orcsync-core/src/ffi.rs`:
  - Spawn `agent.start_scheduler(cancel.clone())` in `orcsync-daemon` (autonomous headless syncing!) and in `orcsync_core_init_android` (after SAF bridge attaches).
  - Keep `OrcsyncAgent::initialize(...)` strictly non-blocking/local-first; scheduler runs asynchronously after init returns.

### Phase 3 Verification
- Rust integration tests (`orcsync-core/tests/scheduler_and_events_tests.rs`, *new*):
  - Headless two-node sync: Node A activates contract & writes file → `SyncScheduler` auto-syncs to Node B with zero management `run_scan_and_capture` / `run_remote_ingestion` RPCs.
  - Zero-work short-circuit: idle scheduler tick does not open TCP/mTLS connection or request `high_power: true`.
  - Reachability invariant: UDP 42024 beacon alone does NOT mark peer `online_wifi`; verified mTLS contact does; `NotifyNetworkState { online: false }` cancels active transfers immediately and emits `high_power: false`.
  - Exponential backoff increments on offline peer failures and resets immediately on `NotifyNetworkState { online: true }` or `TriggerSyncNow`.
- `make gen-contracts && make check && make daemon`.

---

## Phase 4: Desktop OS Filesystem Watchers (`notify`) & Targeted Dirty-Path Observation

### Files to Modify / Create
- `orcsync-core/Cargo.toml`:
  - Add exact-pinned `notify` dependency (select exact version compatible with MSRV `1.85` / `edition = "2024"`, e.g. `notify = "=8.0.0"` or latest `8.x` verified with `cargo check` across Linux/Windows/macOS/Android targets; gate under `[target.'cfg(not(target_os = "android"))'.dependencies]` so Android `.so` carries zero unused inotify crate overhead!).
- `orcsync-core/src/observation.rs`:
  - Add `ObservationEngine::run_targeted_scan_and_capture(collection_id, adapter, dirty_relative_paths, options, cancel) -> Result<ScanSummary, CoreError>`:
    - Checks `FromActivation` baseline status first: if any bound active contract has baseline status `"pending"`, delegates to full `run_scan_and_capture` so the initial baseline is captured atomically and completely before dirty-path mode operates.
    - For each dirty relative path:
      - Ignores `.orcsync_internal` paths and symlinks/special files.
      - Calls `adapter.stat_entry(...)`:
        - If file exists → runs heuristic + `FromActivation` suppression + `capture_entry` (identical to full scan, retiring superseded unspooled pending deliveries).
        - If `NotFound` / `Unavailable` → marks matching `indexed_files` entry `Disappeared` and records `ObservationEventType::Disappeared` (never deleting received copies!).
        - If path is a directory (new/renamed directory or Windows directory event) → enumerates only that subtree (or escalates to full scan if root-level).
    - Invalidates `enumeration_cache` for `collection_id` on any targeted change.
    - Handles transient Windows `ERROR_SHARING_VIOLATION` / `PermissionDenied` during active writes by returning the path in `deferred_retry_paths` so `WatcherManager` re-queues it after `1500 ms` (up to 5 retries) without polluting Sync Feed with false errors.
- `orcsync-core/src/watcher.rs` *(new)*:
  - `WatcherManager` managing per-`CollectionId` recursive `notify::RecommendedWatcher` instances:
    - `sync_watched_collections(&self)`: inspects active outgoing contracts and reconciles the active watch set (only watches POSIX roots bound to at least one `Active` outgoing contract; unwatches paused/revoked/deleted collections).
    - Per-collection debounce state machine:
      - Quiet window: `watcher_debounce_ms` (default `1500 ms`), max coalescing latency: `5000 ms`.
      - Tracks `dirty_paths: BTreeSet<String>` and `needs_full_scan: bool`.
      - Escalates to `needs_full_scan = true` on `notify` rescan/overflow flag, root-level rename, or `dirty_paths.len() > 256`.
      - Filters `.orcsync_internal` paths and temporary hidden rename artifacts where appropriate (`.orcsync_tmp_*`).
      - Exposes health flag `is_watching(collection_id) -> bool` so `SyncScheduler` lengthens full-reconciliation fallback from `300 s` to `900 s` when the OS watcher is healthy.
    - Integrates with `LocalFilesystemSourceAdapter::notify_change(...)` and wakes `SyncScheduler` with `DirtyCollectionTrigger { collection_id, dirty_paths, full_scan }`.
- `orcsync-core/src/management/mod.rs` & `handlers_contracts.rs` & `handlers_catalog.rs`:
  - Wire `WatcherManager` refresh hooks when contracts activate, pause, resume, revoke, delete, or when source collections are registered.
  - Report `watcher_active_collections: usize` in `SchedulerStatusSummary` / `AgentDiagnosticsReport` for diagnostics visibility.

### Phase 4 Verification
- Rust unit & integration tests (`orcsync-core/tests/watcher_and_targeted_scan_tests.rs`, *new*):
  - Creating/modifying a single file in a watched folder triggers a targeted scan + automatic delivery to a paired peer within ~2 s (without waiting for the periodic scan timer).
  - Burst of 50 file writes coalesces into a single debounced trigger; >256 dirty paths escalates cleanly to full scan.
  - `.orcsync_internal/` staging/recovery writes inside a relayed folder do NOT trigger spurious watcher events.
  - `FromActivation` contract: pre-existing files are NOT sent when a new file triggers a targeted scan; modifying a pre-existing file *after* activation IS captured and sent.
  - Pausing/revoking a contract detaches the OS watch handle.
  - Cross-peer relay (`A → B → C` where `B`'s destination overlaps `B`'s watched source to `C`) triggers near-instant relay to `C` while ADR-0006 `provenance_hops` prevents any echo back to `A`.
- `make gen-contracts && make check && make daemon`.

---

## Phase 5: Android `ContentObserver` Hints, Flutter Reactive Migration & Cleanup

### Files to Modify / Create
- **Android Kotlin (`orcsync-app/android/app/src/main/kotlin/com/orcsync/orcsync_app/`)**:
  - `SourceChangeObserver.kt` *(new)*:
    - Manages debounced (`2500 ms` quiet window) `ContentObserver` registrations for active SAF source tree URIs (`DocumentsContract.buildChildDocumentsUriUsingTree(...)`) plus `MediaStore.Files.getContentUri("external")` when any active outgoing SAF collection exists.
    - Registered only while app is foregrounded OR `OrcsyncSyncService` is active with outgoing contracts; unconditionally unregistered when no outgoing contracts exist or service stops (zero idle battery drain!).
    - Emits debounced hints via `com.orcsync.app/source_hints` EventChannel (or directly via MethodChannel callback → `api.notifySourceHint(...)`).
  - `MainActivity.kt`:
    - Expose `setWatchedSafUris(uris: List<String>)` on `com.orcsync.app/platform` MethodChannel and wire `SourceChangeObserver`.
- **Rust Core (`orcsync-core/src/management/`)**:
  - Add `ManagementRequest::NotifySourceHint { collection_id: Option<CollectionId>, tree_uri: Option<String> }` → invalidates `enumeration_cache` for matching collection(s) and notifies `SyncScheduler` (respecting `2500 ms` Android debounce).
- **Flutter State & UI (`orcsync-app/lib/`)**:
  - `state/sync_lifecycle_coordinator.dart`:
    - **Remove** all polling timers: `_pollTimer` (8 s), `_liveTransferTimer` (500 ms / 1800 ms), `_migrationPollTimer` (500 ms), `_autoSyncTimer` (45 s – 600 s).
    - Keep only:
      - `setAppForeground(bool)` → calls `api.setAppForeground(foreground)` + Android foreground discovery responder toggle.
      - Android Wi-Fi `EventChannel` forwarding → calls `api.notifyNetworkState(online, transport)` (suppressing `wifi_lost` while Direct Link is active).
      - Mirroring `PowerRequirementChanged` events from `backend.events` directly onto `platformIo.setAndroidBackgroundSyncService(active: keepAlive, highPower: highPower, statusText: statusText)`.
      - Syncing active Android SAF source URIs to `SourceChangeObserver` when collections/contracts change.
  - `state/app_controller.dart`:
    - Subscribe to `backend.events` in `initialize()` and dispatch typed handlers:
      - `TransferProgress` → update `activeTransfersByContractKey` in-place + `notifyListeners()`.
      - `ContractSyncStateChanged` → update `syncingContractKeys` / `syncStatusByContractKey` in-place.
      - `PeerReachabilityChanged` → update live peer reachability map in-place (retiring Dart-side `_recordPeerOnline`/`_recordPeerOffline` guesswork).
      - `MigrationProgress` → update `migrationStatusByContractId` in-place.
      - `SyncFeedUpdated` → refresh Sync Feed head page only when feed changed.
      - `ContractsChanged` / `PeersChanged` / `CollectionsChanged` / `PairingRequestsChanged` → coalesced (~150 ms debounced) targeted domain refresh instead of full `refreshAll()`.
      - `PowerRequirementChanged` → forward to `_lifecycle.applyPowerRequirement(...)`.
      - `ResyncRequired` → run single `refreshLocalState(silent: true)`.
    - Replace `AppController.syncNow()`'s 180-line batch/retry/400ms-polling loop with `api.triggerSyncNow(contractId, revision)`!
    - One-time migration of `auto_sync_enabled` from `app_prefs.json` into `api.updateSchedulerConfig(...)` on startup; `setAutoSyncEnabled()` delegates to core.
  - Tests (`orcsync-app/test/`):
    - Update `AppController` & `SyncLifecycleCoordinator` unit/widget tests to drive state via mock `backend.events` streams rather than fake timer ticks.
    - Add widget/controller tests verifying `TransferProgress`, `PeerReachabilityChanged`, `PowerRequirementChanged`, and `ResyncRequired` reactive updates.
- **Documentation & Changelog**:
  - Update `docs/agent/architecture.md`, `docs/agent/schemas-and-contracts.md`, `docs/agent/gotchas-and-history.md`, `AGENTS.md`, and `CHANGELOG.md`.

### Phase 5 Verification
- `make gen-contracts`
- `make check` (`flutter analyze`, `check-contracts`, `cargo test`, `flutter test`)
- `make daemon`
- Manual smoke checks:
  - Desktop: close Flutter GUI window while `orcsync-daemon` remains running, drop a file into a synced folder → verify it syncs automatically within ~2–3 s via watcher + daemon scheduler; reopen GUI → verify Sync Feed & progress reflect it immediately.
  - Android: verify `WakeLock`/`WifiLock` remain released when idle, acquire strictly during active transfer, release on `wifi_lost`, and new camera/Download files trigger `ContentObserver` sync promptly without polling storms.

---

## Risks & Mitigations

| Risk | Mitigation |
| --- | --- |
| **Linux `inotify` watch limit (`max_user_watches`)** on large home folders | Watch only collections bound to `Active` outgoing contracts; on `EMFILE`/`ENOSPC`, log a clear warning, mark `watcher_healthy = false` for that collection, and transparently fall back to the `300 s` periodic scan without failing startup. |
| **Windows file locking during copy/download** (`ERROR_SHARING_VIOLATION`) | Debounce (`1500 ms`), verify `(size, mtime)` stability, and re-queue locked dirty paths with bounded backoff instead of failing the sync or emitting a Sync Feed error. |
| **Android Doze / background process kill** | `PowerRequirementChanged` keeps `OrcsyncSyncService` alive when `auto_sync_enabled && has_active_outgoing_contracts` (with `high_power = false` when idle so locks are released) and raises `high_power = true` only during active uploads/migrations. |
| **Event burst flooding UI** during 500-file transfers or migrations | Throttle `TransferProgress` and `MigrationProgress` to ~250 ms inside Rust, drain FFI long-poll in batches of up to 32 events, and debounce domain refreshes (~150 ms) in `AppController`. |
| **Android FFI shutdown deadlock** while event isolate is blocked in `orcsync_core_poll_events` | `orcsync_core_poll_events` selects on `cancel.cancelled()` and returns immediately with `closed: true` before `shutdown_embedded_state` joins Tokio outside `EMBEDDED_STATE` mutex. |
| **Existing test suites relying on deterministic sync** | Keep `run_scan_and_capture` and `run_remote_ingestion` RPCs intact for explicit tests; allow disabling background scheduler in `AgentInitOptions` (default enabled in `orcsync-daemon` / `ffi.rs`, opt-in in unit tests that test low-level steps). |
