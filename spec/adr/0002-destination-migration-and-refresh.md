# ADR-0002: Post-Sync Destination & Structure Migration and Optional Sender Refresh

- **Status**: Implemented (Phases 1–4)
- **Date**: 2026-11-29
- **Related Specifications**: [core.md](../core.md), [app.md](../app.md), [ADR-0001](./0001-design-evolution-v2.md)
- **Originating Design Notes**: [2026-11-29.md](../prompts/2026-11-29.md) (Linux bug report section)

---

## 1. Context

[ADR-0001](./0001-design-evolution-v2.md) (D4) moved receiver destination roots and organization rules (`RoutingRule`) out of bilateral contracts into private, receiver-local storage policy so receivers can edit a sync's destination folder or organization pattern locally without renegotiating the contract. Under ADR-0001 D4, however, local policy updates apply strictly to *future* incoming deliveries; previously saved files are left untouched in their old locations.

Real-world Linux ↔ Android testing ([2026-11-29.md](../prompts/2026-11-29.md)) revealed a major UX and architectural gap with that "future-only" behavior:

1. **Silent inaction after post-sync reconfiguration**: When a user approves a sync with an unintended destination folder or organization layout (or later decides to reorganize saved files into a new parent folder/pattern) and updates the sync's destination/rules via `Edit Destination & Rules` (`UpdateContractLocalPolicy` / `UpdateContractTargetRoot`), the settings save successfully—but **nothing happens** to the files already received. The sender has already committed those deliveries and will not re-send them, leaving files stranded in the old folder structure with no feedback.
2. **Missing provenance for previously saved locations**: Inspection of `orcsync-core/src/persistence.rs` and `src/archive.rs` shows two concrete data-model gaps:
   - `archive_entries` records `routed_relative_path`, `source_relative_path`, `byte_len`, `content_digest`, and `metadata_json`, but **does not record `storage_root`** (the concrete destination root directory where the file was actually published). Instead, `ArchiveManager::resolve_target_adapter_for_mapping` looks up the *current* `contract_local_bindings.target_endpoint_id`. Once the destination root is changed, the ledger loses track of where previously committed files physically reside (breaking export and startup catalog rebuild for pre-change files).
   - `contract_local_bindings` and `contract_local_routing_policies` overwrite previous values in place (`ON CONFLICT DO UPDATE`), keeping **no history of previous `(destination_root, routing_rule)` configurations**. If a user reconfigures a sync once—or multiple times (`A → B → C`) before migration completes—the core cannot deterministically locate previously placed files.
3. **No local validation or migration engine**: The receiving device already possesses the full saved-file ledger, content hashes (`BLAKE3`), extracted metadata (`ExtractedMetadata`), peer/sync context, and local filesystem access—everything required to verify whether saved files match the active storage policy and safely relocate them locally without re-downloading over the LAN.
4. **No recovery path for locally missing files**: If some previously received files were deleted or moved externally by the user before migration runs, local migration cannot move them. For syncs configured to include full history (**"Existing & new files"** / `SelectionStartMode::IncludeExisting`), the user has no controlled way to ask the sender device to **Refresh** (re-transfer) only those missing files—whereas for **"New files only"** (`SelectionStartMode::FromActivation`) syncs, historical backfill must remain strictly disallowed.
5. **Supporting storage gaps**: `LocalFilesystemTargetAdapter::available_space_bytes()` currently returns a placeholder `10 GiB` rather than querying real OS free space (needed before cross-filesystem copies), and `SafBridgeServer.kt` / `saf_bridge.rs` currently expose only read-only source operations (`GET /check`, `/list`, `/stat`, `/read`), requiring clear platform capability boundaries for Android.

### Relationship to ADR-0001 D4 & Core Invariants

This ADR **amends ADR-0001 D4** (and clarifies `spec/core.md` §9 and §14) with a sharper distinction between **content immutability** and **explicit receiver-initiated organization**:

- **Unchanged (inviolable)**: Committed file *bytes* remain immutable; source deletions never delete saved copies; Orcsync never silently overwrites unrelated files; and implicit side-effects (peer renames, global File Types edits, metadata extractor upgrades) still never silently move existing files.
- **Amended**: When the receiver **explicitly updates** a sync's destination root or organization rule (or invokes explicit validation/reorganization), Orcsync validates the sync's saved files against the active storage policy and performs a **receiver-initiated, hash-verified, crash-safe local migration**, updating the ledger and durable sidecar recovery records atomically.

---

## 2. Decision Summary

| # | Area | Decision | Scope |
| --- | --- | --- | --- |
| **D1** | Policy history & file provenance | Persist append-only receiver storage policy history (`contract_storage_policy_history`), record concrete `storage_root` + `policy_seq` on every `archive_entries` row, and bump `DurableRecoveryRecord` to schema v2 so expected paths can always be deterministically recomputed locally. | `orcsync-core` (`persistence.rs`, `archive.rs`, `platform.rs`) |
| **D2** | Out-of-sync validation & detection | Run two-tier validation immediately on destination/rule change, on daemon/app startup for interrupted or pending migrations, and on demand. Classify every expected entry as `already_in_place`, `movable`, `missing`, `conflict`, or `unroutable` without false positives. | `orcsync-core` (`migration.rs`, `routing.rs`) |
| **D3** | Crash-safe, non-destructive local migration engine | Coordinate per-contract incoming transfers via `MigrationCoordinator` gate; persist durable `migration_jobs` & `migration_items`; use non-overwriting same-FS move (`hard_link` + ledger commit + `unlink`, with `renameat2`/case-only safe fallback) and cross-FS `copy -> fsync -> BLAKE3 verify -> publish -> sidecar -> ledger commit -> unlink`; preserve shared-content refcounts; safely prune empty generated subdirectories; support Linux/Desktop/Android-private POSIX now and define explicit SAF capability contract for future SAF targets. | `orcsync-core` (`migration.rs`, `platform.rs`, `archive.rs`, `transfer.rs`, `saf_bridge.rs`) |
| **D4** | Non-blocking Flutter UX | Surface non-blocking out-of-sync, live migration progress (`X / Y moved`, missing count), and completion/missing-files notices across `Sync`, `Sync Detail`, and `Files → Received`; strictly follow ADR-0001 terminology (zero `"Archive"` copy); harden `ApproveContractScreen` / `PresetEditorScreen` state retention. | `orcsync-app` (`sync_screen.dart`, `files_screen.dart`, `approve_contract_screen.dart`, `app_controller.dart`) |
| **D5** | Optional sender Refresh flow *(separate phase)* | Allow receiver to request a targeted **Refresh** of locally missing files from the sender over mTLS (with reconnect pickup for offline/Android senders). Strictly gated on `SelectionStartMode::IncludeExisting` across UI, receiver core, and sender protocol; uses fresh refresh-scoped delivery IDs so existing `archive_entries` remain intact until verified replacement commits. | `orcsync-core` (`protocol.rs`, `transfer.rs`, `archive.rs`, `management.rs`, `persistence.rs`), `orcsync-app` |
| **D6** | Wire & schema compatibility | Maintain strict backward compatibility for `DurableRecoveryRecord` v1 readers, `DeliveryManifestOffer` optional fields, and existing `ErrorCode` wire variants during migration busy responses. | `orcsync-core` (`domain.rs`, `protocol.rs`, `platform.rs`) |

