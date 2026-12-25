# ADR-0009: Clean-Cut Protocol v2 & Simplified Contract State Machine

- **Status**: Accepted
- **Date**: 2026-12-25
- **Supersedes (in part)**: Bilateral 4-step contract negotiation, `ReceivingCapabilityManifest`, multi-mapping `MappingId`, immutable contract revisions, and RFC 8785 canonical JSON contract digests from `spec/core.md` v1 / ADR-0001.

---

## Context

Orcsync's original v1 contract engine was designed for a hypothetical multi-vendor ecosystem with heterogeneous durability guarantees, multi-folder bundles per contract, immutable renegotiated revisions, and signed-style canonical JSON blobs verified on every SQLite read and RPC.

In practice, after ADR-0001 through ADR-0008:
1. **1 sync = 1 folder** everywhere in core and UI (`source_mappings.first()`).
2. **Receiver routing policies are strictly local** (ADR-0001 D4, ADR-0006), so `revision` never increments past `1`.
3. **Every node is first-party Orcsync** advertising identical hardcoded `ReceivingCapabilityManifest` defaults.
4. **All peer traffic runs over certificate-pinned mTLS** and SQLite is local single-user storage, making RFC 8785 `document_json` / `canonical_digest` tamper-checks pure ceremony.
5. **`TargetApproved` and `NeedsConfirmation`** exist only for a 4-step handshake and capability-downgrade flow that the UI never triggers.

Because users control all of their own Orcsync devices, a clean-cut **Protocol v2** (`CURRENT_PROTOCOL_VERSION = 2`) removes this dead weight cleanly across Rust core, wire framing, Management IPC, and Flutter.

---

## Decisions

### D1: Protocol Version 2 & Lean Peer Ping
- Bump `CURRENT_PROTOCOL_VERSION` from `1` to `2`.
- Reject peer contract, reconciliation, and ingestion frames carrying a mismatched `protocol_version` with `ErrorCode::UnsupportedCapability` and a clear upgrade hint.
- Replace `PeerRequest::GetCapabilities` / `PeerResponse::Capabilities` (`ReceivingCapabilityManifest`, `TargetOperationalStatus`, `DurabilityGuarantee`, `revalidate_contracts_against_capabilities`) with `PeerRequest::Ping` → `PeerResponse::Pong { device_id, protocol_version, available_capacity_bytes }`.
- Replace `ManagementRequest::QueryPeerCapabilities` with `ManagementRequest::PingPeer`.

### D2: Lean 5-State Lifecycle & 1-Round-Trip, 2-Step Handshake
Reduce `ContractState` from 9 states to 5:
- `proposed` — Sender created an invite; waiting for receiver approval (expiry is evaluated lazily via `expires_at < now`, not persisted as a separate state).
- `active` — Accepted by receiver; transfers are permitted.
- `paused` — Temporarily paused locally; resumable without renegotiation.
- `rejected` — Declined by receiver (terminal; deletable).
- `revoked` — Permanently stopped by either party (terminal; deletable with tombstone).

Deleted states: `target_approved`, `needs_confirmation`, `expired` (now derived), `suspended_capability_loss`.

**2-step handshake**:
1. **Source proposes**: Persists `ContractRecord` in `proposed` state and sends `PeerRequest::SubmitContractProposal { proposal }`.
2. **Target accepts**: Receiver picks destination folder, organization rule, collision policy, and optional local `max_accepted_file_bytes`, persists private local binding/policy, transitions **directly to `active`**, and pushes `PeerRequest::AcceptContract { protocol_version, contract_id, shared_layout_preview }`.
   - Source receives `AcceptContract`, verifies not expired, transitions directly to `active`, captures `FromActivation` baseline if needed, and replies `PeerResponse::ContractAccepted`.
   - If Source was offline when Target accepted, `ReconcileContracts` carries `ContractStateSummary { contract_id, state: Active, shared_layout_preview }` and activates Source automatically in a single round trip.
   - If Target was offline when Source proposed, `ReconcileContracts` detects outgoing `proposed` contracts absent on Target and re-delivers `SubmitContractProposal`.

Deleted commands/wire frames: `FetchContractRevision`, `ConfirmContractRevision`, `PushTargetApproval`, `SourceConfirmContract`, `TargetActivateConfirmedContract`, `SyncAndConfirmContractWithPeer`, `FetchPeerContractRevision`.

### D3: Flat Single-Folder Contract Model (No `MappingId`, No `revision`, No `document_json`)
- Replace `ContractDocument` + `SourceMappingOffer` + `TargetMappingTerms` + `StoredContractRevision` with flat `ContractProposal` (wire) and `ContractRecord` (storage/IPC):
  - `contract_id: ContractId` (sole primary key)
  - `protocol_version: u32`
  - `source_device_id: DeviceId`, `target_device_id: DeviceId`
  - `label: String`
  - `selection_start_mode: SelectionStartMode` (`include_existing` | `from_activation`)
  - `rename_policy: RenameHandlingPolicy`
  - `include_extensions: Vec<String>`
  - `max_file_bytes: Option<u64>`
  - `expires_at: Option<DateTime<Utc>>`
  - `state: ContractState`
  - `source_approved_at`, `target_approved_at`, `activated_at_seq_no`, `updated_at`
  - `shared_layout_preview: Option<String>` (opt-in non-binding preview sent by receiver)
  - `local_alias: Option<String>` (joined from `contract_aliases`)
- Move `max_accepted_file_bytes: Option<u64>` into receiver-local `ContractLocalRoutingPolicyRecord`.
- Remove `MappingId`, `revision`, `document_json`, `document_digest`, `canonical_json_string`, `canonical_json_digest`, and `DurabilityGuarantee` from domain, wire, IPC, and Flutter types.
- `TargetAdapter` implementations always perform atomic, durable, read-back-verified publication according to platform capability without per-contract guarantee negotiation.

### D4: Append-Only SQLite Migration v12 (Zero Data Loss)
- Append `MigrationStep` v12 (`0012_protocol_v2_flat_contracts`) creating normalized tables:
  - `contracts` (`contract_id TEXT PRIMARY KEY`, flat columns)
  - `contract_bindings` (`contract_id TEXT PRIMARY KEY`, `source_collection_id`, `target_endpoint_id`, `updated_at`)
  - `contract_local_policies` (`contract_id TEXT PRIMARY KEY`, `preset_id`, `routing_rule_json`, `share_layout_preview_with_sender`, `collision_policy`, `max_accepted_file_bytes`, `updated_at`)
  - `contract_tombstones_v2` (`contract_id TEXT PRIMARY KEY`, `source_device_id`, `target_device_id`, `terminal_state`, `recorded_at`)
- Backfill all rows from legacy `contract_revisions`, `contract_local_bindings`, `contract_local_routing_policies`, and `contract_tombstones` in-place during migration:
  - `target_approved` → `active`
  - `needs_confirmation` → `proposed`
  - `suspended_capability_loss` → `paused`
  - `expired` → `proposed` with `expires_at = COALESCE(expires_at, updated_at)`
- Historical ledger tables (`deliveries`, `archive_entries`, `target_staging_publications`, `contract_storage_policy_history`, `contract_activation_baselines`, `contract_refresh_requests`, `contract_refresh_items`) retain their existing SQLite table structure so zero historical data is rewritten; Rust queries filter by `contract_id` only and bind constant defaults (`1`, `'default'`, `''`) into legacy NOT NULL columns on insert.
