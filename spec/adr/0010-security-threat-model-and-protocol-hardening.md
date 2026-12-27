# ADR-0010: Security Threat Model, Protocol Hardening & Store-Readiness Guardrails

- **Status**: Implemented (Phases 1–2)
- **Date**: 2026-12-27
- **Applies to**: `orcsync-core` (Protocol v2, mTLS, Pairing v2, UDP discovery, ingestion, storage, IPC, backup, logging) and `orcsync-app` (Android manifest/SAF/release build, Desktop IPC, invite codecs, Pairing & Settings UX).
- **Wire Compatibility**: Fully compatible with Protocol v2 (`CURRENT_PROTOCOL_VERSION = 2`); no breaking wire changes for legitimate clients.

---

## 1. Context & Big-Picture Motivation

Orcsync is a direct, zero-cloud, LAN-first peer-to-peer file sync system operating across Android, Linux, Windows, and macOS. Before publishing to public app stores (Google Play, desktop distributions), Orcsync must be hardened not only for benign home Wi-Fi networks, but also for **hostile shared networks** (cafés, hotels, airports, offices), **co-installed untrusted Android apps**, **multi-user desktop environments**, **Android cloud/ADB backup extraction**, and **compromised or lost paired devices**.

A comprehensive security audit confirmed that Orcsync's **core cryptographic design is sound**:
- All post-pairing peer traffic uses BLAKE3-pinned mutual TLS (`rustls`, TLS 1.2/1.3, `ring`) with per-frame revocation checks.
- Pairing v2 QR offers bind a 128-bit random token to both leaf certificates via a keyed-BLAKE3 proof over a server-fingerprint-pinned TLS connection.
- Untrusted TLS clients are strictly isolated to three pairing RPCs (`PairV2Submit`, `PairV2SasHello`, `PairV2PollStatus`).
- Receiver routing and collision policies enforce strict path validation, non-destructive publication, and BLAKE3 verification before replacing files.

However, the audit identified concrete vulnerabilities around the **protocol edges, resource bounds, OS/storage boundaries, and Android release packaging** that can be abused for peer hijacking, denial-of-service, private-key extraction, or filesystem escape. This ADR establishes Orcsync's formal **threat model**, defines **10 architectural security decisions (D1–D10)** showing how each measure contributes to defense-in-depth, and documents the **exact UX impact** of every change.

---

## 2. Trust Boundaries & Threat Model

### 2.1 Trust Zones

```
+-------------------------------------------------------------------+
| Zone 0: Untrusted Network (Public Wi-Fi, Shared LAN, Rogue AP)    |
|  - Active/passive eavesdroppers, packet spoofers, port scanners   |
|  - Unauthenticated devices hitting TCP :49210 or UDP :42024       |
+-------------------------------+-----------------------------------+
                                |  Pinned mTLS / Pairing Gate
+-------------------------------v-----------------------------------+
| Zone 1: Trusted Peer Boundary (Paired Orcsync Devices)            |
|  - Authenticated via BLAKE3-pinned X.509 client certificate       |
|  - May later be lost, stolen, or compromised before revocation    |
+-------------------------------+-----------------------------------+
                                |  Contract & Storage Containment
+-------------------------------v-----------------------------------+
| Zone 2: Local Device / OS Environment                             |
|  - Co-installed Android apps (loopback TCP, backup/restore)       |
|  - Other OS users on shared Linux/macOS/Windows desktops          |
|  - Malformed local media files & untrusted QR/invite strings      |
+-------------------------------+-----------------------------------+
                                |  Local IPC / FFI / App Sandbox
+-------------------------------v-----------------------------------+
| Zone 3: Trusted Computing Base (orcsync-core + orcsync-app)       |
|  - Private key, SQLite DB, user-approved folders                  |
+-------------------------------------------------------------------+
```

### 2.2 Threat Classes In Scope

