# Implementation Plan — ADR-0007: Tactile v3 Design System, 3-Tab Spatial Information Architecture & Full-Page Device Management

- **ADR**: [0007-tactile-v3-design-system-and-spatial-ia.md](../adr/0007-tactile-v3-design-system-and-spatial-ia.md)
- **Visual Reference**: [orcsync-tactile-v3.html](../mockups/orcsync-tactile-v3.html)
- **Scope**: Flutter UI, theme tokens, reusable tactile widget primitives, 3-tab spatial shell, screen redesigns, ADR-0006 UI controls, spec & test modernization (`orcsync-app/`, `spec/app.md`, docs). Core Rust APIs (`QuerySyncFeed`, `DismissFeedEvent`, `AcknowledgeMissingEntries`, `SetPeerAlias`, `CollisionPolicy`, cycle-prevention) are already implemented and generated in `wire_models.g.dart` / `orcsync_api_client.g.dart`.
- **Non-Negotiable Invariants**:
  - Always import `package:material_ui/material_ui.dart` (never `package:flutter/material.dart`).
  - Zero occurrences of `"Archive"` in user-facing UI copy or error messages (ADR-0001 D1).
  - Minimum `48dp` interactive touch targets across mobile controls.
  - Responsive shell: `<800dp` bottom `NavigationBar`, `>=800dp` `NavigationRail` + centered `maxWidth: 760dp` body.
  - Preserve local-first startup, refresh coalescing, Android Wi-Fi Direct banner/controls (gated behind `isDirectLinkSupported`), SAF receiver storage guarantees (ADR-0003), and battery lifecycle rules.
- **Verification Gate**: `cd orcsync-app && flutter analyze && flutter test` after each phase, and `make check` at final sign-off.

---

## Phase Overview

| Phase | Scope | Key Deliverables & Verification |
| --- | --- | --- |
| **Phase 1** | Tactile v3 Theme Tokens, `ThemeMode` Persistence, ADR-0006 Model Wrappers & Primitive Library | `lib/theme/orcsync_theme.dart` (`OrcThemeTokens` dark/light), `lib/widgets/tactile/` (`OrcCard`, `OrcWell`, `OrcButton`, `OrcIconButton`, `OrcStatusLed`, `OrcPill`, `OrcSegmentedControl`, `OrcSwitch`, `OrcProgressBar`, `OrcDirectionLegend`, `OrcDayDivider`), `ThemeMode.dark` default + persistence in `AppController`, `TrustedPeerModel.localAlias`/`effectiveDisplayName`, `ContractLocalPolicyModel.collisionPolicy`, `SyncFeedEventModel`. |
| **Phase 2** | 3-Tab Spatial Shell (`Devices \| Sync \| Folders`) & Settings Hub | Update `HomeShell` to 3 tabs (center `Sync` default, contextual FAB per tab, cross-tab device jump callback, Android Direct Link banner preserved). Restyle `SettingsScreen` with Tactile v3 sections: **This Device** (display name, LAN address + mTLS LED, copyable device ID), **Sync Behavior**, **Storage & Organization**, **Appearance** (Dark/Light/System), and **Diagnostics** (**Diagnostic Logs** → `LogsScreen`). |
| **Phase 3** | Left Tab: Collapsible `DevicesScreen` & Full-Page `DeviceDetailScreen` | Wire `AppController.setPeerAlias(...)`. Replace `PeerDetailSheet` with full-page `DeviceDetailScreen` (Identity & Alias editing + ADR-0002 migration prompt, Connectivity & Android Direct Link, Synced Folders, Trust & Danger Zone). Upgrade `DevicesScreen` to collapsible tactile peer accordions with directional rule sub-rows and default expansion heuristics. |
| **Phase 4** | Center Tab: Chat-Aligned Lazy Sync Feed (`SyncScreen`) | Wire `AppController` cursor-paginated feed state (`refreshSyncFeed`, `loadMoreSyncFeed`, `dismissFeedEvent`, `activeFeedFilter`, `openFeedAttentionCount`). Redesign `SyncScreen`: remove top host/Sync-All strip, add direction legend + attention filter pill, pinned live transfer/migration cards, day-divided chat-aligned persistent feed cards for all core `event_kind` archetypes, infinite/manual pagination, and empty state. |
| **Phase 5** | Right Tab: Directional `FoldersScreen` & Secondary Flows (ADR-0006 Controls) | Replace `FilesScreen` with directional `FoldersScreen` (`All / Receiving / Sending` segmented control, Default save root indicator, chat-aligned Receiving/Sending cards, collapsible `Ready to Share` footer). Add `CollisionPolicyPicker` with live filename preview to `ApproveContractScreen` and `ContractDetailScreen`. Wire inline same-peer cycle-overlap error cards & cross-peer relay info banners in `NewSyncWizardScreen`, `ApproveContractScreen`, and `ContractDetailScreen`. |
| **Phase 6** | Spec, Docs & Test Modernization | Update `FakeOrcsyncBackend` for ADR-0006 feed/alias/collision commands; migrate existing widget tests to 3-tab IA & `DeviceDetailScreen`/`FoldersScreen`; add `test/tactile_v3_spatial_ia_test.dart` covering dark/light theme, `<800dp`/`>=800dp` layout, lazy feed pagination, alias + reorganization prompt, folders filter, and collision picker; update `spec/app.md`, ADR-0007 status, `AGENTS.md`, `docs/agent/*.md`, and `CHANGELOG.md`; run full `make check`. |

