import 'package:material_ui/material_ui.dart';

import '../models/orcsync_models.dart';
import '../services/platform_io_service.dart';
import '../state/app_controller.dart';
import '../theme/orcsync_theme.dart';
import '../utils/folder_display_utils.dart';
import '../widgets/common_widgets.dart';
import '../widgets/sync_feed_cards.dart';
import '../widgets/tactile/tactile_widgets.dart';
import 'contract_detail_screen.dart';
import 'logs_screen.dart';
import 'new_sync_wizard.dart';
import 'settings_screen.dart';

enum _FolderFilter { all, receiving, sending }

class _FolderDeviceEntry {
  final String peerId;
  final String peerName;
  final ContractModel? contract;
  final String subtitle;
  final bool hasError;

  const _FolderDeviceEntry({
    required this.peerId,
    required this.peerName,
    this.contract,
    required this.subtitle,
    this.hasError = false,
  });
}

class _ReceivingFolderGroup {
  final String groupKey;
  final ContractModel? primaryContract;
  final List<ContractModel> contracts;
  final List<ReceivedDestinationSummaryModel> extraSummaries;
  final String rawPath;
  final String readablePath;
  final int totalFiles;
  final int lastAdded;
  final String? presetName;
  final ContractMigrationStatusModel? migration;
  final bool isAppPrivate;

  const _ReceivingFolderGroup({
    required this.groupKey,
    required this.primaryContract,
    required this.contracts,
    required this.extraSummaries,
    required this.rawPath,
    required this.readablePath,
    required this.totalFiles,
    required this.lastAdded,
    this.presetName,
    this.migration,
    required this.isAppPrivate,
  });

  String get cardContractId =>
      primaryContract?.contractId ?? extraSummaries.first.contractId;
}

class _SendingFolderGroup {
  final String groupKey;
  final ContractModel primaryContract;
  final List<ContractModel> contracts;
  final SourceCollectionModel? collection;
  final String rawPath;
  final String readablePath;
  final int fileCount;
  final String filterSummary;

  const _SendingFolderGroup({
    required this.groupKey,
    required this.primaryContract,
    required this.contracts,
    required this.collection,
    required this.rawPath,
    required this.readablePath,
    required this.fileCount,
    required this.filterSummary,
  });
}

/// Right Tab: Directional Folders Screen (ADR-0007 D5), replacing [FilesScreen].
class FoldersScreen extends StatefulWidget {
  final AppController controller;
  final ValueChanged<String>? onFocusDevice;
  final VoidCallback? onOpenSettings;
  final VoidCallback? onOpenLogs;

  const FoldersScreen({
    super.key,
    required this.controller,
    this.onFocusDevice,
    this.onOpenSettings,
    this.onOpenLogs,
  });

  @override
  State<FoldersScreen> createState() => _FoldersScreenState();
}

class _FoldersScreenState extends State<FoldersScreen> {
  _FolderFilter _filter = _FolderFilter.all;
  final Map<String, bool> _expandedDeviceLists = {};

  AppController get controller => widget.controller;