---

## 3. Detailed Decisions

### D1. Storage Policy History & Saved-File Ledger Provenance

#### 1.1 Append-Only Storage Policy History

Every receiving contract mapping maintains a chronological history of its receiver-local storage configurations in a new SQLite table `contract_storage_policy_history`:

```sql
CREATE TABLE contract_storage_policy_history (
    policy_seq INTEGER PRIMARY KEY AUTOINCREMENT,
    contract_id TEXT NOT NULL, 
    mapping_id TEXT NOT NULL,
    destination_root TEXT NOT NULL,       -- Resolved canonical absolute root (never bare "default_archive")
    preset_id TEXT,
    routing_rule_json TEXT NOT NULL,      -- Full RoutingRule JSON snapshot
    effective_from TEXT NOT NULL,         -- ISO-8601 UTC
    superseded_at TEXT                    -- NULL while active; set when replaced
);
CREATE INDEX idx_policy_history_contract_map
    ON contract_storage_policy_history(contract_id, mapping_id, policy_seq DESC);
```

Rules:
- **Concrete root resolution**: Before inserting into `contract_storage_policy_history`, `"default_archive"` or empty root strings are resolved to the concrete default destination root path (e.g., `/home/user/.local/share/orcsync/archive`). This ensures historical paths remain valid even if the user later changes the node's default received folder.
- **No-op suppression**: Updating only `share_layout_preview_with_sender` (or saving an identical `(destination_root, routing_rule)`) does **not** append a new history row and does **not** trigger out-of-sync validation.
- **Multiple consecutive reconfigurations (`A → B → C`)**: Each distinct change marks the previous active row's `superseded_at` and appends a new active row. All prior rows are retained so that even if a user changes `A → B → C` before `A → B` finishes, every historical root and routing template remains searchable.
- **Migration 7 backfill**: On schema upgrade, seed one initial active history row per existing receiving `(contract_id, mapping_id)` from `contract_local_bindings` + `contract_local_routing_policies`, and backfill `archive_entries.storage_root` and `archive_entries.policy_seq` for pre-existing entries.

#### 1.2 Saved-File Ledger (`archive_entries`) & Sidecar Recovery Record v2

Extend `archive_entries` (Migration 7):

```sql
ALTER TABLE archive_entries ADD COLUMN storage_root TEXT NOT NULL DEFAULT '';
ALTER TABLE archive_entries ADD COLUMN policy_seq INTEGER;
ALTER TABLE archive_entries ADD COLUMN migrated_at TEXT;
ALTER TABLE archive_entries ADD COLUMN refreshed_at TEXT;
CREATE INDEX idx_archive_entries_root_path ON archive_entries(storage_root, routed_relative_path);
```

- Every newly committed entry (`ArchiveManager::finalize_and_publish_delivery`) records the concrete `storage_root` returned by its resolved `TargetAdapter` and the active `policy_seq`.
- `ArchiveManager::export_committed_entry` uses `entry.storage_root` (falling back to the current binding only if empty on unmigrated legacy records), eliminating the post-reconfig broken-export bug.
- **Recovery Record v2 (`DurableRecoveryRecord`)**:
  - Bump `RECOVERY_RECORD_SCHEMA_VERSION` from `1` to `2` while continuing to deserialize `v1` records cleanly via `#[serde(default)]`.
  - Add optional fields:
    - `storage_root: Option<String>`
    - `migrated_at: Option<DateTime<Utc>>`
    - `refreshed_at: Option<DateTime<Utc>>`
  - `ArchiveManager::recover_on_startup()` scans `.orcsync_internal/recovery/` across the default root, all active `contract_local_bindings` roots, **and** all distinct historical roots in `contract_storage_policy_history`. If the same `archive_entry_id` appears in both an old root and a new root after a mid-migration crash, the record with the newer `migrated_at` / `committed_at` whose file verifies at its path wins.

#### 1.3 Deterministic Expected Target Path Recomputation

For any committed `ArchiveEntryRecord` belonging to `(contract_id, mapping_id)`, its expected location under the currently active policy `(target_root, active_rule)` is computed strictly from local persisted data—zero sender contact required:

1. **Inputs**:
   - `source_relative_path`: `entry.source_relative_path`
   - `content_digest`: `entry.content_digest`
   - `metadata`: `entry.metadata` (`ExtractedMetadata` from `archive_entries.metadata_json`, containing EXIF capture time, media creation time, `fs.mtime`, `fs.created`, `detected_mime`, etc.)
   - `stable_entry_disambiguator`: `Some(entry.archive_entry_id.as_str())`
   - `context`: `RoutingContext`:
     - `peer_name`: current `trusted_peers.display_name` for `entry.source_device_id`
     - `peer_id`: `entry.source_device_id`
     - `sync_name`: `mapping.label` from the contract's `ContractDocument`
     - `sync_id`: `entry.contract_id`
   - `file_type_mappings`: current device-local `file_type_mappings` table
   - `naming_policy`: `terms.naming_policy` from `ContractDocument.target_terms[mapping_id]`
