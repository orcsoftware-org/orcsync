# Orcsync App Design Specification

Status: Active specification (v3 spatial IA & Tactile v3 design system — see [ADR-0001](./adr/0001-design-evolution-v2.md), [ADR-0006](./adr/0006-conflict-policies-aliases-cycle-safety-and-sync-feed.md), [ADR-0007](./adr/0007-tactile-v3-design-system-and-spatial-ia.md))  
Companion to: [Orcsync Rust Core Specification](./core.md)

## 1. Purpose and Scope

This document defines the UX, flows, architecture, and constraints for the user-facing **Orcsync App** (`orcsync-app`), designed for real-world LAN use across **Android** and **Desktop (Linux / Ubuntu, extensible to macOS & Windows)**.

### Product Positioning & Terminology

**Orcsync** is **direct, private file sharing and sync between people and devices you trust — with safe, receiver-organized storage and zero cloud.** It serves continuous personal device sync (e.g., phone camera roll to home PC), uncompressed friend/family sharing over local Wi-Fi (e.g., vacation photos), and future multi-peer shared collections.

To avoid confusion with compressed archive files (`.zip`, `.tar.gz`), **the word "Archive" is never used in the UI**:

- **`Received`** (paired with **`My Folders`**) replaces `Archive` in the Files tab.
- **`Destination Folder`** / **`Save to`** replaces `Archive Folder` / `Archive Root`.
- **`Received files`** / **`Saved files`** replaces `Archived files` / `Archive entries`.
- **`Sync`** / **`Share`** is used in user-facing copy instead of `Contract` (the protocol spec retains *bilateral contract* internally).

### Relationship to `superapp` and `spec/core.md`

- The multi-instance workbench (`superapp/`) remains the power-user / protocol test workbench exposing every low-level core primitive, split-view multi-daemon control, raw JSON inspection, and routing sandbox.
- **`orcsync-app/`** is built from **this design spec**, not by mirroring every command in `spec/core.md`. It sits on top of `orcsync-core` and preserves every behavioral and security guarantee (explicit pairing verification, bilateral consent, immutable received copies, crash consistency), while presenting a minimal, touch-friendly interface suitable for phones and everyday desktop use.

### Non-Goals

- Multi-daemon workbench or side-by-side split view (remains in `superapp`).
- Exposing raw protocol internals (RFC 8785 canonical JSON, 64-char digests, capability manifests, spool byte counters, delivery watermarks, sidecar recovery paths) in primary views.
- Standalone routing sandbox tab (replaced by an inline single-line live preview on the approval screen and a dedicated multi-sample preview inside the Preset / Rule Editor).
- Built-in file browser listing thousands of individual stored files (replaced by per-sync destination summary cards with one-tap launch into the OS file explorer).
- Cloud relay or Internet-routable sync (LAN-first, matching `spec/core.md`).

---

## 2. Design Principles

1. **Single Device Mental Model**: Each app instance represents *this device* only.
2. **Mobile-First, Responsive Everywhere**: Designed first for a 360dp portrait Android screen (minimum 48dp touch targets, vertical cards, modal sheets, zero horizontal tables). On desktop/tablet (`width >= 800dp`), adapts cleanly via a compact `NavigationRail` and centered content column (`maxWidth: 760dp`).
3. **Minimal Surface Area**: Every card shows at most 4–5 pieces of information and 1 primary action. Advanced options stay behind collapsible sections or dedicated detail screens.
4. **Intentional User-Owned Presets (No Ghost Clutter)**: Receiver organization is powered by user-managed **Organization Presets** (starter defaults that can be viewed, edited, icon-customized, or deleted) and a customizable **File Types** registry — never auto-populated from deleted or revoked syncs.
5. **Private by Default**: Receiver destination folders and organization layouts stay strictly local to the receiving device unless the receiver explicitly opts in per sync to share a layout preview.
6. **Honest, Plain-Language Status**: Protocol states and `CoreError` codes are translated into clear, actionable human messages (e.g., *"Can't reach Home PC on Wi-Fi"*, *"Folder access needed"*).
7. **Post-Mutation Navigation & Partial-Success Policy**: Whenever a user submits a form, wizard, or confirmation action that persists a local change (e.g., creating a sync invite, approving/confirming a sync, pairing a device, updating rules) and a secondary or remote step fails (such as the peer being unreachable over mTLS):
   - Always refresh local state, **exit the creation/edit form or dialog** so the user sees the saved result on the parent screen immediately, and display a clear partial-outcome snackbar/banner explaining both what succeeded and what failed.
   - **Never** leave the user on the creation form showing an error after local state was already persisted (which causes users to assume nothing happened and submit duplicates). Only stay on the form/dialog when the primary action persisted zero changes (e.g., validation failure or cycle-overlap rejection).
8. **Transparent Diagnostics When Needed**: A dedicated **Logs** page keeps full, detailed plain-text logs with a one-tap **Download / Export** button so real-network testing and bug reports remain effortless.

