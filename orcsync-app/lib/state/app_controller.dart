import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart' show ThemeMode;

import '../backend/desktop_ipc_backend.dart';
import '../backend/generated/orcsync_api_client.g.dart';
import '../backend/orcsync_backend.dart';
import '../models/orcsync_models.dart';
import '../models/pairing_invite_codec.dart';
import '../services/app_log_store.dart';
import '../services/contract_suggestion_cache.dart';
import '../services/platform_io_service.dart';
import '../services/wifi_direct_service.dart';
import '../utils/destination_options_builder.dart';
import '../utils/folder_display_utils.dart';
import 'sync_lifecycle_coordinator.dart';

class DirectLinkSecurityException implements Exception {
  final String message;
  const DirectLinkSecurityException(this.message);

  @override
  String toString() => message;
}

class DirectLinkJoinResult {
  final bool alreadyTrusted;
  final String peerDeviceId;
  final String peerDisplayName;
  final OutboundPairingSessionModel? pendingPairingSession;
  final String? hostIp;
  final int peerPort;
  final String? directSsid;
  final String? directPassphrase;

  const DirectLinkJoinResult({
    required this.alreadyTrusted,
    required this.peerDeviceId,
    required this.peerDisplayName,
    this.pendingPairingSession,
    this.hostIp,
    this.peerPort = 49210,
    this.directSsid,
    this.directPassphrase,
  });
}

class SyncRunResult {
  final int scannedFiles;
  final int newlyCaptured;
  final int deliveriesCommitted;
  final int bytesSent;

  const SyncRunResult({
    required this.scannedFiles,
    required this.newlyCaptured,
    required this.deliveriesCommitted,
    required this.bytesSent,
  });
}

class RoutingPreviewResult {
  final String outcome;
  final String? routedPath;
  final String explanation;
  final bool usedFallback;

  const RoutingPreviewResult({
    required this.outcome,
    this.routedPath,
    required this.explanation,
    this.usedFallback = false,
  });
}

enum FolderOverlapSeverity { none, crossPeerRelay, samePeerConflict }

class FolderOverlapCheckResult {
  final FolderOverlapSeverity severity;
  final String? conflictingSyncLabel;
  final String? otherPeerName;

  const FolderOverlapCheckResult.none()
      : severity = FolderOverlapSeverity.none,
        conflictingSyncLabel = null,
        otherPeerName = null;

  const FolderOverlapCheckResult.samePeerConflict({
    required this.conflictingSyncLabel,
    required this.otherPeerName,
  }) : severity = FolderOverlapSeverity.samePeerConflict;

  const FolderOverlapCheckResult.crossPeerRelay({
    required this.conflictingSyncLabel,
    required this.otherPeerName,
  }) : severity = FolderOverlapSeverity.crossPeerRelay;

  bool get isBlockingConflict =>
      severity == FolderOverlapSeverity.samePeerConflict;
  bool get isCrossPeerRelay => severity == FolderOverlapSeverity.crossPeerRelay;
}

/// Central state coordinator for the Orcsync App (spec/app.md).
class AppController extends ChangeNotifier {
  final OrcsyncBackend backend;
  late final OrcsyncApiClient api = OrcsyncApiClient(backend);
  final PlatformIoService platformIo;
  final WifiDirectService wifiDirect;
  final AppLogStore logStore;
  late final ContractSuggestionCache suggestionCache;
  final bool enablePeriodicRefresh;
  final Duration directLinkIdleTimeout;

  bool isInitializing = true;
  bool isRefreshing = false;
  FriendlyError? startupError;
  FriendlyError? bannerError;

  NodeDiagnostics? diagnostics;
  PairingOfferModel? myPairingOffer;
  List<TrustedPeerModel> peers = const [];
  List<DiscoveredPeerModel> discoveredPeers = const [];
  List<PendingPairingRequestModel> pendingPairingRequests = const [];
  List<SourceCollectionModel> collections = const [];
  List<ContractModel> contracts = const [];
  List<ArchiveEntryModel> archiveEntries = const [];
  List<ReceivedDestinationSummaryModel> receivedDestinations = const [];
  List<FileTypeMappingModel> fileTypeMappings = const [];
  List<OrganizationPresetModel> organizationPresets = const [];

  // Persistent cursor-paginated Sync Feed state (ADR-0006 D5, ADR-0007 D3)
  List<SyncFeedEventModel> feedEvents = const [];
  int? feedNextBeforeSeq;
  bool feedHasMore = false;
  bool isLoadingFeed = false;
  bool isLoadingMoreFeed = false;
  int openFeedAttentionCount = 0;
  SyncFeedFilterDto activeFeedFilter = SyncFeedFilterDto.all;
  bool _feedLoadedOnce = false;

  final Set<String> syncingContractKeys = {};
  final Map<String, String> syncStatusByContractKey = {};
  final Map<String, ActiveTransferModel> activeTransfersByContractKey = {};
  final Map<String, ContractMigrationStatusModel> migrationStatusByContractId = {};
  final Map<String, ContractRefreshStatusModel> refreshStatusByContractId = {};
  final Map<String, PeerReachabilityInfo> peerReachabilityById = {};
  Set<String> peerIdsWithDirectCredentials = const {};
  final Map<String, String> _directLinkEndpointsByPeerId = {};
  final Set<String> _coreEphemeralPeerIds = {};
  final Map<String, String> _knownContractBindings = {};
  final Map<String, DateTime> _lastUdpTriggeredProbeAt = {};
  final Set<String> _loggedUdpFirewallHintPeers = {};
  bool isSyncingAll = false;
  bool isDiscoveringPeers = false;
  bool isRefreshingPeerReachability = false;
  int _activeReachabilityProbes = 0;

  /// True whenever a background/manual refresh, peer probe, discovery burst,
  /// or active sync is running — shown subtly in the top-right AppBar loader.
  bool get hasTopBarActivity =>
      isRefreshing ||
      isRefreshingPeerReachability ||
      _activeReachabilityProbes > 0 ||
      isDiscoveringPeers ||
      isSyncingAll ||
      syncingContractKeys.isNotEmpty ||
      activeTransfersByContractKey.isNotEmpty;
  bool isIgnoringBatteryOptimizations = true;
  bool autoSyncEnabled = true;
  ThemeMode themeMode = ThemeMode.dark;
  int? fixedPeerPort;

  // Android Wi-Fi Direct ("Direct Link") runtime state (ADR-0005 D2–D6)
  WifiDirectState directLinkState = const WifiDirectState.idle();
  String? directLinkPeerId;
  String? directLinkPeerName;
  String? directLinkQrPayload;
  String? directLinkStatusMessage;
  bool isDirectLinkBusy = false;
  StreamSubscription<WifiDirectState>? _directLinkEventSub;
  Timer? _directLinkIdleTimer;

  static const List<Duration> autoSyncBackoffSteps =
      SyncLifecycleCoordinator.autoSyncBackoffSteps;

  @visibleForTesting
  final Duration wifiSettleDelay;
  @visibleForTesting
  final bool enableStartupFolderPrompt;
  bool _dismissedStartupFolderPrompt = false;
  bool _isQuittingDesktopApp = false;
  static const MethodChannel _desktopTrayChannel =
      MethodChannel('com.orcsync.app/desktop_tray');
  int _lastRuntimeLogSeq = 0;
  int _lastAuditSeq = 0;
  bool _autoSyncRunning = false;
  bool _pollingTransfers = false;
  bool _pollingMigrations = false;
  bool _hadActiveDownloads = false;
  bool _isSyncingControlPlane = false;
  Future<void>? _activeRefreshFuture;
  bool _pendingForceRefresh = false;
  final Set<String> _syncedCleanContractKeys = {};
  final Map<String, ({bool readyToConfirm, String? pendingTemplate, String? sharedPreview})>
      _remoteContractHints = {};
  final Map<String, String> _optimisticContractStates = {};
  final Map<String, Future<void>> _pendingContractToggleOps = {};
  late final SyncLifecycleCoordinator _lifecycle;

  bool get _disposed => _lifecycle.disposed;
  bool get _isAppForeground => _lifecycle.isAppForeground;

  AppController({
    required this.backend,
    PlatformIoService? platformIo,
    WifiDirectService? wifiDirect,
    AppLogStore? logStore,
    ContractSuggestionCache? suggestionCache,
    this.enablePeriodicRefresh = true,
    bool? enableStartupFolderPrompt,
    @visibleForTesting this.wifiSettleDelay = const Duration(milliseconds: 1200),
    @visibleForTesting this.directLinkIdleTimeout = const Duration(minutes: 10),
  })  : platformIo = platformIo ?? PlatformIoService(),
        wifiDirect = wifiDirect ?? WifiDirectService(),
        logStore = logStore ?? AppLogStore(),
        enableStartupFolderPrompt =
            enableStartupFolderPrompt ?? Platform.isAndroid {
    this.suggestionCache = suggestionCache ??
        ContractSuggestionCache(
          storageFile: backend.dataDir.isNotEmpty
              ? File(joinLocalFolder(backend.dataDir, 'contract_suggestions.json'))
              : null,
        );
    _lifecycle = SyncLifecycleCoordinator(
      backend: backend,
      platformIo: this.platformIo,
      enablePeriodicRefresh: enablePeriodicRefresh,
      wifiSettleDelay: wifiSettleDelay,
      isAutoSyncEnabled: () => autoSyncEnabled,
      isInitializing: () => isInitializing,
      isUiIdleForLocalPoll: () =>
          !isRefreshing && !isSyncingAll && syncingContractKeys.isEmpty,
      hasLiveTransferActivity: () =>
          activeTransfersByContractKey.isNotEmpty || syncingContractKeys.isNotEmpty,
      hasActiveMigrationOrRefresh: () => hasActiveMigrationOrRefresh,
      hasActiveOutgoingContracts: () => activeOutgoingContracts.isNotEmpty,
      isActivelyTransferring: () => syncingContractKeys.isNotEmpty || isSyncingAll,
      isDirectLinkActive: () => isDirectLinkActive,
      firstActiveMigration: () {
        for (final m in migrationStatusByContractId.values) {
          if (m.isActive) return m;
        }
        return null;
      },
      onPollLocalState: () => refreshLocalState(silent: true),
      onPollActiveTransfers: pollActiveTransfers,
      onPollMigrationsAndRefreshes: _pollActiveMigrationsAndRefreshes,
      onRunAutoSyncTick: _runBackgroundAutoSyncTick,
      onForegroundResumed: () async {
        await refreshAll(silent: true);
        unawaited(refreshPeerReachability());
      },
      onWifiLost: _onWifiLost,
      onWifiConnected: _onWifiConnected,
    );
  }

  bool get isAppForeground => _lifecycle.isAppForeground;
  int get consecutiveBackgroundSyncFailures =>
      _lifecycle.consecutiveBackgroundSyncFailures;
  Duration get currentAutoSyncBackoff => _lifecycle.currentAutoSyncBackoff;

  @visibleForTesting
  bool get hasActivePollTimer => _lifecycle.hasActivePollTimer;

  @visibleForTesting
  bool get hasActiveLiveTransferTimer => _lifecycle.hasActiveLiveTransferTimer;

  @visibleForTesting
  bool get isHighPowerUploadActive => _lifecycle.highPowerUploadActive;

  String get myDeviceId => diagnostics?.deviceId ?? '';
  String get myDisplayName => diagnostics?.displayName ?? 'This Device';

  List<TrustedPeerModel> get activePeers =>
      peers.where((p) => !p.revoked).toList(growable: false);

  /// Returns live reachability metadata for [peer] (always non-null).
  PeerReachabilityInfo peerReachabilityFor(TrustedPeerModel peer) {
    if (peer.revoked) {
      return const PeerReachabilityInfo(
        state: PeerReachabilityState.revoked,
        hasDirectCredentials: false,
      );
    }
    final hasCreds = peerIdsWithDirectCredentials.contains(peer.deviceId);
    final existing = peerReachabilityById[peer.deviceId];
    final directEndpoint = _directLinkEndpointsByPeerId[peer.deviceId];
    if (directEndpoint != null) {
      return (existing ??
              PeerReachabilityInfo(
                state: PeerReachabilityState.directLink,
                activeEndpoint: directEndpoint,
                hasDirectCredentials: hasCreds,
              ))
          .copyWith(
        state: PeerReachabilityState.directLink,
        activeEndpoint: directEndpoint,
        hasDirectCredentials: hasCreds,
      );
    }
    if (existing != null) {
      return existing.copyWith(
        activeEndpoint: existing.activeEndpoint ?? peer.endpointAddr,
        hasDirectCredentials: hasCreds,
      );
    }
    return PeerReachabilityInfo(
      state: PeerReachabilityState.offline,
      activeEndpoint: peer.endpointAddr,
      hasDirectCredentials: hasCreds,
    );
  }

  /// Convenience lookup by device ID (returns null if peer is unknown).
  PeerReachabilityInfo? peerReachabilityByDeviceId(String peerDeviceId) {
    for (final p in peers) {
      if (p.deviceId == peerDeviceId) {
        return peerReachabilityFor(p);
      }
    }
    return peerReachabilityById[peerDeviceId];
  }

  /// Marks or clears an active Direct Link transport override for [peerDeviceId].
  void setPeerDirectLinkReachability(
    String peerDeviceId, {
    required bool active,
    String? activeEndpoint,
  }) {
    if (_disposed) return;
    if (active) {
      final ep = (activeEndpoint?.trim().isNotEmpty ?? false)
          ? activeEndpoint!.trim()
          : '192.168.49.1:49210';
      _directLinkEndpointsByPeerId[peerDeviceId] = ep;
      final prev = peerReachabilityById[peerDeviceId];
      peerReachabilityById[peerDeviceId] = (prev ??
              PeerReachabilityInfo(
                state: PeerReachabilityState.directLink,
                hasDirectCredentials:
                    peerIdsWithDirectCredentials.contains(peerDeviceId),
              ))
          .copyWith(
        state: PeerReachabilityState.directLink,
        activeEndpoint: ep,
        lastCheckedAt: DateTime.now().toUtc(),
        hasDirectCredentials:
            peerIdsWithDirectCredentials.contains(peerDeviceId),
      );
    } else {
      final removed = _directLinkEndpointsByPeerId.remove(peerDeviceId);
      if (removed != null) {
        final prev = peerReachabilityById[peerDeviceId];
        if (prev != null && prev.state == PeerReachabilityState.directLink) {
          peerReachabilityById[peerDeviceId] = prev.copyWith(
            state: PeerReachabilityState.offline,
            clearActiveEndpoint: true,
            lastCheckedAt: DateTime.now().toUtc(),
          );
        }
      }
    }
    notifyListeners();
  }

  void clearAllDirectLinkReachability() {
    if (_directLinkEndpointsByPeerId.isEmpty && _coreEphemeralPeerIds.isEmpty) {
      return;
    }
    final ids = List<String>.of(_directLinkEndpointsByPeerId.keys);
    _directLinkEndpointsByPeerId.clear();
    _coreEphemeralPeerIds.clear();
    for (final id in ids) {
      final prev = peerReachabilityById[id];
      if (prev != null && prev.state == PeerReachabilityState.directLink) {
        peerReachabilityById[id] = prev.copyWith(
          state: PeerReachabilityState.offline,
          clearActiveEndpoint: true,
          lastCheckedAt: DateTime.now().toUtc(),
        );
      }
    }
    if (!_disposed) notifyListeners();
  }

  bool _recordPeerReachable(
    String peerDeviceId, {
    int? availableCapacityBytes,
    String? activeEndpoint,
  }) {
    final isRevoked =
        peers.any((p) => p.deviceId == peerDeviceId && p.revoked);
    if (isRevoked) return false;
    _loggedUdpFirewallHintPeers.remove(peerDeviceId);
    final directEp = _directLinkEndpointsByPeerId[peerDeviceId];
    final nextState = directEp != null
        ? PeerReachabilityState.directLink
        : PeerReachabilityState.onlineWifi;
    final prev = peerReachabilityById[peerDeviceId];
    final next = PeerReachabilityInfo(
      state: nextState,
      availableCapacityBytes:
          availableCapacityBytes ?? prev?.availableCapacityBytes,
      lastCheckedAt: DateTime.now().toUtc(),
      activeEndpoint: directEp ?? activeEndpoint ?? prev?.activeEndpoint,
      hasDirectCredentials:
          peerIdsWithDirectCredentials.contains(peerDeviceId),
      lastUdpBeaconAt: prev?.lastUdpBeaconAt,
      lastUdpEndpoint: prev?.lastUdpEndpoint,
    );
    final changed = prev == null ||
        prev.state != next.state ||
        prev.availableCapacityBytes != next.availableCapacityBytes ||
        prev.activeEndpoint != next.activeEndpoint ||
        prev.hasDirectCredentials != next.hasDirectCredentials;
    peerReachabilityById[peerDeviceId] = next;
    return changed;
  }

