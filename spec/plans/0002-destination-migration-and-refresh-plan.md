# Implementation Plan: Post-Sync Destination Migration & Optional Sender Refresh

- **ADR Reference**: [ADR-0002](../adr/0002-destination-migration-and-refresh.md)
- **Specs**: [core.md](../core.md), [app.md](../app.md), [ADR-0001](../adr/0001-design-evolution-v2.md)
- **Originating Design Notes**: [2026-11-29.md](../prompts/2026-11-29.md)
- **Date**: 2026-11-29
- **Strategy**: Deliver in 4 incremental, independently testable phases. Phases 1–3 deliver the complete receiver-local validation, crash-safe migration engine, and Flutter UX with zero peer-protocol changes; Phase 4 adds the optional, `IncludeExisting`-gated sender Refresh protocol and UI.

---

## Phase 1: Core Persistence, Provenance, Validation & Local Migration Engine (`D1`, `D2`, `D3`)

*Goal: Build durable storage policy history, ledger provenance, two-tier out-of-sync validation, per-contract transfer coordination, and the crash-safe local migration engine in `orcsync-core`.*

### 1.1 Exact Files to Create / Modify
- **Modify**: `orcsync-core/src/domain.rs` — add `MigrationJobId` (`mig`), `RefreshRequestId` (`rfr`), `MigrationJobStatus`, `MigrationItemClassification`, `MigrationItemState`.
- **Modify**: `orcsync-core/src/persistence.rs` — add SQLite Migration 7, policy history & migration job/item repositories, `ArchiveEntryRecord` provenance fields (`storage_root`, `policy_seq`, `migrated_at`, `refreshed_at`), shared-path refcount query.
- **Modify**: `orcsync-core/src/platform.rs` — bump `DurableRecoveryRecord` to v2 (`#[serde(default)]` fields), add `TargetMigrationCapabilities` & `TargetAdapter` migration helper methods, implement real OS `available_space_bytes()` (`statvfs` / Windows API) in `LocalFilesystemTargetAdapter`, add non-overwriting same-FS move (`hard_link` / `renameat2(RENAME_NOREPLACE)` / case-only temp rename), verified file removal, recovery sidecar deletion, and safe empty-dir pruning.
- **Modify**: `orcsync-core/src/archive.rs` — record concrete `storage_root` & `policy_seq` on commit, use `entry.storage_root` in `export_committed_entry`, extend `recover_on_startup` to scan historical roots and resolve dual-sidecar crash states, expose `MigrationCoordinator` check inside `admit_delivery_offer` and `finalize_and_publish_delivery`.
- **Create**: `orcsync-core/src/migration.rs` — `MigrationCoordinator`, `MigrationEngine`, two-tier validator, historical candidate path resolver, batch collision planner, per-item crash-safe executor, empty-directory pruner, startup recovery/resume hook.
- **Modify**: `orcsync-core/src/transfer.rs` — hook `MigrationCoordinator` active-session tracking into `PeerTargetServer::handle_connection` (`BeginIngestionSession` / `Drop`) so active sessions drain cleanly and new sessions receive retryable `ErrorCode::UnavailableSource` while a contract is migrating.
- **Modify**: `orcsync-core/src/lib.rs` — export `pub mod migration;`.

### 1.2 SQLite Schema Migration 7 (`orcsync-core/src/persistence.rs`)

Append `MigrationStep { version: 7, name: "0007_storage_policy_history_and_migration", sql: ... }`:

```sql
CREATE TABLE IF NOT EXISTS contract_storage_policy_history (
    policy_seq INTEGER PRIMARY KEY AUTOINCREMENT,
    contract_id TEXT NOT NULL,
    mapping_id TEXT NOT NULL,
    destination_root TEXT NOT NULL,
    preset_id TEXT,
    routing_rule_json TEXT NOT NULL,
    effective_from TEXT NOT NULL,
    superseded_at TEXT
);
CREATE INDEX IF NOT EXISTS idx_policy_history_contract_map
    ON contract_storage_policy_history(contract_id, mapping_id, policy_seq DESC);

ALTER TABLE archive_entries ADD COLUMN storage_root TEXT NOT NULL DEFAULT '';
ALTER TABLE archive_entries ADD COLUMN policy_seq INTEGER;
ALTER TABLE archive_entries ADD COLUMN migrated_at TEXT;
ALTER TABLE archive_entries ADD COLUMN refreshed_at TEXT;
CREATE INDEX IF NOT EXISTS idx_archive_entries_root_path
    ON archive_entries(storage_root, routed_relative_path);

CREATE TABLE IF NOT EXISTS migration_jobs (
    job_id TEXT PRIMARY KEY NOT NULL,
    contract_id TEXT NOT NULL,
    target_policy_seq INTEGER NOT NULL,
    target_destination_root TEXT NOT NULL,
    status TEXT NOT NULL,
    total_entries INTEGER NOT NULL DEFAULT 0,
    already_in_place_count INTEGER NOT NULL DEFAULT 0,
    movable_count INTEGER NOT NULL DEFAULT 0,
    moved_count INTEGER NOT NULL DEFAULT 0,
    missing_count INTEGER NOT NULL DEFAULT 0,
    conflict_count INTEGER NOT NULL DEFAULT 0,
    unroutable_count INTEGER NOT NULL DEFAULT 0,
    failed_count INTEGER NOT NULL DEFAULT 0,
    bytes_total INTEGER NOT NULL DEFAULT 0,
    bytes_migrated INTEGER NOT NULL DEFAULT 0,
    current_file_name TEXT,
    last_error TEXT,
    started_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    completed_at TEXT
);
CREATE INDEX IF NOT EXISTS idx_migration_jobs_contract_updated
    ON migration_jobs(contract_id, updated_at DESC);

CREATE TABLE IF NOT EXISTS migration_items (
    job_id TEXT NOT NULL REFERENCES migration_jobs(job_id) ON DELETE CASCADE,
    archive_entry_id TEXT NOT NULL,
    classification TEXT NOT NULL,
    state TEXT NOT NULL,
    source_root TEXT,
    source_rel_path TEXT,
    target_root TEXT NOT NULL,
    target_rel_path TEXT NOT NULL,
    resolved_target_rel_path TEXT,
    byte_len INTEGER NOT NULL,
    content_digest TEXT NOT NULL,
    keep_source_copy INTEGER NOT NULL DEFAULT 0,
    error_message TEXT,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (job_id, archive_entry_id)
);
CREATE INDEX IF NOT EXISTS idx_migration_items_job_state
    ON migration_items(job_id, state);
```

**Post-migration Rust backfill** (idempotent, runs once during `OrcsyncAgent::initialize` when `storage_root = ''` rows or unseeded policies exist):
1. For each receiving `(contract_id, mapping_id)` in `contract_local_routing_policies` without a `contract_storage_policy_history` row, resolve its effective concrete `destination_root` (substituting `default_archive` → `target_adapter.root_path()`) and insert its initial active policy row.
2. Backfill `archive_entries.storage_root` and `archive_entries.policy_seq` for any row where `storage_root = ''` from the corresponding active binding/policy.

### 1.3 Key `MigrationEngine` Algorithms (`orcsync-core/src/migration.rs`)
1. `record_policy_change(contract_id, mapping_id, concrete_root, preset_id, routing_rule)`:
   - Compare `(concrete_root, routing_rule)` against the latest unsuperseded history row; return `PolicyChangeOutcome::Unchanged(seq)` if identical, else mark prior row `superseded_at = now` and insert new row returning `PolicyChangeOutcome::Changed(new_seq)`.
