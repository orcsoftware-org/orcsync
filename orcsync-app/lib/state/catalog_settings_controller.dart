import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart' show Locale, ThemeMode;

import '../backend/desktop_ipc_backend.dart';
import '../backend/generated/orcsync_api_client.g.dart';
import '../backend/orcsync_backend.dart';
import '../models/orcsync_models.dart';
import '../services/app_log_store.dart';
import '../services/contract_suggestion_cache.dart';
import '../services/platform_io_service.dart';
import '../utils/folder_display_utils.dart';
import 'contract_actions_controller.dart';
import 'peer_reachability_store.dart';

/// Manages source folders, File Types registry, Organization Presets, default
/// destination folder, local app preferences, scheduler config, logs, and desktop quit.
class CatalogSettingsController {
  final OrcsyncBackend backend;
  final OrcsyncApiClient api;
  final PlatformIoService platformIo;
  final AppLogStore logStore;
  final ContractSuggestionCache suggestionCache;
  final PeerReachabilityStore reachability;
  final bool Function() isDisposed;
  final NodeDiagnostics? Function() getDiagnostics;
  final String Function(String? collectionId) collectionNameFor;
  final void Function(List<FileTypeMappingRecordDto>) setFileTypeMappings;
  final void Function(List<OrganizationPresetRecordDto>) setOrganizationPresets;
  final Future<void> Function({bool silent}) refreshAll;
  final Future<void> Function({bool silent}) refreshLocalState;
  final Future<void> Function() syncWatchedSafUris;
  final Future<void> Function() updateAndroidBackgroundService;
  final void Function() notifyChanged;

  static const MethodChannel desktopTrayChannel =
      MethodChannel('com.orcsync.app/desktop_tray');

  bool isIgnoringBatteryOptimizations = true;
  bool autoSyncEnabled = true;
  ThemeMode themeMode = ThemeMode.dark;
  Locale? appLocale;
  int? fixedPeerPort;
  SchedulerConfigDto? schedulerConfig;
  SchedulerStatusSummaryDto? schedulerStatus;

  bool _schedulerPrefsMigrated = false;
  bool? _loadedAutoSyncPref;
  bool _isQuittingDesktopApp = false;
  int _lastRuntimeLogSeq = 0;
  int _lastAuditSeq = 0;

  CatalogSettingsController({
    required this.backend,
    required this.api,
    required this.platformIo,
    required this.logStore,
    required this.suggestionCache,
    required this.reachability,
    required this.isDisposed,
    required this.getDiagnostics,
    required this.collectionNameFor,
    required this.setFileTypeMappings,
    required this.setOrganizationPresets,
    required this.refreshAll,
    required this.refreshLocalState,
    required this.syncWatchedSafUris,
    required this.updateAndroidBackgroundService,
    required this.notifyChanged,
  });

  Future<void> loadLocalSettings() async {
    if (backend.dataDir.isEmpty) return;
    final f = File(joinLocalFolder(backend.dataDir, 'app_prefs.json'));
    if (await f.exists()) {
      try {
        final raw = jsonDecode(await f.readAsString()) as Map<String, dynamic>;
        fixedPeerPort = (raw['fixed_peer_port'] as num?)?.toInt();
        if (raw['auto_sync_enabled'] is bool) {
          _loadedAutoSyncPref = raw['auto_sync_enabled'] as bool;
          autoSyncEnabled = _loadedAutoSyncPref!;
        }
        if (raw['scheduler_prefs_migrated'] is bool) {
          _schedulerPrefsMigrated = raw['scheduler_prefs_migrated'] as bool;
        }
        final rawTheme = raw['theme_mode']?.toString();
        if (rawTheme == 'light') {
          themeMode = ThemeMode.light;
        } else if (rawTheme == 'system') {
          themeMode = ThemeMode.system;
        } else if (rawTheme == 'dark') {
          themeMode = ThemeMode.dark;
        }
        final rawLocale = raw['app_locale']?.toString();
        if (rawLocale == 'en' || rawLocale == 'ru' || rawLocale == 'nl') {
          appLocale = Locale(rawLocale!);
        } else {
          appLocale = null;
        }
      } catch (_) {}
    }
  }

  Future<void> saveLocalSettings() async {
    if (backend.dataDir.isEmpty) return;
    try {
      final f = File(joinLocalFolder(backend.dataDir, 'app_prefs.json'));
      await f.parent.create(recursive: true);
      await f.writeAsString(jsonEncode({
        'fixed_peer_port': fixedPeerPort,
        'auto_sync_enabled': autoSyncEnabled,
        'scheduler_prefs_migrated': _schedulerPrefsMigrated,
        'theme_mode': switch (themeMode) {
          ThemeMode.light => 'light',
          ThemeMode.system => 'system',
          ThemeMode.dark => 'dark',
        },
        'app_locale': appLocale?.languageCode,
      }));
    } catch (_) {}
  }

