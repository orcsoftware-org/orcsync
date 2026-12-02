# ADR-0007: Tactile v3 Design System, 3-Tab Spatial Information Architecture & Full-Page Device Management

- **Status**: Implemented (Phases 1–6)
- **Date**: 2026-12-01
- **Related Specifications**: [app.md](../app.md), [ADR-0001](./0001-design-evolution-v2.md), [ADR-0002](./0002-destination-migration-and-refresh.md), [ADR-0003](./0003-android-receiver-storage-and-default-destination.md), [ADR-0005](./0005-android-wifi-direct-and-live-peer-status.md), [ADR-0006](./0006-conflict-policies-aliases-cycle-safety-and-sync-feed.md)
- **Visual Reference**: [orcsync-tactile-v3.html](../mockups/orcsync-tactile-v3.html)
- **Originating Design Notes**: [2026-12-01.md](../prompts/2026-12-01.md)

---

## 1. Context

`orcsync-app` currently uses a 4-tab Material 3 layout (`Sync | Devices | Files | Logs`) designed in [ADR-0001](./0001-design-evolution-v2.md) and [app.md](../app.md). While functional, real-world usage and iterative UI prototyping ([2026-12-01.md](../prompts/2026-12-01.md), [orcsync-tactile-v3.html](../mockups/orcsync-tactile-v3.html)) highlighted four conceptual and visual limitations:

1. **Domain vs. event conflation**: Like most file-sync apps, the current `Sync` screen mixes static configuration (sync rules, local device status bar, sync-all controls) with transient activity (proposals, live progress, errors, migration warnings). Users lack a clear chronological picture of *what just happened* versus *what is configured*.
2. **Cluttered primary navigation**: Exposing raw **Logs** as a top-level tab alongside everyday screens makes the app feel like a developer utility, while the top "This Device / LAN Status / Sync All" strip on `Sync` occupies prime mobile viewport height even though peer reachability (ADR-0005 D5) already makes connectivity self-evident on the Devices screen.
3. **Cramped modal device management**: Inspecting a paired peer currently opens a bottom sheet (`PeerDetailSheet`). Adding custom aliases ([ADR-0006](./0006-conflict-policies-aliases-cycle-safety-and-sync-feed.md) D3), Direct Link controls ([ADR-0005](./0005-android-wifi-direct-and-live-peer-status.md)), fingerprint verification, endpoint overrides, and all sync rules shared with that device requires a full-page screen rather than an overloaded modal sheet.
4. **Generic Flutter aesthetic**: Default flat Material 3 cards and colors do not give ORCSync a memorable, purposeful identity. The interactive prototype [orcsync-tactile-v3.html](../mockups/orcsync-tactile-v3.html) establishes a distinctive **Tactile Industrial Utility** visual language (beveled surfaces, Armor Olive + Forged Amber semantic accents, hardware-style LEDs, recessed monospace wells) paired with a spatial 3-tab mental model.

### Prerequisite Core Capabilities

This ADR covers the **Flutter UI, theme, navigation, and screen architecture** of `orcsync-app`. It builds on the core APIs defined in [ADR-0006](./0006-conflict-policies-aliases-cycle-safety-and-sync-feed.md) (`QuerySyncFeed`, `DismissFeedEvent`, `AcknowledgeMissingEntries`, `SetPeerAlias`, `CollisionPolicy`, and cycle-prevention errors).

---

## 2. Decision Summary