---

## 3. Information Architecture, Navigation & Tactile v3 Design System

The app uses the **Tactile v3 Industrial Utility** visual system (Dark default + Light mode, Armor Olive outgoing accents, Forged Amber incoming/primary accents, hardware-style LEDs, beveled cards, recessed monospace wells) and a **3-tab spatial layout** (Bottom `NavigationBar` on narrow/Android screens `<800dp`; `NavigationRail` + centered `maxWidth: 760dp` body on wide/desktop screens `>=800dp`) plus a **Settings** hub opened from the top bar gear icon (hosting **This Device**, **Sync Behavior**, **Storage & Organization** including Default Destination Folder / Presets / File Types, **Appearance** Dark/Light/System selector, and **Diagnostic Logs**).

| Position | Tab | Icon | Primary Purpose | Contextual FAB |
| --- | --- | --- | --- | --- |
| **Left (0)** | **Devices** | `devices` | Collapsible trusted device accordions with live reachability LEDs, inline directional sync rule sub-rows, nearby LAN discovery, Android Direct Link entry, and full-page `DeviceDetailScreen` (custom alias editing, fingerprint verification, endpoint override, synced folders). | `+ Pair Device` |
| **Center (1, default)** | **Sync** | `sync` | Chat-aligned, cursor-paginated Sync Feed (`QuerySyncFeed`): direction legend (`← Received from Devices` \| `Sent from Folders →`), `Needs Attention` filter pill, pinned live transfers/migrations, day-divided chronological event cards with inline actions (`Review & Accept`, `Retry Now`, `Dismiss`, `Acknowledge & Dismiss`, `Open Folder`, Device jump). | `+ New Sync` |
| **Right (2)** | **Folders** | `folder` | Directional Folders screen with `All / Receiving / Sending` segmented filter, clickable Default Save Root indicator, left-aligned Receiving cards (Amber) and right-aligned Sending cards (Olive), plus a collapsible `Ready to Share` footer for unshared local folders. | `+ New Sync` |

### Spatial Directional Grammar

- **Incoming (from remote device → this device)**: Left-aligned cards with Forged Amber accents.
- **Outgoing (from this device → remote device)**: Right-aligned cards with Armor Olive accents.
- **System milestones**: Full-width centered cards.
- **Diagnostic Logs**: Relocated out of primary tabs into **Settings → Diagnostic Logs** (`LogsScreen`, preserving search, level filters, copy, and export).
- **Android Direct Link Banner**: When Wi-Fi Direct is active on Android, a persistent top banner with 1-tap **End** stays visible across all 3 tabs (ADR-0005 D6).

---

## 4. Screen Specifications

### 4.1 Sync (Home)

**Header**: App title (`Orcsync`), compact LAN status indicator dot, and Settings gear icon.

**Layout (top to bottom)**:

1. **Attention Banner(s)** *(shown only when action is required)*:
   - Incoming share proposal waiting for approval: e.g., `"Pixel 8 wants to share 'Camera'"` with **`Review`** button.
   - Outgoing proposal where the receiver counter-proposed narrower limits/guarantees (`Needs Confirmation`): e.g., `"Home PC accepted 'Camera' with a 2 GB file limit"` with **`Review & Confirm`** button. *(Normal approvals with matching terms activate automatically without requiring a second uploader tap, showing a dismissible info banner/snackbar: `"Home PC accepted 'Camera' — ready to sync"`.)*
   - Actionable error (e.g., revoked folder permission on Android): brief explanation + **`Fix`** button.
2. **This Device Strip** *(compact 1-row card)*:
   - Device display name (e.g., `Pixel 8`), LAN address pill (`192.168.1.42:49210` or `Offline`), and a **`Sync All`** button (enabled when at least one outgoing sync is `Active`).
3. **Sync List**:
   - Optional filter pills (`All`, `Sending`, `Receiving`) displayed only when the user has both sending and receiving syncs.
   - Each **Sync Card** contains only:
     - **Direction icon + Title**: e.g., `Camera Roll → Home PC` (sending) or `Pixel 8: DCIM → This Device` (receiving).
     - **Status badge**: `Active`, `Pending Approval`, `Needs Confirmation`, `Paused`, `Declined`, `Expired`, or `Stopped`.
     - **Summary line**: Plain progress info — e.g., `142 files synced • 3 pending`, `Up to date`, or `Waiting for Home PC`.
     - **Single contextual CTA**:
       - Outgoing + `Active` → **`Sync Now`** (runs scan/capture + remote transfer in one step, showing inline progress indicator).
       - Incoming + `Proposed` → **`Review`**.
       - Outgoing + `Needs Confirmation` → **`Review & Confirm`**.
       - `Paused` → **`Resume`**.
       - `Stopped` / `Declined` / `Expired` → **`Delete`** (removes the disabled sync from this device without deleting any received files).
     - **Live Batch Progress** *(shown inline whenever a batch is actively uploading or downloading)*: Determinate progress bar, direction (`Uploading batch` / `Downloading batch`), file counter (`X / Y files`), transferred / total batch bytes, live `MB/s` speed, and current filename.
   - **Empty State**: Clean illustration/icon + `"No syncs yet"`. If no devices are paired, primary button is **`Pair a Device`**; otherwise **`Create Your First Sync`**.