  bool _recordPeerOffline(String peerDeviceId) {
    final isRevoked =
        peers.any((p) => p.deviceId == peerDeviceId && p.revoked);
    if (isRevoked) return false;
    if (_directLinkEndpointsByPeerId.containsKey(peerDeviceId)) {
      return false;
    }
    final prev = peerReachabilityById[peerDeviceId];
    final next = PeerReachabilityInfo(
      state: PeerReachabilityState.offline,
      availableCapacityBytes: null,
      lastCheckedAt: DateTime.now().toUtc(),
      activeEndpoint: prev?.activeEndpoint,
      hasDirectCredentials:
          peerIdsWithDirectCredentials.contains(peerDeviceId),
      lastUdpBeaconAt: prev?.lastUdpBeaconAt,
      lastUdpEndpoint: prev?.lastUdpEndpoint,
    );
    if (next.udpHeardRecently &&
        _loggedUdpFirewallHintPeers.add(peerDeviceId)) {
      final ep = next.lastUdpEndpoint ?? next.activeEndpoint ?? 'LAN';
      logStore.addAppLog(
        LogLevel.warn,
        'network',
        'Heard UDP beacon from ${peerNameFor(peerDeviceId)} ($ep), but mTLS TCP connection failed — check firewall on the other device.',
      );
    }
    final changed = prev == null ||
        prev.state != next.state ||
        prev.availableCapacityBytes != next.availableCapacityBytes ||
        prev.hasDirectCredentials != next.hasDirectCredentials;
    peerReachabilityById[peerDeviceId] = next;
    return changed;
  }

  /// Records a UDP 42024 beacon sighting/endpoint hint WITHOUT promoting an offline peer to
  /// `onlineWifi` (green). Actual mTLS TCP reachability must be verified before marking Online,
  /// preventing blinking when a peer's outbound UDP reaches us while its inbound TCP port is blocked.
  bool _recordPeerUdpHint(
    String peerDeviceId, {
    required String endpointAddr,
    DateTime? observedAt,
  }) {
    final isRevoked =
        peers.any((p) => p.deviceId == peerDeviceId && p.revoked);
    if (isRevoked) return false;
    final hasCreds = peerIdsWithDirectCredentials.contains(peerDeviceId);
    final prev = peerReachabilityById[peerDeviceId];
    final isDirect = _directLinkEndpointsByPeerId.containsKey(peerDeviceId);
    final cleanEndpoint = endpointAddr.trim();
    final nextBeaconAt = observedAt ?? prev?.lastUdpBeaconAt;
    final next = (prev ??
            PeerReachabilityInfo(
              state: isDirect
                  ? PeerReachabilityState.directLink
                  : PeerReachabilityState.offline,
              hasDirectCredentials: hasCreds,
            ))
        .copyWith(
      activeEndpoint: isDirect
          ? _directLinkEndpointsByPeerId[peerDeviceId]
          : (cleanEndpoint.isNotEmpty ? cleanEndpoint : prev?.activeEndpoint),
      hasDirectCredentials: hasCreds,
      lastUdpBeaconAt: nextBeaconAt,
      lastUdpEndpoint:
          cleanEndpoint.isNotEmpty ? cleanEndpoint : prev?.lastUdpEndpoint,
    );
    final changed = prev == null ||
        prev.activeEndpoint != next.activeEndpoint ||
        prev.lastUdpBeaconAt != next.lastUdpBeaconAt ||
        prev.lastUdpEndpoint != next.lastUdpEndpoint;
    peerReachabilityById[peerDeviceId] = next;
    return changed;
  }

  void _syncReachabilityMetadataFromLocalState() {
    final knownIds = peers.map((p) => p.deviceId).toSet();
    peerReachabilityById.removeWhere((id, _) => !knownIds.contains(id));
    _directLinkEndpointsByPeerId.removeWhere((id, _) => !knownIds.contains(id));
    _lastUdpTriggeredProbeAt.removeWhere((id, _) => !knownIds.contains(id));
    _loggedUdpFirewallHintPeers.removeWhere((id) => !knownIds.contains(id));

    for (final peer in peers) {
      if (peer.revoked) {
        _directLinkEndpointsByPeerId.remove(peer.deviceId);
        peerReachabilityById[peer.deviceId] = const PeerReachabilityInfo(
          state: PeerReachabilityState.revoked,
          hasDirectCredentials: false,
        );
        continue;
      }
      final hasCreds = peerIdsWithDirectCredentials.contains(peer.deviceId);
      final prev = peerReachabilityById[peer.deviceId];
      if (_directLinkEndpointsByPeerId.containsKey(peer.deviceId)) {
        peerReachabilityById[peer.deviceId] = (prev ??
                PeerReachabilityInfo(
                  state: PeerReachabilityState.directLink,
                  hasDirectCredentials: hasCreds,
                ))
            .copyWith(
          state: PeerReachabilityState.directLink,
          activeEndpoint: _directLinkEndpointsByPeerId[peer.deviceId],
          hasDirectCredentials: hasCreds,
        );
      } else if (prev != null) {
        peerReachabilityById[peer.deviceId] = prev.copyWith(
          activeEndpoint: peer.endpointAddr ?? prev.activeEndpoint,
          hasDirectCredentials: hasCreds,
        );
      }
    }

    // Record recent UDP 42024 beacon hints and, only for a genuinely newer beacon
    // on a currently-offline peer, schedule a single foreground mTLS probe rather than
    // blindly blinking the peer green before TCP/mTLS is verified.
    final now = DateTime.now().toUtc();
    for (final beacon in discoveredPeers) {
      final match = peers.where((p) => p.deviceId == beacon.deviceId);
      if (match.isEmpty || match.first.revoked) continue;
      final observedRaw = beacon.observedAt;
      final observed = observedRaw != null ? DateTime.tryParse(observedRaw)?.toUtc() : null;
      if (observed == null || now.difference(observed) > const Duration(seconds: 60)) {
        continue;
      }
      _recordPeerUdpHint(
        beacon.deviceId,
        endpointAddr: beacon.endpointAddr,
        observedAt: observed,
      );
      final prev = peerReachabilityById[beacon.deviceId];
      final lastTriggered = _lastUdpTriggeredProbeAt[beacon.deviceId];
      final isOffline = prev == null || prev.state == PeerReachabilityState.offline;
      final newerThanCheck =
          prev?.lastCheckedAt == null || observed.isAfter(prev!.lastCheckedAt!);
      final newerThanTrigger =
          lastTriggered == null || observed.isAfter(lastTriggered);
      if (isOffline &&
          newerThanCheck &&
          newerThanTrigger &&
          _isAppForeground &&
          !isRefreshingPeerReachability &&
          !_isSyncingControlPlane) {
        _lastUdpTriggeredProbeAt[beacon.deviceId] = observed;
        unawaited(
          refreshPeerReachability(
            peerDeviceId: beacon.deviceId,
            discoverIfNeeded: false,
          ),
        );
      }
    }
  }

  /// Foreground-only live peer reachability probe (ADR-0005 D5).
  /// Strictly no-ops when the app is backgrounded so zero background battery is spent.
  Future<void> refreshPeerReachability({
    String? peerDeviceId,
    bool discoverIfNeeded = false,
  }) async {
    if (_disposed || !_isAppForeground) return;
    if (peerDeviceId == null && isRefreshingPeerReachability) return;

    final targets = peerDeviceId != null
        ? peers.where((p) => p.deviceId == peerDeviceId && !p.revoked).toList()
        : peers.where((p) => !p.revoked).toList();
    if (targets.isEmpty) return;

    if (peerDeviceId == null) {
      isRefreshingPeerReachability = true;
    }
    _activeReachabilityProbes++;
    if (!_disposed) notifyListeners();

    var stateChanged = false;
    final probeList = <TrustedPeerModel>[];
    for (final peer in targets) {
      final hasEndpoint = (peer.endpointAddr?.trim().isNotEmpty ?? false) ||
          _directLinkEndpointsByPeerId.containsKey(peer.deviceId);
      if (!hasEndpoint) {
        if (_recordPeerOffline(peer.deviceId)) stateChanged = true;
        continue;
      }
      // Keep each peer on its last known status instead of flashing "Checking…"
      // on every probe; top-bar loader communicates active probing subtly.
      probeList.add(peer);
    }
    if (stateChanged && !_disposed) notifyListeners();

    try {
      if (probeList.isEmpty) return;
      var retryableFailure = false;
      final failedPeers = <TrustedPeerModel>[];

      await Future.wait(
        probeList.map((peer) async {
          if (_disposed || !_isAppForeground) return;
          try {
            final resp = await api
                .queryPeerCapabilities(peerDeviceId: peer.deviceId)
                .timeout(const Duration(seconds: 4));
            if (_disposed) return;
            _recordPeerReachable(
              peer.deviceId,
              availableCapacityBytes:
                  resp.operationalStatus.availableCapacityBytes,
              activeEndpoint: _directLinkEndpointsByPeerId[peer.deviceId] ??
                  peer.endpointAddr,
            );
          } catch (e) {
            if (_disposed) return;
            if (discoverIfNeeded && _isRetryableNetworkError(e)) {
              retryableFailure = true;
              failedPeers.add(peer);
            } else {
              _recordPeerOffline(peer.deviceId);
            }
          }
        }),
      );

      if (retryableFailure &&
          discoverIfNeeded &&
          failedPeers.isNotEmpty &&
          !_disposed &&
          _isAppForeground) {
        await discoverLanPeers(
          reason: 'reachability_refresh',
          triggerRefresh: false,
        );
        await Future.wait(
          failedPeers.map((peer) async {
            if (_disposed || !_isAppForeground) return;
            try {
              final resp = await api
                  .queryPeerCapabilities(peerDeviceId: peer.deviceId)
                  .timeout(const Duration(seconds: 4));
              if (_disposed) return;
              _recordPeerReachable(
                peer.deviceId,
                availableCapacityBytes:
                    resp.operationalStatus.availableCapacityBytes,
                activeEndpoint: _directLinkEndpointsByPeerId[peer.deviceId] ??
                    peer.endpointAddr,
              );
            } catch (_) {
              if (!_disposed) _recordPeerOffline(peer.deviceId);
            }
          }),
        );
      }
    } finally {
      if (_activeReachabilityProbes > 0) _activeReachabilityProbes--;
      if (peerDeviceId == null) {
        isRefreshingPeerReachability = false;
      }
      if (!_disposed) notifyListeners();
    }
  }

  List<ContractModel> get incomingProposals => contracts
      .where((c) => c.isTargetFor(myDeviceId) && c.state == 'proposed')
      .toList(growable: false);

  List<ContractModel> get readyToActivateContracts => contracts
      .where((c) =>
          c.isSourceFor(myDeviceId) &&
          (c.state == 'needs_confirmation' ||
              (c.state == 'proposed' && c.targetApprovedReadyToConfirm)))
      .toList(growable: false);

  List<ContractModel> get activeOutgoingContracts => contracts
      .where((c) => c.isSourceFor(myDeviceId) && c.state == 'active')
      .toList(growable: false);

  /// Source folders currently used by at least one live (non-deletable) outgoing sync rule.
  List<SourceCollectionModel> get activeSourceCollections {
    final liveColIds = <String>{
      for (final c in contracts)
        if (c.isSourceFor(myDeviceId) &&
            !c.isDeletable &&
            c.localSourceCollectionId != null &&
            c.localSourceCollectionId!.isNotEmpty)
          c.localSourceCollectionId!,
    };
    final livePaths = <String>{
      for (final col in collections)
        if (liveColIds.contains(col.collectionId) &&
            (col.localPath?.trim().isNotEmpty ?? false))
          normalizeLocationKey(col.localPath!),
    };
    return collections.where((col) {
      if (liveColIds.contains(col.collectionId)) return true;
      final p = col.localPath?.trim() ?? '';
      return p.isNotEmpty && livePaths.contains(normalizeLocationKey(p));
    }).toList(growable: false);
  }

  /// Combined attention count for the center Sync tab badge (ADR-0007 D1/D3).
  int get syncAttentionCount {
    final proposalAndConfirmCount =
        incomingProposals.length + readyToActivateContracts.length;
    final missingCount = migrationStatusByContractId.values
        .where((m) => m.hasMissing)
        .length;
    final fallbackCount = proposalAndConfirmCount + missingCount;
    return openFeedAttentionCount > fallbackCount
        ? openFeedAttentionCount
        : fallbackCount;
  }

  /// Evaluates client-side folder overlap with existing non-terminal contracts
  /// for immediate inline UX feedback (core remains authoritative per ADR-0006 D4).
  FolderOverlapCheckResult checkFolderOverlap({
    required String folderPath,
    required String peerDeviceId,
    required bool isSending,
    String? excludeContractId,
  }) {
    final candidateKey = normalizeLocationKey(folderPath);
    if (candidateKey.isEmpty) return const FolderOverlapCheckResult.none();

    FolderOverlapCheckResult? relayMatch;

    for (final c in contracts) {
      if (excludeContractId != null && c.contractId == excludeContractId) {
        continue;
      }
      if (c.state == 'revoked' || c.state == 'rejected' || c.state == 'expired') {
        continue;
      }

      final bool otherIsReceiving = c.isTargetFor(myDeviceId);
      final bool otherIsSending = c.isSourceFor(myDeviceId);

      // Same-peer cycle exists only between opposite directions (sending <-> receiving).
      if (isSending && !otherIsReceiving) continue;
      if (!isSending && !otherIsSending) continue;

      String? otherRoot;
      if (otherIsReceiving) {
        otherRoot = c.localTargetArchiveRoot ??
            c.localPolicy?.destinationRoot ??
            diagnostics?.effectiveDefaultDestinationRoot;
      } else {
        final colId = c.localSourceCollectionId;
        if (colId != null) {
          for (final col in collections) {
            if (col.collectionId == colId) {
              otherRoot = col.localPath;
              break;
            }
          }
        }
      }

      if (otherRoot == null || otherRoot.trim().isEmpty) continue;
      final otherKey = normalizeLocationKey(otherRoot);
      if (!_locationKeysOverlap(candidateKey, otherKey)) continue;

      final otherPeerId = otherIsReceiving ? c.sourceDeviceId : c.targetDeviceId;
      if (otherPeerId == peerDeviceId) {
        return FolderOverlapCheckResult.samePeerConflict(
          conflictingSyncLabel: c.mappingLabel,
          otherPeerName: peerNameFor(otherPeerId),
        );
      } else if (isSending && otherIsReceiving) {
        relayMatch ??= FolderOverlapCheckResult.crossPeerRelay(
          conflictingSyncLabel: c.mappingLabel,
          otherPeerName: peerNameFor(otherPeerId),
        );
      }
    }

    return relayMatch ?? const FolderOverlapCheckResult.none();
  }

  static bool _locationKeysOverlap(String keyA, String keyB) {
    if (keyA.isEmpty || keyB.isEmpty) return false;
    if (keyA == keyB) return true;
    // Handle SAF keys formatted as saf://<authority>/<docId> or POSIX paths.
    if (keyA.startsWith('saf://') || keyB.startsWith('saf://')) {
      if (!keyA.startsWith('saf://') || !keyB.startsWith('saf://')) {
        return false;
      }
      return keyA.startsWith('$keyB/') ||
          keyB.startsWith('$keyA/') ||
          (keyA.endsWith(':') && keyB.startsWith(keyA)) ||
          (keyB.endsWith(':') && keyA.startsWith(keyB));
    }
    return keyA.startsWith('$keyB/') || keyB.startsWith('$keyA/');
  }

  String peerNameFor(String deviceId) {
    if (deviceId == myDeviceId) return myDisplayName;
    for (final p in peers) {
      if (p.deviceId == deviceId) return p.effectiveDisplayName;
    }
    return deviceId.length > 12 ? '${deviceId.substring(0, 12)}…' : deviceId;
  }

  String collectionNameFor(String? collectionId) {
    if (collectionId == null) return 'Folder';
    for (final c in collections) {
      if (c.collectionId == collectionId) return c.label;
    }
    return 'Folder';
  }

  /// Whether this device requires Android SAF `content://` destinations (never app-private storage).
  bool get requireSafTargetsOnly =>
      diagnostics?.requireSafTargetsOnly ?? Platform.isAndroid;

  bool get shouldPromptStartupSaveFolder =>
      enableStartupFolderPrompt &&
      !_dismissedStartupFolderPrompt &&
      !isInitializing &&
      startupError == null &&
      requireSafTargetsOnly &&
      diagnostics != null &&
      (!diagnostics!.defaultDestinationIsConfigured ||
          diagnostics!.defaultDestinationIsAppPrivate);

  void dismissStartupFolderPrompt() {
    _dismissedStartupFolderPrompt = true;
  }

  /// Returns deduplicated, smartly disambiguated save destination options for
  /// dropdowns and folder pickers across the app.
  List<FolderDestinationOption> saveDestinationOptions({
    String? currentDestination,
    String? suggestedDefault,
  }) =>
      buildSaveDestinationOptions(
        requireSafTargetsOnly: requireSafTargetsOnly,
        myDeviceId: myDeviceId,
        receivedDestinations: receivedDestinations,
        suggestionCache: suggestionCache,
        organizationPresets: organizationPresets,
        contracts: contracts,
        effectiveDefaultDestinationRoot: diagnostics?.effectiveDefaultDestinationRoot,
        currentDestination: currentDestination,
        suggestedDefault: suggestedDefault,
      );

  static List<SourceCollectionModel> deduplicateSourceCollections(
    List<SourceCollectionModel> rawCollections, {
    Set<String> liveBoundCollectionIds = const {},
  }) =>
      deduplicateSourceCollectionsHelper(
        rawCollections,
        liveBoundCollectionIds: liveBoundCollectionIds,
      );