---

## Phase 1: Tactile v3 Theme, Models & Primitive Library

### Files to Create / Modify
- `orcsync-app/lib/theme/orcsync_theme.dart` *(new)*:
  - `OrcThemeTokens extends ThemeExtension<OrcThemeTokens>` implementing every Dark (default) and Light token from ADR-0007 D2 / `orcsync-tactile-v3.html`:
    - Surfaces: `scaffoldBg`, `appBarBg`, `railBg`, `cardTop`, `cardBottom`, `cardInTop`, `cardInBottom`, `cardOutTop`, `cardOutBottom`, `wellBg`, `wellDeepBg`
    - Borders & bevels: `borderSubtle`, `borderStrong`, `bevelHighlight`, `bevelHighlightStrong`
    - Text: `textPrimary`, `textSecondary`, `textMuted`
    - Semantic palettes: Armor Olive (`oliveTop`, `oliveMid`, `oliveBot`, `oliveLip`, `oliveTint`, `oliveBorder`, `oliveText`), Forged Amber (`amberTop`, `amberMid`, `amberBot`, `amberLip`, `amberTint`, `amberBorder`, `amberText`, `amberOn`), Neutral Steel (`steelTop`, `steelBot`, `steelLip`, `steelBorder`), Status LEDs & danger (`statusGreen`, `statusGreenTint`, `statusAmber`, `statusRed`, `statusRedTint`, `statusRedBorder`, `statusRedTop`, `statusRedBot`, `statusRedLip`).
  - `OrcTheme.dark()` and `OrcTheme.light()` building complete `ThemeData` with `ColorScheme`, `OrcThemeTokens` extension, and clean component themes.
  - `OrcTypography.mono(...)` helper applying monospace font fallback + `FontFeature.tabularFigures()`.
  - `BuildContext.orc` extension getter with safe dark fallback.
