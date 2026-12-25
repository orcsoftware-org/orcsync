---
name: Orcsync Flutter App & Tactile v3 UI
description: Enforce Orcsync Flutter conventions, material_ui imports, Tactile v3 spatial IA, terminology, and Windows/mobile parity
---

# Orcsync Flutter App & Tactile v3 UI

Use this skill when editing files under `orcsync-app/lib/` or `orcsync-app/test/`. Consult `docs/agent/architecture.md` and `docs/agent/gotchas-and-history.md` for state/UI invariants.

## Imports & Static Analysis
- **Always import `package:material_ui/material_ui.dart`** instead of `package:flutter/material.dart` in UI files across `orcsync-app`.
- Dart SDK constraint is `^3.14.0`. Keep `flutter analyze` completely clean (`flutter_lints`).

## UX, Terminology & Layout Rules (`spec/app.md`, ADR-0001, ADR-0007)
- **Never use `"Archive"`** in user-facing UI copy or error messages. Use **Received / Saved**, **Destination Folder / Save to**, **Saved files**, and **Sync / Share**.
- **3-tab spatial IA**: `Devices | Sync | Folders` (with Logs under Settings).
- **Responsive layout**:
  - Mobile (`<800dp`): `>=48dp` touch targets + bottom `NavigationBar`.
  - Desktop (`>=800dp`, including Windows): `NavigationRail` + centered content column (`maxWidth: 760dp`).
- **Post-mutation partial-success policy**: If a primary local mutation succeeds and a secondary/remote peer call fails, refresh local state, pop the form so the user sees the saved item, and show a clear partial-outcome snackbar (capture `ScaffoldMessenger.of(context)` before `Navigator.pop()`). Only stay on the form when nothing persisted.
- **Peer reachability honesty**: UDP 42024 beacons only update endpoint hints; never show a peer as `onlineWifi` (green) until an actual mTLS TCP request succeeds.
- **Folder display & deduplication**: Normalize paths and SAF URIs through `folder_display_utils.dart` (`normalizeLocationKey`, `disambiguateFolderLabels`, `buildDestinationOptions`).
- **Picker cancel safety**: `PlatformIoService.pickFolder()` returns `null` on cancel and throws `FolderPickerUnavailableException` only on OS failure. Never overwrite existing selections on cancel.

## State & Backend Parity (`lib/state/`, `lib/backend/`)
- **Local-first startup**: `AppController.initialize()` MUST finish from local state without blocking on LAN discovery or unreachable peers.
- **Refresh coalescing**: Keep `refreshAll()` coalesced so silent background polls never clobber edits or drop explicit refreshes.
- **Desktop IPC** (`desktop_ipc_backend.dart`): Preserve `binary_mtime_ms` stale-daemon replacement, `ORCSYNC_DAEMON_BIN` override, and Windows `.exe` process handling alongside Linux/macOS.
- **Android parity**: Do not break `AppLifecycleState` foreground/background timer pausing, Android `wifi_lost` cancellation, or `PersistentFfiWorkerPool` (`cancel_active_transfers` `highPriority: true`).
- **Typed API**: Use `OrcsyncApiClient`, never raw `sendCommand` maps.
