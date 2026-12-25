# Orcsync Schemas & Wire Contracts

Compressed reference of SQLite tables, IPC/mTLS/FFI/Android interfaces, routing template tokens, and core enums. Check this before adding commands, migrations, or Dart models.

---

## 1. SQLite Schema (`orcsync-core/src/persistence.rs`)

Journal mode: `WAL`, synchronous: `NORMAL` (crash-safe in WAL mode; received files + v3 recovery sidecars are synced before SQLite commit, plus best-effort `PRAGMA wal_checkpoint(PASSIVE)` on clean shutdown). Tracking table: `_orcsync_migrations`. Migrations are **append-only** (currently **v1–v13**).

| Migration | Tables / Indexes Added | Key Columns & Notes |
| --- | --- | --- |
| **v1** (`0001_initial_core_schema`) | `node_settings`, `trusted_peers`, `management_tokens`, `source_collections`, `scan_runs`, `indexed_files`, `observation_journal`, `spool_objects`, `captured_versions`, `contract_revisions`, `contract_local_bindings`, `deliveries`, `target_staging_publications`, `archive_entries`, `audit_events` | `contract_revisions` PK `(contract_id, revision)`; `contract_local_bindings` PK `(contract_id, mapping_id)` holds `source_collection_id` & `target_endpoint_id` (concrete root or `'default_archive'`); `deliveries` UNIQUE `(contract_id, contract_revision, mapping_id, version_id)`; `archive_entries` UNIQUE `delivery_id`. |
| **v2** (`0002_indexes_and_provenance_constraints`) | Performance indexes on `indexed_files`, `observation_journal`, `deliveries`, `archive_entries`. | — |
| **v3** | `contract_tombstones` + batch admission / delivery planning indexes | Prevents locally deleted disabled contracts from resurrecting during peer reconciliation. |
| **v4** (`0004_received_sync_session_metrics`) | `contract_receive_sessions` (`contract_id`, `last_sync_added_files`, `last_sync_at`) + `idx_archive_entries_contract` | Powers `+N last sync` on `Files → Received` cards. |
| **v5** (`0005_file_type_mappings`) | `file_type_mappings` (`category_name` PK, `extensions_json`, `mime_types_json`, `is_system_fallback`, `sort_order`, `updated_at`) | Seeded with `PHOTO`, `VIDEO`, `AUDIO`, `DOCUMENT`, `OTHER` (`is_system_fallback = 1`). |
| **v6** (`0006_organization_presets_and_local_routing`) | `organization_presets` (`preset_id` PK, `name`, `subtitle`, `icon_key`, `default_destination_root`, `routing_rule_json`, `max_accepted_file_bytes`, `sort_order`) & `contract_local_routing_policies` (`(contract_id, mapping_id)` PK, `preset_id`, `routing_rule_json`, `share_layout_preview_with_sender`) | Seeded with 4 starter presets: `preset_keep_folders`, `preset_by_date`, `preset_type_date`, `preset_sender_date`. Moves receiver `routing_rule` out of bilateral `ContractDocument`. |
| **v7** (`0007_storage_policy_history_and_migration`) | `contract_storage_policy_history`, `migration_jobs`, `migration_items`, plus `ALTER TABLE archive_entries ADD COLUMN storage_root / policy_seq / migrated_at / refreshed_at` | Append-only receiver storage policy history, ledger provenance + idempotent startup backfill, durable per-item migration state machine (ADR-0002 D1–D3). |
| **v8** (`0008_contract_refresh_requests`) | `contract_refresh_requests`, `contract_refresh_items`, plus `refresh_request_id` on `deliveries` and `target_staging_publications` | Durable receiver-initiated Refresh tracking, offline-sender pickup queue, and crash-safe refresh staging (ADR-0002 D5). |
| **v9** (`0009_from_activation_baselines`) | `contract_activation_baseline_state`, `contract_activation_baselines`, plus `captured_versions.source_change_indicator` | Per-contract metadata-only baseline snapshot for `SelectionStartMode::FromActivation` ("New files only") syncs so unscanned pre-existing files are never captured or sent unless modified after activation. |
| **v10** (`0010_collision_aliases_provenance_and_feed`) | `sync_feed_events` + `collision_policy` on `contract_local_routing_policies`, `effective_peer_name` on `contract_storage_policy_history`, `entry_state`/`superseded_by_entry_id`/`missing_acknowledged_at`/`provenance_hops_json` on `archive_entries`, `provenance_hops_json` on `deliveries` & `target_staging_publications`, `acknowledged_count` on `migration_jobs`, `local_alias` on `trusted_peers` | Receiver-local collision policies (`add_timestamp` / `rename_and_replace` / `replace`), permanent missing-file acknowledgement, custom peer aliases, multi-hop loop provenance, and persistent cursor-paginated Sync Feed (ADR-0006). |
| **v11** (`0011_contract_local_alias`) | `contract_aliases` (`contract_id` PK, `local_alias`, `updated_at`) | Device-local custom alias for sync contracts (`SetContractAlias`, joined onto `ContractRecord.local_alias` & `ReceivedDestinationSummary.sync_name`). |
| **v12** (`0012_protocol_v2_flat_contracts`) | `contracts` (`contract_id` PK), `contract_bindings` (`contract_id` PK), `contract_local_policies` (`contract_id` PK, adds `max_accepted_file_bytes`), `contract_tombstones_v2` (`contract_id` PK) | Clean-cut ADR-0009 Protocol v2 flat 1:1 contracts (no revisions, no `MappingId`, no `document_json` / JCS digest). Idempotently migrates highest-revision rows from v1–v11 tables while keeping legacy tables untouched. |
| **v13** (`0013_one_time_contracts`) | `ALTER TABLE contracts ADD COLUMN one_time / one_time_file_count / one_time_total_bytes` | Supports one-time file sends (`ProposeOneTimeSend`, `PinnedFilesSourceAdapter`) that auto-complete to `ContractState::Completed` on both sender and receiver without cluttering permanent `Folders`. |