- `orcsync-app/lib/widgets/tactile/tactile_widgets.dart` *(new)*:
  - `OrcCard` (`OrcCardTone`: `neutral`, `incoming`, `outgoing`, `attention`, `error`; linear gradient, hairline border, top bevel highlight, grounded lip shadow, `borderRadius: 12`).
  - `OrcWell` (recessed monospace/path container, `borderRadius: 8`, `deep: bool`).
  - `OrcButton` (`OrcButtonVariant`: `primary`, `olive`, `steel`, `outline`, `danger`; `OrcButtonSize`: `md`, `sm`, `xs`; animated 1.5px press depression; minimum `48dp` touch target via `MaterialTapTargetSize` / `ConstrainedBox` tap zone).
  - `OrcIconButton` (compact 34dp tactile visual frame with 48dp accessible hit area).
  - `OrcStatusLed` (`OrcLedColor`: `green`, `amber`, `red`, `muted`; 9dp radial gradient + specular highlight + soft glow).
  - `OrcPill` (`OrcPillTone`: `green`, `amber`, `olive`, `red`, `muted`; compact bordered status/direction chip).
  - `OrcSegmentedControl<T>` (recessed well track with beveled Armor Olive selected pill).
  - `OrcSwitch` (recessed track + metallic/amber thumb + 48dp touch target).
  - `OrcProgressBar` (recessed deep track + beveled Forged Amber fill with subtle diagonal/vertical segments).
  - `OrcDirectionLegend` & `OrcDayDivider`.
- `orcsync-app/lib/models/orcsync_models.dart`:
  - Add `localAlias` & `effectiveDisplayName` to `TrustedPeerModel.fromDto`.
  - Add `collisionPolicy` (`CollisionPolicyDto`, default `addTimestamp`) to `ContractLocalPolicyModel.fromDto`.
  - Add `SyncFeedEventModel` (wrapping `SyncFeedEventRecordDto` + lazy JSON `payload` getter) and `PeerAliasUpdateResult` (wrapping `PeerAliasUpdatedResponseDto`).
- `orcsync-app/lib/state/app_controller.dart`:
  - Add `ThemeMode themeMode = ThemeMode.dark;` + `setThemeMode(ThemeMode mode)` persisted in `app_prefs.json` (`theme_mode`: `'dark'` | `'light'` | `'system'`).
  - Update `peerNameFor(...)` to prefer `effectiveDisplayName` (custom alias if set).
- `orcsync-app/lib/main.dart`:
  - Wrap `MaterialApp` in `AnimatedBuilder(animation: widget.controller)` with `themeMode: widget.controller.themeMode`, `theme: OrcTheme.light()`, `darkTheme: OrcTheme.dark()`.

---

## Phase 2: 3-Tab Spatial Shell & Settings Hub

### Files to Modify
- `orcsync-app/lib/screens/home_shell.dart`:
  - Replace 4-tab layout with 3-tab spatial IA:
    - Index `0`: **Devices** (`DevicesScreen`) — FAB: `+ Pair Device` (`Key('pair_device_fab')`)
    - Index `1` *(default)*: **Sync** (`SyncScreen`) — FAB: `+ New Sync` (`Key('new_sync_fab')`)
    - Index `2`: **Folders** (`FoldersScreen`) — FAB: `+ New Sync` (`Key('new_sync_fab')`)
  - Track `_focusedPeerId` + jump counter so tapping a Device jump pill on `Sync` or `Folders` switches to tab `0` (`Devices`) and auto-expands & highlights that peer.
  - Attention badge on `Sync` tab uses `c.syncAttentionCount` (combining open feed attention items + pending proposals / ready-to-confirm contracts).
  - Preserve `<800dp` `NavigationBar`, `>=800dp` `NavigationRail` (with Settings icon button) + centered `maxWidth: 760dp` body, and Android `direct_link_active_banner`.
  - Update `AppBar` with Tactile styling, shield icon, refresh button, and Settings gear button.
- `orcsync-app/lib/screens/settings_screen.dart`:
  - Reorganize into Tactile v3 cards:
    - **This Device**: Editable Display Name, LAN Address with live mTLS status `OrcStatusLed` + Copy, Device ID in copyable `OrcWell`, LAN Port, Wi-Fi Discovery info.
    - **Sync Behavior**: Auto-Sync toggle (`OrcSwitch`), Android Background Run Permission, Android Direct Link Credential Reset.
    - **Storage & Organization**: Default Destination Folder (ADR-0003), Organization Presets, File Types, Clear Cached Suggestions.
    - **Appearance**: Theme selector (`OrcSegmentedControl` for `Dark` / `Light` / `System`).
    - **Diagnostics**: **Diagnostic Logs** tile (`Key('settings_diagnostic_logs_tile')`) pushing `LogsScreen` + About / Core Version info.

