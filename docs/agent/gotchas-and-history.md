# Orcsync Gotchas & Hard-Won Lessons

Compressed memory of real-world bugs already solved (do not regress them!) and the current development roadmap.

---

## 1. Critical Gotchas & Non-Regression Invariants

### Flutter & Dart
- **`material_ui` import**: Every UI file in `orcsync-app` imports `package:material_ui/material_ui.dart` (NOT `package:flutter/material.dart`). Project Dart SDK constraint is `^3.14.0`.
- **Zero `"Archive"` in UI**: User-facing strings must say `Received`, `Destination Folder` / `Save to`, `Saved files`, and `Sync` / `Share`. Internal Rust/SQLite names (`archive_entries`, `archive_dir`, `list_archive_catalog`) intentionally remain `archive_*`.
- **Linux dropped sync settings (Wave 2 fixes B1–B5)**:
  - `PlatformIoService.pickFolder()` returns `null` when the user cancels the native picker and throws `FolderPickerUnavailableException` ONLY on OS/portal failure. Never silently overwrite a chosen destination on cancel.
  - `AppController.refreshAll()` must coalesce non-silent refreshes while an in-flight silent poll is running so user edits aren't lost or stale-overwritten.
  - Keep `ApproveContractScreen` / `PresetEditorScreen` state retention clean across picker trips and rebuilds.
- **Post-mutation navigation & partial-success policy**: If a form/action persists a local change (e.g. `proposeSync` creates a contract, `confirmAndActivateSync` activates locally, `approveIncomingSync` approves locally) and a secondary/remote peer step fails (peer unreachable), always refresh local state, exit the form so the user immediately sees the created/updated item, and show a clear partial-outcome message. Never trap users on a creation form after persisting changes (prevents duplicate sync creation).
- **Peer reachability vs UDP 42024**: Never promote a trusted peer to `onlineWifi` (green) from a UDP discovery beacon alone (`discoverLanPeers` / `discoveredPeers` 5-min cache). Only verified mTLS TCP connections mark a peer `onlineWifi` — preventing Green -> Offline blinking when outbound UDP works but inbound TCP (e.g. Windows Firewall on port 49210) is blocked.
- **Folder deduplication & smart disambiguation (`folder_display_utils.dart` + `observation.rs`)**:
  - Always canonicalize paths & Android SAF URIs (`/tree/X/document/X`, percent-encoding case, trailing slashes, `file://`) via `normalizeLocationKey`.
  - When multiple folders share a basename (e.g., `Shared`), disambiguate with the immediate parent, or the first non-matching ancestor with ellipsis (`foo/.../Screenshots` vs `bar/.../Screenshots`). Never display duplicate paths in dropdowns or `Files`.
  - When deleting a disabled contract, prune orphaned stale duplicate source collections and exclude expired/empty revoked syncs from `query_received_destination_summaries`.

### Android Native & FFI
- **Battery drain prevention**:
  - `OrcsyncSyncService` must acquire `PARTIAL_WAKE_LOCK` + `WifiLock` **only** when `highPower == true` (active transfers) and release them immediately when idle.
  - `MulticastLock` is acquired **only** during bounded (~1.8s) on-demand LAN discovery bursts (startup, Wi-Fi connect, manual scan, unreachable-peer recovery) — never left held continuously.
  - `HomeShell` (`WidgetsBindingObserver`) notifies `AppController.setAppForeground(bool)`: forwards `set_app_foreground` to `orcsync-core`, releases Android's foreground UDP responder on background, and keeps zero UI polling timers (`SyncLifecycleCoordinator` is strictly event-driven via `backend.events`).
  - Core `SyncScheduler` owns exponential peer backoff (`45s`, `90s`, `180s`, `300s`, `600s`), zero-work short-circuit before TCP/mTLS or `high_power: true`, and RAII `HighPowerGuard` power release.
  - `AndroidCoreBackend.restartWithPeerPort()` uses internal `_shutdownCoreOnly()` instead of `dispose()` so the broadcast `_eventController` stays open across peer-port restarts.
- **Wi-Fi AP switch startup hang**:
  - `AppController.initialize()` MUST stay strictly local-first — never block UI readiness on network discovery or unreachable peers.
  - On `wifi_lost` from `com.orcsync.app/network_events`, immediately invoke `cancelActiveTransfers()` (high-priority FFI lane) and release `highPower` locks.
  - `CancellationFlag` uses `tokio::sync::Notify` for instant wakeup (no polling sleep).
