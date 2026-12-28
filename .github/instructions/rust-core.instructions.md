---
name: "Orcsync Rust Core"
description: "Use when editing Rust code, SQLite migrations, mTLS protocols, LAN discovery, routing templates, FFI bindings, or tests under orcsync-core."
applyTo: "orcsync-core/**"
---

# Orcsync Rust Core Guidelines

Consult [docs/agent/architecture.md](../../docs/agent/architecture.md) and [docs/agent/schemas-and-contracts.md](../../docs/agent/schemas-and-contracts.md) before scanning `orcsync-core/src/`.

## Toolchain & Dependencies

- Edition `2024`, MSRV `1.85` (`orcsync-core/Cargo.toml`).
- **Exact version pinning**: Always pin dependencies with `=x.y.z` and verify cross-platform Android (`aarch64-linux-android`) + Linux compatibility before adding native crates.
- Use `thiserror` / `CoreError` + `ErrorCode` (`src/domain.rs`) for all typed errors; never panic on untrusted peer or filesystem input.

## Persistence & Migrations (`src/persistence.rs`)

- SQLite runs in `WAL` mode with `synchronous = FULL`. Only one `OrcsyncAgent` owns a database at a time.
- `MIGRATIONS` is strictly **append-only** (currently v1–v6; v7 is reserved for ADR-0002). Never modify applied migration SQL — append a new `MigrationStep`.
- Preserve `archive_entries` immutability and provenance; use `contract_tombstones` when deleting disabled contracts so peer reconciliation never resurrects them.

## Protocols, Security & Performance

- **Management IPC** (`src/management/types.rs`): `ManagementRequest` uses `#[serde(tag = "cmd", rename_all = "snake_case")]`, `ManagementResponse` uses `#[serde(tag = "status", rename_all = "snake_case")]`. Whenever you add or modify management wire types, run `make gen-contracts` and verify with `make check-contracts` (feature-gated `schemars` + Dart codegen + exhaustive golden round-trip gate per ADR-0004).
- **Peer mTLS** (`src/protocol.rs`, `src/transfer.rs`): Untrusted connections are strictly restricted to `PairV2Submit`, `PairV2SasHello`, and `PairV2PollStatus`. All sync/contract requests require a non-revoked pinned peer cert.
- **Transfers**: Prefer raw binary `PeerRequest::StreamDelivery` (256 KiB buffers) over legacy `TransferChunk`. Skip TCP connect when a contract has 0 pending deliveries. Check `CancellationFlag` (uses `tokio::sync::Notify`, no polling sleep).
- **UDP 42024 Discovery** (`src/discovery.rs`): Treat beacons as untrusted hints; update `trusted_peers.endpoint_addr` ONLY when BOTH `device_id` and `cert_fingerprint_blake3` match a non-revoked peer.
- **Logging** (`src/logging.rs`): Never log management tokens, pairing tokens, or raw user file paths in default logs.

## Android FFI (`src/ffi.rs`)

- Every exported `#[unsafe(no_mangle)] pub extern "C" fn` returning `*mut c_char` MUST be freed by callers via `orcsync_core_free_string`.
- Keep `orcsync_core_init_android` idempotent for the same canonical `data_dir` (reuse runtime, refresh SAF bridge).
- **Deadlock rule**: Always drop/shutdown previous `EmbeddedNodeState` *outside* the `EMBEDDED_STATE` `Mutex`.

## Validation & Disk Hygiene

```bash
# Prefer targeted suites during edit loops to avoid linking all 15 integration test binaries repeatedly:
cd orcsync-core && cargo test --test <suite_name>
# Full suite before committing:
cd orcsync-core && cargo test
# If daemon behavior changed:
cd orcsync-core && cargo build --release --bin orcsync-daemon
# Periodically reclaim stale Cargo debug/test binaries & incremental cache (keeps release/Android builds):
make clean-debug
```

Keep `[profile.dev] debug = "line-tables-only"` and `[profile.dev.package."*"] debug = 0` in `orcsync-core/Cargo.toml` so `target/debug` does not grow to tens of gigabytes. Add or extend integration tests in `tests/spec_compliance_tests.rs`, `tests/lan_and_app_enablers.rs`, or `tests/folder_dedup_and_cleanup.rs` rather than adding new top-level `tests/*.rs` crates unless genuinely needed (each top-level integration test file links its own full binary).