  static List<ReceivedDestinationSummaryModel> deduplicateReceivedDestinations(
    List<ReceivedDestinationSummaryModel> rawItems,
  ) =>
      deduplicateReceivedDestinationsHelper(rawItems);

  Future<void> initialize() async {
    isInitializing = true;
    startupError = null;
    notifyListeners();

    try {
      if (Platform.isWindows) {
        try {
          _desktopTrayChannel.setMethodCallHandler((call) async {
            if (call.method == 'requestQuit') {
              await quitDesktopApplication();
            }
          });
        } catch (_) {}
      }
      logStore.addAppLog(LogLevel.info, 'app', 'Starting ORCSync (${backend.backendLabel})…');
      await backend.initialize(fixedPeerPort: fixedPeerPort);
      await _loadLocalSettings();
      await suggestionCache.loadFromDisk();
      isIgnoringBatteryOptimizations = await platformIo.isIgnoringBatteryOptimizations();
      // Local-first startup: load SQLite/local state ONLY so UI becomes interactive in <150ms
      // even when offline or after switching to a Wi-Fi AP where peers are unreachable.
      await refreshLocalState();
      logStore.addAppLog(
        LogLevel.info,
        'app',
        'Connected as ${diagnostics?.displayName} (${diagnostics?.peerListenAddr ?? "offline"})',
      );
      if (enablePeriodicRefresh) {
        _lifecycle.startAfterInitialize();
      }
    } catch (e) {
      startupError = ErrorTranslator.translate(e);
      logStore.addAppLog(LogLevel.error, 'app', 'Startup failed: $e');
    } finally {
      isInitializing = false;
      if (!_disposed) notifyListeners();
    }

    // Launch remote peer control-plane sync & startup discovery AFTER the UI is interactive.
    if (startupError == null && !_disposed) {
      unawaited(syncPeerControlPlane());
      if (enablePeriodicRefresh) {
        unawaited(_onStartupDiscoveryAndSync());
      }
    }
  }

  /// Updates app lifecycle state (called from [HomeShell.didChangeAppLifecycleState]).
  /// Pauses UI polling timers completely while backgrounded to save battery, and restarts
  /// them with a fresh refresh + backoff reset when returning to foreground.
  void setAppForeground(bool isForeground) =>
      _lifecycle.setAppForeground(isForeground);

  /// Resets background exponential backoff so the next check/sync runs promptly.
  void resetPeerBackoff() => _lifecycle.resetPeerBackoff();

  Future<void> _loadLocalSettings() async {
    if (backend.dataDir.isEmpty) return;
    final f = File(joinLocalFolder(backend.dataDir, 'app_prefs.json'));
    if (await f.exists()) {
      try {
        final raw = jsonDecode(await f.readAsString()) as Map<String, dynamic>;
        fixedPeerPort = (raw['fixed_peer_port'] as num?)?.toInt();
        if (raw['auto_sync_enabled'] is bool) {
          autoSyncEnabled = raw['auto_sync_enabled'] as bool;
        }
        final rawTheme = raw['theme_mode']?.toString();
        if (rawTheme == 'light') {
          themeMode = ThemeMode.light;
        } else if (rawTheme == 'system') {
          themeMode = ThemeMode.system;
        } else if (rawTheme == 'dark') {
          themeMode = ThemeMode.dark;
        }
      } catch (_) {}
    }
  }

  Future<void> _saveLocalSettings() async {
    if (backend.dataDir.isEmpty) return;
    try {
      final f = File(joinLocalFolder(backend.dataDir, 'app_prefs.json'));
      await f.parent.create(recursive: true);
      await f.writeAsString(jsonEncode({
        'fixed_peer_port': fixedPeerPort,
        'auto_sync_enabled': autoSyncEnabled,
        'theme_mode': switch (themeMode) {
          ThemeMode.light => 'light',
          ThemeMode.system => 'system',
          ThemeMode.dark => 'dark',
        },
      }));
    } catch (_) {}
  }

  Future<void> setThemeMode(ThemeMode mode) async {
    if (themeMode == mode) return;
    themeMode = mode;
    notifyListeners();
    await _saveLocalSettings();
  }

  void _configureAutoSyncScheduler() => _lifecycle.configureAutoSyncScheduler();

  Future<void> _onStartupDiscoveryAndSync() async {
    if (_disposed) return;
    if (Platform.isAndroid && _isAppForeground) {
      await setForegroundDiscoveryResponder(true);
    }
    await discoverLanPeers(reason: 'startup', triggerRefresh: false);
    if (_disposed) return;
    await refreshLocalState(silent: true);
    await syncPeerControlPlane();
    if (_disposed) return;
    if (autoSyncEnabled && activeOutgoingContracts.isNotEmpty) {
      await _runBackgroundAutoSyncTick();
    }
  }

  /// Android-only: enables a passive UDP 42024 responder + MulticastLock ONLY while the app UI
  /// is visible in the foreground so desktop peers can discover this phone immediately, then
  /// stops the responder and releases the lock the instant the app moves to background.
  Future<void> setForegroundDiscoveryResponder(bool active) =>
      _lifecycle.setForegroundDiscoveryResponder(active);

  void _onWifiLost() {
    if (_disposed) return;
    if (isDirectLinkActive) {
      logStore.addAppLog(
        LogLevel.info,
        'direct_link',
        'Ignoring regular Wi-Fi loss while Direct Link is active',
      );
      return;
    }
    logStore.addAppLog(
      LogLevel.warn,
      'network',
      'Wi-Fi lost — cancelling active transfers and releasing high-power locks',
    );
    unawaited(backend.cancelActiveTransfers());
    activeTransfersByContractKey.clear();
    for (final key in syncingContractKeys) {
      syncStatusByContractKey[key] = 'Waiting for Wi-Fi…';
    }
    for (final peer in peers) {
      if (!peer.revoked) {
        _recordPeerOffline(peer.deviceId);
      }
    }
    _lifecycle.highPowerUploadActive = false;
    unawaited(
      _updateAndroidBackgroundService(
        highPowerOverride: false,
        activeStatus: 'Waiting for Wi-Fi (low power)',
      ),
    );
    notifyListeners();
  }

  Future<void> _onWifiConnected() async {
    if (_disposed) return;
    resetPeerBackoff();
    logStore.addAppLog(
      LogLevel.info,
      'network',
      'Wi-Fi connected — discovering devices on UDP 42024…',
    );
    // Allow DHCP IPv4 address assignment to settle briefly before probing
    if (wifiSettleDelay > Duration.zero) {
      await Future<void>.delayed(wifiSettleDelay);
    }
    if (_disposed) return;
    await discoverLanPeers(reason: 'wifi_connected', triggerRefresh: false);
    if (_disposed) return;
    await refreshLocalState(silent: true);
    await syncPeerControlPlane(force: true);
    if (_disposed) return;
    if (autoSyncEnabled && activeOutgoingContracts.isNotEmpty) {
      await _runBackgroundAutoSyncTick();
    }
  }

  /// Runs a single bounded battery-friendly UDP 42024 discovery burst (only on startup,
  /// Wi-Fi connect, manual refresh, or unreachable-peer recovery).
  Future<int> discoverLanPeers({
    String reason = 'manual',
    bool triggerRefresh = true,
  }) async {
    if (isDiscoveringPeers) return 0;
    isDiscoveringPeers = true;
    notifyListeners();
    try {
      await platformIo.setAndroidMulticastLock(true);
      logStore.addAppLog(
        LogLevel.info,
        'discovery',
        'Scanning Wi-Fi for ORCSync devices on UDP 42024 ($reason)…',
      );
      final summary = await api.discoverLanPeers(
        timeoutMs: 1800,
        discoveryPort: 42024,
      );
      discoveredPeers = summary.peersDiscovered
          .map(DiscoveredPeerModel.fromDto)
          .toList(growable: false);
      for (final beacon in discoveredPeers) {
        final match = peers.where((p) => p.deviceId == beacon.deviceId);
        if (match.isNotEmpty && !match.first.revoked) {
          final observed = beacon.observedAt != null
              ? DateTime.tryParse(beacon.observedAt!)?.toUtc()
              : null;
          _recordPeerUdpHint(
            beacon.deviceId,
            endpointAddr: beacon.endpointAddr,
            observedAt: observed,
          );
        }
      }
      final updated = summary.trustedEndpointsUpdated;
      logStore.addAppLog(
        LogLevel.info,
        'discovery',
        'Found ${discoveredPeers.length} device(s) on Wi-Fi ($updated trusted address updated)',
      );
      if (triggerRefresh) {
        await refreshAll(silent: true);
      }
      return discoveredPeers.length;
    } catch (e) {
      logStore.addAppLog(LogLevel.warn, 'discovery', 'LAN discovery skipped: $e');
      return 0;
    } finally {
      if (!_lifecycle.foregroundResponderActive) {
        await platformIo.setAndroidMulticastLock(false);
      }
      isDiscoveringPeers = false;
      notifyListeners();
    }
  }

  Future<void> refreshBatteryPermissionStatus() async {
    isIgnoringBatteryOptimizations = await platformIo.isIgnoringBatteryOptimizations();
    notifyListeners();
  }

  Future<void> requestBackgroundPermissions() async {
    await platformIo.requestAndroidBackgroundPermissions();
    await Future<void>.delayed(const Duration(milliseconds: 500));
    await refreshBatteryPermissionStatus();
  }

  Future<void> _updateAndroidBackgroundService({
    String? activeStatus,
    bool? highPowerOverride,
  }) =>
      _lifecycle.updateAndroidBackgroundService(
        activeStatus: activeStatus,
        highPowerOverride: highPowerOverride,
      );

  /// Returns `true` when [peerDeviceId] is a non-revoked peer currently reported as reachable
  /// over Wi-Fi or Direct Link. Offline peers are skipped by automatic sync to avoid feed errors.
  bool isPeerReachableForAutoSync(String peerDeviceId) {
    for (final p in peers) {
      if (p.deviceId == peerDeviceId) {
        if (p.revoked) return false;
        return peerReachabilityFor(p).isReachable;
      }
    }
    return false;
  }

  @visibleForTesting
  Future<void> runBackgroundAutoSyncTickForTest() => _runBackgroundAutoSyncTick();

  Future<void> _runBackgroundAutoSyncTick() async {
    if (_disposed ||
        !autoSyncEnabled ||
        _autoSyncRunning ||
        isSyncingAll ||
        syncingContractKeys.isNotEmpty ||
        activeOutgoingContracts.isEmpty) {
      return;
    }
    final reachableOutgoing = activeOutgoingContracts
        .where((c) => isPeerReachableForAutoSync(c.targetDeviceId))
        .toList(growable: false);
    if (reachableOutgoing.isEmpty) {
      return;
    }
    _autoSyncRunning = true;
    var hadFailure = false;
    var hadAnyAttempt = false;
    try {
      logStore.addAppLog(LogLevel.info, 'autosync', 'Running automatic background sync…');
      for (final contract in reachableOutgoing) {
        if (!autoSyncEnabled || _disposed) break;
        if (!isPeerReachableForAutoSync(contract.targetDeviceId)) continue;
        hadAnyAttempt = true;
        try {
          await syncNow(contract, isBackgroundAutoSync: true);
        } catch (e) {
          hadFailure = true;
          logStore.addAppLog(
            LogLevel.warn,
            'autosync',
            'Background sync for "${contract.mappingLabel}" deferred: $e',
          );
        }
      }
      _lifecycle.recordBackgroundSyncOutcome(
        hadFailure: hadFailure,
        hadAnyAttempt: hadAnyAttempt,
      );
    } finally {
      _autoSyncRunning = false;
      await _updateAndroidBackgroundService();
    }
  }

  Future<void> setAutoSyncEnabled(bool enabled) async {
    autoSyncEnabled = enabled;
    await _saveLocalSettings();
    _configureAutoSyncScheduler();
    logStore.addAppLog(
      LogLevel.info,
      'settings',
      enabled ? 'Enabled automatic background sync' : 'Disabled automatic background sync',
    );
    notifyListeners();
    if (enabled && enablePeriodicRefresh && activeOutgoingContracts.isNotEmpty) {
      _runBackgroundAutoSyncTick();
    }
  }

  /// Refreshes local state immediately (coalescing/chaining non-silent calls during an active
  /// refresh so post-mutation snapshots are never dropped), and kicks off a non-blocking
  /// remote peer control-plane sync when appropriate.
  Future<void> refreshAll({bool silent = false}) async {
    if (!silent) {
      resetPeerBackoff();
    }
    await refreshLocalState(silent: silent);
    if (!_disposed && (!silent || _isAppForeground)) {
      unawaited(syncPeerControlPlane(force: !silent));
    }
  }

  /// Fast local-only hydration (SQLite / in-memory commands ONLY — zero remote peer mTLS RPCs).
  /// Non-silent calls arriving while a refresh is already in flight set [_pendingForceRefresh]
  /// and await a fresh pass so mutations like [approveIncomingSync] never leave stale UI state.
  Future<void> refreshLocalState({bool silent = false}) async {
    if (_disposed) return;
    if (_activeRefreshFuture != null) {
      if (silent) return;
      _pendingForceRefresh = true;
      await _activeRefreshFuture;
      if (!_pendingForceRefresh || _disposed) return;
    }

    final completer = Completer<void>();
    _activeRefreshFuture = completer.future;
    var currentSilent = silent;
    try {
      while (!_disposed) {
        _pendingForceRefresh = false;
        await _performLocalRefresh(silent: currentSilent);
        if (!_pendingForceRefresh) break;
        currentSilent = false;
      }
    } finally {
      _activeRefreshFuture = null;
      if (!completer.isCompleted) completer.complete();
    }
  }

  Future<void> _performLocalRefresh({required bool silent}) async {
    isRefreshing = true;
    if (!silent && !_disposed) notifyListeners();

    try {
      final diagDto = await api.getDiagnostics();
      diagnostics = NodeDiagnostics.fromDto(
        diagDto,
        archiveDir: backend.archiveDir,
        dataDir: backend.dataDir,
      );

      final offerDto = await api.getPairingOffer(
        endpointAddr: diagnostics?.peerListenAddr,
      );
      myPairingOffer = PairingOfferModel.fromDto(offerDto);

      final peerDtos = await api.listTrustedPeers();
      peers = peerDtos.map(TrustedPeerModel.fromDto).toList();

      try {
        final credIds = await api.listPeerDirectCredentialIds();
        peerIdsWithDirectCredentials = credIds.toSet();
      } catch (_) {}

      await _syncEphemeralDirectEndpointsFromCore();

      // Pull peers recently observed by the passive UDP 42024 responder (local only)
      try {
        final discDtos = await api.listDiscoveredPeers();
        discoveredPeers = discDtos
            .map(DiscoveredPeerModel.fromDto)
            .toList(growable: false);
      } catch (_) {}

      _syncReachabilityMetadataFromLocalState();

      final colDtos = await api.listSourceCollections();
      final rawCollections =
          colDtos.map(SourceCollectionModel.fromDto).toList();

      final rawContracts = await api.listContracts();
      final loadedContracts = <ContractModel>[];

      for (final raw in rawContracts) {
        final cid = raw.contractId;
        final rev = raw.revision;
        final state = raw.state.wireValue;
        final key = '$cid:$rev';

        ContractProgressModel? prog;
        if (state == 'active' || state == 'paused' || state == 'revoked') {
          try {
            final pDto = await api.getContractProgress(
              contractId: cid,
              revision: rev,
            );
            prog = ContractProgressModel.fromDto(pDto);
          } catch (_) {}
        }

        final hint = _remoteContractHints[key];
        final readyToConfirm =
            state == 'proposed' && (hint?.readyToConfirm ?? false);
        final pendingTpl = state == 'proposed' ? hint?.pendingTemplate : null;
        final sharedPreview = hint?.sharedPreview;

        String? localSourceCol;
        String? localTargetRoot;
        ContractLocalPolicyModel? localPolicy;
        try {
          final bDto = await api.getContractBindings(contractId: cid);
          if (bDto.sourceBindings.isNotEmpty) {
            localSourceCol = bDto.sourceBindings.values.first;
          }
          if (bDto.targetEndpoints.isNotEmpty) {
            final ep = bDto.targetEndpoints.values.first;
            if (ep.isNotEmpty && ep != 'default_archive') {
              localTargetRoot = ep;
            }
          }
        } catch (_) {}

        if (raw.targetDeviceId == myDeviceId && state != 'proposed') {
          try {
            final polDto = await api.getContractLocalPolicy(contractId: cid);
            localPolicy = ContractLocalPolicyModel.fromDto(polDto);
          } catch (_) {}
        }

        final policyDest = localPolicy?.destinationRoot?.trim();
        if ((localTargetRoot == null || localTargetRoot.isEmpty) &&
            policyDest != null &&
            policyDest.isNotEmpty &&
            policyDest != 'default_archive') {
          localTargetRoot = policyDest;
        }

        loadedContracts.add(
          ContractModel.fromDto(
            raw,
            progress: prog,
            targetApprovedReadyToConfirm: readyToConfirm,
            pendingTargetTemplate: pendingTpl,
            localSourceCollectionId: localSourceCol,
            localTargetArchiveRoot: localTargetRoot,
            localPolicy: localPolicy,
            sharedLayoutPreview: sharedPreview,
          ),
        );
      }
      contracts = loadedContracts.map((c) {
        final optimistic = _optimisticContractStates[c.key];
        return optimistic != null ? c.copyWithState(optimistic) : c;
      }).toList(growable: false);
      final liveBoundColIds = <String>{
        for (final ctr in contracts)
          if (ctr.localSourceCollectionId != null &&
              ctr.localSourceCollectionId!.isNotEmpty &&
              ctr.state != 'revoked' &&
              ctr.state != 'rejected' &&
              ctr.state != 'expired')
            ctr.localSourceCollectionId!,
      };
      collections = deduplicateSourceCollections(
        rawCollections,
        liveBoundCollectionIds: liveBoundColIds,
      );
      _updateAndroidBackgroundService();

      try {
        final pendingDtos = await api.listPendingPairingRequests();
        pendingPairingRequests =
            pendingDtos.map(PendingPairingRequestModel.fromDto).toList();
      } catch (_) {}

      final catDtos = await api.listArchiveCatalog();
      archiveEntries = catDtos.map(ArchiveEntryModel.fromDto).toList();

      try {
        final destDtos = await api.queryReceivedDestinationSummaries();
        receivedDestinations = deduplicateReceivedDestinations(
          destDtos.map(ReceivedDestinationSummaryModel.fromDto).toList(),
        );
      } catch (_) {}

      try {
        final ftDtos = await api.listFileTypeMappings();
        fileTypeMappings = ftDtos.map(FileTypeMappingModel.fromDto).toList();
      } catch (_) {}

      try {
        final presetDtos = await api.listOrganizationPresets();
        organizationPresets =
            presetDtos.map(OrganizationPresetModel.fromDto).toList();
      } catch (_) {}

      try {
        final migDtos = await api.listMigrationStatuses();
        final list = migDtos
            .map(ContractMigrationStatusModel.fromSummaryDto)
            .toList();
        migrationStatusByContractId
          ..clear()
          ..addEntries(list.map((m) => MapEntry(m.contractId, m)));
        _syncMigrationPollingTimer();
      } catch (_) {}

      // Pull incremental core runtime logs & audit events
      await _pullLogsAndAudit();

      // Pull first page of persistent Sync Feed (ADR-0006 D5 / ADR-0007 D3)
      await _fetchSyncFeedPage(reset: true, silent: true);

      // Hydrate suggestion cache from stored contracts
      if (myDeviceId.isNotEmpty) {
        await suggestionCache.hydrateFromContracts(contracts, myDeviceId);
      }
      bannerError = null;
    } catch (e) {
      if (!silent) {
        bannerError = ErrorTranslator.translate(e);
      }
      logStore.addAppLog(LogLevel.warn, 'refresh', 'Refresh failed: $e');
    } finally {
      isRefreshing = false;
      if (!_disposed) notifyListeners();
    }
  }

