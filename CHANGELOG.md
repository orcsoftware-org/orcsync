# Orcsync Project History & Issue Log

This file tracks all major milestones, architecture changes, and bugs discovered and fixed in `orcsync`.

---

## Releases

### [Unreleased] — Store Readiness Wave 2 (Microsoft Store MSIX Scaffolding)

- **Windows MSIX packaging (`orcsync-app/windows/msix/`, `scripts/package-windows-msix.ps1`, `Makefile`, CI)**:
  - Added `AppxManifest.xml.template` (`Windows.Desktop`, `rescap:runFullTrust`, `internetClientServer`, `privateNetworkClientServer`, EN/RU/NL languages, Tactile v3 `#141713` splash/tile color) and committed MSIX tile/logo PNG assets under `orcsync-app/windows/msix/Assets/` (StoreLogo, Square44x44 + transparent targetsize-256, Square150x150, Square310x310, Wide310x150, SplashScreen, scale-200 variants).
  - Added `scripts/package-windows-msix.ps1` (and `make windows-msix`) to stage `orcsync_app.exe`, `orcsync-daemon.exe`, Flutter DLLs, `data/`, MSVC CRT DLLs, assets, and rendered `AppxManifest.xml` (4-part Store version ending in `.0`) and pack `dist/windows/ORCSync-<version>-windows-x64.msix` + `.sha256` via `makeappx.exe`, with optional local sideload self-signing (`-TestCertThumbprint`).
  - Added optional Microsoft Store MSIX build/upload step in `.github/workflows/release-packages.yml`, activated automatically when `ORCSYNC_MSIX_IDENTITY_NAME`, `ORCSYNC_MSIX_PUBLISHER`, and `ORCSYNC_MSIX_PUBLISHER_DISPLAY_NAME` secrets are configured (uploaded separately as `microsoft-store-windows-msix`).
- **Pre-init default received folder parity (`orcsync-app`)**:
  - Added `DesktopIpcBackend.resolveDefaultArchiveDirForPlatform` so the pre-initialization fallback resolves `%USERPROFILE%\ORCSync` on Windows (matching `orcsync-core/src/bin/orcsync_daemon.rs`) and stays outside MSIX-virtualized `%LOCALAPPDATA%`.

### [0.6.2] — 2026-12-30

Bugfix & build-portability release for `orcsync-app` (`0.6.2+17`) and `orcsync-core` (`0.6.2`):

- **Older x86-64 CPU compatibility on Linux & Windows (`orcsync-app`, `scripts/`, CI)**:
  - Forced baseline `-march=x86-64 -mtune=generic` for `x86_64`/`AMD64` builds in `orcsync-app/linux/CMakeLists.txt` so `orcsync_app` is not stamped with `x86-64-v3` ISA requirements on newer host toolchains, allowing it to run on pre-AVX2 CPUs (such as Intel Sandy Bridge) while `orcsync-daemon` and `libflutter_linux_gtk.so` continue to use runtime CPUID dispatch for AVX2/AVX-512.
  - Added baseline `x86-64` (SSE2) compiler guards in `orcsync-app/windows/CMakeLists.txt` (rejecting `/arch:AVX*` on MSVC and enforcing `-march=x86-64 -mtune=generic` on Clang/`clang-cl`) and environment preflight checks in `scripts/package-windows.ps1`.
  - Added `readelf -n` ELF `.note.gnu.property` verification in `scripts/package-linux.sh` and `.github/workflows/release-packages.yml` to fail packaging if any Linux bundle binary requires `x86-64-v3` or `x86-64-v4`.
- **Flutter `3.50.4` l10n codegen refresh (`orcsync-app`)**:
  - Regenerated `orcsync-app/lib/l10n/generated/app_localizations.dart` using `GlobalMaterialLocalizations.delegates` from `package:material_ui/material_ui.dart`.

### [0.6.1] — 2026-12-28

Store Readiness Wave 1 & UX polish release for `orcsync-app` (`0.6.1+16`) and `orcsync-core` (`0.6.1`):

- **Canonical App ID alignment (`org.orcsoftware.orcsync`)**:
  - Unified application identifiers across Android (`applicationId` in `orcsync-app/android/app/build.gradle.kts`), macOS (`PRODUCT_BUNDLE_IDENTIFIER` in `AppInfo.xcconfig` & `project.pbxproj`), Linux (`APPLICATION_ID` in `linux/CMakeLists.txt`), and website config (`site/assets/js/release-config.js`, `site/README.md`).
  - Updated `orcsync-app/pubspec.yaml` description.
- **Google Play Store policy & build compliance (`orcsync-app`, Android, CI)**:
  - Removed the Play-restricted `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` permission from `AndroidManifest.xml` and updated `MainActivity.kt` to open standard system battery settings (`ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS`, fallback `ACTION_APPLICATION_DETAILS_SETTINGS`).
  - Added Android 14/15+ `onTimeout()` overrides and a monochrome vector status-bar notification icon (`ic_stat_orcsync.xml`) to `OrcsyncSyncService.kt`.
  - Scoped Android `ndk.abiFilters` (default `arm64-v8a`, overridable via `-PorcsyncAndroidAbis`) and enabled `ndk.debugSymbolLevel = "SYMBOL_TABLE"` in release builds so Play Store `.aab` bundles stay aligned with `liborcsync_core.so` and include crash debug symbols.
  - Added explicit `-Wl,-z,max-page-size=16384` linking + automatic 16 KB ELF `PT_LOAD` alignment verification and `--aab` / `--all` Play Store bundle packaging (`dist/android/ORCSync-<version>.aab` + `.sha256` + R8 `mapping.txt`) to `scripts/build-android-core.sh`, `Makefile` (`make android-aab`), and `.github/workflows/release-packages.yml` (activated automatically when `ORCSYNC_KEYSTORE_*` secrets are configured).
- **In-app Legal, Privacy & Open-Source Licenses (`orcsync-app`)**:
  - Added `PlatformIoService.openExternalUrl` (strictly `https://`-only, wired via Android `MainActivity.kt` `openExternalUrl` and desktop OS openers), `oss_licenses.dart` (`LicenseRegistry` attributions for `orcsync-core` Rust crates), and Privacy Policy, Website & Support, and Open-Source Licenses entries in **Settings → About ORCSync** across EN, RU, and NL (`store_readiness_test.dart`).
- **Full-width Organize files preset list (`orcsync-app`)**:
  - Replaced cramped `148px` wrapped tiles in `IncomingOrganizationSection` / `PresetIconCard` (`preset_widgets.dart`, `incoming_sync_form_sections.dart`) with a readable full-width vertical list matching **Settings → Organization Layouts**, displaying the leading icon, unclipped preset name, subtitle, monospace routing template, optional default folder, and Tactile v3 Armor Olive selection highlight across both `ApproveContractScreen` and `ContractDetailScreen`.
- **Streamlined Send-Once receiver setup & core enforcement (`orcsync-app`, `orcsync-core`)**:
  - Hidden **Same-Name File Updates** (`IncomingCollisionSection`) and the **Share layout preview with sender** toggle on one-time transfers across `ApproveContractScreen` and `ContractDetailScreen` while keeping **Organize files** layouts and post-factum **Reorganize** (`DestinationMigrationStatusCard`).
  - Internally enforced `share_layout_preview_with_sender = false` for one-time contracts in `orcsync-core` (`TargetApproveContract`, `UpdateContractLocalPolicy`, `reconcile_contracts_with_peer`) and skipped continuous-sync cycle overlap checks on one-time destination/policy updates (`handlers_contracts.rs`, `handlers_migration.rs`).
- **Clearer Send controls (`orcsync-app`)**:
  - Renamed the wizard mode toggle from `Continuous Sync | Send Once` to **`Send From | Send Once`** (`EN`/`RU`/`NL`) and updated the main floating action button from `New Sync` to **`Send`** with `Icons.send_outlined`.

### [0.6.0] — 2026-12-27

Security hardening & localization release for `orcsync-app` (`0.6.0+15`) and `orcsync-core` (`0.6.0`):

- **Pre-store security threat model & protocol/storage/platform hardening (`orcsync-core`, `orcsync-app`, Android — ADR-0010 Phases 1–2)**:
  - **Identity, pairing & contract immutability (D1–D2)**: Prevented trusted-peer `device_id` certificate hijacking and self-pairing (`identity.rs`, `handlers_peers.rs`), locked `contract_id` ownership against cross-peer overwrite (`contracts.rs`), gated inbound `PairV2SasHello` behind an active pairing window (`StartPairingSessionV2`), verified QR proofs before consuming tokens (10-attempt lockout), bounded pending pairing queues (16 active / 64 total, 120s TTL, 1 slot/peer), bound `PairV2PollStatus` to requester fingerprint, and capped pairing certificates (8 KiB DER) and display names (64 chars).
  - **Transport & discovery DoS resistance (D3–D4)**: Added inbound `PeerTargetServer` concurrency caps (32 total / 6 untrusted), per-IP untrusted pairing rate limits (10/60s), 10s untrusted / 60s trusted idle read & stream timeouts, 64 KiB untrusted frame cap, verified-mTLS-only promotion for UDP `42024` endpoint updates (`AgentMtlsEndpointVerifier` + `ProbeReplyRateLimiter`), and bounded discovery cache (128 peers, 300s TTL).
  - **Quotas, storage containment & parser safety (D5–D6)**: Enforced strict `[A-Za-z0-9_-]{1,128}` wire ID validation at `serde::Deserialize`, replaced unchecked/saturating chunk offset math with `checked_add`, capped `OfferManifests` (256/RPC), `RequestContractRefresh` (256 deduplicated items/RPC, serialized per contract), and active uncommitted stagings (512/contract), added Windows `GetDiskFreeSpaceExW` free-space queries + in-flight reserved staging byte accounting, blocked symlink escapes during local target publication/renames, fixed non-ASCII EXIF slicing & integer overflows in `metadata.rs`, and bounded legacy v1 invite gzip decompression (16 KiB compressed / 64 KiB decompressed).
  - **Android manifest, SAF bridge, Desktop IPC, Backup KDF & log redaction (D7–D9)**: Configured `android:allowBackup="false"`, `backup_rules.xml`, `data_extraction_rules.xml`, loopback-only `network_security_config.xml`, release keystore loading + Play Store bundle signing guard + R8 shrinking (`isMinifyEnabled`/`isShrinkResources`); bounded `SafBridgeServer` executor + 5s initial header timeout + constant-time token comparison; removed `/tmp` daemon fallback and hardened atomic `0600`/`0700` secret file writes; bounded `LoopbackManagementServer` connections/subscriptions/timeouts; enforced loopback-only IPC, PID process-name verification, and release-mode binary resolution in `DesktopIpcBackend`; upgraded backup export to mandatory `>= 8` char passphrase with `600,000`-iteration PBKDF2-HMAC-SHA256 (keeping legacy imports compatible); and expanded `redact_sensitive_tokens` to scrub SAF tokens, pairing secrets, `orcsync://` URI parameters, and all PEM private key blocks.
- **Plain-language UX copy review & EN / RU / NL localization (`orcsync-app`)**:
  - Replaced technical jargon across all Flutter screens, widgets, and error translators (`BLAKE3 Certificate Fingerprint` → `Security code`, `UDP 42024`, `mTLS Active`, `LAN Endpoint Override`, `Compact Invite`, `IANA`, `MIME`, `provenance / multi-hop loops`, `_YYYYMMDDHHMMSS`, `for this revision`, `Tactile Industrial Utility palette`, raw wire-value leaks) with concise, plain-language copy while preserving ADR-0001 D1 terminology (zero `"Archive"` copy).
  - Added full English (`en`), Russian (`ru`), and Dutch (`nl`) localization via `flutter_localizations` + `gen-l10n` (`orcsync-app/lib/l10n/app_{en,ru,nl}.arb`, 784 keys with 100% parity and proper ICU plural rules), wired `kOrcsyncLocalizationsDelegates` using `material_ui`'s `GlobalMaterialLocalizations.delegates` (required for non-English locales on Flutter 3.50+ `material_ui`), and added a persisted **Language** selector (`Auto | EN | RU | NL`) in Settings (`app_prefs.json` `app_locale`).

### [0.5.1] — 2026-12-26

UX polish release for `orcsync-app` (`0.5.1+14`) and `orcsync-core` (`0.5.1`):

- **Desktop hover feedback & clickable folder affordances (`orcsync-app`)**:
  - Fixed invisible `InkWell` hover/splash highlights inside `DevicesScreen` folder rule sub-cards (`_PeerRuleSubCard`), `OrcCard` containers without card-level `onTap` (peer accordion headers, `DeviceDetailScreen` folder rows), `CollisionPolicyPicker`, and `PresetIconCard` by always placing `Material(type: MaterialType.transparency)` above opaque card decorations.
  - Added directional hover border + tint highlights, `SystemMouseCursors.click` pointer cursors (including on `OrcButton`, `OrcSwitch`, and `OrcSegmentedControl`), and clear trailing `chevron_right` + folder icons on clickable folder cards across `DevicesScreen` and `FoldersScreen` so opening the sync rule/destination page (`ContractDetailScreen`) is immediately intuitive.