---

## Phase 3: Left Tab — Collapsible `DevicesScreen` & Full-Page `DeviceDetailScreen`

### Files to Create / Modify / Delete
- `orcsync-app/lib/state/app_controller.dart`:
  - Add `Future<PeerAliasUpdateResult> setPeerAlias(String peerDeviceId, String? alias)` calling `api.setPeerAlias(...)`, updating local state & refreshing contracts/feed.
- `orcsync-app/lib/screens/device_detail_screen.dart` *(new)*:
  - Replaces `PeerDetailSheet` with a full-page scrollable screen (`Key('device_detail_screen')`):
    1. **Identity & Alias Card**: `effectiveDisplayName`, original device name subtitle when aliased, **`Edit Alias`** / **`Clear Alias`** buttons, ADR-0002 reorganization dialog when `affectedContractIds.isNotEmpty` (`"Future files only"` vs `"Also reorganize existing saved files"`), copyable short + expandable full BLAKE3 fingerprint in `OrcWell`, paired timestamp.
    2. **Connectivity & Direct Link Card**: Live `OrcStatusLed` + reachability `OrcPill`, **`Check Now`**, LAN endpoint override (`host:port`), and Android-only **Direct Link** controls (`Connect Direct`, `Host Direct Link`, `Scan Direct QR`, `Forget Direct Credentials`).
    3. **Folders Synced with This Device**: All incoming & outgoing contracts with this peer (tapping opens `ContractDetailScreen`), plus **`+ Share Folder with <Name>`** (`NewSyncWizardScreen(initialPeerId: peer.deviceId)`).
    4. **Trust & Danger Zone**: **`Revoke Trust`** and **`Remove Device`** (for revoked peers) with confirmation dialogs.
- `orcsync-app/lib/screens/devices_screen.dart`:
  - Collapsible tactile accordion cards per peer:
    - Header row: `OrcStatusLed` + `effectiveDisplayName` + reachability `OrcPill` + subtitle (endpoint / free space / rule summary) + expand/collapse chevron.
    - Auto-expansion heuristic: expand peers with active transfers, pending proposals, errors/missing files, `focusedPeerId`, or the first online peer when `<= 3` peers exist; collapse idle/offline peers by default.
    - Expanded body: directional inline rule sub-rows (`← Incoming` Amber tint with `Open Folder` or `Review` + pause/resume `OrcSwitch`; `Outgoing →` Olive tint with `Sync Now` or `Retry` + pause/resume `OrcSwitch`), tapping a row opens `ContractDetailScreen`; footer actions **`Device Info & Alias`** (pushes `DeviceDetailScreen`) and **`+ Share Folder with <Name>`**.
  - Retain Nearby Unpaired Devices section, `Find Devices on Wi-Fi` scan, and Android Direct Link entry.
- `orcsync-app/lib/widgets/peer_detail_sheet.dart`: Remove once replaced by `DeviceDetailScreen` and all tests updated.

---

## Phase 4: Center Tab — Chat-Aligned Lazy Sync Feed (`SyncScreen`)

### Files to Modify
- `orcsync-app/lib/state/app_controller.dart`:
  - Add Sync Feed state & methods:
    - `feedEvents`, `feedNextBeforeSeq`, `feedHasMore`, `isLoadingFeed`, `isLoadingMoreFeed`, `openFeedAttentionCount`, `activeFeedFilter`
    - `syncAttentionCount` getter combining open feed attention items + pending proposals / ready-to-confirm contracts
    - `refreshSyncFeed({SyncFeedFilterDto? filter, bool silent = false})`
    - `loadMoreSyncFeed()`
    - `dismissFeedEvent(String eventId)`
  - Trigger `refreshSyncFeed(silent: true)` inside `_performLocalRefresh` (catching unsupported commands safely in minimal test fakes).