  Future<void> hydrateAndMigrateSchedulerConfig() async {
    if (isDisposed()) return;
    try {
      final status = await api.getSchedulerStatus();
      schedulerConfig = status.config;
      schedulerStatus = status.summary;
      for (final snap in status.peerReachability) {
        reachability.applyCorePeerReachability(
          snap.peerDeviceId,
          snap.reachability,
          endpointAddr: snap.endpointAddr,
          lastVerifiedAt: snap.lastVerifiedAt,
        );
      }

      // One-time migration of legacy app_prefs.json auto_sync_enabled into core SchedulerConfig.
      if (!_schedulerPrefsMigrated && _loadedAutoSyncPref != null) {
        final desired = _loadedAutoSyncPref!;
        if (desired != status.config.autoSyncEnabled) {
          final updated = await api.updateSchedulerConfig(
            config: SchedulerConfigDto(
              autoSyncEnabled: desired,
              fullReconcileIntervalSecs: status.config.fullReconcileIntervalSecs,
              watcherDebounceMs: status.config.watcherDebounceMs,
              allowBackgroundLanDiscovery:
                  status.config.allowBackgroundLanDiscovery,
            ),
          );
          schedulerConfig = updated.config;
          schedulerStatus = updated.summary;
        }
        autoSyncEnabled = schedulerConfig?.autoSyncEnabled ?? desired;
        _schedulerPrefsMigrated = true;
        await saveLocalSettings();
      } else {
        autoSyncEnabled = status.config.autoSyncEnabled;
      }
    } catch (_) {
      // Minimal test backends without scheduler commands keep local defaults.
    }
  }

  Future<void> setThemeMode(ThemeMode mode) async {
    if (themeMode == mode) return;
    themeMode = mode;
    notifyChanged();
    await saveLocalSettings();
  }

  Future<void> setAppLocale(Locale? locale) async {
    final normalized = locale != null &&
            const {'en', 'ru', 'nl'}.contains(locale.languageCode)
        ? Locale(locale.languageCode)
        : null;
    if (appLocale == normalized) return;
    appLocale = normalized;
    notifyChanged();
    await saveLocalSettings();
  }

  Future<void> setAutoSyncEnabled(bool enabled) async {
    autoSyncEnabled = enabled;
    _schedulerPrefsMigrated = true;
    await saveLocalSettings();
    try {
      final base = schedulerConfig ??
          const SchedulerConfigDto(
            autoSyncEnabled: true,
            fullReconcileIntervalSecs: 300,
            watcherDebounceMs: 1500,
            allowBackgroundLanDiscovery: false,
          );
      final resp = await api.updateSchedulerConfig(
        config: SchedulerConfigDto(
          autoSyncEnabled: enabled,
          fullReconcileIntervalSecs: base.fullReconcileIntervalSecs,
          watcherDebounceMs: base.watcherDebounceMs,
          allowBackgroundLanDiscovery: base.allowBackgroundLanDiscovery,
        ),
      );
      schedulerConfig = resp.config;
      schedulerStatus = resp.summary;
    } catch (_) {
      // Lightweight test fakes may not implement update_scheduler_config.
    }
    unawaited(syncWatchedSafUris());
    unawaited(updateAndroidBackgroundService());
    logStore.addAppLog(
      LogLevel.info,
      'settings',
      enabled
          ? 'Enabled automatic background sync'
          : 'Disabled automatic background sync',
    );
    notifyChanged();
  }

  Future<void> refreshBatteryPermissionStatus() async {
    isIgnoringBatteryOptimizations =
        await platformIo.isIgnoringBatteryOptimizations();
    notifyChanged();
  }

  Future<void> requestBackgroundPermissions() async {
    await platformIo.requestAndroidBackgroundPermissions();
    await Future<void>.delayed(const Duration(milliseconds: 500));
    await refreshBatteryPermissionStatus();
  }

