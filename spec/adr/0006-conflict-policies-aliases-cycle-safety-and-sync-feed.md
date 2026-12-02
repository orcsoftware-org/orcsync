# ADR-0006: Version Collision Policies, Missing-File Acknowledgement, Custom Peer Aliases, Sync-Cycle Prevention & Persistent Sync Feed

- **Status**: Implemented (Phases 1–4)
- **Date**: 2026-12-01
- **Related Specifications**: [core.md](../core.md), [app.md](../app.md), [ADR-0001](./0001-design-evolution-v2.md), [ADR-0002](./0002-destination-migration-and-refresh.md), [ADR-0003](./0003-android-receiver-storage-and-default-destination.md), [ADR-0004](./0004-management-contract-codegen-and-verification.md), [ADR-0007](./0007-tactile-v3-design-system-and-spatial-ia.md)
- **Implementation Plan**: [0006-conflict-policies-aliases-cycle-safety-and-sync-feed-plan.md](../plans/0006-conflict-policies-aliases-cycle-safety-and-sync-feed-plan.md)
- **Originating Design Notes**: [2026-12-01.md](../prompts/2026-12-01.md)

---

## 1. Context

Real-world Linux ↔ Android field testing ([2026-12-01.md](../prompts/2026-12-01.md)) and design work on the upcoming Tactile v3 Sync Feed ([ADR-0007](./0007-tactile-v3-design-system-and-spatial-ia.md)) uncovered five tightly connected core usability and data-model gaps in `orcsync-core`:

1. **Cryptic hash suffixes on updated files**: When a file is edited on the sender and re-synced to the receiver, `routing::allocate_collision_safe_path` appends `__<digest8>` (e.g., `IMG_20261201_140030__d3b3c4ff.jpg`). Users cannot tell which file is newer, filenames do not sort chronologically in file managers, and receivers have no way to choose between overwriting the previous version, keeping timestamped copies, or archiving the prior version while keeping the latest copy at the clean filename.
2. **Unresolvable stuck errors after local deletion of a received file**: If a user deletes a received file locally (intentionally or accidentally) and runs validation/reorganization, `migration_jobs.missing_count > 0` keeps the `Missing Files` badge and warning banner permanently stuck. For `FromActivation` ("New files only") syncs, Sender Refresh is intentionally unavailable (ADR-0002 D5.1)—and even for `IncludeExisting` syncs, a user who intentionally deleted a file needs a way to acknowledge it and clear the warning permanently rather than being forced to re-download it.
3. **No custom local aliases for trusted devices**: Peers currently display only their self-reported `trusted_peers.display_name`. Users cannot assign personal names (e.g., `"Alex's Phone"` instead of `"SM-S928B"`), and routing templates using `{peer_name}` cannot reflect a user-chosen alias without risk of being overwritten on future reconnects.
4. **No protection against cyclic sync loops**: `orcsync-core` currently performs no folder-overlap or provenance-loop validation. If a receiver saves files from Alice into `Sync/Incoming` and then shares `Sync/Incoming` (or a parent/subdirectory of it) back to Alice, every received file is scanned and sent right back. Combined with timestamped collision policies (`add_timestamp` / `rename_and_replace`), a two-way overlap—or an indirect multi-hop cycle `Alice → Bob → Charlie → Alice`—can trigger an infinite, disk-filling version storm.
5. **No persistent, cursor-paginated Sync Feed model**: Today's `audit_events` table logs coarse control-plane transitions (pairing, contract state changes, migration start/end) but does not persist coalesced transfer batch summaries (e.g., *"Received 19 files · 612 MB"*) or stateful, dismissible/resolvable actionable items (proposals, transfer failures, missing-file notices). The v3 chat-aligned Sync Feed ([ADR-0007](./0007-tactile-v3-design-system-and-spatial-ia.md)) requires a durable, paginated core read/write model rather than fragile client-side log scraping.

### Relationship to Core Invariants (`spec/core.md`)

This ADR **carefully amends** `spec/core.md` §9 and §14 while preserving Orcsync's fundamental safety guarantees:

- **Unchanged (inviolable)**:
  - Source deletions or disappearances **never** delete saved files on any receiver.
  - Orcsync **never** overwrites or renames an *unrelated* user file (any file not tracked in `archive_entries` for the same contract with a verified matching `BLAKE3` digest).
  - Retries never create duplicate logical entries, and acknowledgements are sent only after durable commit.