2. **Evaluation**: Call `routing::evaluate_routing(&active_rule, &naming_policy, &input)`.
   - If `RoutingDecision::Routed { routed_relative_path, .. }` → base expected relative path.
   - If `RoutingDecision::Deferred { reason }` or `RoutingDecision::Rejected { reason }` (for instance, the user switched `missing_metadata_policy` to `DeferWithReason` and an old photo lacks EXIF date) → classify entry as **`unroutable`** with `reason`. Leave the file safely untouched at its current location; never delete or guess a path.
3. **Deterministic Batch Collision Allocation**:
   - Sort all entries of the contract deterministically by `(committed_at ASC, archive_entry_id ASC)` so repeated validation runs produce identical target paths.
   - Load a `CollisionPathIndex` scoped to `target_root` containing:
     - Committed entries belonging to *other* contracts sharing `target_root`.
     - Already-planned target paths in this validation pass.
   - Apply `routing::allocate_collision_safe_path` so two distinct-digest entries within the batch never contend for the same target path (`stem__<digest8>.ext` → `stem__<digest8>__<entry_id>.ext`).

---

### D2. Out-of-Sync Validation & Detection

#### 2.1 Validation Triggers

| Trigger | Behavior |
| --- | --- |
| **Destination or organization rule changed** (`UpdateContractLocalPolicy`, `UpdateContractTargetRoot`) | If effective `(destination_root, routing_rule)` changed and contract has `> 0` committed entries: append policy history row, run validation immediately; if out-of-sync, transition to `migrating` and launch background migration job. |
| **Daemon / app startup** (`OrcsyncAgent::initialize`) | After `archive.recover_on_startup()`, inspect `migration_jobs` for any job in `validating`, `out_of_sync`, or `migrating` state. Re-validate and automatically resume interrupted migrations cleanly. |
| **Manual check** (`ValidateContractDestination`) | Explicit user action ("Check & Reorganize" in Sync Detail) to re-verify all expected files against disk, optionally with `deep_verify = true` (hash-verifying even `already_in_place` files). |
| **Excluded triggers (zero surprise moves)** | Peer display-name change, global File Types edit, or metadata extractor upgrade do **not** automatically mark existing syncs out-of-sync (preserving ADR-0001 D6/D7). Users may opt in via manual "Check & Reorganize". |

#### 2.2 Two-Tier Verification & Classification (Zero False Positives)

For each committed `ArchiveEntryRecord` of the contract (skipped immediately as `in_sync` if the contract has 0 committed entries):

1. **Compute expected destination**: `(target_root, expected_rel_path)` via D1.3. If unroutable → **`unroutable`**.
2. **Tier 1 — Fast check at expected target path**:
   - Check `symlink_metadata(target_root / expected_rel_path)` (never follow symlinks).
   - If a regular file exists with `len == entry.byte_len`:
     - If `entry.storage_root == target_root` AND `paths_equivalent_under_policy(&entry.routed_relative_path, &expected_rel_path, &naming_policy)` AND `!deep_verify`:
       - Classify as **`already_in_place`** (fast O(1) stat—no unnecessary re-hashing of gigabytes of unchanged files).
       - *Special case — case-only rename on case-insensitive FS*: If paths are equivalent under case-insensitive policy (`Photo/a.jpg` vs `PHOTO/a.jpg`) but differ in exact casing on disk, classify as **`movable`** (handled via two-step safe rename) only if exact casing differs; otherwise `already_in_place`.
     - Otherwise (ledger points elsewhere, or `deep_verify == true`): run streaming BLAKE3 verification at `target_root / expected_rel_path`.
       - If digest matches `entry.content_digest` → **`already_in_place`** (ledger & sidecar will be reconciled to `(target_root, expected_rel_path)`).
       - If digest or length **does not match** → target path is occupied by an **unrelated file** (`target_occupied_by_unrelated = true`).
3. **Tier 2 — Locate source copy across ledger + policy history** (when not `already_in_place`):
   - Build an ordered, deduplicated list of candidate `(root, rel_path)` locations:
     1. **Recorded ledger location**: `(entry.storage_root, entry.routed_relative_path)`.
     2. **Historical configured locations**: For each prior row in `contract_storage_policy_history` for `(contract_id, mapping_id)` in reverse chronological order (`policy_seq DESC`), recompute the entry's expected path under that historical `routing_rule` (plus its collision-suffixed variant `stem__<digest8>.ext` if present) under `hist.destination_root`.
     3. **Bounded directory fallback (optional when 1 & 2 miss)**: Scan matching-filename / matching-size regular files inside distinct historical `destination_root` directories (skipping `.orcsync_internal` and symlinks, capped at e.g. 50,000 dir entries per root) and verify streaming `BLAKE3 == entry.content_digest`.
   - For the first candidate where `symlink_metadata` is a regular file with `len == entry.byte_len` and streaming `BLAKE3 == entry.content_digest`:
     - If `target_occupied_by_unrelated == false` → **`movable`**.
     - If `target_occupied_by_unrelated == true` → **`conflict`** (source bytes found & verified, but an unrelated file occupies the target path; resolved non-destructively via collision-safe suffixing in D3.4).
   - If no candidate verifies → **`missing`** (file was deleted or moved outside Orcsync-managed roots).

#### 2.3 Contract Sync-Status Summary

A contract is **`in_sync`** if and only if:
- `movable == 0 && missing == 0 && conflict == 0 && unroutable == 0`, AND every `already_in_place` entry's ledger matches `(target_root, expected_rel_path)`.