| Class | Adversary & Capabilities | Primary Abuse Goals |
| --- | --- | --- |
| **T1. Unauthenticated Network Adversary** | Any host on the same Wi-Fi/LAN. Can sniff/inject UDP `42024`, open arbitrary TCP/TLS connections to `:49210`, replay/forge pairing frames, and hold open slow sockets. | Hijack a trusted peer's identity, disrupt QR pairing, crash/OOM the app or daemon, freeze migrations via Slowloris, blackhole syncs via spoofed UDP, track users across public Wi-Fi networks. |
| **T2. Compromised or Malicious Trusted Peer** | A previously paired device that was stolen, compromised, or turned adversarial before the user revokes it. Holds a valid pinned mTLS certificate. | Escape destination folders or overwrite unrelated files, bypass file-size/offset bounds, crash the receiver, exhaust disk/inodes/CPU via manifest or refresh floods, tamper with another peer's contracts. |
| **T3. Filesystem & Content Boundary Attacks** | Crafted files inside a synced folder, pre-existing symlinks in a destination folder, or untrusted QR/invite text scanned from an external source. | Write received files outside the chosen destination folder, create Windows NTFS Alternate Data Streams, trigger Rust panics/crashes via malformed EXIF/media headers, OOM the app via decompression bombs. |
| **T4. Device-Local Adversary & Backup Extraction** | Co-installed Android apps with `INTERNET` permission, Google Auto Backup / `adb backup`, or another local user on a shared Linux/macOS machine. | Extract the device's mTLS private key and Direct Link Wi-Fi passphrases, exhaust local loopback server threads, intercept secrets during file-creation race windows, redirect desktop IPC to steal `management.token`. |
| **T5. Social Engineering & Approval Fatigue** | Remote LAN attacker without cryptographic credentials targeting the human user. | Spam spoofed pairing requests ("My Phone", "Work Laptop") on public Wi-Fi until the user clicks Accept; collide with an existing trusted device's ID to silently take over active syncs. |
| **T6. Data Leakage & Store-Release Hygiene** | Accidental exposure of secrets via exported logs, weak/unencrypted backups, cleartext network regressions, or debug-signed / un-minified store builds. | Leak tokens/passphrases in diagnostic logs, enable offline brute-force of exported backups, ship insecure Android builds to Play Store. |

### 2.3 Explicit Non-Goals (Out of Scope)

The following threats lie outside the application's trust boundary and are not mitigated by Orcsync alone:
- A rooted/jailbroken phone or compromised OS kernel with root/SYSTEM privileges.
- Malware running inside the **same desktop OS user account** with read access to the user's home directory and files.
- Physical access to an unlocked device with an active Orcsync UI session.
- Side-channel cryptanalysis of `ring` / `blake3` / `rustls` primitives (delegated to audited upstream libraries).

---

## 3. Architectural Decisions

### D1: Cryptographic Peer Identity Immutability & Anti-Hijacking
- **Mitigates**: **T1**, **T2**, **T5**
- **Problem**: `trusted_peers` uses `device_id` as its primary key, and `approve_and_pair_peer` unconditionally calls `upsert_trusted_peer`. Because `device_id` is broadcast in cleartext over UDP `42024`, a LAN attacker can claim an existing trusted peer's `device_id`. Approving that request (or scanning a malicious QR with a colliding `device_id`) silently replaces the trusted peer's pinned certificate and hands all existing sync contracts to the attacker. Furthermore, `InitiateQrPairingV2` does not verify `host_device_id == offer.device_id`, and `record_inbound_proposal` does not check `existing.source_device_id == proposal.source_device_id` on an existing `contract_id`.
- **Decision**:
  1. **Reject `device_id` fingerprint replacement**: `approve_and_pair_peer` (and `store.upsert_trusted_peer` / `approve_pending_pairing` / `poll_outbound_pairing_v2`) MUST fail with `ErrorCode::Unauthorized` if a non-revoked trusted peer with the same `device_id` already exists with a **different** `cert_fingerprint_blake3`. Re-keying a device requires explicit user removal/revocation first.
  2. **Reject conflicting `device_id` on inbound pairing**: `PairingSessionManager::register_sas_hello` and `submit_qr_pairing` MUST reject incoming pairing requests claiming the local node's own `device_id` or a currently trusted (non-revoked) peer's `device_id` with a different fingerprint.
  3. **Verify QR host identity match**: `InitiateQrPairingV2` MUST assert `host_device_id == offer.device_id` and `host_cert_fingerprint_blake3 == offer.cert_fingerprint_blake3` before recording the outbound session or trusting the peer.
  4. **Contract proposal sender immutability**: `ContractManager::record_inbound_proposal` MUST verify `existing.source_device_id == proposal.source_device_id` whenever `proposal.contract_id` already exists locally.

