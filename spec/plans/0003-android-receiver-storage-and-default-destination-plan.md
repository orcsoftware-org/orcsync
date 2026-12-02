# Implementation Plan — ADR-0003: Android SAF Receiver Storage, Folder Opening & Configurable Default Destination Folder

- **ADR**: [0003-android-receiver-storage-and-default-destination.md](../adr/0003-android-receiver-storage-and-default-destination.md)
- **Originating Field Notes**: [2026-11-30.md](../prompts/2026-11-30.md)
- **Target Crates / Apps**: `orcsync-core` (Rust), `orcsync-app` (Flutter + Android Kotlin)

---

## Phase Overview

| Phase | Scope | Deliverable & Independent Verification |
| --- | --- | --- |
| **Phase 1** | Configurable Default Destination Folder (Core + Desktop/Shared Settings) | `node_settings` persistence, `get_default_destination_root` / `set_default_destination_root` IPC, legacy `"default_archive"` materialization, Settings UI & new-syncs-only behavior verified by Rust + Flutter tests. |
| **Phase 2** | Android Kotlin Read/Write SAF Bridge & Improved `Open Folder` | `pickSafFolder(writable: true)`, `/target/*` endpoints on `SafBridgeServer.kt`, structured `openFolder` result (no silent root fallback, `DocumentsUI` subfolder targeting). |
| **Phase 3** | Rust Core `AndroidSafTargetAdapter` & Unified Root Dispatch | `TargetAdapter::root_identifier()`, `ArchiveManager::adapter_for_root()`, `AndroidSafTargetAdapter` (local POSIX staging + SAF publish + read-back BLAKE3 verify + local recovery sidecars), `MigrationEngine` SAF support, comprehensive Rust mock-bridge tests. |
| **Phase 4** | Flutter Android Receiver UX & Legacy App-Private Migration Flow | Remove `content://` ignores across all destination pickers, Android first-receive onboarding in `ApproveContractScreen` & `SettingsScreen`, one-tap **Move to Shared Folder** for legacy `/data/user/0/...` syncs, Flutter widget tests + on-device APK test. |

---

## Phase 1: Configurable Default Destination Folder (Core + Settings)

### 1.1 `orcsync-core` Changes

- **`orcsync-core/src/platform.rs`**:
  - Add `fn root_identifier(&self) -> String` to `TargetAdapter` (defaulting to `root_path()` lossy string; implemented cleanly on `LocalFilesystemTargetAdapter`).
- **`orcsync-core/src/archive.rs`**:
  - Replace immutable `target_adapter: Arc<dyn TargetAdapter>` field on `ArchiveManager` with `Arc<RwLock<Arc<dyn TargetAdapter>>>` (so `set_default_destination_root` updates the live default adapter without restarting the daemon/FFI node).
  - Add `pub async fn default_root_identifier(&self) -> String` and `pub async fn set_default_target_adapter(&self, adapter: Arc<dyn TargetAdapter>)`.
  - Add `pub async fn adapter_for_root(&self, root: &str) -> Result<Arc<dyn TargetAdapter>, CoreError>` as the single choke point for resolving `default_archive`, POSIX paths, and (in Phase 3) `content://` SAF URIs.
- **`orcsync-core/src/management.rs`**:
  - Define `const SETTING_KEY_DEFAULT_DESTINATION_ROOT: &str = "default_destination_root";`.
  - On `OrcsyncAgent::initialize`: read `SETTING_KEY_DEFAULT_DESTINATION_ROOT` from `node_settings`. If set and valid, construct the default `TargetAdapter` from it (falling back gracefully with a warning log if missing/unmounted).
  - Add `ManagementRequest::GetDefaultDestinationRoot` and `ManagementRequest::SetDefaultDestinationRoot { destination_root: String }`.
  - Add `ManagementResponse::DefaultDestinationRoot { destination_root: Option<String>, fallback_archive_dir: String, is_configured: bool, is_app_private_fallback: bool, available_bytes: Option<u64> }`.
  - Extend `AgentDiagnosticsReport` with `default_destination_root: Option<String>` and `default_destination_is_app_private: bool`.
  - When `SetDefaultDestinationRoot` is called:
    1. Acquire `archive.commit_revocation_gate().lock().await`.
    2. **Materialize legacy `"default_archive"` bindings**: for any row in `contract_local_bindings` whose `target_endpoint_id` is empty or `"default_archive"`, rewrite it to the **previous** concrete default root so existing syncs never shift when the default changes.
    3. Validate the new root (writable absolute directory on Desktop; SAF `/target/check` in Phase 3).
    4. Persist to `node_settings` and call `archive.set_default_target_adapter(...)`.
  - In `TargetApproveContract`: resolve empty / `"default_archive"` endpoints to the current concrete `default_root_identifier()` before persisting `contract_local_bindings` and `contract_storage_policy_history`.