Otherwise, validation marks the contract **`out_of_sync`** with exact counts (`total_entries`, `already_in_place`, `movable`, `missing`, `conflict`, `unroutable`, `bytes_to_move`).

---

### D3. Local Migration Engine (Crash-Safe, Non-Destructive & Coordinated)

#### 3.1 Coordinating Active Incoming Transfers (`MigrationCoordinator`)

Migrating files while `PeerTargetServer` is concurrently committing incoming files into the same sync would race on routing policies, directory creation, collision checks, and staging files.

Introduce a node-wide `MigrationCoordinator` shared between `OrcsyncAgent`, `ArchiveManager`, and `PeerTargetServer`:

```text
  UpdateContractLocalPolicy / Startup Resume
                    │
                    ▼
       [1] Register contract in MigrationCoordinator (gate = Migrating)
                    │
                    ├──► New incoming BeginIngestionSession / OfferManifests /
                    │    finalize_and_publish_delivery for THIS contract_id
                    │    immediately rejected with retryable error (D6)
                    │
       [2] Wait up to 5s for any active incoming session on THIS contract_id
           to finish its current file commit; cancel remaining session if busy
                    │
       [3] Finalize any Verified/Publishing stagings; discard incomplete
           Receiving (.part) stagings for THIS contract_id so sender retries
           cleanly against the new root & routing policy
                    │
       [4] Run Validation → Local Migration (per-item durable state machine)
                    │
       [5] Release gate → incoming transfers resume automatically under new policy
```

- **Isolation**: Locking is strictly **per `contract_id`**. Unrelated syncs continue uploading and downloading at full speed without blocking.
- **Mid-migration reconfiguration (`A → B → C`)**: If `UpdateContractLocalPolicy` is called again while a migration job for `contract_id` is running, `MigrationCoordinator`:
  1. Signals the running job's `CancellationFlag` and awaits clean completion of the current in-flight item checkpoint.
  2. Marks the interrupted job `superseded`.
  3. Appends policy `C` to `contract_storage_policy_history`.
  4. Starts a new validation + migration job targeting `C` (entries already committed at `B` move `B → C`; entries still at `A` move directly `A → C`).

#### 3.2 Durable Migration State Machine (SQLite)

Persist two tables (Migration 7) so crashes, OS kills, or daemon restarts resume cleanly from the exact last committed item:

```sql
CREATE TABLE migration_jobs (
    job_id TEXT PRIMARY KEY NOT NULL,
    contract_id TEXT NOT NULL,
    target_policy_seq INTEGER NOT NULL,
    target_destination_root TEXT NOT NULL,
    status TEXT NOT NULL, -- validating | out_of_sync | migrating | completed | completed_with_missing | failed | cancelled | superseded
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

CREATE TABLE migration_items (
    job_id TEXT NOT NULL REFERENCES migration_jobs(job_id) ON DELETE CASCADE,
    archive_entry_id TEXT NOT NULL,
    classification TEXT NOT NULL, -- already_in_place | movable | missing | conflict | unroutable
    state TEXT NOT NULL,          -- planned | copying | verified_at_target | ledger_updated | completed | skipped_missing | skipped_unroutable | failed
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
```

#### 3.3 Shared-Content Refcount Protection

Per `spec/core.md` §3.4, two logical `archive_entries` with equal `content_digest` (e.g., from rename `CreateNewEntry` or two contracts sharing a root) may point to the same physical file `(storage_root, routed_relative_path)`.

Before scheduling removal of a source file, query:
```sql
SELECT COUNT(*) FROM archive_entries
WHERE storage_root = ? AND routed_relative_path = ? AND contract_id != ?
```
(and within the same contract, check whether another entry NOT being migrated away still references `(source_root, source_rel_path)`).
- If count `> 0`, set `keep_source_copy = 1`: Orcsync **copies** the file to the new destination and **never unlinks** the source copy, protecting all other logical entries.

#### 3.4 Per-File Crash-Safe & Non-Destructive Move Protocol

Before starting cross-filesystem copies, replace the placeholder `available_space_bytes()` in `LocalFilesystemTargetAdapter` with real OS free-space inspection (`statvfs` on Unix, `GetDiskFreeSpaceExW` on Windows) and verify available headroom (`max_movable_file_bytes + min_free_bytes`, or total `bytes_to_move + min_free_bytes` when `keep_source_copy == 1`).

For each `movable` or `conflict` item (checking `CancellationFlag` between items and every 4 MiB during cross-FS copy):

1. **Pre-move source verification**:
   - Confirm source is a regular file (never symlink), `len == item.byte_len`, and streaming `BLAKE3 == item.content_digest`. If gone or modified externally since scan, mark `skipped_missing` and adjust job counts.
2. **Non-destructive target resolution**:
   - Check if `target_full_path` exists:
     - **Same physical file (same `(dev, ino)` on Unix, e.g., case-only rename on case-insensitive FS)**: Execute two-step rename via a unique sibling temp name in the same directory (`src -> .orcsync_case_<entry_id>.tmp -> dst`) + `fsync(parent_dir)`.
     - **Different path, identical verified content (`len` + `BLAKE3` match)**: Target already has valid bytes; skip file copy/link and go to Step 4.
     - **Unrelated file exists (size or `BLAKE3` mismatch)**: **Never overwrite.** Compute deterministic collision-safe sibling path using `routing::allocate_collision_safe_path` (`stem__<digest8>.ext` → `stem__<digest8>__<entry_id>.ext`), re-checking disk occupancy for each candidate, store in `resolved_target_rel_path`, and increment `conflict_count`.
