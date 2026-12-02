# Maintainability Refactoring Plan: Decomposing Monoliths & Unifying Test Harnesses

- **Status**: Completed (Phases 1–5)
- **Date**: 2026-12-01
- **Origin**: 2026-12-01 Architecture & Maintainability Retrospective
- **Follow-Up**: Enables a much cleaner implementation of [ADR-0004](../adr/0004-management-contract-codegen-and-verification.md) ([Plan 0004](./0004-management-contract-codegen-and-verification-plan.md))
- **Target Crates / Apps**: `orcsync-core` (Rust), `orcsync-app` (Flutter)

---

## Guiding Contract: Strictly Zero Behavioral Change

Per `AGENTS.md` rule **7. Commit & change hygiene**:
1. **No feature changes, no bug fixes, no UX tweaks** are mixed into this plan.
2. **Every phase is committed independently** once `make check` passes green.
3. **Preserve all public Rust module paths** via `pub use` re-exports in each new `mod.rs` so external callers and existing integration tests compile untouched.
4. **Target file size**: **300–700 LOC per file**, with one clear responsibility per file.

---

## Current Hotspots vs. Target Structure

| Current Monolith | Current LOC | Refactor Phase | Target Shape |
| --- | ---: | --- | --- |
| `orcsync-core/src/persistence.rs` | 5,267 | Phase 1 | `src/persistence/` (9 files, ~300–700 LOC each) |
| `orcsync-core/src/management.rs` | 4,098 | Phase 2 | `src/management/` (8 files, ~250–650 LOC each) |
| `orcsync-core/src/platform.rs` | 2,741 | Phase 3 | `src/platform/` (7 files, ~200–650 LOC each) |
| `orcsync-core/src/migration.rs` | 3,362 | Phase 3 | `src/migration/` (6 files, ~250–700 LOC each) |
| `orcsync-core/src/transfer.rs` | 3,385 | Phase 3 | `src/transfer/` (6 files, ~250–700 LOC each) |
| 5 duplicated Flutter `OrcsyncBackend` test fakes + Rust test setup duplication | ~1,200 dup LOC | Phase 4 | Shared `orcsync-core/tests/common/mod.rs` + `orcsync-app/test/helpers/fake_orcsync_backend.dart` |
| `orcsync-app/lib/state/app_controller.dart` | 2,450 | Phase 5 | `AppController` + extracted `SyncLifecycleCoordinator` & `DestinationOptionsHelper` |
| `orcsync-app/lib/screens/sync_screen.dart` | 1,869 | Phase 5 | `sync_screen.dart` (~650) + `contract_detail_screen.dart` (~780) + `migration_status_widgets.dart` (~350) |
| `orcsync-app/lib/screens/devices_screen.dart` | 1,380 | Phase 5 | `devices_screen.dart` (~300) + `pair_device_screen.dart` (~815) + `peer_detail_sheet.dart` (~270) |

---

## Phase 1: Split `orcsync-core/src/persistence.rs` (5,267 LOC → `src/persistence/`)

Convert `src/persistence.rs` into a directory module with `impl PersistenceStore` split cleanly by domain across submodule files (Rust natively allows multiple `impl PersistenceStore` blocks across child modules in the same crate).

