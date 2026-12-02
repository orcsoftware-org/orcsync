# ADR-0005: Android-to-Android Wi-Fi Direct ("Direct Link") & Always-Visible Peer Reachability Status

- **Status**: Implemented (Phases 1–4)
- **Date**: 2026-12-01
- **Related Specifications**: [core.md](../core.md), [app.md](../app.md), [ADR-0001](./0001-design-evolution-v2.md), [ADR-0004](./0004-management-contract-codegen-and-verification.md)
- **Implementation Plan**: [0005-android-wifi-direct-and-live-peer-status-plan.md](../plans/0005-android-wifi-direct-and-live-peer-status-plan.md)

---

## 1. Context

Orcsync is a LAN-first peer-to-peer file sync system, which works seamlessly whenever devices share a Wi-Fi router. However, a major real-world Android-to-Android use case happens **away from any Wi-Fi network** (traveling, outdoors, on-site photography, or poor/isolated venue Wi-Fi) where two Android phones need to sync existing folders—or pair and sync for the first time—directly with each other.

Key design goals for this feature:
1. **Zero friction & zero Settings detours**: Users MUST never have to leave ORCSync, open Android Wi-Fi Settings, or manually switch/forget Wi-Fi networks.
2. **1-tap repeat syncs for existing syncs**: Scanning a QR code is acceptable the first time (or when pairing a new device), but repeated Direct Link syncs between already-paired phones MUST work with a single tap—no QR scan required.
3. **Always-visible live device status**: Because a peer can now be **Online (Wi-Fi)**, connected via **Direct Link**, or **Offline**, static `"Trusted"` pills plus a hidden manual *"Check Connection"* button are no longer adequate. Users must immediately see each trusted device's live transport/reachability state.
4. **Minimal impact on non-Android devices**: Linux desktop (and future macOS/Windows) builds must incur **zero** UI clutter, **zero** `orcsync-daemon` changes, **zero** SQLite migrations, and **zero** mTLS peer wire protocol changes.

### Why Wi-Fi Direct Fits Orcsync's Existing Architecture

- `orcsync-core`'s `PeerTargetServer` already binds to `0.0.0.0:<port>` (all network interfaces). Once Android brings up a Wi-Fi Direct group (`p2p-wlan0-0`, Group Owner IP `192.168.49.1`), pinned mTLS (BLAKE3 cert fingerprint), Pairing v2, bilateral contracts, resumable 256 KiB binary streaming, SAF receiver storage, and Refresh all operate identically over the Direct Link with **zero** peer-protocol changes.

### Architectural Alternatives Considered

| Option | Summary | Trade-offs | Decision |
| --- | --- | --- | --- |
| **A. Remembered Direct Group (`createGroup(config)` + `connect(config)`) with `WifiNetworkSpecifier` Fallback + Single-Scan QR** *(Selected)* | Host spins up a Wi-Fi Direct group with its own persistent random `DIRECT-OR-<8hex>` SSID + 20-char WPA2 passphrase stored in `CredentialStore` (rotatable anytime). First time / new devices scan a compact `orcsync://direct?v=1` QR (always including a 5-min single-use Pairing v2 token); subsequent syncs use **1-tap Connect Direct** with zero QR and zero OS popups via `WifiP2pManager.connect(WifiP2pConfig)`, falling back in-app to `WifiNetworkSpecifier` + `bindProcessToNetwork` if needed. | Fast (~1.5–2s), reliable across OEMs (avoids P2P Group Owner negotiation), zero Settings detours, zero saved-Wi-Fi clutter, solves Android cellular-data routing hijacks, preserves normal Wi-Fi on STA+P2P hardware. | **Selected** |
| **B. Classic `WifiP2pManager.discoverPeers()` + DNS-SD + `connect()`** | Both phones discover nearby P2P services and negotiate Group Owner dynamically. | Slower (5–15s), triggers OS *"Accept invitation?"* popups, notoriously flaky across mixed OEMs (Samsung/Pixel/Xiaomi), harder to guarantee `p2p` routing when mobile data is active. | Rejected |
| **C. Ephemeral QR-Only Every Session** | Fresh random passphrase every session, requiring a QR scan on every sync. | Poor repeat-sync ergonomics for two phones the user already owns. | Rejected |