---

## 2. Management IPC Protocol (`orcsync-core/src/management.rs`)

- **Desktop transport**: Loopback TCP `127.0.0.1:<ephemeral>` (`daemon_info.json` → `ipc_addr`).
- **Framing**: 4-byte unsigned big-endian length prefix + UTF-8 JSON body.
- **Request envelope**: `{"auth_token": "<management.token>", "request": {"cmd": "<snake_case>", ...}}` (`AuthenticatedManagementEnvelope`, `ManagementRequest` uses `#[serde(tag = "cmd", rename_all = "snake_case")]`).
- **Response**: `ManagementResponse` uses `#[serde(tag = "status", rename_all = "snake_case")]`. Error shape: `{"status":"error","code":"<ErrorCode>","disposition":"retryable|user_action_required|terminal","message":"..."}`.

### Command Groups (`ManagementRequest` variants → `cmd` snake_case)
- **Diagnostics, Backup & Node**: `get_diagnostics`, `update_display_name`, `query_audit_events`, `get_recent_logs`, `rotate_device_credentials`, `revoke_management_token`, `export_database_backup`, `import_database_backup`, `shutdown_daemon`
- **Pairing v2 & Peers**: `get_pairing_offer` (legacy), `start_pairing_session_v2`, `cancel_pairing_session_v2`, `list_pending_pairing_requests`, `approve_pending_pairing`, `reject_pending_pairing`, `initiate_qr_pairing_v2`, `initiate_sas_pairing_v2`, `poll_outbound_pairing_v2`, `approve_peer_pairing`, `revoke_peer_trust`, `delete_trusted_peer`, `list_trusted_peers`, `update_peer_endpoint`, `ping_peer`
- **LAN Discovery**: `discover_lan_peers`, `set_lan_discovery_responder`, `list_discovered_peers`
- **Source Collections**: `register_local_source_collection`, `list_source_collections`, `list_indexed_files`
- **File Types & Organization Presets**: `list_file_type_mappings`, `upsert_file_type_mapping`, `delete_file_type_mapping`, `restore_default_file_type_mappings`, `list_organization_presets`, `upsert_organization_preset`, `delete_organization_preset`, `restore_default_organization_presets`, `preview_routing`
- **Contracts & Local Policies**: `list_contracts`, `propose_contract`, `propose_one_time_send`, `submit_proposal_to_peer`, `target_approve_contract`, `target_reject_contract`, `get_contract_bindings`, `update_contract_target_root`, `get_contract_local_policy`, `update_contract_local_policy`, `set_contract_alias`, `pause_contract`, `resume_contract`, `revoke_contract`, `delete_contract`, `reconcile_peer_contracts`
- **Scanning, Transfers & Received Files**: `run_scan_and_capture`, `run_local_ingestion`, `run_remote_ingestion`, `get_active_transfers`, `cancel_active_transfers`, `get_contract_progress`, `list_deliveries`, `list_archive_catalog`, `query_received_destination_summaries`, `export_archive_entry`, `evict_spool_object`
- **Destination Migration, Sender Refresh & Default Destination (ADR-0002 / ADR-0003)**: `validate_contract_destination`, `cancel_contract_migration`, `get_contract_migration_status`, `list_migration_statuses`, `request_contract_refresh`, `get_contract_refresh_status`, `get_default_destination_root`, `set_default_destination_root`, `resolve_saf_subfolder`
- **Direct Link & Ephemeral Endpoints (ADR-0005)**: `set_ephemeral_peer_endpoint`, `clear_ephemeral_peer_endpoints`, `list_ephemeral_peer_endpoints`, `get_or_create_direct_link_credentials`, `rotate_direct_link_credentials`, `save_peer_direct_credentials`, `get_peer_direct_credentials`, `list_peer_direct_credential_ids`, `announce_direct_presence`
- **Aliases, Missing-File Acknowledgement & Sync Feed (ADR-0006)**: `set_peer_alias`, `acknowledge_missing_entries`, `query_sync_feed`, `dismiss_feed_event` (plus `collision_policy` on `target_approve_contract` / `update_contract_local_policy`, `overlapping_outbound_contract_ids` on `default_destination_root`)
- **Core Scheduler, Push Events & Source Hints (ADR-0008)**: `subscribe_events` (persistent framed stream of `SequencedManagementEvent`), `get_scheduler_status`, `update_scheduler_config`, `trigger_sync_now`, `trigger_sync_all`, `notify_network_state`, `set_app_foreground`, `notify_source_hint`