| # | Area | Decision | Scope |
| --- | --- | --- | --- |
| **D1** | 3-Tab Spatial Information Architecture (`Devices \| Sync \| Folders`) | Replace the 4-tab layout with **Devices (Left) — Sync (Center, default) — Folders (Right)** across both mobile (`<800dp` bottom `NavigationBar`) and desktop (`>=800dp` `NavigationRail` + `maxWidth: 760dp`). Establish consistent left/right directional alignment (**Incoming = Left**, **Outgoing = Right**). Move **Diagnostic Logs** into **Settings**, remove the top local-device/Sync-All strip, and use a contextual FAB per tab. | `orcsync-app` (`home_shell.dart`, `settings_screen.dart`), `spec/app.md` |
| **D2** | Tactile v3 Design System (Dark & Light) | Implement the Tactile Industrial Utility theme tokens and reusable widget primitives (`OrcCard`, `OrcWell`, `OrcButton`, `OrcSegmentedControl`, `OrcSwitch`, `OrcStatusLed`, `OrcPill`, `OrcProgressBar`) from [orcsync-tactile-v3.html](../mockups/orcsync-tactile-v3.html) in both Dark (default) and Light modes, preserving `package:material_ui/material_ui.dart` imports, 48dp touch targets, and ADR-0001 terminology (zero `"Archive"` copy). | `orcsync-app/lib/theme/`, `lib/widgets/tactile/` |
| **D3** | Center Tab: Chat-Aligned Lazy Sync Feed | Turn `SyncScreen` into a chronological, cursor-paginated activity feed backed by ADR-0006 `QuerySyncFeed`, with live in-flight transfer cards overlaid at top, chat-like incoming-left / outgoing-right cards, day dividers, inline resolution actions (approve, retry, dismiss, acknowledge missing files), and an attention filter/pinning mechanism so urgent items are never buried. | `orcsync-app/lib/screens/sync_screen.dart`, `state/app_controller.dart` |
| **D4** | Left Tab: Collapsible Devices + Full-Page `DeviceDetailScreen` | Redesign `DevicesScreen` with collapsible device accordion cards showing live status LEDs, reachability pills, and inline rule sub-rows (`Open Folder`, `Sync Now`, pause/resume toggle, `+ Share Folder`). Promote `PeerDetailSheet` to a full-page `DeviceDetailScreen` hosting custom alias editing, Direct Link controls, LAN endpoint override, fingerprint inspection, and all sync rules with that peer. | `orcsync-app/lib/screens/devices_screen.dart`, `device_detail_screen.dart` |
| **D5** | Right Tab: Directional Folders Screen | Redesign `FilesScreen` into `FoldersScreen` with `All / Receiving / Sending` segmented filter, chat-aligned Receiving (left, Amber) and Sending (right, Olive) folder cards showing recessed path wells, preset pills, file counts/sizes, and one-tap OS/SAF folder open + quick jump to rule/device. | `orcsync-app/lib/screens/folders_screen.dart` (replacing `files_screen.dart`) |
| **D6** | Secondary Flow Updates & Settings Hub | Integrate ADR-0006 controls into `ApproveContractScreen`, `ContractDetailScreen`, `NewSyncWizard`, and `SettingsScreen`: collision policy picker with live filename preview, cycle-overlap error/relay info banners, missing-file acknowledge button, and Settings housing This Device info, Auto-sync, Default Destination, Presets, File Types, Theme mode, and Diagnostic Logs. | `orcsync-app/lib/screens/` |
| **D7** | Incremental Rollout & Test Modernization | Roll out in decoupled UI phases without breaking `AppController` invariants; update `spec/app.md` and migrate existing Flutter widget tests from the 4-tab layout to the 3-tab spatial IA with dark/light and responsive coverage. | `orcsync-app/test/`, `spec/app.md` |

---

## 3. Detailed Decisions

### D1. 3-Tab Spatial Information Architecture

#### 1.1 Conceptual Model: Static Domain Flanking Live Events

The three top-level tabs form a spatial left-to-right map of how files move through ORCSync:

| Position | Tab | Role | Contextual FAB |
| --- | --- | --- | --- |
| **Left (0)** | **Devices** | Static trusted peers & per-device sync rules (collapsible accordions + full Device page). | `+ Pair Device` |
| **Center (1, default)** | **Sync** | Temporal event feed: live transfers, proposals to approve, errors to resolve/dismiss, completed batches, peer lifecycle events. | `+ New Sync` |
| **Right (2)** | **Folders** | Static local folders (receiving destinations & outbound shared folders) with fast OS folder open and brief stats. | `+ New Sync` |

#### 1.2 Spatial Directional Grammar

Because **Devices** sits on the left and **Folders** sits on the right, both **Sync** and **Folders** use a consistent visual grammar:

- **Left-aligned cards** (`Incoming`): Files, proposals, or folders arriving **from a remote device → this device** (warm subtle card tint, **Forged Amber** badge/accent).
- **Right-aligned cards** (`Outgoing`): Files or folders sent **from this device → a remote device** (subtle olive card tint, **Armor Olive** badge/accent).
- **Centered full-width cards** (`System`): Peer pairing/removal or neutral system milestones.
- On narrow mobile viewports (`<800dp`), directional cards keep a modest asymmetric margin (e.g., 92% max width aligned left/right) so text stays comfortable to read while preserving instant directional scanning; on wide desktop viewports (`>=800dp`), cards use ~82% max width within the centered `760dp` column.

#### 1.3 Intentional Removals & Relocations

