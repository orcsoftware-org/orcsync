---
name: "Orcsync Android Native Layer"
description: "Use when editing Android Kotlin code (MainActivity, OrcsyncSyncService, SafBridgeServer), AndroidManifest.xml, Gradle build scripts, SAF bridge, or native jniLibs integration."
applyTo: "orcsync-app/android/**"
---

# Orcsync Android Native Guidelines

Consult [docs/agent/schemas-and-contracts.md](../../docs/agent/schemas-and-contracts.md) and [docs/agent/gotchas-and-history.md](../../docs/agent/gotchas-and-history.md) for channel contracts and battery invariants.

## Channel & Bridge Contracts

- **MethodChannel `com.orcsync.app/platform`** (`MainActivity.kt`): `getAppEnvironment`, `pickSafFolder`, `exportTextFile`, `shareFile`, `scanQrCode`, `setBackgroundSyncService`, `setMulticastLock`, `isIgnoringBatteryOptimizations`, `requestBackgroundPermissions`, `openFolder`. Keep signatures synchronized with `orcsync-app/lib/services/platform_io_service.dart` and `android_core_backend.dart`.
- **EventChannel `com.orcsync.app/network_events`** (`MainActivity.kt`): Uses `ConnectivityManager.NetworkCallback` (`TRANSPORT_WIFI`) to emit `"wifi_connected"` and `"wifi_lost"` on the main looper; suppresses the redundant initial `onAvailable` callback when already on Wi-Fi at launch.
- **Loopback SAF HTTP Bridge** (`SafBridgeServer.kt` ↔ `orcsync-core/src/saf_bridge.rs`):
  - MUST bind strictly to `127.0.0.1:0` and authenticate every request with `X-Orcsync-Saf-Token` (per-process random UUID).
  - Currently read-only (`GET /check`, `/list`, `/stat`, `/read`). If adding write/move support for future SAF targets, keep `saf_bridge.rs` and `SafBridgeServer.kt` in lockstep.

## Battery, Locks & Permissions

- **`OrcsyncSyncService.kt`**: Foreground service (`FOREGROUND_SERVICE_TYPE_DATA_SYNC`, `NOTIFICATION_ID = 4921`). Acquire `PARTIAL_WAKE_LOCK` and `WIFI_MODE_FULL_LOW_LATENCY` **ONLY** when `EXTRA_HIGH_POWER == true` (active transfer). Release both immediately when idle.
- **`MulticastLock`**: Acquire ONLY for bounded (~1.8s) discovery bursts via `setMulticastLock`; always release in `finally` / `onDestroy`.
- **QR Scanning**: Uses Google Play Services `GmsBarcodeScanning` (`play-services-code-scanner`) so the app requires **zero** `CAMERA` permission.
- **Folder Opening**: Preserve `<queries>` intent entries in `AndroidManifest.xml` (`vnd.android.document/directory`, `vnd.android.document/root`, `resource/folder`, `ACTION_OPEN_DOCUMENT_TREE`) so `openFolder` works on Android 11+.

## Build & Verification

- Native core library (`liborcsync_core.so`, `arm64-v8a`) is **gitignored** under `orcsync-app/android/app/src/main/jniLibs/` and compiled on demand via `make android-core` (`./scripts/build-android-core.sh --core-only`, using `cargo ndk`, Android NDK, and JDK 21). `build.gradle.kts` checks for this file in `preBuild` and fails fast with instructions if missing.
- Whenever `orcsync-core/src/ffi.rs` or any Rust core logic used on Android changes, rebuild with `make android-core` (or `make android-apk` for a full release APK) before testing on a device.
