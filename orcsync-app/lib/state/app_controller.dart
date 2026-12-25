import 'dart:async';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart' show ThemeMode;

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
import 'catalog_settings_controller.dart';
import 'contract_actions_controller.dart';
import 'direct_link_controller.dart';
import 'peer_actions_controller.dart';
import 'peer_reachability_store.dart';
import 'sync_feed_controller.dart';
import 'sync_lifecycle_coordinator.dart';

export 'catalog_settings_controller.dart';
export 'contract_actions_controller.dart';
export 'direct_link_controller.dart';
export 'peer_actions_controller.dart';
export 'peer_reachability_store.dart';
export 'sync_feed_controller.dart';

/// Central reactive state coordinator for the Orcsync App (spec/app.md).
///
/// Composes focused domain state modules under `lib/state/` ([reachability],
/// [directLink], [feed], [peerActions], [contractActions], [catalogSettings])
/// while owning the shared local snapshot, core push-event stream (`backend.events`),
/// and coalesced local/control-plane refresh lifecycle.
class AppController extends ChangeNotifier {
  final OrcsyncBackend backend;
  late final OrcsyncApiClient api = OrcsyncApiClient(backend);
  final PlatformIoService platformIo;
  final WifiDirectService wifiDirect;
  final AppLogStore logStore;
  late final ContractSuggestionCache suggestionCache;
  final bool enablePeriodicRefresh;
  final Duration directLinkIdleTimeout;

  late final PeerReachabilityStore reachability;
  late final DirectLinkController directLink;
  late final SyncFeedController feed;
  late final PeerActionsController peerActions;
  late final ContractActionsController contractActions;
  late final CatalogSettingsController catalogSettings;
  late final SyncLifecycleCoordinator _lifecycle;

  bool isInitializing = true;
  bool isRefreshing = false;
  FriendlyError? startupError;
  FriendlyError? bannerError;

  NodeDiagnostics? diagnostics;
  PairingOfferDto? myPairingOffer;
  List<TrustedPeerRecordDto> peers = const [];
  List<PeerDiscoveryBeaconDto> discoveredPeers = const [];
  List<PendingPairingRequestDto> pendingPairingRequests = const [];
  List<SourceCollectionOverviewDto> collections = const [];
  List<ContractModel> contracts = const [];
  List<ArchiveEntryRecordDto> archiveEntries = const [];
  List<ReceivedDestinationSummaryDto> receivedDestinations = const [];
  List<FileTypeMappingRecordDto> fileTypeMappings = const [];
  List<OrganizationPresetRecordDto> organizationPresets = const [];

  final Map<String, ActiveTransferSnapshotDto> activeTransfersByContractKey = {};
  final Map<String, ContractMigrationStatusModel> migrationStatusByContractId = {};
  final Map<String, ContractRefreshStatusSummaryDto> refreshStatusByContractId = {};

  @visibleForTesting
  final Duration wifiSettleDelay;
  @visibleForTesting
  final bool enableStartupFolderPrompt;
  bool _dismissedStartupFolderPrompt = false;
  bool _pollingTransfers = false;
  bool _hadActiveDownloads = false;
  bool _isSyncingControlPlane = false;
  StreamSubscription<SequencedManagementEventDto>? _coreEventSub;
  Timer? _domainRefreshDebounce;
  Timer? _feedRefreshDebounce;
  Future<void>? _activeRefreshFuture;
  bool _pendingForceRefresh = false;
  final Map<
          String,
          ({
            bool readyToConfirm,
            String? pendingTemplate,
            String? sharedPreview
          })> _remoteContractHints = {};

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

    reachability = PeerReachabilityStore(
      api: api,
      logStore: this.logStore,
      isDisposed: () => _disposed,
      isAppForeground: () => _isAppForeground,
      isSyncingControlPlane: () => _isSyncingControlPlane,
      getPeers: () => peers,
      getDiscoveredPeers: () => discoveredPeers,
      peerNameFor: peerNameFor,
      discoverLanPeers: ({required reason, required triggerRefresh}) =>
          peerActions.discoverLanPeers(
        reason: reason,
        triggerRefresh: triggerRefresh,
      ),
      notifyChanged: _notifyIfAlive,
    );

    feed = SyncFeedController(
      api: api,
      isDisposed: () => _disposed,
      refreshLocalState: ({silent = false}) =>
          refreshLocalState(silent: silent),
      notifyChanged: _notifyIfAlive,
    );

    peerActions = PeerActionsController(
      api: api,
      platformIo: this.platformIo,
      logStore: this.logStore,
      reachability: reachability,
      isDisposed: () => _disposed,
      isForegroundResponderActive: () => _lifecycle.foregroundResponderActive,
      getPeers: () => peers,
      setPeers: (next) => peers = next,
      setDiscoveredPeers: (next) => discoveredPeers = next,
      setPendingPairingRequests: (next) => pendingPairingRequests = next,
      getContracts: () => contracts,
      peerNameFor: peerNameFor,
      clearContractRuntimeForKeys: (keys) {
        for (final k in keys) {
          _remoteContractHints.remove(k);
        }
        contractActions.clearRuntimeForKeys(keys);
      },
      clearAllRuntimeStateOnImport: () {
        _remoteContractHints.clear();
        contractActions.clearAllRuntime();
        reachability.clearAll();
        feed.clear();
      },
      refreshAll: ({silent = false}) => refreshAll(silent: silent),
      refreshLocalState: ({silent = false}) =>
          refreshLocalState(silent: silent),
      syncPeerControlPlane: ({force = false}) =>
          syncPeerControlPlane(force: force),
      notifyChanged: _notifyIfAlive,
    );