### Target Files (`orcsync-core/src/persistence/`)
- `mod.rs`: `PersistenceStore` struct, `open`, `open_in_memory`, `pool`, `set_node_setting`, `get_node_setting`, management token methods, `append_audit_event`/`list_audit_events`, and `pub use records::*; pub use migrations::MigrationStep;`.
- `migrations.rs`: `MigrationStep`, append-only `MIGRATIONS` (v1–v9), `run_migrations`, `run_custom_migrations`.
- `records.rs`: All `pub struct *Record` / `*Summary` DTOs (`OrganizationPresetRecord`, `FileTypeMappingRecord`, `SourceCollectionRecord`, `TrustedPeerRecord`, `IndexedFileRecord`, `ObservationJournalRecord`, `CapturedVersionRecord`, `ActivationBaselineEntry`, `SpoolObjectRecord`, `StoredContractRevision`, `ContractTombstoneRecord`, `DeliveryRecord`, `ContractProgressSummary`, `TargetStagingRecord`, `ArchiveEntryRecord`, `StoragePolicyHistoryRecord`, `MigrationJobRecord`, `MigrationItemRecord`, `MigratedEntryBatchCommit`, `ContractRefreshRequestRecord`, `ContractRefreshItemRecord`, `AuditEventRecord`) + `default_organization_presets()` + `default_file_type_mappings()`.
- `peers.rs`: `upsert_trusted_peer`, `get_trusted_peer`, `list_trusted_peers`, `delete_trusted_peer`.
- `observation.rs`: Source collections (`register_source_collection`, `list_source_collections`, `list_bound_source_collection_states`, `delete_unreferenced_source_collection`), scans (`next_scan_generation`, `record_scan_run`), indexed files, activation baselines (`*activation_baseline*`), captured versions, spool objects, and observation journal methods.
- `contracts.rs`: Contract revisions (`*contract_revision*`, `list_all_active_contracts`), tombstones (`*tombstone*`, `delete_contract_revision_with_tombstone`), local bindings (`bind_contract_mapping_local`, `get_contract_mapping_binding`, `list_contract_local_bindings`, `list_distinct_target_endpoints`, `materialize_default_archive_bindings`), and local routing policies (`*contract_local_routing_policy*`).
- `transfers_archive.rs`: Deliveries (`ensure_delivery`, `update_delivery_progress`, `get_delivery`, `list_deliveries_for_contract`, `compute_contract_progress`), target stagings (`*target_staging*`, `list_incomplete_staging_path_digests`), archive entries (`commit_archive_entry`, `get_archive_entry*`, `list_archive_*`, `count_archive_entries_by_contract`, `count_other_archive_entries_sharing_physical_file`, `rebuild_catalog_from_recovery_records`), and receive sessions (`record_receive_session_progress`, `list_receive_sessions`).
- `presets_and_types.rs`: `list_file_type_mappings`, `upsert_file_type_mapping`, `delete_file_type_mapping`, `restore_default_file_type_mappings`, `list_organization_presets`, `upsert_organization_preset`, `delete_organization_preset`, `restore_default_organization_presets`.
- `migrations_and_refresh.rs`: Storage policy history (`*storage_policy_history*`, `list_all_distinct_historical_destination_roots`, `backfill_storage_policy_history_and_archive_provenance`), migration jobs & items (`*migration_job*`, `*migration_item*`, `commit_migrated_entry_atomically`, `commit_migrated_entries_batch_atomically`), and contract refresh requests/items (`*refresh*`).

### Phase 1 Verification & Commit
- `make test-core` (all 61+ Rust tests pass unchanged; zero compiler warnings).
- Commit: `Refactor persistence.rs into cohesive domain submodules`.

---

## Phase 2: Split `orcsync-core/src/management.rs` (4,098 LOC → `src/management/`)

Eliminate the 2,327-line `dispatch_authenticated` mega-function and isolate all wire types into `types.rs` (directly preparing the clean schema surface for ADR-0004).

### Target Files (`orcsync-core/src/management/`)
- `mod.rs`: `OrcsyncAgent` struct, `initialize` / `initialize_with_options`, cancellation & token cache, SAF bridge setters, subsystem accessors, `emit_event`, `execute_authenticated`, top-level thin `dispatch_authenticated` router delegating each variant to a domain handler method, and `pub use` re-exports of `types::*`, `server::LoopbackManagementServer`, and `location::normalize_location_key`.
- `types.rs`: `ManagementRequest`, `ManagementResponse`, `AuthenticatedManagementEnvelope`, `AgentDiagnosticsReport`, `AgentInitOptions`, `SourceCollectionOverview`, `ContractRefreshStatusSummary`, `ReceivedDestinationSummary`, `SequencedManagementEvent`, and `required_scope_for_request`.
- `server.rs`: `LoopbackManagementServer` (`new`, `spawn_loopback`, frame read/write).
- `location.rs`: `normalize_location_key`, `is_android_app_private_path`, `percent_decode_lossy`, `source_collection_rank`, `received_state_rank`.
- `handlers_peers.rs`: Diagnostics, Pairing v1 & v2 (`StartPairingSessionV2`, `InitiateQrPairingV2`, `InitiateSasPairingV2`, `PollOutboundPairingV2`, `ApprovePendingPairing`, etc.), trusted peers CRUD, credential rotation, token revocation, LAN discovery, `resolve_peer_socket_addr`.
- `handlers_contracts.rs`: Source collections, indexed files, proposals, `TargetApproveContract`, contract pause/resume/revoke/delete, local routing policy updates, routing preview, file-type mappings, organization presets, `notify_peer_contract_state`, `reconcile_contracts_with_peer`.
- `handlers_transfers.rs`: Scan & capture, local/remote ingestion, active transfer snapshots & cancellation, archive catalog/export, received destination summaries, sender/receiver Refresh commands, logs & audit queries.
- `handlers_migration.rs`: Default destination root (`GetDefaultDestinationRoot`, `SetDefaultDestinationRoot`, `validate_destination_root_policy`, `default_destination_info`), `ResolveSafSubfolder`, and migration validation/start/status/cancel commands.