- **Option chip, segmented button & Light-theme readability fixes (`orcsync-app`)**:
  - Disabled overlapping Material 3 chip checkmarks (`ChipThemeData.showCheckmark = false` and explicit `showCheckmark: false` on avatar-bearing `ChoiceChip`s in `NewSyncWizardScreen` and `PresetEditorScreen`) so checkmarks are never rendered on top of device, folder, or preset icons.
  - Upgraded `OrcTheme.chipTheme` (using `WidgetStateColor` on `labelStyle.color` so `RawChip` never falls back to unreadable white text in Light Mode) and added `OrcTheme.segmentedButtonTheme` in `orcsync_theme.dart` to highlight selected options with Armor Olive fill, a thicker 2px olive contour, and high-contrast `oliveOn` icons and bold labels across both Light and Dark themes.
  - Improved Light Mode foreground readability by switching `ColorScheme.primary`, `textButtonTheme`, `outlinedButtonTheme`, and `OrcThemeTokens.light.amberText` to rich dark golden (`#7A4F00`) instead of low-contrast pale orange (`#F9BD4F`).

### [0.5.0] — 2026-12-25

Major architecture, protocol & feature release for `orcsync-app` (`0.5.0+13`) and `orcsync-core` (`0.5.0`):

- **One-time file sends / one-time contracts (`orcsync-core`, `orcsync-app`, Android, `spec/contracts`)**:
  - Added `PinnedFilesSourceAdapter` (`orcsync-core/src/platform/pinned_source.rs`, `adapter_kind = "pinned_files"`) supporting both Desktop local file paths and Android SAF `content://` URIs with filename sanitization, duplicate-basename disambiguation (`name (2).ext`), and automatic reload across restarts via `node_settings`.
  - Added append-only SQLite Migration v13 (`0013_one_time_contracts`: `one_time`, `one_time_file_count`, `one_time_total_bytes` on `contracts`), `ContractState::Completed` (`"completed"`), `ManagementRequest::ProposeOneTimeSend` (`propose_one_time_send`), instant scheduler wake (`ContractsUpdated` + `TriggerSyncNow`) on `AcceptContract`, and automatic `Completed` transition on both sender and receiver once all files commit (keeping one-time transfers out of `QueryReceivedDestinationSummaries` / `Folders` while preserving completed history + `destination_root` for direct **Open Folder** in the Sync Feed).
  - Regenerated ADR-0004 schemas, golden fixtures, and Dart DTOs/`OrcsyncApiClient`; added cross-platform multi-file picking (`PlatformIoService.pickFiles()` via `file_selector` `openFiles` on Desktop and `ACTION_OPEN_DOCUMENT` + `EXTRA_ALLOW_MULTIPLE` `pickSafFiles` in `MainActivity.kt` on Android).
  - Added a `Continuous Sync | Send Once` mode toggle to `NewSyncWizardScreen`, quick `Send Files` buttons on `DevicesScreen` and `DeviceDetailScreen`, streamlined 1-tap `Accept & Receive` one-time summary in `ApproveContractScreen`, `One-Time` badges & `Open Folder` support on `SyncFeedEventCard`, and excluded one-time transfers from `FoldersScreen`.
- **Android SAF loopback bridge HTTP/1.1 keep-alive pooling (`orcsync-core`, Android)**:
  - Upgraded `SafBridgeServer.kt` to loop multiple requests per TCP socket with a 30s idle `soTimeout`, strict body-consumption guards on `POST /target/write`, and `Connection: keep-alive` on all fixed-length endpoints (while keeping `/read` and `/target/read` byte streams on `Connection: close`).
  - Added a bounded idle TCP connection pool (max 8 sockets, 20s TTL, non-blocking `try_read` readiness probe, and transparent 1-shot retry on idle-closed sockets) to `LoopbackSafBridge` (`orcsync-core/src/saf_bridge.rs`), eliminating per-request socket/thread churn during SAF scans and parallel migrations.
- **SQLite `WAL + NORMAL` synchronous mode with shutdown checkpoint (`orcsync-core`, `spec/core.md`)**:
  - Switched `PersistenceStore` (`orcsync-core/src/persistence/mod.rs`) from `PRAGMA synchronous = FULL` to `PRAGMA synchronous = NORMAL` in WAL mode for dramatically faster write throughput on Android flash while preserving crash-safety and Orcsync's acknowledgement contract (received files + v3 recovery sidecars are synced before SQLite commit; sender retries are idempotent).
  - Added best-effort `PRAGMA wal_checkpoint(PASSIVE)` (`PersistenceStore::checkpoint_wal_passive`) on clean `orcsync-daemon` and Android FFI shutdown.
- **Protocol v2 simplified contracts & 2-step handshake (`orcsync-core`, `orcsync-app`, `spec/contracts` — ADR-0009)**:
  - Replaced the 9-state bilateral contract negotiation engine (`ContractDocument`, `MappingId`, contract revisions, `ReceivingCapabilityManifest`, `TargetMappingTerms`, RFC 8785 JCS canonical hashing, `NeedsConfirmation`/`TargetApproved`/`SuspendedCapabilityLoss`/`Expired` states) with flat 1:1 Protocol v2 contracts (`ContractProposal` / `ContractRecord`) and a 5-state lifecycle (`Proposed`, `Active`, `Paused`, `Rejected`, `Revoked`) with lazy expiry via `expires_at`.
  - Replaced the 3-step handshake and capability RPCs with a 2-step 1-RT handshake (`ProposeContract` → `AcceptContract`), lightweight `Ping`/`Pong` peer reachability (`ManagementRequest::PingPeer`), and single-pass `ReconcileContracts` (handling offline-target proposal re-delivery, offline-source auto-activation, and opt-in `shared_layout_preview` propagation).
  - Moved receiver-side `max_accepted_file_bytes` into private `contract_local_policies` enforced per-file via `ManifestAdmissionOutcome::Rejected` without bilateral renegotiation or batch aborts.
  - Added append-only SQLite Migration v12 (`0012_protocol_v2_flat_contracts`: `contracts`, `contract_bindings`, `contract_local_policies`, `contract_tombstones_v2`) preserving existing v1–v11 data with zero loss, regenerated ADR-0004 Dart DTOs & `OrcsyncApiClient`, and removed legacy confirmation UI flows from `orcsync-app` (~4,100 net lines removed across core + app).
- **Zero-behavior-change core & Flutter maintainability refactorings (`orcsync-core`, `orcsync-app`)**:
  - Decomposed the remaining Rust complexity hotspots into focused submodules: `orcsync-core/src/routing/` (`mod.rs`, `template.rs`, `naming.rs`, `tests.rs`), `orcsync-core/src/archive/` (`mod.rs`, `types.rs`, `collision.rs`, `admission.rs`, `publish.rs`, `recovery.rs`), and `orcsync-core/src/transfer/server/` (`mod.rs`, `pairing.rs`, `control_plane.rs`, `ingestion.rs`).
  - Dropped 21 pure 1-to-1 Dart DTO wrapper classes from `orcsync-app/lib/models/orcsync_models.dart` (1,456 → 585 lines) in favor of using generated `*Dto` wire types directly with UI helper extensions in `orcsync-app/lib/models/dto_extensions.dart`.
  - Split `orcsync-app/lib/state/app_controller.dart` (3,835 → 1,706 lines) into a reactive composition root backed by 6 domain state modules (`peer_reachability_store.dart`, `direct_link_controller.dart`, `sync_feed_controller.dart`, `peer_actions_controller.dart`, `contract_actions_controller.dart`, `catalog_settings_controller.dart`).
  - Pruned unused `cupertino_icons` dependency from `orcsync-app/pubspec.yaml`.
- **Core-owned autonomous sync scheduler, typed push event stream & OS filesystem watchers (`orcsync-core`, `orcsync-app`, Android — ADR-0008 Phases 1–5)**:
  - Added typed `EventHub` (512 broadcast / 256 replay ring) and 13-variant `CoreEventPayload` (`TransferProgress`, `ContractSyncStateChanged`, `PeerReachabilityChanged`, `MigrationProgress`, `SyncFeedUpdated`, `PowerRequirementChanged`, `SchedulerStateChanged`, `ResyncRequired`, etc.) exported through ADR-0004 schemars/Dart codegen.
  - Added persistent framed `SubscribeEvents` streaming on Desktop `LoopbackManagementServer` (`DesktopIpcBackend`) and dedicated long-polling `orcsync_core_poll_events` FFI transport (`AndroidCoreBackend`).
  - Moved autonomous sync scheduling, batched execution (`SyncRunner` with zero-work short-circuit and RAII `HighPowerGuard`), and verified-mTLS peer reachability + exponential backoff (`45s`–`600s`) into `orcsync-core/src/scheduler/` so `orcsync-daemon` syncs headlessly even when the GUI is closed.
  - Added desktop OS filesystem watchers (`notify = "=8.2.0"`, gated off Android) in `orcsync-core/src/watcher.rs` and targeted dirty-path scanning (`ObservationEngine::run_targeted_scan_and_capture`) with `FromActivation` baseline safety, `.orcsync_internal` filtering, and transient Windows file-lock retries.
  - Added Android debounced `ContentObserver` source hints (`SourceChangeObserver.kt`, `com.orcsync.app/source_hints`, `ManagementRequest::NotifySourceHint`) and migrated `AppController` & `SyncLifecycleCoordinator` to a timer-free reactive architecture driven by `backend.events` and `api.triggerSyncNow`.

### [0.4.4] — 2026-12-19

UX clarity & LAN discovery release for `orcsync-app` (`0.4.4+12`) and `orcsync-core` (`0.4.4`):
- **Directional mini-Folders layout under each device (`orcsync-app`)**:
  - Updated `DevicesScreen` (`orcsync-app/lib/screens/devices_screen.dart`) to group incoming (`Receiving`) rules first and outgoing (`Sending`) rules second inside each expanded device accordion, using `SpatialAlignBox` (incoming left-aligned amber, outgoing right-aligned olive) with explicit `Receiving` / `Sending` pills, full-width folder titles, action/toggle controls underneath, and `received` / `sent` status copy.
- **Multi-interface & wired Ethernet LAN discovery (`orcsync-core`, `orcsync-app`, Android)**:
  - Added `LocalIpv4Interface`, `compute_directed_broadcast()`, and `enumerate_local_ipv4_interfaces()` (`orcsync-core/src/platform/discovery.rs`, using POSIX `libc::getifaddrs` on Unix with routing-probe fallback including `172.16.0.1:80`).
  - Updated `orcsync-core/src/discovery.rs` so `bind_discovery_udp_socket()` joins multicast `239.255.42.24` on every active non-loopback non-point-to-point IPv4 interface (TTL 1), `build_probe_targets_for_interfaces()` adds real per-interface directed broadcasts, and `send_probe_on_all_interfaces()` sends multicast probes over each interface via `socket2::SockRef::set_multicast_if_v4`.
  - Updated Android `MainActivity.kt` to register separate `NetworkCallback` requests for `TRANSPORT_WIFI` and `TRANSPORT_ETHERNET` and track `activeLanNetworks` so Ethernet-connected devices trigger discovery and switching transports does not emit spurious `wifi_lost` events.
  - Updated discovery copy in `DevicesScreen` from Wi-Fi-only wording to local-network wording (`Find on Network`, `Find Devices on Network`, `NEARBY ON NETWORK (NOT PAIRED)`).
- **Renamed `Sync` tab to `Feed` (`orcsync-app`)**:
  - Renamed the center tab label from `Sync` to `Feed` in `HomeShell` (`NavigationRail` and `NavigationBar`) with `Icons.dynamic_feed` / `Icons.dynamic_feed_outlined`, and updated corresponding references in `DirectLinkScreen` and `SyncScreen`.

### [0.4.3] — 2026-12-06

Feature & UX release for `orcsync-app` (`0.4.3+11`) and `orcsync-core` (`0.4.3`):
- **Database backup export & restore (`orcsync-core`, `orcsync-app`, Android)**:
  - Added `ManagementRequest::ExportDatabaseBackup` and `ManagementRequest::ImportDatabaseBackup` (`src/persistence/backup.rs`, `src/management/handlers_backup.rs`) with optional sync history (`include_history`) and optional PBKDF2-HMAC-SHA256 + AES-256-GCM passphrase encryption, preserving device identity + mTLS keypair, trusted devices, sync contracts/policies/aliases/baselines, presets, and file-type mappings, and hot-reloading `PeerTargetServer` (`shared_identity`), adapters, and settings in-process without requiring a restart.
  - Wired **Backup & Restore** (`Export Database Backup` / `Import Database Backup`) into `SettingsScreen`, `AppController`, `PlatformIoService`, and Android `MainActivity.kt` (`ACTION_CREATE_DOCUMENT` / `ACTION_OPEN_DOCUMENT`) so Android and Desktop users can migrate or restore after uninstalling.
- **Automatic sync cleanup on device removal (`orcsync-core`, `orcsync-app`)**:
  - Updated `ManagementRequest::DeleteTrustedPeer` (`src/management/handlers_peers.rs`) to automatically delete all incoming and sending sync contracts associated with the removed device (recording tombstones, cleaning up staging files/duplicate collections, and resolving open feed items while preserving saved files on disk), and updated the removal confirmation pop-ups in `DeviceDetailScreen` and `DevicesScreen` to warn clearly about deleting the device and all incoming/sending syncs.