---

## 3. Peer-to-Peer Wire Protocol (`orcsync-core/src/protocol.rs`, `src/transfer.rs`)

- **Transport**: TCP + pinned `rustls` mTLS (`0.0.0.0:49210` default).
- **Untrusted Pairing v2 isolation**: Only `PairV2Submit`, `PairV2SasHello`, and `PairV2PollStatus` are accepted without an existing trusted peer cert; all other requests require a non-revoked pinned peer.
- **Trusted `PeerRequest` variants (Protocol v2 — `protocol_version: 2` enforced on all v2 RPCs)**:
  - Reachability & contract control plane: `Ping` → `Pong { protocol_version, available_capacity_bytes }`, `ProposeContract` → `ProposalRecorded`, `AcceptContract { protocol_version, contract_id, shared_layout_preview }` → `ContractAccepted`, `NotifyContractState { protocol_version, contract_id, state }` → `ContractStateAcknowledged`, `ReconcileContracts` (carries `protocol_version`, `sender_peer_port` for passive DHCP/port healing, `known_contracts`, `pending_proposals` for offline-target re-delivery, and optional `direct_link_credentials`; `ReconcileContractsResult` returns peer `contracts` with `shared_layout_preview`, optional `pending_refresh_requests`, and `direct_link_credentials`).
  - Ingestion, transfer & refresh: `BeginIngestionSession`, `OfferManifests` (flat `contract_id`, optional `refresh_request_id` + `replaces_archive_entry_id`), `StreamDelivery` (raw unencoded binary stream, 256 KiB buffers — preferred), `TransferChunk` (legacy base64/JSON chunk path kept for compatibility), `FinalizeDelivery`, `RequestContractRefresh` → `RefreshPlanReport` (ADR-0002 D5, strictly gated on `IncludeExisting`).
- **LAN Discovery (`src/discovery.rs`)**: UDP port `42024`, multicast `239.255.42.24:42024` + broadcast + unicast, magic `"orcsync-disc-v1"`, `Probe`/`Announce` carrying `{device_id, display_name, protocol_version, peer_port, cert_fingerprint_blake3}` (max 1024 bytes).

---

## 4. Android FFI & Native Channels

### C-ABI (`orcsync-core/src/ffi.rs` → `liborcsync_core.so`)
- `orcsync_core_init(data_dir, display_name, peer_bind) -> *mut c_char`
- `orcsync_core_init_android(data_dir, display_name, peer_bind, saf_addr, saf_token) -> *mut c_char` (idempotent if canonical `data_dir` matches active node; refreshes SAF bridge without duplicating Tokio runtime)
- `orcsync_core_execute_json(envelope_json) -> *mut c_char`
- `orcsync_core_poll_events(auth_token, after_seq, timeout_ms, max_events) -> *mut c_char` (blocking long-poll draining up to `max_events` `SequencedManagementEvent`s; wakes immediately with `closed: true` on shutdown)
- `orcsync_core_shutdown()`
- `orcsync_core_free_string(ptr)` — **Caller MUST free** every returned `*mut c_char`.