- **Diagnostic Logs moved into Settings**: Removes the 4th tab. `SettingsScreen` provides a prominent **Diagnostic Logs** entry opening the existing `LogsScreen` (full filtering, copy, download/export preserved untouched).
- **Top Host-Device / Sync-All Strip removed**: The Sync tab starts immediately with the direction legend / live feed (no local IP bar or "Sync All" banner). Network health is observed naturally from live peer LEDs on **Devices**, and local node details (`display_name`, LAN `ip:port`, mTLS active badge, copyable device ID) live in **Settings → This Device**.
- **Active Direct Link Banner retained (Android only)**: Per ADR-0005 D6, while an Android Wi-Fi Direct session is active, the compact top Direct Link banner with 1-tap **End** remains visible in `HomeShell` across all 3 tabs so users always know the P2P radio is active.
- **Responsive shell preserved**:
  - `<800dp`: Bottom 3-destination navigation bar (`Devices`, `Sync`, `Folders`) with active attention badge on `Sync` when `open_attention_count > 0`.
  - `>=800dp`: Left compact `NavigationRail` (`Devices`, `Sync`, `Folders`, plus Settings gear button) and centered `maxWidth: 760dp` body.

---

### D2. Tactile v3 Design System

#### 2.1 Color Tokens & Theme Architecture (`lib/theme/orcsync_theme.dart`)

Implement a custom `ThemeExtension<OrcThemeTokens>` registered on both dark and light `ThemeData` (built using `package:material_ui/material_ui.dart`), matching [orcsync-tactile-v3.html](../mockups/orcsync-tactile-v3.html):

| Token Group | Dark Theme *(Default)* | Light Theme | Semantic Usage |
| --- | --- | --- | --- |
| **Scaffold / AppBar / Rail** | `#141713` / `#191d17` / `#171b15` | `#e8ebe4` / `#f1f3ee` / `#eef0ea` | Structural chrome |
| **Card Surface (Top → Bot)** | `#22281f` → `#1d221b` | `#fbfcf9` → `#f6f7f3` | Neutral containers |
| **Incoming Card Tint** | `#262c22` → `#1f241c` | `#fdfcf8` → `#f8f6f0` | Left-aligned incoming items |
| **Outgoing Card Tint** | `#222a20` → `#1c221b` | `#f7faf3` → `#f1f5ec` | Right-aligned outgoing items |
| **Recessed Well / Deep Well** | `#10130f` / `#0b0d0a` | `#dfe3da` / `#d4d9ce` | Monospace paths, progress track, segmented track |
| **Armor Olive** | `#64764e` → `#3c492d` (lip `#222a19`) | `#5e7248` → `#3d4c2d` (lip `#26311b`) | Outgoing direction, active tabs/segments, olive CTAs |
| **Forged Amber** | `#f7b138` → `#bd6d05` (lip `#6e3c00`) | `#f2a429` → `#b86800` (lip `#7a4200`) | Incoming direction, primary CTAs, live transfer progress |
| **Neutral Steel** | `#343c30` → `#242a21` (lip `#11140f`) | `#f6f8f4` → `#e3e7de` (lip `#b5bdb0`) | Secondary utility actions (`Open Folder`, `Sync Now`, peer jumps) |
| **Status LEDs** | Green `#4ade80`, Amber `#f5a623`, Red `#f87171` | Green `#16a34a`, Amber `#d97706`, Red `#dc2626` | Live reachability, transfer/error state |

#### 2.2 Reusable Tactile Primitives (`lib/widgets/tactile/`)

Create small, composable, theme-aware widgets to eliminate duplicated styling across screens:

- **`OrcCard`**: Linear vertical surface gradient, 1px hairline border (`borderSubtle` or directional/error border), 1px top highlight bevel, grounded bottom lip shadow (`borderRadius: 12`).
- **`OrcWell`**: Inset recessed container (`borderRadius: 8`, darker background + inner top shadow look) for file paths, transfer speeds, and fingerprint strings.
- **`OrcButton`**: Variants `primary` (Amber), `olive`, `steel`, `outline`, `danger`, sizes `md` / `sm` / `xs`, with subtle 1.5px press-down depression animation; enforces minimum 48dp hit target via tap padding on compact buttons for mobile accessibility.
- **`OrcStatusLed`**: 9dp radial-gradient indicator dot with specular highlight + soft glow (`green`, `amber`, `red`, `muted`).
- **`OrcPill`**: Compact bordered status/direction chip (`green`, `amber`, `olive`, `red`).
- **`OrcSegmentedControl`**: Recessed well track with beveled Armor Olive active pill.
- **`OrcSwitch`**: Hardware-inspired toggle switch (recessed track, metallic/amber thumb).
- **`OrcProgressBar`**: Recessed deep track with beveled Forged Amber fill.
- **Typography**: Clean geometric sans-serif for UI copy + tabular monospace (`FontFeature.tabularFigures()`) for paths, throughput (`68.4 MB/s`), timestamps, and file counts.
- **Non-negotiable conventions**: All files import `package:material_ui/material_ui.dart` (never `package:flutter/material.dart`); zero occurrences of `"Archive"` in user-facing strings (ADR-0001 D1).

