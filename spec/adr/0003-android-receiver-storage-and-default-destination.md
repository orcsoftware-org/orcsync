# ADR-0003: Android SAF Receiver Storage, Folder Opening & Configurable Default Destination Folder

- **Status**: Implemented (Phases 1–4)
- **Date**: 2026-11-30
- **Related Specifications**: [core.md](../core.md), [app.md](../app.md), [ADR-0001](./0001-design-evolution-v2.md), [ADR-0002](./0002-destination-migration-and-refresh.md)
- **Originating Design Notes**: [2026-11-30.md](../prompts/2026-11-30.md)

---

## 1. Context

Orcsync's initial Android release focused on **Android as a sender** (reading user folders via Android Storage Access Framework / `SafBridgeServer.kt` + `AndroidSafSourceAdapter`), while Android receiving was left in app-private internal storage (`/data/user/0/com.orcsync.orcsync_app/files/orcsync/archive`) as a testing placeholder ([app.md](../app.md) §11, [ADR-0002](./0002-destination-migration-and-refresh.md) §3.7).

Real-world testing of **Linux → Android** receiving ([2026-11-30.md](../prompts/2026-11-30.md)) exposed three tightly linked limitations that prevent Android from acting as a first-class receiver:

1. **Destination folder cannot be changed on Android (silent failure)**:
   - On Android, `PlatformIoService.pickFolder()` launches `Intent.ACTION_OPEN_DOCUMENT_TREE` and returns a SAF `content://` tree URI.
   - All three destination pickers in `orcsync-app` (`ApproveContractScreen`, `ContractDetailScreen`, `PresetEditorScreen`) explicitly discard any `content://` result with no user feedback (`if (picked != null && !picked.pathOrUri.startsWith('content://'))`), leaving the sync pinned to `/data/user/0/.../files/orcsync/archive`.
   - Underneath the UI, `MainActivity.kt` only requests/persists `FLAG_GRANT_READ_URI_PERMISSION`, `SafBridgeServer.kt` only serves read-only `GET` endpoints (`/check`, `/list`, `/stat`, `/read`), and `orcsync-core` (`management.rs`, `archive.rs`, `migration.rs`) only accepts absolute POSIX paths via `LocalFilesystemTargetAdapter`.
2. **Received files are trapped in app-private storage & "Open Folder" opens the filesystem root**:
   - `/data/user/0/com.orcsync.orcsync_app/files/orcsync/archive` is Android internal app-private storage, inaccessible to Google Files, OEM file managers, and Gallery apps without root.
   - When the user taps **Open Folder**, `MainActivity.openLocalFolderPath()` sees that `/data/user/0/...` is not under `/storage/emulated/0`, and falls through to opening `primary:` (the root of Internal Storage) instead of the sync's folder.
   - Even when opening a real SAF `content://` URI, OEM file managers and Google Files often ignore subfolder `treeDocUri` intents or fall back to root unless AOSP `DocumentsUI` and `DocumentsContract.EXTRA_INITIAL_URI` are preferred cleanly.
3. **Default destination folder is hardcoded and not user-configurable (Android & Desktop)**:
   - Both `orcsync-daemon` and `ffi.rs` hardcode `archive_dir = <data_dir>/archive` at startup with no `set_default_destination_root` command or Settings UI.
   - On Android, an app cannot silently obtain write access to user-visible shared storage (e.g., `Documents/Orcsync`) without explicit user selection via `ACTION_OPEN_DOCUMENT_TREE`, so a configurable default destination folder is required both for Android receiver onboarding and for desktop ergonomics.

### Architectural Alternatives Considered

| Option | Summary | Trade-offs | Decision |
| --- | --- | --- | --- |
| **A. Android SAF Target Adapter** *(Chosen)* | Request persisted `READ \| WRITE` SAF tree permissions via `ACTION_OPEN_DOCUMENT_TREE`; extend `SafBridgeServer.kt` with authenticated target write/mkdir/stat/move/delete/space endpoints; add `AndroidSafTargetAdapter` in `orcsync-core`. | Play-Store compliant; zero broad permissions; works on Android 10–16+ including SD cards; received files immediately visible in file managers/Gallery. Slightly slower per-file metadata IPC and copy-then-verify moves instead of POSIX hardlinks. | **Selected** |
| **B. `MANAGE_EXTERNAL_STORAGE` (All Files Access)** | Request Android All Files Access permission and write directly to `/storage/emulated/0/...` via `LocalFilesystemTargetAdapter`. | Native POSIX speed and hardlinks, **but** restricted by Google Play policy for sync/sharing apps and requires intimidating system-wide Settings opt-in. | Rejected |
| **C. Hybrid (SAF + optional All Files Access)** | Maintain two Android receiver storage stacks. | Doubles testing, permission UX, and failure-mode surface with marginal benefit over local-POSIX-staged SAF writes. | Rejected |