3. **Relocate bytes**:
   - Create parent directories under `target_root`.
   - **Same filesystem (`dev(src) == dev(target_parent)` on Unix) and `keep_source_copy == 0`**:
     - Preferred path: **`hard_link(src, dst)`** + `fsync(target_parent_dir)`.
       - *Why `hard_link` + ledger commit + `unlink` instead of bare `rename`?*
         1. `hard_link` fails atomically with `EEXIST` if any unrelated file appeared concurrently at `dst` (whereas POSIX `rename` silently overwrites `dst`!).
         2. Until SQLite commits and `unlink(src)` runs, the file exists at **both** `src` and `dst`, so a power loss at any point leaves zero data loss and is 100% recoverable.
     - Fallback if `hard_link` returns `EPERM` / `EOPNOTSUPP` (e.g., FAT32, exFAT, some FUSE/SMB mounts):
       - On Linux, attempt `renameat2(src, dst, RENAME_NOREPLACE)`.
       - If unsupported, fall back to the cross-filesystem staging path below.
     - Fallback if `hard_link` returns `EXDEV` (different mount/filesystem): proceed to cross-filesystem path.
   - **Cross-filesystem or `keep_source_copy == 1`**:
     1. Transition item `planned → copying`.
     2. Stream-copy `src` → `<target_root>/.orcsync_internal/staging/mig_<job_id>_<entry_id>.part` (256 KiB buffer) while computing streaming `BLAKE3`.
     3. Verify copied `byte_len == item.byte_len` and `BLAKE3 == item.content_digest`.
     4. `fsync` staging file.
     5. Publish staging file into `resolved_target_full_path` via non-overwriting `hard_link`+`unlink(part)` (or `renameat2(RENAME_NOREPLACE)` / checked `rename`) + `fsync(target_parent_dir)`.
     6. Transition item `copying → verified_at_target`.
4. **Update recovery sidecar & SQLite ledger (durable commit point)**:
   - Write updated v2 `DurableRecoveryRecord` to `<target_root>/.orcsync_internal/recovery/<archive_entry_id>.json` via atomic temp-write + `fsync` + `rename` + `fsync(recovery_dir)`.
   - In a single SQLite transaction (`WAL` + `FULL` synchronous):
     - Update `archive_entries`: `storage_root = target_root`, `routed_relative_path = resolved_target_rel_path`, `policy_seq = job.target_policy_seq`, `recovery_record_ref = new_ref`, `migrated_at = now`.
     - Update `migration_items`: `state = 'ledger_updated'`, `resolved_target_rel_path`.
     - Update `migration_jobs`: increment `moved_count`, `bytes_migrated`, `updated_at`.
5. **Cleanup old source & old sidecar (ONLY after Step 4 commits)**:
   - If `keep_source_copy == 0` and `(source_root, source_rel_path) != (target_root, resolved_target_rel_path)`:
     - Re-verify `source_full_path` has not been replaced externally (same `len` and on Unix same `(dev, ino)` captured in Step 1) before `unlink(source_full_path)` + `fsync(source_parent_dir)`.
   - If `source_root != target_root`: remove `<source_root>/.orcsync_internal/recovery/<archive_entry_id>.json` (best-effort `NotFound` ignored).
   - Transition item `ledger_updated → completed`.

#### 3.5 Crash Recovery Guarantees

| Crash Point | On-Disk State | Restart Recovery Behavior |
| --- | --- | --- |
| During `copying` | Partial `.part` in target staging; `src` intact; ledger points to `src` | Remove partial `.part`, retry item cleanly from `planned`. |
| At `verified_at_target` (before SQLite commit) | Verified file exists at both `src` and `dst`; ledger points to `src` | Step 2 sees verified bytes already at `dst`, writes sidecar, commits SQLite ledger, then runs Step 5 cleanup. |
| At `ledger_updated` (after SQLite commit, before `unlink(src)`) | Verified file exists at `dst` and old copy at `src`; ledger points to `dst` | Resume directly into Step 5: remove old `src` (if `keep_source_copy == 0`) & old sidecar, mark `completed`. |
| After `completed` | Only `dst` + new sidecar exist; ledger points to `dst` | Item skipped immediately. |

#### 3.6 Safe Empty-Directory Cleanup Policy

After all movable items in a job finish, collect the unique parent directories of all unlinked `source_rel_path`s (sorted deepest-first) and prune strictly empty generated subdirectories:

1. **Strict boundary**: Only prune directories strictly *descendant* of `source_root`. **Never** delete `source_root` itself (even if completely empty).
2. **Never follow symlinks**: Check `symlink_metadata`; stop ascending immediately if any component is a symlink.
3. **Atomic non-recursive `rmdir`**: Call `tokio::fs::remove_dir(dir)` (never `remove_dir_all`). The OS guarantees `rmdir` succeeds **only** if the directory is 100% empty—any user-created file, hidden file (`.nomedia`, `.DS_Store`), or non-empty child stops upward traversal cleanly.
4. **Reserved internal directory**: Never prune `.orcsync_internal` unless no `archive_entries` and no active `contract_local_bindings` reference `source_root` and both `staging/` and `recovery/` are empty.
5. **Best-effort**: `ENOTEMPTY`, `EACCES`, and `ENOENT` are logged at debug level and never fail the migration job.

#### 3.7 Cross-Platform Parity: Linux POSIX vs. Android SAF

Current platform status in the codebase:
- **Linux / macOS / Windows**: All destination roots use `LocalFilesystemTargetAdapter` (POSIX paths).
- **Android (current)**: Target storage in `ffi.rs` uses `LocalFilesystemTargetAdapter` inside app-private POSIX storage (`<app_files>/orcsync/archive`), while `SafBridgeServer.kt` / `saf_bridge.rs` currently implement **read-only source endpoints** (`GET /check`, `/list`, `/stat`, `/read`).

Architectural design for clean cross-platform parity:
1. **Extend `TargetAdapter` with explicit migration capability flags & operations**:
   - Add `TargetMigrationCapabilities { supports_same_fs_hardlink_move: bool, supports_atomic_noreplace_rename: bool, supports_empty_dir_prune: bool }` to `TargetCapabilities`.
   - Add default-implemented/trait methods: `stat_published`, `verify_published`, `hardlink_or_move_within_root`, `copy_into_staging_from_reader`, `remove_verified_published`, `remove_recovery_record`, `prune_empty_parents`.
