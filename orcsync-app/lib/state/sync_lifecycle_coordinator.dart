import 'dart:async';
import 'dart:io';

import '../backend/generated/orcsync_api_client.g.dart';
import '../backend/orcsync_backend.dart';
import '../models/orcsync_models.dart';
import '../services/platform_io_service.dart';

/// Coordinates reactive OS lifecycle integration for [AppController] (ADR-0008 Phase 5).
///
/// All sync scheduling, exponential peer backoff, live transfer progress, and migration
/// progress are now owned by `orcsync-core` and pushed over [OrcsyncBackend.events].
/// This coordinator contains ZERO polling timers and is solely responsible for:
/// - Forwarding app foreground/background transitions to `orcsync-core` (`SetAppForeground`)
///   and toggling Android's foreground-only UDP 42024 responder.
/// - Forwarding Android Wi-Fi connectivity events (`wifi_connected` / `wifi_lost`).
/// - Forwarding Android `ContentObserver` source-change hints (`NotifySourceHint`) and
///   keeping `SourceChangeObserver` registered only when active outgoing SAF URIs exist.
/// - Mirroring core `PowerRequirementChanged` events onto Android's `OrcsyncSyncService`
///   (`WakeLock` / `WifiLock` held strictly while `highPower == true`).
class SyncLifecycleCoordinator {
  final OrcsyncBackend backend;
  final PlatformIoService platformIo;
  final bool enablePeriodicRefresh;
  final Duration wifiSettleDelay;

  final bool Function() isAutoSyncEnabled;
  final bool Function() isInitializing;
  final bool Function() hasActiveOutgoingContracts;
  final List<String> Function() activeOutgoingSafUris;
  final bool Function() isActivelyTransferring;
  final bool Function() isDirectLinkActive;
  final ContractMigrationStatusModel? Function() firstActiveMigration;

  final Future<void> Function() onForegroundResumed;
  final void Function() onWifiLost;
  final Future<void> Function() onWifiConnected;
  final Future<void> Function(String hint) onSourceChangeHint;

  StreamSubscription<String>? _wifiEventSub;
  StreamSubscription<String>? _sourceHintsSub;

  bool isAppForeground = true;
  bool disposed = false;
  bool foregroundResponderActive = false;

  bool _coreKeepAlive = false;
  bool _coreHighPower = false;
  String _coreStatusText = '';
  List<String> _lastWatchedSafUris = const [];

  SyncLifecycleCoordinator({
    required this.backend,
    required this.platformIo,
    required this.enablePeriodicRefresh,
    required this.wifiSettleDelay,
    required this.isAutoSyncEnabled,
    required this.isInitializing,
    required this.hasActiveOutgoingContracts,
    required this.activeOutgoingSafUris,
    required this.isActivelyTransferring,
    this.isDirectLinkActive = _alwaysFalse,
    required this.firstActiveMigration,
    required this.onForegroundResumed,
    required this.onWifiLost,
    required this.onWifiConnected,
    required this.onSourceChangeHint,
  });

  bool get highPowerActive =>
      _coreHighPower || firstActiveMigration() != null;

  void startAfterInitialize() {
    if (!enablePeriodicRefresh || disposed) return;
    _wifiEventSub?.cancel();
    _wifiEventSub = platformIo.androidWifiEvents().listen((event) {
      if (event == 'wifi_connected' || event == 'wifi_available') {
        unawaited(onWifiConnected());
      } else if (event == 'wifi_lost') {
        onWifiLost();
      }
    });

    _sourceHintsSub?.cancel();
    _sourceHintsSub = platformIo.androidSourceChangeHints().listen((hint) {
      if (!disposed && hint.isNotEmpty) {
        unawaited(onSourceChangeHint(hint));
      }
    });

    unawaited(_notifyCoreAppForeground(isAppForeground));
    unawaited(syncWatchedSafUris());
    unawaited(updateAndroidBackgroundService());
  }

  void setAppForeground(bool isForeground) {
    final wasForeground = isAppForeground;
    isAppForeground = isForeground;
    unawaited(_notifyCoreAppForeground(isForeground));
    unawaited(syncWatchedSafUris());

    if (!isForeground) {
      unawaited(setForegroundDiscoveryResponder(false));
      return;
    }

    unawaited(setForegroundDiscoveryResponder(true));
    if (!wasForeground && !isInitializing() && !disposed) {
      unawaited(onForegroundResumed());
    }
  }