### Phase 2 Verification & Commit
- `make test-core` (all Rust tests pass unchanged; zero warnings).
- Commit: `Refactor management.rs into types, server, and domain handlers`.

---

## Phase 3: Split `platform.rs`, `migration.rs`, and `transfer.rs`

(May be committed as 1 commit or 3 small per-module commits if preferred — 3 small commits keeps diffs ultra-reviewable.)

### 3A. `orcsync-core/src/platform/` (from 2,741 LOC)
- `mod.rs`: Common helpers (`CancellationFlag`, `RESERVED_INTERNAL_NAMESPACE`, `resolve_advertised_peer_addr`, `detect_primary_lan_ipv4`) + `pub use` of all traits & adapters.
- `traits.rs`: `SourceAdapter`, `TargetAdapter`, `AndroidStorageProviderBridge`, `CredentialStore`, `DiscoveryAdapter`, `PublicationFaultPoint`, `DurableRecoveryRecord`, `TargetCapabilities`, `PeerDiscoveryBeacon`.
- `local_fs.rs`: `LocalFilesystemSourceAdapter`, `LocalFilesystemTargetAdapter`, OS `statvfs` free-space helpers.
- `saf_source.rs`: `AndroidSafSourceAdapter`.
- `saf_target.rs`: `AndroidSafTargetAdapter`.
- `credentials.rs`: `MemoryCredentialStore`, `FileCredentialStore`.
- `discovery.rs`: `LanAndManualDiscoveryAdapter`.

### 3B. `orcsync-core/src/migration/` (from 3,362 LOC)
- `mod.rs`: `MigrationEngine` struct, constructor, root resolution helpers, `start_background_migration`, `resume_pending_migrations_on_startup`, `pub use` re-exports.
- `types.rs`: `MigrationFaultPoint`, `MigrationJobSummary`, `MigrationItemSummary`, `ContractMigrationStatusSummary`.
- `coordinator.rs`: `MigrationCoordinator`, `IncomingSessionGuard`, `MigrationGateGuard`.
- `validator.rs`: `MigrationCollisionIndex`, `RootFallbackIndex`, `validate_contract`, `get_contract_status`, `list_all_contract_statuses`, `record_policy_change`.
- `executor_posix.rs`: `execute_migration_job`, `execute_migration_job_with_gate`, `execute_single_item`, `cleanup_old_source_after_commit`, `stream_copy_and_verify`, `same_filesystem_roots`.
- `executor_saf.rs`: `execute_saf_items_parallel_batched`, `prepare_single_saf_migration_item`, `execute_saf_migration_item`, `resolve_cached_adapter`.

### 3C. `orcsync-core/src/transfer/` (from 3,385 LOC)
- `mod.rs`: `TransferEngine` struct, constructors, `TransferFaultInjection`, `TransferRunSummary`, `pub use` re-exports.
- `progress.rs`: `ActiveTransferSnapshot`, `ActiveTransferTracker`, `ActiveTransferGuard`.
- `planner.rs`: `capture_activation_baseline_if_needed`, `plan_deliveries_for_contract`.
- `client.rs`: `run_local_ingestion`, `run_remote_mtls_ingestion`, `send_peer_request`, `send_peer_request_with_timeout`, `send_pairing_request_with_tls`.
- `refresh.rs`: `assess_refresh_request_as_sender`, `run_refresh_mtls_delivery_session`, `PreparedRefreshDelivery`.
- `server.rs`: `PeerTargetServer` and mTLS / untrusted Pairing v2 session handlers.

### Phase 3 Verification & Commit(s)
- `make test-core` (all tests pass unchanged; zero warnings).
- `make daemon` (release daemon builds cleanly).

---

## Phase 4: Unify Rust & Flutter Test Harnesses

### 4A. Rust Integration Test Helpers (`orcsync-core/tests/common/mod.rs`)
- Extract duplicated setup helpers across `spec_compliance_tests.rs`, `lan_and_app_enablers.rs`, `migration_and_refresh_tests.rs`, `android_saf_target_tests.rs`, and `folder_dedup_and_cleanup.rs`:
  - `setup_agent(...)`, `setup_paired_mtls_nodes(...)`, `setup_active_contract(...)`, `build_test_jpeg_with_exif(...)`, `build_test_mp4_with_mvhd(...)`.
