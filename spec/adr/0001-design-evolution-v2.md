# ADR-0001: Design Evolution — Streamlined Pairing, Single-Step Activation, Receiver Storage Privacy, User-Managed Presets, Dynamic Routing, and Product Terminology

- **Status**: Accepted (Pending Implementation)
- **Date**: 2026-11-28
- **Related Specifications**: [core.md](../core.md), [app.md](../app.md)
- **Reference UI Mockups**: [Mockup A](../mockups/mockup-a-minimal-accept.png), [Mockup B](../mockups/mockup-b-destination-presets.png), [Mockup C](../mockups/mockup-c-progressive-two-step.png)
- **Originating Design Notes**: [2026-11-28.md](../prompts/2026-11-28.md)

---

## 1. Context

After achieving fast, reliable LAN transfers and a responsive UI in the initial Orcsync version, real-world multi-device usage (Ubuntu desktop ↔ Android phone, plus planned friend-to-friend and family sharing scenarios) surfaced several structural UX, privacy, and product-identity issues:

1. **Pairing friction on Linux**: `PairingOffer` v1 embeds the full X.509 certificate PEM inside a gzipped base64url string (~500–900 characters) and requires manual mutual copy-paste or bidirectional QR exchange. On desktop Linux without a camera (or when copying between devices), this is cumbersome.
2. **Double-approval friction on sync creation**: Creating a sync currently requires three human confirmations (Source proposes → Target approves → Source reviews and activates again), even though the source already explicitly consented to share those files when sending the proposal.
3. **Receiver path and layout leakage**: Although the receiver's root folder (`destination_root`) is kept local, `TargetMappingTerms.routing_rule` (template, timezone, fallback path, overrides) is currently hashed into `ContractDocument.canonical_digest` and transmitted to the sender. In non-self-owned scenarios (such as friends sharing vacation photos), the sender does not need—and should not by default see—how the receiver organizes files locally. Including local layout rules in the bilateral contract also prevents the receiver from reorganizing future incoming files without revoking and renegotiating the contract.
4. **Cluttered receiver approval screen & ghost suggestions**: The automatic `ContractSuggestionCache` persists configurations from deleted/revoked contracts and surfaces them as multiple rows of chips alongside ~25 inline form fields on the approval screen.
5. **Rigid file-type classification & multi-device collisions**: File categories (`PHOTO`, `VIDEO`, `AUDIO`, `DOC`, `OTHER`) are effectively hardcoded with only a minimal per-contract extension override, and routing templates lack peer/sync context variables (e.g. peer name or sync name) needed to avoid filename collisions or visually attribute files arriving from multiple phones into a shared folder.
6. **Low file-size limit presets**: UI size limit presets cap out too low (`2 GB` on source, `10 GB` default on target) for modern 4K/ProRes video and large shared files.
7. **Misleading "Archive" terminology**: The word *"Archive"* is widely associated with compressed archive files (`.zip`, `.tar.gz`) and unnecessarily narrows the product's identity to cold backup, whereas Orcsync's architecture naturally serves broader direct, private file sharing and sync between trusted people and devices without a cloud.

---

## 2. Decision Summary