2. `validate_contract(contract_id, deep_verify: bool) -> MigrationJobSummary`:
   - Load all `archive_entries` for `contract_id` sorted by `(committed_at ASC, archive_entry_id ASC)`.
   - If empty, record/return `InSync` summary immediately.
   - Recompute expected target paths using `routing::evaluate_routing` + `CollisionPathIndex` for `target_root` (excluding this contract's own relocating entries).
   - Run two-tier verification (fast stat at expected path; streaming BLAKE3 verification across ledger path → reverse-chronological policy history paths → bounded fallback scan in known historical roots).
   - Compute `keep_source_copy` via SQLite refcount check across `archive_entries`.
   - Persist `migration_jobs` + `migration_items`.
3. `execute_migration_job(job_id, cancel: CancellationFlag)`:
   - Acquire per-contract `MigrationCoordinator` gate; drain/cancel active incoming sessions for `contract_id` (5s grace); finalize `Verified`/`Publishing` stagings; purge incomplete `Receiving` stagings for `contract_id`.
   - Pre-flight real disk space check via `available_space_bytes()`.
   - Loop through `migration_items` in `planned` / `copying` / `verified_at_target` / `ledger_updated` states, executing the 5-step crash-safe protocol from ADR-0002 D3.4.
   - Support injectable fault points (`MigrationFaultPoint`: `AfterCopyBeforePublish`, `AfterPublishBeforeLedgerCommit`, `AfterLedgerCommitBeforeSourceUnlink`) for deterministic crash-recovery tests.
   - Prune strictly empty generated subdirectories below each `source_root` (never deleting `source_root`).
   - Transition job to `completed` (if `missing == 0 && failed == 0 && unroutable == 0`) or `completed_with_missing` / `failed`, release gate, emit audit & management events.
4. `resume_pending_migrations_on_startup()`:
   - Invoked in `OrcsyncAgent::initialize` after `archive.recover_on_startup()`. Spawns background resumption for any job in `validating`, `out_of_sync`, or `migrating`.

### 1.4 Phase 1 Verification
- `cargo test --manifest-path orcsync-core/Cargo.toml migration` (unit + SQLite + fault-injection tests).

---

## Phase 2: Management API, IPC/FFI & Linux/Android Storage Bridge (`D1`, `D2`, `D3`)

*Goal: Wire `MigrationEngine` into `OrcsyncAgent`, expose typed management commands over Desktop IPC and Android FFI, and document/verify platform storage capabilities.*

### 2.1 Exact Files to Modify
- **Modify**: `orcsync-core/src/management.rs` — attach `MigrationEngine` + `MigrationCoordinator` to `OrcsyncAgent`; wire `TargetApproveContract`, `UpdateContractLocalPolicy`, and `UpdateContractTargetRoot` to append `contract_storage_policy_history` and auto-trigger validation + background migration when changed; enrich `ReceivedDestinationSummary` with optional `migration_status`; add new `ManagementRequest` / `ManagementResponse` variants.
- **Modify**: `orcsync-core/src/bin/orcsync_daemon.rs` — pass `agent.migration_coordinator()` into `PeerTargetServer::with_migration_coordinator(...)`.
- **Modify**: `orcsync-core/src/ffi.rs` — pass `agent.migration_coordinator()` into embedded Android `PeerTargetServer::with_migration_coordinator(...)`; verify `orcsync_core_execute_json` handles all new management commands transparently.
- **Modify (documentation / capability hooks only if needed)**: `orcsync-core/src/saf_bridge.rs` & `orcsync-app/android/app/src/main/kotlin/com/orcsync/orcsync_app/SafBridgeServer.kt` — ensure clear capability reporting (`read_only_source` vs future `writable_target`); Android app-private POSIX destination roots use `LocalFilesystemTargetAdapter` out of the box with zero extra permissions.

### 2.2 Management IPC / FFI Contract (`management.rs`)

Add to `ManagementRequest`:

```rust
ValidateContractDestination {
    contract_id: ContractId,
    #[serde(default)]
    deep_verify: bool,
    /// When true (default), immediately starts background migration if out-of-sync.
    #[serde(default = "default_true")]
    auto_migrate: bool,
},
CancelContractMigration {
    contract_id: ContractId,
},
GetContractMigrationStatus {
    contract_id: ContractId,
    #[serde(default)]
    include_items: bool,
},
ListMigrationStatuses,
```

Add to `ManagementResponse`:

```rust
MigrationStatus {
    contract_id: ContractId,
    sync_state: String, // "in_sync" | "out_of_sync" | "migrating" | "completed_with_missing" | "failed"
    job: Option<MigrationJobSummary>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    items: Vec<MigrationItemSummary>,
},
MigrationStatuses {
    items: Vec<ContractMigrationStatusSummary>,
},
```

Update existing responses (additive, backward-compatible):
- `ManagementResponse::ContractLocalPolicy` adds optional `migration: Option<ContractMigrationStatusSummary>` so the UI learns immediately on save whether validation triggered a migration.
- `ReceivedDestinationSummary` adds optional `migration_status: Option<ContractMigrationStatusSummary>` so `Files → Received` renders migration progress & missing-file warnings in a single query.
- Audit events logged for `migration_started`, `migration_completed`, `migration_completed_with_missing`, `migration_cancelled`, `migration_failed`.

### 2.3 Phase 2 Verification
- `cargo test --manifest-path orcsync-core/Cargo.toml` (management IPC tests for `UpdateContractLocalPolicy` auto-triggering migration, consecutive reconfigurations `A → B → C`, cancel + resume, and `PeerTargetServer` rejecting incoming sessions while migrating).
- Build check: `cargo check --manifest-path orcsync-core/Cargo.toml --bins --lib`.

---

## Phase 3: Flutter App UX & Non-Blocking Migration Flows (`D4`)

*Goal: Deliver clear, calm, non-blocking out-of-sync detection, live migration progress, and missing-files notices across `Sync`, `Sync Detail`, and `Files → Received`, strictly adhering to ADR-0001 terminology.*

### 3.1 Exact Files to Modify
- **Modify**: `orcsync-app/lib/models/orcsync_models.dart` — add `MigrationJobModel`, `MigrationItemModel`, `ContractMigrationStatusModel`; extend `ReceivedDestinationSummaryModel` with optional `migrationStatus`.
- **Modify**: `orcsync-app/lib/state/app_controller.dart` — store `Map<String, ContractMigrationStatusModel> migrationStatusByContractId`; load via `list_migration_statuses` in `refreshAll()`; poll `list_migration_statuses` every 500 ms whenever any migration is active (`validating` / `migrating`), stopping polling immediately when idle; expose `validateContractDestination(contract, {bool deepVerify, bool autoMigrate})`, `cancelContractMigration(contract)`, and `fetchMigrationDetails(contractId)`.
- **Modify**: `orcsync-app/lib/screens/sync_screen.dart`:
  - Add non-blocking **Migration Attention / Progress Banner** at top of `SyncScreen` when any receiving sync is `out_of_sync`, `migrating`, or `completed_with_missing`.
  - Update Sync Card status summary to show live `"Moving files… X / Y"` progress bar or `"N files not found locally"` badge.
  - Update `ContractDetailScreen`:
    - Add **Destination Status Card** showing status pill, breakdown counts (`Already in place`, `Moved`, `Renamed to avoid overwrite`, `Not found locally`, `Skipped`), progress bar during active moves, **`Check & Reorganize`** button, and **`Cancel Move`** button.
    - Update post-save snackbar after `Edit Rules` / `Change` destination: if migration started, show `"Folder is out of sync — moving saved files to the new location…"`; if already in sync (0 files), show `"Destination & rules updated for future files"`.
- **Modify**: `orcsync-app/lib/screens/files_screen.dart`:
  - Show inline migration status / mini progress bar or `"N files not found locally"` warning strip on each `Received` destination card.
- **Modify**: `orcsync-app/lib/screens/approve_contract_screen.dart` & `orcsync-app/lib/screens/preset_editor_screen.dart`:
  - Harden destination/rule state retention: track `_destinationManuallyPicked` so clicking a preset card never silently resets a user-picked destination folder, and ensure `Customize…` round-trips retain destination root + template + timezone + fallback cleanly before `Accept & Start`.
- **Modify**: `orcsync-app/lib/widgets/common_widgets.dart` — add `StatusPill.forMigrationState(...)` helper using ADR-0001 terminology.

### 3.2 UI Copy Checklist (Zero `"Archive"` Terms)
- Out-of-sync detected: *"Folder is out of sync — moving saved files…"*
- In progress: *"Moving saved files • 42 / 120 moved"* (+ *"2 not found locally"* if any missing detected during scan)
- Completed cleanly: *"All 120 saved files are in the new destination"*
- Completed with missing files: *"Couldn't find all files locally — moved 118, 2 couldn't be found in previous folders"*
- Conflicts auto-disambiguated: *"3 files were renamed with a unique suffix to avoid overwriting existing files"*

### 3.3 Phase 3 Verification
- `flutter analyze` and `flutter test` in `orcsync-app/`.
- Widget tests covering: (a) migrating banner & live progress bar, (b) completed-with-missing notice, (c) `Files → Received` status strip, (d) `ApproveContractScreen` preserving user-picked destination folder when switching presets, (e) zero `"Archive"` strings in new UI copy.

---

## Phase 4: Optional Sender Refresh Flow (`D5`, `D6`)

*Goal: Allow receivers to optionally request re-transfer of locally missing files from the sender—strictly gated on `SelectionStartMode::IncludeExisting` ("Existing & new files") across UI, receiver core, and sender protocol.*

### 4.1 Exact Files to Modify
- **Modify**: `orcsync-core/src/persistence.rs` — add SQLite Migration 8 (`contract_refresh_requests`, `contract_refresh_items`, `deliveries.refresh_request_id` column + repository methods).
- **Modify**: `orcsync-core/src/protocol.rs` — add `PeerRequest::RequestContractRefresh`, `PeerResponse::RefreshPlanReport`, `RefreshItemDescriptor`, `RefreshItemPlanStatus`, optional `PendingRefreshNotice` in `PeerResponse::ReconcileContractsResult`, and optional `#[serde(default)]` `refresh_request_id` + `replaces_archive_entry_id` fields on `DeliveryManifestOffer`.
- **Modify**: `orcsync-core/src/archive.rs` — teach `admit_delivery_offer` and `finalize_and_publish_delivery` to authorize refresh offers against local `contract_refresh_requests`, publish into the active destination/rule, write v2 recovery sidecar, and update the existing `archive_entries` row (`storage_root`, `routed_relative_path`, `policy_seq`, `recovery_record_ref`, `refreshed_at`) + `contract_refresh_items` without creating duplicate logical entries.
- **Modify**: `orcsync-core/src/transfer.rs` — implement `PeerTargetServer` handler for `PeerRequest::RequestContractRefresh` with strict triple-validation (mTLS identity, active contract digest, `SelectionStartMode::IncludeExisting`, sender-side `deliveries` ownership); verify source file/spool availability (exact BLAKE3 match vs `modified_on_sender` vs `missing_on_sender`); execute `run_refresh_ingestion` reusing `StreamDelivery` & `ActiveTransferTracker`; add queued refresh pickup during `ReconcileContracts` for offline/Android senders.
- **Modify**: `orcsync-core/src/management.rs` — add `RequestContractRefresh { contract_id, archive_entry_ids: Option<Vec<ArchiveEntryId>> }` and `GetContractRefreshStatus { contract_id }` (enforcing `IncludeExisting` on receiver core before sending network request).
- **Modify**: `orcsync-app/lib/models/orcsync_models.dart`, `app_controller.dart`, `sync_screen.dart`, `files_screen.dart` — add `ContractRefreshStatusModel`, `requestContractRefresh(contract)` controller method, **`Request Refresh from <Peer>`** button (strictly hidden for `from_activation` syncs, replaced by plain-language explanation in Sync Detail), confirmation dialog showing missing file count, live refresh progress, and final report (`"Refreshed X of Y files • Z no longer on <Peer>"`).

### 4.2 SQLite Schema Migration 8 (`orcsync-core/src/persistence.rs`)

```sql
CREATE TABLE IF NOT EXISTS contract_refresh_requests (
    refresh_request_id TEXT PRIMARY KEY NOT NULL,
    contract_id TEXT NOT NULL,
    contract_revision INTEGER NOT NULL,
    peer_device_id TEXT NOT NULL,
    direction TEXT NOT NULL, -- receiver_requested | sender_fulfilling
    status TEXT NOT NULL,    -- queued_for_peer | requested | in_progress | completed | completed_partial | failed | rejected
    total_requested INTEGER NOT NULL DEFAULT 0,
    available_on_sender INTEGER NOT NULL DEFAULT 0,
    refreshed_count INTEGER NOT NULL DEFAULT 0,
    unavailable_on_sender INTEGER NOT NULL DEFAULT 0,
    modified_on_sender INTEGER NOT NULL DEFAULT 0,
    last_error TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    completed_at TEXT
);
CREATE INDEX IF NOT EXISTS idx_refresh_requests_contract
    ON contract_refresh_requests(contract_id, updated_at DESC);

CREATE TABLE IF NOT EXISTS contract_refresh_items (
    refresh_request_id TEXT NOT NULL REFERENCES contract_refresh_requests(refresh_request_id) ON DELETE CASCADE,
    archive_entry_id TEXT NOT NULL,
    original_delivery_id TEXT NOT NULL,
    mapping_id TEXT NOT NULL,
    expected_content_digest TEXT NOT NULL,
    expected_byte_len INTEGER NOT NULL,
    refresh_delivery_id TEXT,
    state TEXT NOT NULL, -- pending | available | transferring | refreshed | missing_on_sender | modified_on_sender | failed
    error_message TEXT,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (refresh_request_id, archive_entry_id)
);

ALTER TABLE deliveries ADD COLUMN refresh_request_id TEXT;
```

### 4.3 Phase 4 Verification
- `cargo test --manifest-path orcsync-core/Cargo.toml refresh` (mTLS loopback end-to-end tests).
- `flutter analyze` and `flutter test` in `orcsync-app/`.

---

## Edge-Case Matrix

| # | Edge Case | Expected Behavior | Verification Target |
| --- | --- | --- | --- |
| **E1** | Destination root & routing rule both change (`Shared/IMG.jpg` → `Pictures/Screenshots/2026-11/IMG.jpg`) | All verified files relocated to new root + layout; ledger & v2 sidecars updated; empty old subdirs pruned; old root itself preserved. | Phase 1 integration test |
| **E2** | Consecutive reconfigurations `A → B → C` before `A → B` completes | Job `A → B` cancelled cleanly at item boundary & marked `superseded`; new job targeting `C` moves already-moved files `B → C` and unmoved files `A → C`. | Phase 1 + 2 test |
| **E3** | Cross-filesystem move (`EXDEV`, e.g., `/home` → external USB / separate mount) | Real `statvfs` free-space pre-check → stream copy to target `.orcsync_internal/staging/mig_*.part` → `fsync` → BLAKE3 verify → non-overwriting publish → sidecar → SQLite commit → unlink source. | Phase 1 cross-FS test (simulated `EXDEV` adapter) |
| **E4** | Same-FS mount without hardlink support (FAT32 / exFAT / FUSE returning `EPERM`/`EOPNOTSUPP`) | Falls back cleanly to `renameat2(RENAME_NOREPLACE)` or staged copy-verify-publish without overwriting unrelated files. | Phase 1 platform test |
| **E5** | Case-only rename on case-insensitive FS (`Photo/a.jpg` → `PHOTO/a.jpg`) | Detects same `(dev, ino)` / equivalence; performs two-step sibling temp rename; never treats file as conflicting with itself. | Phase 1 unit test |
| **E6** | Unrelated file already exists at target path (different size or BLAKE3) | Never overwrites unrelated file; allocates deterministic collision-safe sibling (`stem__<digest8>.ext` → `stem__<digest8>__<entry_id>.ext`), increments `conflict_count`, surfaces notice in UI. | Phase 1 + 3 test |
| **E7** | Duplicate content shared across two logical entries (`core.md` §3.4) | Refcount query sets `keep_source_copy = 1`; copies to target without unlinking source so the other entry remains intact. | Phase 1 unit test |
| **E8** | Active incoming transfer when user edits destination/rules | `MigrationCoordinator` rejects new sessions with retryable `UnavailableSource`, drains active session (5s grace) or cancels cleanly, discards incomplete `Receiving` `.part` stagings, migrates, then resumes receiving at new destination. | Phase 1 + 2 concurrency test |
| **E9** | Process crash / power loss at every boundary (mid-copy, post-publish pre-SQLite, post-SQLite pre-unlink) | Startup recovery resumes cleanly with zero data loss, zero duplicate ledger rows, and consistent v2 sidecars. | Phase 1 fault-injection test |
| **E10** | User deleted or externally moved some files before migration | Movable files still migrate; missing files classified `missing`; job finishes `completed_with_missing`; UI shows clear notice with movable vs. missing counts. | Phase 1 + 3 test |
| **E11** | New rule's `missing_metadata_policy` is `Defer`/`Reject` and old file lacks EXIF date | Classified `unroutable` with reason; left untouched at current location; never deleted or guessed. | Phase 1 unit test |
| **E12** | Old directory contains unrelated user file, `.nomedia`, or symlink | `rmdir` fails with `ENOTEMPTY` and stops upward pruning safely; symlinks never followed; `source_root` never deleted. | Phase 1 unit test |
| **E13** | Insufficient disk space for cross-FS copy | Real free-space check fails fast with `ErrorCode::InsufficientSpace` before exhausting disk; source files & ledger remain untouched. | Phase 1 test |
| **E14** | Refresh requested on `FromActivation` ("New files only") sync | Hidden in UI; rejected by receiver management API; authoritatively rejected by sender `PeerTargetServer` with `ErrorCode::UnsupportedCapability`. | Phase 4 security test |
| **E15** | Refresh requested when file was also deleted or modified on sender | Deleted → reported `missing_on_sender`; Modified → reported `modified_on_sender` (original immutable entry not silently replaced with different bytes); available files still refresh cleanly. | Phase 4 mTLS integration test |
| **E16** | Refresh requested while Android sender is offline / sleeping | Request persisted as `queued_for_peer`; picked up automatically during `ReconcileContracts` when Android reconnects to Wi-Fi; sender initiates transfer back. | Phase 4 reconnect test |
| **E17** | Unsolicited or forged `refresh_request_id` sent by peer | Receiver rejects any `OfferManifests` carrying a `refresh_request_id` not matching an active locally created refresh request for that `(contract_id, mapping_id, archive_entry_id)`. | Phase 4 security test |
| **E18** | Duplicate Refresh clicks / mid-refresh disconnect | Reuses `refresh_request_id` and deterministic refresh `DeliveryId`s; already-refreshed items return `AlreadyCommitted`; partial files resume from staged byte offset. | Phase 4 idempotency test |

---

## Test & Verification Plan

### 1. Rust Core Automated Tests (`cargo test` in `orcsync-core/`)
- **Schema & Backfill**: Open a v6 SQLite fixture with existing contracts and `archive_entries`, run Migration 7 & 8, verify `contract_storage_policy_history` seeding and `archive_entries.storage_root` backfill.
- **Validation & Provenance**:
  - `test_validation_in_sync_zero_false_positives` (including collision-suffixed entries and Unicode NFC paths).
  - `test_validation_finds_files_across_consecutive_policy_history_a_b_c`.
  - `test_validation_classifies_movable_missing_conflict_unroutable`.
- **Migration Engine & Fault Injection**:
  - `test_migration_same_fs_hardlink_move_and_empty_dir_prune`.
  - `test_migration_cross_fs_copy_fsync_verify_commit_unlink`.
  - `test_migration_preserves_unrelated_file_via_collision_suffix`.
  - `test_migration_shared_content_keeps_source_copy`.
  - `test_migration_crash_recovery_all_three_fault_points` (mid-copy, post-publish pre-commit, post-commit pre-unlink) + `recover_on_startup` v2 sidecar rebuild.
  - `test_migration_supersedes_active_job_on_reconfiguration`.
  - `test_migration_coordinates_with_concurrent_incoming_mtls_session`.
- **Refresh Protocol (Phase 4)**:
  - `test_refresh_rejected_on_from_activation_sync_receiver_and_sender`.
  - `test_refresh_rejects_forged_delivery_id_and_unsolicited_refresh_offer`.
  - `test_refresh_end_to_end_mtls_with_partial_sender_deletion_and_modification`.
  - `test_refresh_offline_queue_and_reconcile_pickup`.
  - `test_refresh_resumable_and_idempotent_after_disconnect`.

### 2. Flutter Automated Tests (`flutter analyze` & `flutter test` in `orcsync-app/`)
- Unit tests for `ContractMigrationStatusModel`, `ContractRefreshStatusModel`, and `AppController` polling lifecycle (polling starts on active migration and stops immediately when idle).
- Widget tests for:
  - `SyncScreen` out-of-sync / migrating progress banner & missing-files attention card.
  - `ContractDetailScreen` destination status card, `Cancel Move`, `Check & Reorganize`, and `Request Refresh` visibility strictly gated on `include_existing` vs `from_activation`.
  - `FilesScreen` `Received` card migration progress & missing-files indicator.
  - `ApproveContractScreen` destination retention when switching Organization Presets.
- Terminology assertion test confirming zero user-facing occurrences of `"Archive"` in new/modified UI strings.

### 3. Real-LAN Acceptance Checklist (Ubuntu Desktop ↔ Android Phone)
1. Pair Ubuntu ↔ Android and create an **"Existing & new files"** sync (`Screenshots`); sync initial batch into default `Shared` directory.
2. On Ubuntu, open Sync Detail → `Edit Rules` / `Change`, switch destination folder to `~/Pictures/Screenshots` and layout to `{yyyy}-{mm}/{filename}` → verify immediate *"Folder is out of sync — moving saved files…"* banner, live progress, files physically moved into new hierarchy, old empty generated subdirs pruned, and `Files → Received` updated (`Open Folder` opens new location).
3. Reconfigure again (`A → B → C`) mid-move on a larger batch → verify zero lost files and clean convergence to `C`.
4. Delete 2 received files manually on Ubuntu, reconfigure layout → verify remaining files migrate cleanly and UI reports *"Couldn't find all files locally (2 missing)"*.
5. Tap **`Request Refresh from <Android>`** → verify only the 2 missing files re-transfer into the new destination/layout (while 1 file also deleted on Android reports *"1 no longer on <Android>"*) and total file count remains accurate.
6. Repeat deletion on a **"New files only"** sync → verify **`Request Refresh`** is hidden in UI and rejected if invoked via IPC.
7. Verify zero `"Archive"` strings in UI and export logs cleanly via the **Logs** tab.