    directLink = DirectLinkController(
      backend: backend,
      api: api,
      wifiDirect: this.wifiDirect,
      logStore: this.logStore,
      reachability: reachability,
      idleTimeout: directLinkIdleTimeout,
      isDisposed: () => _disposed,
      getMyDeviceId: () => myDeviceId,
      getDiagnostics: () => diagnostics,
      getFixedPeerPort: () => catalogSettings.fixedPeerPort,
      getPeers: () => peers,
      peerNameFor: peerNameFor,
      isTransferOrMigrationActive: () =>
          contractActions.syncingContractKeys.isNotEmpty ||
          activeTransfersByContractKey.isNotEmpty ||
          hasActiveMigrationOrRefresh,
      isForegroundResponderActive: () => _lifecycle.foregroundResponderActive,
      initiateQrPairingV2: (offer) => peerActions.initiateQrPairingV2(offer),
      refreshLocalState: ({silent = false}) =>
          refreshLocalState(silent: silent),
      syncPeerControlPlane: ({force = false}) =>
          syncPeerControlPlane(force: force),
      updateAndroidBackgroundService: _updateAndroidBackgroundService,
      notifyChanged: _notifyIfAlive,
    );

    contractActions = ContractActionsController(
      backend: backend,
      api: api,
      platformIo: this.platformIo,
      logStore: this.logStore,
      suggestionCache: this.suggestionCache,
      isDisposed: () => _disposed,
      getMyDeviceId: () => myDeviceId,
      getDiagnostics: () => diagnostics,
      getCollections: () => collections,
      getContracts: () => contracts,
      setContracts: (next) => contracts = next,
      activeTransfersByContractKey: activeTransfersByContractKey,
      migrationStatusByContractId: migrationStatusByContractId,
      refreshStatusByContractId: refreshStatusByContractId,
      peerNameFor: peerNameFor,
      collectionNameFor: collectionNameFor,
      isPeerReachableForAutoSync: reachability.isReachableForAutoSync,
      getActiveOutgoingContracts: () => activeOutgoingContracts,
      refreshAll: ({silent = false}) => refreshAll(silent: silent),
      refreshLocalState: ({silent = false}) =>
          refreshLocalState(silent: silent),
      syncPeerControlPlane: ({force = false}) =>
          syncPeerControlPlane(force: force),
      pullLogsAndAudit: () => catalogSettings.pullLogsAndAudit(),
      updateAndroidBackgroundService: _updateAndroidBackgroundService,
      notifyChanged: _notifyIfAlive,
    );

    catalogSettings = CatalogSettingsController(
      backend: backend,
      api: api,
      platformIo: this.platformIo,
      logStore: this.logStore,
      suggestionCache: this.suggestionCache,
      reachability: reachability,
      isDisposed: () => _disposed,
      getDiagnostics: () => diagnostics,
      collectionNameFor: collectionNameFor,
      setFileTypeMappings: (next) => fileTypeMappings = next,
      setOrganizationPresets: (next) => organizationPresets = next,
      refreshAll: ({silent = false}) => refreshAll(silent: silent),
      refreshLocalState: ({silent = false}) =>
          refreshLocalState(silent: silent),
      syncWatchedSafUris: () => _lifecycle.syncWatchedSafUris(),
      updateAndroidBackgroundService: _updateAndroidBackgroundService,
      notifyChanged: _notifyIfAlive,
    );