---

### D3. Center Tab: Lazy-Loaded Chat-Aligned Sync Feed

#### 3.1 Feed Composition & Priority

`SyncScreen` displays three coordinated layers in a single scrollable `CustomScrollView` / `ListView`:

1. **Compact Feed Header Strip**:
   - Subtle direction legend (`← Received from Devices` | `Sent from Folders →`).
   - When `open_attention_count > 0`, a compact toggle pill (`All` | `Needs Attention (N)`) so users can filter immediately to actionable proposals, errors, or missing-file notices—preventing urgent items from ever getting buried under routine sync history.
2. **Live Active Transfers & Active Migrations (Pinned Top, Ephemeral)**:
   - Driven by existing `AppController.activeTransfers` and active `migrationStatusByContractId` jobs.
   - Rendered as chat-aligned tactile cards (incoming left, outgoing right) with amber LED, live `MB/s` pill, `OrcProgressBar`, file progress (`Receiving 142 of 180 files (1.24 GB)`), destination/source `OrcWell`, ETA, and quick actions (`Open Folder`, peer jump, `Cancel`).
3. **Persistent Chronological Feed (`QuerySyncFeed`, Cursor-Paginated)**:
   - Grouped under subtle **Day Dividers** (`Today`, `Yesterday`, `Nov 29`).
   - **Initial load**: 30 items (`before_seq: null`); scrolling near the bottom or tapping **`Load earlier sync events…`** fetches the next page using `next_before_seq` (no full-history dump into memory).
   - **Card archetypes**:
     - **Incoming Share Proposal** (left, amber border): Peer name, folder title, file-types hint, **`Review & Accept`** (`primary`) + **`Decline`** (`steel`) + peer jump.
     - **Counter-Proposed Sync** (right, amber border): Peer accepted with narrower limits, **`Review & Confirm`** (`primary`).
     - **Transfer Error** (left or right, red border): Human-readable reason, affected sample filenames, **`Retry Now`** (`danger`) + **`Dismiss`** (`steel`, invokes `DismissFeedEvent`) + peer/folder jumps.
     - **Missing Local Files** (left, amber/red border): Count of files not found locally, **`Refresh from Sender`** (only when `IncludeExisting` & active), **`Acknowledge & Dismiss`** (invokes `AcknowledgeMissingEntries`), and **`Details`** (`ContractDetailScreen`).
     - **Completed Batch (Sent / Received)** (right / left, green LED): Compact summary (`Sent 4 files · 34.8 MB`, `Received 19 files · 612 MB · BLAKE3 verified`, sample filename `+ N more`), **`Open Folder`** and **Device** jump pills.
     - **Lifecycle / Peer Milestones** (centered subtle card): Device paired, alias changed, migration completed, sync paused/stopped.
4. **Empty State**:
   - Clean ORCSync shield mark + `"No sync activity yet"`. If no devices are paired, primary CTA is **`Pair a Device`**; otherwise **`Create Your First Sync`**.

#### 3.2 Cross-Tab Navigation Contract

- Tapping a **Device** jump pill on any feed card switches to the **Devices** tab with that peer scrolled into view and expanded (or opens `DeviceDetailScreen` directly if tapped from a detail context).
- Tapping **Open Folder** launches the OS file explorer / Android SAF folder directly (preserving ADR-0003 honest Android behavior).
- Tapping a feed card's title/body for a contract opens `ContractDetailScreen` for deep inspection and policy editing.

---

### D4. Left Tab: Collapsible Devices & Full-Page `DeviceDetailScreen`

#### 4.1 `DevicesScreen` (Collapsible Peer Accordions)

Each trusted peer renders as a collapsible tactile accordion card:

- **Collapsed / Header Row**:
  - Live `OrcStatusLed` + `effective_display_name` (custom alias if set) + live reachability `OrcPill` (`Online`, `Direct Link`, `Offline`, `Checking`, `Revoked` — ADR-0005 D5).
  - Subtitle: LAN address (`192.168.1.42:49210`) or `"Last seen 18 min ago"` + rule count summary (`3 sync rules: 2 receiving, 1 sending`).
  - Expand/collapse chevron.
  - Default expansion heuristic: auto-expand peers with an active transfer, pending proposal, or error (or the first online peer when ≤3 peers exist); keep idle/offline peers collapsed by default.
- **Expanded Body (Fast Per-Device Control)**:
  - Compact rule sub-rows with directional left/right accent indicators:
    - **Incoming rule** (`← Camera Photos`): status/progress + destination hint + **`Open Folder`** (or **`Review`** if pending approval) + pause/resume `OrcSwitch`.
    - **Outgoing rule** (`Manuals & PDFs →`): up-to-date/error status + source hint + **`Sync Now`** (or **`Retry`**) + pause/resume `OrcSwitch`.
  - Tapping a rule sub-row opens `ContractDetailScreen`.
  - Footer action row: **`Device Info & Alias`** (pushes full-page `DeviceDetailScreen`) and **`+ Share Folder with <Name>`** (opens `NewSyncWizard` pre-selected for this peer).
- **Android Direct Link entry**: On Android, keep quick access to **Direct Link** (e.g., top action button or banner CTA on Devices tab and inside `DeviceDetailScreen`, gated strictly behind `Platform.isAndroid` per ADR-0005 D6).

#### 4.2 Full-Page `DeviceDetailScreen` (Replaces `PeerDetailSheet`)

Promotes peer management from a cramped bottom sheet to a dedicated scrollable page with four clean sections:

1. **Identity & Alias Card**:
   - Displays `effective_display_name` prominently and, when a custom alias is set, shows the peer's self-reported device name underneath (e.g., *"Device name: Pixel 9"*).
   - Inline **`Edit Alias`** / **`Clear Alias`** workflow backed by ADR-0006 `SetPeerAlias`.
   - If `affected_contract_ids` is non-empty (receiving syncs using `{peer_name}`), presents a confirmation dialog: *"Apply new alias to future files only, or also reorganize existing saved files?"* (triggering ADR-0002 migration if chosen).
   - Fingerprint verification (`OrcWell` with short + expandable full BLAKE3 fingerprint and copy button) and paired timestamp.
2. **Connectivity & Direct Link Card**:
   - Live reachability status (`Online`, `Direct Link`, `Offline`) + **`Check Now`** action.
   - Manual LAN endpoint override (`host:port`) for non-mDNS/routed LAN setups.
   - **Android only**: **Direct Link** controls — 1-tap **Connect Direct** (when cached credentials exist), **Host Direct Link**, **Scan Direct QR**, and **Forget Direct Credentials** (ADR-0005).
3. **Folders Synced with This Device**:
   - Full list of incoming and outgoing contracts for this peer (including paused/stopped contracts) with status pills, tapping into `ContractDetailScreen`, plus **`+ Share Folder with <Name>`**.
4. **Trust & Danger Zone**:
   - **`Revoke Trust`** (stops all syncs with this peer; saved files untouched) and **`Remove Device`** (for revoked peers), guarded by confirmation dialogs.

---

### D5. Right Tab: Directional `FoldersScreen`

Replaces `FilesScreen`'s rigid two-tab split (`My Folders` / `Received`) with a unified, filterable, directionally aligned **Folders** view:

- **Top bar inside tab**: `OrcSegmentedControl` (`All Folders (N)` | `Receiving (R)` | `Sending (S)`) + clickable subtle indicator of **Default save root** (e.g., `Default: ~/Saved`, opening Settings to change).
- **Direction legend**: `← Receiving Folders (Saved here)` | `Sending Folders (Shared out) →`.
- **Receiving Folder Cards (Left-aligned)**:
  - Header: Amber pill `← Receiving from <effective_peer_name>`, Armor Olive Organization Preset pill (e.g., `Year / Month`), right-aligned tabular monospace stats (`1,420 files • 9.8 GB`, plus `+N last sync` if recent).
  - Title: Mapping label (`Camera Photos`).
  - Recessed `OrcWell`: Human-readable destination path (or SAF display label on Android) + inline warning pill if migration is out-of-sync or missing files exist.
  - Actions: **`Open Folder`** (`olive`, honoring ADR-0003 SAF / legacy app-private behavior) and **`Rule & Device`** (`steel`, opens `ContractDetailScreen`).