- **Unified incoming share review & sync settings form (`orcsync-app`)**:
  - Fixed incoming `proposed` share requests opened from `DevicesScreen`, `DeviceDetailScreen`, `FoldersScreen`, or `SyncScreen` opening `ContractDetailScreen` instead of `ApproveContractScreen` (and made `ContractDetailScreen` itself delegate incoming proposals to `ApproveContractScreen`).
  - Removed the compact incoming sync settings form in `ContractDetailScreen` and merged both screens via shared form sections (`widgets/incoming_sync_form_sections.dart`) so viewing or editing an existing incoming sync uses the same visual suggested-layouts (`PresetIconCard`) picker, destination dropdown, live `Example saved file` preview, full `CollisionPolicyPicker`, and explicit `Save Changes` bar alongside pause/resume, migration/refresh status, stop/delete, and technical details.
- **Android APK size reduction (`scripts/build-android-core.sh`)**:
  - Added `--target-platform android-arm64` to `flutter build apk --release` so release APKs no longer bundle unused `x86_64` and `armeabi-v7a` Flutter native libraries (~34 MB vs ~67 MB).

### [0.4.2] — 2026-12-06

Feature & UX release for `orcsync-app` (`0.4.2+10`) and `orcsync-core` (`0.4.2`):
- **Sync aliases, New Sync cleanup, OS-native path separators & default save folders (`orcsync-core`, `orcsync-app`, Android)**:
  - Added device-local custom sync aliases (`Migration v11: contract_aliases`, `ManagementRequest::SetContractAlias`, `ContractModel.localAlias`, and edit alias dialog in `ContractDetailScreen`).
  - Fixed `NewSyncWizardScreen` keeping a stale pre-filled sync name when picking/switching folders, removed the `"Reuse settings from a previous sync"` section, and removed numbered step prefixes (`"1. "`, `"2. "`, ...).
  - Replaced hardcoded `/` path joining/formatting for local filesystem paths with OS-aware helpers (`joinLocalFolder`, `formatLocalPathForOs`, `osPathSeparatorFor`) across `ApproveContractScreen`, `DesktopIpcBackend`, `AppController`, `PlatformIoService`, and `formatReadableFolderPath` so Windows paths display and join cleanly with `\`.
  - Changed default desktop save folder in `orcsync-daemon` from `<data_dir>/archive` to `<user-home>/ORCSync` (with `--archive-dir` / `ORCSYNC_ARCHIVE_DIR` override for isolated test/dev instances).
  - Updated Android SAF folder picking (`MainActivity.kt`) to target `Download/ORCSync` as initial folder, added a startup permission prompt in `HomeShell` when Android's default save folder is not yet configured, and removed the redundant `"Default save folder"` shortcut pill from `FoldersScreen`.
- **Windows system tray, single-instance focus & clean daemon shutdown (`orcsync-core`, `orcsync-app/windows/runner/`, `DesktopIpcBackend`, `SettingsScreen`)**:
  - Added `ManagementRequest::ShutdownDaemon` (`shutdown_daemon`) so `orcsync-daemon` cancels active transfers, flushes logs, removes `daemon_info.json`, and exits cleanly; wired into `DesktopIpcBackend::shutdownDaemon()` and `AppController::quitDesktopApplication()`.
  - Added a native Win32 system tray icon (`Shell_NotifyIconW`) in `FlutterWindow`: closing the window hides ORCSync to the tray while background sync continues, clicking/double-clicking the tray icon (or launching `orcsync_app.exe` again via single-instance mutex) restores the window, and `"Quit ORCSync (Stop Background Sync)"` (tray menu & Settings) stops both `orcsync-daemon.exe` and `orcsync_app.exe` cleanly for easy upgrades.

### [0.4.1] — 2026-12-05

Bugfix release for `orcsync-app` (`0.4.1+9`) and `orcsync-core` (`0.4.1`):
- **Fix Windows receiver `PermissionDenied` on file staging verification (`orcsync-core`)**:
  - Updated `LocalFilesystemTargetAdapter::verify_staging` (and `AndroidSafTargetAdapter::verify_staging` for parity) to open staging files with `OpenOptions::new().read(true).write(durable)` instead of read-only `File::open` before calling `sync_all()`. On Windows, `FlushFileBuffers` requires `GENERIC_WRITE`, so opening read-only caused every incoming transfer to a Windows receiver to fail with `ERROR_ACCESS_DENIED` (`MissingPermission`).
  - Added Windows file-identity extraction via `GetFileInformationByHandle` (`vol:<serial>:idx:<file_index>`) in `LocalFilesystemSourceAdapter` so `RenameHandlingPolicy::RenameExisting` detects in-place file renames on Windows without re-transferring bytes, and silenced the unused `PathBuf` import warning on Windows in `src/migration/mod.rs`.
  - Added cross-platform regression test `test_local_target_durable_verify_staging_and_publish_cross_platform` and enabled running Rust core tests (`spec_compliance_tests` + `adr0006_core_features_tests` + unit tests) directly on `windows-latest` in `.github/workflows/release-packages.yml`.
- **Distinguish remote receiver errors from local folder permissions (`orcsync-core`, `orcsync-app`)**:
  - Annotated remote peer `MissingPermission`, `UnavailableSource`, and `InternalFailure` errors returned during mTLS ingestion with a `"Remote peer: "` prefix in `TransferEngine`, and added receiver-side `tracing::warn!` logging in `PeerTargetServer` when `OfferManifests`, `StreamDelivery`, or finalization fails.
  - Updated `ErrorTranslator` (`orcsync_errors.dart`) and `syncNow` error handlers (`DevicesScreen`, `FoldersScreen`) to show *"Destination permission denied — ORCSync on `<peer>` could not write to its destination folder..."* instead of blaming the local Android folder when the error came from the remote receiver.

### [0.4.0] — 2026-12-05

- **Stop Windows/LAN peer "blinking" & add firewall diagnostics (`orcsync-app`, `orcsync-core`, `scripts/package-windows.ps1`)**:
  - Stopped `discoverLanPeers` and `_syncReachabilityMetadataFromLocalState` in `AppController` from promoting trusted peers to `onlineWifi` (green) solely from UDP 42024 beacons (including 5-minute cached beacons); UDP beacons now update endpoint hints (`_recordPeerUdpHint`) and trigger at most one foreground mTLS verification probe per fresh beacon so firewalled peers stay cleanly `Offline` without blinking Green -> Offline on refresh.
  - Added `udpHeardRecently` / `lastUdpEndpoint` diagnostics on `PeerReachabilityInfo` and an inline firewall hint banner on `DeviceDetailScreen` (plus a runtime log warning) when UDP 42024 hears a peer whose TCP/mTLS port cannot be reached.
  - Reordered `detect_primary_lan_ipv4()` in `orcsync-core/src/platform/discovery.rs` to probe default-route `1.1.1.1:80` before private-subnet probes (`192.168.0.1:80`, `10.255.255.255:1`) so virtual/VPN `10.x` adapters on Windows do not shadow the LAN interface, and documented Windows Defender Firewall ports (`49210`/TCP, `42024`/UDP for `orcsync-daemon.exe`) in `scripts/package-windows.ps1`.
- **Post-Mutation Navigation & Partial-Success UI Policy + App-wide Audit (`spec/app.md`, `orcsync-app`)**:
  - Formalized the UI policy in `spec/app.md` and `.github/instructions/flutter-app.instructions.md`: whenever a form or action persists a local change and a secondary/remote step fails (e.g., peer unreachable), the UI refreshes local state, exits the form so the user sees the persisted result immediately, and displays an honest partial-outcome message.
  - Updated `AppController.proposeSync` (`ProposeSyncResult`) and `NewSyncWizardScreen._submit()` to exit the wizard and refresh the list whenever `proposeContract` succeeded even if `submitProposalToPeer` failed (preventing duplicate unapproved syncs on retry), added `"Resend Invite"` (`resendProposal`) to `ContractDetailScreen`, and made `syncPeerControlPlane` auto-deliver locally-saved `proposed` contracts once the peer comes online (`not_found` on `fetchPeerContractRevision`).
  - Applied the same policy and missing `try/catch` fixes across `ApproveContractScreen` (commit approval before optional default-folder persistence), `AppController.confirmAndActivateSync` (`ConfirmSyncResult` in `SyncScreen` & `ContractDetailScreen`), `ContractDetailScreen` (`pauseContract`, `resumeContract`, `updateContractLocalPolicy`), `DeviceDetailScreen` (alias reorganization feedback), `PairDeviceScreen` (`_confirmOutboundSas` & `_beginPollingOutbound`), and `DirectLinkScreen` (`_beginPollingUnpairedJoin`).
- **Windows & macOS portable desktop builds (`orcsync-app`, `orcsync-core`, `scripts/`, `.github/workflows/release-packages.yml`)**:
  - Generated Flutter desktop runners in `orcsync-app/windows/` and `orcsync-app/macos/` with `ORCSync` branding, multi-resolution icons, non-sandboxed macOS entitlements (for launching `orcsync-daemon`, LAN discovery, and user-chosen sync folders), and `NSLocalNetworkUsageDescription`.
  - Updated `DesktopIpcBackend` (`resolveDaemonBinaryForPlatform`, `resolveDataDirForPlatform`, `_terminatePidAndWait`) and `PlatformIoService` (`exportTextFile` fallback) for `.exe` daemon resolution, Windows `%LOCALAPPDATA%\orcsync`, and macOS `~/Library/Application Support/orcsync`.
  - Added Windows cross-device/unsupported-hardlink fallback in `orcsync-core/src/platform/local_target.rs`.
  - Added `scripts/package-windows.ps1` (bundling MSVC CRT runtime DLLs for dependency-free portable execution on Windows 10/11 x64), `scripts/package-macos.sh` (universal `arm64` + `x86_64` `ORCSync.app` with embedded `orcsync-daemon` and ad-hoc deep codesign, using POSIX `[[:space:]]` parsing compatible with BSD `sed`), `Makefile` targets (`windows-package`, `macos-package`), and `build-windows` / `build-macos` jobs in `.github/workflows/release-packages.yml`.

### [0.3.4] — 2026-12-05

UX and defaults release for `orcsync-app` (`0.3.4+7`) and `orcsync-core` (`0.3.4`):
- **Sensible storage-preserving defaults (`orcsync-core`, `orcsync-app`)**:
  - Default receiver organization changed from `Type & Date` (`{category}/{yyyy}-{mm}/{filename}`) to **`Keep Folders`** (`{rel_dir}/{filename}` via `RoutingRule::default()` and `ApproveContractScreen`).
  - Default receiver `CollisionPolicy` changed from `add_timestamp` to **`replace`** (`Replace existing file`) so modified files overwrite the previous synced copy in place instead of accumulating timestamped duplicates (preserving the safety guard for untracked or locally modified files).
  - Added **`RenameHandlingPolicy::RenameExisting`** (`rename_existing`, `"Rename"`, new default) with end-to-end receiver rename propagation (`DeliveryManifestOffer.rename_from_delivery_id`) and fixed `LocalFilesystemTargetAdapter::rename_published_noreplace` to unlink the old hardlink so renamed files move cleanly on the receiver without transferring bytes or leaving duplicate files behind.
  - Receiver `ApproveContractScreen` now initializes `maxAcceptedFileBytes` from the **sender's proposed `maxFileBytes`** (preserving it across starter presets unless customized by the user).
- **Mobile bottom clearance & New Sync form clarity (`orcsync-app`)**:
  - Added system-inset-aware bottom scroll spacing (`scrollBottomPadding`) across scrollable screens (`DeviceDetailScreen`, `ContractDetailScreen`, `DevicesScreen`, `SyncScreen`, `FoldersScreen`, `SettingsScreen`, `NewSyncWizardScreen`, `PairDeviceScreen`, `DirectLinkScreen`, `PresetsManagementScreen`, `FileTypesScreen`, `LogsScreen`) so bottom cards and actions remain readable above Android/Samsung navigation panels.
  - Visually separated previous-sync examples in `NewSyncWizardScreen` with a recessed contrasting background container, added a confirmation dialog before switching examples whenever form inputs are even partially filled, and separated form elements (device, folder, sync name, file filter, starting point, structure choice, collision policy, more options) into distinct tactile cards across `NewSyncWizardScreen` and `ApproveContractScreen`.

### [0.3.3] — 2026-12-03

Bugfix release for `orcsync-app` (`0.3.3+6`) and `orcsync-core` (`0.3.3`):
- **Android SAF missing-file HTTP 404 (`SafBridgeServer.kt`)**: Added `isMissingDocumentException` unwrapping `IllegalStateException` / `IllegalArgumentException` causes from Android `ExternalStorageProvider` (`Missing file for ...` / `FileNotFoundException`) in `handleRead` and `handleStat` so vanished source documents return `404 Not Found` instead of `HTTP 500`.
- **Non-blocking retirement of vanished/superseded un-spooled deliveries (`orcsync-core`)**: Added `DeliveryState::SkippedMissing` (excluded from `failed_terminal_count` and `pending_count`), opened `open_version_read_stream` *before* writing `PeerRequest::StreamDelivery` in `run_remote_mtls_ingestion` so missing un-spooled files never desynchronize the mTLS stream or block later files in the batch, silently superseded older un-spooled `Pending` deliveries when an in-place edit captures a newer version, and skipped planning un-spooled versions whose indexed file already disappeared (only retiring when the source root itself is `Available`).
- **Coalesced `source_files_missing` Sync Feed warning + `Acknowledge` (`orcsync-core`, `SyncFeedEventCard`)**: When un-spooled pending files vanish before syncing, records/coalesces an open `Warning` Sync Feed card (`"{N} files missing from {folder}"` with sample filenames) and an **Acknowledge** button (`DismissFeedEvent`) instead of a looping `Send Error` (`transfer_error`) or permanent failed-delivery count.

### [0.3.2] — 2026-12-02

Bugfix release for `orcsync-app` (`0.3.2+5`) and `orcsync-core` (`0.3.2`):
- **Offline sync error suppression (`AppController`)**: Background auto-sync (`_runBackgroundAutoSyncTick`) and `syncAllActive` now skip outgoing sync rules whose target device is reported `offline` (and startup / Wi-Fi reconnect await `syncPeerControlPlane` before running auto-sync), stopping repeated `transfer_error` cards from flooding the Sync Feed.
- **Instant toggle & stable ordering on Devices (`AppController`, `persistence/contracts.rs`)**: `list_all_contract_revisions` now orders by initial approval/creation timestamps instead of `updated_at`, so pausing/resuming a sync rule no longer pops it to the top; `pauseContract` and `resumeContract` update UI state optimistically on tap with zero visible lag and process backend updates + silent refresh in the background with safe per-contract serialization and error rollback.
- **Sync Feed timestamp alignment, folder name & Telegram-style floating date pill (`SyncFeedEventCard`, `LiveTransferFeedCard`, `SyncScreen`, `transfer/server.rs`, `handlers_transfers.rs`)**: Replaced `Flexible(OrcPill) + Spacer` with `Expanded(Align(left, OrcPill))` so right-side timestamps sit flush with card padding; included the local folder name on `transfer_batch_received` and `transfer_batch_sent` feed events and cards; and added a scroll-aware floating date pill in `SyncScreen` that surfaces the current day while scrolling and remains visible when viewing events older than today.
- **Deduplicated Folders tab & active-only folder list (`FoldersScreen`, `NewSyncWizardScreen`, `AppController`)**: Grouped Receiving and Sending sync rules by normalized folder location so shared folders never duplicate per device, keeping folder action buttons in fixed positions and rendering all participating devices in a collapsible list underneath; retired the `"Ready to Share"` section and `"Add Folder"` button from `FoldersScreen`, and filtered `NewSyncWizardScreen`'s folder chips to active source folders (`activeSourceCollections`).

- **Android Screenshots folder opening (`MainActivity.kt`)**: Bypassed `DocumentsUIGoogle`'s `launchToScreenshots` shortcut trap (which intercepted `.../document/primary%3APictures%2FScreenshots`, received `null` from `LoadShortcutTask`, and fell back to Downloads) by using a `/tree/.../document/...` URI in `openSafFolderUriDetailed` and `openLocalFolderPathDetailed` so `Pictures/Screenshots` opens directly.
- **Light Theme pastel green & lighter button polish (`orcsync_theme.dart`, `tactile_widgets.dart`, `orcsync-tactile-v3.html`)**: Adjusted `OrcThemeTokens.light` backgrounds/cards from near-white to soft pastel sage green (`#E0ECD9`–`#EEF6E8`) and lightened orange (amber) and green (olive, with `oliveOn` dark forest ink) buttons for balanced Light-mode contrast.