  /// Background peer control-plane sync (`reconcile_peer_contracts` + `fetch_peer_contract_revision`
  /// for outgoing `proposed` contracts ONLY).
  /// Runs independent peer probes concurrently via [Future.wait] and short-circuits any peer
  /// that failed reconciliation in the same sync pass.
  Future<void> syncPeerControlPlane({bool force = false}) async {
    if (_disposed || _isSyncingControlPlane) return;
    final reachablePeers = peers
        .where((p) =>
            !p.revoked &&
            ((p.endpointAddr?.trim().isNotEmpty ?? false) ||
                _directLinkEndpointsByPeerId.containsKey(p.deviceId)))
        .toList(growable: false);
    if (reachablePeers.isEmpty) return;

    _isSyncingControlPlane = true;
    try {
      final failedPeerIds = <String>{};
      var totalUpdated = 0;
      var reachabilityChanged = false;

      // 1. Reconcile contracts with each reachable peer concurrently.
      await Future.wait(
        reachablePeers.map((peer) async {
          try {
            final rec = await api.reconcilePeerContracts(
              peerDeviceId: peer.deviceId,
            );
            if (rec.peersContacted == 0) {
              failedPeerIds.add(peer.deviceId);
              if (_recordPeerOffline(peer.deviceId)) {
                reachabilityChanged = true;
              }
            } else {
              totalUpdated += rec.contractsUpdated;
              if (_recordPeerReachable(
                peer.deviceId,
                activeEndpoint: _directLinkEndpointsByPeerId[peer.deviceId] ??
                    peer.endpointAddr,
              )) {
                reachabilityChanged = true;
              }
            }
          } catch (_) {
            failedPeerIds.add(peer.deviceId);
            if (_recordPeerOffline(peer.deviceId)) {
              reachabilityChanged = true;
            }
          }
        }),
      );

      if (_disposed) return;

      if (reachabilityChanged && totalUpdated == 0) {
        notifyListeners();
      }

      if (totalUpdated > 0) {
        logStore.addAppLog(
          LogLevel.info,
          'contract',
          'Reconciled $totalUpdated sync rule(s) with peers',
        );
        await refreshLocalState(silent: true);
        if (_disposed) return;
      }

      // 2. Probe outgoing `proposed` contracts ONLY (never `active` contracts on routine passes),
      // skipping any peer that just failed reconciliation above.
      final reachablePeerIds = reachablePeers.map((p) => p.deviceId).toSet();
      final proposedOutgoing = contracts
          .where((c) =>
              c.isSourceFor(myDeviceId) &&
              c.state == 'proposed' &&
              reachablePeerIds.contains(c.targetDeviceId) &&
              !failedPeerIds.contains(c.targetDeviceId))
          .toList(growable: false);

      if (proposedOutgoing.isEmpty) return;

      var hintsChanged = false;
      await Future.wait(
        proposedOutgoing.map((c) async {
          try {
            final peerRev = await api.fetchPeerContractRevision(
              contractId: c.contractId,
              revision: c.revision,
            );
            final remoteState = peerRev.state.wireValue;
            final sharedPreview = peerRev.sharedLayoutPreview;
            final ready = remoteState == 'target_approved' || remoteState == 'active';
            final nextHint = (
              readyToConfirm: ready,
              pendingTemplate: ready ? sharedPreview : null,
              sharedPreview: sharedPreview,
            );
            final prev = _remoteContractHints[c.key];
            if (prev == null ||
                prev.readyToConfirm != nextHint.readyToConfirm ||
                prev.pendingTemplate != nextHint.pendingTemplate ||
                prev.sharedPreview != nextHint.sharedPreview) {
              _remoteContractHints[c.key] = nextHint;
              hintsChanged = true;
            }
          } on OrcsyncBackendException catch (e) {
            // If this reachable peer has never seen our locally-saved proposal (not_found,
            // as opposed to revoked/contract_mismatch from a tombstone), deliver it now.
            if (e.code == 'not_found') {
              try {
                await api.submitProposalToPeer(
                  contractId: c.contractId,
                  revision: c.revision,
                );
                logStore.addAppLog(
                  LogLevel.info,
                  'contract',
                  'Delivered pending sync "${c.mappingLabel}" to ${peerNameFor(c.targetDeviceId)}',
                );
              } catch (_) {}
            }
          } catch (_) {
            // Peer offline or not yet approved — stay quietly in pending state.
          }
        }),
      );

      if (hintsChanged && !_disposed) {
        await refreshLocalState(silent: true);
      }
    } finally {
      _isSyncingControlPlane = false;
    }
  }

  /// Explicitly fetches remote layout preview on demand (e.g. when opening a contract detail view).
  Future<void> refreshContractSharedPreview(ContractModel contract) async {
    if (_disposed || !contract.isSourceFor(myDeviceId)) return;
    try {
      final peerRev = await api.fetchPeerContractRevision(
        contractId: contract.contractId,
        revision: contract.revision,
      );
      final remoteState = peerRev.state.wireValue;
      final sharedPreview = peerRev.sharedLayoutPreview;
      final ready = contract.state == 'proposed' &&
          (remoteState == 'target_approved' || remoteState == 'active');
      _remoteContractHints[contract.key] = (
        readyToConfirm: ready,
        pendingTemplate: ready ? sharedPreview : null,
        sharedPreview: sharedPreview,
      );
      if (!_disposed) {
        await refreshLocalState(silent: true);
      }
    } catch (_) {}
  }

  Future<void> _pullLogsAndAudit() async {
    try {
      final items = await api.getRecentLogs(
        afterSeqNo: _lastRuntimeLogSeq,
        limit: 300,
      );
      if (items.isNotEmpty) {
        logStore.ingestCoreRuntimeLogs(items.map((e) => e.toJson()).toList());
        final maxSeq = items
            .map((m) => m.seqNo)
            .fold<int>(_lastRuntimeLogSeq, (a, b) => a > b ? a : b);
        _lastRuntimeLogSeq = maxSeq;
      }
    } catch (_) {
      // Backends without get_recent_logs simply skip runtime logs.
    }

    try {
      final items = await api.queryAuditEvents(afterSeqNo: _lastAuditSeq);
      if (items.isNotEmpty) {
        logStore.ingestAuditEvents(items.map((e) => e.toJson()).toList());
        final maxSeq = items
            .map((m) => m.seqNo)
            .fold<int>(_lastAuditSeq, (a, b) => a > b ? a : b);
        _lastAuditSeq = maxSeq;
      }
    } catch (_) {}
  }

  Future<void> pairPeer(PairingOfferModel offer) async {
    logStore.addAppLog(
      LogLevel.info,
      'pairing',
      'Trusting device "${offer.displayName}" (${offer.endpointAddr ?? "no address"})',
    );
    await api.approvePeerPairing(
      offer: offer.toDto(),
      expectedFingerprintBlake3: offer.certFingerprintBlake3,
    );
    await refreshAll();
  }

  Future<PairingOfferV2Model> startPairingSessionV2({
    String? endpointAddr,
    int ttlSecs = 300,
  }) async {
    final dto = await api.startPairingSessionV2(
      endpointAddr: endpointAddr,
      ttlSecs: ttlSecs,
    );
    return PairingOfferV2Model.fromDto(dto);
  }

  Future<void> cancelPairingSessionV2() async {
    try {
      await api.cancelPairingSessionV2();
    } catch (_) {}
  }

  Future<List<PendingPairingRequestModel>> fetchPendingPairingRequests() async {
    final dtos = await api.listPendingPairingRequests();
    pendingPairingRequests =
        dtos.map(PendingPairingRequestModel.fromDto).toList();
    notifyListeners();
    return pendingPairingRequests;
  }

  Future<void> approvePendingPairing(String requestId) async {
    await api.approvePendingPairing(requestId: requestId);
    logStore.addAppLog(LogLevel.info, 'pairing', 'Approved incoming pairing request $requestId');
    await refreshAll();
  }

  Future<void> rejectPendingPairing(String requestId) async {
    await api.rejectPendingPairing(requestId: requestId);
    await fetchPendingPairingRequests();
  }

  Future<OutboundPairingSessionModel> initiateQrPairingV2(
    PairingOfferV2Model offer,
  ) async {
    logStore.addAppLog(
      LogLevel.info,
      'pairing',
      'Connecting to ${offer.displayName} (${offer.endpointAddr}) via QR v2…',
    );
    final dto = await api.initiateQrPairingV2(offer: offer.toDto());
    return OutboundPairingSessionModel.fromDto(dto, isSasMode: false);
  }

  Future<OutboundPairingSessionModel> initiateSasPairingV2(String endpointAddr) async {
    logStore.addAppLog(
      LogLevel.info,
      'pairing',
      'Starting LAN SAS verification handshake with $endpointAddr…',
    );
    final dto = await api.initiateSasPairingV2(endpointAddr: endpointAddr.trim());
    return OutboundPairingSessionModel.fromDto(dto, isSasMode: true);
  }

  Future<String> pollOutboundPairingV2(
    OutboundPairingSessionModel session, {
    bool autoTrustOnApproved = true,
  }) async {
    final dto = await api.pollOutboundPairingV2(
      endpointAddr: session.endpointAddr,
      expectedFingerprintBlake3: session.peerCertFingerprintBlake3,
      requestId: session.requestId,
      peerDeviceId: session.peerDeviceId,
      peerDisplayName: session.peerDisplayName,
      peerCertPem: session.peerCertPem,
      autoTrustOnApproved: autoTrustOnApproved,
    );
    final st = dto.pairingStatus.wireValue;
    if (st == 'approved' && autoTrustOnApproved) {
      await refreshAll();
    }
    return st;
  }

  Future<String> testPeerConnection(TrustedPeerModel peer) async {
    logStore.addAppLog(LogLevel.info, 'network', 'Testing mTLS connection to ${peer.displayName}…');
    PeerCapabilitiesResponseDto resp;
    try {
      resp = await api.queryPeerCapabilities(peerDeviceId: peer.deviceId);
    } catch (e) {
      if (_isRetryableNetworkError(e)) {
        // IP or port may have changed via DHCP / restart — run one bounded UDP 42024 burst and retry
        await discoverLanPeers(reason: 'peer_unreachable', triggerRefresh: false);
        try {
          resp = await api.queryPeerCapabilities(peerDeviceId: peer.deviceId);
        } catch (_) {
          _recordPeerOffline(peer.deviceId);
          if (!_disposed) notifyListeners();
          rethrow;
        }
      } else {
        _recordPeerOffline(peer.deviceId);
        if (!_disposed) notifyListeners();
        rethrow;
      }
    }
    final availBytes = resp.operationalStatus.availableCapacityBytes;
    _recordPeerReachable(
      peer.deviceId,
      availableCapacityBytes: availBytes,
      activeEndpoint: _directLinkEndpointsByPeerId[peer.deviceId] ?? peer.endpointAddr,
    );
    if (!_disposed) notifyListeners();
    final msg = availBytes != null
        ? 'Connected • ${formatBytes(availBytes)} free'
        : 'Connected • Ready to receive';
    logStore.addAppLog(LogLevel.info, 'network', '${peer.displayName}: $msg');
    await refreshAll(silent: true);
    return msg;
  }

  Future<void> setFeedFilter(SyncFeedFilterDto filter) async {
    if (activeFeedFilter == filter && _feedLoadedOnce) return;
    activeFeedFilter = filter;
    notifyListeners();
    await refreshSyncFeed(filter: filter);
  }

  Future<void> refreshSyncFeed({
    SyncFeedFilterDto? filter,
    bool silent = false,
  }) async {
    if (filter != null) {
      activeFeedFilter = filter;
    }
    await _fetchSyncFeedPage(reset: true, silent: silent);
  }

  Future<void> loadMoreSyncFeed() async {
    if (isLoadingMoreFeed || isLoadingFeed || !feedHasMore) return;
    await _fetchSyncFeedPage(reset: false, silent: false);
  }

  Future<void> _fetchSyncFeedPage({
    required bool reset,
    required bool silent,
  }) async {
    if (reset) {
      isLoadingFeed = true;
    } else {
      isLoadingMoreFeed = true;
    }
    if (!silent && !_disposed) notifyListeners();
    try {
      final resp = await api.querySyncFeed(
        beforeSeq: reset ? null : feedNextBeforeSeq,
        limit: 30,
        filter: activeFeedFilter,
      );
      final incoming = resp.items
          .map(SyncFeedEventModel.fromDto)
          .toList(growable: false);
      if (reset) {
        feedEvents = incoming;
      } else {
        final seenIds = {for (final e in feedEvents) e.eventId};
        feedEvents = [
          ...feedEvents,
          ...incoming.where((e) => !seenIds.contains(e.eventId)),
        ];
      }
      feedNextBeforeSeq = resp.nextBeforeSeq;
      feedHasMore = resp.hasMore;
      openFeedAttentionCount = resp.openAttentionCount;
      _feedLoadedOnce = true;
    } catch (_) {
      // Minimal backends in legacy tests may not implement query_sync_feed.
    } finally {
      if (reset) {
        isLoadingFeed = false;
      } else {
        isLoadingMoreFeed = false;
      }
      if (!_disposed) notifyListeners();
    }
  }

  Future<void> dismissFeedEvent(String eventId) async {
    final updatedDto = await api.dismissFeedEvent(eventId: eventId);
    final updated = SyncFeedEventModel.fromDto(updatedDto);
    feedEvents = feedEvents
        .map((e) => e.eventId == eventId ? updated : e)
        .where((e) =>
            activeFeedFilter != SyncFeedFilterDto.needsAttention || e.isOpen)
        .toList(growable: false);
    if (openFeedAttentionCount > 0) {
      openFeedAttentionCount--;
    }
    notifyListeners();
    await refreshLocalState(silent: true);
  }

  Future<PeerAliasUpdateResult> setPeerAlias(
    String peerDeviceId,
    String? alias,
  ) async {
    final trimmed = alias?.trim();
    final resp = await api.setPeerAlias(
      peerDeviceId: peerDeviceId,
      alias: (trimmed != null && trimmed.isNotEmpty) ? trimmed : null,
    );
    final result = PeerAliasUpdateResult.fromDto(resp);
    peers = peers
        .map((p) => p.deviceId == peerDeviceId ? result.peer : p)
        .toList(growable: false);
    logStore.addAppLog(
      LogLevel.info,
      'peers',
      result.peer.hasCustomAlias
          ? 'Set alias "${result.peer.effectiveDisplayName}" for ${result.peer.displayName}'
          : 'Cleared custom alias for ${result.peer.displayName}',
    );
    notifyListeners();
    await refreshLocalState(silent: true);
    return result;
  }