- **Amended (receiver-authorized versioning)**:
  - A receiver MAY explicitly configure a per-contract local `CollisionPolicy` (`replace`, `add_timestamp`, or `rename_and_replace`) allowing Orcsync to replace or archive **its own previously committed version** of a file from that same contract when an updated version arrives.

---

## 2. Decision Summary

| # | Area | Decision | Scope |
| --- | --- | --- | --- |
| **D1** | Receiver-local file collision & version update policies | Add receiver-private `CollisionPolicy` (`add_timestamp`, `rename_and_replace`, `replace`) to `contract_local_routing_policies`. Use sortable `_YYYYMMDDHHMMSS` suffixes instead of cryptic `__<digest8>`. Permit `replace` and `rename_and_replace` **only** against verified same-contract `archive_entries` (falling back safely to `add_timestamp` for unrelated files). Track `entry_state` (`active` / `superseded` / `missing_acknowledged`) and extend POSIX + Android SAF target adapters for crash-safe replace/rename. | `orcsync-core` (`domain.rs`, `routing.rs`, `archive.rs`, `platform/`, `persistence/`), `orcsync-app` (`SafBridgeServer.kt`) |
| **D2** | Core-backed missing-file acknowledgement | Add `AcknowledgeMissingEntries` management command to mark missing `archive_entries` as `missing_acknowledged` and corresponding `migration_items` as `acknowledged`, clearing `Missing Files` status permanently without deleting the `delivery_id` dedup record or triggering re-uploads. | `orcsync-core` (`migration/`, `persistence/`, `management/`) |
| **D3** | Custom local peer aliases & `{peer_name}` routing | Add nullable `local_alias TEXT` to `trusted_peers` (preserving peer-reported `display_name`). Compute `effective_display_name = local_alias ?? display_name`. Add `SetPeerAlias` command; resolve `{peer_name}` from `effective_display_name` and return affected `{peer_name}` contracts so users can optionally run ADR-0002 migration to reorganize existing files. | `orcsync-core` (`persistence/`, `archive.rs`, `migration/`, `management/`) |
| **D4** | Two-layer sync-cycle prevention (Setup Guard + Runtime Provenance) | **Layer 1**: Hard-block creating/approving/migrating contracts whose source root overlaps (equal, ancestor, or descendant) a receiving destination root for the **same peer** (supporting both POSIX canonical paths and Android SAF tree URIs), while explicitly **allowing** cross-peer fan-out/relay (`A → B → C`). **Layer 2**: Track `provenance_hops` on `archive_entries` and `DeliveryManifestOffer` so delivery planning silently suppresses echoing received files back to any peer in their provenance chain (catching symlinks, bind mounts, SAF aliases, and `A → B → C → A` multi-hop loops without breaking intentional copies from unrelated folders). | `orcsync-core` (`contracts.rs`, `management/`, `transfer/planner.rs`, `archive.rs`, `protocol.rs`, `persistence/`) |
| **D5** | Persistent, cursor-paginated Sync Feed backend | Add `sync_feed_events` table (Migration v10) storing direction-tagged (`incoming` / `outgoing` / `system`), batch-coalesced timeline events and stateful actionable items (`open` → `resolved` / `dismissed`). Expose cursor-paginated `QuerySyncFeed` and `DismissFeedEvent` commands via ADR-0004 codegen, with bounded retention that never prunes unresolved actionable items. | `orcsync-core` (`persistence/`, `management/`, `transfer/`, `archive.rs`, `contracts.rs`, `migration/`) |
| **D6** | Schema Migration v10 & wire compatibility | Deliver all SQLite changes in append-only Migration v10 (`0010_collision_aliases_provenance_and_feed`). Keep all new `DeliveryManifestOffer` and `DurableRecoveryRecord` fields `#[serde(default)]` for backward compatibility with older peers and v1/v2 sidecars, and regenerate Dart DTOs/client via ADR-0004 codegen. | `orcsync-core`, `orcsync-app` (codegen) |

---

## 3. Detailed Decisions

### D1. File Collision & Version Update Policies

#### 1.1 Policy Enum & Defaults

Add a new receiver-local enum `CollisionPolicy` stored on `contract_local_routing_policies` (not in the signed bilateral `ContractDocument`, preserving ADR-0001 D4 receiver privacy):