  Future<void> _notifyCoreAppForeground(bool foreground) async {
    if (disposed) return;
    try {
      await OrcsyncApiClient(backend).setAppForeground(foreground: foreground);
    } catch (_) {
      // Lightweight test fakes may not implement set_app_foreground.
    }
  }

  /// Mirrors `CoreEventPayload::PowerRequirementChanged` directly onto Android's
  /// foreground service while preserving local Direct Link & migration guarantees.
  Future<void> applyPowerRequirement({
    required bool keepAlive,
    required bool highPower,
    required String statusText,
  }) async {
    _coreKeepAlive = keepAlive;
    _coreHighPower = highPower;
    _coreStatusText = statusText;
    if (disposed) return;
    await updateAndroidBackgroundService();
  }

  /// Keeps Android's `SourceChangeObserver` registered ONLY while the app is foregrounded
  /// or background auto-sync is active with outgoing SAF collections.
  Future<void> syncWatchedSafUris() async {
    if (!enablePeriodicRefresh || disposed) return;
    final candidates = (isAppForeground || isAutoSyncEnabled())
        ? activeOutgoingSafUris()
            .map((u) => u.trim())
            .where((u) => u.toLowerCase().startsWith('content://'))
            .toSet()
            .toList()
        : <String>[];
    candidates.sort();
    if (_listsEqual(candidates, _lastWatchedSafUris)) return;
    _lastWatchedSafUris = candidates;
    await platformIo.setAndroidWatchedSafUris(candidates);
  }

  /// Android-only: enables a passive UDP 42024 responder + MulticastLock ONLY while the
  /// app UI is visible in the foreground, releasing immediately when backgrounded.
  Future<void> setForegroundDiscoveryResponder(bool active) async {
    if (!Platform.isAndroid || !enablePeriodicRefresh) return;
    if (foregroundResponderActive == active) return;
    foregroundResponderActive = active;
    try {
      await platformIo.setAndroidMulticastLock(active);
      await OrcsyncApiClient(backend).setLanDiscoveryResponder(
        enabled: active,
        discoveryPort: 42024,
      );
    } catch (_) {
      foregroundResponderActive = false;
      if (!active) {
        await platformIo.setAndroidMulticastLock(false);
      }
    }
  }

  static bool _alwaysFalse() => false;

  static bool _listsEqual(List<String> a, List<String> b) {
    if (a.length != b.length) return false;
    for (var i = 0; i < a.length; i++) {
      if (a[i] != b[i]) return false;
    }
    return true;
  }

  Future<void> updateAndroidBackgroundService({
    String? activeStatus,
    bool? highPowerOverride,
  }) async {
    if (!enablePeriodicRefresh || disposed) return;
    final activeMig = firstActiveMigration();
    final hasActiveMigration = activeMig != null;
    final directActive = isDirectLinkActive();
    final highPower = highPowerOverride ?? (_coreHighPower || hasActiveMigration);
    final shouldKeepAlive = highPower ||
        _coreKeepAlive ||
        isActivelyTransferring() ||
        hasActiveMigration ||
        directActive ||
        (isAutoSyncEnabled() && hasActiveOutgoingContracts());
    final migrationStatusText = activeMig?.job != null
        ? 'Moving saved files (${activeMig!.job!.movedCount} / ${activeMig.job!.movableCount})…'
        : 'Moving saved files…';
    final defaultStatus = hasActiveMigration
        ? migrationStatusText
        : directActive
            ? (highPower ? 'Syncing files over Direct Link…' : 'Direct Link active')
            : (_coreStatusText.isNotEmpty
                ? _coreStatusText
                : (highPower
                    ? 'Syncing files over Wi-Fi…'
                    : 'Waiting for Wi-Fi (low power)'));
    await platformIo.setAndroidBackgroundSyncService(
      active: shouldKeepAlive,
      highPower: highPower,
      statusText: activeStatus ?? defaultStatus,
    );
  }

  void dispose() {
    disposed = true;
    _wifiEventSub?.cancel();
    _wifiEventSub = null;
    _sourceHintsSub?.cancel();
    _sourceHintsSub = null;
    if (_lastWatchedSafUris.isNotEmpty) {
      _lastWatchedSafUris = const [];
      unawaited(platformIo.setAndroidWatchedSafUris(const []));
    }
  }
}