| # | Area | Decision | Scope |
| --- | --- | --- | --- |
| **D1** | Product identity & terminology | Drop the word **"Archive"** across the UI and product copy; use **Received / Saved**, **Destination Folder / Save to**, and **Sync / Share**. | `app.md`, `core.md` |
| **D2** | Device pairing (`v2`) | Replace full-PEM invites with compact fingerprint + single-use ephemeral token invites; enable one-way QR + channel-bound handshake + 1-click host confirmation for Phone ↔ Desktop, and LAN discovery + 6-digit SAS verification for Desktop ↔ Desktop. | `core.md`, `app.md` |
| **D3** | Contract activation | Eliminate redundant manual uploader confirmation via expiring proposals + target-pushed approval + automatic machine-to-machine `ActivateAck` (prompting uploader only if the receiver downgrades limits/guarantees). | `core.md`, `app.md` |
| **D4** | Receiver path & routing privacy | Move routing rules out of `ContractDocument` / `canonical_digest` into receiver-local storage policy. Keep receiver paths and layouts private by default; allow optional, per-sync, OFF-by-default informational layout preview sharing outside the contract digest. | `core.md`, `app.md` |
| **D5** | Approval UX & Organization Presets | Replace ghost-contract suggestion chips with first-class, user-owned **Organization Presets** displayed as clean icon cards on the Approve screen, backed by a dedicated Preset / Rule Editor view (hybrid of Mockups A, B, and C). | `app.md`, `core.md` |
| **D6** | Customizable File Types | Add a device-local **File Types (Category Mappings)** registry and dedicated management page mapping extensions and MIME types/prefixes to user-editable categories. | `core.md`, `app.md` |
| **D7** | Peer & sync template variables | Extend routing template language to v2 with `{peer_name}`, `{peer_id}`, `{sync_name}`, and `{sync_id}`, usable in both directory segments and filenames, with deterministic path-safe sanitization. | `core.md`, `app.md` |
| **D8** | Large file support | Expand UI size limit options (`500 MB`, `2 GB`, `10 GB`, `50 GB`, `100 GB`, `Unlimited`, plus custom input) and raise default target `max_transfer_bytes` / acceptance defaults for multi-gigabyte streaming transfers. | `core.md`, `app.md` |
| **D9** | Simplified Received Destinations view | Replace full per-file listing in `Files → Received` (Collections) with per-sync destination cards showing total saved files, count added in the last sync, and an **Open Folder** button launching the OS file explorer. | `core.md`, `app.md` |

---

## 3. Detailed Decisions

### D1. Product Identity & Terminology (Eliminating "Archive")

Orcsync is positioned as:

> **Direct, private file sharing and sync between people and devices you trust — with safe, receiver-organized storage and zero cloud.**

This preserves all immutable, non-destructive storage guarantees while encompassing continuous personal phone-to-PC backup, uncompressed friend/family sharing over local Wi-Fi, and future multi-peer shared spaces.

User-facing terminology changes:

| Previous Term | New UI Term | Notes |
| --- | --- | --- |
| `Archive` (Files tab segment) | **`Received`** | Paired with **`My Folders`** |
| `Archive Folder` / `Archive Root` | **`Destination Folder`** / **`Save to`** | Clearer across both backup and sharing |
| `Archived files` / `Archive entries` | **`Received files`** / **`Saved files`** | Plain language |
| `Contract` (UI copy only) | **`Sync`** / **`Share`** | Protocol spec (`core.md`) retains *bilateral contract* for precision |

Existing behavioral disclosures remain mandatory in plain language (e.g., *"Deleting a file on the sending device never deletes copies already saved on the receiving device."*).

---

### D2. Ergonomic, Cryptographically Authenticated Device Pairing (`v2`)

#### Why naive "Android scanned QR = auto-trust" is unsafe
If an Android device simply connects to Linux and claims it scanned the QR without proving possession of a secret from that QR, any attacker on the same Wi-Fi network can race the connection and impersonate Android.

#### Chosen Protocol (`v2`)

