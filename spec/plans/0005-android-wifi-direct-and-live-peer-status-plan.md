# Implementation Plan — ADR-0005: Android-to-Android Wi-Fi Direct ("Direct Link") & Live Peer Status

- **ADR**: [0005-android-wifi-direct-and-live-peer-status.md](../adr/0005-android-wifi-direct-and-live-peer-status.md)
- **Commit Rule**: Commit and verify (`make check`) each phase independently per `AGENTS.md` rule 7.

---

## Phase Overview

| Phase | Scope | Deliverable & Independent Verification |
| --- | --- | --- |
| **Phase 1** | Rust Core Ephemeral Endpoints, Direct Credentials & Unicast Direct Discovery + ADR-0004 Codegen | Ephemeral peer endpoint routing, `CredentialStore`-backed Direct credentials, `192.168.49.0/24` ephemeral-only UDP/pairing handling, `make gen-contracts`, and dedicated Rust integration suite (`tests/direct_link_tests.rs`). |
| **Phase 2** | Always-Visible Live Peer Reachability Status (All Platforms) | `PeerReachabilityInfo` state in `AppController` (foreground-only, zero background drain), live `Online` / `Direct Link` / `Offline` / `Revoked` badges on `DevicesScreen` & `PeerDetailSheet` (retiring manual *"Check Connection"* button), Flutter widget & controller tests. |
| **Phase 3** | Android Native `WifiDirectManager.kt`, Permissions & Channel Bridge | `WifiDirectManager.kt` (`createGroup(config)`, `connect(config)` + `WifiNetworkSpecifier` fallback + `bindProcessToNetwork`, clean teardown), `MainActivity.kt` `wifi_lost` suppression during Direct Link, `AndroidManifest.xml` permissions, Dart `WifiDirectService` + `orcsync://direct?v=1` codec tests. |
| **Phase 4** | Android Direct Link UI (`DirectLinkScreen`, 1-Tap Reconnect, Banner, Idle Teardown) & On-Device Verification | Android-only `DirectLinkScreen` (Host QR + Join QR + 1-tap Connect Direct), unified QR handling in `PairDeviceScreen`, persistent `HomeShell` active Direct Link banner with 10-min idle auto-teardown, Settings credential reset, Flutter widget tests, and `make android-apk` verification on two Android phones. |

---

## Phase 1: Rust Core Ephemeral Endpoints, Direct Credentials & Codegen

### Files to Modify / Create
- `orcsync-core/src/management/mod.rs`:
  - Add `ephemeral_peer_endpoints: RwLock<HashMap<DeviceId, SocketAddr>>` to `OrcsyncAgent`.
  - Route new Direct Link commands in `dispatch_authenticated` (preserving exhaustive matching).
- `orcsync-core/src/management/types.rs`:
  - Add `PeerDirectCredentialsSummary` DTO.
  - Add `ManagementRequest` variants:
    - `SetEphemeralPeerEndpoint { peer_device_id: DeviceId, endpoint_addr: String }`
    - `ClearEphemeralPeerEndpoints { peer_device_id: Option<DeviceId> }`
    - `GetOrCreateDirectLinkCredentials`
    - `RotateDirectLinkCredentials`
    - `SavePeerDirectCredentials { peer_device_id: DeviceId, ssid: String, passphrase: String }`
    - `GetPeerDirectCredentials { peer_device_id: DeviceId }`
    - `ListPeerDirectCredentialIds`
    - `AnnounceDirectPresence { target_host_ip: String, discovery_port: Option<u16> }`
  - Add matching `ManagementResponse` variants + scope entries in `required_scope_for_request`.
- `orcsync-core/src/management/handlers_peers.rs`:
  - Update `resolve_peer_socket_addr` to check `ephemeral_peer_endpoints` first before SQLite `trusted_peers.endpoint_addr`.
  - Implement credential generation (`DIRECT-OR-<8 uppercase hex>`, 20-char CSPRNG passphrase) and per-peer storage in `CredentialStore` (deleting cached peer Direct credentials on `RevokePeerTrust` / `DeleteTrustedPeer`).
  - Implement `is_wifi_direct_ipv4(ip)` guard so `192.168.49.0/24` addresses during `ApprovePendingPairing` / `PollOutboundPairingV2` and UDP `42024` discovery populate `ephemeral_peer_endpoints` instead of overwriting SQLite `trusted_peers.endpoint_addr`.
  - Implement `AnnounceDirectPresence` (sends single unicast `orcsync-disc-v1` UDP packet to `<target_host_ip>:<port>`).