---

## 2. Decision Summary

| # | Area | Decision | Scope |
| --- | --- | --- | --- |
| **D1** | Read/Write SAF Bridge & Permissions | Upgrade Android folder picking for destinations (and reusable folders) to persist `READ \| WRITE` SAF permissions; extend loopback `SafBridgeServer.kt` with authenticated `/target/*` endpoints (`check`, `mkdirs`, `stat`, `read`, `write`, `move`, `delete`, `space`, `resolve_subfolder`) and real `DocumentsContract` capability reporting. | `orcsync-app/android/...` (`MainActivity.kt`, `SafBridgeServer.kt`) |
| **D2** | `AndroidSafTargetAdapter` & Unified Root Dispatch | Generalize `TargetAdapter` with `root_identifier() -> String` and centralized root-to-adapter dispatch (`ArchiveManager::adapter_for_root`) supporting both POSIX paths and `content://` SAF URIs. Stage incoming `.part` bytes and recovery sidecars in fast local app-private POSIX storage; publish verified files into SAF with read-back BLAKE3 verification, `fd.sync()`, and atomic rename when supported; report honest `TargetCapabilities` per `spec/core.md` §6. | `orcsync-core` (`platform.rs`, `saf_bridge.rs`, `archive.rs`, `migration.rs`, `management.rs`) |
| **D3** | Configurable Default Destination Folder (Desktop & Android) | Persist `default_destination_root` in `node_settings` via `get_default_destination_root` / `set_default_destination_root` (exposed in `AgentDiagnosticsReport`). Changing the default applies to **new syncs only** — existing syncs remain in their concrete folders (materializing legacy `"default_archive"` bindings first). On fresh Android installs where no shared default is set yet, guide users in Settings and `ApproveContractScreen` to pick a visible shared folder instead of silently saving into `/data/user/0/...`. | `orcsync-core` (`management.rs`, `archive.rs`, `persistence.rs`), `orcsync-app` (`settings_screen.dart`, `approve_contract_screen.dart`, `app_controller.dart`) |
| **D4** | Honest Android `Open Folder` & App-Private Migration Path | Never fall back to opening `primary:` storage root for app-private `/data/user/0/...` paths; return a structured `app_private_inaccessible` outcome so the UI offers a one-tap **Move to Shared Folder** action (reusing ADR-0002 migration to move existing app-private files into SAF). For SAF `content://` URIs, prefer `DocumentsUI` with `vnd.android.document/directory` + `DocumentsContract.EXTRA_INITIAL_URI` so subfolders open accurately. | `orcsync-app` (`MainActivity.kt`, `platform_io_service.dart`, `files_screen.dart`, `sync_screen.dart`, `settings_screen.dart`) |
| **D5** | Cross-Platform Migration Compatibility | Reuse ADR-0002's `MigrationEngine` seamlessly across POSIX ↔ SAF and SAF ↔ SAF transitions (`supports_same_fs_hardlink_move = false` on SAF, automatically executing verified `copy → read-back BLAKE3 verify → ledger commit → delete source`, plus same-tree `DocumentsContract.moveDocument` fast path when supported). | `orcsync-core` (`migration.rs`, `platform.rs`) |

---

## 3. Detailed Decisions

### D1. Android Read/Write SAF Bridge (`MainActivity.kt` & `SafBridgeServer.kt`)

#### 1.1 Persisted Read/Write SAF Folder Picker