- **Persistent Android FFI worker pool (`android_core_backend.dart`)**:
  - Do NOT revert to per-call `Isolate.run` (previously caused ~145k isolate spawns / `dlopen` calls). `PersistentFfiWorkerPool` keeps up to `maxWorkers = 3` long-lived isolates with a `highPriority` queue so `cancel_active_transfers` never waits behind an active mTLS upload.
  - In `ffi.rs`, `orcsync_core_init_android` is idempotent for the same canonical `data_dir` (reuses runtime & refreshes SAF bridge). Always drop/shutdown previous `EmbeddedNodeState` **outside** the `EMBEDDED_STATE` `Mutex` to avoid deadlocks.
- **Android SAF, O(1) startup recovery & SAF-only policy**:
  - `SafBridgeServer` supports both read-only source endpoints (`GET /check`, `/list`, `/stat`, `/read`) and authenticated read/write target endpoints (`/target/*`) powering `AndroidSafTargetAdapter` (ADR-0003). `findChildByName()` uses an O(1) direct `ExternalStorageProvider` document-ID probe before falling back to directory enumeration so folders with thousands of files never hit O(N²) Binder scans.
  - Android embedded nodes (`ffi.rs`) run with `require_saf_targets_only = true`: new approvals, destination changes, presets, and default destinations MUST target `content://` SAF folders (never app-private POSIX storage), while legacy app-private entries remain readable for **Move to Shared Folder** migration.
  - `ArchiveManager::recover_on_startup()` skips sidecar verification for `archive_entry_id`s already committed in SQLite, `set_android_saf_target_bridge()` runs missing-sidecar recovery asynchronously, and `ffi.rs` defers `resume_pending_migrations()` until after the SAF bridge attaches — keeping startup O(1) even with 8,000+ saved files.
  - `AppController` keeps `OrcsyncSyncService` alive (`highPower: true`) during active Android migrations and releases locks immediately on completion or cancellation.
  - `openFolderDetailed` refuses to fall back to `primary:` storage root for app-private `/data/user/...` paths, returning `app_private_inaccessible` so Flutter offers a one-tap **Move to Shared Folder** migration.
  - `ObservationEngine` caches SAF directory enumerations (`reuse_cached_enumeration`) across partial batches to avoid re-walking huge folders per batch.
  - Opening folders on Android requires the `<queries>` intent declarations in `AndroidManifest.xml` (`vnd.android.document/directory`, `vnd.android.document/root`, `resource/folder`, `ACTION_OPEN_DOCUMENT_TREE`).
- **Google Play Store compliance (`org.orcsoftware.orcsync`)**:
  - Do NOT re-add `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` or launch `ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS`; open `ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS` instead.
  - Keep `OrcsyncSyncService.onTimeout()` overrides for Android 14/15+ `FOREGROUND_SERVICE_TYPE_DATA_SYNC` timeout safety.
  - Keep `defaultConfig.ndk.abiFilters` aligned with compiled `jniLibs/<abi>/liborcsync_core.so` so `flutter build appbundle` never packages Flutter engine ABIs lacking the Rust library, and keep 16 KB ELF `PT_LOAD` alignment (`-Wl,-z,max-page-size=16384`) verified in `scripts/build-android-core.sh`.
- **Microsoft Store MSIX packaging (`orcsync-app/windows/msix/`, `scripts/package-windows-msix.ps1`)**:
  - Received files default to `%USERPROFILE%\ORCSync` (both in `orcsync_daemon.rs` and `DesktopIpcBackend.resolveDefaultArchiveDirForPlatform`) so MSIX uninstall virtualization of `%LOCALAPPDATA%` only removes internal node state (`orcsync.db`, `credentials/`, `spool/`), never user files.
  - Microsoft Store requires a 4-part MSIX version ending in `.0` (`x.y.z.0`); `package-windows-msix.ps1` derives it automatically from `orcsync-core/Cargo.toml`.
  - Keep `ORCSYNC_MSIX_*` secrets distinct from public GitHub Releases (`microsoft-store-*` artifact pattern).

