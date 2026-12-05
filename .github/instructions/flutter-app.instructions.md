---
name: "Orcsync Flutter App"
description: "Use when editing Flutter UI screens, widgets, AppController state, Dart backends, FFI worker pool, models, or Flutter tests in orcsync-app."
applyTo: "orcsync-app/lib/**, orcsync-app/test/**"
---

# Orcsync Flutter App Guidelines

Consult [docs/agent/architecture.md](../../docs/agent/architecture.md) and [docs/agent/gotchas-and-history.md](../../docs/agent/gotchas-and-history.md) for state/UI invariants.

## Imports & SDK Conventions

- **Always import `package:material_ui/material_ui.dart`** instead of `package:flutter/material.dart` in UI files across `orcsync-app`.
- Dart SDK constraint is `^3.14.0`; keep `flutter analyze` completely clean (`package:flutter_lints/flutter.yaml`).

## UX & Product Copy Rules (`spec/app.md`, ADR-0001)

- **Zero `"Archive"` in UI copy**: Always use **Received / Saved**, **Destination Folder / Save to**, **Saved files**, and **Sync / Share**. Keep raw protocol/JSON internals out of end-user UI copy.
- **Post-Mutation Navigation & Partial-Success Policy (standard across all forms/actions)**: If a user-triggered action persists a primary local change (e.g. `proposeContract`, `targetApproveContract`, `source_confirm_revision`, pairing, etc.) and a secondary/remote step fails (e.g. `submitProposalToPeer` fails because the peer is unreachable), **always refresh local state, exit/pop the creation/edit form so the user sees the persisted result, and show a clear partial-outcome message** explaining both what was saved and what failed. Only stay on the form when zero changes were persisted (validation/overlap/DB failure). Wrap secondary post-pop snackbars by capturing `ScaffoldMessenger.of(context)` before `Navigator.pop()`.
- **Peer reachability honesty**: UDP 42024 beacons (`discoverLanPeers` / `listDiscoveredPeers`) only provide endpoint hints (`_recordPeerUdpHint`); **never** mark a trusted peer `onlineWifi` (green) until an actual mTLS TCP request succeeds.
- **Responsive layout**: Mobile-first (`>=48dp` touch targets, `<800dp` bottom `NavigationBar`); desktop (`>=800dp`) uses `NavigationRail` + centered column (`maxWidth: 760dp`).
- **Folder display & deduplication**: Always normalize paths and SAF URIs through `folder_display_utils.dart` (`normalizeLocationKey`, `disambiguateFolderLabels`, `buildDestinationOptions`) so duplicate paths never appear and colliding names show the shortest unique ancestor (`foo/.../Screenshots`).
- **Picker cancel safety**: `PlatformIoService.pickFolder()` returns `null` on user cancel and throws `FolderPickerUnavailableException` only on OS picker failure. Never overwrite existing user selections on cancel.

## State & Backend Invariants (`app_controller.dart`, `lib/backend/`)

- **Local-first startup**: `AppController.initialize()` MUST complete from local state without blocking on LAN discovery or unreachable peers.
- **Refresh coalescing**: Keep `refreshAll()` coalesced so background silent polls never clobber user edits or drop an explicit non-silent refresh.
- **Battery & Wi-Fi lifecycle**: `HomeShell` forwards `AppLifecycleState` to `AppController.setAppForeground()` — backgrounding pauses `_pollTimer` and `_liveTransferTimer`. On Android `wifi_lost`, immediately call `cancelActiveTransfers()` and release `highPower` locks.
- **Android FFI pool** (`android_core_backend.dart`): Route all `liborcsync_core.so` calls through `PersistentFfiWorkerPool` (`maxWorkers = 3`); keep `cancel_active_transfers` on `highPriority: true` so it never queues behind active uploads.
- **Desktop IPC** (`desktop_ipc_backend.dart`): Preserve `binary_mtime_ms` stale-daemon replacement and `ORCSYNC_DAEMON_BIN` override.
- **Model parity & generated API client (ADR-0004)**: Wire DTOs (`lib/models/generated/wire_models.g.dart`) and the typed RPC client (`lib/backend/generated/orcsync_api_client.g.dart`) are generated from Rust via `make gen-contracts`. Never hand-edit `*.g.dart` files and never add raw `backend.sendCommand({'cmd': ...})` calls in `lib/state/` or `lib/screens/` — always call `OrcsyncApiClient`. Keep UI errors/helpers in `lib/models/orcsync_errors.dart` and `.fromDto()` adapters in `lib/models/orcsync_models.dart`.

## Validation

```bash
make check    # flutter analyze + check-contracts (drift + round-trip) + Rust & Flutter tests
```