### Kotlin Channels (`orcsync-app/android/.../MainActivity.kt`)
- **MethodChannel `com.orcsync.app/platform`**: `getAppEnvironment`, `pickSafFolder` (optional `writable: true` for persisted `READ | WRITE` destination grants), `pickSafFiles` (`ACTION_OPEN_DOCUMENT` + `EXTRA_ALLOW_MULTIPLE` for one-time sends), `exportTextFile`, `exportBackupFile`, `pickBackupFile`, `shareFile`, `scanQrCode`, `setBackgroundSyncService`, `setMulticastLock`, `setWatchedSafUris`, `isIgnoringBatteryOptimizations`, `requestBackgroundPermissions`, `openFolder`, `openFolderDetailed` (`{opened, reason: opened|app_private_inaccessible|permission_denied|no_handler}`).
- **EventChannel `com.orcsync.app/network_events`**: emits `"wifi_connected"` (suppresses initial redundant launch callback if already on Wi-Fi) and `"wifi_lost"` (suppressed while Direct Link is active).
- **EventChannel `com.orcsync.app/source_hints`**: emits debounced (`2500ms`) SAF tree URI strings or `"media_store"` from `SourceChangeObserver.kt`.
- **MethodChannel `com.orcsync.app/wifi_direct`** (`WifiDirectManager.kt`, ADR-0005): `hasPermissions`, `requestPermissions`, `startDirectHost`, `stopDirectHost`, `joinDirectGroup`, `leaveDirectGroup`, `stopAll`, `getState`.
- **EventChannel `com.orcsync.app/wifi_direct_events`**: emits state maps `{state: idle|hosting|joining|connected|disconnected|error, role, ssid, passphrase, host_ip, local_ip, client_count, error}`.

### Loopback SAF HTTP Bridge (`SafBridgeServer.kt` ↔ `saf_bridge.rs`)
- Bind: `127.0.0.1:<ephemeral>`, auth header: `X-Orcsync-Saf-Token: <uuid>`.
- Source endpoints (**read-only**):
  - `GET /check?tree_uri=...` → `{"state":"available|permission_denied|unavailable","detail":"..."}`
  - `GET /list?tree_uri=...` → `{"outcome":"complete|...","entries":[{"document_uri","relative_path","filename","size_bytes","modified_ms"}]}`
  - `GET /stat?doc_uri=...&rel_path=...`
  - `GET /read?doc_uri=...&offset=<bytes>` → raw byte stream
- Target receiver endpoints (**read/write**, ADR-0003):
  - `GET /target/check?root_uri=...` → `{"state","writable","supports_rename","supports_move","available_bytes","detail"}`
  - `POST /target/resolve_subfolder?root_uri=...&name=...` → `{"document_uri","doc_id"}`
  - `GET /target/stat?root_uri=...&rel_path=...`
  - `GET /target/read?root_uri=...&rel_path=...&offset=<bytes>`
  - `POST /target/write?root_uri=...&rel_path=...&mime=...&atomic=...&fsync=...` (non-overwriting `409`, streaming body with `Content-Length`, `.orcsync_tmp_*` + `fd.sync()` + `renameDocument`)
  - `POST /target/move?root_uri=...&src_rel=...&dst_rel=...` (`200` / `409` / `501` fallback)
  - `DELETE /target/file?root_uri=...&rel_path=...` & `DELETE /target/empty_dir?root_uri=...&rel_path=...`

---

## 5. Core Domain Enums & Routing Template v2

### `RoutingRule` Template v2 Placeholders (`src/routing.rs`)
`{filename}`, `{stem}`, `{ext}`, `{rel_dir}`, `{category}`, `{yyyy}`, `{mm}`, `{dd}`, `{yyyy_mm}`, `{yyyy_mm_dd}`, `{peer_name}`, `{peer_id}`, `{sync_name}`, `{sync_id}` (max template length `512`; context components sanitized & capped at `64` bytes; reserved `.orcsync_internal` forbidden).

### Key Enums (`src/domain.rs`, serialized `snake_case`)
- **`ContractState`**: `proposed`, `active`, `paused`, `rejected`, `revoked`, `completed` (6 states: 5 continuous lifecycle states + `completed` terminal state for auto-completed one-time transfers; proposal expiry is evaluated lazily via `expires_at`)
- **`DeliveryState`**: `pending`, `offered`, `transferring`, `committed`, `deferred_metadata`, `suspended_user_action`, `failed_terminal`, `skipped_missing`
- **`SelectionStartMode`**: `include_existing` ("Existing & new files"), `from_activation` ("New files only")
- **`ErrorCode`**: `unauthorized`, `unsupported_capability`, `missing_permission`, `unavailable_source`, `invalid_metadata`, `source_changed`, `insufficient_space`, `contract_mismatch`, `peer_unavailable`, `integrity_failure`, `validation_error`, `not_found`, `conflict`, `revoked`, `cancelled`, `internal_failure`
- **`ScanOutcome`**: `complete`, `partial`, `unavailable`, `permission_denied`, `cancelled`
- **Publication states**: `receiving` → `verified` → `publishing` → `committed` / `failed`
