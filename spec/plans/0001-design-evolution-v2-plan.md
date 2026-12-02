# Implementation Plan: Orcsync Design Evolution (v2)

- **ADR Reference**: [ADR-0001](../adr/0001-design-evolution-v2.md)
- **Specs**: [core.md](../core.md), [app.md](../app.md)
- **UI Mockups**: [Mockup A (Approval & Icon Preset Cards)](../mockups/mockup-a-minimal-accept.png), [Mockup B (User-Owned Presets & Privacy Toggle)](../mockups/mockup-b-destination-presets.png), [Mockup C (Dedicated Preset & Rule Editor)](../mockups/mockup-c-progressive-two-step.png)
- **Date**: 2026-11-28
- **Strategy**: Deliver in 6 incremental, independently verifiable phases — starting with zero-protocol-break UX/storage improvements, then routing/presets/privacy, then single-step activation, and finally pairing `v2` and full LAN verification.

---

## Phase 1: Terminology Cleanup, Large File Limits & Simplified Received Destinations (`D1`, `D8`, `D9`)

*Goal: Immediate UX wins with zero breaking peer-protocol changes.*

### 1.1 `orcsync-core` Changes
- **Raise large-file defaults (`orcsync-core/src/contracts.rs`, `src/archive.rs`)**:
  - Increase default `TargetCapabilities.max_transfer_bytes` from `50 GiB` to `100 GiB` (configurable via node settings; keep `u64` streaming throughout).
  - Support `Option<u64>` (where `None` = unlimited up to target's `max_transfer_bytes`) for `max_accepted_file_bytes` while remaining backward-compatible with explicit numeric values.
- **Per-sync received destination summaries (`orcsync-core/src/persistence.rs`, `src/archive.rs`, `src/management.rs`)**:
  - Track per-contract latest completed receiving session metrics (`last_sync_added_files`, `last_sync_at`) in SQLite whenever a transfer session commits entries.
  - Add management query `query_received_destination_summaries` returning, for each receiving contract:
    - `contract_id`, `sync_name`, `source_device_id`, `source_device_name`
    - `destination_root` (resolved local path)
    - `total_files` (total committed entries for this contract)
    - `last_sync_added_files` (entries committed during the most recent transfer session)
    - `last_sync_at` (ISO-8601 timestamp of last received commit)
- **Tests**: Unit & SQLite tests verifying `last_sync_added_files` resets accurately across consecutive sync sessions (including a session with 0 new files vs. N new files) and verifying >10 GB `u64` acceptance bounds.

### 1.2 `orcsync-app` Changes
- **Purge "Archive" terminology (`orcsync-app/lib/screens/*.dart`, `lib/widgets/*.dart`, `lib/models/*.dart`)**:
  - Replace all user-facing strings: `Archive` → `Received`, `Archive Folder` / `Archive Root` → `Destination Folder` / `Save to`, `Archived files` → `Received files` / `Saved files`, and `Contract` (UI labels) → `Sync` / `Share`.
  - Update Settings storage safety disclosure per `spec/app.md` §4.5.
- **Expand file-size limit options (`new_sync_wizard.dart`, `approve_contract_screen.dart`, shared size-picker widget)**:
  - Provide built-in choices: **`500 MB`**, **`2 GB`**, **`10 GB`**, **`50 GB`**, **`100 GB`**, **`Unlimited`** *(default)*, plus a custom numeric MB/GB input field.
- **Simplify `FilesScreen` (`orcsync-app/lib/screens/files_screen.dart`)**:
  - Rename second segment to **`Received`**.
  - Replace the flat per-file listing with **one card per receiving sync destination** powered by `query_received_destination_summaries`:
    - Sync name & peer name
    - Local destination folder path
    - Summary stats: `<total> files • +<N> last sync` (or `No new files last sync`) + last sync time
    - **`Open Folder`** button launching the directory in the OS file explorer.
  - In **`My Folders`**, keep folder-level summary cards (`Scan` + **`Open Folder`** button) without forcing an in-app full-file browser.
  - Also add **`Open Folder`** next to the receiver's destination path on `ContractDetailScreen`.
- **External file explorer helper (`orcsync-app/lib/services/platform_io_service.dart` + Android native channel)**:
  - Implement `openDirectoryInFileExplorer(String path)`:
    - Linux: `Process.start('xdg-open', [path])`
    - macOS: `Process.start('open', [path])`
    - Windows: `Process.start('explorer', [path])`
    - Android: MethodChannel launching native Documents/File Manager intent (`ACTION_VIEW` with `DocumentsContract` / `FileProvider` or graceful user message if path is app-private).
- **Verification**: Run `cargo test` in `orcsync-core`, `flutter test` in `orcsync-app`, and grep `orcsync-app/lib` UI strings to confirm zero user-facing occurrences of `"Archive"`.

---

## Phase 2: Customizable File-Type Registry & Routing Template v2 (`D6`, `D7`)

*Goal: Enable user-managed extension/MIME categories and `{peer_name}` / `{sync_name}` variables in folders and filenames.*

### 2.1 `orcsync-core` Changes
- **SQLite migration (`orcsync-core/src/persistence.rs`)**:
  - Create `file_type_mappings` table (`category_name PRIMARY KEY`, `extensions_json`, `mime_types_json`, `is_system_fallback`, `sort_order`, `updated_at`).
  - Seed default mappings on fresh DB / migration: `PHOTO`, `VIDEO`, `AUDIO`, `DOCUMENT`, and `OTHER` (fallback).
- **Management API (`orcsync-core/src/management.rs`)**:
  - Add commands:
    - `list_file_type_mappings`
    - `upsert_file_type_mapping` (validates path-safe category label, normalizes lowercase extensions without dots, normalizes MIME types/wildcards, detects duplicate conflicts or applies explicit reassignment)
    - `delete_file_type_mapping` (disallows deleting `OTHER` fallback)
    - `restore_default_file_type_mappings`
- **Routing engine v2 (`orcsync-core/src/routing.rs`, `src/archive.rs`)**:
  - Bump `CURRENT_ROUTING_TEMPLATE_VERSION` to `2` while accepting both version `1` and `2` rules.
  - Add `RoutingContext<'a>`: `{ peer_name: &'a str, peer_id: &'a str, sync_name: &'a str, sync_id: &'a str }`.
  - Add placeholders `{peer_name}`, `{peer_id}`, `{sync_name}`, `{sync_id}` usable in **both directory segments and filenames**.
  - Implement deterministic `sanitize_context_component(value, fallback_id)` (replaces `/`, `\`, NUL/control chars, `<>:"|?*` with `_`; rejects/collapses `..`; trims leading/trailing spaces & dots; bounds byte length to 64; prefixes platform-reserved names; falls back to `peer_id`/`sync_id` if empty).
  - Update `classify_category()` to evaluate in deterministic order:
    1. Rule/preset-specific override
    2. Device-local `file_type_mappings`: exact extension → exact MIME (`ExtractedMetadata.detected_mime` or provider MIME) → wildcard MIME prefix (`image/*`, `video/*`, etc.)
    3. Fallback `OTHER`
  - Update `preview_routing` management query to accept `peer_name`, `peer_id`, `sync_name`, `sync_id`, and optional multi-sample batch preview.
- **Tests**: Unit tests for `{peer_name}` / `{sync_name}` in folder and filename positions (`{stem}_{peer_name}.{ext}`, `{peer_name}_{filename}`), adversarial peer/sync names (`../evil`, `CON`, empty/emoji/long Unicode), extension vs. exact MIME vs. wildcard MIME precedence, and immutability of already-committed paths.

### 2.2 `orcsync-app` Changes
- **Backend & Models (`orcsync_backend.dart`, `orcsync_models.dart`, `app_controller.dart`)**:
  - Add typed `FileTypeMapping` model and backend methods for listing, saving, deleting, and restoring file-type mappings.
- **New `FileTypesScreen` (`orcsync-app/lib/screens/file_types_screen.dart`)**:
  - Accessible from `SettingsScreen → File Types` (and linked from the Preset Editor).
  - Lists all configured file types (`PHOTO`, `VIDEO`, `AUDIO`, `DOCUMENT`, custom types, plus locked `OTHER` fallback).
  - Add/edit dialog/sheet for category name, extension tag chips (e.g., `cr3`, `dng`, `heic`), and MIME type/wildcard tag chips (e.g., `image/*`, `application/pdf`).
  - Shows inline warning with one-tap reassign if an extension or exact MIME type already belongs to another category.
  - Includes **`Restore Defaults`** action with confirmation.
- **Verification**: `cargo test` + `flutter test` covering CRUD, MIME/extension classification, and routing previews.

---

## Phase 3: Receiver Storage Privacy, Organization Presets & Approval UX Redesign (`D4`, `D5`)

*Goal: Keep receiver paths/layouts private by default, retire ghost suggestion chips, and deliver the Mockup A + B + C approval & preset editing experience.*

### 3.1 `orcsync-core` Changes
- **SQLite migration (`orcsync-core/src/persistence.rs`)**:
  - Create `organization_presets` table (`id PRIMARY KEY`, `name`, `icon_key`, `default_destination_root`, `routing_rule_json`, `max_accepted_file_bytes`, `sort_order`, `created_at`, `updated_at`) and seed starter presets:
    1. `Keep Folders` (`folder_copy`, `{rel_dir}/{filename}`)
    2. `By Date` (`calendar_month`, `{yyyy}/{yyyy}-{mm}/{filename}`)
    3. `Type & Date` (`perm_media`, `{category}/{yyyy}-{mm}/{filename}`)
    4. `By Sender & Date` (`group`, `{peer_name}/{yyyy}-{mm}/{filename}`)
  - Create `contract_local_routing_policies` table (`contract_id`, `mapping_id`, `preset_id`, `routing_rule_json`, `share_layout_preview_with_sender` INTEGER DEFAULT 0, `updated_at`).
  - Automatically migrate existing contracts' `routing_rule` records into `contract_local_routing_policies` so existing installations keep working seamlessly.
- **Bilateral contract privacy split (`orcsync-core/src/contracts.rs`, `src/protocol.rs`, `src/archive.rs`)**:
  - Bump contract schema version to `2`.
  - Remove `routing_rule` from `TargetMappingTerms` and `ContractDocument.canonical_digest`.
  - Retain only shared bilateral terms in `TargetMappingTerms`: `mapping_id`, `max_accepted_file_bytes` (`Option<u64>`), `required_atomic_visibility`, `required_power_loss_durability`.
  - Read target routing rules exclusively from `contract_local_routing_policies` during delivery ingestion (`src/archive.rs`).
  - Support optional non-binding `shared_layout_preview: Option<String>` sent on approval/status only when `share_layout_preview_with_sender == true` (strictly excluded from `canonical_digest`).
- **Management API (`orcsync-core/src/management.rs`)**:
  - Preset CRUD: `list_organization_presets`, `upsert_organization_preset`, `delete_organization_preset`, `restore_default_organization_presets`.
  - Local routing update: `update_local_contract_routing_policy` (allows changing destination root, routing rule/preset, or `share_layout_preview_with_sender` locally for *future* incoming files without revoking or creating a new bilateral revision).
  - Update `target_approve_contract` to persist the receiver's private local routing policy alongside bilateral acceptance terms.
- **Tests**: Verify `canonical_digest` does not change when local routing rule changes; verify sender never receives receiver paths/templates when `share_layout_preview_with_sender == false`; verify local policy change applies only to subsequent deliveries and leaves existing committed files untouched.

### 3.2 `orcsync-app` Changes
- **Retire `ContractSuggestionCache` for target routing**:
  - Remove `contract_suggestion_cache.dart` (or reduce to lightweight local preference for source start-mode/rename defaults only) so deleted/revoked contracts never resurface as suggestion chips.
- **Shared widgets (`orcsync-app/lib/widgets/preset_cards.dart`, `token_pills.dart`)**:
  - Reusable **Preset Icon Card** grid/row (Mockup A visual style: Material icon badge, title, concise subtitle, selected highlight border).
  - Curated Material icon registry (`folder_copy`, `calendar_month`, `perm_media`, `group`, `photo_camera`, `movie`, `audiotrack`, `description`, `inventory_2`, `star`, `home`, `work`, `favorite`, `sd_storage`).
  - Quick-insert **Template Token Pills** (`{filename}`, `{stem}`, `{ext}`, `{rel_dir}`, `{category}`, `{yyyy}`, `{mm}`, `{dd}`, `{yyyy_mm}`, `{peer_name}`, `{peer_id}`, `{sync_name}`, `{sync_id}`, `{digest8}`).
- **Redesign `ApproveContractScreen` (`orcsync-app/lib/screens/approve_contract_screen.dart`)** *(reference: [Mockup A](../mockups/mockup-a-minimal-accept.png) + [Mockup B](../mockups/mockup-b-destination-presets.png))*:
  - Implement clean 2-card Mockup A + B layout:
    - Card 1: Compact Incoming Share Summary.
    - Card 2: `Save to` row (auto-suggested `<Default Received Folder>/<Sync Name>` + `Change`), visual **Preset Icon Cards** from user's saved presets, single-line live preview, privacy lock callout, `Customize…` link to `PresetEditorScreen`, and collapsed `More options` (max accepted file size up to `100 GB` / `Unlimited` + custom; OFF-by-default `Share folder layout preview with sender` toggle).
  - Sticky bottom bar: `Decline` / `Accept & Start`.
- **New `PresetEditorScreen` (`orcsync-app/lib/screens/preset_editor_screen.dart`)** *(reference: [Mockup C — Screen 2](../mockups/mockup-c-progressive-two-step.png))*:
  - Spacious dedicated view for editing a saved preset or customizing a single sync (with `Save as reusable preset` toggle).
  - Preset name & icon picker, optional default destination folder, template input + token pills + filename conflict tips, live multi-sample preview (photo, video, doc, missing-date file), timezone selector, missing-date fallback, max accepted file size, and shortcut button to `FileTypesScreen`.
- **New `PresetsManagementScreen` (`orcsync-app/lib/screens/presets_management_screen.dart`)**:
  - Accessible from `SettingsScreen → Organization Presets`.
  - List all presets with icon, name, template summary; create, edit, duplicate, delete, and `Restore Default Presets`.
- **Update `ContractDetailScreen` (`sync_screen.dart`)**:
  - Sender side shows `"Organized privately by <Peer>"` unless receiver explicitly opted into sharing a preview.
  - Receiver side shows `Save to` (with `Open Folder`), active preset/rule, `Edit Destination & Rules` (opens `PresetEditorScreen` in local-contract mode), and the `Share layout preview with sender` switch.
- **Verification**: `cargo test` + `flutter test` + manual UI check on both narrow mobile width (360dp) and wide desktop layout.

---

## Phase 4: Single-Step Contract Activation & Proposal Expiry (`D3`)

*Goal: Eliminate redundant uploader double-approval while preserving full consent and downgrade protection.*

### 4.1 `orcsync-core` Changes
- **Proposal expiry & expectations (`orcsync-core/src/contracts.rs`, `src/persistence.rs`)**:
  - Add `expires_at: String` (default `now + 7 days`) to `ContractDocument` / proposal creation.
  - Add optional `SourceExpectations` (minimum durability / optional minimum accepted size) to source proposal metadata.
  - Add `NeedsConfirmation` and `Expired` to `ContractStatus`.
- **Target-pushed approval & automatic `ActivateAck` (`orcsync-core/src/protocol.rs`, `src/management.rs`)**:
  - When target runs `target_approve_contract`, immediately attempt to push `TargetApproval` to source over mTLS (non-fatal if source is offline — source reconciles automatically on next foreground/refresh/reconnect).
  - Implement incoming `TargetApproval` handler on source:
    1. Verify `contract_id`, `revision`, device IDs, and `source_mappings` match source's stored proposal bit-for-bit.
    2. Verify local status is `Proposed` and `now < expires_at` (otherwise reject or mark `Expired`).
    3. Compare target's acceptance terms (`max_accepted_file_bytes`, durability guarantees) against source expectations.
    4. **Match (fast path)**: Persist source confirmation, transition to `Active`, and return/send `ActivateAck` automatically.
    5. **Downgrade / counter-proposal**: Transition to `NeedsConfirmation` and wait for explicit user confirmation via `confirm_contract_revision`.
  - Target persists `ActivateAck` and transitions to `Active`.
- **Tests**: Integration tests for (a) happy-path single-step activation with push, (b) source-offline reconnect reconciliation auto-activation, (c) tampered `source_mappings` rejection, (d) expired proposal rejection, and (e) downgraded `max_accepted_file_bytes` triggering `NeedsConfirmation`.

### 4.2 `orcsync-app` Changes
- **Update `NewSyncWizard` (`new_sync_wizard.dart`)**:
  - Add optional `Invite expires in` selector under `More options` (`24 hours`, `7 days` default, `30 days`).
  - Rename primary CTA to `Send Invite`.
- **Update `SyncScreen` (`sync_screen.dart`, `app_controller.dart`)**:
  - Remove the mandatory Step 3 `Review & Activate` flow for normal approvals; show a clean dismissible notification/snackbar when a peer accepts and activates automatically (*"Home PC accepted 'Camera' — ready to sync"*).
  - Show `Needs Confirmation` badge + `Review & Confirm` dialog **only** when the receiver counter-proposed narrower limits/guarantees.
  - Show `Expired` badge with `Delete` CTA for timed-out proposals.
- **Verification**: `cargo test` + `flutter test` + desktop-to-desktop automated activation test.

---

## Phase 5: Ergonomic Device Pairing Protocol `v2` (`D2`)

*Goal: Effortless single-scan Phone ↔ Desktop pairing and zero-copy-paste LAN pairing for Linux ↔ Linux.*

### 5.1 `orcsync-core` Changes
- **Ephemeral pairing session manager (`orcsync-core/src/identity.rs`)**:
  - Define `PairingOfferV2 { version: 2, endpoint_addr, device_name, cert_fingerprint_blake3, pairing_token_b64 }`.
  - Generate 128-bit CSPRNG `pairing_token` held **in memory only** with 5-minute TTL, single-use flag, and explicit `cancel_pairing_session` when the Pair UI closes.
  - Compute `HMAC-BLAKE3(token, "orcsync-pair-v2" || host_fp || scanner_fp)` helper and constant-time verification.
  - Implement 6-digit SAS derivation: `BLAKE3("orcsync-sas-v2" || sort(fp_a, fp_b))` formatted as `NNN • NNN` (plus grouped 12-hex verification code).
- **Unauthenticated pairing TLS endpoints (`orcsync-core/src/protocol.rs`, `src/management.rs`)**:
  - Add dedicated pairing handshake route on the peer TLS listener (strictly isolated from authenticated mTLS sync endpoints; grants zero access to sync/contract APIs):
    1. **QR Channel-Bound Pairing (`/pair/v2/submit`)**: Scanner verifies host TLS cert matches `cert_fp` from QR, sends client cert + `device_name` + `proof`. Host verifies `proof`, **immediately burns `token`**, and queues a pending incoming trust request for 1-click host approval (`list_pending_pairing_requests`, `approve_pending_pairing`, `reject_pending_pairing`). Scanner polls/awaits host decision and persists host's pinned cert upon approval.
    2. **LAN Discovery SAS Pairing (`/pair/v2/sas`)**: Initiator connects to LAN-discovered peer over ephemeral TLS, exchanges device names & certs, both sides compute identical 6-digit SAS and display `Codes Match — Trust Device`; mutual trust persists only when both approve.
  - Keep `v1` invite decoding during transition window if needed.
- **Tests**: Unit & loopback TLS tests for valid `v2` QR pairing, wrong-token rejection, replay attempt rejection after token burn, expired token rejection, wrong-`cert_fp` MitM detection, host rejection, and SAS symmetry across both peers.

### 5.2 `orcsync-app` Changes
- **Update `PairingInviteCodec` (`orcsync-app/lib/models/pairing_invite_codec.dart`)**:
  - Encode compact `orcsync://pair?v=2&...` URI (~100–130 chars, zero PEM).
  - Decode `v2` (and optionally `v1` fallback).
- **Update `PairDeviceScreen` (`orcsync-app/lib/screens/devices_screen.dart`)**:
  - **`Show My QR` tab**: Displays crisp low-density `v2` QR, 5-minute countdown/refresh button, short verification code, `Copy Compact Invite` (~110 chars), and an inline **Incoming Pairing Request** card (`[Device Name] wants to pair • Code XXXX` → **`Trust Device`** / **`Reject`**).
  - **`Add Device` tab**:
    - Android: **`Scan QR Code`** → verifies host cert, sends proof, displays *"Waiting for [Host] to click Trust…"* → auto-completes once host confirms.
    - Desktop / All: **`Nearby on LAN`** list → tap peer → side-by-side **6-digit verification code (SAS)** confirmation on both devices.
    - Fallback: **`Paste Compact Invite`** input.
- **Verification**: `cargo test`, `flutter test`, and rebuild Android native library (`liborcsync_core.so`).

---

## Phase 6: End-to-End Integration, Builds & Real-LAN Verification

1. **Full automated suites**:
   - `cargo test` in `orcsync-core` (unit, migration, routing v2, contract privacy/auto-activation, pairing v2 TLS tests).
   - `flutter analyze` and `flutter test` in `orcsync-app`.
2. **Cross-platform builds**:
   - Build Linux `orcsync-daemon` + `orcsync-app` desktop binary.
   - Build Android `liborcsync_core.so` (`arm64-v8a` / `x86_64`) + Android APK.
3. **Real LAN Acceptance Run** (executing every item in [spec/app.md §10](../app.md#10-real-lan-test-acceptance-checklist)):
   - Ubuntu ↔ Android one-way QR pairing + 1-click trust.
   - Ubuntu ↔ Ubuntu `Nearby on LAN` + 6-digit SAS pairing.
   - Sync proposal → clean preset icon card approval → automatic activation without uploader double-approval → sender privacy verified.
   - Custom preset with custom icon + `{peer_name}_{filename}` template + custom File Type (extension & MIME) verified on real transferred files.
   - Large file transfer (>2 GB video) verified with streaming progress and zero excessive memory growth.
   - `Files → Received` verified showing per-sync destination cards (`total files`, `+N last sync`) and launching the OS file explorer via **`Open Folder`**.
   - Zero occurrences of `"Archive"` in UI copy; logs export verified on both Android and Ubuntu.