  Future<String?> setContractAlias(String contractId, String? alias) async {
    final trimmed = alias?.trim();
    final resp = await api.setContractAlias(
      contractId: contractId,
      alias: (trimmed != null && trimmed.isNotEmpty) ? trimmed : null,
    );
    final updatedAlias = resp.localAlias?.trim();
    contracts = contracts
        .map(
          (c) => c.contractId == contractId
              ? c.copyWithAlias(updatedAlias)
              : c,
        )
        .toList(growable: false);
    logStore.addAppLog(
      LogLevel.info,
      'contract',
      (updatedAlias != null && updatedAlias.isNotEmpty)
          ? 'Renamed sync $contractId to "$updatedAlias"'
          : 'Cleared custom alias for sync $contractId',
    );
    notifyListeners();
    await refreshLocalState(silent: true);
    return (updatedAlias != null && updatedAlias.isNotEmpty)
        ? updatedAlias
        : null;
  }

  Future<void> updatePeerEndpoint(String peerDeviceId, String? endpointAddr) async {
    await api.updatePeerEndpoint(
      peerDeviceId: peerDeviceId,
      endpointAddr: endpointAddr,
    );
    logStore.addAppLog(
      LogLevel.info,
      'network',
      'Updated address for ${peerNameFor(peerDeviceId)} to ${endpointAddr ?? "none"}',
    );
    await refreshAll();
  }

  Future<void> revokePeerTrust(String peerDeviceId) async {
    final name = peerNameFor(peerDeviceId);
    await api.revokePeerTrust(peerDeviceId: peerDeviceId);
    logStore.addAppLog(LogLevel.warn, 'pairing', 'Removed trust for $name');
    await refreshAll();
  }

  Future<void> deletePeer(TrustedPeerModel peer) async {
    final removedKeys = contracts
        .where((c) =>
            c.sourceDeviceId == peer.deviceId ||
            c.targetDeviceId == peer.deviceId)
        .map((c) => c.key)
        .toList(growable: false);
    await api.deleteTrustedPeer(peerDeviceId: peer.deviceId);
    for (final k in removedKeys) {
      _remoteContractHints.remove(k);
      _optimisticContractStates.remove(k);
      syncStatusByContractKey.remove(k);
      activeTransfersByContractKey.remove(k);
      _syncedCleanContractKeys.remove(k);
    }
    peerReachabilityById.remove(peer.deviceId);
    _directLinkEndpointsByPeerId.remove(peer.deviceId);
    _coreEphemeralPeerIds.remove(peer.deviceId);
    logStore.addAppLog(
      LogLevel.info,
      'pairing',
      'Removed revoked device "${peer.displayName}" and its sync rules',
    );
    await refreshAll();
  }

  Future<DatabaseBackupExportedResponseDto> exportDatabaseBackup({
    required bool includeHistory,
    String? passphrase,
    String? outputPath,
  }) async {
    final res = await api.exportDatabaseBackup(
      includeHistory: includeHistory,
      passphrase: passphrase?.trim().isEmpty == true ? null : passphrase,
      outputPath: outputPath,
    );
    logStore.addAppLog(
      LogLevel.info,
      'backup',
      'Exported backup (${res.trustedPeersCount} devices, ${res.contractsCount} syncs, history=${res.includeHistory})',
    );
    return res;
  }

  Future<DatabaseBackupImportedResponseDto> importDatabaseBackup({
    String? backupJson,
    String? inputPath,
    String? passphrase,
  }) async {
    final res = await api.importDatabaseBackup(
      backupJson: backupJson,
      inputPath: inputPath,
      passphrase: passphrase?.trim().isEmpty == true ? null : passphrase,
    );
    _remoteContractHints.clear();
    _optimisticContractStates.clear();
    syncStatusByContractKey.clear();
    activeTransfersByContractKey.clear();
    _syncedCleanContractKeys.clear();
    _directLinkEndpointsByPeerId.clear();
    _coreEphemeralPeerIds.clear();
    peerReachabilityById.clear();
    _knownContractBindings.clear();
    feedEvents = const [];
    feedNextBeforeSeq = null;
    feedHasMore = false;
    _feedLoadedOnce = false;
    logStore.addAppLog(
      LogLevel.info,
      'backup',
      'Restored backup for "${res.displayName}" (${res.trustedPeersCount} devices, ${res.contractsCount} syncs)',
    );
    await refreshAll();
    unawaited(syncPeerControlPlane(force: true));
    unawaited(refreshPeerReachability(discoverIfNeeded: false));
    return res;
  }

  Future<SourceCollectionModel> addSourceFolder(String label, String path) async {
    try {
      final dto = await api.registerLocalSourceCollection(
        label: label.trim(),
        path: path.trim(),
      );
      final col = SourceCollectionModel.fromDto(dto);
      logStore.addAppLog(LogLevel.info, 'files', 'Added source folder "${col.label}"');
      await refreshAll();
      return col;
    } catch (e) {
      logStore.addAppLog(LogLevel.error, 'files', 'Failed adding folder "$label": $e');
      await _pullLogsAndAudit();
      notifyListeners();
      rethrow;
    }
  }

  Future<ScanSummaryDto> scanFolder(String collectionId) async {
    logStore.addAppLog(
      LogLevel.info,
      'scan',
      'Scanning "${collectionNameFor(collectionId)}"…',
    );
    final summary = await api.runScanAndCapture(
      collectionId: collectionId,
      options: const ScanAndCaptureOptionsDto(
        forceContentVerification: false,
        maxSpoolBytes: 2147483648,
        captureEnabled: true,
        renamePolicy: RenameHandlingPolicyDto.renameExisting,
        directStreamNoSpool: true,
        maxCaptureEntries: 50,
        maxCaptureBytes: 128 * 1024 * 1024,
      ),
    );
    logStore.addAppLog(
      LogLevel.info,
      'scan',
      'Scan complete: observed=${summary.entriesEnumerated}, captured=${summary.versionsCaptured}',
    );
    await refreshAll();
    return summary;
  }

  Future<List<IndexedFileModel>> listFolderFiles(String collectionId) async {
    final dtos = await api.listIndexedFiles(collectionId: collectionId);
    return dtos.map(IndexedFileModel.fromDto).toList();
  }

  Future<ProposeSyncResult> proposeSync({
    required String targetDeviceId,
    required String collectionId,
    required String syncTitle,
    required List<String> includeExtensions,
    required String selectionStartMode,
    required String renamePolicy,
    int? maxFileBytes,
    Duration inviteExpiry = const Duration(days: 7),
  }) async {
    final ts = DateTime.now().millisecondsSinceEpoch;
    final contractId = 'ctr_$ts';
    final mappingId = 'map_$ts';
    final normalizedExts = ContractSuggestionCache.normalizeExtensions(includeExtensions);
    final expiresAt = DateTime.now().toUtc().add(inviteExpiry).toIso8601String();

    final proposalDoc = ContractDocumentDto(
      schemaVersion: 2,
      protocolVersion: 1,
      contractId: contractId,
      revision: 1,
      sourceDeviceId: myDeviceId,
      targetDeviceId: targetDeviceId,
      expiresAt: expiresAt,
      sourceMappings: [
        SourceMappingOfferDto(
          mappingId: mappingId,
          label: syncTitle.trim().isEmpty
              ? collectionNameFor(collectionId)
              : syncTitle.trim(),
          selectionStartMode:
              SelectionStartModeDto.fromWire(selectionStartMode),
          renamePolicy: RenameHandlingPolicyDto.fromWire(renamePolicy),
          includeExtensions: normalizedExts,
          maxFileBytes: maxFileBytes,
          offeredMetadataFields: const [
            'exif.capture_time',
            'media.creation_time',
            'fs.mtime',
            'fs.created',
          ],
        ),
      ],
      targetTerms: const {},
    );

    logStore.addAppLog(
      LogLevel.info,
      'contract',
      'Proposing sync "$syncTitle" to ${peerNameFor(targetDeviceId)}',
    );
    await api.proposeContract(
      proposal: proposalDoc,
      localSourceBindings: {mappingId: collectionId},
    );
    _knownContractBindings[contractId] = collectionId;

    var deliveredToPeer = false;
    Object? deliveryError;
    try {
      await api.submitProposalToPeer(
        contractId: contractId,
        revision: 1,
      );
      deliveredToPeer = true;
    } catch (e) {
      deliveryError = e;
      logStore.addAppLog(
        LogLevel.warn,
        'contract',
        'Saved sync "$syncTitle" locally, but delivery to ${peerNameFor(targetDeviceId)} failed: $e',
      );
    }

    try {
      await suggestionCache.recordSourceProposal(
        contractId: contractId,
        title: syncTitle,
        includeExtensions: normalizedExts,
        selectionStartMode: selectionStartMode,
        renamePolicy: renamePolicy,
        maxFileBytes: maxFileBytes,
      );
    } catch (_) {}

    await refreshLocalState();
    if (!_disposed && deliveredToPeer) {
      unawaited(syncPeerControlPlane(force: true));
    }

    return ProposeSyncResult(
      contractId: contractId,
      deliveredToPeer: deliveredToPeer,
      deliveryError: deliveryError,
    );
  }

  Future<void> resendProposal(ContractModel contract) async {
    logStore.addAppLog(
      LogLevel.info,
      'contract',
      'Resending sync invite "${contract.mappingLabel}" to ${peerNameFor(contract.targetDeviceId)}',
    );
    await api.submitProposalToPeer(
      contractId: contract.contractId,
      revision: contract.revision,
    );
    await refreshAll();
  }

  Future<RoutingPreviewResult> previewRouting({
    required String template,
    required String calendarTimezone,
    required String fallbackTemplate,
    String samplePath = 'DCIM/IMG_1234.jpg',
    String? sampleTimestamp = '2026-11-15T14:30:00+01:00',
    String? sampleMime,
    String? peerName,
    String? peerId,
    String? syncName,
    String? syncId,
    Map<String, String> categoryOverrides = const {},
  }) async {
    final fields = <String, MetadataFieldValueDto>{};
    if (sampleTimestamp != null && sampleTimestamp.isNotEmpty) {
      fields['exif.capture_time'] = MetadataFieldValueDto(
        provenance: MetadataProvenanceDto.exifCaptureTime,
        extractorVersion: 1,
        timestamp: PreservedTimestampWithOffsetDto(value: sampleTimestamp),
      );
    }

    final decision = await api.previewRouting(
      rule: _buildRoutingRuleDto(
        template: template,
        calendarTimezone: calendarTimezone,
        fallbackTemplate: fallbackTemplate,
        categoryOverrides: categoryOverrides,
      ),
      namingPolicy: _defaultNamingPolicyDto(),
      sourceRelativePath: samplePath,
      contentDigest: ContentDigestDto(
        algorithm: DigestAlgorithmDto.blake3,
        value: 'a' * 64,
      ),
      metadata: ExtractedMetadataDto(
        extractorVersion: 1,
        detectedMime: sampleMime,
        containerFormat: null,
        fields: fields,
        extractionWarnings: const [],
      ),
      peerName: peerName,
      peerId: peerId,
      syncName: syncName,
      syncId: syncId,
    );

    return switch (decision) {
      RoutingDecisionRoutedDto(
        :final routedRelativePath,
        :final explanation,
        :final usedFallback,
      ) =>
        RoutingPreviewResult(
          outcome: decision.outcome,
          routedPath: routedRelativePath,
          explanation: explanation,
          usedFallback: usedFallback,
        ),
      RoutingDecisionDeferredDto(:final reason) => RoutingPreviewResult(
          outcome: decision.outcome,
          routedPath: null,
          explanation: reason,
        ),
      RoutingDecisionRejectedDto(:final reason) => RoutingPreviewResult(
          outcome: decision.outcome,
          routedPath: null,
          explanation: reason,
        ),
    };
  }

  Future<void> saveFileTypeMapping({
    String? originalCategoryName,
    required String categoryName,
    required List<String> extensions,
    required List<String> mimeTypes,
    bool reassignConflicts = false,
  }) async {
    await api.upsertFileTypeMapping(
      originalCategoryName: originalCategoryName,
      categoryName: categoryName.trim(),
      extensions: extensions,
      mimeTypes: mimeTypes,
      reassignConflicts: reassignConflicts,
    );
    final ftDtos = await api.listFileTypeMappings();
    fileTypeMappings = ftDtos.map(FileTypeMappingModel.fromDto).toList();
    notifyListeners();
  }

  Future<void> deleteFileTypeMapping(String categoryName) async {
    await api.deleteFileTypeMapping(categoryName: categoryName);
    final ftDtos = await api.listFileTypeMappings();
    fileTypeMappings = ftDtos.map(FileTypeMappingModel.fromDto).toList();
    notifyListeners();
  }

  Future<void> restoreDefaultFileTypeMappings() async {
    final ftDtos = await api.restoreDefaultFileTypeMappings();
    fileTypeMappings = ftDtos.map(FileTypeMappingModel.fromDto).toList();
    notifyListeners();
  }

  RoutingRuleDto _buildRoutingRuleDto({
    required String template,
    required String calendarTimezone,
    required String fallbackTemplate,
    Map<String, String> categoryOverrides = const {},
  }) {
    return RoutingRuleDto(
      templateVersion: 2,
      template: template.trim(),
      primaryTimestampField: 'exif.capture_time',
      fallbackTimestampFields: const [
        'media.creation_time',
        'fs.mtime',
        'fs.created',
      ],
      naiveTimestampPolicy: const NaiveTimestampPolicyAssumeUtcDto(),
      calendarTimezone:
          calendarTimezone.trim().isEmpty ? 'UTC' : calendarTimezone.trim(),
      missingMetadataPolicy: MissingMetadataPolicyRouteToFallbackDirDto(
        value: fallbackTemplate.trim().isEmpty
            ? '{category}/UNSORTED/{filename}'
            : fallbackTemplate.trim(),
      ),
      categoryOverrides: categoryOverrides,
    );
  }

  Future<OrganizationPresetModel> saveOrganizationPreset({
    String? presetId,
    required String name,
    required String subtitle,
    required String iconKey,
    String? defaultDestinationRoot,
    required String template,
    required String calendarTimezone,
    required String fallbackTemplate,
    int? maxAcceptedFileBytes,
    int? sortOrder,
    Map<String, String> categoryOverrides = const {},
  }) async {
    final dto = await api.upsertOrganizationPreset(
      presetId: presetId,
      name: name.trim(),
      subtitle: subtitle.trim(),
      iconKey: iconKey,
      defaultDestinationRoot: defaultDestinationRoot?.trim().isNotEmpty == true
          ? defaultDestinationRoot!.trim()
          : null,
      routingRule: _buildRoutingRuleDto(
        template: template,
        calendarTimezone: calendarTimezone,
        fallbackTemplate: fallbackTemplate,
        categoryOverrides: categoryOverrides,
      ),
      maxAcceptedFileBytes: maxAcceptedFileBytes,
      sortOrder: sortOrder,
    );
    final listDtos = await api.listOrganizationPresets();
    organizationPresets =
        listDtos.map(OrganizationPresetModel.fromDto).toList();
    notifyListeners();
    return OrganizationPresetModel.fromDto(dto);
  }

  Future<void> deleteOrganizationPreset(String presetId) async {
    await api.deleteOrganizationPreset(presetId: presetId);
    final listDtos = await api.listOrganizationPresets();
    organizationPresets =
        listDtos.map(OrganizationPresetModel.fromDto).toList();
    notifyListeners();
  }

  Future<void> restoreDefaultOrganizationPresets() async {
    final listDtos = await api.restoreDefaultOrganizationPresets();
    organizationPresets =
        listDtos.map(OrganizationPresetModel.fromDto).toList();
    notifyListeners();
  }

  Future<ContractMigrationStatusModel?> updateContractLocalPolicy({
    required ContractModel contract,
    String? destinationRoot,
    String? presetId,
    String? routingTemplate,
    String? calendarTimezone,
    String? fallbackTemplate,
    Map<String, String>? categoryOverrides,
    bool? shareLayoutPreviewWithSender,
    CollisionPolicyDto? collisionPolicy,
  }) async {
    final resp = await api.updateContractLocalPolicy(
      contractId: contract.contractId,
      destinationRoot: destinationRoot,
      presetId: presetId,
      routingRule: routingTemplate != null
          ? _buildRoutingRuleDto(
              template: routingTemplate,
              calendarTimezone:
                  calendarTimezone ?? contract.calendarTimezone ?? 'UTC',
              fallbackTemplate: fallbackTemplate ??
                  contract.fallbackTemplate ??
                  '{category}/UNSORTED/{filename}',
              categoryOverrides:
                  categoryOverrides ?? contract.categoryOverrides,
            )
          : null,
      shareLayoutPreviewWithSender: shareLayoutPreviewWithSender,
      collisionPolicy: collisionPolicy,
    );
    ContractMigrationStatusModel? migration;
    if (resp.migration != null) {
      migration = ContractMigrationStatusModel.fromSummaryDto(resp.migration!);
      migrationStatusByContractId[contract.contractId] = migration;
      _syncMigrationPollingTimer();
    }
    logStore.addAppLog(
      LogLevel.info,
      'contract',
      'Updated private destination/organization rules for "${contract.mappingLabel}"',
    );
    await refreshAll();
    return migration ?? migrationStatusByContractId[contract.contractId];
  }