| Wire Value | User-Facing Label | Behavior When Incoming File Maps to an Occupied Path (Different Content) |
| --- | --- | --- |
| `add_timestamp` *(default)* | **Keep both (timestamp new)** | Leave the existing file untouched; save the incoming file as `<stem>_YYYYMMDDHHMMSS.<ext>`. |
| `rename_and_replace` | **Keep latest at original name** | Rename the existing tracked file to `<stem>_YYYYMMDDHHMMSS.<ext>` (using the previous version's timestamp), then publish the incoming file at the clean canonical path `<stem>.<ext>`. |
| `replace` | **Replace existing file** | Replace the existing tracked file in place with the incoming version (opt-in; clearly labeled as overwriting prior synced copies). |

- **Existing contracts** upgraded via Migration v10 default to `add_timestamp` (non-destructive, zero surprise overwrites, immediately replacing cryptic `__<digest8>` suffixes with human-readable sortable timestamps).
- Receivers select the policy during **Approve Sync** and may change it later via **Edit Destination & Rules** (`UpdateContractLocalPolicy`). Changing `CollisionPolicy` affects future incoming deliveries and does not trigger retroactive deletion of older files.

#### 1.2 Timestamp Suffix Formatting & Determinism

- **Format**: `_YYYYMMDDHHMMSS` inserted before the extension (e.g., `IMG_20261201_140030.jpg` → `IMG_20261201_140030_20261201140512.jpg`; extensionless `Makefile` → `Makefile_20261201140512`).
- **Sorting guarantee**: Because `_` + 14-digit ISO-ordered timestamp sorts lexicographically after `<stem>` and in strict chronological order, all versions of a file appear consecutively in file managers.
- **Timezone**: Evaluated in the contract's `RoutingRule.calendar_timezone` (defaulting to UTC when unset or invalid), matching existing date placeholders (`{yyyy}`, `{mm}`, `{dd}`).
- **Timestamp source**:
  - For `add_timestamp`: uses the incoming file's resolved routing timestamp (`RoutingDecision` timestamp) if available, otherwise receipt UTC time (`Utc::now()`).
  - For `rename_and_replace`: uses the **existing** file's `committed_at` (or extracted routing timestamp if present) when naming the archived older copy, so the older copy carries an earlier timestamp than subsequent versions.
- **Same-second tie-breaker**: If `<stem>_YYYYMMDDHHMMSS.<ext>` is also occupied by different content, append an incrementing counter `_2`, `_3`, … up to `_99`; only if all 99 collide, fall back to `__<digest8>` (`__<digest8>__<entry_id>`).
- **Idempotency preserved**: If the occupied path already holds identical bytes (`content_digest` matches), all three policies succeed idempotently without writing or renaming.

#### 1.3 Safety Boundary: Protecting Unrelated User Files

To prevent accidental data loss when a user points a sync at a populated folder (e.g., `~/Pictures`):

- `replace` and `rename_and_replace` are **strictly scoped** to paths occupied by an `entry_state = 'active'` row in `archive_entries` belonging to the **same `contract_id`** AND whose on-disk file passes a pre-operation `BLAKE3` digest check against that `archive_entries.content_digest` (ensuring the user did not externally edit the file in place on the receiver).
- If the colliding file on disk is:
  - **Untracked** (never written by Orcsync), or
  - **Owned by a different contract**, or
  - **Modified locally on disk** (on-disk digest ≠ recorded `archive_entries.content_digest`),
  then `orcsync-core` **MUST NOT** overwrite or rename it. Instead, it automatically falls back to `add_timestamp`, preserves the user's file intact, and records a non-fatal notice in the Sync Feed / log.

#### 1.4 Crash-Safe Publication & Ledger State Transitions

Extend `archive_entries` with:
- `entry_state TEXT NOT NULL DEFAULT 'active'` (`active` | `superseded` | `missing_acknowledged`)
- `superseded_by_entry_id TEXT` (nullable reference to the newer `archive_entry_id`)

Publication order guarantees no window where committed bytes are lost or acknowledgements are sent prematurely:

1. **`add_timestamp`**: Identical crash-safe flow to today's non-overwriting publish (`verify_staging` → `write_recovery_record` → `publish_staged` → SQLite commit), using the timestamped path.
2. **`replace`**:
   - Verify target path is owned by active same-contract entry `E_old` and on-disk digest matches `E_old.content_digest`.
   - Stage & BLAKE3-verify incoming file `E_new`.
   - Write recovery record for `E_new` (schema v3, including optional `supersedes_archive_entry_id`).
   - Execute `TargetAdapter::publish_staged_replace(...)`:
     - **POSIX**: write/fsync staged file in target filesystem → atomic `rename(staged, dst)` + `fsync(parent_dir)`.
     - **Android SAF**: stream staged bytes into a sibling temp file `.orcsync_tmp_<id>` → verify written size → `deleteDocument(old)` → `renameDocument(tmp, final_name)`. If the SAF provider reports `supports_rename == false`, safely fall back to `add_timestamp` rather than risking a non-atomic delete without rename.
   - In a single SQLite transaction: mark `E_old.entry_state = 'superseded'`, `E_old.superseded_by_entry_id = E_new.id`, and insert `E_new` (`entry_state = 'active'`).
   - Keep `E_old`'s row (and its `delivery_id`) in `archive_entries` so late retries for `E_old` remain idempotent and never re-overwrite `E_new`.
3. **`rename_and_replace`**:
   - Verify target path is owned by active same-contract entry `E_old` and on-disk digest matches `E_old.content_digest`.
   - Stage & BLAKE3-verify incoming file `E_new`.
   - Allocate collision-free timestamped path `P_archived` for `E_old`.
   - Move `E_old` from `P_canonical` → `P_archived` via non-overwriting `TargetAdapter::rename_published_noreplace(...)`:
     - **POSIX**: `hard_link(P_canonical, P_archived)` (or `renameat2(RENAME_NOREPLACE)`) + `fsync(parent_dir)`.
     - **Android SAF**: `DocumentsContract.renameDocument` (same directory). If `supports_rename == false`, fall back cleanly to `add_timestamp` (publish `E_new` at timestamped path; do not delete `E_old`).
   - Update `E_old`'s durable recovery sidecar with `routed_relative_path = P_archived` and write `E_new`'s sidecar with `routed_relative_path = P_canonical`.
   - Publish `E_new` at `P_canonical` (atomically replacing the hardlink at `P_canonical` on POSIX, or moving staged `E_new` into the vacated `P_canonical` on SAF).
   - In a single SQLite transaction: update `E_old.routed_relative_path = P_archived` (remaining `entry_state = 'active'` so ADR-0002 migration tracks both versions!) and insert `E_new` at `P_canonical`.
   - **Crash recovery**: If a crash occurs after moving `E_old` to `P_archived` but before committing `E_new`, `E_old`'s bytes are durably preserved at `P_archived` and the sender will retry `E_new` because no `CommitAcknowledgement` was sent.

---

### D2. Core-Backed Missing-File Acknowledgement

#### 2.1 Root Cause

Under ADR-0002, `MigrationEngine` validates every `archive_entries` row for a contract. If a user deletes a received file externally, `migration_items.state = 'missing'` and `migration_jobs.missing_count > 0`. The UI displays `MigrationAttentionBanner` and `Missing Files` indefinitely because:
- `FromActivation` contracts forbid Sender Refresh (ADR-0002 D5.1), and
- Even on `IncludeExisting` contracts, a user who intentionally deleted a file does not want to re-download it.

#### 2.2 Schema & Management Command

1. Add `missing_acknowledged_at TEXT` to `archive_entries` (using `entry_state = 'missing_acknowledged'`).
2. Add `acknowledged_count INTEGER NOT NULL DEFAULT 0` to `migration_jobs` and support `MigrationItemState::Acknowledged` in `migration_items`.
3. Expose new Management IPC command:
   ```rust
   ManagementRequest::AcknowledgeMissingEntries {
       contract_id: ContractId,
       /// If None or empty, acknowledges all currently missing entries in the latest migration job for this contract.
       archive_entry_ids: Option<Vec<ArchiveEntryId>>,
   }
   ```
   Returning `ManagementResponse::MigrationStatus { summary: ContractMigrationStatusSummary }`.

#### 2.3 Exact Semantics

- Transitions each targeted `archive_entries` row to `entry_state = 'missing_acknowledged'` and sets `missing_acknowledged_at = Utc::now()`.
- Marks corresponding `migration_items` rows as `acknowledged`, decrements `missing_count`, increments `acknowledged_count`, and—if `missing_count == 0` and no unresolved `movable`/`failed` items remain—updates the job's effective `sync_state` to `in_sync`.
- Automatically resolves any open `missing_files_detected` card in `sync_feed_events` for that contract (`action_state = 'resolved'`).
- **Validation exclusion**: Future `validate_contract_destination` and startup migration checks query only `entry_state = 'active'` rows, so acknowledged deletions never re-trigger missing-file errors.
- **Dedup preservation**: Because the `archive_entries` row (and its `delivery_id` / `content_digest`) remains in SQLite, the sender will **never** re-upload a file the user intentionally deleted.
- **Auditability**: Emits an audit event (`missing_entries_acknowledged`) with the count of acknowledged entries.

---

### D3. Custom Local Peer Aliases

#### 3.1 Data Model (`trusted_peers.local_alias`)

Add a nullable column `local_alias TEXT` to `trusted_peers` in Migration v10:

- `display_name`: Continues to store the peer's own self-reported device name (updated during pairing/reconciliation/discovery as today).
- `local_alias`: Strictly local to this device; **never** overwritten by peer discovery, pairing updates, or contract reconciliation, and **never** transmitted to remote peers.
- `effective_display_name`: Derived helper on `TrustedPeerRecord` / `TrustedPeerDto`:
  ```rust
  pub fn effective_display_name(&self) -> &str {
      self.local_alias
          .as_deref()
          .map(str::trim)
          .filter(|s| !s.is_empty())
          .unwrap_or(&self.display_name)
  }
  ```

#### 3.2 Management Command & Validation

```rust
ManagementRequest::SetPeerAlias {
    device_id: DeviceId,
    /// Pass None or empty/whitespace-only string to clear the alias and revert to the peer's display_name.
    alias: Option<String>,
}
```

- **Validation**: Trim leading/trailing whitespace; reject control characters (`\0`, `\n`, `\r`, etc.) and strings exceeding 64 Unicode scalar values (`ErrorCode::ValidationError`).
- **Response**:
  ```rust
  ManagementResponse::PeerAliasUpdated {
      peer: TrustedPeerSummary,
      /// Active/paused receiving contracts from this peer whose routing rule or fallback path references `{peer_name}`.
      affected_contract_ids: Vec<ContractId>,
  }
  ```

#### 3.3 Interaction with `{peer_name}` Routing & ADR-0002 Migration

- `ArchiveManager` and `MigrationEngine` MUST resolve `{peer_name}` using `peer.effective_display_name()` (sanitized through existing `routing.rs` cross-platform filename validation).
- **No silent bulk moves**: Setting an alias MUST NOT automatically relocate gigabytes of previously received files in the background.
- Instead, when `affected_contract_ids` is non-empty:
  1. New incoming files immediately route under the new sanitized `{peer_name}`.
  2. For each affected contract, the UI prompts the user with a clear two-option dialog: **"New files only"** (default, no move) or **"Also move existing saved files"** (invokes existing ADR-0002 `ValidateContractDestination { contract_id, apply_moves: true }` after recording a new `contract_storage_policy_history` snapshot that captures the effective peer name).
  3. Record `effective_peer_name TEXT` on `contract_storage_policy_history` (Migration v10) so ADR-0002 Tier-1 historical path reconstruction can always locate files stored under both the old and new peer names!

---

### D4. Sync-Cycle Prevention (Two-Layer Defense)

To prevent both direct two-node echo loops (`Alice ↔ Bob`) and indirect multi-hop loops (`Alice → Bob → Charlie → Alice`) without breaking legitimate relay backup topologies (`Phone → PC → Home NAS`), `orcsync-core` enforces a **two-layer** defense:

#### 4.1 Layer 1: Setup-Time Same-Peer Overlap Guard

Define a canonical path-overlap checker `roots_overlap(root_a, root_b) -> OverlapKind` (`None` | `Equal` | `Ancestor` | `Descendant`):

- **POSIX paths**: Resolve the deepest existing ancestor via `std::fs::canonicalize` (resolving symlinks) and lexically normalize remaining path components. Compare component prefixes (`a == b`, `a.starts_with(b)`, or `b.starts_with(a)`), respecting case-insensitivity on case-insensitive platforms.
- **Android SAF URIs (`content://...`)**: Parse URI authority and percent-decoded tree/document ID (e.g., `com.android.externalstorage.documents` + `primary:Sync/Incoming` vs `primary:Sync/Incoming/Photos`). When both roots share the same SAF authority and storage volume prefix (`<volume>:` before path segments), apply the exact same equality/ancestor/descendant component check (case-insensitive for Android external storage).
- **Mixed / indeterminate roots** (e.g., POSIX path vs SAF URI, or two opaque third-party document providers): treated as non-overlapping at setup time and covered by Layer 2 at runtime.

**Enforcement rules**:
- **Same peer (`peer_a == peer_b`)**: **Hard-reject** (`ErrorCode::ValidationError`, structured reason `cyclic_same_peer_overlap`) whenever:
  1. `ProposeContract`: the proposed source collection root overlaps any non-terminal (`proposed`, `counter_proposed`, `confirmed`, `active`, `paused`) **receiving** destination root whose `source_device_id == target_device_id` (the same peer).
  2. `TargetApproveContract`: the chosen receiving destination root overlaps any non-terminal **sending** source collection root whose `target_device_id == source_device_id` (the same peer).
  3. `UpdateContractTargetRoot` / `UpdateContractLocalPolicy`: migrating a receiving destination root would cause it to overlap a non-terminal sending source root to the same peer.
  4. `SetDefaultDestinationRoot`: allowed, but returns `overlapping_outbound_contract_ids` so the UI can warn immediately; `TargetApproveContract` still enforces the hard block per peer.
- **Different peers (`Alice → Bob: ~/Photos` and `Bob → Charlie: ~/Photos`)**: **Explicitly allowed.** `ProposeContract` / `TargetApproveContract` MAY return informational `relays_from_peers: Vec<DeviceId>` so the UI can show a subtle note (*"Files received from Alice into this folder will also be shared with Charlie"*).

#### 4.2 Layer 2: Runtime Provenance Loop-Breaker

Path checks alone cannot catch OS bind mounts, different SAF providers pointing to the same storage, or **multi-hop cycles** (`A → B → C → A`, where no single node has a same-peer overlap).

1. **Schema & Wire Extension (Backward Compatible)**:
   - Add `provenance_hops_json TEXT NOT NULL DEFAULT '[]'` to `archive_entries` (JSON array of `DeviceId` strings, capped at 16 hops).
   - Add optional field to `DeliveryManifestOffer`:
     ```rust
     #[serde(default, skip_serializing_if = "Vec::is_empty")]
     pub provenance_hops: Vec<DeviceId>,
     ```
     Older peers that do not send `provenance_hops` deserialize as `vec![]` cleanly.
   - When a receiver commits a delivery from `offer.source_device_id`, it persists `provenance_hops = dedup(offer.provenance_hops + [offer.source_device_id])` (capped at 16) in `archive_entries`.
2. **Delivery Planning Suppression (`transfer/planner.rs`)**:
   - Before planning a delivery for `(contract, target_device_id, captured_version)`:
     - Look up whether the scanned file physically resides at an `active` `archive_entries` location matching **both**:
       1. Same concrete file location (canonical path / SAF tree+relative path matching `archive_entries.storage_root + routed_relative_path`, or matching POSIX `(dev, ino)` if available), **AND**
       2. Exact same `content_digest`.
     - If such an `archive_entries` provenance record `E` exists:
       - If `E.source_device_id == target_device_id` OR `E.provenance_hops.contains(&target_device_id)`:
         - **Suppress** planning the delivery to `target_device_id` (mark as loop-suppressed; do not queue or upload).
         - Emit a deduplicated diagnostic log / optional `loop_suppressed` metric so operators can verify why a file was not bounced back.
       - Otherwise (legitimate relay `A → B → C` where `C ∉ E.provenance_hops`):
         - Plan the delivery normally and attach `E.provenance_hops` (which includes `A` and `E.source_device_id`) to the outbound `DeliveryManifestOffer` so `C` will never bounce the bytes back to `A` or `B`.
3. **Preserving Intentional Re-Sends**:
   - Because suppression is scoped to files residing at an `archive_entries` receive location (not a global ban on `(peer, content_digest)`), if Alice loses her copy of `report.pdf` and Bob intentionally copies `report.pdf` into a separate outbound folder `~/ToAlice/`, the file is NOT at an `archive_entries` receive path and **will send normally** to Alice.

---

### D5. Core-Backed Persistent Sync Feed (`sync_feed_events`)

To power the chat-aligned, lazy-loaded Sync Feed in [ADR-0007](./0007-tactile-v3-design-system-and-spatial-ia.md) cleanly across both desktop (IPC) and Android (FFI), `orcsync-core` becomes the single source of truth for feed history and actionable item resolution.

#### 5.1 SQLite Schema (`sync_feed_events`)

```sql
CREATE TABLE IF NOT EXISTS sync_feed_events (
    seq_no INTEGER PRIMARY KEY AUTOINCREMENT,
    event_id TEXT NOT NULL UNIQUE,
    event_kind TEXT NOT NULL,
    direction TEXT NOT NULL,            -- 'incoming' | 'outgoing' | 'system'
    severity TEXT NOT NULL,             -- 'info' | 'success' | 'warning' | 'error'
    action_state TEXT NOT NULL DEFAULT 'none', -- 'none' | 'open' | 'resolved' | 'dismissed'
    dedup_key TEXT,                     -- optional key for coalescing/updating open items in place
    peer_device_id TEXT,
    contract_id TEXT,
    mapping_label TEXT,
    title TEXT NOT NULL,
    detail TEXT,
    payload_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_sync_feed_cursor
    ON sync_feed_events(seq_no DESC);
CREATE INDEX IF NOT EXISTS idx_sync_feed_action_state
    ON sync_feed_events(action_state, seq_no DESC);
CREATE UNIQUE INDEX IF NOT EXISTS idx_sync_feed_open_dedup
    ON sync_feed_events(dedup_key)
    WHERE dedup_key IS NOT NULL AND action_state = 'open';
```

#### 5.2 Event Taxonomy & Lifecycle

| Category | `event_kind` | Direction | `action_state` Lifecycle | `payload_json` Highlights |
| --- | --- | --- | --- | --- |
| **Actionable** | `proposal_incoming` | `incoming` | `open` → `resolved` on approve/decline/expire | `contract_id`, `mapping_label`, `selection_start_mode`, `file_types_hint` |
| **Actionable** | `proposal_countered` | `outgoing` | `open` → `resolved` on confirm/cancel | `contract_id`, `max_file_bytes`, `mapping_label` |
| **Actionable** | `transfer_error` | `incoming` / `outgoing` | `open` → `resolved` (on next successful sync) or `dismissed` | `error_code`, `failed_count`, `sample_files` (up to 3), `retryable` |
| **Actionable** | `missing_files_detected` | `incoming` | `open` → `resolved` (on `AcknowledgeMissingEntries` or full Refresh) | `missing_count`, `moved_count`, `refresh_eligible` (`IncludeExisting`) |
| **Actionable** | `migration_failed` | `incoming` | `open` → `resolved` (on retry success) or `dismissed` | `job_id`, `failed_count`, `error_message` |
| **Actionable** | `pairing_request` | `incoming` | `open` → `resolved` on approve/reject/expire | `request_id`, `peer_name`, `sas_code` |
| **Timeline** | `transfer_batch_received` | `incoming` | `none` | `files_count`, `total_bytes`, `skipped_duplicates`, `duration_ms`, `sample_files`, `destination_root` |
| **Timeline** | `transfer_batch_sent` | `outgoing` | `none` | `files_count`, `total_bytes`, `duration_ms`, `bytes_per_sec`, `sample_files`, `source_root` |
| **Timeline** | `collision_fallback_notice` | `incoming` | `none` (or `open` → `dismissed`) | `file_name`, `saved_as`, `reason` (`untracked_file` / `locally_modified` / `saf_no_rename`) |
| **Timeline** | `migration_completed`, `refresh_completed` | `incoming` | `none` | `moved_count` / `refreshed_count`, `destination_root` |
| **Timeline** | `peer_paired`, `peer_revoked`, `peer_removed`, `peer_alias_changed` | `system` | `none` | `peer_device_id`, `display_name`, `local_alias` |
| **Timeline** | `contract_activated`, `contract_declined`, `contract_paused`, `contract_resumed`, `contract_revoked` | `incoming` / `outgoing` | `none` | `contract_id`, `mapping_label` |

- **Batch coalescing**: A single ingestion session transferring 180 files writes **one** `transfer_batch_received` / `transfer_batch_sent` event upon batch completion (with `files_count = 180`, total bytes, elapsed time, and up to 3 sample filenames), never 180 separate rows. Active in-flight progress continues to be served from the real-time `get_active_transfers` snapshot and overlaid at the top of the UI feed.
- **In-place error coalescing**: Repeated offline failures for the same `(contract_id, direction, error_code)` upsert the existing `open` row via `dedup_key` (bumping `updated_at` and retry count) instead of spamming duplicate error cards every sync cycle. Once a subsequent transfer for that contract succeeds, any open `transfer_error` for that contract automatically transitions to `resolved`.
- **Bounded retention**: Periodically prune `action_state = 'none'` / `'resolved'` / `'dismissed'` rows beyond the most recent 2,000 events. **Never** prune `action_state = 'open'` rows.
- **No sensitive path leakage in logs**: Feed `payload_json` stays strictly local inside `orcsync.db` and is never written raw to diagnostic text logs (`logging.rs` rules unchanged).

#### 5.3 Management IPC Commands (ADR-0004 Codegen)

1. **`QuerySyncFeed`**:
   ```rust
   ManagementRequest::QuerySyncFeed {
       before_seq: Option<i64>,
       limit: Option<u32>,            // default 30, max 100
       filter: Option<SyncFeedFilter>, // All | NeedsAttention | Incoming | Outgoing
       peer_device_id: Option<DeviceId>,
       contract_id: Option<ContractId>,
   }
   ```
   Returns:
   ```rust
   ManagementResponse::SyncFeedPage {
       items: Vec<SyncFeedEventRecord>,
       next_before_seq: Option<i64>,
       has_more: bool,
       open_attention_count: u64,
   }
   ```
2. **`DismissFeedEvent`**:
   ```rust
   ManagementRequest::DismissFeedEvent {
       event_id: String,
   }
   ```
   - Allowed for dismissible open items (`transfer_error`, `migration_failed`, `collision_fallback_notice`).
   - Calling `DismissFeedEvent` on a `missing_files_detected` event is either rejected with a pointer to `AcknowledgeMissingEntries` or delegates directly to `AcknowledgeMissingEntries { contract_id, archive_entry_ids: None }` so dismissal and migration ledger acknowledgement can never drift out of sync (recommended: delegate atomically so one tap from the feed resolves both!).

---

### D6. Migration v10 & Backward Compatibility

All schema additions land in a single append-only SQLite migration (`version = 10`, `name = "0010_collision_aliases_provenance_and_feed"`):

- `ALTER TABLE contract_local_routing_policies ADD COLUMN collision_policy TEXT NOT NULL DEFAULT 'add_timestamp';`
- `ALTER TABLE contract_storage_policy_history ADD COLUMN effective_peer_name TEXT;`
- `ALTER TABLE archive_entries ADD COLUMN entry_state TEXT NOT NULL DEFAULT 'active';`
- `ALTER TABLE archive_entries ADD COLUMN superseded_by_entry_id TEXT;`
- `ALTER TABLE archive_entries ADD COLUMN missing_acknowledged_at TEXT;`
- `ALTER TABLE archive_entries ADD COLUMN provenance_hops_json TEXT NOT NULL DEFAULT '[]';`
- `ALTER TABLE migration_jobs ADD COLUMN acknowledged_count INTEGER NOT NULL DEFAULT 0;`
- `ALTER TABLE trusted_peers ADD COLUMN local_alias TEXT;`
- `CREATE TABLE IF NOT EXISTS sync_feed_events (...)` + indexes above.
- **Startup backfill** (idempotent): On first startup after Migration v10, synthesize `open` feed entries for any currently pending `proposed` / `counter_proposed` contracts and any currently unacknowledged `migration_jobs.missing_count > 0` so upgraded devices immediately surface pending work in the new Sync Feed.
- **Wire & sidecar compatibility**:
  - `DeliveryManifestOffer.provenance_hops` uses `#[serde(default, skip_serializing_if = "Vec::is_empty")]`.
  - `DurableRecoveryRecord` bumps to schema v3 (optional `supersedes_archive_entry_id`, `provenance_hops`) while continuing to deserialize v1 and v2 sidecars seamlessly.
  - Regenerate `orcsync-app/lib/models/generated/wire_models.g.dart` and `orcsync-app/lib/backend/generated/orcsync_api_client.g.dart` via `orcsync-core/src/bin/export_contracts.rs` and verify with round-trip contract tests (ADR-0004).

---

## 4. Phased Delivery & Verification Targets

1. **Phase 1 — Migration v10, Peer Aliases & Missing-File Acknowledgement**: Schema migration, `SetPeerAlias` + `{peer_name}` routing integration, `AcknowledgeMissingEntries`, core integration tests.
2. **Phase 2 — File Collision Policies (`add_timestamp`, `rename_and_replace`, `replace`)**: Routing timestamp suffixing, same-contract verified ownership guard, POSIX + Android SAF `SafBridgeServer.kt` replace/rename endpoints, crash-recovery & unrelated-file protection tests.
3. **Phase 3 — Two-Layer Sync-Cycle Prevention**: Setup-time POSIX + SAF overlap guard (`propose` / `approve` / `migrate`), cross-peer relay allowance, runtime `provenance_hops` delivery suppression (`A ↔ B` alias test + `A → B → C → A` 3-node integration test + intentional re-send from separate folder test).
4. **Phase 4 — Persistent Sync Feed Backend & Codegen**: `sync_feed_events` emission hooks across transfer/contract/peer/migration flows, batch coalescing, cursor pagination, `DismissFeedEvent`, ADR-0004 Dart codegen + contract verification.

*(All UI changes consuming these APIs and implementing the Tactile v3 redesign are specified separately in [ADR-0007](./0007-tactile-v3-design-system-and-spatial-ia.md).)*