- Extend `MainActivity.kt` `pickSafFolder` (accepting optional `writable: Boolean = false` argument from `PlatformIoService`):
  - When `writable == true` (destination pickers, Default Received Folder picker, Preset destination picker): launch `Intent.ACTION_OPEN_DOCUMENT_TREE` with:
    - `FLAG_GRANT_READ_URI_PERMISSION | FLAG_GRANT_WRITE_URI_PERMISSION | FLAG_GRANT_PERSISTABLE_URI_PERMISSION | FLAG_GRANT_PREFIX_URI_PERMISSION`
  - In `onActivityResult`: call `contentResolver.takePersistableUriPermission(uri, FLAG_GRANT_READ_URI_PERMISSION | FLAG_GRANT_WRITE_URI_PERMISSION)` (falling back to read-only grant only if `writable == false`).
  - Verify the returned URI actually holds persisted write permission before returning success to Flutter; if the provider denied write access, return an actionable error (`SAF_WRITE_PERMISSION_DENIED`) so the UI informs the user cleanly instead of silently ignoring the pick.
- Keep `pickSafFolder(writable = false)` for source-only pickers so read-only source syncs never ask for unnecessary write privileges.

#### 1.2 Authenticated `/target/*` Endpoints on `SafBridgeServer.kt`

`SafBridgeServer.kt` remains **loopback-only (`127.0.0.1:<ephemeral>`)** and requires `X-Orcsync-Saf-Token` on every request. Existing read-only source `GET` endpoints (`/check`, `/list`, `/stat`, `/read`) remain backward-compatible.

Add target write/management endpoints supporting both `tree` URIs (`content://.../tree/<root>`) and `tree+document` subfolder URIs (`content://.../tree/<root>/document/<subpath>`):

| Method & Path | Purpose | Semantics |
| --- | --- | --- |
| `GET /target/check?root_uri=...` | Verify persisted `READ \| WRITE` grant & provider flags | Returns `{ state, writable, supports_rename, supports_move, available_bytes, detail }`. Uses `StorageManager.getAllocatableBytes()` / `StatFs` on external storage when resolvable; `null` if unknown. |
| `POST /target/resolve_subfolder?root_uri=...&name=...` | Create or resolve an immediate child folder under a SAF root | Used when approving a sync under a configured SAF default folder (e.g., `Documents/Orcsync` + `Camera Roll`). Returns canonical tree-document URI (`DocumentsContract.buildDocumentUriUsingTree(treeUri, childDocId)`). |
| `GET /target/stat?root_uri=...&rel_path=...` | Stat a relative path inside the SAF root | Walks/caches directory document IDs along `rel_path`. Returns `404` if absent, or `{ exists: true, is_dir, byte_len, document_uri, flags }`. |
| `GET /target/read?root_uri=...&rel_path=...&offset=...` | Stream bytes of a published file in SAF | Used for read-back BLAKE3 verification, export, and cross-root migration reads. |
| `POST /target/write?root_uri=...&rel_path=...&mime=...&atomic=...&fsync=...` | Stream file bytes from HTTP request body (`Content-Length` required) into SAF | Ensures parent directories exist. **Never overwrites an existing file at `rel_path`**: returns `409 Conflict` if `rel_path` already exists. When `atomic == true` and parent supports `FLAG_SUPPORTS_RENAME`: creates temporary sibling `.orcsync_tmp_<uuid>`, streams bytes, calls `ParcelFileDescriptor.fileDescriptor.sync()` if `fsync == true`, then calls `DocumentsContract.renameDocument()` to final filename (cleaning up temp file on error). Note: handles Android SAF's automatic suffixing quirk by verifying the resulting `COLUMN_DISPLAY_NAME` matches the requested filename (returning `409` and deleting the temp doc if a concurrent collision caused SAF to append `" (1)"`). |
| `POST /target/move?root_uri=...&src_rel=...&dst_rel=...` | Same-tree non-overwriting move (optional fast path) | Checks `dst_rel` does not exist (`409` if present). Uses `DocumentsContract.moveDocument` / `renameDocument` only when supported; returns `501 Not Implemented` if unsupported so Rust falls back to verified copy-then-delete. |
| `DELETE /target/file?root_uri=...&rel_path=...` | Delete a specific file inside the SAF root | Used after verified cross-FS migration commit (refcount == 0) or temp cleanup. |
| `DELETE /target/empty_dir?root_uri=...&rel_path=...` | Remove an empty directory only | Queries child count first; never deletes non-empty directories (`409` if non-empty). Used by ADR-0002 empty-subdir pruning. |

#### 1.3 Directory Document-ID Caching & Path Sanitization

