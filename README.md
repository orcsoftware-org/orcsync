# ORCSync

**ORCSync** is a direct, private, LAN-first peer-to-peer file sharing and synchronization system for trusted devices (**Linux desktop** and **Android**, with core architecture designed for macOS and Windows), featuring immutable receiver-organized storage and zero cloud dependencies.

> **Version:** `0.3.2` — See [CHANGELOG.md](./CHANGELOG.md) for release notes and project history.

---

## Overview

Traditional sync tools mirror folder trees blindly across devices. ORCSync separates **sending** from **receiving**:

- **Senders** choose which local folders to share, optional file filters, and whether to include existing files or only new changes.
- **Receivers** approve incoming syncs, choose their own private destination folder, and organize received files automatically using customizable rules and presets (for example, sorting photos and videos by type and capture date) without exposing their local folder structure back to the sender.
- **Received bytes are immutable** by default — deleting or moving a source file on the sending device never deletes already-saved copies on the receiving device.

All peer-to-peer communication happens directly over your local network (or Android Wi-Fi Direct) with no central server

---

## Key Features

- **Zero-Cloud, LAN-First Transport**: Passive UDP discovery (`42024`) paired with direct peer-to-peer transfers over pinned mutual TLS (mTLS) using self-signed X.509 certificates and BLAKE3 certificate fingerprints.
- **Simple, Verified Pairing (v2)**:
  - **Phone ↔ Desktop**: Scan a compact `orcsync://pair?v=2&...` QR code containing a single-use 128-bit token and approve on the host.
  - **Desktop ↔ Desktop**: Verify a matching 6-digit Short Authentication String (SAS) derived from both peers' certificates.
- **Android Direct Link (Wi-Fi Direct)**: Android-to-Android direct transfers without an existing Wi-Fi router, including 1-tap reconnect for previously paired devices.
- **Receiver-Owned Organization & Routing**:
  - Customizable **Organization Presets** and **File Types** registry (extension + MIME pattern matching).
  - Routing templates supporting `{category}`, `{yyyy}`, `{mm}`, `{dd}`, `{peer_name}`, `{sync_name}`, and EXIF/PNG/MP4 capture timestamps.
  - Strictly receiver-private by default (optional per-sync layout preview).
- **Resumable Binary Streaming & Crash Recovery**:
  - 256 KiB raw binary streaming over mTLS with BLAKE3 integrity verification and SQLite-backed durable state (`WAL` + `FULL` synchronous).
  - Acknowledgements are sent only after durable commit; interrupted transfers resume without creating duplicate logical entries.
- **Android Shared Storage (SAF)**:
  - Reads and writes user-chosen shared folders (`content://` Storage Access Framework trees) via an authenticated loopback bridge (`SafBridgeServer`), avoiding broad storage permissions and app-private storage lock-in.
- **Post-Sync Destination Migration & Collision Policies**:
  - Reorganize or move previously received files to a new destination folder or preset safely in the background.
  - Configurable receiver collision handling (`add_timestamp` with `_YYYYMMDDHHMMSS` suffixes, `rename_and_replace`, or `replace` guarded by provenance checks).
- **Sync Cycle Safety & Persistent Sync Feed**:
  - Two-layer loop prevention (UI overlap warnings/blocks + runtime `provenance_hops` loop breaker).
  - Chat-aligned, cursor-paginated Sync Feed for activity, approvals, live transfer progress, and actionable error recovery.

---

## Architecture & Repository Structure

ORCSync splits into a shared Rust core (which exclusively owns SQLite persistence, cryptography, discovery, routing, and transfers) and a cross-platform Flutter UI:

| Path | Description |
| --- | --- |
| [`orcsync-core/`](./orcsync-core/) | Rust core (`edition = "2024"`, MSRV `1.85`) compiled as `rlib`/`cdylib`/`staticlib`, plus the headless `orcsync-daemon` binary and `export_contracts` schema generator. |
| [`orcsync-app/`](./orcsync-app/) | Flutter application (`Dart ^3.14.0`) for Linux desktop and Android, plus Android Kotlin platform services (`MainActivity.kt`, `OrcsyncSyncService.kt`, `SafBridgeServer.kt`, `WifiDirectManager.kt`). |
| [`spec/`](./spec/) | Core & app specifications ([`spec/core.md`](./spec/core.md), [`spec/app.md`](./spec/app.md)), Architecture Decision Records ([`spec/adr/`](./spec/adr/)), implementation plans ([`spec/plans/`](./spec/plans/)), and generated wire contract schemas ([`spec/contracts/`](./spec/contracts/)). |
| [`docs/agent/`](./docs/agent/) | Concise architectural maps, schemas/wire contracts, and implementation notes. |
| [`scripts/`](./scripts/) | Build and launch scripts for Linux instances and Android native builds. |
| [`Makefile`](./Makefile) | Top-level developer task runner. |

