# Orcsync — Agent Guide

**Orcsync** is a direct, private, LAN-first peer-to-peer file sharing and sync system between trusted devices (Ubuntu/Linux desktop ↔ Android, extensible to macOS/Windows) with immutable receiver-organized storage and zero cloud.

> **Start here before scanning the repo.** Read only the memory file(s) needed for your task:
> - System & file map, dataflows: [docs/agent/architecture.md](./docs/agent/architecture.md)
> - SQLite schemas, IPC/mTLS/FFI/SAF wire contracts, enums: [docs/agent/schemas-and-contracts.md](./docs/agent/schemas-and-contracts.md)
> - Real-world gotchas, Wave 2 fixes, ADR-0001/0002 roadmap: [docs/agent/gotchas-and-history.md](./docs/agent/gotchas-and-history.md)
>
> **Persistent project memory (Hindsight AI)**: For every non-trivial task, use the `hindsight-memory` skill ([`.github/skills/hindsight-memory/SKILL.md`](./.github/skills/hindsight-memory/SKILL.md) / [`.opencode/skills/hindsight-memory/SKILL.md`](./.opencode/skills/hindsight-memory/SKILL.md)) **before** starting work (to recall context, decisions, and gotchas) and **after** finishing work (to retain outcomes, root causes, and learnings).
>
> Scoped guidelines in [.github/instructions/](./.github/instructions/) auto-attach when editing Rust core, Flutter, Android Kotlin, or spec files.

---

## Repository Map

| Path | Role |
| --- | --- |
| `orcsync-core/` | Rust (`edition = "2024"`, MSRV `1.85`) shared core (`rlib`/`cdylib`/`staticlib`) + `orcsync-daemon` binary. Owns SQLite, mTLS, LAN UDP discovery, routing, transfers, and Android C-ABI FFI. |
| `orcsync-app/` | Primary Flutter app (`sdk: ^3.14.0`) for Android & Linux desktop, plus Android Kotlin native layer (`MainActivity.kt`, `OrcsyncSyncService.kt`, `SafBridgeServer.kt`). |
| `spec/` | Authoritative specs (`core.md`, `app.md`), ADRs (`adr/0001-*.md`, `adr/0002-*.md`, `adr/0003-*.md`), phased implementation plans (`plans/`), mockups, and field bug/design notes (`prompts/`). |
| `Makefile` | Root developer entrypoint (`make help`, `make check`, `make test`, `make analyze`, `make run-linux`, `make android-core`, `make android-apk`). |
| `scripts/` | Build and launcher scripts invoked by `Makefile` (`scripts/run-ubuntu-instance.sh`, `scripts/build-android-core.sh`). |
| `CHANGELOG.md` | Chronological milestone & bug-fix log. Update for notable user-visible or architectural changes. |

---

## Architecture Snapshot

- **Single source of truth**: `orcsync-core` exclusively owns the node's SQLite DB (`orcsync.db`), X.509 mTLS identity (`credentials/`), capture spool (`spool/`), and default received-files dir (`archive/`). The GUI **never** reads/writes SQLite directly.
- **Desktop**: `orcsync-app` (`DesktopIpcBackend`) spawns/reuses headless `orcsync-daemon` and sends 4-byte big-endian length-prefixed JSON `AuthenticatedManagementEnvelope` frames over loopback TCP (`127.0.0.1:<ephemeral>`), authenticated with `management.token`. Peer sync runs over pinned mTLS on `0.0.0.0:49210` (fallback ephemeral); passive UDP `42024` discovery responder runs alongside.
- **Android**: `orcsync-app` (`AndroidCoreBackend`) embeds `liborcsync_core.so` via a persistent Dart FFI worker isolate pool (`maxWorkers = 3`). Kotlin (`MainActivity.kt`) runs a loopback-only HTTP `SafBridgeServer` (`127.0.0.1:<ephemeral>`, `X-Orcsync-Saf-Token`) so Rust reads Android SAF `content://` trees without broad storage permissions, and manages `OrcsyncSyncService` (foreground service) + Wi-Fi `EventChannel`.
- **Transfer pipeline**: Source scans & captures into `observation_journal` / `captured_versions`, plans `deliveries`, connects over pinned mTLS, offers manifests, and streams raw binary bytes via `PeerRequest::StreamDelivery` (256 KiB buffers). Target stages → BLAKE3-verifies → publishes + writes recovery sidecar → commits SQLite → acknowledges.

---

## Build, Test & Run Commands