### 1.2 `orcsync-app` Changes (Desktop-Ready Foundation)

- **`orcsync-app/lib/models/orcsync_models.dart`**:
  - Parse `default_destination_root` and `default_destination_is_app_private` on `NodeDiagnostics`; add `DefaultDestinationModel`.
- **`orcsync-app/lib/state/app_controller.dart`**:
  - Add `setDefaultDestinationRoot(String pathOrUri)` calling `set_default_destination_root` and refreshing local state.
- **`orcsync-app/lib/screens/settings_screen.dart`**:
  - Add **Change** button on the **Default destination folder** tile in Storage settings with helper text *"Used for new incoming syncs. Existing syncs stay in their current folders."*

### 1.3 Phase 1 Verification

- Rust test in `orcsync-core/tests/lan_and_app_enablers.rs`:
  - `test_default_destination_root_persists_and_applies_to_new_syncs_only`: approve sync A under default root 1 → change default root to root 2 → verify sync A stays in root 1 (even if originally bound to `"default_archive"`) → approve sync B → verify sync B saves into root 2 → restart agent and verify root 2 persists.
- Flutter test verifying Settings `Change` default folder flow and zero `"Archive"` copy.

---

## Phase 2: Android Kotlin Read/Write SAF Bridge & Honest `Open Folder`

### 2.1 `MainActivity.kt`

- **`pickSafFolder`**:
  - Read optional `writable = call.argument<Boolean>("writable") ?: false`.
  - When `writable == true`, add `Intent.FLAG_GRANT_WRITE_URI_PERMISSION` to the `ACTION_OPEN_DOCUMENT_TREE` intent and `takePersistableUriPermission(uri, READ | WRITE)` in `onActivityResult`.
  - Verify persisted write permission via `contentResolver.persistedUriPermissions`; return explicit `SAF_WRITE_PERMISSION_DENIED` error if write grant failed.
- **`openFolder` / `openFolderDetailed`**:
  - Detect app-private paths (`/data/user/`, `/data/data/`, or inside `filesDir.absolutePath`) and return `{ "opened": false, "reason": "app_private_inaccessible" }` — **never** fall back to `primary:` storage root.
  - For SAF `content://` URIs:
    1. Prefer `DocumentsContract.getDocumentId(uri)` over `getTreeDocumentId(uri)`.
    2. Try explicit `com.google.android.documentsui` / `com.android.documentsui` with `standaloneDocUri` + `MIME_TYPE_DIR` + `DocumentsContract.EXTRA_INITIAL_URI`.
    3. Try generic `ACTION_VIEW` with `treeDocUri` (`FLAG_GRANT_READ_URI_PERMISSION`), `standaloneDocUri`, and `resource/folder`.
    4. Remove the blind `primary:` root fallback; return `{ "opened": false, "reason": "no_handler" }` if no activity can open the specific folder.

### 2.2 `SafBridgeServer.kt`