---

## 2. Decision Summary

| # | Area | Decision | Scope |
| --- | --- | --- | --- |
| **D1** | Ephemeral Peer Endpoints & Secret Storage (Zero SQLite Migration, Zero Desktop Impact) | Add an in-memory `ephemeral_peer_endpoints` map on `OrcsyncAgent` checked *before* SQLite `trusted_peers.endpoint_addr` in `resolve_peer_socket_addr` so Direct Link (`192.168.49.x`) never clobbers persisted home-Wi-Fi addresses. Store each device's Direct Link `(ssid, passphrase)` and cached peer Direct credentials inside `CredentialStore` (encrypted/file-backed, never plaintext SQLite). Treat `192.168.49.0/24` UDP `42024` discovery beacons as ephemeral-only. Expose management commands via ADR-0004 codegen. | `orcsync-core` (`management/`, `discovery.rs`) |
| **D2** | Android Native `WifiDirectManager.kt` (100% In-App, Dual Connect Strategy) | Isolate all Android Wi-Fi Direct logic in `WifiDirectManager.kt` behind `com.orcsync.app/wifi_direct` + `com.orcsync.app/wifi_direct_events`. Host uses Android 10+ `WifiP2pManager.createGroup(channel, config)` (fallback to OS-generated group if OEM rejects custom config). Joiner tries `WifiP2pManager.connect(channel, config)` first (zero OS popup, STA+P2P friendly), falling back automatically in-app to `WifiNetworkSpecifier` + `ConnectivityManager.bindProcessToNetwork(network)` so cellular data / VPNs never hijack Direct Link sockets. Suppress normal `wifi_lost` cancellation while Direct Link is active. | `orcsync-app/android/` (`WifiDirectManager.kt`, `MainActivity.kt`, `AndroidManifest.xml`) |
| **D3** | Unified `orcsync://direct?v=1` QR Codec (Paired & Unpaired in 1 Scan) | Define compact `orcsync://direct?v=1&s=<ssid>&p=<pass>&a=<host_ip>:<port>&i=<device_id>&n=<name>&f=<cert_fp>&t=<token>&e=<exp>` (~215 chars). Host always embeds a fresh 5-min single-use Pairing v2 token `t` (still requiring explicit **Approve** tap on Host for new devices). Joiner recognizes `orcsync://direct` from both **Direct Link** and **Pair Device → Scan QR**: skips pairing for already-trusted peers (verifying `f` and rejecting revoked peers), or automatically runs Pairing v2 after joining for new peers (persisting `endpoint_addr = None` in SQLite). | `orcsync-app/lib/models/pairing_invite_codec.dart`, `app_controller.dart` |
| **D4** | 1-Tap Reconnect for Existing Syncs & Bidirectional Discovery | After first Direct Link join (or credential rotation), Joiner caches Host's `(ssid, passphrase)` via `CredentialStore`. Subsequent syncs require **zero QR scan**: Host taps **Host Direct Link**, Joiner taps **Connect Direct** (1 tap). Upon joining, Joiner sends a 1-shot unicast `orcsync-disc-v1` UDP beacon to `192.168.49.1:42024` so Host learns Joiner's ephemeral `192.168.49.x:<port>` and both directions (`A ↔ B`) sync immediately. | `orcsync-core`, `orcsync-app` |
| **D5** | Always-Visible Live Peer Reachability Status (All Platforms) | Replace static `"Trusted"` pills and the manual *"Check Connection"* button with live per-peer reachability (`Direct Link` / `Online` / `Offline` / `Checking` / `Revoked`) shown directly on `DevicesScreen`, `PeerDetailSheet`, and sync peer indicators. Updated passively from existing foreground `syncPeerControlPlane()`, mTLS RPC results, UDP `42024` beacons, and Direct Link events—strictly foreground-only with **zero** background polling drain. | `orcsync-app/lib/state/`, `devices_screen.dart`, `peer_detail_sheet.dart`, `sync_screen.dart` |
| **D6** | Battery Safety, Idle Auto-Teardown & Non-Android Isolation | Direct Link is strictly user-initiated (never auto-started in background), shows a persistent banner in `HomeShell` + `OrcsyncSyncService` notification with a 1-tap **End** action, auto-tears down after 10 minutes idle with zero active transfers, and unconditionally cleans up (`removeGroup`, `bindProcessToNetwork(null)`, `clearEphemeralPeerEndpoints`) on end or app exit. All Direct Link UI is gated behind `Platform.isAndroid`. | `orcsync-app` |