2. **Immediate coverage (Phases 1–2)**: `LocalFilesystemTargetAdapter` implements full POSIX migration on **Linux, macOS, Windows, and Android app-private storage**.
3. **Phased Android SAF target support (future `AndroidSafTargetAdapter`)**:
   - Android's `DocumentsContract` imposes OS-level constraints: no POSIX `hard_link`, no atomic `RENAME_NOREPLACE` (some providers auto-rename duplicates like `IMG (1).jpg`), `DocumentsContract.moveDocument()` requires `FLAG_SUPPORTS_MOVE` within the *same* document provider authority, and directory fsync is unavailable.
   - When SAF target roots are introduced, `SafBridgeServer.kt` will add write/move endpoints (`POST /mkdir`, `POST /stage_write`, `POST /move_doc`, `DELETE /doc`, `GET /capabilities`) and `AndroidSafTargetAdapter` will advertise `supports_same_fs_hardlink_move = false`, automatically executing the verified `copy -> read-back BLAKE3 verify -> ledger commit -> delete source` path (using `DocumentsContract.moveDocument` only when same-tree and `FLAG_SUPPORTS_MOVE` is advertised). Unsupported guarantees will be surfaced explicitly per `spec/core.md` §6 rather than silently emulated.

---

### D4. User Experience (Flutter App)

All UI copy strictly follows [ADR-0001 D1](./0001-design-evolution-v2.md) (**never** uses `"Archive"`; uses `"Saved files"`, `"Received"`, `"Destination folder"`, `"Sync"`).

1. **Immediate Transition on Destination / Rule Save**:
   - When the user changes a receiving sync's destination folder (`Change`) or organization rules (`Edit Rules`) in `ContractDetailScreen`:
     - `UpdateContractLocalPolicy` / `UpdateContractTargetRoot` runs validation synchronously (or returns an initial `MigrationStatusSummary` immediately) and launches background migration if any files are out-of-sync.
     - If `total_entries == 0` or already `in_sync`: snackbar confirms `"Updated destination & organization rules for future files"`.
     - If `out_of_sync`: snackbar / non-blocking banner shows `"Folder is out of sync — moving saved files to the new location…"`.
2. **Non-Blocking Progress & Status Surfaces**:
   - **`Sync` Tab (`SyncScreen`)**:
     - Top attention/status banner whenever any receiving sync is `validating`, `out_of_sync`, `migrating`, or `completed_with_missing`:
       - Migrating: `"Moving saved files for '<Sync Name>' • 42 / 120 moved"` with determinate progress bar (polled every ~500 ms via `GetMigrationStatus` while active, matching existing `activeTransfersByContractKey` cadence—zero background battery drain when idle).
       - Completed with missing files: `"Couldn't find all files for '<Sync Name>' — 118 moved, 2 not found locally"` with **`Review`** CTA (opens Sync Detail) or **`Request Refresh`** (if eligible under D5).
     - Sync Card summary line reflects active migration (`"Moving files… 42 / 120"`) or warning pill (`"2 files missing"`).
   - **`Sync Detail` (`ContractDetailScreen`)**:
     - New **Destination & Files Status** section (receiver side) displaying:
       - Status pill: `In Sync`, `Out of Sync`, `Moving Files`, `Some Files Missing`, or `Refreshing`.
       - Breakdown counters when relevant: `Already in place`, `Moved`, `Renamed to avoid overwrite` (conflicts), `Not found locally` (missing), `Skipped (missing date)` (unroutable).
       - Controls: **`Check & Reorganize`** (manual validation), **`Cancel Move`** (while migrating), and **`Request Refresh from <Peer>`** (Phase 4, strictly gated per D5).
   - **`Files → Received` Tab (`FilesScreen`)**:
     - Each `ReceivedDestinationSummaryModel` card surfaces a compact status badge/progress strip when migrating (`"Moving 42 / 120…"`) or missing files (`"2 files not found locally"`), tapping through to Sync Detail.
3. **Hardening Approval / Edit State Retention** (addressing the settings-drop bug noted in [2026-11-29.md](../prompts/2026-11-29.md)):
   - In `ApproveContractScreen`, explicitly distinguish user-picked destination folders (`_destinationManuallyPicked = true`) so tapping an Organization Preset card with a `defaultDestinationRoot` never silently overwrites a folder the user already picked, and preserve explicit template/fallback/timezone edits cleanly across `PresetEditorScreen` round-trips.

---

### D5. Optional Sender Refresh Flow *(Separate Decision & Phase)*