- **Sending Folder Cards (Right-aligned)**:
  - Header: Olive pill `Sending to <effective_peer_name> →` + tabular monospace stats (`418 files • 842 MB`).
  - Title: Mapping label (`Work Documents`).
  - Recessed `OrcWell`: Source path + included file-type summary (`Documents & PDFs`).
  - Actions: Peer jump button, **`Open Folder`**, and **`Sync Now`** (`olive`).
- **Unshared Local Folders**: If a user has registered local source collections not currently attached to an active contract, list them under a collapsible `"Ready to Share"` footer section so they remain accessible for starting a new sync.

---

### D6. Secondary Flows & Settings Hub

1. **Approve Contract & Edit Destination/Rules (`ApproveContractScreen`, `ContractDetailScreen`)**:
   - Add a **File Updates / Same-Name Conflict** picker exposing ADR-0006 D1's three options:
     1. **Keep both (timestamp new)** — `photo_20261201140512.jpg` *(default)*
     2. **Keep latest & timestamp previous** — latest stays `photo.jpg`, previous becomes `photo_20261201140512.jpg`
     3. **Replace existing file** — overwrites prior synced copy (with short safety note explaining unrelated files are never overwritten)
   - Live single-line filename preview updates immediately when switching options.
2. **Cycle Prevention Feedback (`NewSyncWizard`, `ApproveContractScreen`, Destination Picker)**:
   - When core rejects a same-peer folder overlap (ADR-0006 D4), display a clear inline error card explaining *which* existing sync uses that folder for the same device, preventing submission until a non-overlapping folder is selected.
   - When selecting a folder that already receives from a *different* peer, display a subtle non-blocking info note explaining cross-peer relay behavior.
3. **Missing-File Resolution (`ContractDetailScreen` & Feed Card)**:
   - Add **`Acknowledge & Dismiss`** action alongside `Check & Reorganize` (and alongside `Refresh from Sender` on `IncludeExisting` contracts) so locally deleted files can always be resolved cleanly.
4. **Settings Screen (`SettingsScreen`)**:
   - Consolidates device & power-user configuration cleanly:
     - **This Device** card: Editable device display name, LAN `ip:port`, mTLS status LED, device ID copy.
     - **Sync Behavior**: Auto-sync on LAN toggle.
     - **Storage**: Default Destination Folder (ADR-0003), Organization Presets, File Types registry.
     - **Appearance**: Theme selector (`Dark` *(default)* / `Light` / `System`).
     - **Diagnostics**: **Diagnostic Logs** row opening `LogsScreen` (full viewer + filter + copy + export).

---

### D7. Phased Delivery & Testing Strategy

To keep PRs reviewable and avoid destabilizing existing core/platform behavior:

1. **Phase 1 — Tactile v3 Theme & Primitive Library**: Add `OrcThemeTokens` (dark + light) and `lib/widgets/tactile/` primitives without altering existing routes yet; verify theme contrast and widget tests.
2. **Phase 2 — 3-Tab Shell & Settings/Logs Relocation**: Switch `HomeShell` to `Devices | Sync | Folders` (center default, contextual FAB, remove top host strip), relocate Logs + This Device into `SettingsScreen`, keep Android Direct Link banner intact.
3. **Phase 3 — Devices Accordion & Full-Page `DeviceDetailScreen`**: Upgrade `DevicesScreen` to collapsible peer cards and replace `PeerDetailSheet` with full-page `DeviceDetailScreen` (alias editing, Direct Link, endpoint override, per-device rules).
4. **Phase 4 — Chat-Aligned Lazy Sync Feed**: Wire `SyncScreen` to ADR-0006 `QuerySyncFeed` / `DismissFeedEvent` / `AcknowledgeMissingEntries`, live transfer overlays, day dividers, attention filter, and cross-tab jumps.
5. **Phase 5 — Directional Folders Screen & Secondary Flows**: Replace `FilesScreen` with directional `FoldersScreen`, add `CollisionPolicy` selector to approval/edit flows, and wire cycle-prevention validation feedback.
6. **Phase 6 — Spec & Test Modernization**: Update [app.md](../app.md) to reflect the 3-tab spatial IA and Tactile v3 design system; migrate and expand Flutter widget tests (`flutter analyze && flutter test`) covering `<800dp` and `>=800dp` layouts, dark/light themes, lazy pagination, error acknowledgement, and Device Detail alias flows.