- `orcsync-app/lib/screens/sync_screen.dart`:
  - Remove the top "This Device / LAN Status / Sync All" strip completely.
  - Coordinate 3 layers in one scrollable `RefreshIndicator` + `ListView`:
    1. **Feed Header Strip**: `OrcDirectionLegend` (`← Received from Devices` | `Sent from Folders →`) + compact attention toggle (`All` | `Needs Attention (N)`) shown when `syncAttentionCount > 0` or attention filter is active.
    2. **Pinned Live Active Transfers & Active Migrations** (chat-aligned: incoming left, outgoing right, 92% max width on mobile / 82% on desktop): amber LED, live `MB/s` pill, `OrcProgressBar`, file counters & bytes, recessed path `OrcWell`, `Open Folder`, Device jump pill, `Cancel`. Also surface actionable pending incoming proposals or counter-proposed contracts if not already represented by an open feed event.
    3. **Persistent Chronological Feed (`QuerySyncFeed`, cursor-paginated)**:
       - Grouped under `OrcDayDivider` (`Today`, `Yesterday`, `MMM d`).
       - Directional chat alignment: `incoming` → Left (Amber tint), `outgoing` → Right (Olive tint), `system` → Centered full-width.
       - Card archetypes: `proposal_incoming`, `proposal_countered`, `transfer_error` (`Retry Now` + `Dismiss`), `missing_files_detected` (`Refresh from Sender` when `IncludeExisting` & active + `Acknowledge & Dismiss` + `Details`), `transfer_batch_received` / `transfer_batch_sent` (`Open Folder` + Device jump), and lifecycle milestones (`peer_paired`, `peer_alias_changed`, `contract_activated`, `contract_declined`, `migration_completed`, etc.).
       - Lazy pagination: auto-loads near scroll bottom + explicit **`Load earlier sync events…`** button.
    4. **Empty State**: Clean ORCSync shield mark + `"No sync activity yet"` with **`Pair a Device`** or **`Create Your First Sync`**.

---

## Phase 5: Right Tab — Directional `FoldersScreen` & Secondary Flows (ADR-0006 Controls)

### Files to Create / Modify / Delete
- `orcsync-app/lib/screens/folders_screen.dart` *(new, replaces `files_screen.dart`)*:
  - Top bar: `OrcSegmentedControl` (`All (N)` | `Receiving (R)` | `Sending (S)`) + clickable Default Save Root indicator (`Default: …`, opens Settings).
  - `OrcDirectionLegend` (`← Receiving Folders (Saved here)` | `Sending Folders (Shared out) →`).
  - **Receiving Folder Cards** (left-aligned, Amber accent): `← Receiving from <effective_peer_name>`, Organization Preset pill, tabular monospace stats (`N files`, `+M last sync`), recessed `OrcWell` path + migration/missing-file pill, **`Open Folder`** (`olive`, preserving ADR-0003 SAF / app-private migration dialog) & **`Rule & Device`** (`steel`, opens `ContractDetailScreen`).
  - **Sending Folder Cards** (right-aligned, Olive accent): `Sending to <effective_peer_name> →`, tabular monospace stats, recessed `OrcWell` path + included file-type summary, Device jump pill, **`Open Folder`**, **`Sync Now`** (`olive`).
  - **Ready to Share** collapsible footer: unshared local `SourceCollectionModel`s + `+ Add Folder` & `Scan` actions so local folder management remains effortless.
- `orcsync-app/lib/widgets/collision_policy_picker.dart` *(new)*:
  - 3-option Tactile selector for ADR-0006 D1 (`addTimestamp`, `renameAndReplace`, `replace`) with safety note on `replace` and live single-line filename preview (`photo.jpg` → `photo_20261201140512.jpg`).