- `orcsync-core/src/discovery.rs`:
  - Add `send_unicast_discovery_beacon(...)` helper and allow the passive UDP responder to notify `OrcsyncAgent` (or handle `192.168.49.0/24` beacons via an ephemeral callback so Host learns Joiner's `192.168.49.x:<port>` without touching SQLite).
- `orcsync-core/src/bin/export_contracts.rs`:
  - Add golden samples & `command_response_map` entries for all new commands.
- `orcsync-core/tests/direct_link_tests.rs` *(new)*:
  - Ephemeral endpoint overrides SQLite `endpoint_addr` and reverts cleanly on `ClearEphemeralPeerEndpoints`.
  - Pairing over `192.168.49.1` leaves SQLite `endpoint_addr = None` while setting ephemeral endpoint.
  - Direct credentials persist across restarts, rotate cleanly, and delete on peer revoke/delete.
  - Unicast `AnnounceDirectPresence` updates Host's ephemeral endpoint only when `device_id + cert_fingerprint_blake3` match a non-revoked trusted peer (spoofed fingerprint rejected).

### Phase 1 Verification
- `make gen-contracts`
- `make check` (`analyze`, `check-contracts`, `test-core`, `test-app`)

---

## Phase 2: Always-Visible Live Peer Reachability Status (All Platforms)

### Files to Modify / Create
- `orcsync-app/lib/models/orcsync_models.dart`:
  - Add `enum PeerReachabilityState { directLink, onlineWifi, offline, checking, revoked }` and `PeerReachabilityInfo` (`state`, `availableCapacityBytes`, `lastCheckedAt`, `activeEndpoint`, `hasDirectCredentials`).
- `orcsync-app/lib/state/app_controller.dart`:
  - Maintain `Map<String, PeerReachabilityInfo> peerReachabilityById`.
  - Update reachability automatically from `syncPeerControlPlane()`, `discoverLanPeers()`, successful/failed mTLS RPCs, and Direct Link state—plus a bounded foreground-only `refreshPeerReachability()` helper (never called while backgrounded).
  - Hydrate `peerIdsWithDirectCredentials` during local refresh (Android-only or via `listPeerDirectCredentialIds()`).
- `orcsync-app/lib/screens/devices_screen.dart`:
  - Replace static `"Trusted"` pill with live `StatusPill` (`Direct Link`, `Online`, `Offline`, `Checking`, `Revoked`) and matching leading icon/color.
  - Trigger non-blocking `refreshPeerReachability()` on tab open / pull-to-refresh.
- `orcsync-app/lib/widgets/peer_detail_sheet.dart`:
  - Remove the manual *"Check Connection"* button; replace with a live **Connection Status** card (live pill, transport label `Wi-Fi` vs `Direct Link`, free space when reachable, subtle refresh icon).
- `orcsync-app/test/peer_reachability_ui_test.dart` *(new)*:
  - Verify `Online`, `Direct Link`, `Offline`, and `Revoked` badges render distinctly on `DevicesScreen` and `PeerDetailSheet` without a *"Check Connection"* button, and verify zero probes fire while backgrounded.

### Phase 2 Verification
- `make check`

---

## Phase 3: Android Native `WifiDirectManager.kt`, Permissions & Dart Codec

### Files to Modify / Create
- `orcsync-app/android/app/src/main/AndroidManifest.xml`:
  - Add `CHANGE_WIFI_STATE`, `NEARBY_WIFI_DEVICES` (`usesPermissionFlags="neverForLocation"`), and `ACCESS_FINE_LOCATION` (`maxSdkVersion="32"`).
- `orcsync-app/android/app/src/main/kotlin/com/orcsync/orcsync_app/WifiDirectManager.kt` *(new)*:
  - Encapsulates `WifiP2pManager`, `Channel`, `BroadcastReceiver`, `ConnectivityManager.NetworkCallback`, and `bindProcessToNetwork`.
  - Methods: `hasPermissions`, `requestPermissions`, `startDirectHost(ssid, passphrase)`, `stopDirectHost()`, `joinDirectGroup(ssid, passphrase)` (`WifiP2pManager.connect(config)` primary with 8s timeout → automatic `WifiNetworkSpecifier` + `bindProcessToNetwork` fallback), `leaveDirectGroup()`, `getState()`, `dispose()`.
  - Emits state changes on `com.orcsync.app/wifi_direct_events`.
- `orcsync-app/android/app/src/main/kotlin/com/orcsync/orcsync_app/MainActivity.kt`:
  - Register `com.orcsync.app/wifi_direct` MethodChannel & `com.orcsync.app/wifi_direct_events` EventChannel delegating to `WifiDirectManager`.
  - Guard `NETWORK_EVENTS_CHANNEL` `onLost` to suppress regular `"wifi_lost"` while `wifiDirectManager.isActive`.
  - Call `wifiDirectManager.dispose()` in `onDestroy()`.
- `orcsync-app/lib/models/pairing_invite_codec.dart`:
  - Add `DirectLinkInviteModel` and `encodeDirectLink(...)` / `tryDecodeDirectLink(...)` for `orcsync://direct?v=1&...`.
- `orcsync-app/lib/services/wifi_direct_service.dart` *(new)*:
  - Clean Dart MethodChannel/EventChannel wrapper (safe no-op on non-Android platforms, injectable in Flutter tests).
- `orcsync-app/test/direct_link_codec_and_service_test.dart` *(new)*:
  - Codec round-trip tests, malformed/non-`DIRECT-` rejection tests, and mock channel state-machine tests.

### Phase 3 Verification
- `make check`
- Android Kotlin compilation check (`cd orcsync-app/android && ./gradlew :app:compileReleaseKotlin`)

---

## Phase 4: Android Direct Link UI, 1-Tap Reconnect & End-to-End Integration

### Files to Modify / Create
- `orcsync-app/lib/state/app_controller.dart` & `sync_lifecycle_coordinator.dart`:
  - Add Direct Link orchestration: `startDirectHost()`, `stopDirectLink()`, `joinDirectLinkFromQr(DirectLinkInviteModel)`, `connectDirectToPeer(TrustedPeerModel)` (1-tap reconnect using cached credentials), `rotateDirectLinkCredentials()`.
  - Handle paired vs. unpaired joiner paths (fingerprint verification, revoked-peer guard, automatic Pairing v2 for new devices, unicast `announceDirectPresence`, immediate `syncPeerControlPlane()`).
  - Add 10-minute idle auto-teardown timer (reset on any active transfer/migration) and `OrcsyncSyncService` notification text (*"Direct Link active"*).
- `orcsync-app/lib/screens/direct_link_screen.dart` *(new, Android-only)*:
  - Clean 2-mode screen:
    - **Host Direct Link**: starts group, shows QR (for first-time / new devices) + live connected status + **End Direct Link**.
    - **Join / Reconnect**: 1-tap **Connect Direct** cards for already-paired peers with saved Direct credentials, plus **Scan Direct Link QR** button.
- `orcsync-app/lib/screens/home_shell.dart`:
  - Persistent top banner whenever Direct Link is active (*"Direct Link active"* + peer/state + **End** button).
- `orcsync-app/lib/screens/devices_screen.dart`, `pair_device_screen.dart`, `peer_detail_sheet.dart`, `settings_screen.dart`:
  - Android-only (`if (Platform.isAndroid)`) **Direct Link** button on `DevicesScreen`, 1-tap **Connect Direct** action on offline peers with saved credentials, unified QR decoder in `PairDeviceScreen` accepting `orcsync://direct?v=1`, and **Reset Direct Link Credentials** in `SettingsScreen`.
- `orcsync-app/test/direct_link_ui_test.dart` *(new)*:
  - Widget & controller tests covering: paired 1-tap reconnect, paired QR join (zero pairing prompt), unpaired QR join (Pairing v2 + no stale SQLite IP), revoked/mismatched fingerprint rejection, idle auto-teardown, and zero Direct Link UI rendered on non-Android desktop.

### Phase 4 Verification
- `make check`
- `make android-apk` and on-device two-phone test (Airplane Mode + Wi-Fi enabled, no router):
  1. New-device single-scan pair + bidirectional sync.
  2. End Direct Link → verify home Wi-Fi unaffected and no leftover saved SSID.
  3. Repeat sync via 1-tap **Connect Direct** (zero QR scan, zero Settings screen).
- Update `AGENTS.md`, `docs/agent/`, and `CHANGELOG.md`.