  Future<void> pullLogsAndAudit() async {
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

  Future<String?> downloadLogs({
    String levelFilter = 'all',
    String query = '',
  }) async {
    await pullLogsAndAudit();
    final content = logStore.buildExportDocument(
      diagnostics: getDiagnostics(),
      levelFilter: levelFilter,
      query: query,
    );
    final filename = logStore.suggestedExportFilename(getDiagnostics());
    final savedPath = await platformIo.exportTextFile(
      suggestedFilename: filename,
      content: content,
      fallbackDir: backend.dataDir.isNotEmpty
          ? joinLocalFolder(backend.dataDir, 'log_exports')
          : null,
    );
    if (savedPath != null) {
      logStore.addAppLog(
        LogLevel.info,
        'logs',
        'Exported diagnostic logs to $savedPath',
      );
      notifyChanged();
    }
    return savedPath;
  }

  Future<SourceCollectionOverviewDto> addSourceFolder(
    String label,
    String path,
  ) async {
    try {
      final col = await api.registerLocalSourceCollection(
        label: label.trim(),
        path: path.trim(),
      );
      logStore.addAppLog(
        LogLevel.info,
        'files',
        'Added source folder "${col.safeLabel}"',
      );
      await refreshAll();
      return col;
    } catch (e) {
      logStore.addAppLog(
        LogLevel.error,
        'files',
        'Failed adding folder "$label": $e',
      );
      await pullLogsAndAudit();
      notifyChanged();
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

  Future<List<IndexedFileRecordDto>> listFolderFiles(String collectionId) async {
    return api.listIndexedFiles(collectionId: collectionId);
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
    setFileTypeMappings(await api.listFileTypeMappings());
    notifyChanged();
  }

  Future<void> deleteFileTypeMapping(String categoryName) async {
    await api.deleteFileTypeMapping(categoryName: categoryName);
    setFileTypeMappings(await api.listFileTypeMappings());
    notifyChanged();
  }

  Future<void> restoreDefaultFileTypeMappings() async {
    setFileTypeMappings(await api.restoreDefaultFileTypeMappings());
    notifyChanged();
  }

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
  }) async {
    final dto = await api.upsertOrganizationPreset(
      presetId: presetId,
      name: name.trim(),
      subtitle: subtitle.trim(),
      iconKey: iconKey,
      defaultDestinationRoot: defaultDestinationRoot?.trim().isNotEmpty == true
          ? defaultDestinationRoot!.trim()
          : null,
      routingRule: ContractActionsController.buildRoutingRuleDto(
        template: template,
        calendarTimezone: calendarTimezone,
        fallbackTemplate: fallbackTemplate,
        categoryOverrides: categoryOverrides,
      ),
      maxAcceptedFileBytes: maxAcceptedFileBytes,
      sortOrder: sortOrder,
    );
    setOrganizationPresets(await api.listOrganizationPresets());
    notifyChanged();
    return dto;
  }

  Future<void> deleteOrganizationPreset(String presetId) async {
    await api.deleteOrganizationPreset(presetId: presetId);
    setOrganizationPresets(await api.listOrganizationPresets());
    notifyChanged();
  }

  Future<void> restoreDefaultOrganizationPresets() async {
    setOrganizationPresets(await api.restoreDefaultOrganizationPresets());
    notifyChanged();
  }

  Future<bool> openFolderInExplorer(String pathOrUri) {
    return platformIo.openDirectoryInFileExplorer(pathOrUri);
  }

  Future<OpenFolderOutcome> openFolderInExplorerDetailed(String pathOrUri) {
    return platformIo.openDirectoryInFileExplorerDetailed(pathOrUri);
  }

  /// Updates the app-wide Default Destination Folder (applies to new incoming syncs only, ADR-0003 D3).
  Future<DefaultDestinationRootResponseDto> setDefaultDestinationRoot(
    String destinationRoot,
  ) async {
    final dto = await api.setDefaultDestinationRoot(
      destinationRoot: destinationRoot.trim(),
    );
    logStore.addAppLog(
      LogLevel.info,
      'storage',
      'Updated default destination folder (configured=${dto.isConfigured})',
    );
    await refreshLocalState();
    return dto;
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

  Future<void> updateDisplayName(String newName) async {
    await api.updateDisplayName(displayName: newName.trim());
    logStore.addAppLog(
      LogLevel.info,
      'settings',
      'Updated device display name to "$newName"',
    );
    await refreshAll();
  }

  Future<void> updateFixedPeerPort(int? port) async {
    fixedPeerPort = port;
    await saveLocalSettings();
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
    logStore.addAppLog(
      LogLevel.info,
      'settings',
      'Cleared cached contract suggestions',
    );
    notifyChanged();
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
        await desktopTrayChannel.invokeMethod<void>('quitApp');
        return;
      } catch (_) {}
    }
    exit(0);
  }
}