- `orcsync-app/lib/screens/approve_contract_screen.dart`:
  - Add `CollisionPolicyPicker` and pass `collisionPolicy` to `controller.approveIncomingSync(...)`.
  - Add inline same-peer cycle-overlap error card (blocking submit) and cross-peer relay info note (non-blocking) using `controller.checkFolderOverlap(...)` plus surfacing backend cycle validation errors inline.
- `orcsync-app/lib/screens/contract_detail_screen.dart`:
  - Add `CollisionPolicyPicker` in destination/organization edit controls (passing `collisionPolicy` to `controller.updateContractLocalPolicy(...)`).
  - Ensure **`Acknowledge & Dismiss`** is prominently accessible on missing-file notices alongside `Check & Reorganize` and `Refresh from Sender`.
  - Surface cycle-overlap validation errors clearly on destination root changes.
- `orcsync-app/lib/screens/new_sync_wizard.dart`:
  - Add optional `initialPeerId` constructor parameter (pre-selects peer when launched via `+ Share Folder with <Name>`).
  - Show inline same-peer cycle-overlap error card (preventing submission) and non-blocking cross-peer relay info note when selecting a folder that already receives from a different peer.
- `orcsync-app/lib/state/app_controller.dart`:
  - Thread `CollisionPolicyDto? collisionPolicy` into `approveIncomingSync` and `updateContractLocalPolicy`.
  - Add `FolderOverlapCheckResult checkFolderOverlap({required String folderPath, required String peerDeviceId, required bool isSending, String? excludeContractId})` using normalized path / SAF prefix comparison for immediate UI feedback (while core remains authoritative).
- Delete `orcsync-app/lib/screens/files_screen.dart`.

---

## Phase 6: Spec, Docs & Test Modernization

### Files to Create / Modify
- `orcsync-app/test/helpers/fake_orcsync_backend.dart`:
  - Support `query_sync_feed` (with `before_seq`, `limit`, `filter`, `open_attention_count`), `dismiss_feed_event`, `set_peer_alias`, `acknowledge_missing_entries`, and `collision_policy` persistence on `localPolicyByContract`.
- Migrate existing Flutter widget tests to the 3-tab spatial IA (`Devices | Sync | Folders`), `DeviceDetailScreen`, and `FoldersScreen`:
  - `orcsync-app/test/app_spec_test.dart`
  - `orcsync-app/test/peer_reachability_ui_test.dart`
  - `orcsync-app/test/folder_display_and_open_test.dart`
  - `orcsync-app/test/android_receiver_storage_test.dart`
  - `orcsync-app/test/migration_and_refresh_ui_test.dart`
  - `orcsync-app/test/direct_link_ui_test.dart`
  - `orcsync-app/test/wave2_fixes_test.dart`
- `orcsync-app/test/tactile_v3_spatial_ia_test.dart` *(new)*:
  - Covers Dark/Light `OrcThemeTokens` & Settings theme switching, `<800dp` vs `>=800dp` 3-tab shell & contextual FABs, lazy cursor-paginated Sync Feed (`Load earlier`, attention filter, `Dismiss`, `Acknowledge`, cross-tab Device jump), Devices collapsible accordions + full-page `DeviceDetailScreen` alias editing + affected-contract migration prompt, directional `FoldersScreen` filtering, `CollisionPolicyPicker` live preview + cycle-overlap inline error & cross-peer relay note, and zero `"Archive"` copy verification.
- Documentation updates:
  - `spec/app.md` — Update IA, screen specs, and visual system to 3-tab Spatial IA & Tactile v3.
  - `spec/adr/0007-tactile-v3-design-system-and-spatial-ia.md` — Update status to `Implemented`.
  - `AGENTS.md`, `docs/agent/architecture.md`, `docs/agent/gotchas-and-history.md`, and `CHANGELOG.md`.

### Final Verification
```bash
make check
```
