# Implementation Plan — ADR-0006: Version Collision Policies, Missing-File Acknowledgement, Custom Peer Aliases, Sync-Cycle Prevention & Persistent Sync Feed

- **ADR**: [0006-conflict-policies-aliases-cycle-safety-and-sync-feed.md](../adr/0006-conflict-policies-aliases-cycle-safety-and-sync-feed.md)
- **Verification Gate**: Run `make gen-contracts` whenever management wire DTOs/commands change, and verify with `make check` (`flutter analyze`, `check-contracts`, `cargo test`, `flutter test`).

---

## Phase Overview

| Phase | Scope | Key Deliverables & Verification |
| --- | --- | --- |
| **Phase 1** | Migration v10, Custom Peer Aliases & Missing-File Acknowledgement | Append-only SQLite Migration v10 (`0010_collision_aliases_provenance_and_feed`), `TrustedPeerRecord.local_alias` + `SetPeerAlias` + `{peer_name}` routing & `effective_peer_name` policy history, `AcknowledgeMissingEntries` clearing stuck `Missing Files` state permanently, unit/integration tests. |
| **Phase 2** | Receiver-Side File Collision Policies (`add_timestamp`, `rename_and_replace`, `replace`) | `CollisionPolicy` enum on `contract_local_routing_policies`, sortable `_YYYYMMDDHHMMSS` suffixing in `routing.rs`, verified same-contract ownership guard (unrelated/locally-modified files fall back to `add_timestamp`), POSIX `LocalFilesystemTargetAdapter` + Android SAF (`SafBridgeServer.kt` + `saf_bridge.rs` + `saf_target.rs`) replace/rename support, crash-recovery & collision tests. |
| **Phase 3** | Two-Layer Sync-Cycle Prevention (Setup Guard + Runtime Provenance) | `roots_overlap` (POSIX canonical + Android SAF tree/volume) enforced on `ProposeContract`, `TargetApproveContract`, `UpdateContractTargetRoot`, `UpdateContractLocalPolicy`, and warning on `SetDefaultDestinationRoot`; cross-peer relay explicitly allowed; `provenance_hops` on `archive_entries` & `DeliveryManifestOffer` suppressing loopback echoes in `transfer/planner.rs` (including `A → B → C → A` 3-hop cycles while preserving intentional re-sends from separate folders). |
| **Phase 4** | Persistent Sync Feed Backend, Codegen & Integration Polish | `sync_feed_events` persistence module (`persistence/feed.rs`), emission hooks across transfers (batch-coalesced), contracts, peers, and migrations, cursor-paginated `QuerySyncFeed` & `DismissFeedEvent` (delegating `missing_files_detected` dismissal to `AcknowledgeMissingEntries`), startup backfill, ADR-0004 Dart codegen + round-trip tests, and documentation updates (`docs/agent/`, `CHANGELOG.md`, ADR-0006 status). |

---

## Phase 1: Migration v10, Custom Peer Aliases & Missing-File Acknowledgement

### Files to Modify / Create
- `orcsync-core/src/domain.rs`:
  - Add `CollisionPolicy` (`AddTimestamp` *(default)*, `RenameAndReplace`, `Replace`), `ArchiveEntryState` (`Active` *(default)*, `Superseded`, `MissingAcknowledged`), `SyncFeedDirection` (`Incoming`, `Outgoing`, `System`), `SyncFeedSeverity` (`Info`, `Success`, `Warning`, `Error`), `SyncFeedActionState` (`None`, `Open`, `Resolved`, `Dismissed`), `SyncFeedFilter` (`All`, `NeedsAttention`, `Incoming`, `Outgoing`).
  - Add `MigrationItemState::Acknowledged`.
- `orcsync-core/src/persistence/migrations.rs`:
  - Append Migration v10 (`0010_collision_aliases_provenance_and_feed`) adding:
    - `contract_local_routing_policies.collision_policy TEXT NOT NULL DEFAULT 'add_timestamp'`
    - `contract_storage_policy_history.effective_peer_name TEXT`
    - `archive_entries.entry_state TEXT NOT NULL DEFAULT 'active'`
    - `archive_entries.superseded_by_entry_id TEXT`
    - `archive_entries.missing_acknowledged_at TEXT`
    - `archive_entries.provenance_hops_json TEXT NOT NULL DEFAULT '[]'`
    - `migration_jobs.acknowledged_count INTEGER NOT NULL DEFAULT 0`
    - `trusted_peers.local_alias TEXT`
    - `sync_feed_events` table + cursor/action-state/open-dedup indexes.
