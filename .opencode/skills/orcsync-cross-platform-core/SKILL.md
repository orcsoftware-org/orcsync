---
name: Orcsync Cross-Platform Core
description: Cross-platform Rust core, SQLite migration, mTLS, discovery, and Android FFI invariants when modifying orcsync-core on Windows
---

# Orcsync Cross-Platform Rust Core

Use this skill before editing any files under `orcsync-core/`. Read `docs/agent/architecture.md` and `docs/agent/schemas-and-contracts.md` first for detailed maps.

## Cross-Platform Compatibility Rules (Developing on Windows)
- **Target parity**: `orcsync-core` targets Ubuntu/Linux, Windows, macOS, and Android (`aarch64-linux-android` as `cdylib`/`staticlib`).
- **Platform gating**:
  - Put OS-specific APIs behind `#[cfg(windows)]`, `#[cfg(unix)]`, or `#[cfg(target_os = "android")]` with clean trait/module boundaries so non-Windows targets continue to compile.
  - Unix uses `libc = "=0.2.191"`; Windows uses `windows-sys = "=0.59.0"` (`Win32_Foundation`, `Win32_Storage_FileSystem`). Never import `std::os::windows` or `std::os::unix` outside `cfg`-gated blocks.
- **Exact dependency pinning**: Every dependency in `orcsync-core/Cargo.toml` MUST use `=x.y.z`. Verify Android NDK (`aarch64-linux-android`) and Linux compatibility before adding any crate with native C/C++ build steps.
- **Edition & MSRV**: Rust `edition = "2024"`, MSRV `1.85`.

## Persistence & Migrations (`src/persistence/`)
- SQLite uses `WAL` mode and `synchronous = FULL`; only one `OrcsyncAgent` owns a DB at a time.
- `MIGRATIONS` is strictly **append-only** (currently at v11). Never edit applied migration SQL—append a new `MigrationStep`.
- Preserve `archive_entries` immutability and provenance; use `contract_tombstones` when deleting disabled contracts so peer reconciliation never resurrects them.

## Protocols, Security & Performance
- **Error handling**: Use `thiserror` / `CoreError` + `ErrorCode` (`src/domain.rs`). Never panic on untrusted peer input or filesystem errors.
- **Management IPC** (`src/management/types.rs`): `ManagementRequest` uses `#[serde(tag = "cmd", rename_all = "snake_case")]`, `ManagementResponse` uses `#[serde(tag = "status", rename_all = "snake_case")]`. Whenever wire types change, update contracts via the `orcsync-contracts` skill.
- **Peer mTLS** (`src/protocol.rs`, `src/transfer/`): Untrusted connections are restricted strictly to `PairV2Submit`, `PairV2SasHello`, and `PairV2PollStatus`. All other requests require a non-revoked pinned BLAKE3 peer certificate.
- **Transfers**: Prefer `PeerRequest::StreamDelivery` (256 KiB buffers). Skip TCP connect when a contract has 0 pending deliveries. Check `CancellationFlag` (`tokio::sync::Notify`, no sleep polling).
- **UDP 42024 Discovery** (`src/discovery.rs`): Treat beacons as untrusted hints; update `trusted_peers.endpoint_addr` ONLY when BOTH `device_id` and `cert_fingerprint_blake3` match a non-revoked peer.
- **Logging** (`src/logging.rs`): Never log management tokens, pairing tokens, or raw user file paths in default logs.

## Android FFI (`src/ffi.rs`)
- Every `#[unsafe(no_mangle)] pub extern "C" fn` returning `*mut c_char` MUST be freed via `orcsync_core_free_string`.
- Keep `orcsync_core_init_android` idempotent for the same canonical `data_dir` (reuse runtime, refresh SAF bridge).
- **Deadlock rule**: Always drop/shutdown previous `EmbeddedNodeState` *outside* the `EMBEDDED_STATE` `Mutex`.
- Keep `saf_bridge.rs` aligned with `SafBridgeServer.kt` (`127.0.0.1:0` + `X-Orcsync-Saf-Token`).