- Extend HTTP parser to accept `GET`, `POST`, and `DELETE`, parsing `Content-Length` for streaming request bodies (no full-file RAM buffering!).
- Implement helper to resolve `(root_uri, rel_path)` across both `/tree/<root>` and `/tree/<root>/document/<subpath>` URIs, with strict path traversal rejection (`..`, leading `/`, NUL) and bounded cached `(root_uri, rel_dir) -> dir_doc_id` map.
- Implement authenticated `/target/*` endpoints:
  - `GET /target/check` (returns `writable`, `supports_rename`, `supports_move`, `available_bytes`)
  - `POST /target/resolve_subfolder` (finds or creates child dir, returns tree-document URI)
  - `GET /target/stat`
  - `GET /target/read` (streaming with optional `offset`)
  - `POST /target/write` (non-overwriting `409`, streaming to `.orcsync_tmp_<uuid>`, `fd.sync()`, `DocumentsContract.renameDocument`, display-name collision check & cleanup)
  - `POST /target/move` (non-overwriting `DocumentsContract.moveDocument` / `renameDocument`, or `501` if unsupported)
  - `DELETE /target/file`
  - `DELETE /target/empty_dir` (refuses non-empty directories with `409`)

### 2.3 Phase 2 Verification

- Kotlin unit/instrumentation checks (or local JVM verification where feasible) + manual `adb` verification of `SafBridgeServer` `/target/*` round-trip and `openFolder` behavior on a real Android device.

---

## Phase 3: Rust Core `AndroidSafTargetAdapter` & Unified Root Dispatch

### 3.1 `orcsync-core/src/saf_bridge.rs`

- Define `#[async_trait] pub trait AndroidSafTargetBridge: Send + Sync` mirroring the `/target/*` operations so unit/integration tests can inject an in-memory/filesystem mock bridge on Linux CI without needing an Android emulator!
- Implement `AndroidSafTargetBridge` on `LoopbackSafBridge` using streaming TCP HTTP (`POST /target/write` streams directly from `tokio::fs::File` in 256 KiB chunks with `Content-Length`, zero full-file buffering in RAM).

### 3.2 `orcsync-core/src/platform.rs`

- Implement `pub struct AndroidSafTargetAdapter`:
  - Fields: `root_uri: String`, `bridge: Arc<dyn AndroidSafTargetBridge>`, `local_staging_root: PathBuf`, `local_recovery_root: PathBuf`, `cached_caps: TargetCapabilities`.
  - Staging (`prepare_staging`, `append_staging_chunk`, `open_staging_writer`, `verify_staging`, `cleanup_staging`): backed by fast local POSIX files under `local_staging_root`.
  - Recovery (`write_recovery_record`, `list_recovery_records`, `remove_recovery_record`): backed by local POSIX files under `<local_recovery_root>/<blake3(root_uri)[..16]>/` with `fsync` + atomic rename.
  - Publishing (`publish_staged`):
    1. Check `bridge.target_stat(&root_uri, routed_rel)` — if exists, verify via `bridge.target_read` BLAKE3 (idempotent `Ok(())` on match, `ErrorCode::Conflict` on mismatch).
    2. Stream local staging file via `bridge.target_write(...)`.
    3. Read back via `bridge.target_read(...)` and verify exact length + BLAKE3 before returning `Ok(())`.
  - Migration helpers (`stat_published`, `read_published_stream`, `try_same_fs_move`, `delete_published`, `prune_empty_dirs`):
    - `try_same_fs_move`: calls `bridge.target_move(...)` for same-root moves if supported; returns `SameFsMoveOutcome::NeedsCrossFsCopy` if `501` or cross-root.
    - `capabilities()`: sets `supports_same_fs_hardlink_move = false` and populates `DurabilityGuarantee` flags honestly from `bridge.target_check(...)`.

### 3.3 `orcsync-core/src/archive.rs`, `migration.rs`, `management.rs`, `ffi.rs`

- Wire `LoopbackSafBridge` into `ArchiveManager` during `configure_saf_bridge(...)` / `orcsync_core_init_android(...)`.
- Update `ArchiveManager::adapter_for_root` to construct `AndroidSafTargetAdapter` for `content://` roots.
- Update `MigrationEngine` to use `archive.adapter_for_root(&root)` everywhere (eliminating direct `LocalFilesystemTargetAdapter` construction in `migration.rs`).
- Update `TargetApproveContract`, `UpdateContractTargetRoot`, and `SetDefaultDestinationRoot` to validate `content://` roots via `bridge.target_check()` (requiring `writable == true`) instead of rejecting non-POSIX paths.
- Add `ManagementRequest::ResolveSafSubfolder { root_uri: String, subfolder_name: String }` so Flutter's `ApproveContractScreen` can resolve `<Default SAF Folder>/<SyncName>` cleanly.
- Update `ArchiveManager::recover_on_startup()` to scan `local_recovery_root` alongside POSIX roots.