### Platform Integration

- **Linux Desktop**: `orcsync-app` spawns or connects to a local `orcsync-daemon` process over authenticated loopback TCP (`127.0.0.1:<ephemeral>`), while peers connect over pinned mTLS on `0.0.0.0:49210` (with ephemeral fallback).
- **Android**: `orcsync-app` embeds `liborcsync_core.so` directly via a persistent Dart FFI worker pool and connects to Kotlin's `SafBridgeServer` over authenticated loopback HTTP for SAF file access, managed alongside a foreground data-sync service.

---

## Prerequisites

- **Rust**: `rustc >= 1.85` and `cargo`
- **Flutter / Dart**: Flutter SDK with Dart `^3.14.0`
- **Linux Desktop builds**: `clang`, `cmake`, `ninja-build`, `pkg-config`, `libgtk-3-dev`
- **Android builds** *(optional)*:
  - Android SDK & NDK (`ANDROID_HOME` / `ANDROID_NDK_HOME`)
  - JDK 21 (`JAVA_HOME`)
  - Rust target `aarch64-linux-android` and [`cargo-ndk`](https://crates.io/crates/cargo-ndk) (`cargo install cargo-ndk`)

---

## Getting Started

Run `make help` to list all available targets.

### Run Checks & Tests

Runs `flutter analyze`, verifies zero contract drift between Rust and generated Dart models/client, and executes both Rust and Flutter test suites:

```bash
make check
```

Individual test and contract targets:

```bash
make test-core        # Rust unit and integration tests
make test-app         # Flutter widget and unit tests
make analyze          # Dart static analysis
make check-contracts  # Verify Rust <-> Dart schema/codegen parity
```

### Run on Linux Desktop

Builds `orcsync-daemon` (release) and the Linux Flutter bundle if needed, then launches the app:

```bash
make run-linux
```

To run an isolated local test instance with its own data directory and display name:

```bash
make run-linux INSTANCE=node-a DISPLAY_NAME="Desktop A"
```

### Build the Headless Daemon or Portable Linux Bundle

```bash
make daemon         # Build only orcsync-core/target/release/orcsync-daemon
make linux-package  # Package portable dist/orcsync-<version>-linux-<arch>.tar.gz
```

### Build for Android

Cross-compiles `liborcsync_core.so` (`arm64-v8a`) into `orcsync-app/android/app/src/main/jniLibs/` and builds the release APK:

```bash
make android-core   # Build only liborcsync_core.so
make android-apk    # Build native core (if stale) + release APK
```

### GitHub Actions & Prebuilt Packages

- [`.github/workflows/ci.yml`](./.github/workflows/ci.yml) runs `make check` (`flutter analyze`, contract drift/round-trip checks, and all Rust & Flutter tests) on pull requests to `main` and manual dispatch.
- [`.github/workflows/release-packages.yml`](./.github/workflows/release-packages.yml) builds the portable Linux `x86_64` `.tar.gz` bundle and Android `arm64-v8a` `.apk` (plus `.sha256` checksums) on every push/PR merge to `main` (and manual dispatch). When the version in [`orcsync-core/Cargo.toml`](./orcsync-core/Cargo.toml) and [`orcsync-app/pubspec.yaml`](./orcsync-app/pubspec.yaml) does not yet have a `v<version>` tag on GitHub and all checks/builds pass, it automatically creates the `v<version>` tag and publishes a GitHub Release with both packages attached.

---

## Documentation

- [Rust Core Specification](./spec/core.md)
- [App UX & Design Specification](./spec/app.md)
- [Architecture Decision Records (ADRs)](./spec/adr/)
- [Wire Contracts & Schemas](./spec/contracts/)
- [Changelog](./CHANGELOG.md)

---

## License

Proprietary (`LicenseRef-Proprietary` in [`orcsync-core/Cargo.toml`](./orcsync-core/Cargo.toml)). All rights reserved.