  Future<bool> openFolderInExplorer(String pathOrUri) {
    return platformIo.openDirectoryInFileExplorer(pathOrUri);
  }

  Future<OpenFolderOutcome> openFolderInExplorerDetailed(String pathOrUri) {
    return platformIo.openDirectoryInFileExplorerDetailed(pathOrUri);
  }

  /// Updates the app-wide Default Destination Folder (applies to new incoming syncs only, ADR-0003 D3).
  Future<DefaultDestinationModel> setDefaultDestinationRoot(
    String destinationRoot,
  ) async {
    final dto = await api.setDefaultDestinationRoot(
      destinationRoot: destinationRoot.trim(),
    );
    final model = DefaultDestinationModel.fromDto(dto);
    logStore.addAppLog(
      LogLevel.info,
      'storage',
      'Updated default destination folder (configured=${model.isConfigured})',
    );
    await refreshLocalState();
    return model;
  }

  /// Creates or resolves an immediate subfolder under an Android SAF destination root.
  Future<String> resolveSafSubfolder(
    String rootUri,
    String subfolderName,
  ) async {
    final resp = await api.resolveSafSubfolder(
      rootUri: rootUri.trim(),
      subfolderName: subfolderName.trim(),
    );
    final uri = resp.documentUri.trim();
    return uri.isNotEmpty ? uri : rootUri.trim();
  }

  Future<void> approveIncomingSync({
    required ContractModel contract,
    String? archiveRoot,
    required String routingTemplate,
    required String calendarTimezone,
    required String fallbackTemplate,
    int? maxAcceptedFileBytes,
    String? presetId,
    bool shareLayoutPreviewWithSender = false,
    Map<String, String> categoryOverrides = const {},
    CollisionPolicyDto? collisionPolicy,
  }) async {
    final proposalDto = ContractDocumentDto.fromJson(contract.parsedDocument);
    final targetTerms = <String, TargetMappingTermsDto>{};
    final localEndpoints = <String, String>{};
    final localRoutingRules = <String, RoutingRuleDto>{};
    final cleanedRoot = archiveRoot?.trim();
    final endpointValue = (cleanedRoot != null && cleanedRoot.isNotEmpty)
        ? cleanedRoot
        : 'default_archive';

    final ruleDto = _buildRoutingRuleDto(
      template: routingTemplate,
      calendarTimezone: calendarTimezone,
      fallbackTemplate: fallbackTemplate,
      categoryOverrides: categoryOverrides,
    );

    for (final m in proposalDto.sourceMappings) {
      final mapId = m.mappingId;
      localEndpoints[mapId] = endpointValue;
      localRoutingRules[mapId] = ruleDto;
      targetTerms[mapId] = TargetMappingTermsDto(
        mappingId: mapId,
        namingPolicy: _defaultNamingPolicyDto(),
        requiredGuarantees: const [
          DurabilityGuaranteeDto.atomicVisibility,
          DurabilityGuaranteeDto.powerLossDurable,
          DurabilityGuaranteeDto.readBackVerified,
        ],
        maxAcceptedFileBytes: maxAcceptedFileBytes,
      );
    }

    logStore.addAppLog(
      LogLevel.info,
      'contract',
      'Approving incoming sync "${contract.mappingLabel}" (destination="$endpointValue", private_layout=${!shareLayoutPreviewWithSender})',
    );
    await api.targetApproveContract(
      proposal: proposalDto,
      targetTerms: targetTerms,
      localTargetEndpoints: localEndpoints,
      localRoutingRules: localRoutingRules,
      presetId: presetId,
      shareLayoutPreviewWithSender: shareLayoutPreviewWithSender,
      collisionPolicy: collisionPolicy,
    );
    if (cleanedRoot != null && cleanedRoot.isNotEmpty && cleanedRoot != 'default_archive') {
      try {
        await suggestionCache.recordTargetApproval(
          contractId: contract.contractId,
          title: contract.mappingLabel,
          archiveRoot: cleanedRoot,
          routingTemplate: routingTemplate,
          calendarTimezone: calendarTimezone,
          fallbackTemplate: fallbackTemplate,
          categoryOverrides: categoryOverrides,
          maxAcceptedFileBytes: maxAcceptedFileBytes,
        );
      } catch (_) {}
    }
    await refreshAll();
  }

  Future<ContractMigrationStatusModel?> updateContractArchiveRoot(
    ContractModel contract,
    String archiveRoot,
  ) async {
    final cleaned = archiveRoot.trim();
    try {
      final resp = await api.updateContractTargetRoot(
        contractId: contract.contractId,
        archiveRoot: cleaned.isEmpty ? 'default_archive' : cleaned,
      );
      ContractMigrationStatusModel? migration;
      if (resp.migration != null) {
        migration =
            ContractMigrationStatusModel.fromSummaryDto(resp.migration!);
        migrationStatusByContractId[contract.contractId] = migration;
        _syncMigrationPollingTimer();
      }
      logStore.addAppLog(
        LogLevel.info,
        'contract',
        'Updated destination folder for "${contract.mappingLabel}" to ${cleaned.isEmpty ? "default_archive" : cleaned}',
      );
      if (cleaned.isNotEmpty && cleaned != 'default_archive') {
        await suggestionCache.recordTargetApproval(
          contractId: contract.contractId,
          title: contract.mappingLabel,
          archiveRoot: cleaned,
          routingTemplate: contract.routingTemplate ?? '{rel_dir}/{filename}',
          calendarTimezone: contract.calendarTimezone ?? 'UTC',
          fallbackTemplate: contract.fallbackTemplate ?? 'UNSORTED/{rel_dir}/{filename}',
          categoryOverrides: contract.categoryOverrides,
          maxAcceptedFileBytes: contract.maxAcceptedFileBytes,
        );
      }
      await refreshAll();
      return migration ?? migrationStatusByContractId[contract.contractId];
    } catch (e) {
      logStore.addAppLog(
        LogLevel.error,
        'contract',
        'Failed updating destination folder for "${contract.mappingLabel}": $e',
      );
      await _pullLogsAndAudit();
      notifyListeners();
      rethrow;
    }
  }

  bool get hasActiveMigrationOrRefresh =>
      migrationStatusByContractId.values.any((m) => m.isActive) ||
      refreshStatusByContractId.values.any((r) => r.request?.isActive ?? false);

  void _syncMigrationPollingTimer() => _lifecycle.syncMigrationPollingTimer();

  Future<void> _pollActiveMigrationsAndRefreshes() async {
    if (_disposed || _pollingMigrations) return;
    _pollingMigrations = true;
    try {
      final wasActive = hasActiveMigrationOrRefresh;
      final migDtos = await api.listMigrationStatuses();
      final list = migDtos
          .map(ContractMigrationStatusModel.fromSummaryDto)
          .toList();
      migrationStatusByContractId
        ..clear()
        ..addEntries(list.map((m) => MapEntry(m.contractId, m)));

      final activeRefreshCids = refreshStatusByContractId.entries
          .where((e) => e.value.request?.isActive ?? false)
          .map((e) => e.key)
          .toList();
      for (final cid in activeRefreshCids) {
        try {
          final rDto = await api.getContractRefreshStatus(contractId: cid);
          refreshStatusByContractId[cid] =
              ContractRefreshStatusModel.fromDto(rDto);
        } catch (_) {}
      }

      if (!_disposed) {
        notifyListeners();
      }
      final stillActive = hasActiveMigrationOrRefresh;
      if (!stillActive) {
        _lifecycle.cancelMigrationPollTimer();
        if (wasActive && !_disposed) {
          unawaited(_updateAndroidBackgroundService());
          unawaited(refreshLocalState(silent: true));
        }
      } else if (!_disposed) {
        unawaited(_updateAndroidBackgroundService());
      }
    } catch (_) {
      // Best-effort poll; stops automatically when idle
    } finally {
      _pollingMigrations = false;
    }
  }

  Future<ContractMigrationStatusModel> validateContractDestination(
    ContractModel contract, {
    bool deepVerify = false,
    bool autoMigrate = true,
  }) async {
    final resp = await api.validateContractDestination(
      contractId: contract.contractId,
      deepVerify: deepVerify,
      autoMigrate: autoMigrate,
    );
    final status = ContractMigrationStatusModel.fromResponseDto(resp);
    migrationStatusByContractId[contract.contractId] = status;
    _syncMigrationPollingTimer();
    notifyListeners();
    return status;
  }

  Future<ContractMigrationStatusModel> cancelContractMigration(
    ContractModel contract,
  ) async {
    final resp = await api.cancelContractMigration(
      contractId: contract.contractId,
    );
    final status = ContractMigrationStatusModel.fromResponseDto(resp);
    migrationStatusByContractId[contract.contractId] = status;
    _syncMigrationPollingTimer();
    notifyListeners();
    return status;
  }

  /// Permanently acknowledges locally missing saved files for [contract] (ADR-0006 D2).
  Future<ContractMigrationStatusModel> acknowledgeMissingEntries(
    ContractModel contract, {
    List<String>? archiveEntryIds,
  }) async {
    final resp = await api.acknowledgeMissingEntries(
      contractId: contract.contractId,
      archiveEntryIds: archiveEntryIds,
    );
    final status = ContractMigrationStatusModel.fromResponseDto(resp);
    migrationStatusByContractId[contract.contractId] = status;
    _syncMigrationPollingTimer();
    notifyListeners();
    unawaited(refreshLocalState(silent: true));
    return status;
  }

  Future<ContractMigrationStatusModel> fetchMigrationDetails(
    String contractId, {
    bool includeItems = true,
  }) async {
    final resp = await api.getContractMigrationStatus(
      contractId: contractId,
      includeItems: includeItems,
    );
    final status = ContractMigrationStatusModel.fromResponseDto(resp);
    migrationStatusByContractId[contractId] = status;
    _syncMigrationPollingTimer();
    notifyListeners();
    return status;
  }

  Future<ContractRefreshStatusModel> requestContractRefresh(
    ContractModel contract, {
    List<String>? archiveEntryIds,
  }) async {
    final dto = await api.requestContractRefresh(
      contractId: contract.contractId,
      archiveEntryIds: archiveEntryIds,
    );
    final status = ContractRefreshStatusModel.fromDto(dto);
    refreshStatusByContractId[contract.contractId] = status;
    _syncMigrationPollingTimer();
    logStore.addAppLog(
      LogLevel.info,
      'refresh',
      'Requested refresh of missing saved files for "${contract.mappingLabel}"',
    );
    notifyListeners();
    return status;
  }

  Future<ContractRefreshStatusModel> fetchRefreshStatus(String contractId) async {
    final dto = await api.getContractRefreshStatus(contractId: contractId);
    final status = ContractRefreshStatusModel.fromDto(dto);
    refreshStatusByContractId[contractId] = status;
    _syncMigrationPollingTimer();
    notifyListeners();
    return status;
  }

  Future<void> declineIncomingSync(ContractModel contract, {String reason = 'Declined by user'}) async {
    await api.targetRejectContract(
      proposal: ContractDocumentDto.fromJson(contract.parsedDocument),
      reason: reason,
    );
    logStore.addAppLog(LogLevel.info, 'contract', 'Declined incoming sync "${contract.mappingLabel}"');
    await refreshAll();
  }

  Future<ConfirmSyncResult> confirmAndActivateSync(ContractModel contract) async {
    logStore.addAppLog(
      LogLevel.info,
      'contract',
      'Confirming & activating sync "${contract.mappingLabel}" over mTLS…',
    );
    try {
      await api.syncAndConfirmContractWithPeer(
        contractId: contract.contractId,
        revision: contract.revision,
      );
      await refreshAll();
      if (autoSyncEnabled && enablePeriodicRefresh) {
        Future<void>.delayed(const Duration(seconds: 1), () {
          _runBackgroundAutoSyncTick();
        });
      }
      return const ConfirmSyncResult(
        activatedLocally: true,
        confirmedOnPeer: true,
      );
    } catch (e) {
      await refreshLocalState(silent: true);
      final activatedLocally = contracts.any(
        (c) => c.key == contract.key && c.state == 'active',
      );
      if (activatedLocally) {
        logStore.addAppLog(
          LogLevel.warn,
          'contract',
          'Activated "${contract.mappingLabel}" locally, but peer confirmation failed: $e',
        );
        if (autoSyncEnabled && enablePeriodicRefresh) {
          Future<void>.delayed(const Duration(seconds: 1), () {
            _runBackgroundAutoSyncTick();
          });
        }
        return ConfirmSyncResult(
          activatedLocally: true,
          confirmedOnPeer: false,
          peerError: e,
        );
      }
      rethrow;
    }
  }

  /// Unified one-tap batched sync with fast initial batch (5 files / 16 MiB),
  /// ramped subsequent batches (50 files / 256 MiB), deferred high-power lock acquisition
  /// (only acquired right before uploading pending deliveries), and automatic reconnect/resume.
  Future<SyncRunResult> syncNow(
    ContractModel contract, {
    bool isBackgroundAutoSync = false,
  }) async {
    if (!isBackgroundAutoSync) {
      resetPeerBackoff();
    }
    syncingContractKeys.add(contract.key);
    syncStatusByContractKey[contract.key] = 'Checking for changes…';
    notifyListeners();

    const maxBatches = 500;

    try {
      final boundColId = contract.localSourceCollectionId ??
          _knownContractBindings[contract.contractId];
      final collectionsToScan = boundColId != null
          ? [boundColId]
          : collections.map((c) => c.collectionId).toList();

      var totalScanned = 0;
      var totalCaptured = 0;
      var totalBytesSent = 0;
      var latestCommitted = 0;

      for (var batchNum = 1; batchNum <= maxBatches; batchNum++) {
        // First batch is small so files appear on the target within 1-2 seconds;
        // subsequent batches scale up for high throughput over raw binary mTLS streaming.
        final batchMaxEntries = batchNum == 1 ? 5 : 50;
        final batchMaxBytes = batchNum == 1 ? 16 * 1024 * 1024 : 256 * 1024 * 1024;
        var batchHasMore = false;
        var batchCaptured = 0;

        for (final colId in collectionsToScan) {
          final status = batchNum == 1
              ? 'Preparing first files from "${collectionNameFor(colId)}"…'
              : 'Batch $batchNum: scanning next files… ($latestCommitted backed up)';
          syncStatusByContractKey[contract.key] = status;
          notifyListeners();

          logStore.addAppLog(
            LogLevel.info,
            'sync',
            'Batch $batchNum: scanning "${collectionNameFor(colId)}"…',
          );
          final scanSummary = await api.runScanAndCapture(
            collectionId: colId,
            options: ScanAndCaptureOptionsDto(
              forceContentVerification: false,
              maxSpoolBytes: 2147483648,
              captureEnabled: true,
              renamePolicy:
                  RenameHandlingPolicyDto.fromWire(contract.renamePolicy),
              directStreamNoSpool: true,
              maxCaptureEntries: batchMaxEntries,
              maxCaptureBytes: batchMaxBytes,
              reuseCachedEnumeration: batchNum > 1,
            ),
          );
          totalScanned = scanSummary.entriesEnumerated;
          final capturedNow = scanSummary.versionsCaptured;
          batchCaptured += capturedNow;
          totalCaptured += capturedNow;
          if (scanSummary.outcome == ScanOutcomeDto.partial) {
            batchHasMore = true;
          }
        }

        // Check whether there are actually pending files/deliveries before acquiring
        // WakeLock/WifiLock or opening an mTLS connection to the peer.
        var hasPendingWork = batchCaptured > 0 || batchHasMore;
        if (!hasPendingWork) {
          try {
            final pDto = await api.getContractProgress(
              contractId: contract.contractId,
              revision: contract.revision,
            );
            final prog = ContractProgressModel.fromDto(pDto);
            latestCommitted = prog.committedCount;
            if (prog.pendingCount + prog.inFlightCount > 0) {
              hasPendingWork = true;
            } else if (prog.committedCount == 0 &&
                !_syncedCleanContractKeys.contains(contract.key)) {
              final capturedInCols = collections
                  .where((c) => collectionsToScan.contains(c.collectionId))
                  .fold<int>(0, (sum, c) => sum + c.capturedVersionsCount);
              hasPendingWork = capturedInCols > 0;
            }
          } catch (_) {
            hasPendingWork = !isBackgroundAutoSync;
          }
        }

        if (!hasPendingWork) {
          _syncedCleanContractKeys.add(contract.key);
          break;
        }

        _syncedCleanContractKeys.remove(contract.key);

        final targetName = peerNameFor(contract.targetDeviceId);
        final sendStatus = batchNum == 1
            ? 'Uploading batch 1 to $targetName…'
            : 'Uploading batch $batchNum to $targetName… ($latestCommitted backed up)';
        syncStatusByContractKey[contract.key] = sendStatus;
        notifyListeners();

        // Acquire high-power WakeLock + low-latency WifiLock ONLY right before uploading.
        _lifecycle.highPowerUploadActive = true;
        await _updateAndroidBackgroundService(activeStatus: sendStatus);

        logStore.addAppLog(
          LogLevel.info,
          'sync',
          'Batch $batchNum: transferring "${contract.mappingLabel}" to $targetName…',
        );

        // Poll live batch progress every 400ms ONLY while UI is in foreground.
        final Timer? batchProgressTimer = _isAppForeground
            ? Timer.periodic(
                const Duration(milliseconds: 400),
                (_) => pollActiveTransfers(),
              )
            : null;
        late final TransferRunSummaryDto xferResp;
        try {
          // Automatic reconnect & resume on transient Wi-Fi / peer connection drops
          xferResp = await _runRemoteIngestionWithRetry(
            contract: contract,
            targetName: targetName,
            allowLanDiscoveryRetry: _isAppForeground && !isBackgroundAutoSync,
          );
        } finally {
          batchProgressTimer?.cancel();
          activeTransfersByContractKey.remove(contract.key);
        }

        latestCommitted = xferResp.deliveriesCommitted;
        final batchBytesSent = xferResp.bytesSentInSession;
        totalBytesSent += batchBytesSent;

        logStore.addAppLog(
          LogLevel.info,
          'sync',
          'Batch $batchNum finished: committed=$latestCommitted, batch_sent=${formatBytes(batchBytesSent)}',
        );

        await refreshLocalState(silent: true);

        if (!batchHasMore || (batchCaptured == 0 && batchBytesSent == 0)) {
          if (batchCaptured == 0 && batchBytesSent == 0) {
            _syncedCleanContractKeys.add(contract.key);
          }
          break;
        }
      }

      return SyncRunResult(
        scannedFiles: totalScanned,
        newlyCaptured: totalCaptured,
        deliveriesCommitted: latestCommitted,
        bytesSent: totalBytesSent,
      );
    } catch (e) {
      logStore.addAppLog(LogLevel.error, 'sync', 'Sync "${contract.mappingLabel}" failed: $e');
      if (e is OrcsyncBackendException && e.code == 'revoked') {
        await refreshLocalState(silent: true);
      } else {
        await _pullLogsAndAudit();
      }
      rethrow;
    } finally {
      _lifecycle.highPowerUploadActive = false;
      syncingContractKeys.remove(contract.key);
      syncStatusByContractKey.remove(contract.key);
      activeTransfersByContractKey.remove(contract.key);
      if (!_disposed) notifyListeners();
      await _updateAndroidBackgroundService();
    }
  }