### 3.4 Phase 3 Verification

- New Rust integration test suite `orcsync-core/tests/android_saf_target_tests.rs` (using a `MockSafTargetBridge` backed by a temp directory, running in standard `cargo test` on Linux):
  1. End-to-end mTLS sync from Linux POSIX sender → `AndroidSafTargetAdapter` receiver (staging in local POSIX, published to SAF, read-back BLAKE3 verified, `.part` cleaned up).
  2. Idempotent republish + non-overwriting `409 Conflict` disambiguation when an unrelated user file exists in SAF.
  3. Read-back corruption detection aborts commit and rolls back without sending ACK.
  4. ADR-0002 migration from app-private POSIX root → SAF root (copies, verifies, commits ledger `storage_root = content://...`, deletes old POSIX file, preserves shared refcounts).
  5. ADR-0002 migration from SAF root A → SAF root B and rule change within SAF root A (including `501` fallback and empty-dir pruning).
  6. Honest capability downgrade (`supports_rename = false` omits `AtomicVisibility` → triggers `NeedsConfirmation`).
  7. Revoked SAF write permission returns `ErrorCode::MissingPermission` (`user_action_required`).

---

## Phase 4: Flutter Android Receiver UX & End-to-End Device Verification

### 4.1 `orcsync-app` Changes

- **`platform_io_service.dart`**:
  - Add `pickFolder({bool writable = false})` passing `writable` to Android's `pickSafFolder`.
  - Add `OpenFolderOutcome` (`opened`, `appPrivateInaccessible`, `permissionDenied`, `noHandler`) via `openDirectoryInFileExplorerDetailed(pathOrUri)`.
- **Remove `content://` destination drops**:
  - `approve_contract_screen.dart`: accept `content://` picks (`pickFolder(writable: true)`). When on Android and `default_destination_root` is unconfigured, show a prominent **"Choose a shared folder"** prompt + **"Set as default for future syncs"** checkbox (default checked) and block approval until a folder is chosen (or explicit internal-storage fallback is opted into if ever needed).
  - `sync_screen.dart`: accept `content://` picks in `_changeArchiveRoot` (`pickFolder(writable: true)`). Show **"Move to Shared Folder"** CTA when a receiving sync is still in app-private `/data/user/...` storage.
  - `preset_editor_screen.dart`: accept `content://` picks for preset default destination (`pickFolder(writable: true)`).
- **`files_screen.dart` & `settings_screen.dart`**:
  - Handle `OpenFolderOutcome.appPrivateInaccessible` with an actionable dialog explaining that files are in app-private storage and offering a one-tap **`Move to Shared Folder`** button (for sync cards) or **`Choose Default Folder`** (in Settings).
  - Handle `OpenFolderOutcome.noHandler` with a helpful dialog/snackbar showing the human-readable folder path (e.g., `Documents/Orcsync/Camera Roll`).
  - Maintain strict ADR-0001 D1 terminology (zero `"Archive"` in UI copy).

### 4.2 Phase 4 Verification

- Flutter widget tests in `orcsync-app/test/android_receiver_storage_test.dart`:
  - Picking a `content://` destination in `ApproveContractScreen`, `ContractDetailScreen`, and `PresetEditorScreen` updates state and sends the URI to backend.
  - Android fresh-install onboarding prompt in `ApproveContractScreen` + `Set as default` flow.
  - `OpenFolderOutcome.appPrivateInaccessible` triggers the **Move to Shared Folder** action instead of silent failure.
- Full verification gates:
  - `cd orcsync-core && cargo test && cargo build --release --bin orcsync-daemon`
  - `cd orcsync-app && flutter analyze && flutter test`
  - `./build-android-core.sh` (cross-compile `arm64-v8a` `liborcsync_core.so` + release APK) and test Linux → Android receiving + folder change + `Open Folder` on a real Android device.