### Desktop Daemon & Transfers
- **Windows `sync_all()` (`FlushFileBuffers`) requires write access**: Never call `file.sync_all()` on a handle opened read-only via `File::open()` — it succeeds on Linux/macOS/Android but fails on Windows with `ERROR_ACCESS_DENIED` (`PermissionDenied`). Always open with `OpenOptions::new().read(true).write(durable)` when durability flushing is requested (`LocalFilesystemTargetAdapter::verify_staging`, `AndroidSafTargetAdapter::verify_staging`).
- **Remote vs local transfer errors**: `TransferEngine` prefixes remote receiver `MissingPermission` / `UnavailableSource` / `InternalFailure` errors with `"Remote peer: "` so `ErrorTranslator` never misattributes a remote receiver failure to a local Android SAF folder permission issue.
- **Stale daemon auto-replacement**: `orcsync-daemon` writes `pid` and `binary_mtime_ms` into `<data_dir>/daemon_info.json`. `DesktopIpcBackend` compares `binary_mtime_ms` against the resolved daemon binary and terminates/respawns outdated daemons automatically.
- **Release daemon preference**: `DesktopIpcBackend` and `scripts/run-ubuntu-instance.sh` prefer `target/release/orcsync-daemon` for full streaming throughput (256 KiB raw binary `StreamDelivery`, zero base64 inflation).
- **Linux GUI env**: Launchers set `GDK_BACKEND=${GDK_BACKEND:-x11}`.
- **Desktop OS filesystem watcher MSRV**: `orcsync-core/Cargo.toml` pins `notify = "=8.2.0"` (MSRV 1.77, compatible with Rust 1.85 / edition 2024; `notify 9.x` requires Rust 1.91) under `[target.'cfg(not(target_os = "android"))'.dependencies]` so Android `.so` builds carry zero unused watcher crate overhead.
- **Target free space (`os_available_space_bytes`)**: Implemented on both Unix (`libc::statvfs`) and Windows (`GetDiskFreeSpaceExW`), and `ArchiveManager` admission subtracts total in-flight reserved staging bytes (`sum_reserved_incomplete_staging_bytes`) so concurrent deliveries cannot oversubscribe `min_free_bytes`.
- **Security hardening invariants (ADR-0010 Phases 1–2)**:
  - **Identity & contract immutability**: `approve_and_pair_peer` rejects self-pairing and rejects overwriting an existing non-revoked peer's pinned cert fingerprint; `record_inbound_proposal` rejects overwriting an existing `contract_id` from a different `(source_device_id, target_device_id)`.
  - **Pairing window & verify-before-consume QR**: `PairV2SasHello` requires an active pairing window (`StartPairingSessionV2`, which `PairDeviceScreen` opens automatically); `PairV2Submit` verifies proof BEFORE consuming the QR session (10-attempt lockout); `PairV2PollStatus` checks requester cert fingerprint.
  - **Verified UDP endpoint updates**: Unverified UDP `42024` datagrams NEVER mutate SQLite `endpoint_addr` or `ephemeral_peer_endpoints`; promotion requires a live pinned-mTLS `Ping`/`Pong` verification (`AgentMtlsEndpointVerifier`).
  - **Wire IDs & symlink containment**: `define_id!` enforces `[A-Za-z0-9_-]{1,128}` at `Deserialize`; `LocalFilesystemTargetAdapter` rejects any symlink path component before publishing/renaming; `Backup` exports require a passphrase `>= 8` chars encrypted with PBKDF2-HMAC-SHA256 (`600,000` iterations, backwards-compatible import of legacy `100,000`/unencrypted bundles).
  - **Local secret & IPC hygiene**: `FileCredentialStore`, `orcsync-daemon` (`management.token`, `daemon_info.json`), and backup files are written atomically with mode `0600` before writing bytes; `DesktopIpcBackend` rejects non-loopback `ipc_addr`, verifies process name before killing PIDs, and disables CWD/parent binary search in release builds.

### Build Artifacts & Disk Hygiene
- **Preventing `orcsync-core/target/debug` bloat (50+ GB)**: `orcsync-core` builds `rlib`/`cdylib`/`staticlib` plus 15 integration test crates (`orcsync-core/tests/*.rs`), and Cargo never auto-prunes old hashed test binaries in `target/debug/deps` or stale sessions in `target/debug/incremental`.
  - Keep `[profile.dev] debug = "line-tables-only"` and `[profile.dev.package."*"] debug = 0` in `orcsync-core/Cargo.toml` — this retains `file:line` panic backtraces while shrinking each test binary by an order of magnitude and speeding up linking.
  - Run `make clean-debug` periodically (or whenever `orcsync-core/target/debug` exceeds a few GB) to reclaim debug/test artifacts without wiping `target/release` or Android cross-builds.
  - Prefer targeted test runs (`cargo test --test <suite>`) during tight edit loops instead of recompiling/linking all 15 integration test binaries on every change.