---

## 3. Detailed Decisions

### D1. Rust Core: Ephemeral Endpoints & Credential Storage (`orcsync-core`)

1. **In-memory ephemeral endpoints (`src/management/mod.rs` & `handlers_peers.rs`)**:
   - Add `ephemeral_peer_endpoints: RwLock<HashMap<DeviceId, SocketAddr>>` on `OrcsyncAgent`.
   - Update `resolve_peer_socket_addr(&self, peer_device_id: &DeviceId)` to check `ephemeral_peer_endpoints` **first**, falling back to `store.get_trusted_peer(...)?.endpoint_addr`.
   - Add management requests (wired through ADR-0004 `make gen-contracts` into `OrcsyncApiClient`):
     - `SetEphemeralPeerEndpoint { peer_device_id: DeviceId, endpoint_addr: String }` → `EphemeralPeerEndpointUpdated`
     - `ClearEphemeralPeerEndpoints { peer_device_id: Option<DeviceId> }` → `EphemeralPeerEndpointsCleared`
     - `GetOrCreateDirectLinkCredentials` → `DirectLinkCredentials { ssid: String, passphrase: String }`
     - `RotateDirectLinkCredentials` → `DirectLinkCredentials { ssid: String, passphrase: String }`
     - `SavePeerDirectCredentials { peer_device_id: DeviceId, ssid: String, passphrase: String }` → `PeerDirectCredentialsSaved`
     - `ListPeerDirectCredentials` → `PeerDirectCredentialsList { items: Vec<PeerDirectCredentialsSummary> }` (or `GetPeerDirectCredentials { peer_device_id }` so passphrases are only fetched on demand when connecting!).
     - `AnnounceDirectPresence { target_host_ip: String, discovery_port: Option<u16> }` → `DirectPresenceAnnounced` (sends a single unicast `orcsync-disc-v1` UDP packet to `<target_host_ip>:42024` carrying local `device_id`, `cert_fingerprint_blake3`, and actual bound peer port).
   - Store local Direct Link credentials in `CredentialStore` under key `"direct_link_local"` (`DIRECT-OR-<8 uppercase hex>` + 20-char CSPRNG alphanumeric passphrase) and per-peer cached credentials under `"direct_link_peer:<device_id>"`. Delete `"direct_link_peer:<device_id>"` automatically in `RevokePeerTrust` and `DeleteTrustedPeer`.
2. **Ephemeral UDP discovery for Wi-Fi Direct subnet (`src/discovery.rs` & `handlers_peers.rs`)**:
   - Helper `is_wifi_direct_ipv4(ip: IpAddr) -> bool` matching `192.168.49.0/24`.
   - When a verified `orcsync-disc-v1` beacon (`device_id` + `cert_fingerprint_blake3` both match a non-revoked trusted peer) arrives from `192.168.49.0/24`, update `ephemeral_peer_endpoints` **instead of** writing to SQLite `trusted_peers.endpoint_addr`.
   - When `ApprovePendingPairing` or `PollOutboundPairingV2` saves a newly paired peer whose endpoint IP is in `192.168.49.0/24`, persist `endpoint_addr = None` in SQLite and record the `192.168.49.x:<port>` address in `ephemeral_peer_endpoints` only.

### D2. Android Native Layer (`WifiDirectManager.kt`, `MainActivity.kt`, `AndroidManifest.xml`)