  Future<TransferRunSummaryDto> _runRemoteIngestionWithRetry({
    required ContractModel contract,
    required String targetName,
    required bool allowLanDiscoveryRetry,
  }) async {
    // In background auto-sync, fail fast without MulticastLock / UDP discovery storms so
    // exponential backoff handles unreachable peers cleanly.
    final backoffSeconds = allowLanDiscoveryRetry ? const [1, 2, 4] : const <int>[];
    Object? lastError;

    for (var attempt = 0; attempt <= backoffSeconds.length; attempt++) {
      try {
        final summary = await api.runRemoteIngestion(
          targetAddr: '',
          contractId: contract.contractId,
          revision: contract.revision,
        );
        if (_recordPeerReachable(contract.targetDeviceId) && !_disposed) {
          notifyListeners();
        }
        return summary;
      } catch (e) {
        lastError = e;
        final isRetryable = _isRetryableNetworkError(e);
        if (!isRetryable || attempt >= backoffSeconds.length) {
          if (isRetryable && _recordPeerOffline(contract.targetDeviceId) && !_disposed) {
            notifyListeners();
          }
          rethrow;
        }
        final waitSec = backoffSeconds[attempt];
        final retryMsg = attempt == 0
            ? 'Could not reach $targetName — rediscovering address on Wi-Fi…'
            : 'Connection to $targetName interrupted — reconnecting in ${waitSec}s (${attempt + 1}/${backoffSeconds.length})…';
        syncStatusByContractKey[contract.key] = retryMsg;
        logStore.addAppLog(LogLevel.warn, 'network', retryMsg);
        if (!_disposed) notifyListeners();
        if (attempt == 0 && allowLanDiscoveryRetry) {
          await discoverLanPeers(reason: 'sync_retry', triggerRefresh: false);
        } else {
          await Future<void>.delayed(Duration(seconds: waitSec));
        }
      }
    }
    throw lastError!;
  }

  bool _isRetryableNetworkError(Object e) {
    if (e is OrcsyncBackendException) {
      if (e.disposition == 'retryable' || e.code == 'peer_unavailable') {
        return true;
      }
      final msg = e.message.toLowerCase();
      return msg.contains('broken pipe') ||
          msg.contains('connection reset') ||
          msg.contains('connection closed') ||
          msg.contains('unexpected eof') ||
          msg.contains('timed out');
    }
    return e is SocketException || e is TimeoutException;
  }

  Future<int> syncAllActive() async {
    if (isSyncingAll) return 0;
    isSyncingAll = true;
    notifyListeners();
    var totalCommitted = 0;
    try {
      for (final c in activeOutgoingContracts) {
        if (!isPeerReachableForAutoSync(c.targetDeviceId)) continue;
        final res = await syncNow(c);
        totalCommitted += res.deliveriesCommitted;
      }
      return totalCommitted;
    } finally {
      isSyncingAll = false;
      notifyListeners();
    }
  }

  void _replaceContractStateInMemory(String contractKey, String nextState) {
    contracts = contracts
        .map((c) => c.key == contractKey ? c.copyWithState(nextState) : c)
        .toList(growable: false);
  }

  Future<void> _setContractPausedOptimistic(
    ContractModel contract, {
    required bool pause,
  }) async {
    final targetState = pause ? 'paused' : 'active';
    var previousState = contract.state;
    for (final c in contracts) {
      if (c.key == contract.key) {
        previousState = c.state;
        break;
      }
    }

    _optimisticContractStates[contract.key] = targetState;
    _replaceContractStateInMemory(contract.key, targetState);
    if (!_disposed) notifyListeners();

    final prevOp = _pendingContractToggleOps[contract.key] ?? Future<void>.value();
    final completer = Completer<void>();
    _pendingContractToggleOps[contract.key] = completer.future;

    try {
      await prevOp.catchError((_) {});
      if (pause) {
        await api.pauseContract(
          contractId: contract.contractId,
          revision: contract.revision,
        );
        logStore.addAppLog(LogLevel.info, 'contract', 'Paused "${contract.mappingLabel}"');
      } else {
        await api.resumeContract(
          contractId: contract.contractId,
          revision: contract.revision,
        );
        logStore.addAppLog(LogLevel.info, 'contract', 'Resumed "${contract.mappingLabel}"');
      }
      if (_optimisticContractStates[contract.key] == targetState) {
        _optimisticContractStates.remove(contract.key);
      }
      if (!_disposed) {
        unawaited(refreshAll(silent: true));
      }
    } catch (e) {
      if (_optimisticContractStates[contract.key] == targetState) {
        _optimisticContractStates.remove(contract.key);
        _replaceContractStateInMemory(contract.key, previousState);
        if (!_disposed) notifyListeners();
      }
      rethrow;
    } finally {
      if (identical(_pendingContractToggleOps[contract.key], completer.future)) {
        _pendingContractToggleOps.remove(contract.key);
      }
      if (!completer.isCompleted) completer.complete();
    }
  }

  Future<void> pauseContract(ContractModel contract) =>
      _setContractPausedOptimistic(contract, pause: true);

  Future<void> resumeContract(ContractModel contract) =>
      _setContractPausedOptimistic(contract, pause: false);

  Future<void> revokeContract(ContractModel contract) async {
    await api.revokeContract(
      contractId: contract.contractId,
      revision: contract.revision,
    );
    logStore.addAppLog(
      LogLevel.warn,
      'contract',
      'Permanently stopped "${contract.mappingLabel}" and notified peer',
    );
    await refreshAll();
  }

  Future<void> deleteContract(ContractModel contract) async {
    await api.deleteContract(
      contractId: contract.contractId,
      revision: contract.revision,
    );
    logStore.addAppLog(
      LogLevel.info,
      'contract',
      'Deleted disabled sync "${contract.mappingLabel}" from this device',
    );
    await refreshAll();
  }

  Future<void> cancelActiveTransfers() async {
    try {
      await backend.cancelActiveTransfers();
    } catch (_) {}
    activeTransfersByContractKey.clear();
    if (!_disposed) notifyListeners();
  }

  Future<void> pollActiveTransfers() async {
    if (_pollingTransfers) return;
    _pollingTransfers = true;
    try {
      final dtos = await api.getActiveTransfers();
      final items = dtos.map(ActiveTransferModel.fromDto).toList();
      final nextMap = <String, ActiveTransferModel>{};
      var hasDownloadsNow = false;
      for (final item in items) {
        nextMap[item.contractKey] = item;
        if (item.isDownloading) hasDownloadsNow = true;
      }

      final changed = nextMap.length != activeTransfersByContractKey.length ||
          nextMap.entries.any((e) {
            final prev = activeTransfersByContractKey[e.key];
            return prev == null ||
                prev.batchBytesTransferred != e.value.batchBytesTransferred ||
                prev.batchFilesDone != e.value.batchFilesDone ||
                prev.currentFileName != e.value.currentFileName ||
                prev.phase != e.value.phase;
          });

      activeTransfersByContractKey
        ..clear()
        ..addAll(nextMap);

      if (nextMap.isNotEmpty && isDirectLinkActive) {
        _resetDirectLinkIdleTimer();
      }

      if (changed) {
        notifyListeners();
      }

      // Immediately refresh counts/archive when an incoming download batch finishes
      if (_hadActiveDownloads && !hasDownloadsNow && !isRefreshing) {
        _hadActiveDownloads = false;
        await refreshLocalState(silent: true);
      } else {
        _hadActiveDownloads = hasDownloadsNow;
      }
    } catch (_) {
      // Backends without get_active_transfers silently skip
    } finally {
      _pollingTransfers = false;
    }
  }

  Future<String?> exportArchiveEntry(ArchiveEntryModel entry) async {
    final dest = await platformIo.pickExportFilePath(
      suggestedFilename: entry.filename,
      fallbackDir: joinLocalFolder(backend.dataDir, 'exports'),
    );
    if (dest == null) return null;
    await api.exportArchiveEntry(
      archiveEntryId: entry.archiveEntryId,
      destinationPath: dest,
    );
    logStore.addAppLog(LogLevel.info, 'archive', 'Exported ${entry.filename} to $dest');
    await platformIo.shareExportedFileIfMobile(dest, '*/*');
    return dest;
  }

  Future<String?> downloadLogs({
    String levelFilter = 'all',
    String query = '',
  }) async {
    await _pullLogsAndAudit();
    final content = logStore.buildExportDocument(
      diagnostics: diagnostics,
      levelFilter: levelFilter,
      query: query,
    );
    final filename = logStore.suggestedExportFilename(diagnostics);
    final savedPath = await platformIo.exportTextFile(
      suggestedFilename: filename,
      content: content,
      fallbackDir: backend.dataDir.isNotEmpty
          ? joinLocalFolder(backend.dataDir, 'log_exports')
          : null,
    );
    if (savedPath != null) {
      logStore.addAppLog(LogLevel.info, 'logs', 'Exported diagnostic logs to $savedPath');
      notifyListeners();
    }
    return savedPath;
  }

  /// Gracefully shuts down the local desktop daemon (`orcsync-daemon`) and
  /// closes the desktop application completely (removing any tray icon).
  Future<void> quitDesktopApplication() async {
    if (_isQuittingDesktopApp) return;
    _isQuittingDesktopApp = true;
    try {
      final b = backend;
      if (b is DesktopIpcBackend) {
        await b.shutdownDaemon();
      }
    } catch (_) {}
    if (Platform.isWindows) {
      try {
        await _desktopTrayChannel.invokeMethod<void>('quitApp');
        return;
      } catch (_) {}
    }
    exit(0);
  }

  Future<void> updateDisplayName(String newName) async {
    await api.updateDisplayName(displayName: newName.trim());
    logStore.addAppLog(LogLevel.info, 'settings', 'Updated device display name to "$newName"');
    await refreshAll();
  }

  Future<void> updateFixedPeerPort(int? port) async {
    fixedPeerPort = port;
    await _saveLocalSettings();
    logStore.addAppLog(
      LogLevel.info,
      'settings',
      'Restarting listener with port ${port ?? "auto"}…',
    );
    await backend.restartWithPeerPort(port);
    await refreshAll();
  }

  Future<void> clearCachedSuggestions() async {
    await suggestionCache.clear();
    logStore.addAppLog(LogLevel.info, 'settings', 'Cleared cached contract suggestions');
    notifyListeners();
  }

  // ---------------------------------------------------------------------------
  // Android Wi-Fi Direct ("Direct Link") orchestration (ADR-0005 D2–D6)
  // ---------------------------------------------------------------------------

  bool get isDirectLinkSupported => wifiDirect.isSupported;
  bool get isDirectLinkActive => directLinkState.isActive;

  /// Paired non-revoked peers that have cached Direct Link credentials for 1-tap reconnect.
  List<TrustedPeerModel> get directLinkReconnectPeers => peers
      .where((p) => !p.revoked && peerIdsWithDirectCredentials.contains(p.deviceId))
      .toList(growable: false);

  String get directLinkBannerSubtitle {
    if (directLinkPeerName != null && directLinkPeerName!.isNotEmpty) {
      return directLinkPeerName!;
    }
    if (directLinkState.isHost) {
      if (directLinkState.clientCount > 0) {
        return '${directLinkState.clientCount} device(s) connected';
      }
      return 'Waiting to join';
    }
    if (directLinkState.status == WifiDirectStatus.joining) {
      return 'Connecting…';
    }
    return 'Connected';
  }

  int _localPeerPort() {
    final listen = diagnostics?.peerListenAddr?.trim() ?? '';
    final colon = listen.lastIndexOf(':');
    if (colon > 0 && colon < listen.length - 1) {
      final parsed = int.tryParse(listen.substring(colon + 1));
      if (parsed != null && parsed > 0 && parsed <= 65535) return parsed;
    }
    return fixedPeerPort ?? 49210;
  }

  int _portFromEndpoint(String? endpointAddr) {
    final ep = endpointAddr?.trim() ?? '';
    final colon = ep.lastIndexOf(':');
    if (colon > 0 && colon < ep.length - 1) {
      final parsed = int.tryParse(ep.substring(colon + 1));
      if (parsed != null && parsed > 0 && parsed <= 65535) return parsed;
    }
    return 49210;
  }

  /// Hydrates active Wi-Fi Direct (`192.168.49.x`) peer endpoints learned by Rust core
  /// (from Joiner unicast `AnnounceDirectPresence` or mTLS `ReconcileContracts`) so the
  /// Host immediately badges joined peers as **Direct Link** instead of Wi-Fi.
  Future<bool> _syncEphemeralDirectEndpointsFromCore() async {
    try {
      final entries = await api.listEphemeralPeerEndpoints();
      var changed = false;
      final nextIds = entries.map((e) => e.peerDeviceId).toSet();

      for (final staleId in List<String>.of(_coreEphemeralPeerIds)) {
        if (!nextIds.contains(staleId)) {
          _coreEphemeralPeerIds.remove(staleId);
          if (_directLinkEndpointsByPeerId.remove(staleId) != null) {
            final prev = peerReachabilityById[staleId];
            if (prev != null && prev.state == PeerReachabilityState.directLink) {
              peerReachabilityById[staleId] = prev.copyWith(
                state: PeerReachabilityState.offline,
                clearActiveEndpoint: true,
                lastCheckedAt: DateTime.now().toUtc(),
              );
            }
            changed = true;
          }
        }
      }

      for (final entry in entries) {
        final pid = entry.peerDeviceId;
        final ep = entry.endpointAddr;
        final isRevoked = peers.any((p) => p.deviceId == pid && p.revoked);
        if (isRevoked) continue;
        _coreEphemeralPeerIds.add(pid);
        if (_directLinkEndpointsByPeerId[pid] != ep) {
          _directLinkEndpointsByPeerId[pid] = ep;
          changed = true;
        }
        if (_recordPeerReachable(pid, activeEndpoint: ep)) {
          changed = true;
        }
      }

      if (isDirectLinkActive && directLinkState.isHost) {
        if (entries.isNotEmpty) {
          final firstId = entries.first.peerDeviceId;
          final label = entries.length == 1
              ? peerNameFor(firstId)
              : '${peerNameFor(firstId)} + ${entries.length - 1} more';
          if (directLinkPeerId != firstId || directLinkPeerName != label) {
            directLinkPeerId = firstId;
            directLinkPeerName = label;
            changed = true;
          }
        } else if (directLinkPeerId != null || directLinkPeerName != null) {
          directLinkPeerId = null;
          directLinkPeerName = null;
          changed = true;
        }
      }

      return changed;
    } catch (_) {
      return false;
    }
  }

  /// Lightweight local-only sync called while hosting Direct Link to surface newly
  /// joined Direct Link peers and newly exchanged reverse Direct Link credentials.
  Future<void> syncDirectLinkHostState() async {
    if (_disposed) return;
    var changed = await _syncEphemeralDirectEndpointsFromCore();
    try {
      final credIds = (await api.listPeerDirectCredentialIds()).toSet();
      if (credIds.length != peerIdsWithDirectCredentials.length ||
          !credIds.containsAll(peerIdsWithDirectCredentials)) {
        peerIdsWithDirectCredentials = credIds;
        _syncReachabilityMetadataFromLocalState();
        changed = true;
      }
    } catch (_) {}
    if (changed && !_disposed) {
      notifyListeners();
    }
  }