1. **Compact PEM-less Pairing Payload**:
   - Invites no longer embed the full X.509 `cert_pem`.
   - Instead, `orcsync://pair?v=2&...` encodes only:
     - `endpoint` (`ip:port`)
     - `device_name`
     - `cert_fp` (32-byte BLAKE3 fingerprint of the host's X.509 certificate)
     - `token` (`T`: 128-bit cryptographically random, single-use, memory-only secret with short TTL, default 5 minutes, revoked immediately when the Pair screen closes or after first use)
   - Total payload size shrinks from ~500–900 chars to ~100–130 chars, producing a low-density, effortlessly scannable QR code and a short copyable string.

2. **One-Way QR + Channel-Bound Handshake (Phone ↔ Desktop)**:
   - Host (e.g., Linux) opens `Pair Device → Show QR`, generating single-use `T` in memory.
   - Scanner (e.g., Android) scans the QR, opens a TLS connection to `endpoint`, and verifies `BLAKE3(host_tls_cert) == cert_fp` (preventing active LAN MitM).
   - Scanner presents its own X.509 client certificate and submits a pairing proof bound to both identities:
     ```text
     proof = HMAC-BLAKE3(T, "orcsync-pair-v2" || host_cert_fp || scanner_cert_fp)
     ```
   - Host verifies `proof` in constant time, **immediately invalidates `T`**, and presents a 1-click confirmation prompt (`[Trust]` / `[Reject]`) displaying the scanner's device name and short verification code.
   - Once confirmed, both devices pin each other's full X.509 certificates received over the verified TLS handshake.

   **Security trade-off analysis**:
   - *Active LAN MitM*: Eliminated — scanner pins `host_cert_fp` from the QR, and `proof` binds `T` to both certificate fingerprints.
   - *Unauthenticated LAN race/spoofing*: Eliminated — attacker cannot forge `proof` without `T`.
   - *Replay*: Eliminated — `T` is single-use and short-lived.
   - *Residual trade-off (shoulder-surfing / someone photographing the QR)*: Mitigated by the host's mandatory 1-click `[Trust]` confirmation displaying the incoming device's name and short fingerprint before persisting trust.

3. **LAN Discovery + Numeric Verification (Linux ↔ Linux / Camera-less)**:
   - Leverage existing LAN discovery (UDP/mDNS) to list nearby peers.
   - Selecting a peer establishes an ephemeral TLS handshake; both devices derive and display the same 6-digit Short Authentication String (SAS) / grouped verification code computed over both certificates (`BLAKE3("orcsync-sas-v2" || sort(fp_a, fp_b))`).
   - Both users confirm the codes match and click `Trust`.

4. **Manual / Cross-Subnet Fallback**:
   - Users can still copy/paste the compact `v2` invite URI (~100–130 chars) when discovery or a camera is unavailable; the full certificate is fetched and pinned against `cert_fp` during TLS connection.

---

### D3. Streamlined Contract Activation (Single-Step User Approval)

Because `core.md` §13 guarantees that **only the source initiates transfers** (the receiver can never pull arbitrary files or trigger scans), requiring a second manual uploader confirmation adds friction without adding confidentiality protection—provided the source verifies that its own offer was not tampered with or downgraded.

#### Chosen Flow

1. **Proposal with Expiry & Expectations**:
   - Source creates and sends a proposal containing `expires_at` (default 7 days, configurable) and its exact `source_mappings` and optional minimum expectations (required durability level, minimum acceptable file-size ceiling if desired).
2. **Target Approval & Push-Back**:
   - Target reviews and approves locally, persisting its acceptance terms and immediately pushing `TargetApproval` back to the source over mTLS. (If the source is temporarily offline, the source pulls/reconciles pending approvals on reconnect or foreground.)
3. **Automatic Source Validation & `ActivateAck`**:
   - Upon receiving `TargetApproval`, the source automatically verifies:
     - `contract_id`, `revision`, `source_device_id`, `target_device_id`, and `source_mappings` match the source's stored proposal bit-for-bit.
     - Proposal is still in `proposed` state (not cancelled/revoked) and `now < expires_at`.
     - Target's acceptance terms satisfy the source's required durability and acceptance bounds.
   - **Normal case (terms match)**: Source automatically records confirmation, sends `ActivateAck` to target, transitions the sync to `Active`, and surfaces a non-blocking notification (*"Home PC accepted 'Camera' — ready to sync"*).
   - **Exception case (counter-proposal / downgrade)**: If the receiver lowered limits below source expectations (e.g. smaller max file size or weaker durability), source transitions to `NeedsConfirmation` and prompts the uploader to explicitly accept or decline the narrower terms.
   - Both nodes still durably record the exact same `canonical_digest` before committing any transfer.

---

### D4. Receiver Path & Routing Privacy

#### Split Between Bilateral Contract and Receiver-Local Storage Policy

- **Bilateral Contract (`ContractDocument` & `canonical_digest`)**:
  - `contract_id`, `revision`, `source_device_id`, `target_device_id`, `expires_at`
  - Protocol/schema versions and capability requirements
  - Source mappings (`mapping_id`, selection semantics, metadata offer, scheduling constraints)
  - Target acceptance terms (`max_accepted_file_bytes`, required publication/durability guarantees)
- **Receiver-Local Storage Policy (strictly private, excluded from `canonical_digest`)**:
  - Destination root folder (`destination_root`)
  - Local `RoutingRule` (template, fallback template, calendar timezone, naive timestamp policy, file-type mapping overrides, collision naming)
  - Optional reference to the preset used to initialize the rule

#### Consequences
- **Private by default**: The sender never sees receiver filesystem paths, folder layouts, timezone, or naming templates.
- **Reorganize anytime without renegotiation**: The receiver can edit a sync's destination folder or organization rules locally at any time. Changes apply strictly to *future* incoming deliveries; already-committed entries remain immutable and are never retroactively moved.
- **Optional explicit opt-in**: Each incoming sync includes a receiver-side toggle **"Share folder layout preview with sender"** (default **OFF**). If turned on (e.g. for self-owned phone → home NAS setups), the receiver may transmit a non-binding rendered example string outside `canonical_digest`.

---

### D5. Receiver Approval UX & User-Managed Organization Presets

The automatic `ContractSuggestionCache` for target routing is retired because persisting configurations from deleted/revoked contracts creates clutter and surprising "ghost" chips.

Instead, we adopt a **hybrid of Mockups A, B, and C**:

1. **Clean 2-Card Approval Screen (Mockup A layout + Mockup B preset model)**:
   - **Card 1 — Incoming Share Summary**: Peer name, sync/folder name, file filter summary, and start mode.
   - **Card 2 — Save & Organize**:
     - `Save to` destination row (pre-filled with smart default subfolder, e.g., `<Default Received Root>/<Sync Name>`, with `Change` picker).
     - **Organization Preset Icon Cards**: Selectable visual cards (icon + short title + concise subtitle) representing the user's **saved presets** (built-in starter presets + any custom user presets).
     - **Single-Line Live Preview**: Real-time sample output evaluated with this peer and sync context (e.g., `DCIM/IMG_1234.jpg → ~/Pictures/Vacation Photos/2026-11/IMG_1234.jpg`).
     - **Privacy Indicator**: Compact lock notice (*"Your destination path and layout stay private on this device"*).
     - **`Customize…` / `Edit Preset`** action opening the dedicated Editor screen.
     - **Collapsed `More options`** accordion: Max accepted file size selector and the OFF-by-default *"Share folder layout preview with sender"* toggle.
   - **Sticky Footer**: `Decline` and `Accept & Start`.

2. **First-Class User-Managed Presets**:
   - Stored in a device-local preset catalog (never populated automatically from deleted contracts).
   - App ships with sensible editable starter presets, such as:
     - **Keep Folders** (`folder_copy` icon): `{rel_dir}/{filename}`
     - **By Date** (`calendar_month` icon): `{yyyy}/{yyyy}-{mm}/{filename}`
     - **Type & Date** (`perm_media` icon): `{category}/{yyyy}-{mm}/{filename}`
     - **By Sender & Date** (`group` icon): `{peer_name}/{yyyy}-{mm}/{filename}`
   - Users can **view, edit, change icon, duplicate, create, or delete** any preset (including built-ins) and restore defaults anytime from **Settings → Organization Presets**.
   - Each preset stores: `id`, `name`, `icon_key`, optional `default_destination_root`, `routing_rule` (template, fallback template, timezone, naive timestamp policy, optional preset-specific category overrides), and optional `max_accepted_file_bytes`.

3. **Dedicated Preset & Rule Editor Screen (Mockup C — Screen 2)**:
   - Spacious separate page/modal used both when clicking `Customize…` during approval (with a *"Save as reusable preset"* toggle) and when creating/editing presets from Settings.
   - Contains: Preset name & curated Material icon picker, optional default folder, template editor with quick-insert token pills, live multi-sample preview (photo, video, doc, missing-date file), calendar timezone, missing-date fallback, max accepted file size, and direct shortcut to **File Types**.

#### Reference UI Mockups

The final v2 UX synthesizes elements from these three design exploration mockups (stored in `spec/mockups/`):

- **Visual preset icon cards & calm 2-card approval screen (Mockup A)**:
  ![Mockup A: Minimal Quick-Accept](../mockups/mockup-a-minimal-accept.png)
- **Intentional user-owned destination presets & opt-in privacy toggle (Mockup B)**:
  ![Mockup B: Destination Presets](../mockups/mockup-b-destination-presets.png)
- **Dedicated spacious Preset & Rule Editor view (Mockup C — Screen 2)**:
  ![Mockup C: Progressive Two-Step Flow](../mockups/mockup-c-progressive-two-step.png)

---

### D6. User-Configurable File-Type (Category) Mappings

To replace rigid `PHOTO` / `VIDEO` / `AUDIO` / `DOC` / `OTHER` classification:

- Introduce a device-local **File Types Registry** managed via **Settings → File Types** (and linked from the Preset Editor).
- Pre-configured with sensible defaults (`PHOTO`, `VIDEO`, `AUDIO`, `DOCUMENT`, with `OTHER` as the unmatched fallback), where every user-editable entry defines:
  - `category_name` (sanitized path-safe label substituted for `{category}`)
  - `extensions`: list of lowercase file extensions without leading dot (e.g., `jpg, jpeg, png, heic, dng, cr3`)
  - `mime_types`: list of exact MIME types or type wildcards (e.g., `image/heic`, `image/*`, `video/*`, `application/pdf`) matched against `ExtractedMetadata.detected_mime` or provider-reported MIME type
- Users can add custom types (e.g., `RAW`, `BOOKS`, `PROJECTS`), modify extensions/MIME lists, rename or delete types, or restore defaults.
- **Deterministic resolution precedence**:
  1. Preset/rule-local explicit override (if configured on a specific preset)
  2. Device-local File Types Registry: exact extension match → exact MIME match → wildcard MIME prefix match (`type/*`)
  3. Unmatched fallback category (`OTHER`)
- Changing file-type mappings affects only newly routed files; existing committed entries are never renamed or relocated.

---

### D7. Peer & Sync Context Variables in Routing Templates (`template_version = 2`)

To prevent filename collisions across multiple devices (e.g., two phones both sending `IMG_0001.jpg` into a shared family folder) and allow organizing by sender or sync:

- Extend the routing template language to **version 2** (strictly backward-compatible with version 1 templates) with four new placeholders:
  - `{peer_name}` — Sanitized display name of the sending device
  - `{peer_id}` — Short stable identifier derived from the sending device ID (8 lowercase alphanumeric chars; unaffected by peer renames)
  - `{sync_name}` — Sanitized sync / mapping label
  - `{sync_id}` — Short stable identifier derived from the contract/sync ID
- **Usable in both directory segments and filenames**:
  - Folder organization: `{peer_name}/{yyyy}-{mm}/{filename}` → `Pixel 8/2026-11/IMG_1234.jpg`
  - Filename prefix: `{yyyy}-{mm}/{peer_name}_{filename}` → `2026-11/Pixel 8_IMG_1234.jpg`
  - Filename suffix before extension: `{category}/{yyyy}-{mm}/{stem}_{peer_name}.{ext}` → `PHOTO/2026-11/IMG_1234_Pixel 8.jpg`
  - Sync + sender attribution: `{sync_name}/{yyyy}/{peer_name}_{stem}.{ext}` → `Vacation Photos/2026/Anna-Phone_IMG_1234.jpg`
- **Deterministic Sanitization**:
  - Dynamic values (`{peer_name}`, `{sync_name}`) are sanitized before path validation: path separators (`/`, `\`), control characters, NUL bytes, and platform-forbidden characters (`<>:"|?*`) are replaced with `_`; traversal sequences (`..`) are rejected/collapsed; leading/trailing whitespace and dots are trimmed; component length is bounded (e.g. max 64 bytes); platform-reserved names (e.g. `CON`, `NUL`) are prefixed; and empty results fall back to `{peer_id}` / `{sync_id}`.
  - Renaming a peer or sync affects only future deliveries; committed entry paths remain immutable.
  - Existing collision-safe suffixing (`__<digest8>`, `__<digest8>__<entry_id>`) remains active as the final safety net so arrival order can never overwrite data.

---

### D8. Large File Support

- **Expanded UI size limit choices**: Replace small capped presets with **`500 MB`**, **`2 GB`**, **`10 GB`**, **`50 GB`**, **`100 GB`**, and **`Unlimited`** (plus custom numeric MB/GB entry).
- **Higher defaults**:
  - Source default: **`Unlimited`** (no artificial sender cap unless the user chooses one).
  - Target default per-sync acceptance limit: **`Unlimited`** (bounded by target node capability `max_transfer_bytes`).
  - Target node default `max_transfer_bytes` capability: raised from `50 GiB` to **`100 GiB`** (configurable higher where filesystem and disk space permit; transfers are strictly streamed and resumable without buffering full files in RAM).
- **Numeric safety**: Byte counts remain unsigned 64-bit (`u64`) in Rust core and SQLite; `null` / `None` represents unlimited (bounded only by target capability and free disk space) across management JSON/IPC/FFI boundaries.

---

### D9. Simplified Received Destinations View with External File Explorer Launch

Listing thousands of individual stored files inside Orcsync's `Files` tab adds rendering overhead and duplicates what the user's native file manager already does better.

- **Per-Sync Destination Summary Cards**: `Files → Received` displays one card per receiving sync destination rather than an exhaustive list of every stored file. Each card shows:
  - Sync name & sending device name
  - Local destination folder path
  - **Total stored files** in that sync destination
  - **Files added in the last sync** (e.g., `+14 last sync` along with last-sync timestamp), backed by a lightweight per-sync summary query in `orcsync-core`
  - **`Open Folder`** action launching the local directory in the external OS file explorer (Linux `xdg-open`, macOS `open`, Windows `explorer`, Android external file manager / Documents intent where accessible)
- **Source folders (`My Folders`)** similarly keep folder-level summaries (total indexed count + `Scan` + `Open Folder`) without forcing an in-app full-file browser.
- **Core catalog preserved**: `orcsync-core` still maintains the full SQLite catalog and per-entry recovery metadata for deduplication, crash recovery, and programmatic export/diagnostics; only the primary UI presentation is simplified.

---

## 4. Security & Invariants Check

All core guarantees in [core.md](../core.md) §3 remain intact:

- **Explicit pairing & mutual TLS**: Pairing `v2` still requires out-of-band fingerprint verification (via QR or 6-digit SAS) and explicit user confirmation on both sides before persisting trust.
- **No unauthorized pull**: Only the source initiates transfers; single-step activation verifies source mappings bit-for-bit and never expands what the source consented to share.
- **Immutability & crash consistency**: Moving routing rules to receiver-local policy preserves immutability of committed entries, atomic publication, collision safety, and independent catalog recovery.
- **Data minimization**: Excluding local routing rules from bilateral contracts strictly *improves* privacy compared to v1.

---

## 5. Migration & Compatibility Notes

1. **Protocol versioning**:
   - Pairing URI uses `v=2` (`orcsync://pair?v=2&...`); `v=1` invites MAY remain readable during a transition window for backwards compatibility.
   - Routing template version increments to `2` while accepting all valid `v=1` templates unchanged.
   - Contract document schema version increments cleanly to reflect removal of `routing_rule` from `TargetMappingTerms` and addition of `expires_at`.
2. **Local state migration**:
   - SQLite migration creates tables for `organization_presets`, `file_type_mappings`, and receiver-local `contract_routing_policies` (migrating existing contracts' routing rules into local policies automatically).
   - `orcsync-app` retires `ContractSuggestionCache` for target routing, seeding default presets and file-type mappings on first launch.
3. **Internal identifier transition**:
   - Existing Rust/SQLite internal names (such as `archive_entries` or `export_archive_entry`) may be aliased or renamed incrementally during implementation so migrations stay safe and testable, while all user-facing strings drop "Archive" immediately.
