import 'dart:async';
import 'dart:io';

import '../backend/generated/orcsync_api_client.g.dart';
import '../backend/orcsync_backend.dart';
import '../models/orcsync_models.dart';
import '../services/platform_io_service.dart';

/// Coordinates UI polling timers, app foreground/background gating, Android Wi-Fi
/// connectivity events, passive foreground discovery responder, exponential auto-sync
/// backoff, and Android foreground-service `highPower` locks for [AppController].
class SyncLifecycleCoordinator {
  static const List<Duration> autoSyncBackoffSteps = [
    Duration(seconds: 45),
    Duration(seconds: 90),
    Duration(seconds: 180),
    Duration(seconds: 300),
    Duration(seconds: 600),
  ];

  final OrcsyncBackend backend;
  final PlatformIoService platformIo;
  final bool enablePeriodicRefresh;
  final Duration wifiSettleDelay;

  final bool Function() isAutoSyncEnabled;
  final bool Function() isInitializing;
  final bool Function() isUiIdleForLocalPoll;
  final bool Function() hasLiveTransferActivity;
  final bool Function() hasActiveMigrationOrRefresh;
  final bool Function() hasActiveOutgoingContracts;
  final bool Function() isActivelyTransferring;
  final bool Function() isDirectLinkActive;
  final ContractMigrationStatusModel? Function() firstActiveMigration;

  final Future<void> Function() onPollLocalState;
  final Future<void> Function() onPollActiveTransfers;
  final Future<void> Function() onPollMigrationsAndRefreshes;
  final Future<void> Function() onRunAutoSyncTick;
  final Future<void> Function() onForegroundResumed;
  final void Function() onWifiLost;
  final Future<void> Function() onWifiConnected;

  Timer? _pollTimer;
  Timer? _liveTransferTimer;
  Timer? _migrationPollTimer;
  Timer? _autoSyncTimer;
  StreamSubscription<String>? _wifiEventSub;

  bool isAppForeground = true;
  bool disposed = false;
  bool highPowerUploadActive = false;
  bool foregroundResponderActive = false;
  int consecutiveBackgroundSyncFailures = 0;

  SyncLifecycleCoordinator({
    required this.backend,
    required this.platformIo,
    required this.enablePeriodicRefresh,
    required this.wifiSettleDelay,
    required this.isAutoSyncEnabled,
    required this.isInitializing,
    required this.isUiIdleForLocalPoll,
    required this.hasLiveTransferActivity,
    required this.hasActiveMigrationOrRefresh,
    required this.hasActiveOutgoingContracts,
    required this.isActivelyTransferring,
    this.isDirectLinkActive = _alwaysFalse,
    required this.firstActiveMigration,
    required this.onPollLocalState,
    required this.onPollActiveTransfers,
    required this.onPollMigrationsAndRefreshes,
    required this.onRunAutoSyncTick,
    required this.onForegroundResumed,
    required this.onWifiLost,
    required this.onWifiConnected,
  });

  Duration get currentAutoSyncBackoff {
    final idx = consecutiveBackgroundSyncFailures.clamp(
      0,
      autoSyncBackoffSteps.length - 1,
    );
    return autoSyncBackoffSteps[idx];
  }

  bool get hasActivePollTimer => _pollTimer?.isActive ?? false;
  bool get hasActiveLiveTransferTimer => _liveTransferTimer?.isActive ?? false;

  void startAfterInitialize() {
    if (!enablePeriodicRefresh || disposed) return;
    _wifiEventSub?.cancel();
    _wifiEventSub = platformIo.androidWifiEvents().listen((event) {
      if (event == 'wifi_connected' || event == 'wifi_available') {
        onWifiConnected();
      } else if (event == 'wifi_lost') {
        onWifiLost();
      }
    });
    startForegroundTimers();
    configureAutoSyncScheduler();
  }

  void startForegroundTimers() {
    _pollTimer?.cancel();
    _pollTimer = null;
    _liveTransferTimer?.cancel();
    _liveTransferTimer = null;
    if (!enablePeriodicRefresh || !isAppForeground || disposed) return;
    _pollTimer = Timer.periodic(const Duration(seconds: 8), (_) {
      if (isAppForeground && isUiIdleForLocalPoll()) {
        onPollLocalState();
      }
    });
    scheduleLiveTransferPoller();
  }