  void _openSettings() {
    if (widget.onOpenSettings != null) {
      widget.onOpenSettings!();
      return;
    }
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (_) => SettingsScreen(controller: controller),
      ),
    );
  }

  void _openLogs() {
    if (widget.onOpenLogs != null) {
      widget.onOpenLogs!();
      return;
    }
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (_) => LogsScreen(controller: controller),
      ),
    );
  }

  void _openContract(ContractModel contract) {
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (_) => ContractDetailScreen(
          controller: controller,
          contractKey: contract.key,
          onOpenLogs: _openLogs,
        ),
      ),
    );
  }

  Future<void> _moveReceivedToSharedFolder(ContractModel contract) async {
    PickedFolderResult? picked;
    try {
      picked = await controller.platformIo.pickFolder(writable: true);
    } on SafWritePermissionDeniedException catch (e) {
      if (mounted) showAppSnack(context, e.message, isError: true);
      return;
    } on FolderPickerUnavailableException {
      return;
    }
    if (picked == null || picked.pathOrUri.trim().isEmpty || !mounted) return;
    try {
      await controller.updateContractArchiveRoot(
        contract,
        picked.pathOrUri.trim(),
      );
      if (mounted) {
        showAppSnack(
          context,
          'Moving "${contract.mappingLabel}" to ${formatReadableFolderPath(picked.pathOrUri)}…',
        );
      }
    } catch (e) {
      if (mounted) {
        showAppSnack(context, ErrorTranslator.translate(e).detail, isError: true);
      }
    }
  }

  Future<void> _openInExplorer(
    String pathOrUri,
    String label, {
    ContractModel? receivingContract,
  }) async {
    final outcome = await controller.openFolderInExplorerDetailed(pathOrUri);
    if (!mounted || outcome == OpenFolderOutcome.opened) return;
    if (outcome == OpenFolderOutcome.appPrivateInaccessible) {
      final move = await showDialog<bool>(
        context: context,
        builder: (ctx) => AlertDialog(
          title: const Text('Saved in App-Private Storage'),
          content: const Text(
            'Android file managers cannot browse app-private storage. '
            'Move this sync to a shared folder (such as Documents/ORCSync) to browse your saved files directly.',
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.of(ctx).pop(false),
              child: const Text('Cancel'),
            ),
            if (receivingContract != null)
              FilledButton(
                onPressed: () => Navigator.of(ctx).pop(true),
                child: const Text('Move to Shared Folder'),
              ),
          ],
        ),
      );
      if (move == true && receivingContract != null && mounted) {
        await _moveReceivedToSharedFolder(receivingContract);
      }
      return;
    }
    showAppSnack(
      context,
      'Could not open "$label" in your file manager (${formatReadableFolderPath(pathOrUri)})',
      isError: true,
    );
  }

  Future<void> _runSyncNow(ContractModel contract) async {
    try {
      final res = await controller.syncNow(contract);
      if (mounted) {
        showAppSnack(
          context,
          res.deliveriesCommitted == 0
              ? '"${contract.mappingLabel}" is up to date'
              : 'Synced ${res.deliveriesCommitted} files (${formatBytes(res.bytesSent)})',
        );
      }
    } catch (e) {
      if (mounted) {
        showAppSnack(
          context,
          ErrorTranslator.translate(
            e,
            peerName: controller.peerNameFor(contract.targetDeviceId),
          ).detail,
          isError: true,
        );
      }
    }
  }

  Future<void> _runSyncNowGroup(List<ContractModel> activeContracts) async {
    if (activeContracts.isEmpty) return;
    if (activeContracts.length == 1) {
      await _runSyncNow(activeContracts.first);
      return;
    }
    final reachable = activeContracts
        .where((c) => controller.isPeerReachableForAutoSync(c.targetDeviceId))
        .toList(growable: false);
    final toSync = reachable.isNotEmpty ? reachable : [activeContracts.first];
    var totalCommitted = 0;
    try {
      for (final c in toSync) {
        final res = await controller.syncNow(c);
        totalCommitted += res.deliveriesCommitted;
      }
      if (mounted) {
        showAppSnack(
          context,
          totalCommitted == 0
              ? 'Folder is up to date across ${toSync.length} device(s)'
              : 'Synced $totalCommitted file(s) across ${toSync.length} device(s)',
        );
      }
    } catch (e) {
      if (mounted) {
        showAppSnack(context, ErrorTranslator.translate(e).detail, isError: true);
      }
    }
  }

  static int _contractPriority(String state) => switch (state) {
        'active' => 5,
        'paused' => 4,
        'target_approved' => 3,
        'needs_confirmation' => 2,
        'proposed' => 1,
        _ => 0,
      };

  String _folderTitleFromPath(String rawPath, {required String fallback}) {
    if (rawPath.trim().isEmpty) return fallback;
    final segs = extractDisplaySegments(rawPath);
    if (segs.isNotEmpty) return segs.last;
    return fallback;
  }

  List<_ReceivingFolderGroup> _buildReceivingGroups(
    List<ContractModel> receivingContracts,
    Map<String, ReceivedDestinationSummaryModel> destByContractId,
    List<ReceivedDestinationSummaryModel> extraReceived,
  ) {
    final destByNormKey = <String, ReceivedDestinationSummaryModel>{};
    for (final d in controller.receivedDestinations) {
      final k = normalizeLocationKey(d.destinationRoot);
      final key = k.isEmpty ? '__default_dest__' : k;
      destByNormKey.putIfAbsent(key, () => d);
    }

    final contractsByKey = <String, List<ContractModel>>{};
    final extrasByKey = <String, List<ReceivedDestinationSummaryModel>>{};
    final orderedKeys = <String>[];

    for (final c in receivingContracts) {
      final summary = destByContractId[c.contractId];
      final rawPath = summary?.destinationRoot ??
          c.localTargetArchiveRoot ??
          c.localPolicy?.destinationRoot ??
          controller.diagnostics?.effectiveDefaultDestinationRoot ??
          '';
      final norm = normalizeLocationKey(rawPath);
      final key = norm.isEmpty ? '__default_dest__' : norm;
      if (!contractsByKey.containsKey(key) && !extrasByKey.containsKey(key)) {
        orderedKeys.add(key);
      }
      contractsByKey.putIfAbsent(key, () => []).add(c);
    }

    for (final d in extraReceived) {
      final norm = normalizeLocationKey(d.destinationRoot);
      final key = norm.isEmpty ? '__default_dest__' : norm;
      if (!contractsByKey.containsKey(key) && !extrasByKey.containsKey(key)) {
        orderedKeys.add(key);
      }
      extrasByKey.putIfAbsent(key, () => []).add(d);
    }

    final groups = <_ReceivingFolderGroup>[];
    for (final key in orderedKeys) {
      final list = contractsByKey[key] ?? const [];
      final extras = extrasByKey[key] ?? const [];
      ContractModel? primary;
      for (final c in list) {
        if (primary == null ||
            _contractPriority(c.state) > _contractPriority(primary.state)) {
          primary = c;
        }
      }
      final summary = (primary != null ? destByContractId[primary.contractId] : null) ??
          destByNormKey[key] ??
          (extras.isNotEmpty ? extras.first : null);
      final rawPath = summary?.destinationRoot ??
          primary?.localTargetArchiveRoot ??
          primary?.localPolicy?.destinationRoot ??
          controller.diagnostics?.effectiveDefaultDestinationRoot ??
          '';
      final readablePath =
          rawPath.isNotEmpty ? formatReadableFolderPath(rawPath) : 'Default folder';
      final contractSum = list.fold<int>(
        0,
        (sum, c) => sum + (c.progress?.committedCount ?? 0),
      );
      final summaryFiles = summary?.totalFiles ?? 0;
      final totalFiles = summaryFiles > contractSum ? summaryFiles : contractSum;
      final lastAdded = summary?.lastSyncAddedFiles ?? 0;

      ContractMigrationStatusModel? migration;
      for (final c in list) {
        final m = controller.migrationStatusByContractId[c.contractId];
        if (m != null && m.needsAttention) {
          if (migration == null || (m.hasMissing && !migration.hasMissing)) {
            migration = m;
          }
        }
      }
      migration ??= (primary != null
              ? controller.migrationStatusByContractId[primary.contractId]
              : null) ??
          summary?.migrationStatus;

      final isAppPrivate =
          rawPath.isNotEmpty && isAppPrivateAndroidPath(rawPath);

      groups.add(
        _ReceivingFolderGroup(
          groupKey: key,
          primaryContract: primary,
          contracts: list,
          extraSummaries: extras,
          rawPath: rawPath,
          readablePath: readablePath,
          totalFiles: totalFiles,
          lastAdded: lastAdded,
          presetName: _presetNameFor(primary),
          migration: migration,
          isAppPrivate: isAppPrivate,
        ),
      );
    }
    return groups;
  }

  List<_SendingFolderGroup> _buildSendingGroups(
    List<ContractModel> sendingContracts,
    Map<String, SourceCollectionModel> colById,
  ) {
    final contractsByKey = <String, List<ContractModel>>{};
    final orderedKeys = <String>[];

    for (final c in sendingContracts) {
      final col = c.localSourceCollectionId != null
          ? colById[c.localSourceCollectionId!]
          : null;
      final rawPath = col?.localPath ?? '';
      final norm = normalizeLocationKey(rawPath);
      final key = norm.isNotEmpty
          ? 'path:$norm'
          : (c.localSourceCollectionId != null
              ? 'col:${c.localSourceCollectionId}'
              : 'ctr:${c.contractId}');
      if (!contractsByKey.containsKey(key)) {
        orderedKeys.add(key);
      }
      contractsByKey.putIfAbsent(key, () => []).add(c);
    }

    final groups = <_SendingFolderGroup>[];
    for (final key in orderedKeys) {
      final list = contractsByKey[key]!;
      var primary = list.first;
      SourceCollectionModel? col;
      for (final c in list) {
        if (_contractPriority(c.state) > _contractPriority(primary.state)) {
          primary = c;
        }
        if (col == null && c.localSourceCollectionId != null) {
          col = colById[c.localSourceCollectionId!];
        }
      }
      final rawPath = col?.localPath ?? '';
      final readablePath =
          rawPath.isNotEmpty ? formatReadableFolderPath(rawPath) : 'Local folder';
      final maxCommitted = list.fold<int>(
        0,
        (m, c) => (c.progress?.committedCount ?? 0) > m
            ? (c.progress?.committedCount ?? 0)
            : m,
      );
      final fileCount = (col != null && col.indexedFilesCount > 0)
          ? col.indexedFilesCount
          : maxCommitted;

      final filterSet = <String>{};
      var hasAllFiles = false;
      for (final c in list) {
        if (c.includeExtensions.isEmpty) {
          hasAllFiles = true;
        } else {
          filterSet.addAll(c.includeExtensions);
        }
      }
      final String filterSummary;
      if (list.length == 1) {
        final exts = primary.includeExtensions;
        filterSummary = exts.isEmpty
            ? 'All files'
            : exts.take(5).map((e) => '.$e').join(', ');
      } else if (hasAllFiles && filterSet.isEmpty) {
        filterSummary = 'All files';
      } else if (hasAllFiles && filterSet.isNotEmpty) {
        filterSummary = 'Mixed file filters';
      } else {
        filterSummary = filterSet.take(5).map((e) => '.$e').join(', ');
      }

      groups.add(
        _SendingFolderGroup(
          groupKey: key,
          primaryContract: primary,
          contracts: list,
          collection: col,
          rawPath: rawPath,
          readablePath: readablePath,
          fileCount: fileCount,
          filterSummary: filterSummary,
        ),
      );
    }
    return groups;
  }

  String? _presetNameFor(ContractModel? contract) {
    if (contract == null) return null;
    final pid = contract.localPolicy?.presetId;
    if (pid != null && pid.isNotEmpty) {
      for (final p in controller.organizationPresets) {
        if (p.presetId == pid) return p.name;
      }
    }
    final tpl = contract.routingTemplate;
    if (tpl == null || tpl.isEmpty) return null;
    for (final p in controller.organizationPresets) {
      if (p.template == tpl) return p.name;
    }
    return 'Custom Layout';
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: controller,
      builder: (context, _) {
        final t = context.orc;
        final myId = controller.myDeviceId;

        final receivingContracts = controller.contracts
            .where((c) => c.isTargetFor(myId) && !c.isDeletable)
            .toList(growable: false);
        final sendingContracts = controller.contracts
            .where((c) => c.isSourceFor(myId) && !c.isDeletable)
            .toList(growable: false);

        final destByContractId = <String, ReceivedDestinationSummaryModel>{
          for (final d in controller.receivedDestinations) d.contractId: d,
        };
        final colById = <String, SourceCollectionModel>{
          for (final col in controller.collections) col.collectionId: col,
        };

        // Include any ReceivedDestinationSummaryModel without a matching contract
        // (defensive for minimal test setups).
        final extraReceived = controller.receivedDestinations
            .where((d) =>
                !receivingContracts.any((c) => c.contractId == d.contractId))
            .toList(growable: false);

        final sendingGroups = _buildSendingGroups(sendingContracts, colById);
        final receivingGroups = _buildReceivingGroups(
          receivingContracts,
          destByContractId,
          extraReceived,
        );

        final recvCount = receivingGroups.length;
        final sendCount = sendingGroups.length;
        final totalCount = recvCount + sendCount;

        final showReceiving =
            _filter == _FolderFilter.all || _filter == _FolderFilter.receiving;
        final showSending =
            _filter == _FolderFilter.all || _filter == _FolderFilter.sending;

        final defaultRoot =
            controller.diagnostics?.effectiveDefaultDestinationRoot ?? '';
        final defaultLabel = defaultRoot.isNotEmpty
            ? formatReadableFolderPath(defaultRoot)
            : 'Not set';

        return RefreshIndicator(
          onRefresh: () => controller.refreshAll(),
          child: ListView(
            physics: const AlwaysScrollableScrollPhysics(),
            padding: EdgeInsets.fromLTRB(
              16,
              12,
              16,
              scrollBottomPadding(context, hasFab: true),
            ),
            children: [
              // Top bar: segmented filter + clickable Default Save Root indicator
              OrcSegmentedControl<_FolderFilter>(
                key: const Key('folders_filter_control'),
                expand: true,
                selected: _filter,
                onChanged: (next) => setState(() => _filter = next),
                options: [
                  OrcSegmentOption(
                    key: const Key('folders_filter_all'),
                    value: _FolderFilter.all,
                    label: 'All ($totalCount)',
                  ),
                  OrcSegmentOption(
                    key: const Key('folders_filter_receiving'),
                    value: _FolderFilter.receiving,
                    label: 'Receiving ($recvCount)',
                  ),
                  OrcSegmentOption(
                    key: const Key('folders_filter_sending'),
                    value: _FolderFilter.sending,
                    label: 'Sending ($sendCount)',
                  ),
                ],
              ),
              const SizedBox(height: 10),
              InkWell(
                key: const Key('folders_default_root_pill'),
                onTap: _openSettings,
                borderRadius: BorderRadius.circular(8),
                child: OrcWell(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 10,
                    vertical: 6,
                  ),
                  child: Row(
                    children: [
                      Icon(
                        Icons.folder_special_outlined,
                        size: 14,
                        color: t.amberText,
                      ),
                      const SizedBox(width: 6),
                      Expanded(
                        child: Text(
                          'Default save folder: $defaultLabel',
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: OrcTypography.mono(
                            fontSize: 11.5,
                            color: t.textSecondary,
                          ),
                        ),
                      ),
                      Icon(
                        Icons.chevron_right,
                        size: 16,
                        color: t.textMuted,
                      ),
                    ],
                  ),
                ),
              ),
              const SizedBox(height: 12),

              if (totalCount == 0)
                EmptyStateView(
                  icon: Icons.folder_outlined,
                  title: 'No synced folders yet',
                  subtitle:
                      'Share a local folder or accept an incoming share from a paired device.',
                  actionLabel: 'New Sync',
                  onAction: () {
                    Navigator.of(context).push(
                      MaterialPageRoute<void>(
                        builder: (_) =>
                            NewSyncWizardScreen(controller: controller),
                      ),
                    );
                  },
                ),

              // Receiving Folder Cards (Left-aligned, Amber)
              if (showReceiving)
                for (final group in receivingGroups)
                  _buildReceivingGroupCard(context, group),

              // Sending Folder Cards (Right-aligned, Olive)
              if (showSending)
                for (final group in sendingGroups)
                  _buildSendingGroupCard(context, group),
            ],
          ),
        );
      },
    );
  }

  OrcLedColor _ledForPeer(String peerId) {
    final info = controller.peerReachabilityByDeviceId(peerId);
    if (info == null) return OrcLedColor.muted;
    return switch (info.state) {
      PeerReachabilityState.directLink => OrcLedColor.amber,
      PeerReachabilityState.onlineWifi => OrcLedColor.green,
      PeerReachabilityState.checking => OrcLedColor.amber,
      PeerReachabilityState.offline => OrcLedColor.muted,
      PeerReachabilityState.revoked => OrcLedColor.red,
    };
  }

  String _deviceRuleSubtitle(ContractModel c, {required String folderTitle}) {
    final committed = c.progress?.committedCount ?? 0;
    final failed = c.progress?.failedCount ?? 0;
    final stateStr = switch (c.state) {
      'proposed' => 'Waiting for approval',
      'needs_confirmation' => 'Needs confirmation',
      'target_approved' => 'Activating…',
      'paused' => 'Paused • $committed files',
      _ => failed > 0 ? '$failed failed • $committed synced' : '$committed files synced',
    };
    if (c.mappingLabel.isNotEmpty && c.mappingLabel != folderTitle) {
      return '${c.mappingLabel} • $stateStr';
    }
    return stateStr;
  }

  Widget _buildCollapsibleDevicesSection(
    BuildContext context, {
    required String expandKey,
    required List<_FolderDeviceEntry> devices,
  }) {
    final t = context.orc;
    final expanded = _expandedDeviceLists[expandKey] ?? false;
    final namesPreview = devices
        .map((d) => d.peerName)
        .where((n) => n.isNotEmpty)
        .toSet()
        .join(', ');
    final countLabel =
        '${devices.length} ${devices.length == 1 ? 'device' : 'devices'}';

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        const SizedBox(height: 10),
        Divider(height: 1, color: t.borderSubtle),
        InkWell(
          key: Key('folder_devices_toggle_$expandKey'),
          onTap: () => setState(() {
            _expandedDeviceLists[expandKey] = !expanded;
          }),
          borderRadius: BorderRadius.circular(8),
          child: Padding(
            padding: const EdgeInsets.only(top: 8, bottom: 2),
            child: Row(
              children: [
                Icon(
                  Icons.devices_outlined,
                  size: 14,
                  color: t.textSecondary,
                ),
                const SizedBox(width: 6),
                Text(
                  countLabel,
                  style: TextStyle(
                    fontSize: 12,
                    fontWeight: FontWeight.w600,
                    color: t.textPrimary,
                  ),
                ),
                if (namesPreview.isNotEmpty) ...[
                  const SizedBox(width: 6),
                  Expanded(
                    child: Text(
                      namesPreview,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: TextStyle(
                        fontSize: 11.5,
                        color: t.textMuted,
                      ),
                    ),
                  ),
                ] else
                  const Spacer(),
                Icon(
                  expanded ? Icons.expand_less : Icons.expand_more,
                  size: 18,
                  color: t.textSecondary,
                ),
              ],
            ),
          ),
        ),
        if (expanded) ...[
          const SizedBox(height: 8),
          for (final dev in devices)
            Padding(
              padding: const EdgeInsets.only(bottom: 6),
              child: OrcWell(
                padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 7),
                onTap: dev.contract != null
                    ? () => _openContract(dev.contract!)
                    : (widget.onFocusDevice != null && dev.peerId.isNotEmpty
                        ? () => widget.onFocusDevice!(dev.peerId)
                        : null),
                child: Row(
                  children: [
                    OrcStatusLed(color: _ledForPeer(dev.peerId), size: 8),
                    const SizedBox(width: 8),
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            dev.peerName,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: TextStyle(
                              fontSize: 12.5,
                              fontWeight: FontWeight.w600,
                              color: t.textPrimary,
                            ),
                          ),
                          if (dev.subtitle.isNotEmpty)
                            Text(
                              dev.subtitle,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: TextStyle(
                                fontSize: 11,
                                color: dev.hasError
                                    ? t.statusRed
                                    : t.textSecondary,
                              ),
                            ),
                        ],
                      ),
                    ),
                    if (widget.onFocusDevice != null && dev.peerId.isNotEmpty)
                      IconButton(
                        tooltip: 'View ${dev.peerName}',
                        visualDensity: VisualDensity.compact,
                        constraints: const BoxConstraints(
                          minWidth: 32,
                          minHeight: 32,
                        ),
                        padding: EdgeInsets.zero,
                        icon: Icon(
                          Icons.devices_outlined,
                          size: 16,
                          color: t.textSecondary,
                        ),
                        onPressed: () => widget.onFocusDevice!(dev.peerId),
                      ),
                    if (dev.contract != null)
                      Icon(
                        Icons.chevron_right,
                        size: 16,
                        color: t.textMuted,
                      ),
                  ],
                ),
              ),
            ),
        ],
      ],
    );
  }

  Widget _buildReceivingGroupCard(
    BuildContext context,
    _ReceivingFolderGroup group,
  ) {
    final t = context.orc;
    final primary = group.primaryContract;
    final cardId = group.cardContractId;
    final expandKey = 'recv_${group.groupKey}';
    final folderTitle = group.contracts.length == 1
        ? primary!.mappingLabel
        : (group.contracts.isEmpty && group.extraSummaries.length == 1
            ? group.extraSummaries.first.syncName
            : _folderTitleFromPath(
                group.rawPath,
                fallback: primary?.mappingLabel ?? 'Saved Folder',
              ));

    final devices = <_FolderDeviceEntry>[
      for (final c in group.contracts)
        _FolderDeviceEntry(
          peerId: c.sourceDeviceId,
          peerName: controller.peerNameFor(c.sourceDeviceId),
          contract: c,
          subtitle: _deviceRuleSubtitle(c, folderTitle: folderTitle),
          hasError: (c.progress?.failedCount ?? 0) > 0,
        ),
      for (final d in group.extraSummaries)
        _FolderDeviceEntry(
          peerId: d.sourceDeviceId,
          peerName: controller.peers.any((p) => p.deviceId == d.sourceDeviceId)
              ? controller.peerNameFor(d.sourceDeviceId)
              : d.sourceDeviceName,
          subtitle: '${d.totalFiles} files',
        ),
    ];

    final migration = group.migration;

    return SpatialAlignBox(
      direction: SyncFeedDirectionDto.incoming,
      child: OrcCard(
        key: Key('receiving_folder_card_$cardId'),
        tone: (migration?.needsAttention == true)
            ? OrcCardTone.attention
            : OrcCardTone.incoming,
        margin: const EdgeInsets.only(bottom: 10),
        onTap: group.contracts.length == 1
            ? () => _openContract(primary!)
            : (devices.isNotEmpty
                ? () => setState(() {
                      _expandedDeviceLists[expandKey] =
                          !(_expandedDeviceLists[expandKey] ?? false);
                    })
                : null),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                const OrcPill(
                  label: 'Receiving',
                  tone: OrcPillTone.amber,
                ),
                const Spacer(),
                const SizedBox(width: 8),
                Text(
                  group.lastAdded > 0
                      ? '${group.totalFiles} files • +${group.lastAdded}'
                      : '${group.totalFiles} files',
                  style: OrcTypography.mono(
                    fontSize: 11.5,
                    color: t.textSecondary,
                  ),
                ),
              ],
            ),
            const SizedBox(height: 8),
            Text(
              folderTitle,
              style: TextStyle(
                fontWeight: FontWeight.w700,
                fontSize: 15,
                color: t.textPrimary,
              ),
            ),
            const SizedBox(height: 6),
            OrcWell(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Row(
                    children: [
                      Icon(Icons.folder_outlined, size: 14, color: t.amberText),
                      const SizedBox(width: 6),
                      Expanded(
                        child: Text(
                          group.readablePath,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: OrcTypography.mono(
                            fontSize: 11.5,
                            color: t.textPrimary,
                          ),
                        ),
                      ),
                    ],
                  ),
                  if (group.presetName != null) ...[
                    const SizedBox(height: 3),
                    Text(
                      group.presetName!,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: TextStyle(fontSize: 11, color: t.textMuted),
                    ),
                  ],
                ],
              ),
            ),
            if (group.isAppPrivate ||
                (migration != null && migration.needsAttention)) ...[
              const SizedBox(height: 8),
              Wrap(
                spacing: 6,
                runSpacing: 4,
                children: [
                  if (group.isAppPrivate)
                    OrcPill(
                      key: Key('received_app_private_banner_$cardId'),
                      label: 'App-private storage',
                      tone: OrcPillTone.amber,
                      icon: Icons.visibility_off_outlined,
                    ),
                  if (migration != null && migration.hasMissing)
                    OrcPill(
                      key: Key('received_migration_strip_$cardId'),
                      label:
                          '${migration.job?.missingCount ?? 0} files not found locally',
                      tone: OrcPillTone.red,
                      icon: Icons.warning_amber_rounded,
                    )
                  else if (migration != null && migration.isOutOfSync)
                    OrcPill(
                      key: Key('received_migration_strip_$cardId'),
                      label: 'Out of sync',
                      tone: OrcPillTone.amber,
                      icon: Icons.drive_file_move_outlined,
                    ),
                ],
              ),
            ],
            if (group.rawPath.isNotEmpty) ...[
              const SizedBox(height: 10),
              Wrap(
                spacing: 8,
                runSpacing: 6,
                children: [
                  OrcButton(
                    key: Key('open_received_folder_$cardId'),
                    label: 'Open Folder',
                    icon: Icons.folder_open_outlined,
                    variant: OrcButtonVariant.olive,
                    size: OrcButtonSize.xs,
                    onPressed: () => _openInExplorer(
                      group.rawPath,
                      folderTitle,
                      receivingContract: primary,
                    ),
                  ),
                ],
              ),
            ],
            if (devices.isNotEmpty)
              _buildCollapsibleDevicesSection(
                context,
                expandKey: expandKey,
                devices: devices,
              ),
          ],
        ),
      ),
    );
  }

  Widget _buildSendingGroupCard(
    BuildContext context,
    _SendingFolderGroup group,
  ) {
    final t = context.orc;
    final primary = group.primaryContract;
    final expandKey = 'send_${group.groupKey}';
    final folderTitle = group.collection?.label ?? primary.mappingLabel;
    final activeContracts = group.contracts
        .where((c) => c.state == 'active')
        .toList(growable: false);
    final isSyncing = group.contracts
        .any((c) => controller.syncingContractKeys.contains(c.key));

    final devices = <_FolderDeviceEntry>[
      for (final c in group.contracts)
        _FolderDeviceEntry(
          peerId: c.targetDeviceId,
          peerName: controller.peerNameFor(c.targetDeviceId),
          contract: c,
          subtitle: _deviceRuleSubtitle(c, folderTitle: folderTitle),
          hasError: (c.progress?.failedCount ?? 0) > 0,
        ),
    ];

    return SpatialAlignBox(
      direction: SyncFeedDirectionDto.outgoing,
      child: OrcCard(
        key: Key('sending_folder_card_${primary.contractId}'),
        tone: OrcCardTone.outgoing,
        margin: const EdgeInsets.only(bottom: 10),
        onTap: group.contracts.length == 1
            ? () => _openContract(primary)
            : () => setState(() {
                  _expandedDeviceLists[expandKey] =
                      !(_expandedDeviceLists[expandKey] ?? false);
                }),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                const OrcPill(
                  label: 'Sending',
                  tone: OrcPillTone.olive,
                ),
                const Spacer(),
                const SizedBox(width: 8),
                Text(
                  '${group.fileCount} files',
                  style: OrcTypography.mono(
                    fontSize: 11.5,
                    color: t.textSecondary,
                  ),
                ),
              ],
            ),
            const SizedBox(height: 8),
            Text(
              folderTitle,
              style: TextStyle(
                fontWeight: FontWeight.w700,
                fontSize: 15,
                color: t.textPrimary,
              ),
            ),
            const SizedBox(height: 6),
            OrcWell(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Row(
                    children: [
                      Icon(Icons.folder_outlined, size: 14, color: t.oliveText),
                      const SizedBox(width: 6),
                      Expanded(
                        child: Text(
                          group.readablePath,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: OrcTypography.mono(
                            fontSize: 11.5,
                            color: t.textPrimary,
                          ),
                        ),
                      ),
                    ],
                  ),
                  const SizedBox(height: 3),
                  Text(
                    group.filterSummary,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(fontSize: 11, color: t.textMuted),
                  ),
                ],
              ),
            ),
            if (group.rawPath.isNotEmpty || activeContracts.isNotEmpty) ...[
              const SizedBox(height: 10),
              Wrap(
                spacing: 8,
                runSpacing: 6,
                children: [
                  if (group.rawPath.isNotEmpty)
                    OrcButton(
                      label: 'Open Folder',
                      icon: Icons.folder_open_outlined,
                      variant: OrcButtonVariant.steel,
                      size: OrcButtonSize.xs,
                      onPressed: () =>
                          _openInExplorer(group.rawPath, folderTitle),
                    ),
                  if (activeContracts.isNotEmpty)
                    OrcButton(
                      label: isSyncing ? 'Syncing…' : 'Sync Now',
                      icon: Icons.sync,
                      loading: isSyncing,
                      variant: OrcButtonVariant.olive,
                      size: OrcButtonSize.xs,
                      onPressed: isSyncing
                          ? null
                          : () => _runSyncNowGroup(activeContracts),
                    ),
                ],
              ),
            ],
            if (devices.isNotEmpty)
              _buildCollapsibleDevicesSection(
                context,
                expandKey: expandKey,
                devices: devices,
              ),
          ],
        ),
      ),
    );
  }
}