### [0.3.1] — 2026-12-01

UX polish release for `orcsync-app` (`0.3.1+4`) and `orcsync-core` (`0.3.1`): eliminated frequent per-device `"Checking…"` status flicker by keeping peers on their last known reachability state during background/tab-switch probes while surfacing active sync/refresh/probing subtly via the top-right AppBar loader spinner; decluttered `DevicesScreen` peer subtitles by removing IP addresses and free-storage text (retained on full-page `DeviceDetailScreen`); removed redundant top direction legends and `←`/`→` arrows across **Sync**, **Folders**, and **Devices**; and made card header pills compact while moving Receiving organization layout into the recessed path well subtitle on **Folders**.

### [0.3.0] — 2026-12-01

Major UX, reliability, and P2P connectivity release of `orcsync-app` (`0.3.0+3`) and `orcsync-core` (`0.3.0`), shipping ADR-0004 (typed Rust ↔ Dart contract codegen & verification), ADR-0005 (Android-to-Android Wi-Fi Direct "Direct Link" & always-visible live peer reachability), ADR-0006 (receiver-side file collision policies with `_YYYYMMDDHHMMSS` suffixes, permanent missing-file acknowledgement, custom peer aliases, two-layer sync-cycle prevention, and persistent cursor-paginated Sync Feed), and ADR-0007 (Tactile v3 Industrial Utility dark/light design system, 3-tab spatial IA `Devices | Sync | Folders`, chat-aligned lazy Sync Feed, collapsible Devices + full-page `DeviceDetailScreen`, directional `FoldersScreen`, and Diagnostic Logs relocated into Settings).

### [0.2.0] — 2026-11-30

Production Android shared-storage release of `orcsync-app` (`0.2.0+2`) and `orcsync-core` (`0.2.0`), adding strict Android SAF-only receiver storage (eliminating app-private storage bloat), $O(1)$ startup crash recovery and Android `ExternalStorageProvider` lookups, a 6-worker parallel batched SAF migration pipeline with direct POSIX→SAF streaming and `doc_uri` read-back BLAKE3 verification, foreground service keepalive during migrations, the Brutalist War-Shield application icon across Android and Linux, and unified **ORCSync** user-facing app/UI branding.

### [0.1.0] — 2026-11-30

First versioned baseline release of `orcsync-app` (`0.1.0`) and `orcsync-core` (`0.1.0`), incorporating ADR-0001 (Design Evolution v2), ADR-0002 (Post-Sync Destination Migration & Sender Refresh), `FromActivation` activation baseline fix, and ADR-0003 (Android SAF Receiver Storage, Folder Opening & Configurable Default Destination Folder).

---

## Project History

### 2026-12-01 — Tactile v3 Design System, 3-Tab Spatial IA & Full-Page Device Management (ADR-0007, Phases 1–6)

- **Tactile v3 Design System & Primitives (`orcsync-app`)**: Implemented `OrcThemeTokens` (`lib/theme/orcsync_theme.dart`) for Dark *(default)* and Light themes (Armor Olive outgoing accents, Forged Amber incoming/primary accents, recessed monospace wells, status LEDs) with persisted `ThemeMode` preference in `app_prefs.json`, and composable primitives in `lib/widgets/tactile/tactile_widgets.dart` (`OrcCard`, `OrcWell`, `OrcButton`, `OrcIconButton`, `OrcStatusLed`, `OrcPill`, `OrcSegmentedControl`, `OrcSwitch`, `OrcProgressBar`, `OrcDirectionLegend`, `OrcDayDivider`).
- **3-Tab Spatial IA & Settings Hub (`home_shell.dart`, `settings_screen.dart`, `logs_screen.dart`)**: Replaced the 4-tab layout with **Devices (Left) — Sync (Center, default) — Folders (Right)** with contextual FABs (`+ Pair Device` / `+ New Sync`), cross-tab device jump navigation, preserved Android Direct Link active banner, and relocated **Diagnostic Logs** (`LogsScreen`) and **This Device** details + Dark/Light/System theme picker into `SettingsScreen`.
- **Collapsible Devices & Full-Page `DeviceDetailScreen` (`devices_screen.dart`, `device_detail_screen.dart`)**: Upgraded `DevicesScreen` to collapsible tactile peer accordions with live status LEDs and directional inline rule sub-rows (`Open Folder`, `Sync Now`, pause/resume `OrcSwitch`); replaced `PeerDetailSheet` with full-page `DeviceDetailScreen` supporting ADR-0006 custom peer alias editing (`SetPeerAlias` + ADR-0002 reorganization prompt when `{peer_name}` contracts are affected), fingerprint inspection, LAN endpoint override, Android Direct Link controls, synced folders list, and trust revocation/removal.
- **Chat-Aligned Lazy Sync Feed (`sync_screen.dart`, `widgets/sync_feed_cards.dart`, `app_controller.dart`)**: Removed the top local-device/Sync-All strip and wired `SyncScreen` to ADR-0006 cursor-paginated `QuerySyncFeed` / `DismissFeedEvent`, with direction legend, `Needs Attention` filter toggle, pinned live active transfers & migrations, day dividers, all feed card archetypes (incoming proposals, counter-proposals, transfer errors, missing files, completed batches, system milestones), infinite/manual pagination, and empty state.
- **Directional `FoldersScreen` & ADR-0006 Secondary Controls (`folders_screen.dart`, `collision_policy_picker.dart`, `cycle_overlap_banner.dart`)**: Replaced `FilesScreen` with directional `FoldersScreen` (`All / Receiving / Sending` segmented filter, Default Save Root pill, left-aligned Receiving & right-aligned Sending cards, collapsible `Ready to Share` footer); integrated `CollisionPolicyPicker` (with live filename preview) into `ApproveContractScreen` and `ContractDetailScreen`, and inline `CycleOverlapBanner` (blocking same-peer loops, informing cross-peer relays) into `NewSyncWizardScreen` and `ApproveContractScreen`.
- **Spec & Test Modernization**: Updated `spec/app.md`, `AGENTS.md`, `docs/agent/architecture.md`, and ADR-0007 status; migrated existing widget tests to the 3-tab spatial IA / `DeviceDetailScreen` / `FoldersScreen` and added `test/tactile_v3_spatial_ia_test.dart`; verified with full `make check`.

### 2026-12-01 — Version Collision Policies, Missing-File Acknowledgement, Peer Aliases, Cycle Safety & Persistent Sync Feed (ADR-0006, Phases 1–4)

- **Migration v10, Peer Aliases & Missing-File Acknowledgement (`orcsync-core`)**: Added append-only SQLite Migration v10 (`0010_collision_aliases_provenance_and_feed`), nullable `trusted_peers.local_alias` (preserved across discovery/pairing upserts) + `SetPeerAlias` wired into `{peer_name}` routing and `contract_storage_policy_history.effective_peer_name` for on-demand ADR-0002 reorganization, and `AcknowledgeMissingEntries` permanently clearing stuck `Missing Files` warnings without deleting `delivery_id` dedup records.
- **Receiver-Local Collision Policies (`orcsync-core`, `SafBridgeServer.kt`)**: Added `CollisionPolicy` (`add_timestamp` *(default)*, `rename_and_replace`, `replace`) on `contract_local_routing_policies`, replacing opaque `__<digest8>` suffixes with chronologically sortable `_YYYYMMDDHHMMSS` suffixes; enforced a verified same-contract ownership + on-disk BLAKE3 digest guard so untracked, cross-contract, or locally-edited user files are never overwritten or renamed (automatically falling back to `add_timestamp`); extended POSIX `LocalFilesystemTargetAdapter`, `AndroidSafTargetAdapter`, `saf_bridge.rs`, and Android `SafBridgeServer.kt` (`/target/write?replace=1`) for crash-safe replace/rename.
- **Two-Layer Sync-Cycle Prevention (`orcsync-core`)**: Implemented POSIX canonical + Android SAF `roots_overlap` hard-blocking same-peer overlapping syncs on `ProposeContract`, `TargetApproveContract`, `UpdateContractTargetRoot`, and `UpdateContractLocalPolicy` (while explicitly allowing cross-peer fan-out/relay `A → B → C` and returning non-blocking `overlapping_outbound_contract_ids` on `DefaultDestinationRoot`), plus a backward-compatible `provenance_hops` runtime loop-breaker in `transfer/planner.rs` and `archive.rs` that suppresses echoes across hidden aliases and `A → B → C → A` multi-hop cycles without blocking intentional copies from separate folders.
- **Persistent Sync Feed, Missing-File Dismiss UI & ADR-0004 Codegen (`orcsync-core`, `orcsync-app`)**: Added `sync_feed_events` (`persistence/feed.rs`, `management/handlers_feed.rs`) with batch-coalesced `transfer_batch_sent` / `transfer_batch_received`, in-place open error/proposal coalescing, bounded retention (never pruning `open` items), cursor-paginated `QuerySyncFeed`, and `DismissFeedEvent` (atomically delegating `missing_files_detected` dismissal to `AcknowledgeMissingEntries`); wired **Dismiss** / **Acknowledge & Dismiss** actions into `AppController`, `MigrationAttentionBanner`, and `DestinationMigrationStatusCard`; fixed `tool/gen_contracts.dart` enum default codegen and regenerated Dart wire DTOs + `OrcsyncApiClient`.
- **Verification**: `make check` green (`flutter analyze` 0 issues, `check-contracts` 0 drift + 100% round-trip pass, **75/75** Rust tests including 5 new `tests/adr0006_core_features_tests.rs` + **70/70** Flutter tests) and `make daemon` release build clean.

### 2026-12-01 — Android-to-Android Wi-Fi Direct ("Direct Link") & Always-Visible Live Peer Reachability Status (ADR-0005, Phases 1–4)