- `SafBridgeServer` maintains a bounded thread-safe LRU/map cache `(root_uri, rel_dir) -> dir_doc_id` invalidated on `FileNotFoundException` or `DELETE /target/empty_dir`, avoiding O(depth) `ContentResolver.query` walks on every file in a batch.
- All `rel_path` segments are validated against `..`, leading `/`, NUL bytes, and empty segments in both Rust and Kotlin.

---

### D2. `AndroidSafTargetAdapter` & Unified Root Dispatch (`orcsync-core`)

#### 2.1 Root Identification & Adapter Factory

- Add `fn root_identifier(&self) -> String` on `TargetAdapter`:
  - `LocalFilesystemTargetAdapter` returns its canonical POSIX root string.
  - `AndroidSafTargetAdapter` returns its canonical SAF `content://` URI string (normalized consistently with `normalize_location_key`).
- Centralize root resolution in `ArchiveManager`:
  - `ArchiveManager` holds an optional `Arc<dyn AndroidSafTargetBridge>` (wired to `LoopbackSafBridge` on Android, `None` on Desktop), a `local_staging_root: PathBuf` (`<data_dir>/staging`), and a `local_recovery_root: PathBuf` (`<data_dir>/recovery_saf`).
  - `ArchiveManager::adapter_for_root(&self, root: &str) -> Result<Arc<dyn TargetAdapter>, CoreError>`:
    - If `root.trim().is_empty() || root.trim() == "default_archive"` → returns the current default `TargetAdapter`.
    - If `root.starts_with("content://")` → requires `saf_bridge`, returns `Arc<AndroidSafTargetAdapter>`.
    - Otherwise → validates absolute POSIX path and returns `Arc<LocalFilesystemTargetAdapter>`.
- Update `TargetApproveContract`, `UpdateContractTargetRoot`, `MigrationEngine`, `ArchiveManager::export_committed_entry`, and `ArchiveManager::recover_on_startup` to use `adapter_for_root()` instead of hardcoding `LocalFilesystemTargetAdapter::with_default_desktop_capabilities(...)` and `Path::is_absolute()`.

#### 2.2 Staging, Publishing, Sidecars & Durability Guarantees

- **Local POSIX Staging (`<data_dir>/staging/`)**:
  - `prepare_staging`, `append_staging_chunk`, `open_staging_writer`, and `verify_staging` operate on fast app-private POSIX files under `<data_dir>/staging/` even when publishing to a SAF root.
  - Benefits: full 256 KiB streaming throughput over mTLS, instant crash-safe resume offsets, zero `.part` clutter in user-visible `Documents`/`Pictures` folders, and Android MediaStore never indexes incomplete transfers.
- **Verified SAF Publish (`publish_staged`)**:
  1. Staging bytes are already length- and BLAKE3-verified locally.
  2. Check `GET /target/stat` for `routed_relative_path`:
     - If present: stream via `GET /target/read` and compute BLAKE3. If length and digest match → return `Ok(())` idempotently. Otherwise → return `ErrorCode::Conflict` (never overwrite unrelated user files).
  3. Stream local staging file to `POST /target/write` (with `atomic=true` when `supports_rename`, `fsync=true` when `PowerLossDurable` is required).
  4. **Read-back verification**: Stream the newly published SAF document back via `GET /target/read`, compute BLAKE3, and verify exact match with `(expected_len, expected_digest)`. If verification fails, attempt cleanup of the corrupt document and return `ErrorCode::IntegrityFailure` (before SQLite commit!).
  5. Only after read-back verification succeeds does `ArchiveManager` commit SQLite and remove the local staging `.part` file.
- **Recovery Sidecars (`<data_dir>/recovery_saf/<blake3(root_uri)[..16]>/`)**:
  - Store `DurableRecoveryRecord` v2 JSON files (with `storage_root = Some(root_uri)`) in app-private POSIX storage keyed by root hash rather than creating a `.orcsync_internal` folder inside the user's shared Android SAF directory.
  - Rationale: keeps user `Pictures/` and `Documents/` folders completely clean, avoids slow per-file SAF metadata writes, guarantees real POSIX `fsync` + atomic rename for sidecar durability, and keeps startup crash recovery instant. (Trade-off: if the user uninstalls the app, `orcsync.db` and `recovery_saf/` are removed while the received user files in shared storage remain safely preserved on disk.)