---

### D2: Explicit Opt-In Pairing Window & Pairing v2 Abuse Controls
- **Mitigates**: **T1**, **T5**
- **Problem**: `PeerTargetServer` always accepts untrusted TLS clients and queues unlimited `PairV2SasHello` requests even when the user never opened the Pair screen—enabling OOM floods and approval-fatigue popups on public Wi-Fi. In addition, `verify_and_consume_qr_proof` clears `active_qr` *before* checking the proof (allowing any LAN attacker to permanently cancel a legitimate QR session with one bogus frame), and `PairV2PollStatus` does not bind `request_id` to the requester's certificate fingerprint.
- **Decision**:
  1. **Opt-in pairing window for `PairV2SasHello`**: `PeerTargetServer` MUST accept `PairV2SasHello` only while an active pairing session window is open (`StartPairingSessionV2`, which `PairDeviceScreen` and `DirectLinkScreen` already open on entry and cancel on exit, with a 5-minute TTL). When no pairing window is open, `PairV2SasHello` is rejected immediately with `ErrorCode::Unauthorized` ("Target device is not currently accepting pairing requests").
  2. **Verify-before-consume QR proof**: `verify_and_consume_qr_proof` MUST verify expiration and constant-time keyed-BLAKE3 proof **before** consuming `active_qr`. Invalid proofs leave the active QR intact and increment a per-IP/session failure counter (max 10 invalid attempts per QR session before rotating/locking).
  3. **Bind `PairV2PollStatus` to requester fingerprint**: `PairV2PollStatus` MUST return `NotFound`/`Unauthorized` unless `request.peer_cert_fingerprint_blake3 == peer_fp`.
  4. **Strict pairing bounds**:
     - Cap `pending_requests` to at most **16** entries total and **1** active pending request per `(peer_fp or source IP)`.
     - Expire pending pairing requests after **120 seconds**.
     - Reject peer certificates larger than **8 KiB DER**, `display_name` longer than **64 chars** (or containing control chars), and invalid `device_id`.

---

### D3: Transport Concurrency Caps, Timeouts & Slowloris Defense
- **Mitigates**: **T1**, **T2**, **T4**
- **Problem**: `PeerTargetServer::spawn_listener` spawns an unbounded number of Tokio tasks with no concurrency semaphore and no read timeout after the TLS handshake. An unauthenticated LAN attacker can open thousands of sockets, claim 4 MiB frames, and stall indefinitely—exhausting memory/FDs and holding `IncomingSessionGuard` (which blocks local migrations). `LoopbackManagementServer` similarly lacks connection limits and read timeouts.
- **Decision**:
  1. **Connection semaphores**:
     - `PeerTargetServer`: global cap of **32** concurrent TCP connections, with a separate sub-cap of **6** concurrent *untrusted* (pairing) connections so pairing floods can never starve trusted peer syncs.
     - Reject excess connections immediately (drop TCP stream before TLS handshake).
  2. **Strict deadlines & frame caps**:
     - Untrusted pairing connections: **10-second** total connection deadline, **64 KiB** max frame size (`MAX_PAIRING_FRAME_BYTES`), max **1** request per connection.
     - Trusted peer connections: **60-second** idle read timeout on `read_frame` and `StreamDelivery` chunk reads (reset on every progress chunk so multi-GB transfers over slow Wi-Fi succeed without issue, while stalled/Slowloris sockets are closed and release `IncomingSessionGuard`).
  3. **Per-IP rate limiting for untrusted pairing**: Token-bucket limit (e.g., 10 untrusted pairing attempts/minute per source IP) in `PeerTargetServer`.
  4. **Loopback Management IPC hardening**: Cap `LoopbackManagementServer` to **32** concurrent connections (exempting long-lived `SubscribeEvents` streams via a dedicated sub-cap of 8) and apply a **30-second** request-read timeout on command connections.