    _lifecycle = SyncLifecycleCoordinator(
      backend: backend,
      platformIo: this.platformIo,
      enablePeriodicRefresh: enablePeriodicRefresh,
      wifiSettleDelay: wifiSettleDelay,
      isAutoSyncEnabled: () => catalogSettings.autoSyncEnabled,
      isInitializing: () => isInitializing,
      hasActiveOutgoingContracts: () => activeOutgoingContracts.isNotEmpty,
      activeOutgoingSafUris: _activeOutgoingSafUris,
      isActivelyTransferring: () =>
          contractActions.syncingContractKeys.isNotEmpty ||
          contractActions.isSyncingAll ||
          activeTransfersByContractKey.isNotEmpty,
      isDirectLinkActive: () => directLink.isActive,
      firstActiveMigration: () {
        for (final m in migrationStatusByContractId.values) {
          if (m.isActive) return m;
        }
        return null;
      },
      onForegroundResumed: () async {
        await refreshAll(silent: true);
        unawaited(reachability.refreshPeerReachability());
      },
      onWifiLost: _onWifiLost,
      onWifiConnected: _onWifiConnected,
      onSourceChangeHint: _onAndroidSourceChangeHint,
    );
  }

  void _notifyIfAlive() {
    if (!_disposed) notifyListeners();
  }

  // ---------------------------------------------------------------------------
  // Forwarded domain state accessors (preserving existing UI/test API surface)
  // ---------------------------------------------------------------------------

  bool get isAppForeground => _lifecycle.isAppForeground;

  @visibleForTesting
  bool get isHighPowerUploadActive => _lifecycle.highPowerActive;

  String get myDeviceId => diagnostics?.deviceId ?? '';
  String get myDisplayName => diagnostics?.displayName ?? 'This Device';

  List<TrustedPeerRecordDto> get activePeers =>
      peers.where((p) => !p.revoked).toList(growable: false);

  /// True whenever a background/manual refresh, peer probe, discovery burst,
  /// or active sync is running — shown subtly in the top-right AppBar loader.
  bool get hasTopBarActivity =>
      isRefreshing ||
      reachability.isRefreshing ||
      reachability.activeProbes > 0 ||
      peerActions.isDiscoveringPeers ||
      contractActions.isSyncingAll ||
      contractActions.syncingContractKeys.isNotEmpty ||
      activeTransfersByContractKey.isNotEmpty;

  // Reachability forwarding
  Map<String, PeerReachabilityInfo> get peerReachabilityById =>
      reachability.byPeerId;
  Set<String> get peerIdsWithDirectCredentials =>
      reachability.peerIdsWithDirectCredentials;
  set peerIdsWithDirectCredentials(Set<String> value) =>
      reachability.peerIdsWithDirectCredentials = value;
  bool get isRefreshingPeerReachability => reachability.isRefreshing;
  bool get isDiscoveringPeers => peerActions.isDiscoveringPeers;

  PeerReachabilityInfo peerReachabilityFor(TrustedPeerRecordDto peer) =>
      reachability.forPeer(peer);
  PeerReachabilityInfo? peerReachabilityByDeviceId(String peerDeviceId) =>
      reachability.byDeviceId(peerDeviceId);
  bool isPeerReachableForAutoSync(String peerDeviceId) =>
      reachability.isReachableForAutoSync(peerDeviceId);
  void setPeerDirectLinkReachability(
    String peerDeviceId, {
    required bool active,
    String? activeEndpoint,
  }) =>
      reachability.setDirectLinkReachability(
        peerDeviceId,
        active: active,
        activeEndpoint: activeEndpoint,
      );
  void clearAllDirectLinkReachability() =>
      reachability.clearAllDirectLinkReachability();
  Future<void> refreshPeerReachability({
    String? peerDeviceId,
    bool discoverIfNeeded = false,
  }) =>
      reachability.refreshPeerReachability(
        peerDeviceId: peerDeviceId,
        discoverIfNeeded: discoverIfNeeded,
      );

  // Sync Feed forwarding
  List<SyncFeedEventRecordDto> get feedEvents => feed.events;
  set feedEvents(List<SyncFeedEventRecordDto> value) => feed.events = value;
  int? get feedNextBeforeSeq => feed.nextBeforeSeq;
  bool get feedHasMore => feed.hasMore;
  bool get isLoadingFeed => feed.isLoading;
  bool get isLoadingMoreFeed => feed.isLoadingMore;
  int get openFeedAttentionCount => feed.openAttentionCount;
  SyncFeedFilterDto get activeFeedFilter => feed.activeFilter;

  Future<void> setFeedFilter(SyncFeedFilterDto filter) =>
      feed.setFilter(filter);
  Future<void> refreshSyncFeed({
    SyncFeedFilterDto? filter,
    bool silent = false,
  }) =>
      feed.refresh(filter: filter, silent: silent);
  Future<void> loadMoreSyncFeed() => feed.loadMore();
  Future<void> dismissFeedEvent(String eventId) => feed.dismissEvent(eventId);

  // Settings & Scheduler forwarding
  bool get isIgnoringBatteryOptimizations =>
      catalogSettings.isIgnoringBatteryOptimizations;
  bool get autoSyncEnabled => catalogSettings.autoSyncEnabled;
  ThemeMode get themeMode => catalogSettings.themeMode;
  int? get fixedPeerPort => catalogSettings.fixedPeerPort;
  set fixedPeerPort(int? value) => catalogSettings.fixedPeerPort = value;
  SchedulerConfigDto? get schedulerConfig => catalogSettings.schedulerConfig;
  SchedulerStatusSummaryDto? get schedulerStatus =>
      catalogSettings.schedulerStatus;

  // Contract runtime forwarding
  Set<String> get syncingContractKeys => contractActions.syncingContractKeys;
  Map<String, String> get syncStatusByContractKey =>
      contractActions.syncStatusByContractKey;
  bool get isSyncingAll => contractActions.isSyncingAll;
  bool get hasActiveMigrationOrRefresh =>
      migrationStatusByContractId.values.any((m) => m.isActive) ||
      refreshStatusByContractId.values.any((r) => r.request?.isActive ?? false);

  // Direct Link forwarding
  WifiDirectState get directLinkState => directLink.state;
  String? get directLinkPeerId => directLink.peerId;
  String? get directLinkPeerName => directLink.peerName;
  String? get directLinkQrPayload => directLink.qrPayload;
  String? get directLinkStatusMessage => directLink.statusMessage;
  bool get isDirectLinkBusy => directLink.isBusy;
  bool get isDirectLinkSupported => directLink.isSupported;
  bool get isDirectLinkActive => directLink.isActive;
  List<TrustedPeerRecordDto> get directLinkReconnectPeers =>
      directLink.reconnectPeers;
  String get directLinkBannerSubtitle => directLink.bannerSubtitle;

  // Derived collections & lookups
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
  List<SourceCollectionOverviewDto> get activeSourceCollections {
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
    return feed.openAttentionCount > fallbackCount
        ? feed.openAttentionCount
        : fallbackCount;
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
        effectiveDefaultDestinationRoot:
            diagnostics?.effectiveDefaultDestinationRoot,
        currentDestination: currentDestination,
        suggestedDefault: suggestedDefault,
      );

  static List<SourceCollectionOverviewDto> deduplicateSourceCollections(
    List<SourceCollectionOverviewDto> rawCollections, {
    Set<String> liveBoundCollectionIds = const {},
  }) =>
      deduplicateSourceCollectionsHelper(
        rawCollections,
        liveBoundCollectionIds: liveBoundCollectionIds,
      );

  static List<ReceivedDestinationSummaryDto> deduplicateReceivedDestinations(
    List<ReceivedDestinationSummaryDto> rawItems,
  ) =>
      deduplicateReceivedDestinationsHelper(rawItems);

  // ---------------------------------------------------------------------------
  // Lifecycle, Core Push Events, and Local/Control-Plane Refresh
  // ---------------------------------------------------------------------------

  Future<void> initialize() async {
    isInitializing = true;
    startupError = null;
    notifyListeners();

    try {
      if (Platform.isWindows) {
        try {
          CatalogSettingsController.desktopTrayChannel
              .setMethodCallHandler((call) async {
            if (call.method == 'requestQuit') {
              await quitDesktopApplication();
            }
          });
        } catch (_) {}
      }
      logStore.addAppLog(
        LogLevel.info,
        'app',
        'Starting ORCSync (${backend.backendLabel})…',
      );
      await backend.initialize(fixedPeerPort: catalogSettings.fixedPeerPort);
      _coreEventSub?.cancel();
      _coreEventSub = backend.events.listen(_handleCoreEvent);
      await catalogSettings.loadLocalSettings();
      await suggestionCache.loadFromDisk();
      catalogSettings.isIgnoringBatteryOptimizations =
          await platformIo.isIgnoringBatteryOptimizations();
      // Local-first startup: load SQLite/local state ONLY so UI becomes interactive in <150ms.
      await refreshLocalState();
      await catalogSettings.hydrateAndMigrateSchedulerConfig();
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

    if (startupError == null && !_disposed) {
      unawaited(syncPeerControlPlane());
      if (enablePeriodicRefresh) {
        unawaited(_onStartupDiscoveryAndSync());
      }
    }
  }

  void setAppForeground(bool isForeground) =>
      _lifecycle.setAppForeground(isForeground);

  Future<void> setForegroundDiscoveryResponder(bool active) =>
      _lifecycle.setForegroundDiscoveryResponder(active);

  List<String> _activeOutgoingSafUris() {
    final activeColIds = <String>{
      for (final c in activeOutgoingContracts)
        if (c.localSourceCollectionId != null &&
            c.localSourceCollectionId!.isNotEmpty)
          c.localSourceCollectionId!,
    };
    final uris = <String>[];
    for (final col in collections) {
      if (!activeColIds.contains(col.collectionId)) continue;
      final path = col.localPath?.trim() ?? '';
      if (path.toLowerCase().startsWith('content://')) {
        uris.add(path);
      }
    }
    return uris;
  }

  void _handleCoreEvent(SequencedManagementEventDto event) {
    if (_disposed) return;
    final payload = event.payload;
    if (payload == null) return;

    switch (payload) {
      case CoreEventPayloadTransferProgressDto(:final transfers):
        final nextMap = <String, ActiveTransferSnapshotDto>{};
        var hasDownloadsNow = false;
        for (final dto in transfers) {
          nextMap[dto.contractKey] = dto;
          if (dto.isDownloading) hasDownloadsNow = true;
        }
        activeTransfersByContractKey
          ..clear()
          ..addAll(nextMap);
        if (nextMap.isNotEmpty && directLink.isActive) {
          directLink.resetIdleTimer();
        }
        if (_hadActiveDownloads && !hasDownloadsNow) {
          _hadActiveDownloads = false;
          _scheduleDebouncedLocalRefresh();
        } else {
          _hadActiveDownloads = hasDownloadsNow;
        }
        notifyListeners();
      case CoreEventPayloadContractSyncStateChangedDto(
        :final contractId,
        :final revision,
        :final phase,
        :final statusText,
        :final error,
      ):
        final key = '$contractId:$revision';
        if (phase == SyncRunPhaseDto.scanning ||
            phase == SyncRunPhaseDto.uploading ||
            phase == SyncRunPhaseDto.retrying ||
            phase == SyncRunPhaseDto.waitingForWifi) {
          contractActions.syncingContractKeys.add(key);
          contractActions.syncStatusByContractKey[key] =
              statusText.isNotEmpty ? statusText : 'Syncing…';
        } else {
          contractActions.syncingContractKeys.remove(key);
          contractActions.syncStatusByContractKey.remove(key);
          activeTransfersByContractKey.remove(key);
          if (error != null) {
            logStore.addAppLog(
              LogLevel.warn,
              'sync',
              'Sync $contractId: ${error.message}',
            );
          }
          _scheduleDebouncedLocalRefresh();
        }
        notifyListeners();
      case CoreEventPayloadPeerReachabilityChangedDto(
        :final peerDeviceId,
        :final reachability,
        :final endpointAddr,
        :final lastVerifiedAt,
      ):
        if (this.reachability.applyCorePeerReachability(
          peerDeviceId,
          reachability,
          endpointAddr: endpointAddr,
          lastVerifiedAt: lastVerifiedAt,
        )) {
          notifyListeners();
        }
      case CoreEventPayloadMigrationProgressDto(
        :final contractId,
        :final summary,
      ):
        final model = ContractMigrationStatusModel.fromSummaryDto(summary);
        migrationStatusByContractId[contractId] = model;
        notifyListeners();
        unawaited(_updateAndroidBackgroundService());
        if (!model.isActive) {
          _scheduleDebouncedLocalRefresh();
        }
      case CoreEventPayloadSyncFeedUpdatedDto(:final openAttentionCount):
        feed.openAttentionCount = openAttentionCount;
        notifyListeners();
        _scheduleDebouncedFeedRefresh();
      case CoreEventPayloadContractsChangedDto():
      case CoreEventPayloadPeersChangedDto():
      case CoreEventPayloadCollectionsChangedDto():
      case CoreEventPayloadPairingRequestsChangedDto():
        _scheduleDebouncedLocalRefresh();
      case CoreEventPayloadSchedulerStateChangedDto(:final status):
        catalogSettings.schedulerStatus = status;
        catalogSettings.autoSyncEnabled = status.autoSyncEnabled;
        notifyListeners();
      case CoreEventPayloadPowerRequirementChangedDto(
        :final keepAlive,
        :final highPower,
        :final statusText,
      ):
        unawaited(
          _lifecycle.applyPowerRequirement(
            keepAlive: keepAlive,
            highPower: highPower,
            statusText: statusText,
          ),
        );
      case CoreEventPayloadResyncRequiredDto():
        unawaited(refreshLocalState(silent: true));
      case CoreEventPayloadGenericDto():
        break;
    }
  }

  void _scheduleDebouncedLocalRefresh() {
    if (_disposed) return;
    _domainRefreshDebounce?.cancel();
    _domainRefreshDebounce = Timer(const Duration(milliseconds: 150), () {
      if (!_disposed) {
        unawaited(refreshLocalState(silent: true));
      }
    });
  }

  void _scheduleDebouncedFeedRefresh() {
    if (_disposed) return;
    _feedRefreshDebounce?.cancel();
    _feedRefreshDebounce = Timer(const Duration(milliseconds: 150), () {
      if (!_disposed) {
        unawaited(feed.fetchPage(reset: true, silent: true));
      }
    });
  }

  Future<void> _onStartupDiscoveryAndSync() async {
    if (_disposed) return;
    if (Platform.isAndroid && _isAppForeground) {
      await setForegroundDiscoveryResponder(true);
    }
    await peerActions.discoverLanPeers(
      reason: 'startup',
      triggerRefresh: false,
    );
    if (_disposed) return;
    await refreshLocalState(silent: true);
  }

  Future<void> _notifyCoreNetworkState({
    required bool online,
    required NetworkTransportKindDto transport,
  }) async {
    try {
      await api.notifyNetworkState(online: online, transport: transport);
    } catch (_) {}
  }

  Future<void> _onAndroidSourceChangeHint(String hint) async {
    if (_disposed) return;
    try {
      await api.notifySourceHint(treeUri: hint);
    } catch (_) {}
  }

  void _onWifiLost() {
    if (_disposed) return;
    if (directLink.isActive) {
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
    unawaited(
      _notifyCoreNetworkState(
        online: false,
        transport: NetworkTransportKindDto.none,
      ),
    );
    unawaited(backend.cancelActiveTransfers());
    activeTransfersByContractKey.clear();
    for (final key in contractActions.syncingContractKeys) {
      contractActions.syncStatusByContractKey[key] = 'Waiting for Wi-Fi…';
    }
    for (final peer in peers) {
      if (!peer.revoked) {
        reachability.recordPeerOffline(peer.deviceId);
      }
    }
    unawaited(
      _lifecycle.applyPowerRequirement(
        keepAlive:
            catalogSettings.autoSyncEnabled && activeOutgoingContracts.isNotEmpty,
        highPower: false,
        statusText: 'Waiting for Wi-Fi (low power)',
      ),
    );
    notifyListeners();
  }

  Future<void> _onWifiConnected() async {
    if (_disposed) return;
    logStore.addAppLog(
      LogLevel.info,
      'network',
      'Wi-Fi connected — notifying core scheduler and discovering devices…',
    );
    if (wifiSettleDelay > Duration.zero) {
      await Future<void>.delayed(wifiSettleDelay);
    }
    if (_disposed) return;
    await _notifyCoreNetworkState(
      online: true,
      transport: NetworkTransportKindDto.wifi,
    );
    if (_disposed) return;
    if (_isAppForeground) {
      await peerActions.discoverLanPeers(
        reason: 'wifi_connected',
        triggerRefresh: false,
      );
      if (_disposed) return;
      await refreshLocalState(silent: true);
      await syncPeerControlPlane(force: true);
    }
  }

  Future<void> _updateAndroidBackgroundService({
    String? activeStatus,
    bool? highPowerOverride,
  }) =>
      _lifecycle.updateAndroidBackgroundService(
        activeStatus: activeStatus,
        highPowerOverride: highPowerOverride,
      );

  /// Refreshes local state immediately (coalescing/chaining non-silent calls),
  /// and kicks off a non-blocking remote peer control-plane sync when appropriate.
  Future<void> refreshAll({bool silent = false}) async {
    await refreshLocalState(silent: silent);
    if (!_disposed && (!silent || _isAppForeground)) {
      unawaited(syncPeerControlPlane(force: !silent));
    }
  }

  /// Fast local-only hydration (SQLite / in-memory commands ONLY — zero remote peer mTLS RPCs).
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

      myPairingOffer = await api.getPairingOffer(
        endpointAddr: diagnostics?.peerListenAddr,
      );

      peers = await api.listTrustedPeers();

      try {
        final credIds = await api.listPeerDirectCredentialIds();
        reachability.peerIdsWithDirectCredentials = credIds.toSet();
      } catch (_) {}

      await directLink.syncEphemeralEndpointsFromCore();

      try {
        discoveredPeers = await api.listDiscoveredPeers();
      } catch (_) {}

      reachability.syncMetadataFromLocalState();

      final rawCollections = await api.listSourceCollections();
      final rawContracts = await api.listContracts();
      final loadedContracts = <ContractModel>[];

      for (final raw in rawContracts) {
        final cid = raw.contractId;
        final rev = raw.revision;
        final state = raw.state.wireValue;
        final key = '$cid:$rev';

        ContractProgressSummaryDto? prog;
        if (state == 'active' || state == 'paused' || state == 'revoked') {
          try {
            prog = await api.getContractProgress(
              contractId: cid,
              revision: rev,
            );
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
        final optimistic = contractActions.optimisticContractStates[c.key];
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
      unawaited(_lifecycle.syncWatchedSafUris());
      unawaited(_updateAndroidBackgroundService());

      try {
        pendingPairingRequests = await api.listPendingPairingRequests();
      } catch (_) {}

      archiveEntries = await api.listArchiveCatalog();

      try {
        final destDtos = await api.queryReceivedDestinationSummaries();
        receivedDestinations = deduplicateReceivedDestinations(destDtos);
      } catch (_) {}

      try {
        fileTypeMappings = await api.listFileTypeMappings();
      } catch (_) {}

      try {
        organizationPresets = await api.listOrganizationPresets();
      } catch (_) {}

      try {
        final migDtos = await api.listMigrationStatuses();
        final list = migDtos
            .map(ContractMigrationStatusModel.fromSummaryDto)
            .toList();
        migrationStatusByContractId
          ..clear()
          ..addEntries(list.map((m) => MapEntry(m.contractId, m)));
        unawaited(_updateAndroidBackgroundService());
      } catch (_) {}

      await feed.fetchPage(reset: true, silent: true);
      await catalogSettings.pullLogsAndAudit();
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
  Future<void> syncPeerControlPlane({bool force = false}) async {
    if (_disposed || _isSyncingControlPlane) return;
    final reachablePeers = peers
        .where((p) =>
            !p.revoked &&
            ((p.endpointAddr?.trim().isNotEmpty ?? false) ||
                reachability.directLinkEndpointsByPeerId
                    .containsKey(p.deviceId)))
        .toList(growable: false);
    if (reachablePeers.isEmpty) return;

    _isSyncingControlPlane = true;
    try {
      final failedPeerIds = <String>{};
      var totalUpdated = 0;
      var reachabilityChanged = false;

      await Future.wait(
        reachablePeers.map((peer) async {
          try {
            final rec = await api.reconcilePeerContracts(
              peerDeviceId: peer.deviceId,
            );
            if (rec.peersContacted == 0) {
              failedPeerIds.add(peer.deviceId);
              if (reachability.recordPeerOffline(peer.deviceId)) {
                reachabilityChanged = true;
              }
            } else {
              totalUpdated += rec.contractsUpdated;
              if (reachability.recordPeerReachable(
                peer.deviceId,
                activeEndpoint:
                    reachability.directLinkEndpointsByPeerId[peer.deviceId] ??
                        peer.endpointAddr,
              )) {
                reachabilityChanged = true;
              }
            }
          } catch (_) {
            failedPeerIds.add(peer.deviceId);
            if (reachability.recordPeerOffline(peer.deviceId)) {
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
            final ready =
                remoteState == 'target_approved' || remoteState == 'active';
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
          } catch (_) {}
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
      final items = await api.getActiveTransfers();
      final nextMap = <String, ActiveTransferSnapshotDto>{};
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

      if (nextMap.isNotEmpty && directLink.isActive) {
        directLink.resetIdleTimer();
      }

      if (changed) {
        notifyListeners();
      }

      if (_hadActiveDownloads && !hasDownloadsNow && !isRefreshing) {
        _hadActiveDownloads = false;
        await refreshLocalState(silent: true);
      } else {
        _hadActiveDownloads = hasDownloadsNow;
      }
    } catch (_) {
    } finally {
      _pollingTransfers = false;
    }
  }

  // ---------------------------------------------------------------------------
  // Delegated Actions (Peer/Pairing, Contracts, Catalog/Settings, Direct Link)
  // ---------------------------------------------------------------------------

  Future<int> discoverLanPeers({
    String reason = 'manual',
    bool triggerRefresh = true,
  }) =>
      peerActions.discoverLanPeers(
        reason: reason,
        triggerRefresh: triggerRefresh,
      );

  Future<void> pairPeer(PairingOfferDto offer) => peerActions.pairPeer(offer);

  Future<PairingOfferV2Dto> startPairingSessionV2({
    String? endpointAddr,
    int ttlSecs = 300,
  }) =>
      peerActions.startPairingSessionV2(
        endpointAddr: endpointAddr,
        ttlSecs: ttlSecs,
      );

  Future<void> cancelPairingSessionV2() => peerActions.cancelPairingSessionV2();

  Future<List<PendingPairingRequestDto>> fetchPendingPairingRequests() =>
      peerActions.fetchPendingPairingRequests();

  Future<void> approvePendingPairing(String requestId) =>
      peerActions.approvePendingPairing(requestId);

  Future<void> rejectPendingPairing(String requestId) =>
      peerActions.rejectPendingPairing(requestId);

  Future<OutboundPairingSessionModel> initiateQrPairingV2(
    PairingOfferV2Dto offer,
  ) =>
      peerActions.initiateQrPairingV2(offer);

  Future<OutboundPairingSessionModel> initiateSasPairingV2(
    String endpointAddr,
  ) =>
      peerActions.initiateSasPairingV2(endpointAddr);

  Future<String> pollOutboundPairingV2(
    OutboundPairingSessionModel session, {
    bool autoTrustOnApproved = true,
  }) =>
      peerActions.pollOutboundPairingV2(
        session,
        autoTrustOnApproved: autoTrustOnApproved,
      );

  Future<String> testPeerConnection(TrustedPeerRecordDto peer) =>
      peerActions.testPeerConnection(peer);

  Future<PeerAliasUpdatedResponseDto> setPeerAlias(
    String peerDeviceId,
    String? alias,
  ) =>
      peerActions.setPeerAlias(peerDeviceId, alias);

  Future<void> updatePeerEndpoint(String peerDeviceId, String? endpointAddr) =>
      peerActions.updatePeerEndpoint(peerDeviceId, endpointAddr);

  Future<void> revokePeerTrust(String peerDeviceId) =>
      peerActions.revokePeerTrust(peerDeviceId);

  Future<void> deletePeer(TrustedPeerRecordDto peer) =>
      peerActions.deletePeer(peer);

  Future<DatabaseBackupExportedResponseDto> exportDatabaseBackup({
    required bool includeHistory,
    String? passphrase,
    String? outputPath,
  }) =>
      peerActions.exportDatabaseBackup(
        includeHistory: includeHistory,
        passphrase: passphrase,
        outputPath: outputPath,
      );

  Future<DatabaseBackupImportedResponseDto> importDatabaseBackup({
    String? backupJson,
    String? inputPath,
    String? passphrase,
  }) =>
      peerActions.importDatabaseBackup(
        backupJson: backupJson,
        inputPath: inputPath,
        passphrase: passphrase,
      );

  FolderOverlapCheckResult checkFolderOverlap({
    required String folderPath,
    required String peerDeviceId,
    required bool isSending,
    String? excludeContractId,
  }) =>
      contractActions.checkFolderOverlap(
        folderPath: folderPath,
        peerDeviceId: peerDeviceId,
        isSending: isSending,
        excludeContractId: excludeContractId,
      );

  Future<String?> setContractAlias(String contractId, String? alias) =>
      contractActions.setContractAlias(contractId, alias);

  Future<ProposeSyncResult> proposeSync({
    required String targetDeviceId,
    required String collectionId,
    required String syncTitle,
    required List<String> includeExtensions,
    required String selectionStartMode,
    required String renamePolicy,
    int? maxFileBytes,
    Duration inviteExpiry = const Duration(days: 7),
  }) =>
      contractActions.proposeSync(
        targetDeviceId: targetDeviceId,
        collectionId: collectionId,
        syncTitle: syncTitle,
        includeExtensions: includeExtensions,
        selectionStartMode: selectionStartMode,
        renamePolicy: renamePolicy,
        maxFileBytes: maxFileBytes,
        inviteExpiry: inviteExpiry,
      );

  Future<void> resendProposal(ContractModel contract) =>
      contractActions.resendProposal(contract);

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
  }) =>
      contractActions.previewRouting(
        template: template,
        calendarTimezone: calendarTimezone,
        fallbackTemplate: fallbackTemplate,
        samplePath: samplePath,
        sampleTimestamp: sampleTimestamp,
        sampleMime: sampleMime,
        peerName: peerName,
        peerId: peerId,
        syncName: syncName,
        syncId: syncId,
        categoryOverrides: categoryOverrides,
      );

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
  }) =>
      contractActions.updateContractLocalPolicy(
        contract: contract,
        destinationRoot: destinationRoot,
        presetId: presetId,
        routingTemplate: routingTemplate,
        calendarTimezone: calendarTimezone,
        fallbackTemplate: fallbackTemplate,
        categoryOverrides: categoryOverrides,
        shareLayoutPreviewWithSender: shareLayoutPreviewWithSender,
        collisionPolicy: collisionPolicy,
      );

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
  }) =>
      contractActions.approveIncomingSync(
        contract: contract,
        archiveRoot: archiveRoot,
        routingTemplate: routingTemplate,
        calendarTimezone: calendarTimezone,
        fallbackTemplate: fallbackTemplate,
        maxAcceptedFileBytes: maxAcceptedFileBytes,
        presetId: presetId,
        shareLayoutPreviewWithSender: shareLayoutPreviewWithSender,
        categoryOverrides: categoryOverrides,
        collisionPolicy: collisionPolicy,
      );

  Future<ContractMigrationStatusModel?> updateContractArchiveRoot(
    ContractModel contract,
    String archiveRoot,
  ) =>
      contractActions.updateContractArchiveRoot(contract, archiveRoot);

  Future<ContractMigrationStatusModel> validateContractDestination(
    ContractModel contract, {
    bool deepVerify = false,
    bool autoMigrate = true,
  }) =>
      contractActions.validateContractDestination(
        contract,
        deepVerify: deepVerify,
        autoMigrate: autoMigrate,
      );

  Future<ContractMigrationStatusModel> cancelContractMigration(
    ContractModel contract,
  ) =>
      contractActions.cancelContractMigration(contract);

  Future<ContractMigrationStatusModel> acknowledgeMissingEntries(
    ContractModel contract, {
    List<String>? archiveEntryIds,
  }) =>
      contractActions.acknowledgeMissingEntries(
        contract,
        archiveEntryIds: archiveEntryIds,
      );

  Future<ContractMigrationStatusModel> fetchMigrationDetails(
    String contractId, {
    bool includeItems = true,
  }) =>
      contractActions.fetchMigrationDetails(
        contractId,
        includeItems: includeItems,
      );

  Future<ContractRefreshStatusSummaryDto> requestContractRefresh(
    ContractModel contract, {
    List<String>? archiveEntryIds,
  }) =>
      contractActions.requestContractRefresh(
        contract,
        archiveEntryIds: archiveEntryIds,
      );

  Future<ContractRefreshStatusSummaryDto> fetchRefreshStatus(
    String contractId,
  ) =>
      contractActions.fetchRefreshStatus(contractId);

  Future<void> declineIncomingSync(
    ContractModel contract, {
    String reason = 'Declined by user',
  }) =>
      contractActions.declineIncomingSync(contract, reason: reason);

  Future<ConfirmSyncResult> confirmAndActivateSync(ContractModel contract) =>
      contractActions.confirmAndActivateSync(contract);

  Future<SyncRunResult> syncNow(
    ContractModel contract, {
    bool isBackgroundAutoSync = false,
  }) =>
      contractActions.syncNow(
        contract,
        isBackgroundAutoSync: isBackgroundAutoSync,
      );

  Future<int> syncAllActive() => contractActions.syncAllActive();

  Future<void> pauseContract(ContractModel contract) =>
      contractActions.pauseContract(contract);

  Future<void> resumeContract(ContractModel contract) =>
      contractActions.resumeContract(contract);

  Future<void> revokeContract(ContractModel contract) =>
      contractActions.revokeContract(contract);

  Future<void> deleteContract(ContractModel contract) =>
      contractActions.deleteContract(contract);

  Future<String?> exportArchiveEntry(ArchiveEntryRecordDto entry) =>
      contractActions.exportArchiveEntry(entry);

  Future<SourceCollectionOverviewDto> addSourceFolder(
    String label,
    String path,
  ) =>
      catalogSettings.addSourceFolder(label, path);

  Future<ScanSummaryDto> scanFolder(String collectionId) =>
      catalogSettings.scanFolder(collectionId);

  Future<List<IndexedFileRecordDto>> listFolderFiles(String collectionId) =>
      catalogSettings.listFolderFiles(collectionId);

  Future<void> saveFileTypeMapping({
    String? originalCategoryName,
    required String categoryName,
    required List<String> extensions,
    required List<String> mimeTypes,
    bool reassignConflicts = false,
  }) =>
      catalogSettings.saveFileTypeMapping(
        originalCategoryName: originalCategoryName,
        categoryName: categoryName,
        extensions: extensions,
        mimeTypes: mimeTypes,
        reassignConflicts: reassignConflicts,
      );

  Future<void> deleteFileTypeMapping(String categoryName) =>
      catalogSettings.deleteFileTypeMapping(categoryName);

  Future<void> restoreDefaultFileTypeMappings() =>
      catalogSettings.restoreDefaultFileTypeMappings();

  Future<OrganizationPresetRecordDto> saveOrganizationPreset({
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
  }) =>
      catalogSettings.saveOrganizationPreset(
        presetId: presetId,
        name: name,
        subtitle: subtitle,
        iconKey: iconKey,
        defaultDestinationRoot: defaultDestinationRoot,
        template: template,
        calendarTimezone: calendarTimezone,
        fallbackTemplate: fallbackTemplate,
        maxAcceptedFileBytes: maxAcceptedFileBytes,
        sortOrder: sortOrder,
        categoryOverrides: categoryOverrides,
      );

  Future<void> deleteOrganizationPreset(String presetId) =>
      catalogSettings.deleteOrganizationPreset(presetId);

  Future<void> restoreDefaultOrganizationPresets() =>
      catalogSettings.restoreDefaultOrganizationPresets();

  Future<bool> openFolderInExplorer(String pathOrUri) =>
      catalogSettings.openFolderInExplorer(pathOrUri);

  Future<OpenFolderOutcome> openFolderInExplorerDetailed(String pathOrUri) =>
      catalogSettings.openFolderInExplorerDetailed(pathOrUri);

  Future<DefaultDestinationRootResponseDto> setDefaultDestinationRoot(
    String destinationRoot,
  ) =>
      catalogSettings.setDefaultDestinationRoot(destinationRoot);

  Future<String> resolveSafSubfolder(String rootUri, String subfolderName) =>
      catalogSettings.resolveSafSubfolder(rootUri, subfolderName);

  Future<void> setThemeMode(ThemeMode mode) =>
      catalogSettings.setThemeMode(mode);

  Future<void> setAutoSyncEnabled(bool enabled) =>
      catalogSettings.setAutoSyncEnabled(enabled);

  Future<void> refreshBatteryPermissionStatus() =>
      catalogSettings.refreshBatteryPermissionStatus();

  Future<void> requestBackgroundPermissions() =>
      catalogSettings.requestBackgroundPermissions();

  Future<String?> downloadLogs({
    String levelFilter = 'all',
    String query = '',
  }) =>
      catalogSettings.downloadLogs(levelFilter: levelFilter, query: query);

  Future<void> quitDesktopApplication() =>
      catalogSettings.quitDesktopApplication();

  Future<void> updateDisplayName(String newName) =>
      catalogSettings.updateDisplayName(newName);

  Future<void> updateFixedPeerPort(int? port) =>
      catalogSettings.updateFixedPeerPort(port);

  Future<void> clearCachedSuggestions() =>
      catalogSettings.clearCachedSuggestions();

  Future<void> syncDirectLinkHostState() => directLink.syncHostState();
  Future<void> startDirectHost() => directLink.startHost();
  Future<void> refreshDirectHostQr() => directLink.refreshHostQr();
  Future<DirectLinkJoinResult> joinDirectLinkFromQr(
    DirectLinkInviteModel invite,
  ) =>
      directLink.joinFromQr(invite);
  Future<void> completeDirectLinkPairingAfterApproval({
    required String peerDeviceId,
    required String peerDisplayName,
    required String hostIp,
    required int peerPort,
    required String ssid,
    required String passphrase,
  }) =>
      directLink.completePairingAfterApproval(
        peerDeviceId: peerDeviceId,
        peerDisplayName: peerDisplayName,
        hostIp: hostIp,
        peerPort: peerPort,
        ssid: ssid,
        passphrase: passphrase,
      );
  Future<void> connectDirectToPeer(TrustedPeerRecordDto peer) =>
      directLink.connectToPeer(peer);
  Future<void> stopDirectLink() => directLink.stop();
  Future<void> rotateDirectLinkCredentials() => directLink.rotateCredentials();

  @override
  void dispose() {
    if (Platform.isWindows) {
      try {
        CatalogSettingsController.desktopTrayChannel.setMethodCallHandler(null);
      } catch (_) {}
    }
    _domainRefreshDebounce?.cancel();
    _domainRefreshDebounce = null;
    _feedRefreshDebounce?.cancel();
    _feedRefreshDebounce = null;
    _coreEventSub?.cancel();
    _coreEventSub = null;
    directLink.dispose();
    _lifecycle.dispose();
    backend.dispose();
    super.dispose();
  }
}