- `orcsync-core/src/persistence/records.rs`:
  - Update `TrustedPeerRecord` (`local_alias: Option<String>` + `effective_display_name(&self) -> &str`), `ContractLocalRoutingPolicyRecord` (`collision_policy`), `StoragePolicyHistoryRecord` (`effective_peer_name`), `ArchiveEntryRecord` (`entry_state`, `superseded_by_entry_id`, `missing_acknowledged_at`, `provenance_hops`), `MigrationJobRecord` (`acknowledged_count`), and add `SyncFeedEventRecord`.
- `orcsync-core/src/persistence/peers.rs`:
  - Read/write `local_alias` (preserving `local_alias` on `upsert_trusted_peer` so peer discovery/pairing updates never overwrite a user's custom alias!).
  - Add `set_peer_local_alias(&self, device_id, alias)`.
- `orcsync-core/src/persistence/presets_and_types.rs` & `orcsync-core/src/persistence/transfers_archive.rs`:
  - Persist/read `collision_policy`, `entry_state`, `superseded_by_entry_id`, `missing_acknowledged_at`, `provenance_hops_json`.
  - Add `acknowledge_missing_archive_entries(...)`, `supersede_archive_entry(...)`, and `update_archive_entry_path_for_rename(...)`.
  - Filter active catalog/collision queries (`list_active_archive_entries_for_contract`, `list_archive_path_digests`) to `entry_state = 'active'` while keeping `get_archive_entry_by_delivery` returning all rows (including `superseded` / `missing_acknowledged`) for delivery idempotency!
- `orcsync-core/src/persistence/migration_jobs.rs`:
  - Persist/read `effective_peer_name` on `contract_storage_policy_history` and `acknowledged_count` on `migration_jobs`; add `acknowledge_migration_items(...)`.
- `orcsync-core/src/archive.rs` & `orcsync-core/src/migration/validator.rs`:
  - Resolve `{peer_name}` using `peer.effective_display_name()` instead of raw `peer.display_name`.
  - Record `effective_peer_name` in `contract_storage_policy_history` and include historical `effective_peer_name` values when reconstructing Tier-1 expected paths.
  - Exclude `entry_state != 'active'` rows from migration validation (`list_active_archive_entries_for_contract`).
  - Add `MigrationEngine::acknowledge_missing_entries(contract_id, archive_entry_ids)`.
- `orcsync-core/src/management/types.rs`, `mod.rs`, `handlers_peers.rs`, `handlers_migration.rs`:
  - Add `SetPeerAlias { device_id, alias }` → `PeerAliasUpdated { peer, affected_contract_ids }` (validates length <= 64, rejects control chars, trims empty to `None`, detects receiving contracts using `{peer_name}` in template/fallback, records policy history snapshot).
  - Add `AcknowledgeMissingEntries { contract_id, archive_entry_ids }` → `MigrationStatus { summary }`.
  - Add `local_alias` and `effective_display_name` to `TrustedPeerSummary` (or keep `TrustedPeerRecord` wire fields backward compatible with `#[serde(default)]`).

### Phase 1 Verification
- Rust integration tests covering Migration v10 idempotency, peer alias persistence across `upsert_trusted_peer`, `{peer_name}` routing resolution + affected contract detection + ADR-0002 reorganization, and `AcknowledgeMissingEntries` permanently clearing `Missing Files` without re-triggering on subsequent `validate_contract_destination` or re-uploading from sender.

---

## Phase 2: Receiver-Side File Collision Policies (`add_timestamp`, `rename_and_replace`, `replace`)

### Files to Modify / Create
- `orcsync-core/src/routing.rs`:
  - Add `allocate_timestamp_collision_path(base_routed_path, timestamp, calendar_timezone, content_digest, entry_id, naming_policy, is_occupied)` producing `<stem>_YYYYMMDDHHMMSS.<ext>`, with same-second `_2.._99` tie-breaker and `__<digest8>` final fallback.
  - Keep existing `allocate_collision_safe_path` as legacy/fallback helper (all existing unit tests continue passing).
- `orcsync-core/src/platform/traits.rs`:
  - Bump `DurableRecoveryRecord` optional fields (`supersedes_archive_entry_id: Option<String>`, `provenance_hops: Vec<DeviceId>`) with `#[serde(default)]` (schema v3, backward-compatible with v1/v2).
  - Add `publish_staged_replace(...)` and `rename_published_noreplace(...)` methods on `TargetAdapter` with safe default implementations.
- `orcsync-core/src/platform/local_target.rs`:
  - Implement atomic POSIX `publish_staged_replace` (verify staged → `rename` into place + `fsync` parent dir) and non-overwriting `rename_published_noreplace` (`hard_link` / `renameat2(RENAME_NOREPLACE)` + `fsync` parent dir).
- `orcsync-core/src/saf_bridge.rs`, `orcsync-core/src/platform/saf_target.rs`, `orcsync-app/android/app/src/main/kotlin/com/orcsync/orcsync_app/SafBridgeServer.kt`:
  - Add `POST /v1/target/write_replace` (write temp sibling → verify size → delete existing → `renameDocument` temp to target; returns `501` if provider does not support rename so Rust cleanly falls back to `add_timestamp`).
  - Reuse/extend `POST /v1/target/move` for same-dir non-overwriting rename in `rename_published_noreplace` (returning `501` if `supports_rename == false`).
- `orcsync-core/src/archive.rs`:
  - Read active `CollisionPolicy` for `(contract_id, mapping_id)`.
  - At admission & commit time:
    - If `base_routed_path` is unoccupied or holds identical `content_digest`: publish normally (idempotent).
    - If occupied with different content:
      - `AddTimestamp`: allocate `_YYYYMMDDHHMMSS` path for incoming file (using incoming routing timestamp or receipt UTC time).
      - `Replace` / `RenameAndReplace`: verify occupying path maps to an `entry_state = 'active'` row `E_old` in `archive_entries` belonging to the **same `contract_id`** AND verify on-disk file digest matches `E_old.content_digest`. If NOT owned by same contract or modified locally on disk (or if SAF lacks rename support), **safely fall back to `AddTimestamp`**.
      - Execute crash-safe replace or rename-then-publish, updating `archive_entries` and recovery sidecars atomically.
- `orcsync-core/src/management/types.rs` & `handlers_contracts.rs`:
  - Add optional `collision_policy: Option<CollisionPolicy>` on `TargetApproveContract` and `UpdateContractLocalPolicy` (defaulting to existing policy or `AddTimestamp` when omitted).

### Phase 2 Verification
- Rust unit & integration tests covering:
  - Sortable `_YYYYMMDDHHMMSS` formatting, timezone handling, same-second `_2` tie-breaker, extensionless files.
  - `add_timestamp`: both versions coexist with chronological timestamp suffix.
  - `rename_and_replace`: previous version archived with timestamp suffix, latest sits at clean original filename, both tracked as `active` in `archive_entries` (ADR-0002 migration moves both cleanly).
  - `replace`: previous `archive_entries` row marked `superseded`, latest sits at clean filename, retry of old delivery ID stays idempotent.
  - **Safety guard**: pre-existing untracked user file, cross-contract file, or locally-edited received file is **never** overwritten or renamed in `replace` / `rename_and_replace` mode — falls back safely to `add_timestamp`.

---

## Phase 3: Two-Layer Sync-Cycle Prevention (Setup Guard + Runtime Provenance)

### Files to Modify / Create
- `orcsync-core/src/management/location.rs`:
  - Add `OverlapKind` (`None`, `Equal`, `Ancestor`, `Descendant`) and `roots_overlap(root_a, root_b) -> OverlapKind` supporting canonicalized POSIX paths and decoded Android SAF authority + volume tree IDs (`primary:Sync/Incoming` vs `primary:Sync/Incoming/Photos`).
- `orcsync-core/src/management/handlers_contracts.rs` & `handlers_migration.rs`:
  - Enforce same-peer overlap rejection (`ErrorCode::ValidationError` with clear plain-language message naming the conflicting sync) on:
    - `ProposeContract` (proposed source root vs non-terminal receiving target roots from the same peer),
    - `TargetApproveContract` (chosen destination root vs non-terminal sending source roots to the same peer),
    - `UpdateContractTargetRoot` / `UpdateContractLocalPolicy` (new destination root vs non-terminal sending source roots to the same peer).
  - On `SetDefaultDestinationRoot`, return non-blocking `overlapping_outbound_contract_ids: Vec<ContractId>`.
  - Explicitly allow cross-peer overlap (`Alice → Bob: ~/Photos`, `Bob → Charlie: ~/Photos`) and return optional `relays_from_peers: Vec<DeviceId>` info where appropriate.
- `orcsync-core/src/archive.rs` & `orcsync-core/src/transfer/client.rs` & `orcsync-core/src/transfer/server.rs`:
  - Add `#[serde(default, skip_serializing_if = "Vec::is_empty")] pub provenance_hops: Vec<DeviceId>` to `DeliveryManifestOffer`.
  - When target commits a delivery, store `provenance_hops = dedup(offer.provenance_hops + [offer.source_device_id])` (capped at 16) in `archive_entries.provenance_hops_json` and in `DurableRecoveryRecord`.
- `orcsync-core/src/transfer/planner.rs`:
  - Resolve source collection's concrete root and build a fast lookup of `active` `archive_entries` whose concrete `(storage_root + routed_relative_path)` overlaps the collection root.
  - For each candidate `captured_version`, if its concrete file location matches an `active` `archive_entries` row with the **same `content_digest`**:
    - If `entry.source_device_id == target_device_id` OR `entry.provenance_hops.contains(&target_device_id)`: **suppress** planning a delivery back to `target_device_id`!
    - Otherwise (cross-peer relay `A → B → C`): carry forward `entry.provenance_hops` into `DeliveryRecord` / `DeliveryManifestOffer` so `C` receives the full hop list.
- `orcsync-core/src/persistence/transfers_archive.rs`:
  - Helper to query active `archive_entries` provenance for loop-checking and persist optional `provenance_hops_json` on `deliveries` (included in Migration v10: `ALTER TABLE deliveries ADD COLUMN provenance_hops_json TEXT NOT NULL DEFAULT '[]';`).

### Phase 3 Verification
- Rust unit tests for `roots_overlap` (POSIX equal/parent/child/sibling/symlink + Android SAF `primary:` equal/parent/child/sibling/different-volume).
- Rust integration tests for:
  - Same-peer overlap rejected on `ProposeContract`, `TargetApproveContract`, and `UpdateContractTargetRoot`.
  - Different-peer relay (`A → B → C`) allowed and transfers cleanly.
  - **Runtime loop-breaker (2-node hidden alias)** & **3-node cycle (`A → B → C → A`)**: file sent from `A → B → C` is suppressed when `C` plans deliveries back to `A`.
  - **Intentional re-send preserved**: Bob copying a file received from Alice into a separate `~/ToAlice/` folder still delivers to Alice.

---

## Phase 4: Persistent Sync Feed Backend, ADR-0004 Codegen & Docs

### Files to Modify / Create
- `orcsync-core/src/persistence/feed.rs` *(new)* & `orcsync-core/src/persistence/mod.rs`:
  - Implement `insert_sync_feed_event`, `upsert_open_sync_feed_event` (coalescing by `dedup_key`), `resolve_sync_feed_by_dedup_key`, `dismiss_sync_feed_event`, `query_sync_feed` (cursor `before_seq`, `limit`, `SyncFeedFilter`, optional `peer_device_id` / `contract_id`, returns `items`, `next_before_seq`, `has_more`, `open_attention_count`), `prune_old_sync_feed_events(max_retained = 2000)` (never prunes `action_state = 'open'`), and idempotent `backfill_open_sync_feed_items`.
- `orcsync-core/src/management/handlers_feed.rs` *(new)*, `mod.rs`, `types.rs`:
  - Add `QuerySyncFeed` → `SyncFeedPage` and `DismissFeedEvent` → `SyncFeedEventUpdated` (delegating `missing_files_detected` dismissal atomically to `AcknowledgeMissingEntries`).
- Emission hooks in `orcsync-core`:
  - `handlers_contracts.rs` & `transfer/server.rs`: `proposal_incoming`, `proposal_countered`, `contract_activated`, `contract_declined`, `contract_paused`, `contract_resumed`, `contract_revoked` (resolving open proposal cards on state transition).
  - `handlers_transfers.rs` & `transfer/client.rs` & `transfer/server.rs`: batch-coalesced `transfer_batch_sent` and `transfer_batch_received` (1 card per completed batch with file count, total bytes, duration/speed, up to 3 sample filenames), plus `transfer_error` (coalesced by `(contract_id, direction, error_code)` and auto-resolved on subsequent success).
  - `handlers_peers.rs`: `pairing_request`, `peer_paired`, `peer_revoked`, `peer_removed`, `peer_alias_changed`.
  - `migration/` & `handlers_migration.rs`: `missing_files_detected` (auto-resolved on `AcknowledgeMissingEntries` or full Refresh), `migration_failed`, `migration_completed`, `refresh_completed`.
  - `archive.rs`: `collision_fallback_notice` when `replace` / `rename_and_replace` safely falls back to `add_timestamp`.
- `orcsync-core/src/bin/export_contracts.rs`:
  - Add golden samples & `command_response_map` entries for `set_peer_alias`, `acknowledge_missing_entries`, `query_sync_feed`, `dismiss_feed_event`, and updated DTO fields.
- `orcsync-core/tests/adr0006_core_features_tests.rs` *(new)*:
  - End-to-end integration test suite covering all 4 phases.
- Run `make gen-contracts` to regenerate:
  - `orcsync-app/lib/models/generated/wire_models.g.dart`
  - `orcsync-app/lib/backend/generated/orcsync_api_client.g.dart`
  - Update `orcsync-app/lib/models/orcsync_models.dart` wrappers as needed so `flutter analyze` and `flutter test` remain green.
- Update docs:
  - Mark ADR-0006 status `Implemented (Phases 1–4)`.
  - Update `docs/agent/schemas-and-contracts.md`, `docs/agent/architecture.md`, `CHANGELOG.md`, and `AGENTS.md` roadmap table.

### Phase 4 Verification
- `make gen-contracts`
- `make check` (`flutter analyze` + `check-contracts` + `cargo test` + `flutter test`)
- `make daemon` (verify release `orcsync-daemon` compiles cleanly)