1. **Permissions (`AndroidManifest.xml`)**:
   - Add:
     ```xml
     <uses-permission android:name="android.permission.CHANGE_WIFI_STATE" />
     <uses-permission
         android:name="android.permission.NEARBY_WIFI_DEVICES"
         android:usesPermissionFlags="neverForLocation" />
     <uses-permission
         android:name="android.permission.ACCESS_FINE_LOCATION"
         android:maxSdkVersion="32" />
     ```
   - `neverForLocation` ensures Android 13+ users see a clean *"Allow ORCSync to find and connect to nearby devices"* prompt instead of a scary GPS/location prompt.
2. **Host flow (`startDirectHost`)**:
   - On API 29+: build `WifiP2pConfig.Builder().setNetworkName(ssid).setPassphrase(passphrase).build()` and call `wifiP2pManager.createGroup(channel, config, listener)`.
   - On success (or fallback to `createGroup(channel, listener)` if OEM rejects custom config), call `requestGroupInfo` and `requestConnectionInfo` to return the actual active `{ ssid, passphrase, host_ip }` (typically `192.168.49.1`, read dynamically from `groupOwnerAddress` / `p2p*` `NetworkInterface`).
   - Automatically start the passive UDP `42024` discovery responder (with bounded `MulticastLock` or direct socket listen—note: unicast UDP to `192.168.49.1:42024` does NOT even need `MulticastLock`!) so Joiner's unicast announcement is received immediately.
3. **Joiner flow (`joinDirectGroup`)**:
   - **Primary (API 29+ with permission)**: Call `wifiP2pManager.connect(channel, WifiP2pConfig.Builder().setNetworkName(ssid).setPassphrase(passphrase).build(), ...)` and await `WIFI_P2P_CONNECTION_CHANGED_ACTION` (bounded 8s timeout). Zero OS popup, keeps regular Wi-Fi alive on STA+P2P devices.
   - **Automatic in-app fallback**: If `connect(config)` fails, times out, or permission was declined, immediately request a temporary local network via `WifiNetworkSpecifier.Builder().setSsid(ssid).setWpa2Passphrase(passphrase).build()` + `ConnectivityManager.requestNetwork(req, cb)` (15s timeout). On `onAvailable(network)`, call `cm.bindProcessToNetwork(network)` so Rust's `tokio::net::TcpStream` routes strictly over the Direct Link even when cellular data or VPNs are active.
   - Emit structured state events on `com.orcsync.app/wifi_direct_events`: `hosting`, `joining`, `connected` (with `role`, `host_ip`, `local_ip`, `ssid`), `disconnected`, `error`.
4. **`MainActivity.kt` `wifi_lost` protection**:
   - While `wifiDirectManager.isActive`, suppress forwarding `"wifi_lost"` on `com.orcsync.app/network_events` so switching to/from the Direct Link does not cancel active Direct transfers.

### D3. Unified `orcsync://direct?v=1` QR Format & Pairing Integration

- Format (encoded/decoded in `PairingInviteCodec`):
  ```text
  orcsync://direct?v=1&s=<ssid>&p=<pass>&a=<host_ip>:<port>&i=<device_id>&n=<display_name>&f=<cert_fp>&t=<token>&e=<exp_secs>
  ```
- Security checks on Joiner before joining or pairing:
  - Validate `s.startsWith("DIRECT-")`, `p.length >= 8`, valid `a`, `i`, and `f.length >= 32`.
  - If `i` is in `trusted_peers` and `revoked == true`: refuse immediately with *"This device was revoked. Forget it in Devices to pair again."*
  - If `i` is in `trusted_peers` and `certFingerprintBlake3 != f`: refuse immediately with *"Security mismatch: device fingerprint does not match the paired device."*
  - If `i` is already trusted & fingerprint matches: join Direct Link → save `(s, p)` for 1-tap future reconnect → set ephemeral endpoint → announce unicast presence → trigger `syncPeerControlPlane()` (zero pairing prompt!).
  - If `i` is unknown (new device): join Direct Link → invoke existing `initiateQrPairingV2` pinned to `f` using `t` → Host taps **Approve** → save `(s, p)` for 1-tap future reconnect → announce unicast presence → ready to sync!