---

### D4: Authenticated Peer Endpoint Updates & Discovery Hardening
- **Mitigates**: **T1**
- **Problem**: UDP `42024` discovery datagrams carry `device_id` and `cert_fingerprint_blake3` in cleartext. Any LAN attacker can copy both values and forge an `Announce` (or `direct_link: true`) datagram from an arbitrary IP, immediately overwriting `trusted_peers.endpoint_addr` (or setting an ephemeral endpoint that overrides SQLite) and blackholing syncs. Meanwhile, `LanAndManualDiscoveryAdapter::peers` grows without bound on random `device_id`s, and the passive UDP responder answers unlimited unsolicited `Probe`s on public Wi-Fi.
- **Decision**:
  1. **Never blindly overwrite a trusted peer's `endpoint_addr` from unauthenticated UDP**:
     - Treat incoming UDP `Announce` endpoints for a known trusted peer as **unverified candidate addresses**.
     - Persist the new `endpoint_addr` into SQLite (or promote an ephemeral endpoint) **only after** a pinned-mTLS `Ping`/`Pong` handshake to that candidate address succeeds and cryptographically proves the trusted peer holds the pinned private key at that IP/port.
     - If the current persisted endpoint is already reachable, ignore conflicting unverified UDP announcements.
  2. **Bound discovery state**: Cap `LanAndManualDiscoveryAdapter::peers` to **128** entries with TTL eviction (5 minutes) and validate `device_id` / `cert_fingerprint_blake3` / `display_name` lengths before inserting.
  3. **Rate-limit passive UDP `Probe` replies**: Enforce a token bucket (e.g., max 1 reply per 2 seconds per source IP, 5/sec global) to prevent amplification and battery drain.

---

### D5: Wire-Boundary Input Validation, Arithmetic Safety & Trusted-Peer Resource Bounds
- **Mitigates**: **T2**, **T3**
- **Problem**:
  - `define_id!` derives `#[serde(transparent)]` `Deserialize`, bypassing `validate_identifier()` on all wire IDs, and `validate_identifier()` allows `.` and `:` (risking Windows NTFS Alternate Data Streams and traversal in staging/recovery filenames).
  - `receive_delivery_chunk` uses unchecked `offset + (bytes.len() as u64) > st.byte_len` (wrapping on `u64::MAX` in release builds).
  - `OfferManifests` and `RequestContractRefresh` allow unbounded batch sizes, `os_available_space_bytes` returns `None` on Windows (disabling `min_free_bytes`), and admission checks free space per-file instead of across cumulative active stagings.