- **Rust Core Ephemeral Endpoints, Direct Credentials & Unicast Discovery (`orcsync-core`)**: Added in-memory `ephemeral_peer_endpoints` on `OrcsyncAgent` and `PeerTargetServer` checked before SQLite `trusted_peers.endpoint_addr` (zero SQLite migration, zero desktop impact); guarded `192.168.49.0/24` pairing/discovery/reconciliation updates so Direct Link sessions never clobber persisted home-Wi-Fi addresses; added `CredentialStore`-backed local (`DIRECT-OR-<8hex>` + 20-char CSPRNG passphrase) and per-peer Direct Link credentials (auto-deleted on peer revoke/delete); added unicast `AnnounceDirectPresence` UDP `42024` discovery beacons; updated ADR-0004 contract codegen (82 requests / 63 responses) and added `tests/direct_link_tests.rs` (4 integration tests).
- **Always-Visible Live Peer Reachability Status (`orcsync-app`, all platforms)**: Added `PeerReachabilityState` / `PeerReachabilityInfo` and foreground-only reachability tracking in `AppController` (updated passively from `syncPeerControlPlane`, UDP `42024` beacons, mTLS transfers, and Direct Link state, firing zero probes while backgrounded). Retired static `"Trusted"` pills and the manual *"Test Connection"* button in favor of live `Direct Link` / `Online` / `Offline` / `Revoked` badges across `DevicesScreen`, `PeerDetailSheet` (live **Connection Status** card with transport & free space), and `SyncScreen`, verified by `test/peer_reachability_ui_test.dart`.
- **Android Native `WifiDirectManager.kt`, Permissions & Dart Bridge (`orcsync-app/android`, `lib/`)**: Added `CHANGE_WIFI_STATE`, `NEARBY_WIFI_DEVICES` (`neverForLocation`), and `ACCESS_FINE_LOCATION` (`maxSdkVersion=32`) to `AndroidManifest.xml`; implemented `WifiDirectManager.kt` (`createGroup(config)` + OS fallback, `connect(config)` with 8s timeout → automatic `WifiNetworkSpecifier` + `bindProcessToNetwork` fallback, clean teardown); wired `com.orcsync.app/wifi_direct` + `wifi_direct_events` and `wifi_lost` suppression in `MainActivity.kt`; added `orcsync://direct?v=1` codec to `PairingInviteCodec` and `WifiDirectService`, verified by `test/direct_link_codec_and_service_test.dart` and `:app:compileReleaseKotlin`.
- **Android Direct Link UI, 1-Tap Reconnect, Banner & Idle Auto-Teardown (`orcsync-app`)**: Added Android-only `DirectLinkScreen` (Host Direct Link QR + in-place Pairing v2 approval, 1-tap **Connect Direct** reconnect for paired peers, QR join), unified `orcsync://direct?v=1` QR decoding in `PairDeviceScreen`, persistent `HomeShell` active Direct Link banner with 1-tap **End** cleanup, 10-minute idle auto-teardown, Android foreground-service notification text (*"Direct Link active"*), and Settings **Reset Direct Link Credentials** (zero Direct Link UI on non-Android desktop), verified by `test/direct_link_ui_test.dart`.
- **Verification**: `make check` green (`flutter analyze` 0 issues, `check-contracts` 0 drift + 100% round-trip pass, **67/67** Rust tests + **69/69** Flutter tests), `:app:compileReleaseKotlin` clean, and `make android-apk` built `liborcsync_core.so` (`arm64-v8a`) + `app-release.apk` cleanly.
- **Post-testing UX & Protocol Improvements**:
  - Added bidirectional Direct Link credential exchange (`direct_link_credentials` on pinned-mTLS `PeerRequest::ReconcileContracts` / `PeerResponse::ReconcileContractsResult`, backwards-compatible with desktop & older peers) so 1 QR scan—or normal Wi-Fi pairing—enables 1-tap **Connect Direct** in *both* directions.
  - Added `ListEphemeralPeerEndpoints` management command and Host-side `syncDirectLinkHostState()` so peers connected over `192.168.49.x` immediately show **Direct Link** (overriding Wi-Fi) on `DevicesScreen`, `PeerDetailSheet`, and the `HomeShell` banner (*"Direct Link active • [Peer Name]"*).

### 2026-12-01 — Typed Rust ↔ Dart Management Contract Codegen & Round-Trip Verification (ADR-0004, Phases 1–4)

- **Rust Single Source of Truth (`orcsync-core`, `spec/contracts/`)**: Added optional exact-pinned `schemars = "=1.2.3"` behind Cargo feature `contract-schema` (zero impact on default desktop/Android release binaries), annotated all wire types with `JsonSchema`, and added `src/bin/export_contracts.rs` exporting deterministic `spec/contracts/management.schema.json` and `management_golden.json` (exhaustive 74 requests + 56 responses + `command_response_map`) plus `tests/contract_roundtrip_tests.rs`.
- **Zero-Dependency Dart Generator & Round-Trip Gate (`orcsync-app/tool/gen_contracts.dart`, `Makefile`)**: Built a strict, fail-loud Dart generator emitting `lib/models/generated/wire_models.g.dart` and `lib/backend/generated/orcsync_api_client.g.dart` (`make gen-contracts` / `make check-contracts`), verified by `test/contract_roundtrip_test.dart` against 100% of real Rust `serde_json` golden fixtures and wired into `make check`.
- **AppController & Model Migration (`orcsync-app`)**: Extracted `orcsync_errors.dart`, migrated `orcsync_models.dart` onto generated `.fromDto()` adapters (catching and fixing two live wire-drift bugs: `IndexedFileModel` reading `filename`/`size_bytes` instead of `file_name`/`byte_len`, and `ContractProgressModel` reading `failed_count` instead of `failed_terminal_count`), migrated all 76 raw `sendCommand` calls across `AppController` and `SyncLifecycleCoordinator` onto typed `OrcsyncApiClient`, and upgraded `FakeOrcsyncBackend` to emit real generated DTO payloads.
- **Verification**: `make check` green (`flutter analyze` 0 issues, `check-contracts` 0 drift + 100% round-trip pass, **62/62** Rust tests + **55/55** Flutter tests; drift smoke test confirmed loud failure on contract mismatch).

### 2026-12-01 — Maintainability Refactoring (Phases 1–5): Monolith Decomposition & Shared Test Harnesses

- **Rust Core Decomposition (`orcsync-core/src/`)**: Split the 5 largest monoliths into focused directory modules with zero behavioral change and full `pub use` compatibility: `persistence.rs` (5,267 LOC → 10 submodules), `management.rs` (4,098 LOC → 9 submodules with wire types isolated in `management/types.rs`), `platform.rs` (2,741 LOC → 8 submodules), `migration.rs` (3,362 LOC → 6 submodules), and `transfer.rs` (3,385 LOC → 6 submodules).
- **Unified Test Harnesses (`orcsync-core/tests/common/mod.rs`, `orcsync-app/test/helpers/fake_orcsync_backend.dart`)**: Extracted shared Rust integration helpers and consolidated all 5 duplicated Flutter `OrcsyncBackend` stubs into one configurable `FakeOrcsyncBackend`.
- **Flutter Monolith Decomposition (`orcsync-app/lib/`)**: Extracted `SyncLifecycleCoordinator` (timers, foreground/background gating, Wi-Fi events, backoff, Android `highPower` locks) and `destination_options_builder.dart` from `AppController`; extracted `ContractDetailScreen`, `PairDeviceScreen`, `migration_status_widgets.dart`, and `peer_detail_sheet.dart` from `sync_screen.dart` and `devices_screen.dart`.
- **Verification**: `make check` green across all 5 phases (`flutter analyze` 0 issues, 0 Rust warnings, **61/61** Rust tests + **52/52** Flutter tests, release `orcsync-daemon` built).

### 2026-12-01 — Build Tooling (`Makefile` & `scripts/`), Untracked Android `.so`, Commit Hygiene & Superapp Removal

- **Root `Makefile` & `scripts/`**: Moved `build-android-core.sh` and `run-ubuntu-instance.sh` into `scripts/` (adding `--core-only`, `--rebuild`, and mtime staleness detection to `scripts/build-android-core.sh`) and added a root `Makefile` (`make help`, `make check`, `make test`, `make analyze`, `make daemon`, `make run-linux`, `make android-core`, `make android-apk`, `make clean-android-core`) plus root `.gitignore`.
- **Untracked Android Native Core (`liborcsync_core.so`)**: Removed `orcsync-app/android/app/src/main/jniLibs/arm64-v8a/liborcsync_core.so` from git tracking, added `/android/app/src/main/jniLibs/` to `orcsync-app/.gitignore`, and added a Gradle `verifyAndroidCoreLib` `preBuild` guard in `orcsync-app/android/app/build.gradle.kts` that fails fast with build instructions if the `.so` is missing.
- **Removed Legacy `orcsync-superapp`**: Deleted `orcsync-superapp/` and `run-superapp.sh` and updated `AGENTS.md`, `docs/agent/`, and `.github/instructions/`.
- **Commit & Change Hygiene (`AGENTS.md`)**: Codified commit-per-ADR-phase and strict separation of mechanical refactors from behavioral changes.

### 2026-11-30 — Android Startup Hang Fix, O(1) SAF Lookups & Strict SAF-Only Receiver Policy (`orcsync-core`, `orcsync-app`)

- **O(1) Startup Crash Recovery & Deferred Migration Resume (`orcsync-core/src/persistence.rs`, `src/platform.rs`, `src/archive.rs`, `src/management.rs`, `src/ffi.rs`, `src/migration.rs`)**
  - Added `PersistenceStore::list_all_archive_entry_ids()` and `TargetAdapter::list_recovery_records_excluding()` so `ArchiveManager::recover_on_startup()` skips reading/hashing sidecars for entries already committed in SQLite (0 POSIX/SAF I/O on normal startup even with 8,000+ files, while preserving full missing-row rebuild after crashes).
  - Moved post-SAF-attach `recover_on_startup()` to an asynchronous background task and deferred `resume_pending_migrations()` in `orcsync_core_init_android` until *after* `set_android_saf_target_bridge()` attaches.
  - Added per-run `TargetAdapter` caching in `MigrationEngine` (avoiding thousands of redundant SAF `/target/check` calls), throttled `update_migration_job_current_file` SQLite writes to 250ms intervals, and added a 6-worker parallel batched SAF migration pipeline (`SAF_MIGRATION_BATCH_SIZE = 32`) with direct POSIX→SAF streaming (`TargetAdapter::publish_local_file`), direct `doc_uri` read-back BLAKE3 verification (`AndroidSafTargetBridge::target_read_doc_stream`), batched atomic SQLite commits (`commit_migrated_entries_batch_atomically` / `mark_migration_items_completed_batch`), and lock-free `dirIdCache` hits + serialized directory creation in `SafBridgeServer.kt`.
- **O(1) Android ExternalStorageProvider Lookup (`orcsync-app/android/.../SafBridgeServer.kt`)**
  - Added a direct `DocumentsContract.buildDocumentUriUsingTree` O(1) probe in `findChildByName()` for `com.android.externalstorage.documents` (with automatic fallback to child enumeration for third-party SAF providers), eliminating O(N²) Binder directory scans in large SAF folders.
- **Strict Android SAF-Only Receiver Storage (`orcsync-core`, `orcsync-app`)**
  - Added `AgentInitOptions { auto_resume_migrations, require_saf_targets_only }` (enabled in `ffi.rs`) and `AgentDiagnosticsReport.require_saf_targets_only`. Rejects app-private / non-`content://` destination roots on Android across `TargetApproveContract`, `UpdateContractTargetRoot`, `UpdateContractLocalPolicy`, `SetDefaultDestinationRoot`, and `UpsertOrganizationPreset` while keeping legacy app-private entries readable as migration sources.
  - Updated `ApproveContractScreen`, `PresetEditorScreen`, `SettingsScreen`, and `AppController.saveDestinationOptions()` to filter out app-private paths on Android, require explicit SAF folder selection before enabling **Accept & Start**, and keep `OrcsyncSyncService` alive with live progress during active Android migrations.
- **Verification**: `orcsync-core`: **61/61** Rust tests passing (including new startup O(1) SAF recovery, Android SAF-only policy, and 150-file parallel batched POSIX→SAF migration tests); `orcsync-app`: `flutter analyze` clean (0 issues), all Flutter tests passing; Android `arm64-v8a` `liborcsync_core.so` & release APK rebuilt via `./build-android-core.sh`.

### 2026-11-30 — Brutalist & Skeuomorphic UI Design Mockups + Application Icon (`spec/mockups/`, `orcsync-app`)

- **Brutalist & Skeuomorphic Design Exploration (`spec/mockups/`)**
  - Created interactive HTML/CSS/SVG mockup showcase (`orcsync-brutalist-showcase.html`), vector icon concepts (`icon-concept-a-iron-tusk.svg`, `icon-concept-b-radar-bunker.svg`, `icon-concept-c-forged-sigil.svg`), and high-resolution rendered plates (`mockup-orc-icons-and-controls.png`, `mockup-orc-desktop-sync.png`, `mockup-orc-approve-and-mobile.png`) in a Heavy Soviet/Military Brutalist & tactile skeuomorphic style (olive-drab & cast-iron armor plates, 3D beveled pushbuttons, mechanical flip-switches, jewelled pilot lamps, and crisp cathode-amber VFD readouts).
- **Application Icon Integration (`orcsync-app`)**
  - Applied Concept C (**"Brutalist War-Shield"** — pure chiseled gunmetal & olive-drab war-shield framing an interlocking `O` forged from twin steel & amber-bronze transfer fangs, with zero small parts or text) across Android (`mipmap-mdpi` through `mipmap-xxxhdpi` standard `ic_launcher.png`, circular `ic_launcher_round.png`, and Android 8.0+ adaptive `mipmap-anydpi-v26` `ic_launcher_foreground.png` + `drawable/ic_launcher_background.xml`), Linux desktop (`linux/runner/orcsync_icon.png`, `my_application.cc` GTK window icon, and `run-ubuntu-instance.sh` `.desktop` / `hicolor` icon installation), and Flutter `HomeShell` `AppBar` (`assets/images/orcsync_icon.png`).