4. **Floating Action Button**: `+ New Sync` (opens the New Sync Wizard).

**Sync Detail Screen** *(opened by tapping any Sync Card)*:

- Clean summary header: Direction, peer name, status badge, primary button (`Sync Now` / `Resume` / `Pause`).
- **Progress summary**: Committed file count, pending count, live active batch upload/download progress (when transferring), last sync result/error (plain language).
- **Rules & Storage (human-readable)**:
  - **Source side**: Source folder, file filter (`All files` or `jpg, png, mp4`), start mode (`Existing & new files` / `New files only`), max file size. If the receiver explicitly opted in to share a layout preview, displays the informational preview line; otherwise shows *"Organized privately by [Peer Name]"*.
  - **Receiver side**: Private `Save to` destination folder (with **`Open Folder`** button) and active organization preset/template with concrete live example (e.g., `PHOTO/2026-11/IMG_1234.jpg`). Includes an **`Edit Destination & Rules`** button so the receiver can change destination folder or organization rules locally for *future* files without revoking or renegotiating the sync, plus the per-sync toggle **`Share layout preview with sender`** (OFF by default).
- **Controls**:
  - `Pause` / `Resume` toggle.
  - `Stop Permanently` in a danger section with a confirmation dialog explaining that stopping is permanent for this sync, notifies the paired device (or reconciles on reconnect), and previously saved files remain untouched.
  - Once `Stopped`, `Declined`, or `Expired`, replaced by **`Delete Sync from This Device`** with a confirmation dialog; removes the disabled sync locally while recording a lightweight tombstone for peer reconciliation and preserving all received files.
- **Collapsible "Technical Details" accordion** *(closed by default)*: Contract ID, revision number, shortened canonical digest, and a link to jump to filtered Logs.

---

### 4.2 Devices

**Layout**:

1. **Trusted Devices List**:
   - Each card shows: Device display name, connection address (`192.168.1.15:51234`), status badge (`Trusted` or `Revoked`), and a chevron.
   - Tapping a device opens a clean bottom sheet / detail view:
     - **`Test Connection`** (runs `query_peer_capabilities` over mTLS and reports `"Connected • Ready to receive"` or a clear network error).
     - **Verification Code** (formatted short fingerprint for manual re-checking).
     - **Endpoint Address** (editable manual `ip:port` override for LAN testing when a peer's IP changes).
     - **`Remove Trust`** (revokes peer trust behind a confirmation dialog).
2. **Primary Action (`+ Pair Device`)**:
   - Opens the **Pair Device** modal/screen designed for low-friction pairing on both Android and Linux Desktop (`v2` protocol):
     - **`Show My QR` (Host / Desktop-friendly)**:
       - Large, clean, low-density **QR Code** encoding the compact `v2` PEM-less payload (`endpoint`, `device_name`, `cert_fp`, and a single-use 5-minute pairing token `T`, ~100–130 chars).
       - **Short Verification Code** displayed prominently in grouped blocks (e.g., `A4F2 • 9C1B • 7E03`, with tap-to-reveal full fingerprint).
       - **`Copy Compact Invite`** / **`Share Invite`** button (short ~110-char string for cross-subnet or manual fallback — no giant PEM blobs).
       - Shows this device's advertised LAN `ip:port` (with a quick interface/override option if multiple network interfaces exist).
       - **1-Click Incoming Pairing Prompt**: When an Android device scans this QR and completes the channel-bound proof, this screen immediately surfaces an incoming trust confirmation card displaying the phone's **Device Name** and **Short Verification Code** with **`Trust Device`** / **`Reject`** — completing mutual pairing in a single scan + single click without copying anything back to desktop.
     - **`Add Device` (Scanner / Discovery)**:
       - **Scan QR Code** button (Android camera scanner; automatically verifies host fingerprint, sends channel-bound proof, and waits for host's 1-click confirmation).
       - **Nearby on LAN** list (populated by UDP/mDNS discovery; ideal for **Linux ↔ Linux** without cameras): tapping a discovered peer opens an ephemeral TLS handshake and shows an identical **6-digit verification code (SAS)** on both devices with **`Codes Match — Trust Device`** on each side.
       - **Paste Compact Invite** button/field (reads compact `v2` invite string from clipboard and auto-parses it).

---

### 4.3 Files

A single clean tab with a top 2-segment toggle: **`My Folders`** and **`Received`**.

#### Segment 1: My Folders (Source Folders)

- Lists folders registered as sources on this device.
- Each card shows: Friendly label, shortened path / Android folder name, total indexed file count, a compact **`Scan`** icon button, and an **`Open Folder`** button (opens the folder in the OS file explorer where supported).
- **`+ Add Folder`** button:
  - Uses the **native OS folder picker** (Android SAF `ACTION_OPEN_DOCUMENT_TREE` with persisted URI permission; Desktop native folder chooser).
  - Prompts for an optional friendly label (defaults to folder name).
  - Manual path input is available only inside an `"Enter path manually"` fallback option on desktop.
- Does **not** need to render a full scrollable list of every file in the folder by default — users browse files directly in their preferred OS file manager via **`Open Folder`**.

#### Segment 2: Received (Sync Destinations)

- Instead of listing every individual stored file, displays **one clean card per receiving sync destination**:
  - **Title**: Sync name & sending device (e.g., `Camera Roll` • from `Pixel 8`).
  - **Destination path**: Private local folder path (e.g., `~/Pictures/Camera Roll`).
  - **Counts**: Total saved files stored in this destination + how many files were added in the last sync (e.g., `1,248 files • +14 last sync`, or `1,248 files • No new files last sync`), plus timestamp of last received batch.
  - **Primary Action — `Open Folder`**: Opens the destination directory directly in the platform's external file explorer (Linux: `xdg-open`, macOS: `open`, Windows: `explorer`, Android: native Documents/File Manager intent or fallback info if app-private).
- Empty state: `"No received folders yet. Destinations for incoming syncs will appear here."`

---

### 4.4 Logs

Dedicated diagnostic screen tailored for real-network testing and troubleshooting.

**Sticky Top Controls**:

- **`Download Logs`** primary button (always visible, 1 tap):
  - Exports a timestamped plain-text file `orcsync-logs-<device>-<YYYYMMDD-HHMMSS>.log`.
  - **Desktop**: Opens native Save dialog (defaulting to `~/Downloads/`) or saves directly and displays the path in a snackbar.
  - **Android**: Triggers native Save (`ACTION_CREATE_DOCUMENT` / Downloads) or Android Share sheet (`ACTION_SEND`) so the log file can be saved or sent immediately.
- **`Copy`** icon button (copies visible/filtered log text to clipboard).
- **`Clear View`** icon button (clears in-memory UI view without deleting core audit history).
- **Compact Filter Row**:
  - Level chips: `All`, `Info`, `Warn/Error`.
  - Search input for quick keyword filtering (e.g., peer name, `mTLS`, `contract`, `error`).
  - Auto-scroll toggle (follows latest entries while syncing).

**Log Content & Format**:

- Unifies three streams in chronological order:
  1. **Core / Daemon runtime logs** (mTLS connections, peer requests, scan outcomes, transfer progress, errors).
  2. **Core audit events** (`query_audit_events`: peer pairing, trust revocation, contract proposals/approvals/activations/revocations).
  3. **App lifecycle & action logs** (network/Wi-Fi state changes, user actions, IPC/FFI call failures).
- **Plain-text line format**:
  ```text
  2026-11-21T12:34:56.789Z [INFO] [transfer] Sync ctr_1732192000 (rev 1): planned=12 committed=12 bytes=48219040
  2026-11-21T12:35:01.042Z [WARN] [network] Peer 192.168.1.42:49210 unreachable: connection timed out
  ```
- **Exported File Header**: Prepends a short diagnostic header (App version, OS/platform, Device Name, Device ID, LAN listen address, trusted peer count, active contract count, export timestamp).
- **Privacy & Safety**: Strictly omits management tokens, private keys, and raw certificate private material (per `spec/core.md` §16).
- **Performance**: Backed by a bounded ring buffer (e.g., last 5,000 lines in memory + rolling log file on disk up to 5 MB) rendered lazily (`ListView.builder`) in monospace font.

---

### 4.5 Settings (Gear Icon)

Clean settings page (not a bottom tab):

- **Device Name**: View/edit display name advertised in pairing offers and used by peers for `{peer_name}` routing.
- **LAN Network**:
  - Current detected LAN IP & listening port (read-only copyable).
  - Optional fixed peer port setting (default: automatic `0`, or user-set port like `49210` for firewall/LAN testing).
- **Default Received Folder** *(target devices)*: Shows default destination root folder path and available free space.
- **Organization Presets** *(opens dedicated Presets Management page)*: View, create, edit, change icon, duplicate, delete, or restore default destination presets (see §6.1).
- **File Types (Categories)** *(opens dedicated File Types page)*: View and customize how file extensions and MIME types map to `{category}` values such as `PHOTO`, `VIDEO`, `AUDIO`, `DOCUMENT`, or user-defined categories, with a restore-defaults action (see §6.2).
- **About & Storage Safety Notice**: App & core version, plus the concise required disclosure from `spec/core.md` §3 (*"Orcsync saves observed and successfully read file versions. Deleting a file on the sending device never deletes copies already saved on the receiving device."*).

---

## 5. User Flows

### 5.1 Creating a New Sync (Source Flow)

Launched via `+ New Sync` FAB as a clean 3-step guided flow (single scrollable sheet or short step pager):

1. **Choose Target Device**:
   - Tap one of your trusted peers. (If none, inline button to jump to `Pair Device` and return.)
2. **Choose Source Folder**:
   - Tap an existing folder from `My Folders`, OR tap **`+ Pick Another Folder`** to invoke the native folder picker directly inside the wizard.
3. **Configure & Send**:
   - **Sync Name**: Pre-filled from selected folder label (also exposed to the receiver as `{sync_name}`).
   - **Which files**: Default `All files`, plus quick filter presets (e.g., `Photos & Videos (jpg, png, heic, mp4)`, `Documents (pdf, docx, txt)`) and an inline custom extension input.
   - **Starting point**: Simple 2-choice selector — `Existing & new files` *(default)* vs `Only new files from now on`.
   - **More options** *(collapsed by default)*:
     - **Max file size**: **`Unlimited`** *(default)*, `500 MB`, `2 GB`, `10 GB`, `50 GB`, `100 GB`, or custom MB/GB input.
     - **Rename behavior**: `Rename synced file` *(default)* vs `Save new copy` vs `Track rename only`.
     - **Invite expiration**: Default `7 days` (options: `24 hours`, `7 days`, `30 days`).
   - Primary CTA: **`Send Invite`** → persists proposal (`propose_contract`), sends it over mTLS (`submit_proposal_to_peer`), and returns to `Sync` showing status `Pending Approval`.

### 5.2 Reviewing & Approving a Sync (Receiver Flow)

Triggered by tapping **`Review`** on an incoming share proposal card on the receiving device. Designed as a calm, 2-card layout combining [Mockup A](./mockups/mockup-a-minimal-accept.png) (visual preset icon cards & minimal review screen), [Mockup B](./mockups/mockup-b-destination-presets.png) (user-owned presets & opt-in preview toggle), and [Mockup C](./mockups/mockup-c-progressive-two-step.png) (dedicated Preset & Rule Editor view):

1. **Card 1 — Incoming Share Summary**:
   - Compact summary showing Peer name, Sync name, file filter (`All files` or extensions), start mode, and invite expiry.
2. **Card 2 — Save & Organize**:
   - **`Save to` Destination Folder**: Pre-filled with a smart default subfolder (e.g., `<Default Received Folder>/<Sync Name>`) or the selected preset's default folder, with a **`Change`** button invoking the native folder picker. Stored privately on this device and editable later from Sync Detail.
   - **Organization Presets (Visual Icon Cards)**:
     - Clean selectable cards showing each saved preset's **icon**, **name**, and **short subtitle** (`Keep Folders` *(default)*, `By Date`, `Type & Date`, `By Sender & Date`, plus any user-created presets such as `Home Photo Library`).
     - Zero deleted-contract ghost chips! Only intentional presets from the user's Preset Library appear here.
     - Selecting a preset immediately applies its template, timezone, fallback rule, optional default folder, and optional max accepted file size (reverting to the sender's proposed limit when a preset leaves size unlimited).
   - **Single-Line Live Preview**:
     - Evaluated live via `preview_routing` using this peer's name, sync name, and a sample file (e.g., `DCIM/IMG_1234.jpg → ~/Pictures/Vacation Photos/2026-11/IMG_1234.jpg`). Flags invalid templates inline.
   - **Privacy Notice**: Compact lock badge — *"Your destination path and folder layout stay private on this device."*
   - **`Customize…`** button: Opens the dedicated **Preset & Rule Editor** (§5.2.1) for full template, token, fallback, timezone, and file-type customization.
   - **`More options`** *(collapsed by default)*:
     - **Max accepted file size**: Defaults to the **sender's proposed max file size** (`Unlimited` when sender left it unlimited, or the sender's explicit cap), with quick choices `Unlimited`, `500 MB`, `2 GB`, `10 GB`, `50 GB`, `100 GB`, or custom MB/GB input.
     - **Privacy opt-in toggle**: **`Share folder layout preview with sender`** — **OFF by default** (non-binding informational hint for self-owned setups like Phone → personal NAS).
3. **Sticky Footer Actions**: **`Decline`** (`target_reject_contract`) and **`Accept & Start`** (`target_approve_contract`, which saves local policy and pushes approval back to the sender for automatic activation).

#### 5.2.1 Dedicated Preset & Rule Editor View

Opened either from **`Customize…`** on the Approval screen, **`Edit Destination & Rules`** on Sync Detail, or **Settings → Organization Presets**:

- **Preset Identity** *(when editing/creating a preset, or when `"Save as reusable preset"` is toggled on)*:
  - **Preset Name** text field.
  - **Icon Picker**: Curated Material icon grid (folder, calendar, photo library, camera, people/group, movie, audio, document, box, star, home, etc.).
  - Optional **Default Destination Folder** (leave blank to auto-create `<Default Received Folder>/<Sync Name>`).
- **Path & Filename Template**:
  - Editable template input supporting placeholders in **both folders and filenames**.
  - Quick-insert **Token Pills**:
    - File & path: `{filename}`, `{stem}`, `{ext}`, `{rel_dir}`, `{category}`
    - Date & time: `{yyyy}`, `{mm}`, `{dd}`, `{yyyy_mm}`, `{yyyy_mm_dd}`
    - Peer & sync context: `{peer_name}`, `{peer_id}`, `{sync_name}`, `{sync_id}`
    - Collision safety: `{digest8}`
  - Inline tip showing filename conflict-avoidance examples (e.g., `{yyyy}-{mm}/{peer_name}_{filename}` or `{category}/{yyyy}-{mm}/{stem}_{peer_name}.{ext}`).
- **Live Multi-File Preview**: Shows resolved output for representative samples (a photo with EXIF date, a video, a document, and a file missing date metadata) using the active peer/sync context and current File Types registry.
- **Additional Rules**:
  - **Calendar Timezone** (defaults to device local IANA timezone).
  - **Missing-Date Fallback** (defaults to `UNSORTED/{rel_dir}/{filename}`).
  - **Max Accepted File Size** (`Unlimited`, `500 MB`, `2 GB`, `10 GB`, `50 GB`, `100 GB`, or custom).
  - Quick link: **`Manage File Types (PHOTO, VIDEO, …)`** → opens the dedicated File Types page (§6.2).
- When opened from the Approval screen, includes a **`Save as reusable preset`** toggle so a one-off rule can effortlessly become a saved preset card.

### 5.3 Activating & Running a Sync

- **Single-Step Automatic Activation**:
  - When the receiver taps **`Accept & Start`**, the receiver pushes `TargetApproval` directly to the sender over mTLS (and the sender also checks/reconciles pending proposals on foreground/reconnect if it was offline).
  - The sender automatically verifies its original offer bit-for-bit, expiry, and durability/acceptance expectations, sends `ActivateAck`, and marks the sync **`Active`** immediately without requiring a second manual uploader confirmation.
  - Only if the receiver counter-proposed narrower limits/guarantees below sender expectations does the sync enter **`Needs Confirmation`**, prompting the uploader with **`Review & Confirm`**.
- **One-Tap Sync (`Sync Now`)**:
  - Runs `run_scan_and_capture` for the bound source collection(s), then immediately runs `run_remote_ingestion` over mTLS.
  - Displays a clean progress bar / status text (`Scanning…` → `Sending 4 of 12 files…` → `Synced 12 files (46 MB)`).
  - Any partial failure surfaces a concise banner with **`Retry`** and **`View Logs`** buttons.

---

## 6. Organization Presets & File-Type Registry

Instead of automatically surfacing ghost settings from deleted contracts, `orcsync-app` gives users two clean, intentional, device-local configuration libraries (strictly private to this device and never transmitted to peers).

### 6.1 Organization Presets Library

Accessible from **Settings → Organization Presets** and rendered as selectable icon cards on the **Approve Sync** screen.

- **Pre-configured Starter Presets** *(seeded on first launch; every starter preset can be viewed, edited, re-iconed, duplicated, or deleted)*:
  1. **Keep Folders** (`folder_copy`): `{rel_dir}/{filename}` — Preserves the sender's folder structure.
  2. **By Date** (`calendar_month`): `{yyyy}/{yyyy}-{mm}/{filename}` — Organizes chronologically by year and month.
  3. **Type & Date** (`perm_media`): `{category}/{yyyy}-{mm}/{filename}` — Groups by file type (`PHOTO`, `VIDEO`, etc.) and month.
  4. **By Sender & Date** (`group`): `{peer_name}/{yyyy}-{mm}/{filename}` — Separates incoming files by sending device to prevent multi-phone collisions.
- **Preset Data Model**: `id`, `name`, `icon_key`, optional `default_destination_root`, `template`, `fallback_template`, `calendar_timezone`, `naive_timestamp_policy`, optional `max_accepted_file_bytes`, and optional preset-local category overrides.
- **Management Actions**: Create new preset, edit existing preset, change icon, reorder/duplicate, delete preset, and **`Restore Default Presets`**.

### 6.2 File Types (Category Mappings) Page

Accessible from **Settings → File Types** and linked directly from the Preset & Rule Editor. Defines how `{category}` classifies files using **file extensions** and **MIME types**.

- **Pre-configured Starter File Types** *(all editable, removable, and restorable)*:
  - **`PHOTO`**: extensions `jpg, jpeg, png, heic, heif, webp, gif, dng, raw, cr2, cr3, nef, arw`; MIME types `image/*`
  - **`VIDEO`**: extensions `mp4, mov, mkv, avi, webm, m4v, 3gp`; MIME types `video/*`
  - **`AUDIO`**: extensions `mp3, flac, wav, aac, m4a, ogg, opus`; MIME types `audio/*`
  - **`DOCUMENT`**: extensions `pdf, doc, docx, txt, md, xls, xlsx, csv, ppt, pptx, odt`; MIME types `application/pdf, text/*`
  - **`OTHER`** *(system fallback)*: catches any unmatched file.
- **Capabilities**:
  - Add custom file types (e.g., `RAW`, `BOOKS`, `SCREENSHOTS`, `CAD`) with validated path-safe category names.
  - Add/remove extensions (normalized lowercase without dot) and MIME types/wildcards (e.g., `image/x-canon-cr2`, `application/epub+zip`) per type.
  - Inline conflict warning if the same extension or exact MIME type is already assigned to another category (with one-tap reassign).
  - **`Restore Default File Types`** button.
  - Updating file types applies only to newly received files; previously saved files are never moved or renamed.

### 6.3 Source Convenience Defaults

- The source wizard remembers the last-used `selection_start_mode` and `rename_policy` as lightweight preferences and offers built-in file filter shortcuts (`All files`, `Photos & Videos`, `Documents`) without persisting ghost configurations from deleted syncs.

---

## 7. Platform Architecture & Backend Integration

### 7.1 Unified UI, Pluggable Backend

The Flutter UI communicates strictly through a typed Dart `OrcsyncBackend` interface (no direct SQLite access, per `spec/core.md` §4):

```text
Flutter UI (Sync / Devices / Files / Logs / Settings / Presets / File Types)
        │
        ▼
  OrcsyncBackend (abstract Dart service + AppState + PresetStore + FileTypeStore + LogStore)
        ├── DesktopIpcBackend  ──► Local TCP IPC ──► orcsync-daemon (single node)
        └── AndroidCoreBackend ──► FFI / JNI     ──► embedded orcsync-core (cdylib)
                                                      ├── Kotlin SAF Storage Bridge
                                                      ├── Android Keystore / Encrypted Creds
                                                      └── Foreground Service / WorkManager
```

### 7.2 Desktop (Ubuntu / Linux)

- Manages **one** local `orcsync-daemon` instance (stored in standard user data dir, e.g., `~/.local/share/orcsync/`).
- Closing the GUI leaves the daemon running if desired (or cleanly attaches to an already-running daemon on launch).
- Native directory/file pickers for adding source folders, opening local folders directly in the OS file explorer (`xdg-open` on Linux, `open` on macOS, `explorer` on Windows), and exporting `.log` files.

### 7.3 Android

- Embeds `orcsync-core` directly as a native shared library (`liborcsync_core.so` for `arm64-v8a` / `x86_64` via `bridge_execute_management_json` or `flutter_rust_bridge`).
- **Storage**: Uses Android Storage Access Framework (`ACTION_OPEN_DOCUMENT_TREE` + `takePersistableUriPermission`) bridged into `AndroidSafSourceAdapter`. Initial Android release focuses on **Android as Source** (and supports Target receiving into app-private storage if enabled for testing, clearly reporting capabilities per `spec/core.md` §6).
- **Background / Active Sync**: Uses an Android Foreground Service notification during active transfers so the OS does not kill in-flight mTLS sessions, and supports cooperative cancellation.
- **QR & Export**: Native camera QR scanner for `v2` one-way pairing; native Share / Downloads export for logs and received files.

### 7.4 Core & Daemon Enablers

To support real LAN usage and the `v2` design evolution:

1. **LAN Peer Binding & Advertised IP**:
   - Bind mTLS peer listener on `0.0.0.0:<port>` while keeping management IPC strictly on `127.0.0.1`.
   - Advertise non-loopback LAN IPv4 address + bound port in pairing invites and LAN discovery.
2. **Persistent Device Credentials**:
   - Durable storage (mode `0600` credential file / OS Keychain / Android Keystore) so device X.509 identity survives restarts and paired peers remain mutually trusted.
3. **Accessible Runtime Logs**:
   - Tee `orcsync-daemon` / embedded core `tracing` output into a rolling log file (`<data_dir>/logs/orcsync.log`) and expose `get_recent_logs` so the **Logs** tab displays complete core + audit + app diagnostics in one place.
4. **Compact Pairing (`v2`) & SAS Verification**:
   - PEM-less `orcsync://pair?v=2&...` URI (~100–130 chars) with single-use ephemeral token `T`, channel-bound pairing proof endpoint, and 6-digit SAS derivation for LAN-discovered desktop peers.
5. **Private Target Routing, Presets & File Types**:
   - Store receiver routing policies, organization presets, and file-type (extension + MIME) mappings in SQLite; exclude `routing_rule` from `ContractDocument` / `canonical_digest`; support template v2 placeholders (`{peer_name}`, `{peer_id}`, `{sync_name}`, `{sync_id}`).
6. **Single-Step Activation & Large File Limits**:
   - Add `expires_at` to proposals, target-pushed `TargetApproval` + automatic source validation & `ActivateAck`, and raise default `max_transfer_bytes` capability to at least `100 GiB`.

---

## 8. Error Handling & Copy Guidelines

All `orcsync-core` error codes are mapped to concise, friendly UI copy while full technical details go to **Logs**:

| Core Error Code | User-Facing Message | Suggested Action |
| --- | --- | --- |
| `peer_unavailable` | *"Can't reach [Device]. Check that both devices are on the same Wi-Fi."* | `Retry` / `Update Address` |
| `missing_permission` | *"Orcsync no longer has permission to read [Folder]."* | `Re-grant Access` |
| `unavailable_source` | *"[Folder] isn't available right now."* | `Retry` |
| `insufficient_space` | *"Not enough storage space to continue syncing."* | `Open Settings` |
| `contract_mismatch` | *"This sync rule no longer matches [Device]'s settings."* | `View Details` / `View Logs` |
| `integrity_failure` | *"A file failed verification and wasn't saved."* | `Retry` / `View Logs` |
| `unsupported_capability` | *"[Device] doesn't support one of the options in this sync."* | `Adjust Options` |

---

## 9. Repository Layout & Migration Plan

When approved for implementation:

1. Rename existing `orcsync-app/` → `superapp/` and update `run-ubuntu-instance.sh` (or add a dedicated `run-superapp.sh`) so the multi-instance workbench remains fully runnable.
2. Modular layout of `orcsync-app/` (Flutter with `android` and `linux` targets enabled):
   - `lib/backend/` — `OrcsyncBackend` interface, `DesktopIpcBackend`, `AndroidCoreBackend`, error mapper.
   - `lib/models/` — Lightweight view models, compact `v2` pairing payload codec, preset & file-type models.
   - `lib/services/` — `AppLogStore` (merge, filter, export `.log`) and local preference storage.
   - `lib/screens/` — `SyncScreen`, `ContractDetailScreen`, `NewSyncWizard`, `ApproveContractScreen`, `PresetEditorScreen`, `PresetsManagementScreen`, `FileTypesScreen`, `DevicesScreen`, `PairDeviceScreen`, `FilesScreen`, `LogsScreen`, `SettingsScreen`.
   - `lib/widgets/` — Reusable cards, preset icon cards, status pills, token pills, verification code formatter.
3. Implement the `orcsync-core` enablers (§7.4 and [ADR-0001](./adr/0001-design-evolution-v2.md)).
4. Validate end-to-end across a real LAN test (Desktop ↔ Desktop and Android ↔ Desktop).

---

## 10. Real LAN Test Acceptance Checklist

The updated `orcsync-app` is ready for real-network testing when all of the following succeed without touching `superapp`:

- [ ] **Fresh Launch**: App starts cleanly on Android and Ubuntu with an empty-state guide and displays its LAN IP:port.
- [ ] **Streamlined Pairing (`v2`)**: Pair Android and Ubuntu over LAN with a single QR scan on Android + 1-click `Trust` confirmation on Ubuntu (no pasting back), and pair two Linux instances via `Nearby on LAN` + matching 6-digit SAS code.
- [ ] **Restart Persistence**: Restart both the Android app and Ubuntu daemon; paired devices remain trusted and `Test Connection` succeeds over mTLS.
- [ ] **Source Selection**: Pick a real folder on Android (via native SAF picker) and/or Ubuntu (via native folder picker) without manually typing paths.
- [ ] **Single-Step Sync Creation & Private Approval**: Propose a sync from Android → Ubuntu; review and approve on Ubuntu using a visual preset icon card with live preview (zero deleted-contract ghost chips); verify Android automatically transitions to `Active` without a second approval tap, and verify Android does **not** see Ubuntu's destination folder or routing layout unless Ubuntu explicitly enables the opt-in preview toggle.
- [ ] **Presets, File Types & Peer/Sync Tokens**: Create/edit a preset with a custom icon and filename template using `{peer_name}` / `{sync_name}` (e.g., `{category}/{yyyy}-{mm}/{peer_name}_{filename}`), customize a file-type mapping on the File Types page (extension + MIME), and verify received files are organized accordingly.
- [ ] **Large File Support**: Confirm size limit options include `500 MB`, `2 GB`, `10 GB`, `50 GB`, `100 GB`, and `Unlimited` (plus custom input) and multi-gigabyte streaming transfers succeed cleanly.
- [ ] **One-Tap Sync & Received Destinations**: Tap `Sync Now` on Android; files transfer over mTLS and `Files → Received` displays the sync destination card with accurate total count, `+N last sync` count, and a working **`Open Folder`** button that opens the folder in the external file explorer (with zero occurrences of the word "Archive" in the UI).
- [ ] **Detailed Logs & Download**: Open the **Logs** tab on both Android and Ubuntu, inspect detailed transfer/mTLS/audit logs, and export/download the `.log` file successfully.