  void _ensureDirectLinkEventSubscription() {
    if (!isDirectLinkSupported || _directLinkEventSub != null) return;
    _directLinkEventSub = wifiDirect.events().listen((event) {
      if (_disposed) return;
      final wasActive = directLinkState.isActive;
      directLinkState = event;
      if (event.status == WifiDirectStatus.disconnected && wasActive) {
        unawaited(_handleUnexpectedDirectLinkDrop());
        return;
      }
      if (event.status == WifiDirectStatus.connected && event.isHost) {
        _resetDirectLinkIdleTimer();
        unawaited(syncDirectLinkHostState());
        unawaited(refreshLocalState(silent: true));
        unawaited(syncPeerControlPlane(force: true));
        // Follow up briefly after DHCP + Joiner unicast presence / ReconcileContracts settle
        Future<void>.delayed(const Duration(milliseconds: 900), () {
          if (!_disposed && isDirectLinkActive && directLinkState.isHost) {
            unawaited(syncDirectLinkHostState());
            unawaited(syncPeerControlPlane(force: true));
          }
        });
      }
      notifyListeners();
    });
  }

  Future<void> _handleUnexpectedDirectLinkDrop() async {
    _cancelDirectLinkIdleTimer();
    directLinkState = const WifiDirectState.idle();
    directLinkPeerId = null;
    directLinkPeerName = null;
    directLinkQrPayload = null;
    directLinkStatusMessage = 'Direct Link disconnected';
    clearAllDirectLinkReachability();
    try {
      await api.clearEphemeralPeerEndpoints();
    } catch (_) {}
    await _updateAndroidBackgroundService();
    if (!_disposed) notifyListeners();
  }

  void _resetDirectLinkIdleTimer() {
    _directLinkIdleTimer?.cancel();
    _directLinkIdleTimer = null;
    if (_disposed || !isDirectLinkActive) return;
    _directLinkIdleTimer = Timer(directLinkIdleTimeout, () {
      if (_disposed || !isDirectLinkActive) return;
      if (syncingContractKeys.isNotEmpty ||
          activeTransfersByContractKey.isNotEmpty ||
          hasActiveMigrationOrRefresh) {
        _resetDirectLinkIdleTimer();
        return;
      }
      logStore.addAppLog(
        LogLevel.info,
        'direct_link',
        'Direct Link idle timeout reached — ending Direct Link automatically',
      );
      unawaited(stopDirectLink());
    });
  }

  void _cancelDirectLinkIdleTimer() {
    _directLinkIdleTimer?.cancel();
    _directLinkIdleTimer = null;
  }

  /// Host mode (Android-only): starts a Wi-Fi Direct group with persistent credentials,
  /// enables the passive UDP 42024 responder for Joiner unicast presence, and generates
  /// an `orcsync://direct?v=1` QR payload carrying a fresh 5-minute Pairing v2 token.
  Future<void> startDirectHost() async {
    if (!isDirectLinkSupported) {
      throw UnsupportedError('Direct Link is only supported on Android');
    }
    if (isDirectLinkBusy) return;
    isDirectLinkBusy = true;
    directLinkStatusMessage = 'Starting Direct Link…';
    notifyListeners();
    try {
      var granted = await wifiDirect.hasPermissions();
      if (!granted) {
        granted = await wifiDirect.requestPermissions();
      }
      if (!granted) {
        throw Exception(
          'Nearby Wi-Fi device permission is required to host a Direct Link.',
        );
      }

      _ensureDirectLinkEventSubscription();
      final creds = await api.getOrCreateDirectLinkCredentials();
      final state = await wifiDirect.startDirectHost(
        ssid: creds.ssid,
        passphrase: creds.passphrase,
      );
      directLinkState = state;
      directLinkPeerId = null;
      directLinkPeerName = null;

      // Passive UDP 42024 responder lets Joiners announce their 192.168.49.x:<port>
      // via unicast UDP (no MulticastLock needed for unicast).
      try {
        await api.setLanDiscoveryResponder(enabled: true, discoveryPort: 42024);
      } catch (_) {}

      await _buildHostDirectQrPayload(
        ssid: state.ssid ?? creds.ssid,
        passphrase: state.passphrase ?? creds.passphrase,
        hostIp: state.hostIp ?? '192.168.49.1',
      );
      directLinkStatusMessage = 'Hosting Direct Link • Ready for another device';
      _resetDirectLinkIdleTimer();
      await _updateAndroidBackgroundService();
      logStore.addAppLog(
        LogLevel.info,
        'direct_link',
        'Started Direct Link host on ${state.hostIp ?? "192.168.49.1"}',
      );
    } catch (e) {
      directLinkStatusMessage = 'Could not start Direct Link';
      rethrow;
    } finally {
      isDirectLinkBusy = false;
      if (!_disposed) notifyListeners();
    }
  }

  Future<void> refreshDirectHostQr() async {
    if (!directLinkState.isActive || !directLinkState.isHost) return;
    final ssid = directLinkState.ssid;
    final pass = directLinkState.passphrase;
    if (ssid == null || pass == null) return;
    await _buildHostDirectQrPayload(
      ssid: ssid,
      passphrase: pass,
      hostIp: directLinkState.hostIp ?? '192.168.49.1',
    );
    if (!_disposed) notifyListeners();
  }

  Future<void> _buildHostDirectQrPayload({
    required String ssid,
    required String passphrase,
    required String hostIp,
  }) async {
    final hostEndpoint = '$hostIp:${_localPeerPort()}';
    final offer = await api.startPairingSessionV2(
      endpointAddr: hostEndpoint,
      ttlSecs: 300,
    );
    directLinkQrPayload = PairingInviteCodec.encodeDirectLink(
      DirectLinkInviteModel(
        ssid: ssid,
        passphrase: passphrase,
        endpointAddr: hostEndpoint,
        deviceId: offer.deviceId,
        displayName: offer.displayName,
        certFingerprintBlake3: offer.certFingerprintBlake3,
        pairingToken: offer.pairingToken,
        expiresAt: offer.expiresAt,
      ),
    );
  }

  /// Joiner mode via scanned `orcsync://direct?v=1` QR (ADR-0005 D3).
  /// Validates revoked/fingerprint invariants BEFORE touching Android Wi-Fi.
  /// Skips pairing for already-trusted peers; initiates Pairing v2 for new devices.
  Future<DirectLinkJoinResult> joinDirectLinkFromQr(
    DirectLinkInviteModel invite,
  ) async {
    if (!isDirectLinkSupported) {
      throw UnsupportedError('Direct Link is only supported on Android');
    }
    if (invite.deviceId == myDeviceId) {
      throw const DirectLinkSecurityException(
        "That's this device's own Direct Link code. Scan another Android phone's code.",
      );
    }

    TrustedPeerModel? existingPeer;
    for (final p in peers) {
      if (p.deviceId == invite.deviceId) {
        existingPeer = p;
        break;
      }
    }
    if (existingPeer != null) {
      if (existingPeer.revoked) {
        throw const DirectLinkSecurityException(
          'This device was revoked. Forget it in Devices to pair again.',
        );
      }
      if (existingPeer.certFingerprintBlake3.toLowerCase() !=
          invite.certFingerprintBlake3.toLowerCase()) {
        throw const DirectLinkSecurityException(
          'Security mismatch: device fingerprint does not match the paired device.',
        );
      }
    }

    if (isDirectLinkBusy) {
      throw StateError('A Direct Link operation is already in progress.');
    }
    isDirectLinkBusy = true;
    directLinkStatusMessage = 'Joining ${invite.displayName}…';
    notifyListeners();

    try {
      // Request Nearby Wi-Fi Devices permission so primary WifiP2pManager.connect() works
      // without OS prompts; if declined, WifiDirectManager still falls back cleanly to WifiNetworkSpecifier.
      if (!await wifiDirect.hasPermissions()) {
        await wifiDirect.requestPermissions();
      }
      _ensureDirectLinkEventSubscription();
      final state = await wifiDirect.joinDirectGroup(
        ssid: invite.ssid,
        passphrase: invite.passphrase,
      );
      directLinkState = state;
      final hostIp = state.hostIp ?? invite.hostIp;
      final hostEndpoint = '$hostIp:${invite.peerPort}';
      directLinkPeerId = invite.deviceId;
      directLinkPeerName = existingPeer?.displayName ?? invite.displayName;
      directLinkQrPayload = null;
      _resetDirectLinkIdleTimer();
      await _updateAndroidBackgroundService();

      if (existingPeer != null) {
        await api.savePeerDirectCredentials(
          peerDeviceId: existingPeer.deviceId,
          ssid: invite.ssid,
          passphrase: invite.passphrase,
        );
        await api.setEphemeralPeerEndpoint(
          peerDeviceId: existingPeer.deviceId,
          endpointAddr: hostEndpoint,
        );
        setPeerDirectLinkReachability(
          existingPeer.deviceId,
          active: true,
          activeEndpoint: hostEndpoint,
        );
        try {
          await api.announceDirectPresence(
            targetHostIp: hostIp,
            discoveryPort: 42024,
          );
        } catch (_) {}
        directLinkStatusMessage =
            'Connected directly to ${existingPeer.displayName}';
        logStore.addAppLog(
          LogLevel.info,
          'direct_link',
          'Joined Direct Link for already-trusted peer ${existingPeer.displayName} ($hostEndpoint)',
        );
        await refreshLocalState(silent: true);
        unawaited(syncPeerControlPlane(force: true));
        return DirectLinkJoinResult(
          alreadyTrusted: true,
          peerDeviceId: existingPeer.deviceId,
          peerDisplayName: existingPeer.displayName,
          hostIp: hostIp,
          peerPort: invite.peerPort,
          directSsid: invite.ssid,
          directPassphrase: invite.passphrase,
        );
      }

      // New device: run Pairing v2 over the freshly established Direct Link.
      final offerV2 = PairingOfferV2Model(
        version: 2,
        deviceId: invite.deviceId,
        displayName: invite.displayName,
        endpointAddr: hostEndpoint,
        certFingerprintBlake3: invite.certFingerprintBlake3,
        pairingToken: invite.pairingToken,
        expiresAt: invite.expiresAt,
      );
      final session = await initiateQrPairingV2(offerV2);
      directLinkStatusMessage =
          'Waiting for ${invite.displayName} to approve pairing…';
      return DirectLinkJoinResult(
        alreadyTrusted: false,
        peerDeviceId: invite.deviceId,
        peerDisplayName: invite.displayName,
        pendingPairingSession: session,
        hostIp: hostIp,
        peerPort: invite.peerPort,
        directSsid: invite.ssid,
        directPassphrase: invite.passphrase,
      );
    } finally {
      isDirectLinkBusy = false;
      if (!_disposed) notifyListeners();
    }
  }

  /// Finalizes Direct Link setup after Host approves a new device's Pairing v2 request:
  /// caches Host's Direct Link credentials for future 1-tap reconnect, activates the
  /// ephemeral endpoint, and announces Joiner's presence to Host.
  Future<void> completeDirectLinkPairingAfterApproval({
    required String peerDeviceId,
    required String peerDisplayName,
    required String hostIp,
    required int peerPort,
    required String ssid,
    required String passphrase,
  }) async {
    final hostEndpoint = '$hostIp:$peerPort';
    await api.savePeerDirectCredentials(
      peerDeviceId: peerDeviceId,
      ssid: ssid,
      passphrase: passphrase,
    );
    await api.setEphemeralPeerEndpoint(
      peerDeviceId: peerDeviceId,
      endpointAddr: hostEndpoint,
    );
    directLinkPeerId = peerDeviceId;
    directLinkPeerName = peerDisplayName;
    setPeerDirectLinkReachability(
      peerDeviceId,
      active: true,
      activeEndpoint: hostEndpoint,
    );
    try {
      await api.announceDirectPresence(
        targetHostIp: hostIp,
        discoveryPort: 42024,
      );
    } catch (_) {}
    directLinkStatusMessage = 'Paired & connected directly to $peerDisplayName';
    _resetDirectLinkIdleTimer();
    await refreshLocalState(silent: true);
    unawaited(syncPeerControlPlane(force: true));
    if (!_disposed) notifyListeners();
  }

  /// 1-tap Direct Link reconnect for already-paired peers with cached Direct credentials (ADR-0005 D4).
  Future<void> connectDirectToPeer(TrustedPeerModel peer) async {
    if (!isDirectLinkSupported) {
      throw UnsupportedError('Direct Link is only supported on Android');
    }
    if (peer.revoked) {
      throw const DirectLinkSecurityException(
        'Cannot connect directly to a revoked device.',
      );
    }
    if (isDirectLinkBusy) return;
    isDirectLinkBusy = true;
    directLinkStatusMessage = 'Connecting directly to ${peer.displayName}…';
    notifyListeners();
    try {
      final resp = await api.getPeerDirectCredentials(peerDeviceId: peer.deviceId);
      final creds = resp.credentials;
      if (creds == null) {
        throw Exception(
          'No saved Direct Link credentials for ${peer.displayName}. Scan their Direct Link QR code once first.',
        );
      }

      if (!await wifiDirect.hasPermissions()) {
        await wifiDirect.requestPermissions();
      }
      _ensureDirectLinkEventSubscription();
      final state = await wifiDirect.joinDirectGroup(
        ssid: creds.ssid,
        passphrase: creds.passphrase,
      );
      directLinkState = state;
      final hostIp = state.hostIp ?? '192.168.49.1';
      final port = _portFromEndpoint(peer.endpointAddr);
      final hostEndpoint = '$hostIp:$port';

      await api.setEphemeralPeerEndpoint(
        peerDeviceId: peer.deviceId,
        endpointAddr: hostEndpoint,
      );
      directLinkPeerId = peer.deviceId;
      directLinkPeerName = peer.displayName;
      directLinkQrPayload = null;
      setPeerDirectLinkReachability(
        peer.deviceId,
        active: true,
        activeEndpoint: hostEndpoint,
      );
      try {
        await api.announceDirectPresence(
          targetHostIp: hostIp,
          discoveryPort: 42024,
        );
      } catch (_) {}
      directLinkStatusMessage = 'Connected directly to ${peer.displayName}';
      _resetDirectLinkIdleTimer();
      await _updateAndroidBackgroundService();
      logStore.addAppLog(
        LogLevel.info,
        'direct_link',
        'Reconnected directly to ${peer.displayName} ($hostEndpoint)',
      );
      await refreshLocalState(silent: true);
      unawaited(syncPeerControlPlane(force: true));
    } finally {
      isDirectLinkBusy = false;
      if (!_disposed) notifyListeners();
    }
  }

  /// Unconditionally tears down Direct Link per ADR-0005 D6:
  /// 1) cancelActiveTransfers, 2) clearEphemeralPeerEndpoints, 3) wifiDirect.stopAll().
  Future<void> stopDirectLink() async {
    _cancelDirectLinkIdleTimer();
    final wasHost = directLinkState.isHost;
    try {
      await backend.cancelActiveTransfers();
    } catch (_) {}
    try {
      await api.clearEphemeralPeerEndpoints();
    } catch (_) {}
    await wifiDirect.stopAll();
    if (wasHost) {
      try {
        await api.cancelPairingSessionV2();
      } catch (_) {}
      if (!_lifecycle.foregroundResponderActive) {
        try {
          await api.setLanDiscoveryResponder(enabled: false, discoveryPort: 42024);
        } catch (_) {}
      }
    }
    directLinkState = const WifiDirectState.idle();
    directLinkPeerId = null;
    directLinkPeerName = null;
    directLinkQrPayload = null;
    directLinkStatusMessage = null;
    clearAllDirectLinkReachability();
    await _updateAndroidBackgroundService();
    logStore.addAppLog(LogLevel.info, 'direct_link', 'Ended Direct Link session');
    if (!_disposed) notifyListeners();
  }

  /// Rotates this device's local Direct Link SSID & passphrase (Settings action, ADR-0005 D5).
  Future<void> rotateDirectLinkCredentials() async {
    if (isDirectLinkActive && directLinkState.isHost) {
      await stopDirectLink();
    }
    await api.rotateDirectLinkCredentials();
    logStore.addAppLog(
      LogLevel.info,
      'direct_link',
      'Rotated local Direct Link SSID and passphrase',
    );
    if (!_disposed) notifyListeners();
  }

  static TargetNamingPolicyDto _defaultNamingPolicyDto() =>
      const TargetNamingPolicyDto(
        caseSensitivity: CaseSensitivityDto.caseInsensitivePreserving,
        unicodeNormalization: UnicodeNormalizationPolicyDto.nfc,
        maxComponentBytes: 200,
        maxRelativePathBytes: 1024,
        rejectWindowsReservedNames: true,
        rejectTrailingDotsAndSpaces: true,
      );

  @override
  void dispose() {
    if (Platform.isWindows) {
      try {
        _desktopTrayChannel.setMethodCallHandler(null);
      } catch (_) {}
    }
    _cancelDirectLinkIdleTimer();
    _directLinkEventSub?.cancel();
    _directLinkEventSub = null;
    if (isDirectLinkActive) {
      unawaited(wifiDirect.stopAll());
    }
    _lifecycle.dispose();
    backend.dispose();
    super.dispose();
  }
}