When local migration finishes with `missing_count > 0` (for example, the user accidentally deleted files or moved them outside Orcsync's known directories), the receiver may optionally ask the sender device to **Refresh** (re-transfer) the missing files.

#### 5.1 Strict Gating on `"Existing & new files"` (`SelectionStartMode::IncludeExisting`)

**Rule**: Refresh is **ONLY permitted** when the sync mapping was created with `SelectionStartMode::IncludeExisting` (**"Existing & new files"**). It MUST be **disabled/hidden** for `SelectionStartMode::FromActivation` (**"New files only"**).

**Rationale**:
- A `"New files only"` sync represents explicit sender consent limited strictly to files observed *after* contract activation; backfilling or re-pulling historical files contradicts that consent boundary and user mental model.
- Enforcing this at **all three layers** eliminates both UX confusion and protocol abuse:
  1. **UI layer (`orcsync-app`)**: The `Request Refresh` button is omitted/hidden for `from_activation` syncs; if files are missing locally on a `from_activation` sync, Sync Detail shows an informational note: *"Refresh isn't available for 'New files only' syncs."*
  2. **Receiver core (`management.rs`)**: `RequestContractRefresh` validates that the contract is `Active` and every targeted mapping has `selection_start_mode == SelectionStartMode::IncludeExisting`, rejecting otherwise with `ErrorCode::UnsupportedCapability`.
  3. **Sender core (`transfer.rs` / `PeerTargetServer`)**: The sender **authoritatively** verifies on every `PeerRequest::RequestContractRefresh`:
     - Authenticated mTLS peer == `contract.target_device_id`.
     - Contract is `Active` with matching `(contract_id, revision, document_digest)`.
     - Every requested mapping has `selection_start_mode == SelectionStartMode::IncludeExisting` (else rejects with `ErrorCode::UnsupportedCapability` / `ErrorCode::ContractMismatch`).
     - Every requested original `delivery_id` exists in the sender's own `deliveries` ledger for that exact `(contract_id, revision, mapping_id)`—the receiver can **never** supply arbitrary paths or probe files the sender did not already commit to this contract.

#### 5.2 Protocol Design (Preserving Source-Initiated Transfers & Idempotency)

Why Refresh cannot simply re-send old `delivery_id`s:
- `ArchiveManager::admit_delivery_offer` enforces `delivery_id` uniqueness against `archive_entries` and immediately returns `ManifestAdmissionOutcome::AlreadyCommitted` for any previously committed `delivery_id`.
- Deleting the old `archive_entries` row before replacement bytes arrive would destroy provenance if the refresh fails or the file is also gone on the sender.

**Chosen Wire Protocol**:

1. **New `PeerRequest` / `PeerResponse` frames (`protocol.rs`)**:
   ```rust
   // New PeerRequest variant
   RequestContractRefresh {
       refresh_request_id: RefreshRequestId,
       contract_id: ContractId,
       contract_revision: u64,
       contract_digest: ContentDigest,
       /// Bounded list of previously committed deliveries missing on the target.
       missing_items: Vec<RefreshItemDescriptor>,
   }

   pub struct RefreshItemDescriptor {
       pub original_delivery_id: DeliveryId,
       pub mapping_id: MappingId,
       pub archive_entry_id: ArchiveEntryId,
       pub expected_content_digest: ContentDigest,
       pub expected_byte_len: u64,
   }

   // New PeerResponse variant
   RefreshPlanReport {
       refresh_request_id: RefreshRequestId,
       contract_id: ContractId,
       available_count: u64,
       unavailable_on_sender_count: u64,
       modified_on_sender_count: u64,
       items: Vec<RefreshItemPlanStatus>, // available | missing_on_sender | modified_on_sender | rejected
   }
   ```
2. **Extend `DeliveryManifestOffer` (backward-compatible optional fields)**:
   ```rust
   #[serde(default, skip_serializing_if = "Option::is_none")]
   pub refresh_request_id: Option<RefreshRequestId>,
   #[serde(default, skip_serializing_if = "Option::is_none")]
   pub replaces_archive_entry_id: Option<ArchiveEntryId>,
   ```
3. **End-to-End Flow**:
   - **Step 1 (Receiver initiates)**: Receiver persists a durable `contract_refresh_requests` + `contract_refresh_items` record (`status = 'requested'`) containing only the `missing` items from the latest completed migration/validation job, and sends `PeerRequest::RequestContractRefresh` to the sender over mTLS.
   - **Step 2 (Sender validates & plans)**:
     - Sender validates mTLS identity, active contract digest, `IncludeExisting` mode, and ownership of every `original_delivery_id`.
     - For each requested item, sender checks its local spool object or current source file via `SourceAdapter`:
       - **Exact match (`len` + `BLAKE3 == expected_content_digest`)** → `available` (sender creates/reuses a deterministic refresh delivery row keyed by `(refresh_request_id, original_delivery_id)` with a fresh `DeliveryId`).
       - **File at path was modified (different digest)** → `modified_on_sender` (never silently substitute different bytes for an immutable old entry; regular sync handles new versions).
       - **File deleted or source folder unavailable/permission denied** → `missing_on_sender`.
     - Sender replies immediately with `PeerResponse::RefreshPlanReport` and kicks off a standard **source-initiated** ingestion session (`BeginIngestionSession` → `OfferManifests` with `refresh_request_id` + `replaces_archive_entry_id` → `StreamDelivery` → `DeliveryCommitted`) reusing existing chunk streaming, resumable staging, and `ActiveTransferTracker` live progress.
   - **Step 3 (Receiver admits & commits refresh delivery)**:
     - On `OfferManifests` with `refresh_request_id`: receiver verifies that `refresh_request_id` is an active locally authorized refresh request for `(contract_id, mapping_id, replaces_archive_entry_id)`. (An unsolicited sender cannot force replacement of existing files.)
     - If the file reappeared at target in the meantime (verified `len` + `BLAKE3`), receiver returns `AlreadyCommitted` idempotently.
     - Otherwise, receiver stages, streams, verifies BLAKE3, publishes under the **current** active `(destination_root, routing_rule)`, writes v2 recovery sidecar, and updates the existing `archive_entries` row (`storage_root`, `routed_relative_path`, `policy_seq`, `recovery_record_ref`, `refreshed_at`) in a single transaction—preserving exact `total_files` counts with zero duplicate logical entries.
     - Marks `contract_refresh_items.state = 'refreshed'` and clears the corresponding missing count on the sync.
   - **Step 4 (Offline / Android sender pickup via `ReconcileContracts`)**:
     - If the sender is temporarily unreachable when the receiver clicks **Request Refresh** (common when the sender is a sleeping Android phone), the receiver keeps the `contract_refresh_requests` row in `queued_for_peer`.
     - Add an optional `#[serde(default)] pending_refresh_requests: Vec<PendingRefreshNotice>` field to `PeerResponse::ReconcileContractsResult`. When the Android sender reconnects to Wi-Fi and reconciles contracts, it sees the queued refresh request, fetches/executes it via the exact same sender-validated flow, and pushes the missing files back without requiring inbound reachability to Android.
   - **Idempotency & Partial Completion**:
     - Retrying an interrupted refresh reuses the same `refresh_request_id` and deterministic refresh `DeliveryId`s; already-refreshed items return `AlreadyCommitted`, in-flight items resume from staged byte offsets, and items deleted on the sender are clearly summarized to the user (`"Refreshed 8 of 10 missing files • 2 are no longer on Pixel 8"`).

---

### D6. Wire & Schema Compatibility

1. **Migration-in-progress error over peer mTLS**:
   - `domain::ErrorCode` currently does not use `#[serde(other)]`; introducing a brand-new `ErrorCode` enum variant on the wire could fail deserialization on an older un-upgraded peer.
   - Therefore, when `PeerTargetServer` rejects an incoming transfer session because a local migration is running for that contract, it returns **`ErrorCode::UnavailableSource`** (which already has `ErrorDisposition::Retryable`) with a structured human message `"Target destination migration in progress; retry shortly"`. Internally in management responses, `MigrationStatus` uses dedicated typed states.
2. **Forward-compatible `DeliveryManifestOffer` & `ReconcileContractsResult`**:
   - All newly added wire fields (`refresh_request_id`, `replaces_archive_entry_id`, `pending_refresh_requests`) use `#[serde(default, skip_serializing_if = "Option::is_none")]` / `#[serde(default)]`, preserving wire compatibility for non-refresh traffic.
3. **Database Migrations**:
   - Migration 7: Policy history, `archive_entries` provenance columns + backfill, `migration_jobs`, `migration_items`.
   - Migration 8 (Phase 4): `contract_refresh_requests`, `contract_refresh_items`, and optional `refresh_request_id` column on `deliveries`.

---

## 4. Security & Invariants Check

| Invariant (`core.md` §3 / §13 / §14) | How ADR-0002 Preserves It |
| --- | --- |
| **Source deletion never deletes saved copies** | Local migration only moves files verified locally; Refresh only *restores* missing receiver copies and never deletes files on either side. |
| **No unauthorized pull / no remote filesystem browsing** | Refresh never sends source paths to read; sender only re-transfers `delivery_id`s it already voluntarily committed under an active `IncludeExisting` contract, and initiates the transfer session itself. |
| **Non-destructive storage (never overwrite unrelated files)** | Same-FS moves use `hard_link` (atomic `EEXIST`) / `renameat2(RENAME_NOREPLACE)`; occupied targets with different content automatically use deterministic collision-safe sibling names (`__<digest8>` / `__<digest8>__<entry_id>`). |
| **Crash consistency & catalog recoverability** | Durable per-item state machine (`planned → copying → verified_at_target → ledger_updated → completed`), v2 sidecar written before SQLite commit, source unlinked only *after* SQLite commit. |
| **Receiver storage privacy (ADR-0001 D4)** | Policy history, local destination paths, and migration job details remain strictly receiver-local; Refresh transmits only opaque `delivery_id` / `archive_entry_id` / `content_digest` values—zero receiver paths. |
| **Revocation & concurrency safety** | Per-contract `MigrationCoordinator` gate serializes migration against incoming ingestion and revocation without blocking unrelated syncs. |

---

## 5. Tradeoffs & Open Questions

1. **Auto-start migration on save vs. explicit confirmation prompt**:
   - *Decision*: Auto-start local migration immediately upon saving changed destination/organization rules (non-blocking, with inline **Cancel** button), matching the UX described in [2026-11-29.md](../prompts/2026-11-29.md) (*"When validation doesn't pass, we must show a message to user: folder is out-of-sync, migration in progress"*).
   - *Tradeoff*: For very large syncs (e.g., 50 GB moving across two different drives), automatic start begins copying immediately. Mitigated by real OS free-space pre-flight check, non-blocking background execution, live progress bar, and one-tap **Cancel** (which safely leaves completed items committed and remaining items resumable).
2. **Collision handling during migration (auto-suffix vs. pause for manual conflict resolution)**:
   - *Decision*: Automatically apply Orcsync's existing deterministic collision-safe naming (`__<digest8>`) so migrations complete cleanly without blocking on manual conflict dialogs, while explicitly reporting `conflict_count` ("Renamed N files to avoid overwriting existing files") in Sync Detail.
   - *Open question*: Should power users later have a toggle to skip conflicting files instead of auto-suffixing? Deferred; auto-suffixing matches existing ingestion semantics (`archive.rs`).
3. **Refresh behavior when source file was modified after original sync**:
   - *Decision*: Report `modified_on_sender` and do **not** overwrite the original immutable entry with different bytes; normal incremental sync captures and delivers the newer version.
4. **Android SAF as a receiving destination**:
   - *Decision*: Target storage on Android currently uses app-private POSIX storage (supported in Phase 1–2). Extending `SafBridgeServer.kt` for user-chosen SAF destination trees is specified as an explicit capability boundary so it can be implemented cleanly if/when Android becomes a general-purpose user-folder receiver.
5. **History retention / pruning**:
   - *Open question*: Should very old `contract_storage_policy_history` rows with zero remaining entries ever be compacted? Keeping all rows is tiny (a few hundred bytes per reconfiguration) and maximizes recoverability; compaction is unnecessary for v2 and can be reconsidered only if needed.

---

## 6. Migration & Compatibility Notes

1. **SQLite Upgrades**:
   - Existing installations upgrade seamlessly from Schema v6 → v7 (and v7 → v8 in Phase 4) via `PersistenceStore::open` migrations inside serialized transactions.
   - Backfill populates `contract_storage_policy_history` and `archive_entries.storage_root` automatically so pre-existing receiving syncs can immediately migrate when reconfigured.
2. **Recovery Sidecars**:
   - Existing v1 JSON sidecars in `.orcsync_internal/recovery/` remain readable; migrated or newly committed entries write v2 JSON sidecars including `storage_root` and `migrated_at`.
3. **No Breaking Peer Changes for Phases 1–3**:
   - Phases 1–3 (local policy history, validation, local migration engine, and Flutter migration UX) are **100% receiver-local** and interoperate immediately with existing senders.
   - Phase 4 (Optional Refresh) adds backward-compatible peer protocol messages; if an older sender does not recognize `RequestContractRefresh`, it returns an error cleanly and the receiver surfaces `"Update <Peer> to use Refresh"`.