- **Verification**: `orcsync-app`: `flutter analyze` clean (0 issues), **50/50** Flutter tests passing, and Linux release bundle (`build/linux/x64/release/bundle/orcsync_app`) built cleanly.

### 2026-11-30 — Android SAF Receiver Storage, Folder Opening & Configurable Default Destination Folder (ADR-0003)

- **Configurable Default Destination Folder (`orcsync-core`, `orcsync-app`)**
  - Added `TargetAdapter::root_identifier()`, dynamic default target adapter updates + centralized `ArchiveManager::adapter_for_root()`, `get_default_destination_root` / `set_default_destination_root` IPC commands, `default_destination_root` / `default_destination_is_configured` / `default_destination_is_app_private` fields on `AgentDiagnosticsReport`, and `materialize_default_archive_bindings()` so changing the Default Received Folder in Settings applies to **new syncs only** without shifting existing syncs.
- **Android Read/Write SAF Bridge & Honest `Open Folder` (`MainActivity.kt`, `SafBridgeServer.kt`)**
  - Upgraded `pickSafFolder` to support persisted `READ | WRITE` SAF grants (`writable: true`) with explicit `SAF_WRITE_PERMISSION_DENIED` error reporting.
  - Extended loopback-only `SafBridgeServer.kt` with authenticated `/target/*` endpoints (`check`, `resolve_subfolder`, `stat`, `read`, `write` with non-overwriting `409` + temp-and-rename + `fd.sync()`, `move`, `file` delete, `empty_dir` delete) and directory document-ID caching.
  - Added `openFolderDetailed`: refuses to fall back to Internal Storage root (`primary:`) for app-private `/data/user/...` paths (returning `app_private_inaccessible`), and targets AOSP/Google `DocumentsUI` + `DocumentsContract.EXTRA_INITIAL_URI` for accurate SAF subfolder opening.
- **Rust Core `AndroidSafTargetAdapter` & SAF Migration Support (`orcsync-core/src/saf_bridge.rs`, `src/platform.rs`, `src/archive.rs`, `src/migration.rs`, `src/ffi.rs`)**
  - Implemented `AndroidSafTargetBridge` + `AndroidSafTargetAdapter` with fast local POSIX staging (`<data_dir>/staging_saf/`), mandatory read-back BLAKE3 verification before SQLite commit/ACK, local POSIX recovery sidecars (`<data_dir>/recovery_saf/`), honest `TargetCapabilities` reporting, and `resolve_saf_subfolder`.
  - Updated `MigrationEngine` to run seamlessly across POSIX ↔ SAF and SAF ↔ SAF roots (same-tree `moveDocument` fast path, verified copy-then-delete fallback, non-overwriting conflict disambiguation, and SAF empty-directory pruning).
- **Flutter Android Receiver UX (`orcsync-app`)**
  - Enabled `content://` destination folder picks across `ApproveContractScreen`, `ContractDetailScreen`, `PresetEditorScreen`, and `SettingsScreen`, added Android first-receive shared-folder onboarding with *"Set as default folder for future syncs"*, readable SAF path formatting, and one-tap **Move to Shared Folder** migration for legacy app-private syncs.
- **Verification**: `orcsync-core`: **58/58** Rust tests passing (including new `android_saf_target_tests` & default destination tests); `orcsync-app`: `flutter analyze` clean (0 issues), **50/50** Flutter tests passing; release Linux `orcsync-daemon` + Android `arm64-v8a` `liborcsync_core.so` & release APK (`app-release.apk`) built cleanly.

### 2026-11-30 — Fix "New Files Only" (`FromActivation`) Baseline & Modified-File Index Settlement

- **Per-Contract Activation Baseline (`orcsync-core` migration v9, `src/persistence.rs`, `src/observation.rs`, `src/transfer.rs`, `src/management.rs`)**
  - Added append-only SQLite migration v9 (`contract_activation_baseline_state`, `contract_activation_baselines`, and `captured_versions.source_change_indicator`).
  - Added `TransferEngine::capture_activation_baseline_if_needed`, invoked across all four source-side activation paths (`PushTargetApproval`, `SyncAndConfirmContractWithPeer`, `SourceConfirmContract`, and `reconcile_peer_contracts`), taking a fast metadata-only snapshot (`relative_path`, `byte_len`, `change_indicator`) without hashing existing files (and deferring as `pending` if the source folder is transiently unavailable).
  - Updated `ObservationEngine::run_scan_and_capture` to skip hashing/capturing baseline-matching pre-existing files on `FromActivation`-only collections (batch-indexing them in a single transaction) while preserving full capture when an `IncludeExisting` contract coexists on the same folder.
  - Updated `TransferEngine::plan_deliveries_for_contract` to skip baseline-matching pre-existing versions on `FromActivation` mappings, while syncing newly created or modified post-activation files.
  - Fixed `insert_captured_version_and_spool` / `insert_captured_version_without_spool` to update `indexed_files.byte_len`, `change_indicator`, `last_observed_generation`, and `availability_state` alongside `content_digest` so modified files settle cleanly instead of re-capturing on subsequent scans.
- **Verification**: `orcsync-core`: 55/55 Rust tests passing (including two new regression tests for never-scanned `FromActivation` folders and coexisting `IncludeExisting` + `FromActivation` contracts) + release `orcsync-daemon` built cleanly.

### 2026-11-29 — Post-Sync Destination & Structure Migration and Optional Sender Refresh (ADR-0002)

- **Storage Policy History & Saved-File Ledger Provenance (`orcsync-core` migration v7, `src/archive.rs`, `src/platform.rs`)**
  - Added append-only `contract_storage_policy_history`, `migration_jobs`, and `migration_items` tables, plus `storage_root`, `policy_seq`, `migrated_at`, and `refreshed_at` provenance columns on `archive_entries` with idempotent startup backfill.
  - Bumped `DurableRecoveryRecord` to schema v2 (backward-compatible with v1), extended `ArchiveManager::recover_on_startup()` to scan all historical roots and resolve dual-sidecar crash states, and fixed `export_committed_entry` to read from `entry.storage_root`.
  - Replaced the placeholder `10 GiB` `available_space_bytes()` in `LocalFilesystemTargetAdapter` with real OS `statvfs` free-space inspection (`libc = "=0.2.191"` on Unix).
  - Fixed root-level `{rel_dir}/{filename}` routing rendering (`src/routing.rs`) so `Keep Folders` never produces a spurious leading `/` for files at the root of a synced folder.
- **Crash-Safe Local Migration Engine & Transfer Coordination (`orcsync-core/src/migration.rs`, `src/transfer.rs`, `src/management.rs`)**
  - Built `MigrationCoordinator` to gate per-contract incoming sessions cleanly (returning retryable `ErrorCode::UnavailableSource` while migrating, draining active sessions, and never blocking unrelated syncs) and `MigrationEngine` with two-tier out-of-sync verification, non-overwriting same-FS moves (`hard_link` + ledger commit + verified `unlink`, Linux `renameat2(RENAME_NOREPLACE)`, two-step case-only rename), cross-FS `copy → fsync → BLAKE3 verify → publish → sidecar → SQLite commit → unlink`, shared-content refcount protection, safe non-recursive empty-directory pruning, and startup auto-resume.
  - Auto-triggered validation and background migration on `UpdateContractLocalPolicy` / `UpdateContractTargetRoot`, and added `validate_contract_destination`, `cancel_contract_migration`, `get_contract_migration_status`, and `list_migration_statuses`.
- **Optional Sender Refresh Flow (`orcsync-core` migration v8, `src/protocol.rs`, `src/transfer.rs`, `src/archive.rs`, `src/management.rs`)**
  - Added `PeerRequest::RequestContractRefresh` / `PeerResponse::RefreshPlanReport`, `DeliveryManifestOffer` optional refresh fields, `PendingRefreshNotice` pickup via `ReconcileContracts` (for sleeping/offline Android senders), and atomic in-place `archive_entries` replacement (zero duplicate logical entries).
  - Strictly gated Refresh on `SelectionStartMode::IncludeExisting` ("Existing & new files") across UI, receiver management API, and sender mTLS protocol, verifying sender delivery ownership and exact BLAKE3 match (reporting `modified_on_sender` and `missing_on_sender` cleanly).
- **Non-Blocking Flutter Migration & Refresh UX (`orcsync-app`)**
  - Added live migration progress & missing-files attention banners on `SyncScreen`, a **Destination & Saved Files** card in `ContractDetailScreen` (`Check & Reorganize`, `Cancel Move`, conflict/missing breakdown, and `IncludeExisting`-gated **`Request Refresh from <Peer>`**), inline migration/missing status strips on `Files → Received`, and 500ms active-only migration polling (zero idle battery drain), strictly maintaining zero `"Archive"` copy.
- **Verification & Device Install**
  - `orcsync-core`: 53/53 Rust tests passing (including 12 new ADR-0002 E1–E17 integration, fault-injection, and mTLS Refresh tests).
  - `orcsync-app`: `flutter analyze` clean (0 issues), 45/45 Flutter tests passing.

### 2026-11-28 — Design Evolution v2 (ADR-0001): Pairing v2, Single-Step Activation, Receiver Privacy, Organization Presets, File Types & Received Destinations

- **Ergonomic Device Pairing Protocol `v2` (`orcsync-core/src/identity.rs`, `src/transfer.rs`, `orcsync-app`)**
  - Replaced verbose full-PEM pairing blobs with compact PEM-less `orcsync://pair?v=2&...` invites (~150 chars) carrying `{endpoint, device_id, display_name, cert_fp, single_use_128bit_token, expires_at}`.
  - Implemented one-way QR + channel-bound keyed-BLAKE3 proof + immediate single-use token burn + 1-click host approval for Phone ↔ Desktop pairing, and camera-less `Nearby on Wi-Fi` + symmetric 6-digit SAS verification (`NNN • NNN`) for Desktop ↔ Desktop pairing.
  - Isolated untrusted pairing connections on `PeerTargetServer` strictly to `PairV2Submit`, `PairV2SasHello`, and `PairV2PollStatus` frames with zero access to sync or contract endpoints.
- **Single-Step Contract Activation & Proposal Expiry (`orcsync-core/src/contracts.rs`, `src/protocol.rs`, `orcsync-app`)**
  - Added `expires_at` (configurable `24h` / `7d` / `30d`) and `ContractState::NeedsConfirmation` / `ContractState::Expired`.
  - Added `PeerRequest::PushTargetApproval` + automatic source validation (`source_process_target_approval`) verifying `source_mappings` bit-for-bit, expiry, and acceptance/durability bounds so matching proposals activate immediately across both devices without uploader double-approval (prompting `Needs Confirmation` only if the receiver downgrades limits or guarantees).
- **Receiver Path/Layout Privacy & Organization Presets (`orcsync-core` migration v6, `orcsync-app`)**
  - Moved receiver `routing_rule` out of bilateral `ContractDocument` / `canonical_digest` into private `contract_local_routing_policies`, with an OFF-by-default opt-in `Share folder layout preview with sender` switch and live local reorganization for future deliveries without renegotiation.
  - Added SQLite `organization_presets` seeded with 4 editable starter presets (`Keep Folders`, `By Date`, `Type & Date`, `By Sender & Date`) and retired ghost deleted-contract target suggestion chips.
  - Redesigned `ApproveContractScreen` into a calm 2-card layout with visual preset icon cards (`PresetIconCard`) and built dedicated `PresetEditorScreen` and `PresetsManagementScreen` views.
- **Customizable File Types & Routing Template `v2` (`orcsync-core` migration v5, `src/routing.rs`, `orcsync-app`)**
  - Added device-local `file_type_mappings` registry (`PHOTO`, `VIDEO`, `AUDIO`, `DOCUMENT`, `OTHER` + custom types) matching exact extension → exact MIME → wildcard MIME prefix (`image/*`, `video/*`, etc.) and dedicated `FileTypesScreen` in Settings.
  - Upgraded routing templates to `v2` adding `{peer_name}`, `{peer_id}`, `{sync_name}`, and `{sync_id}` usable in both directory segments and filenames with deterministic path-component sanitization.
- **Terminology Cleanup, Large File Support & Simplified Received Destinations (`orcsync-core` migration v4, `orcsync-app`)**
  - Eliminated all user-facing `"Archive"` terminology in favor of `Received`, `Destination Folder` / `Save to`, and `Saved files`.
  - Raised default `max_transfer_bytes` capability to `100 GiB`, enabled `Unlimited` (`Option<u64>`) target acceptance limits, and added `FileSizeLimitPicker` (`Unlimited`, `500 MB`, `2 GB`, `10 GB`, `50 GB`, `100 GB`, plus custom MB/GB).
  - Replaced `Files → Archive` flat file listing with per-sync `Files → Received` destination summary cards (`query_received_destination_summaries`) showing total saved files, `+N last sync` count, and an **`Open Folder`** button launching the external OS file explorer (`xdg-open` / `open` / `explorer` / Android intent).