```bash
# Run static analysis + contract drift/round-trip verification + all Rust & Flutter tests
make check

# Individual test/analysis/contract suites
make test-core          # cd orcsync-core && cargo test
make analyze            # cd orcsync-app && flutter analyze
make test-app           # cd orcsync-app && flutter test
make gen-contracts      # regenerate spec/contracts/* and Dart wire_models.g.dart / orcsync_api_client.g.dart
make check-contracts    # fail on contract drift + run Rust & Dart golden round-trip tests

# Rust core release daemon (preferred by desktop launcher)
make daemon             # cd orcsync-core && cargo build --release --bin orcsync-daemon

# Run Linux desktop instance (rebuilds release daemon + Linux app automatically when changed)
make run-linux                                              # default ~/.local/share/orcsync
make run-linux INSTANCE=node-a DISPLAY_NAME="PC A"          # isolated instance under ~/.local/share/orcsync-instances/node-a
./scripts/run-ubuntu-instance.sh --rebuild node-a "PC A"    # direct script invocation

# Build Android native .so (gitignored in jniLibs/) & release APK (requires cargo-ndk, aarch64-linux-android, NDK, JDK 21)
make android-core       # compiles liborcsync_core.so into orcsync-app/android/app/src/main/jniLibs/ (skips if up to date)
make android-apk        # ensures liborcsync_core.so is fresh, then runs flutter build apk --release
```

> **Linux display note**: `scripts/run-ubuntu-instance.sh` defaults `GDK_BACKEND=x11`.
> **Android native `.so`**: `orcsync-app/android/app/src/main/jniLibs/` is gitignored and built on demand via `make android-core`. Gradle (`preBuild`) fails fast with instructions if the `.so` is missing.
> **Daemon staleness**: `DesktopIpcBackend` compares `daemon_info.json`'s `binary_mtime_ms` against the on-disk daemon binary and automatically replaces outdated running daemons on launch.

---

## Non-Negotiable Conventions & Invariants

1. **Product terminology (ADR-0001 D1)**: **Never** use the word `"Archive"` in user-facing UI copy or error messages. Use **Received / Saved**, **Destination Folder / Save to**, **Saved files**, and **Sync / Share**. Internal Rust/SQLite identifiers (`archive_entries`, `ArchiveManager`, `archive_dir`) intentionally keep `archive` for compatibility.
2. **Data safety**: Committed received bytes are immutable; source deletions/disappearances NEVER delete saved copies. Retries never create duplicate logical entries. Acks are sent only after durable commit.
3. **Trust & security**:
   - Peer traffic is strictly pinned mTLS (BLAKE3 cert fingerprint). Untrusted connections on `PeerTargetServer` are isolated to `PairV2Submit`, `PairV2SasHello`, and `PairV2PollStatus`.
   - UDP `42024` discovery packets are untrusted hints — only update a trusted peer's `endpoint_addr` when BOTH `device_id` and `cert_fingerprint_blake3` match a non-revoked peer.
   - Never log auth tokens or raw file paths in default runtime logs (`logging.rs` redacts tokens).
4. **Rust core rules**: `edition = "2024"`, MSRV `1.85`, exact `=x.y.z` dependency pinning in `orcsync-core/Cargo.toml`. SQLite migrations in `persistence/migrations.rs` are strictly append-only (currently at v13).
5. **Flutter UI rules**: **Import `package:material_ui/material_ui.dart`**, NOT `package:flutter/material.dart` (enforced across all `orcsync-app` UI files). Keep UI responsive (`<800dp` `NavigationBar`, `>=800dp` `NavigationRail` + `maxWidth: 760dp`).
6. **Android battery & startup rules**: Hold `WakeLock`/`WifiLock` ONLY while `highPower == true` (active transfers); hold `MulticastLock` ONLY during bounded ~1.8s discovery bursts; keep `AppController.initialize()` strictly local-first (never block startup on unreachable peers).
7. **Commit & change hygiene**:
   - **Commit per ADR phase**: Implement, verify (tests & static analysis green), and commit each ADR/plan phase independently rather than bundling multiple phases into a single commit.
   - **Separate refactoring from features**: Keep structural/mechanical refactors (file splits, test harness cleanup, script/build reorganizations) in dedicated commits with zero behavioral change—never mix them with feature work or bug fixes.

---

## Spec & Roadmap Status