- **Decision**:
  1. **Strict deserialization-time ID validation**: Tighten `validate_identifier()` to ASCII `[A-Za-z0-9_-]` (length `1..=128`, forbidding `.`, `:`, `/`, `\`) and implement custom `Deserialize` inside `define_id!` so invalid IDs are rejected at the JSON boundary across Peer RPCs, Management IPC, and Android SAF/local path builders.
  2. **Checked chunk/stream arithmetic**: Replace `+` and `saturating_add` in `archive/publish.rs` with `checked_add`, rejecting overflow or out-of-range offsets with `ErrorCode::ValidationError`.
  3. **Bounded trusted-peer ingestion & refresh**:
     - Cap `OfferManifests` to **256** manifests per RPC and cap total open staging files per contract (e.g., **512**) so a compromised peer cannot exhaust inodes/SQLite without completing transfers.
     - Cap `RequestContractRefresh` to **256** unique `missing_items` per request (deduplicating by `archive_entry_id`) and serialize refresh worker execution per contract (at most 1 active refresh task per contract).
  4. **Cross-platform disk space enforcement**: Implement `os_available_space_bytes` on Windows via `windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW`, and subtract total in-flight reserved staging bytes when checking `min_free_bytes` during admission.

---

### D6: Destination Symlink Containment & Safe Media/Invite Parsing
- **Mitigates**: **T2**, **T3**, **T5**
- **Problem**:
  - Desktop `LocalFilesystemTargetAdapter` does not verify that intermediate directories under `self.root` are non-symlink directories during `resolve_publish_path` / `publish_staged` / `publish_staged_replace`, and checks `final_path` with `tokio::fs::metadata` (follows symlinks) instead of `symlink_metadata`.
  - `metadata.rs::parse_exif_datetime` slices UTF-8 strings by fixed byte offsets (`&cleaned[0..10]`, `&cleaned[11..19]`), causing a guaranteed **Rust panic** on non-ASCII bytes in EXIF timestamps (crashing the daemon or aborting Android FFI). `parse_ifd_entries` uses unchecked offset arithmetic that can overflow on 32-bit targets.
  - Legacy `PairingInviteCodec.decode` calls unbounded `gzip.decode(...)` in Dart, enabling OOM decompression bombs from crafted QR/pasted text.
- **Decision**:
  1. **Symlink containment on desktop publish**: Add a shared `ensure_no_symlink_components(root, rel_path)` helper using `tokio::fs::symlink_metadata` on every ancestor directory from `self.root` down to `final_path` (plus `symlink_metadata` on `final_path` itself). Reject publication with `ErrorCode::ValidationError` if any component is a symlink.
  2. **Panic-free metadata parsing**: In `metadata.rs`, require `cleaned.is_ascii()` before slicing in `parse_exif_datetime` and replace all offset/length additions and multiplications across JPEG/TIFF/PNG/ISOBMFF parsers with `checked_add`/`checked_mul`.
  3. **Bounded legacy invite decompression**: Enforce a strict **64 KiB** decompressed byte ceiling (and **16 KiB** compressed input cap) in `PairingInviteCodec.decode` using chunked `GZipCodec` decoding (or remove legacy v1 gzip decoding once no longer required).

---

### D7: Android Backup Exclusion, Network Security Policy & Store Release Config
- **Mitigates**: **T4**, **T6**
- **Problem**: `AndroidManifest.xml` omits `android:allowBackup="false"`, `dataExtractionRules`, `fullBackupContent`, and `usesCleartextTraffic="false"`. By default, Android Auto Backup / `adb backup` can copy `files/orcsync/credentials/credentials.json` (mTLS private key + Direct Link passphrases) and `orcsync.db` to Google Drive or over ADB. `build.gradle.kts` also signs release builds with debug keys and does not explicitly enable R8 shrinking.
- **Decision**:
  1. **Disable Android backups & device-transfer extraction**:
     - Set `android:allowBackup="false"` on `<application>`.
     - Add `res/xml/backup_rules.xml` (`fullBackupContent`) and `res/xml/data_extraction_rules.xml` (`dataExtractionRules` for API 31+) explicitly excluding all app files and databases from cloud backup and D2D transfer.
  2. **Restrict cleartext traffic to loopback only**:
     - Set `android:usesCleartextTraffic="false"` and `android:networkSecurityConfig="@xml/network_security_config"`.
     - Allow cleartext strictly for `127.0.0.1` (`SafBridgeServer`) and deny cleartext everywhere else.
  3. **Store-ready Android release config**:
     - Load release keystore credentials from gitignored `android/key.properties` / CI env vars (never falling back silently to debug signing on CI release builds).
     - Enable `isMinifyEnabled = true` and `isShrinkResources = true` for release builds, keeping verified ProGuard rules for ML Kit barcode scanning and JNI/FFI entrypoints.

---

### D8: Local IPC, Android SAF Bridge & Secret-File Hygiene
- **Mitigates**: **T4**
- **Problem**:
  - Secret files (`management.token`, `credentials.json`, exported backups) are written with default umask and `chmod 0600` afterward (TOCTOU window), `data_dir` and `daemon_info.json` use default permissions, and `orcsync-daemon` falls back to world-writable `/tmp/orcsync-daemon-data`.
  - `SafBridgeServer` uses an unbounded `Executors.newCachedThreadPool()` and non-constant-time token comparison (`!=`), letting co-installed Android apps exhaust threads on `127.0.0.1:<port>`.
  - `DesktopIpcBackend` does not verify `_host` from `daemon_info.json` is loopback before sending `management.token`, kills `pid` from `daemon_info.json` without verifying process ownership, and searches `Directory.current` / 8 parent dirs in release builds.
- **Decision**:
  1. **Atomic Unix permissions & no `/tmp` fallback**:
     - Create `data_dir` with mode `0700` on Unix.
     - Write `management.token`, `credentials.json`, `daemon_info.json`, and backup exports to a temp file created atomically with `OpenOptionsExt::mode(0o600)` before writing bytes, then atomically rename into place.
     - Remove the `/tmp/orcsync-daemon-data` default fallback in `orcsync_daemon.rs`; default to the user's XDG/platform app-data dir or fail with an explicit error if unresolved.
  2. **Harden `SafBridgeServer`**:
     - Replace `newCachedThreadPool()` with a bounded `ThreadPoolExecutor` (max 16 threads, bounded queue, rejecting excess sockets immediately) and use a short 5s header-read timeout.
     - Compare `X-Orcsync-Saf-Token` using `MessageDigest.isEqual(a.toByteArray(), b.toByteArray())`.
  3. **Harden `DesktopIpcBackend`**:
     - Validate `_host == '127.0.0.1' || _host == '::1'` before connecting or transmitting `management.token`.
     - Prefer authenticated `shutdown_daemon` IPC before falling back to PID termination, and on Linux/macOS verify the target PID's executable name contains `orcsync-daemon` before sending `SIGTERM`/`SIGKILL`.
     - Restrict `Directory.current` / parent-directory `orcsync-core/target/...` daemon lookup to debug builds (`kDebugMode`).

---

### D9: Backup Cryptography & Sensitive-Data Log Redaction
- **Mitigates**: **T4**, **T6**
- **Problem**: Backup encryption uses PBKDF2-HMAC-SHA256 with `100,000` iterations (below OWASP's `600,000` baseline) and allows unencrypted export containing the device's raw mTLS private key. `RuntimeLogBuffer::redact_sensitive_tokens` only strips `orc_mgmt_` and `BEGIN PRIVATE KEY`, missing `X-Orcsync-Saf-Token`, pairing tokens (`t=`), Direct Link passphrases (`p=`), and PEM blocks.
- **Decision**:
  1. **Strengthen backup encryption**:
     - Bump default PBKDF2-HMAC-SHA256 iterations for new exports to **600,000** (while remaining backwards-compatible when importing existing `100,000`-iteration backups via the stored `kdf_iterations` header).
     - Require a non-empty passphrase (minimum 8 characters) whenever exporting a backup that includes device identity credentials (`credentials.json` / private key) so users cannot inadvertently save plaintext private keys to cloud drives or email.
  2. **Expand log redaction**:
     - Update `logging.rs::redact_sensitive_tokens` to redact `orc_mgmt_*`, `X-Orcsync-Saf-Token` / `saf_token=*`, `orcsync://` query secrets (`t=...`, `p=...`), `passphrase=*`, and any `-----BEGIN ... PRIVATE KEY-----` block.

---

### D10: Post-Launch Security Roadmap (Tracked Follow-Ups)
To keep pre-store scope disciplined while continuing to raise the bar after launch:
1. **OS Hardware/Keychain-Backed Private Key Storage**: Migrate `device_identity_key_pem` and Direct Link passphrases from `credentials.json` into Android Keystore / EncryptedSharedPreferences, macOS Keychain, Windows DPAPI, and Linux Secret Service (with safe fallback when headless).
2. **Optional "Public Wi-Fi / Quiet Mode"**: Settings toggle to disable passive UDP `42024` discovery responses while on untrusted networks (trusted peers can still connect directly or initiate outbound syncs).
3. **Automated Security CI Gates**: Add `cargo audit` (RustSec advisory check) and property/fuzz targets for `metadata.rs`, `routing/naming.rs`, and `protocol.rs` deserialization in GitHub Actions.

---

## 4. Defense-in-Depth Coverage Matrix

| Decision | T1 (Unauth LAN) | T2 (Compromised Peer) | T3 (FS & Content) | T4 (Local OS / Backup) | T5 (Social Eng.) | T6 (Leaks / Store) |
| --- | :---: | :---: | :---: | :---: | :---: | :---: |
| **D1: Peer Identity Immutability** | Primary | Secondary | — | — | Primary | — |
| **D2: Pairing Window & Bounds** | Primary | — | — | — | Primary | — |
| **D3: Transport Caps & Timeouts** | Primary | Primary | — | Secondary | — | — |
| **D4: Verified UDP Endpoints** | Primary | — | — | — | — | — |
| **D5: Wire IDs, Checked Math, Quotas** | — | Primary | Primary | — | — | — |
| **D6: Symlink Containment & Safe Parsers** | — | Primary | Primary | — | Secondary | — |
| **D7: Android Backup & Release Config** | — | — | — | Primary | — | Primary |
| **D8: IPC, SAF Bridge & Atomic Perms** | — | — | — | Primary | — | Secondary |
| **D9: Backup KDF & Log Redaction** | — | — | — | Secondary | — | Primary |

**Defense-in-depth example (what happens if one layer fails)**:
- Even if a LAN attacker learns a trusted peer's `device_id` and `cert_fingerprint_blake3` via UDP `42024`, **D4** prevents them from hijacking the peer's endpoint without holding its private key, **D2** blocks unsolicited pairing requests when the user isn't on the Pair screen, and **D1** prevents replacing the trusted peer's certificate even if the user mistakenly taps Approve.
- Even if a trusted peer is compromised after pairing, **D5** blocks ID injection, integer overflows, and disk/inode/CPU exhaustion, **D6** blocks symlink escapes and parser crashes, and Orcsync's existing BLAKE3-verified collision guard prevents overwriting unrelated files.

---

## 5. User Experience (UX) Impact Analysis

A core design goal of this ADR is **maximum security with minimal user friction**. Most hardening measures are completely invisible during normal usage.

### 5.1 Zero UX Change (Completely Invisible to Legitimate Users)
- **QR Code Pairing & Direct Link QR Pairing** (D1, D2): Unchanged — the host already opens `PairDeviceScreen` or `DirectLinkScreen` to display the QR code, which automatically opens the pairing window.
- **Background Syncs & Auto-Reconnect** (D3, D4): Unchanged — trusted peers authenticate over pinned mTLS and verify any IP change transparently in a single `Ping`/`Pong` (~5 ms on LAN) before updating the saved address.
- **File Transfers, Routing & Saved Files** (D5, D6): Unchanged — normal filenames, multi-GB streaming, and destination folders behave identically; corrupted EXIF headers now produce a benign metadata warning instead of crashing the app; Windows now respects the low-disk-space safety guard just like Linux/Android.
- **Local IPC, SAF Bridge & Log Redaction** (D8, D9): Unchanged — transparent performance/security hardening under the hood.

### 5.2 Visible UX Changes (Intentional & Minimal)

| Area | What Changes for the User | Why It Matters | Recommended User-Facing Copy |
| --- | --- | --- | --- |
| **1. Nearby (LAN SAS) Pairing** (D2) | When pairing two devices via **Nearby** (without scanning a QR), the receiving device must also have **Pair Device** open to accept incoming pairing requests (just like Bluetooth pairing mode). Unsolicited pairing popups will no longer appear randomly on the Devices tab on public Wi-Fi. | Eliminates approval-fatigue spam and OOM floods on shared Wi-Fi networks. | Sender hint if target isn't in pairing mode: *"Open Pair Device on the other device so it can accept your request."* |
| **2. Device ID Conflict Guard** (D1) | If an incoming or QR pairing claims the `device_id` of an already-trusted device with a different security key, Orcsync blocks the pairing instead of silently overwriting the trusted device. | Prevents an attacker from hijacking existing syncs via a colliding device ID. | *"A trusted device with this ID already exists using a different security key. Remove the existing device first before pairing again."* |
| **3. Encrypted Backup Passphrase** (D9) | Exporting a backup in Settings requires entering a passphrase (at least 8 characters); the passphrase field is no longer optional for full identity backups. (Exporting takes ~0.3–0.6s longer due to 600k PBKDF2 rounds.) | Prevents users from accidentally saving plaintext mTLS private keys to cloud drives or email. | *"Set a passphrase (at least 8 characters) to protect your device's private security key in this backup file."* |
| **4. Android Cloud Backup Disabled** (D7) | Moving to a new Android phone will no longer auto-restore Orcsync's device identity via Google Auto Backup; users restore via Orcsync's encrypted **Import Backup** or re-pair. | Prevents Google Cloud / ADB from extracting private mTLS keys and Direct Link passphrases; honors Orcsync's zero-cloud guarantee. | Optional note under Settings → Backup & Restore: *"For privacy, ORCSync data is excluded from cloud backups. Use encrypted backups here to move to a new device."* |
| **5. Symlink in Destination Folder** (D6) | On desktop, if a user manually placed a symlink inside a Sync destination folder that points outside that folder, Orcsync refuses to save incoming files through that symlink. | Prevents synced files from unexpectedly writing outside the chosen destination folder. | *"Destination path contains a symbolic link and cannot be used to save received files."* |

> **Terminology compliance (ADR-0001 D1)**: All user-facing copy above uses **Saved files / Destination folder / Sync / Received** and never uses the word `"Archive"`.

---

## 6. Phased Implementation & Verification Plan

Implementation will follow Orcsync's commit-per-phase hygiene, with unit/integration regression tests for every control and `make check` passing after each phase:

### Phase 1 — P0 Protocol, Storage & Android Blockers
- **D1**: Peer `device_id` ↔ fingerprint immutability checks (`identity.rs`, `handlers_peers.rs`, `contracts.rs`).
- **D2**: Pairing window gating, verify-before-consume QR proof, `PairV2PollStatus` fingerprint binding, bounded pending queue & cert/name limits (`identity.rs`, `transfer/server/pairing.rs`, `PairDeviceScreen` hint copy).
- **D3**: `PeerTargetServer` concurrency semaphores, untrusted sub-cap, per-IP rate limiting, read/stream timeouts (`transfer/server/mod.rs`, `pairing.rs`, `ingestion.rs`).
- **D4**: Candidate-verified UDP `42024` endpoint updates, bounded discovery peer table, probe rate limiting (`discovery.rs`, `platform/discovery.rs`, `management/handlers_peers.rs`).
- **D5 (core safety)**: Strict `define_id!` deserialization `[A-Za-z0-9_-]`, `checked_add` in `archive/publish.rs`.
- **D6**: Desktop symlink containment in `platform/local_target.rs`, ASCII-safe EXIF parsing & checked arithmetic in `metadata.rs`, 64 KiB gzip ceiling in `pairing_invite_codec.dart`.
- **D7 (manifest)**: `android:allowBackup="false"`, `backup_rules.xml`, `data_extraction_rules.xml`, `usesCleartextTraffic="false"` + `network_security_config.xml`.

### Phase 2 — P1 Resource Bounds, Local Hygiene & Store Release Config
- **D5 (quotas & Windows)**: `OfferManifests` & `RequestContractRefresh` caps/serialization, Windows `GetDiskFreeSpaceExW`, aggregate active staging space check.
- **D8**: Atomic `0600`/`0700` file/dir creation, remove `/tmp` daemon fallback, `SafBridgeServer` bounded thread pool + `MessageDigest.isEqual`, `LoopbackManagementServer` limits/timeouts, `DesktopIpcBackend` loopback check + safe PID kill + `kDebugMode`-only dev binary search.
- **D9**: PBKDF2 `600,000` iterations + required passphrase on identity backup export (UI + core validation), expanded `logging.rs` redaction.
- **D7 (release build)**: `build.gradle.kts` release keystore loading via `key.properties`/env + `isMinifyEnabled = true` / `isShrinkResources = true` (verified with release APK build).

### Verification Requirements
- Dedicated Rust security regression tests covering: `device_id` hijacking attempt, QR proof burn attack, pairing window closed rejection, pending queue cap, Slowloris timeout, `u64::MAX` chunk offset overflow, invalid wire ID deserialization, destination symlink escape, non-ASCII EXIF timestamp fuzz input, spoofed UDP endpoint ignored until mTLS verified.
- Dedicated Dart/Flutter tests covering: legacy v1 gzip bomb rejection, loopback-only `DesktopIpcBackend` host validation, required backup passphrase UX, and pairing-mode error translation.
- Full `make check` (`cargo test`, `flutter analyze`, `flutter test`, `make check-contracts`).