- **Cross-Platform Builds & USB Device Verification**
  - Rebuilt `orcsync-core` (`31/31` Rust tests passing), `orcsync-app` (`flutter analyze` clean, `10/10` Flutter unit/widget/live two-daemon mTLS tests passing), Linux release bundle, and Android `arm64-v8a` `liborcsync_core.so` + release APK verified running on attached Pixel 6 (`adb`).

### 2026-11-28 — Raw Binary Streaming, Live Batch Progress, Peer Reconciliation & Delete Disabled Syncs

- **LAN Peer Discovery on UDP 42024 & Android Battery-Friendly Background Sync**
  - Added `orcsync-core/src/discovery.rs` implementing UDP port `42024` broadcast (`255.255.255.255` + `/24` subnet broadcast), IPv4 multicast (`239.255.42.24:42024`), and known-peer unicast probe/reply discovery with strict cryptographic verification (`device_id` + `cert_fingerprint_blake3` must match before updating a trusted peer's live `endpoint_addr`).
  - Added passive mTLS port learning (`sender_peer_port` in `PeerRequest::ReconcileContracts`) and dynamic LAN IPv4 resolution (`set_peer_bound_addr`) so DHCP IP changes and port changes heal automatically even on multicast-filtering routers.
  - Desktop `orcsync-daemon` runs a passive UDP `42024` responder; Android runs bounded ~1.8s on-demand bursts ONLY on app startup, Wi-Fi connect (`ConnectivityManager.NetworkCallback`), manual scan (`Find on Wi-Fi`), or unreachable-peer recovery — acquiring `WifiManager.MulticastLock` only during the burst.
  - Updated Android `OrcsyncSyncService` to release `WakeLock`/`WifiLock` when idle in background (holding them only during active transfers), added `CHANGE_WIFI_MULTICAST_STATE` and `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` permissions, and added a **Background Run Permission** control in Settings.
- **High-throughput raw binary mTLS streaming & core performance overhaul**
  - Added `PeerRequest::StreamDelivery` (`orcsync-core/src/protocol.rs`, `orcsync-core/src/transfer.rs`) streaming raw unencoded file bytes directly over TCP/mTLS with 256 KiB buffers, eliminating base64 (+33% wire inflation), per-chunk JSON allocation/parsing, and per-chunk stop-and-wait round trips (while keeping legacy `TransferChunk` support on the server for backward compatibility).
  - Added `TargetAdapter::open_staging_writer` (`orcsync-core/src/platform.rs`, `orcsync-core/src/archive.rs`) to stream directly into a single open staging file handle, removed redundant duplicate `verify_staging` full-file hashing inside `publish_staged`, and enlarged disk/SAF read buffers to 256 KiB.
  - Replaced $O(N^2)$ per-offer SQLite table scans in `admit_delivery_offers_batch` and `plan_deliveries_for_contract` with $O(1)$ indexed/preloaded lookups, added SQLite migration v3 performance indexes, and cached directory enumerations across partial batches (`reuse_cached_enumeration` in `orcsync-core/src/observation.rs`) so Android SAF no longer re-walks large folders on every batch.
  - Updated desktop launcher (`DesktopIpcBackend`, `run-ubuntu-instance.sh`) to build and prefer optimized `--release` `orcsync-daemon` over debug binaries.
- **Live upload & download batch progress**
  - Added shared in-memory `ActiveTransferTracker` (`orcsync-core/src/transfer.rs`) wired into both `TransferEngine` (uploads) and `PeerTargetServer` (downloads) and exposed via `GetActiveTransfers`.
  - Updated `AppController` and `SyncScreen`/`ContractDetailScreen` (`orcsync-app`) to poll active transfers live and display a determinate batch progress bar, file counter (`X / Y files`), transferred / total batch bytes, live `MB/s` throughput, and current filename on both uploading and downloading devices.
- **Protocol-level revocation notification & bilateral reconciliation**
  - Added `PeerRequest::NotifyContractState` (immediate best-effort push on revoke/decline) and `PeerRequest::ReconcileContracts` (single-roundtrip bilateral state + tombstone sync) with `ManagementRequest::ReconcilePeerContracts` invoked automatically during refreshes and connection tests, plus automatic source revocation when `BeginIngestionSession` receives `ErrorCode::Revoked`.
- **Delete disabled syncs locally**
  - Added SQLite `contract_tombstones` table (migration v3), `ContractManager::delete_disabled_contract`, and `ManagementRequest::DeleteContract` allowing `revoked` or `rejected` contracts to be deleted from a device while preserving all committed archive files and ensuring offline peers still learn the terminal state on reconnect.
  - Added `Delete` actions with confirmation dialogs on Sync cards and `ContractDetailScreen`.

### 2026-11-21 — Android SAF Bridge, Android APK Build & New `orcsync-app`

- **Android SAF end-to-end folder access**
  - Added Kotlin loopback-only authenticated SAF server (`orcsync-app/android/app/src/main/kotlin/com/orcsync/orcsync_app/SafBridgeServer.kt`) backed by `ContentResolver` and `DocumentsContract` (permission check, recursive directory listing, stat, and streaming reads).
  - Added Rust `LoopbackSafBridge` (`orcsync-core/src/saf_bridge.rs`) implementing `AndroidStorageProviderBridge` with true streaming `AsyncRead`.
  - Updated `RegisterLocalSourceCollection` (`orcsync-core/src/management.rs`) and `orcsync_core_init_android` (`orcsync-core/src/ffi.rs`) to handle `content://` URIs via `AndroidSafSourceAdapter` and reload persisted SAF collections across restarts.
  - Updated `AndroidCoreBackend` (`orcsync-app/lib/backend/android_core_backend.dart`) to run FFI commands off the UI isolate (`Isolate.run`) and format `content://` locations cleanly in the UI.
  - Added integration test `android_saf_content_uri_registers_scans_and_persists_across_restarts` in `orcsync-core/tests/lan_and_app_enablers.rs` (21/21 Rust tests passing).
- **Android toolchain setup & APK build**
  - Installed `aarch64-linux-android`, `cargo-ndk` v4.1.2, Android SDK 36 + NDK `28.2.13676358` (`~/Android/Sdk`), and Temurin JDK 21 (`~/Android/jdk-21`).
  - Updated `build-android-core.sh` to auto-detect `ANDROID_HOME`, `ANDROID_NDK_HOME`, and `JAVA_HOME`.
  - Built native `liborcsync_core.so` (`arm64-v8a`) and packaged `orcsync-app/build/app/outputs/flutter-apk/app-release.apk`.
- **New lightweight `orcsync-app` & rename to `superapp`**
  - Authored user-facing design specification in [spec/app.md](./spec/app.md).
  - Renamed original multi-instance protocol workbench from `orcsync-app/` to `superapp/` (`orcsync_superapp`) and added `run-superapp.sh`; updated `run-ubuntu-instance.sh` to launch the new `orcsync-app`.
  - Added real-LAN and app enablers in `orcsync-core`:
    - Durable file-backed `FileCredentialStore` (`0600` atomic write) replacing `MemoryCredentialStore` in `orcsync-daemon` so device identity and peer mTLS trust survive restarts.
    - Default `0.0.0.0:0` peer listener binding and LAN IPv4 auto-detection (`detect_primary_lan_ipv4` / `resolve_advertised_peer_addr`).
    - Runtime log ring buffer + rolling file sink (`orcsync-core/src/logging.rs`) with token redaction and `GetRecentLogs`, `UpdateDisplayName`, `UpdatePeerEndpoint`, and `FetchPeerContractRevision` management commands.
    - Embedded C-ABI FFI exports (`orcsync-core/src/ffi.rs`) for Android.
  - Built new responsive Android + Linux `orcsync-app` from `spec/app.md`:
    - 4-tab responsive shell (`NavigationBar` on mobile `<800dp`, `NavigationRail` on desktop `>=800dp`) + Settings.
    - Guided `Sync`, `NewSyncWizardScreen`, `ApproveContractScreen` (with live single-line `preview_routing`), `DevicesScreen`, `PairDeviceScreen` (compact gzipped `orcsync://pair?v=1&d=...` QR codes + 12-char verification codes), `FilesScreen` (`My Folders` + `Archive`), and `LogsScreen` (unified text logs + **Download Logs** export).
    - Local `ContractSuggestionCache` hydrating from existing contracts and persisting recent/frequent values as one-tap suggestion chips and `"Reuse settings from …"` presets.
    - Added unit, responsive widget, and live two-daemon mTLS integration tests (`orcsync-app/test/app_spec_test.dart`).

### 2026-11-15 — Initial Core Implementation & Desktop Workbench (`superapp`)

- **Core specification & Rust implementation (`orcsync-core`)**
  - Authored [spec/core.md](./spec/core.md) defining autonomous bilateral file-archiving semantics, mTLS identity/pairing, routing templates, crash-consistent publication, and SQLite persistence.
  - Implemented `orcsync-core` modules: `domain`, `persistence`, `platform`, `observation`, `metadata`, `routing`, `contracts`, `identity`, `protocol`, `transfer`, `archive`, `management`, and headless `orcsync-daemon` binary.
  - Added unit tests and 10 end-to-end compliance tests (`orcsync-core/tests/spec_compliance_tests.rs`).
- **Initial Flutter Linux workbench (now `superapp/`)**
  - Built multi-instance Ubuntu Flutter desktop workbench (`superapp/lib/main.dart`, `superapp/lib/ipc_client.dart`) with side-by-side split view, 6 protocol tabs (Overview, Sources, Peers, Contracts, Catalog & Routing Sandbox, Audit), and `run-ubuntu-instance.sh`.
  - Verified two-node pairing, bilateral contract negotiation, and EXIF photo mTLS sync (`superapp/test/widget_test.dart`).
  - Applied Linux NVIDIA OpenGL compositor shader fix (`superapp/linux/runner/main.cc`) and `GDK_BACKEND=x11` workaround.

---

## Issues & Fixes Log

| ID | Date | Component | Status | Summary |
| --- | --- | --- | --- | --- |
| ISS-001 | 2026-11-15 | `superapp` / Linux GTK | Fixed | App viewport rendered shifted into the left-bottom corner on NVIDIA GPU |
| ISS-002 | 2026-11-21 | `orcsync-app` | Fixed | One-tap `Sync Now` committed 0 files because source scan was skipped |
| ISS-003 | 2026-11-21 | `orcsync-app` / Linux GTK | Fixed | New app rendered shifted into the right-top corner when launched without `run-ubuntu-instance.sh` |
| ISS-004 | 2026-11-21 | Android Build | Fixed | `./build-android-core.sh` failed due to missing `cargo-ndk`, Android SDK/NDK, and `javac` |
| ISS-005 | 2026-11-21 | `orcsync-core` + Android | Fixed | Adding Android Camera folder failed with `"IO Error: Read-only filesystem"` |
| ISS-006 | 2026-11-21 | `orcsync-app` | Fixed | Folder scan count read `entries_observed` instead of `entries_enumerated` |
| ISS-007 | 2026-11-21 | Android SAF Bridge | Fixed | Android folder add reported `"this folder is not available right now"` due to loopback IPv6/Activity lifecycle teardown |
| ISS-008 | 2026-11-21 | `orcsync-core` + `orcsync-app` | Fixed | Sync failed with `"Not enough storage"` because scan copied files into local spool before transfer |
| ISS-009 | 2026-11-21 | `orcsync-core` + `orcsync-app` | Fixed | Large Camera folder spent 3+ minutes hashing everything before sending a single file |
| ISS-010 | 2026-11-21 | `orcsync-core` + `orcsync-app` | Fixed | Added per-sync custom archive root folder selection & cached destination suggestions |
| ISS-011 | 2026-11-21 | `orcsync-core` + Android | Fixed | Slow transfers & frequent peer disconnects (per-64 KiB SQLite fsyncs, Nagle stalls, ephemeral port changes, missing WakeLock/WifiLock & reconnect retries) |
| ISS-012 | 2026-11-21 | `orcsync-app` + Android | Fixed | Required manual trigger; added automatic background sync scheduler + Android Foreground Service (`OrcsyncSyncService`) |
| ISS-013 | 2026-11-21 | `orcsync-daemon` + Desktop IPC | Fixed | Changing archive root threw `SocketException: Daemon closed IPC connection` due to re-attaching to an outdated daemon binary + silent IPC error close |

### Issue Details

#### ISS-001 — Left-bottom viewport shift on Linux NVIDIA GPU (2026-11-15)
- **Symptom:** The Flutter Linux workbench (`superapp`) rendered cropped/shifted into the bottom-left quadrant of the window on an NVIDIA RTX 3080 Mobile GPU.
- **Root Cause:** Flutter 3.50's `FlCompositorOpenGLShader` (used on NVIDIA GPUs where `glBlitFramebuffer` is disabled) defined vertex quad positions over `[-1, 1]` while `composite_layer()` passed `offset = (2*x/w) - 1`, placing the quad in `[-2, 0]`.
- **Fix:** Added `PatchFlutterOpenGLShaderQuad` in `superapp/linux/runner/main.cc` (patching `[-1, 1]` → `[0, 2]` in `libflutter_linux_gtk.so` if unpatched), patched the local engine cache `.so`, and forced `GDK_BACKEND=x11`.

#### ISS-002 — One-tap `Sync Now` transferred 0 files (2026-11-21)
- **Symptom:** End-to-end `AppController` test failed with `deliveriesCommitted == 0` when invoking `syncNow` right after activating a contract.
- **Root Cause:** `StoredContractRevision` returned by `list_contracts` does not embed `contract_local_bindings`, so `ContractModel.localSourceCollectionId` was `null` and `syncNow` skipped `run_scan_and_capture` before `run_remote_ingestion`.
- **Fix:** Updated `AppController` (`orcsync-app/lib/state/app_controller.dart`) to track contract-to-collection bindings locally and fall back to scanning registered local collections when a binding isn't cached in memory.
- **Verification:** Live two-daemon mTLS test in `orcsync-app/test/app_spec_test.dart` passed (`deliveriesCommitted == 1`).

#### ISS-003 — Right-top viewport shift on new `orcsync-app` under Wayland (2026-11-21)
- **Symptom:** Launching the new `orcsync-app` directly shifted its rendered content toward the top-right corner, while launching via `./run-ubuntu-instance.sh` rendered normally.
- **Root Cause:** Freshly scaffolded `orcsync-app/linux/runner/main.cc` did not set `GDK_BACKEND=x11` or include `PatchFlutterOpenGLShaderQuad`, so direct launches defaulted to Wayland where the patched `[0, 2]` OpenGL shader quad rendered offset to the top-right quadrant.
- **Fix:** Ported `PatchFlutterOpenGLShaderQuad` and `setenv("GDK_BACKEND", "x11", 0)` / `gdk_set_allowed_backends("x11,*")` into `orcsync-app/linux/runner/main.cc`, set window title to `"Orcsync"` in `orcsync-app/linux/runner/my_application.cc`, and rebuilt the Linux bundle.

#### ISS-004 — Android APK build failed (`cargo-ndk`, SDK/NDK, and `javac` missing) (2026-11-21)
- **Symptom:** Running `./build-android-core.sh` failed with `error: no such command: ndk`; after installing `cargo-ndk` and Android SDK/NDK, Gradle failed with `Toolchain installation '/usr/lib/jvm/java-25-openjdk-amd64' does not provide [JAVA_COMPILER]`.
- **Root Cause:** Host had no `cargo-ndk`, no `aarch64-linux-android` Rust target, no Android SDK/NDK, and only JREs (no `javac`) under `/usr/lib/jvm/`.
- **Fix:** Installed `aarch64-linux-android`, `cargo-ndk` v4.1.2, Android SDK 36 + NDK `28.2.13676358` in `~/Android/Sdk`, and Temurin JDK 21 in `~/Android/jdk-21`; configured Flutter (`--android-sdk`, `--jdk-dir`) and updated `build-android-core.sh` to auto-detect all paths.
- **Verification:** `./build-android-core.sh` built `liborcsync_core.so` (`arm64-v8a`) and `app-release.apk` cleanly.

#### ISS-005 — Android folder selection failed with `"IO Error: Read-only filesystem"` (2026-11-21)
- **Symptom:** Selecting the Camera folder on a real Android device and accepting Android's folder-permission dialog still failed with `"IO Error: Read-only filesystem"`, and no global storage permission toggle was available in Android App Settings.
- **Root Cause:** Android's SAF picker (`ACTION_OPEN_DOCUMENT_TREE`) returned a valid scoped `content://...` tree URI, but `orcsync-core`'s `RegisterLocalSourceCollection` unconditionally called `tokio::fs::create_dir_all(&path)`, attempting to create a literal `content:` directory inside Android's read-only `/` root filesystem.
- **Fix:**
  - Implemented Kotlin loopback-only authenticated `SafBridgeServer.kt` using `ContentResolver` & `DocumentsContract` (check, recursive list, stat, streaming read) and wired it into `MainActivity.kt`.
  - Implemented Rust `LoopbackSafBridge` (`orcsync-core/src/saf_bridge.rs`) and updated `management.rs` + `ffi.rs` (`orcsync_core_init_android`) to route `content://` URIs to `AndroidSafSourceAdapter` and reload them across restarts.
  - Updated `AndroidCoreBackend` to run FFI calls on background isolates (`Isolate.run`).
- **Verification:** Added `android_saf_content_uri_registers_scans_and_persists_across_restarts` (21/21 Rust tests passing), 6/6 Flutter tests passing, and rebuilt `app-release.apk`.

#### ISS-006 — Scan summary count displayed `0` files (2026-11-21)
- **Symptom:** Scan notifications and log lines read `entries_observed` which was absent from `ScanSummary` JSON.
- **Root Cause:** `orcsync-core`'s `ScanSummary` serializes the field as `entries_enumerated`, not `entries_observed`.
- **Fix:** Updated `orcsync-app/lib/state/app_controller.dart` and `orcsync-app/lib/screens/files_screen.dart` to read `entries_enumerated`.

#### ISS-007 — Android folder picker reported `"this folder is not available right now"` (2026-11-21)
- **Symptom:** After selecting a folder via Android SAF and granting permission, adding the folder failed with `unavailable_source` (`"this folder is not available right now"`).
- **Root Cause:**
  1. `SafBridgeServer.kt` bound `InetAddress.getLoopbackAddress()` (which can resolve to IPv6 `::1` on Android) while advertising `127.0.0.1:<port>` to Rust, causing `/check` connection failures that `LoopbackSafBridge::check_uri_permission` silently mapped to `Unavailable`.
  2. `SafBridgeServer` was owned by `MainActivity` and closed in `onDestroy()`, risking teardown if Android recreated the Activity during `ACTION_OPEN_DOCUMENT_TREE` or rotation.
- **Fix:**
  - Bound `SafBridgeServer` explicitly to IPv4 `127.0.0.1` via `InetAddress.getByAddress(byteArrayOf(127, 0, 0, 1))`.
  - Moved `SafBridgeServer` to a process-wide singleton tied to `applicationContext` in `MainActivity.kt`.
  - Added fallback child-URI verification in `SafBridgeServer.handleCheck` and forwarded exact SAF check errors into `RuntimeLogBuffer` (immediately surfaced in the **Logs** tab).
- **Verification:** `cargo test` (21/21), `flutter analyze` & `flutter test` (6/6), and `./build-android-core.sh` rebuilt `app-release.apk`.

#### ISS-008 — Sync failed with `"Not enough storage"` on nearly-full Android phone (2026-11-21)
- **Symptom:** Scanning/syncing the Pixel 6 Camera folder failed with `"Not enough storage"` (`ErrorCode::InsufficientSpace`) when the device had ~997 MB free on `/data`.
- **Root Cause:** `run_scan_and_capture` duplicated every source file into `<data_dir>/spool` (up to a 2 GiB quota) before transferring anything, and `TransferEngine` loaded full spool files into memory without evicting committed spool objects.
- **Fix:**
  - Added zero-copy direct streaming mode (`direct_stream_no_spool: true` in `ScanAndCaptureOptions`, backed by `PersistenceStore::insert_captured_version_without_spool` with `spool_object_id = NULL`).
  - Updated `TransferEngine` (`orcsync-core/src/transfer.rs`) to stream 256 KiB chunks directly from the registered `SourceAdapter` (Android SAF or local filesystem) over mTLS — writing **0 bytes** to local spool — while preserving target-side length and BLAKE3 integrity verification.
  - Added streaming spool reads (`open_spool_file`) and automatic post-commit spool eviction (`evict_spool_object_if_unreferenced`) for legacy spooled versions.
  - Enabled `direct_stream_no_spool: true` in `orcsync-app`'s `scanFolder` and `syncNow`.
- **Verification:** `cargo test` (21/21, verifying `total_spool_bytes == 0`), `flutter test` (6/6 including live two-daemon mTLS transfer using zero-copy direct streaming!), and rebuilt + installed `app-release.apk` on Pixel 6.

#### ISS-009 — Large Camera folder spent 3+ minutes scanning before transferring a single file (2026-11-21)
- **Symptom:** Tapping `Sync Now` on a multi-gigabyte Pixel 6 Camera folder stayed on `"Scanning 'Camera' before transfer…"` for 3+ minutes without sending any files or updating progress.
- **Root Cause:**
  1. `run_scan_and_capture` read and BLAKE3-hashed every single file in the folder in one unchunked pass before `run_remote_ingestion` was called.
  2. Unchanged already-indexed files still ran per-file `FULL`-sync SQLite `AccessStateChanged` journal writes on every pass.
  3. `run_remote_mtls_ingestion` sent all pending manifests in a single `OfferManifests` frame (risking exceeding the 4 MiB `MAX_PROTOCOL_FRAME_BYTES` limit on large folders) and used 64 KiB transfer chunks.
- **Fix:**
  - Added `max_capture_entries` and `max_capture_bytes` batching options to `ScanAndCaptureOptions` in `orcsync-core/src/observation.rs`, and eliminated redundant per-file SQLite writes for unchanged available entries.
  - Chunked `OfferManifests` to 100 entries per frame in `orcsync-core/src/transfer.rs` so large folders never exceed `MAX_PROTOCOL_FRAME_BYTES`.
  - Updated `AppController.syncNow` (`orcsync-app/lib/state/app_controller.dart`) to loop in fast batches (20 files / 64 MiB per batch) with live per-batch progress text shown directly on the Sync card.
- **Verification:** `cargo test` (21/21), `flutter analyze` & `flutter test` (6/6), rebuilt Linux daemon/app + Android APK, and installed on Pixel 6.

#### ISS-010 — Per-sync custom archive root folder (2026-11-21)
- **Symptom:** Target devices could only write received files into a single default archive directory.
- **Fix:**
  - Updated `ArchiveManager` (`orcsync-core/src/archive.rs`) to resolve per-contract `local_target_endpoints` via `resolve_target_adapter_for_mapping` for staging, publication, startup recovery, and export.
  - Added `GetContractBindings` and `UpdateContractTargetRoot` management commands in `orcsync-core/src/management.rs` and `list_contract_local_bindings` / `list_distinct_target_endpoints` in `persistence.rs`.
  - Added an **Archive Folder** picker & cached suggestion chips to `ApproveContractScreen` and a **Change** action in `ContractDetailScreen`.
- **Verification:** Added `per_contract_custom_archive_root_publishes_and_exports_from_custom_folder` in Rust and asserted custom archive root delivery + suggestion caching in `orcsync-app/test/app_spec_test.dart`.

#### ISS-011 — Slow file transfers & frequent peer disconnects (2026-11-21)
- **Symptom:** Transfers felt stalled with very few files moving, and peer connections broke frequently during real Wi-Fi tests.
- **Root Cause:**
  1. Both source (`transfer.rs`) and target (`archive.rs`) ran a `FULL`-sync SQLite transaction on every 64 KiB chunk (hundreds of fsyncs per photo).
  2. Missing `TCP_NODELAY` on mTLS and SAF sockets introduced ~40 ms Nagle delayed-ACK stalls per chunk.
  3. Ephemeral port `:0` changed the listening port on every app/daemon restart, invalidating saved peer endpoints.
  4. Transient Wi-Fi drops aborted the whole transfer instead of reconnecting and resuming; Android Doze throttled connections when the screen dimmed.
- **Fix:**
  - Checkpointed chunk SQLite progress every 4 MiB (on-disk staging file length remains authoritative for resume).
  - Used 512 KiB chunks for files > 256 KiB (8× fewer roundtrips) while keeping 64 KiB for smaller files.
  - Enabled `TCP_NODELAY` on client/server mTLS sockets and `SafBridgeServer.kt`.
  - Defaulted peer listener to stable port `49210` (automatic fallback to `:0` if occupied) and bumped desktop IPC timeout to 5 minutes.
  - Added automatic 3× reconnect/resume with backoff (`1s`, `2s`, `4s`) in `AppController.syncNow` and fast initial batching (5 files / 16 MiB first batch, ramping to 25 files / 128 MiB).

#### ISS-012 — Automatic background sync without manual trigger (2026-11-21)
- **Symptom:** Users had to manually tap `Sync Now` every time and background sync stopped when leaving the app on Android.
- **Fix:**
  - Added `OrcsyncSyncService.kt` (Android `dataSync` Foreground Service holding partial `WakeLock` + low-latency `WifiLock`) wired into `MainActivity.kt` and `AndroidManifest.xml`.
  - Added automatic background sync scheduler in `AppController` (enabled by default, toggleable in **Settings → Auto-Sync in Background**) that runs on startup, upon contract activation, and every 45 seconds in the background.

#### ISS-013 — `SocketException: Daemon closed IPC connection` when changing archive root on Ubuntu (2026-11-21)
- **Symptom:** Changing the destination archive root on Ubuntu while syncing failed with `SocketException: Daemon closed IPC connection before frame completed`, with no explanation in the Logs tab.
- **Root Cause:**
  1. `DesktopIpcBackend` re-attached to an older running `orcsync-daemon` binary (started before `update_contract_target_root` was added).
  2. `LoopbackManagementServer` silently dropped the IPC socket without writing a `ManagementResponse::Error` frame or logging when `read_frame` failed to deserialize an unknown command.
  3. `AppController.updateContractArchiveRoot` did not record caught errors into `AppLogStore`.
- **Fix:**
  - Wrote `binary_mtime_ms` into `daemon_info.json` and updated `DesktopIpcBackend` to automatically restart outdated `orcsync-daemon` processes on startup when the on-disk binary is newer.
  - Updated `LoopbackManagementServer` to log IPC frame errors and return a structured `ManagementResponse::Error` before closing the socket.
  - Serialized `UpdateContractTargetRoot` with `commit_revocation_gate` so changing destination root mid-sync never disrupts an in-flight publication, and logged failures into `AppLogStore`.