- **Honest Capability Reporting (`spec/core.md` §6)**:
  - `AndroidSafTargetAdapter::capabilities()` dynamically reflects the provider flags returned by `GET /target/check`:
    - `ReadBackVerified`: always included (enforced via `GET /target/read` BLAKE3 check).
    - `PowerLossDurable`: included when `ParcelFileDescriptor.fileDescriptor.sync()` is supported (true on Android's `com.android.externalstorage.documents` primary & SD providers).
    - `AtomicVisibility`: included when `supports_rename == true` (true on `com.android.externalstorage.documents` using `.orcsync_tmp_*` + `renameDocument`); omitted if a 3rd-party SAF provider does not support rename (which transparently triggers ADR-0001 D3 `NeedsConfirmation` on the sender rather than silently lying).
    - `supports_same_fs_hardlink_move`: `false`.

---

### D3. Configurable Default Destination Folder (Desktop & Android)

#### 3.1 Persistence & Management IPC

- Store the node's default destination root in SQLite `node_settings` under key `"default_destination_root"`:
  - **Desktop (Linux/macOS/Windows)**: If unset in `node_settings`, defaults to `<data_dir>/archive` (`default_destination_configured = true`). User can change it to any writable absolute POSIX folder (e.g., `~/Orcsync` or `/mnt/nas/Orcsync`) or reset to built-in default.
  - **Android**: If unset in `node_settings`, `default_destination_root` is `None` (`default_destination_configured = false`), while internal fallback `archive_dir` remains `<data_dir>/archive` solely for diagnostics and backward compatibility with already-created legacy syncs. Once the user picks a writable SAF folder (e.g., `Documents/Orcsync`), `"default_destination_root"` stores that SAF `content://` URI (`default_destination_configured = true`).
- Add Management IPC commands:
  - `ManagementRequest::GetDefaultDestinationRoot` → `ManagementResponse::DefaultDestinationRoot { destination_root: Option<String>, fallback_archive_dir: String, is_configured: bool, is_app_private_fallback: bool, available_bytes: Option<u64> }`
  - `ManagementRequest::SetDefaultDestinationRoot { destination_root: String }` → validates target writability (POSIX dir on Desktop; `GET /target/check` with `writable == true` on Android), materializes any legacy `"default_archive"` rows in `contract_local_bindings` to the **previous** concrete default root (so existing syncs never silently shift!), saves the new value in `node_settings`, refreshes `ArchiveManager`'s default target adapter, and returns `DefaultDestinationRoot`.
- Extend `AgentDiagnosticsReport` with optional `default_destination_root: Option<String>` and `default_destination_is_app_private: bool` so `AppController` has immediate access on startup without extra RPCs.

#### 3.2 New-Syncs-Only Semantics

- When approving a new incoming sync (`TargetApproveContract`):
  - The receiver resolves and persists the **concrete** root (never bare `"default_archive"` for new syncs) in both `contract_local_bindings` and `contract_storage_policy_history`.
  - On Desktop: defaults to `<default_destination_root>/<sanitized_sync_name>` (editable).
  - On Android with a configured SAF default folder: calls `POST /target/resolve_subfolder` (or uses the default root directly if subfolder creation is declined/unavailable) to create `<Default SAF Folder>/<sanitized_sync_name>` as a standard tree-document URI (`content://.../tree/<root>/document/<subpath>`).
- When the user later changes the **Default Destination Folder** in **Settings**:
  - **Applies to new syncs only.** Existing active/paused syncs remain untouched in their current folders and are **not** migrated.
  - Settings displays clear helper text: *"Used for new incoming syncs. Existing syncs stay in their current folders unless you change them individually."*

#### 3.3 Android Fresh-Install Onboarding UX

- **Settings → Storage → Default destination folder** (Desktop & Android):
  - Shows human-readable folder name (e.g., `Documents/Orcsync` on Android, `/home/user/Orcsync` on Linux), available free space, **Change** button, and **Open Folder** button (disabled/replaced with guidance if still app-private).
  - On Android when unconfigured: shows a clear notice *"Choose a shared folder (such as Documents/Orcsync) so received files appear in your file manager."* with a prominent **Choose Folder** button.
- **ApproveContractScreen** on Android:
  - Removes the `content://` filter so picked SAF folders are accepted and displayed cleanly via `formatFolderDisplayLabel`.
  - If `default_destination_root` is not yet configured on Android, the `Save to` card displays **"Choose a shared folder"** (highlighted, required before tapping `Approve`) with an opt-in checkbox **"Set as default folder for future syncs"** (checked by default). Users can never accidentally trap new received files in invisible `/data/user/0/...`.
- **ContractDetailScreen (`Save to → Change`)** & **PresetEditorScreen (`Default destination → Pick`)**:
  - Remove `!picked.pathOrUri.startsWith('content://')` everywhere; use `pickFolder(writable: true)` and display human-readable SAF folder paths.

---

### D4. Honest Android `Open Folder` & App-Private Migration UX

#### 4.1 Fixing `MainActivity.openFolderExternally`

- Change the `openFolder` MethodChannel return contract (backward-compatible map or structured status `openFolderDetailed`, keeping `openFolder` returning `bool` or structured map):
  - Outcomes: `"opened"`, `"app_private_inaccessible"`, `"permission_denied"`, `"no_handler"`.
- **Never fall back to `primary:` root for app-private paths (`/data/user/...`, `/data/data/...`)**:
  - Immediately return `"app_private_inaccessible"` instead of launching a misleading Intent to Internal Storage root.
- **Improve `openSafFolderUri(uri)` for Android 11–16+ (including OnePlus OxygenOS & Google Files)**:
  - Extract `docId` preferring `DocumentsContract.getDocumentId(uri)` (exact subfolder) over `DocumentsContract.getTreeDocumentId(uri)`.
  - Build both `treeDocUri = DocumentsContract.buildDocumentUriUsingTree(uri, docId)` and `standaloneDocUri = DocumentsContract.buildDocumentUri(authority, docId)`.
  - **Intent priority order**:
    1. Explicit AOSP/Google `DocumentsUI` package (`com.google.android.documentsui`, then `com.android.documentsui`) if installed and able to resolve `ACTION_VIEW` with `setDataAndType(standaloneDocUri, DocumentsContract.Document.MIME_TYPE_DIR)` and `putExtra(DocumentsContract.EXTRA_INITIAL_URI, treeDocUri)` — because `DocumentsUI` reliably opens the exact target subfolder without falling back to home/root.
    2. Generic `ACTION_VIEW` with `treeDocUri` + `MIME_TYPE_DIR` + `FLAG_GRANT_READ_URI_PERMISSION` + `EXTRA_INITIAL_URI`.
    3. Generic `ACTION_VIEW` with `standaloneDocUri` + `MIME_TYPE_DIR` + `EXTRA_INITIAL_URI`.
    4. Generic `ACTION_VIEW` with `resource/folder` MIME type.
  - **Remove the blind `rootUri` (`primary:`) fallback** when a specific subfolder URI was requested — if no handler can open the folder, return `"no_handler"` so the UI tells the user the exact readable path (e.g., `Internal storage / Documents / Orcsync / Camera Roll`) instead of silently dropping them at root.

#### 4.2 Moving Legacy App-Private Files to Shared Storage

- On Android, if an existing sync's `destination_root` is in app-private storage (`/data/user/...`):
  - **Files → Received** card and **Sync Detail** show a subtle info banner: *"Saved in app-private storage (hidden from file managers)."* with a **`Move to Shared Folder`** button.
  - Tapping **`Move to Shared Folder`** (or tapping **Open Folder** and choosing **Move to Shared Folder** from the dialog) launches `pickFolder(writable: true)` and calls `updateContractTargetRoot(contract, pickedUri)` — which triggers ADR-0002's crash-safe local migration to copy, BLAKE3-verify, commit, and clean up the old app-private files automatically!

---

### D5. Cross-Platform Migration Compatibility (ADR-0002 Integration)

- `MigrationEngine` in `orcsync-core/src/migration.rs` switches from instantiating `LocalFilesystemTargetAdapter` directly to calling `self.archive.adapter_for_root(&root)`:
  - **App-private POSIX → SAF** (legacy migration): `src_adapter` is `LocalFilesystemTargetAdapter`, `dst_adapter` is `AndroidSafTargetAdapter` → `same_filesystem_roots` returns `false` → executes verified cross-FS path (`read source → local POSIX staging → BLAKE3 verify → publish to SAF + read-back verify → sidecar → SQLite ledger commit → unlink source if refcount == 0`).
  - **SAF → SAF (same tree, e.g. rule change or subfolder rename)**: uses `POST /target/move` when supported (`FLAG_SUPPORTS_MOVE`/`FLAG_SUPPORTS_RENAME`), or verified copy-then-delete fallback.
  - **SAF → SAF (different trees)**: executes verified cross-FS copy-then-delete path.
  - **Permission loss on SAF target**: If the user revoked SAF permission or removed an SD card, `GET /target/check` returns `permission_denied` / `unavailable`, surfacing `ErrorCode::MissingPermission` / `ErrorCode::UnavailableSource` (`user_action_required`) cleanly with a **Re-select Folder** action in the UI.

---

## 4. Non-Goals & Deferred Scope

- **`MANAGE_EXTERNAL_STORAGE` / All Files Access**: Explicitly out of scope to preserve Play Store compatibility and least-privilege security.
- **MediaStore-only writing**: Not used as primary storage because MediaStore cannot represent arbitrary user-chosen directory structures or non-media files cleanly; however, files written via SAF under `Pictures/`, `Movies/`, `DCIM/`, or `Documents/` are automatically indexed by Android's media scanner.
- **Automatic migration when changing Default Destination Folder**: Explicitly out of scope per product decision — changing the default affects new syncs only.

---

## 5. Security, Privacy & Battery Invariants

1. **Zero new Android manifest permissions**: Uses only SAF `ACTION_OPEN_DOCUMENT_TREE` with user-granted, folder-scoped persisted `READ | WRITE` URI permissions.
2. **Loopback isolation**: All new `/target/*` endpoints on `SafBridgeServer.kt` bind strictly to `127.0.0.1` and enforce the per-launch 128-bit `X-Orcsync-Saf-Token`.
3. **No raw path leakage in default logs**: SAF URIs and file paths are omitted or redacted in default runtime logs (`logging.rs`).
4. **Immutability & no silent overwrites**: `POST /target/write` and `POST /target/move` strictly reject overwriting existing unrelated files (`409 Conflict`), and SQLite commit + sender ACK happen only after SAF read-back BLAKE3 verification succeeds.
5. **Android SAF-only receiver storage (Amendment — 2026-11-30)**: Android embedded nodes enforce `require_saf_targets_only = true` in `orcsync-core` (`ffi.rs`, `management.rs`) and `orcsync-app`. New sync approvals, destination updates, presets, and default destinations MUST target a user-selected `content://` SAF folder so received data never accumulates in app-private storage (where clearing app storage would destroy `orcsync.db` and device identity). Existing legacy app-private entries remain readable strictly as migration sources so users can migrate out safely.
6. **O(1) startup recovery & O(1) SAF lookups (Amendment — 2026-11-30)**: `ArchiveManager::recover_on_startup()` skips sidecar verification for `archive_entry_id`s already committed in SQLite, `set_android_saf_target_bridge()` runs missing-sidecar recovery asynchronously, pending migrations resume only after the SAF bridge is attached, and `SafBridgeServer.kt` uses O(1) direct `ExternalStorageProvider` document-ID probing before falling back to directory enumeration.
7. **Battery**: Staging & verification happen only during active transfer/migration sessions; `OrcsyncSyncService` holds wake locks during active migrations and releases them immediately on completion or cancellation.

---

## 6. Verification & Acceptance Criteria

1. **Android destination pick & approve**: Picking a shared folder (e.g., `Documents/Orcsync`) during sync approval saves received files visibly into `Documents/Orcsync/<SyncName>/...` on Android.
2. **Android post-sync destination change**: Changing an active sync's `Save to` folder on Android (including from legacy `/data/user/0/...` to a shared SAF folder, or from one SAF folder to another) migrates all saved files via ADR-0002 with BLAKE3 verification, updates the ledger, and removes the old copies safely.
3. **Default destination folder (Desktop & Android)**: Changing the Default Destination Folder in Settings persists across restarts, applies to newly approved syncs, and leaves already-active syncs untouched in their existing folders.
4. **Android `Open Folder`**:
   - Tapping `Open Folder` on a SAF-backed sync opens that exact folder (not the filesystem root) on Google Files / DocumentsUI / OEM file managers, or clearly shows the readable path if no handler supports directory intents.
   - Tapping `Open Folder` on a legacy app-private sync never opens filesystem root and instead offers a one-tap **Move to Shared Folder** action.
5. **Android capability honesty**: `AndroidSafTargetAdapter` passes full unit + mock-bridge integration tests covering idempotent republish, conflict rejection (zero overwrite), crash recovery, read-back verification failure rollback, and `MigrationEngine` POSIX ↔ SAF + SAF ↔ SAF migrations.