| Document | Status | Summary |
| --- | --- | --- |
| [spec/core.md](./spec/core.md) | Active baseline | Normative Rust core specification (v2 evolution). |
| [spec/app.md](./spec/app.md) | Active baseline | UX, 3-tab spatial IA (`Devices \| Sync \| Folders`), Tactile v3 design system, screens, and platform rules for `orcsync-app`. |
| [spec/adr/0001-design-evolution-v2.md](./spec/adr/0001-design-evolution-v2.md) | **Implemented** (Phases 1–6) | Pairing v2 (compact QR + LAN SAS), single-step activation, receiver routing privacy, Organization Presets, File Types registry, Routing v2 (`{peer_name}`/`{sync_name}`), large file limits, Received destinations. |
| [spec/adr/0002-destination-migration-and-refresh.md](./spec/adr/0002-destination-migration-and-refresh.md) | **Implemented** (Phases 1–4) | Post-sync local destination & rule migration (policy history + ledger `storage_root`, two-tier validation, crash-safe local move/copy, non-blocking Flutter UX) + optional `IncludeExisting`-gated sender Refresh. |
| [spec/plans/0002-destination-migration-and-refresh-plan.md](./spec/plans/0002-destination-migration-and-refresh-plan.md) | **Completed** | Concrete file-by-file plan for ADR-0002 (Migrations 7 & 8, `src/migration.rs`, UI, Phase 4 Refresh). |
| [spec/adr/0003-android-receiver-storage-and-default-destination.md](./spec/adr/0003-android-receiver-storage-and-default-destination.md) | **Implemented** (Phases 1–4) | Android SAF receiver storage (`AndroidSafTargetAdapter` + read/write `SafBridgeServer`), configurable Default Destination Folder (new syncs only), honest Android `Open Folder` & legacy app-private migration UX. |
| [spec/plans/0003-android-receiver-storage-and-default-destination-plan.md](./spec/plans/0003-android-receiver-storage-and-default-destination-plan.md) | **Completed** | Concrete file-by-file plan for ADR-0003 (Default folder, Kotlin SAF write bridge, `AndroidSafTargetAdapter`, Flutter UX). |
| [spec/plans/0004-maintainability-refactor-plan.md](./spec/plans/0004-maintainability-refactor-plan.md) | **Completed** (Phases 1–5) | Zero-behavior-change decomposition of Rust monoliths (`persistence/`, `management/`, `platform/`, `migration/`, `transfer/`), unified Rust & Flutter test harnesses, and Flutter `AppController`/screen splits. |
| [spec/adr/0004-management-contract-codegen-and-verification.md](./spec/adr/0004-management-contract-codegen-and-verification.md) | **Implemented** (Phases 1–4) | Feature-gated Rust `schemars` single source of truth, minimal repo-owned Dart DTO + `OrcsyncApiClient` generator, and exhaustive real-`serde_json` round-trip verification gate. |
| [spec/plans/0004-management-contract-codegen-and-verification-plan.md](./spec/plans/0004-management-contract-codegen-and-verification-plan.md) | **Completed** | 4-phase implementation plan for ADR-0004 (schema/golden export, Dart codegen, `AppController` migration, `make check` enforcement). |
| [spec/adr/0005-android-wifi-direct-and-live-peer-status.md](./spec/adr/0005-android-wifi-direct-and-live-peer-status.md) | **Implemented** (Phases 1–4) | Android-to-Android Wi-Fi Direct ("Direct Link": remembered group + 1-tap reconnect + single-scan Pairing v2 QR, `WifiNetworkSpecifier` fallback, ephemeral endpoints, zero desktop impact) + always-visible live peer reachability status. |
| [spec/plans/0005-android-wifi-direct-and-live-peer-status-plan.md](./spec/plans/0005-android-wifi-direct-and-live-peer-status-plan.md) | **Completed** | 4-phase implementation plan for ADR-0005 (Rust ephemeral endpoints, live peer status UI, Kotlin `WifiDirectManager`, Android Direct Link UI). |
| [spec/adr/0006-conflict-policies-aliases-cycle-safety-and-sync-feed.md](./spec/adr/0006-conflict-policies-aliases-cycle-safety-and-sync-feed.md) | **Implemented** (Phases 1–4) | Receiver-local `CollisionPolicy` (`add_timestamp` / `rename_and_replace` / `replace`) with `_YYYYMMDDHHMMSS` suffixes & unrelated-file safety guard, `AcknowledgeMissingEntries`, custom peer aliases (`SetPeerAlias`), two-layer sync-cycle prevention (setup guard + `provenance_hops` runtime loop-breaker), and persistent cursor-paginated Sync Feed (Migration v10). |
| [spec/plans/0006-conflict-policies-aliases-cycle-safety-and-sync-feed-plan.md](./spec/plans/0006-conflict-policies-aliases-cycle-safety-and-sync-feed-plan.md) | **Completed** | 4-phase implementation plan for ADR-0006 (Migration v10, collision policies, cycle prevention, Sync Feed + ADR-0004 codegen). |
| [spec/adr/0007-tactile-v3-design-system-and-spatial-ia.md](./spec/adr/0007-tactile-v3-design-system-and-spatial-ia.md) | **Implemented** (Phases 1–6) | Tactile v3 Design System (Dark default + Light), 3-tab spatial IA (`Devices \| Sync \| Folders`), chat-aligned lazy Sync Feed, collapsible Devices + full-page `DeviceDetailScreen`, directional `FoldersScreen`, ADR-0006 collision/cycle UI controls, and Logs relocated into Settings. |
| [spec/plans/0007-tactile-v3-design-system-and-spatial-ia-plan.md](./spec/plans/0007-tactile-v3-design-system-and-spatial-ia-plan.md) | **Completed** | 6-phase implementation plan for ADR-0007 (theme & primitives, 3-tab shell & Settings, Devices/DeviceDetail, Sync Feed, Folders & secondary flows, tests & docs). |
| [spec/plans/0008-core-scheduler-push-events-and-fs-watchers-plan.md](./spec/plans/0008-core-scheduler-push-events-and-fs-watchers-plan.md) | **Completed** (Phases 1–5) | Core-owned autonomous `SyncScheduler` + `PeerReachabilityTracker` + `SyncRunner`, typed `EventHub` push events over Desktop IPC (`SubscribeEvents`) & Android FFI (`orcsync_core_poll_events`), desktop OS filesystem watchers (`notify = "=8.2.0"`) + targeted dirty-path scans, Android `ContentObserver` source hints (`NotifySourceHint`), and timer-free reactive Flutter state. |
| [spec/adr/0009-protocol-v2-simplified-contracts.md](./spec/adr/0009-protocol-v2-simplified-contracts.md) | **Implemented** | Clean-cut Protocol v2 flat 1:1 contracts (no revisions, `MappingId`, `ReceivingCapabilityManifest`, or RFC 8785 JCS), 5-state `ContractState` (`Proposed`/`Active`/`Paused`/`Rejected`/`Revoked`), 2-step 1-RT handshake (`ProposeContract` → `AcceptContract`), lazy expiry, receiver-local `max_accepted_file_bytes`, `Ping`/`Pong` reachability, and append-only Migration v12. |
| [spec/adr/0010-security-threat-model-and-protocol-hardening.md](./spec/adr/0010-security-threat-model-and-protocol-hardening.md) | **Implemented** (Phases 1–2) | Pre-store threat model & protocol/storage/OS hardening (D1–D9): trusted-peer & contract identity immutability, opt-in pairing window & verify-before-consume QR lockout, mTLS/IPC/SAF connection & rate caps, verified-mTLS UDP endpoint updates, strict wire IDs & checked math, symlink-free target publication & safe EXIF/gzip bounds, Android manifest backup/cleartext policies & release signing/R8, atomic `0600` secret files, mandatory `600k` PBKDF2 backups, and expanded log redaction. |
| [prompts/2026-12-01.md](./spec/prompts/2026-12-01.md) | Reference notes | Version suffix, deleted-file stuck error, custom device aliases, and Tactile v3 redesign notes feeding ADR-0006 & ADR-0007. |
| [prompts/2026-11-29.md](./spec/prompts/2026-11-29.md) | Reference notes | Android fixes already shipped in commit `ce8784e`; Linux post-sync migration fed ADR-0002. |
| [prompts/2026-11-30.md](./spec/prompts/2026-11-30.md) | Reference notes | `FromActivation` baseline bug fixed (Migration 9); Android receiver storage & `Open Folder` issues fed ADR-0003. |

---

## Keeping Agent Docs Current

When you add or modify SQLite migrations, `ManagementRequest`/`PeerRequest` variants, FFI/MethodChannel APIs, or complete an ADR phase:
1. Update the affected file under `docs/agent/` (`architecture.md`, `schemas-and-contracts.md`, or `gotchas-and-history.md`).
2. Append a concise entry to [CHANGELOG.md](./CHANGELOG.md).