- Policy: Freeze `lan_and_app_enablers.rs` (4,538 LOC) — do not add new unrelated features to it; place new integration tests in feature-named files under `orcsync-core/tests/`.

### 4B. Unified Flutter Test Fake (`orcsync-app/test/helpers/fake_orcsync_backend.dart`)
- Consolidate the 5 separate backend stubs:
  - `_FakeBackend` (`app_spec_test.dart`)
  - `_StubBackend` (`folder_display_and_open_test.dart`)
  - `_Wave2StubBackend` (`wave2_fixes_test.dart`)
  - `_MigrationFakeBackend` (`migration_and_refresh_ui_test.dart`)
  - `_AndroidReceiverFakeBackend` (`android_receiver_storage_test.dart`)
- Create a single configurable `FakeOrcsyncBackend extends OrcsyncBackend` with:
  - Sensible default responses for all baseline commands (`get_diagnostics`, `list_trusted_peers`, `list_contracts`, `list_source_collections`, `list_received_destinations`, `list_organization_presets`, `list_file_type_mappings`, `list_migration_statuses`, `list_active_transfers`, etc.).
  - Composable handler overrides (`onCommand('...', (payload) => ...)`), command call log (`recordedCommands`), and clean state mutators for common scenarios (paired peers, incoming/active contracts, migration status, Android SAF mode).
- Migrate all 5 existing Flutter test files to use `FakeOrcsyncBackend` without changing any test assertions.

### Phase 4 Verification & Commit
- `make check` (`analyze`, `test-core`, `test-app` — exact same test count and 100% pass rate).
- Commit: `Unify Rust and Flutter test harnesses into shared helpers`.

---

## Phase 5: Decompose Flutter Monoliths (`AppController`, `SyncScreen`, `DevicesScreen`)

### 5A. Extract Lifecycle, Power & Polling Coordinator from `AppController`
`orcsync-app/lib/state/app_controller.dart` (2,450 LOC) currently mixes UI state/CRUD with 4 timers, foreground/background gating, Android Wi-Fi events, foreground service `highPower` locks, and auto-sync exponential backoff.
- Extract `orcsync-app/lib/state/sync_lifecycle_coordinator.dart` (~400–500 LOC):
  - Owns `_pollTimer`, `_liveTransferTimer`, `_migrationPollTimer`, `_autoSyncTimer`, `_wifiEventSub`, `_isAppForeground`, `_highPowerUploadActive`, `_consecutiveBackgroundSyncFailures`, backoff schedule (`45s..600s`), `setAppForeground`, `_onWifiLost`/`_onWifiConnected`, `_updateAndroidBackgroundService`, and `dispose()`.
  - Exposes the same observable getters/test hooks through `AppController` (`hasActivePollTimer`, `hasActiveLiveTransferTimer`, `isHighPowerUploadActive`, `isAppForeground`, `consecutiveBackgroundSyncFailures`, `runBackgroundAutoSyncTickForTest`) so all Wave 2 battery/Wi-Fi tests pass unchanged.
- Extract `orcsync-app/lib/utils/destination_options_builder.dart` (~150 LOC) for `saveDestinationOptions(...)` logic (Android SAF filtering + deduplication + disambiguation).

### 5B. Split `sync_screen.dart` (1,869 LOC)
- `orcsync-app/lib/screens/sync_screen.dart` (~650 LOC): `SyncScreen`, `_SyncScreenState`, `_AttentionCard`.
- `orcsync-app/lib/screens/contract_detail_screen.dart` (~780 LOC): `ContractDetailScreen`.
- `orcsync-app/lib/widgets/migration_status_widgets.dart` (~350 LOC): `LiveBatchProgressView`, `MigrationAttentionBanner`, `DestinationMigrationStatusCard`, `MetricChip`.

### 5C. Split `devices_screen.dart` (1,380 LOC)
- `orcsync-app/lib/screens/devices_screen.dart` (~300 LOC): `DevicesScreen`.
- `orcsync-app/lib/screens/pair_device_screen.dart` (~815 LOC): `PairDeviceScreen`.
- `orcsync-app/lib/widgets/peer_detail_sheet.dart` (~270 LOC): `PeerDetailSheet`.

*(All UI files strictly preserve `import 'package:material_ui/material_ui.dart';` and zero `"Archive"` copy.)*

### Phase 5 Verification & Commit
- `make check` (`flutter analyze` clean, all Rust & Flutter tests passing).
- Update `docs/agent/architecture.md` file map and `CHANGELOG.md`.
- Commit: `Decompose AppController lifecycle coordinator and large Flutter screens`.