  void scheduleLiveTransferPoller() {
    _liveTransferTimer?.cancel();
    _liveTransferTimer = null;
    if (!enablePeriodicRefresh || !isAppForeground || disposed) return;
    final interval = hasLiveTransferActivity()
        ? const Duration(milliseconds: 500)
        : const Duration(milliseconds: 1800);
    _liveTransferTimer = Timer(interval, () async {
      if (!isAppForeground || disposed) return;
      await onPollActiveTransfers();
      if (isAppForeground && !disposed) {
        scheduleLiveTransferPoller();
      }
    });
  }

  void setAppForeground(bool isForeground) {
    final wasForeground = isAppForeground;
    isAppForeground = isForeground;
    if (!isForeground) {
      _pollTimer?.cancel();
      _pollTimer = null;
      _liveTransferTimer?.cancel();
      _liveTransferTimer = null;
      _migrationPollTimer?.cancel();
      _migrationPollTimer = null;
      unawaited(setForegroundDiscoveryResponder(false));
      return;
    }

    resetPeerBackoff();
    unawaited(setForegroundDiscoveryResponder(true));
    if (enablePeriodicRefresh) {
      startForegroundTimers();
    }
    syncMigrationPollingTimer();
    if (!wasForeground && !isInitializing() && !disposed) {
      unawaited(onForegroundResumed());
    }
  }

  void resetPeerBackoff() {
    final wasBackedOff = consecutiveBackgroundSyncFailures > 0;
    consecutiveBackgroundSyncFailures = 0;
    if (wasBackedOff && enablePeriodicRefresh && isAutoSyncEnabled() && !disposed) {
      configureAutoSyncScheduler();
    }
  }

  void recordBackgroundSyncOutcome({
    required bool hadFailure,
    required bool hadAnyAttempt,
  }) {
    if (hadFailure) {
      consecutiveBackgroundSyncFailures =
          (consecutiveBackgroundSyncFailures + 1).clamp(
        0,
        autoSyncBackoffSteps.length - 1,
      );
    } else if (hadAnyAttempt) {
      consecutiveBackgroundSyncFailures = 0;
    }
  }

  void configureAutoSyncScheduler() {
    _autoSyncTimer?.cancel();
    _autoSyncTimer = null;
    if (!enablePeriodicRefresh || disposed) return;
    if (isAutoSyncEnabled()) {
      _autoSyncTimer = Timer(currentAutoSyncBackoff, () async {
        await onRunAutoSyncTick();
        if (!disposed && isAutoSyncEnabled() && enablePeriodicRefresh) {
          configureAutoSyncScheduler();
        }
      });
    }
    updateAndroidBackgroundService();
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

  void syncMigrationPollingTimer() {
    if (disposed || !hasActiveMigrationOrRefresh()) {
      cancelMigrationPollTimer();
      if (!disposed) {
        unawaited(updateAndroidBackgroundService());
      }
      return;
    }
    unawaited(updateAndroidBackgroundService());
    if (!isAppForeground) {
      cancelMigrationPollTimer();
      return;
    }
    _migrationPollTimer ??= Timer.periodic(
      const Duration(milliseconds: 500),
      (_) => unawaited(onPollMigrationsAndRefreshes()),
    );
  }

  void cancelMigrationPollTimer() {
    _migrationPollTimer?.cancel();
    _migrationPollTimer = null;
  }

  static bool _alwaysFalse() => false;

  Future<void> updateAndroidBackgroundService({
    String? activeStatus,
    bool? highPowerOverride,
  }) async {
    if (!enablePeriodicRefresh) return;
    final activeMig = firstActiveMigration();
    final hasActiveMigration = activeMig != null;
    final directActive = isDirectLinkActive();
    final highPower = highPowerOverride ?? (highPowerUploadActive || hasActiveMigration);
    final shouldKeepAlive = highPower ||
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
            : (highPower
                ? 'Syncing files over Wi-Fi…'
                : 'Waiting for Wi-Fi (low power)');
    await platformIo.setAndroidBackgroundSyncService(
      active: shouldKeepAlive,
      highPower: highPower,
      statusText: activeStatus ?? defaultStatus,
    );
  }

  void dispose() {
    disposed = true;
    _pollTimer?.cancel();
    _pollTimer = null;
    _liveTransferTimer?.cancel();
    _liveTransferTimer = null;
    _migrationPollTimer?.cancel();
    _migrationPollTimer = null;
    _autoSyncTimer?.cancel();
    _autoSyncTimer = null;
    _wifiEventSub?.cancel();
    _wifiEventSub = null;
  }
}