### D4 & D5. Always-Visible Live Peer Reachability Status & Android Direct Link UX

1. **Reachability model (`PeerReachabilityStatus` in `AppController`)**:
   - Enum: `directLink`, `onlineWifi`, `offline`, `checking`, `revoked`.
   - Tracks `Map<String, PeerReachabilityInfo>` (`status`, `availableCapacityBytes`, `lastCheckedAt`, `activeEndpoint`, `hasSavedDirectCredentials`).
   - Updated from:
     - Active Direct Link state (immediately sets connected peer to `directLink`).
     - `syncPeerControlPlane()` outcomes (`reconcile_peer_contracts` success → `onlineWifi`, failure → `offline` unless `directLink`).
     - Foreground `refreshPeerReachability()` (bounded concurrent probe on `Devices` tab entry / pull-to-refresh / foreground resume / `wifi_connected`; **never** runs in background).
     - Any successful transfer, capability query, or UDP `42024` beacon (immediately promotes peer to `onlineWifi` without extra network traffic).
2. **`DevicesScreen` & `PeerDetailSheet`**:
   - Every trusted peer card always displays its live pill:
     - **Direct Link** (indigo/amber, `Icons.wifi_tethering`)
     - **Online** (teal, `Icons.wifi`)
     - **Offline** (muted grey, `Icons.wifi_off`)
     - **Revoked** (red, `Icons.block`)
   - Remove the manual *"Check Connection"* button from `PeerDetailSheet`; replace it with a live **Connection Status** header showing transport (`Wi-Fi` / `Direct Link` / `Offline`), free space (when online), and subtle refresh icon.
   - **Android-only Direct Link actions** (`if (Platform.isAndroid)`):
     - On `DevicesScreen` header (next to *Find on Wi-Fi*): **"Direct Link"** button opening `DirectLinkScreen` (**Host Direct Link** / **Join via QR** / **1-Tap Connect** to paired Android peers with saved Direct credentials).
     - On offline trusted peer cards (when saved Direct credentials exist): quick 1-tap **"Connect Direct"** action.
     - In `HomeShell`: persistent high-visibility banner whenever Direct Link is active (*"Direct Link active • [Peer or Waiting to join]"* + **[End]** button).
     - In `SettingsScreen` (Android-only): **"Reset Direct Link Credentials"** action calling `rotateDirectLinkCredentials()`.

### D6. Battery & Cleanup Invariants

- Direct Link is NEVER started automatically in the background.
- While Direct Link is active, `OrcsyncSyncService` stays active (low-power notification when idle; `highPower: true` ONLY during active file transfers/migrations, preserving ADR-0002/Wave 2 battery rules).
- A 10-minute idle timer cancels and tears down the Direct Link automatically if no transfer/migration is running.
- On user **End**, idle timeout, or `MainActivity.onDestroy`:
  1. `cancelActiveTransfers()`
  2. `clearEphemeralPeerEndpoints()`
  3. `WifiDirectManager.stopAll()` (`removeGroup()` + `unregisterNetworkCallback()` + `bindProcessToNetwork(null)`)

---

## 4. Non-Android Impact Assessment

- **Linux desktop (`orcsync-daemon` + Linux `orcsync-app`)**:
  - `orcsync-daemon`: Zero daemon CLI/config changes; `ephemeral_peer_endpoints` remains empty.
  - Linux Flutter UI: **Zero** Wi-Fi Direct buttons/screens shown (`Platform.isAndroid` gated); Linux users **do** benefit from D5 (always-visible live `Online` / `Offline` peer status replacing the manual *"Check Connection"* button!).
- **Wire protocol & SQLite**: Zero SQLite migrations (stays at v9), zero mTLS `PeerRequest`/`PeerResponse` changes (100% compatible with `v0.2.0` peers).
