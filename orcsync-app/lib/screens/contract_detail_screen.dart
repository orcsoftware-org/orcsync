import 'dart:io';

import 'package:material_ui/material_ui.dart';

import '../l10n/l10n.dart';
import '../models/orcsync_models.dart';
import '../services/platform_io_service.dart';
import '../state/app_controller.dart';
import '../theme/orcsync_theme.dart';
import '../utils/folder_display_utils.dart';
import '../widgets/common_widgets.dart';
import '../widgets/incoming_sync_form_sections.dart';
import '../widgets/migration_status_widgets.dart';
import '../widgets/tactile/tactile_widgets.dart';
import 'approve_contract_screen.dart';
import 'preset_editor_screen.dart';

/// Unified sync detail & edit screen.
///
/// - Incoming pending proposals automatically render [ApproveContractScreen].
/// - Existing incoming syncs share the exact same suggested-layouts, destination
///   picker, live example preview, and collision-policy form as
///   [ApproveContractScreen], replacing the old compact form.
/// - Outgoing syncs render source folder, filter chips, lifecycle controls, and
///   receiver layout privacy status.
class ContractDetailScreen extends StatefulWidget {
  final AppController controller;
  final String contractKey;
  final VoidCallback onOpenLogs;

  const ContractDetailScreen({
    super.key,
    required this.controller,
    required this.contractKey,
    required this.onOpenLogs,
  });

  @override
  State<ContractDetailScreen> createState() => _ContractDetailScreenState();
}

class _ContractDetailScreenState extends State<ContractDetailScreen> {
  String _destinationRoot = '';
  bool _destinationCleared = false;
  String? _selectedPresetId;
  String _template = '{rel_dir}/{filename}';
  String _timezone = 'UTC';
  String _fallbackTemplate = 'UNSORTED/{rel_dir}/{filename}';
  Map<String, String> _categoryOverrides = const {};
  CollisionPolicyDto _collisionPolicy = CollisionPolicyDto.replace;
  bool _shareLayoutPreview = false;
  bool _showMoreOptions = false;
  bool _dirty = false;
  bool _saving = false;
  String? _submitOverlapError;
  String? _lastSyncedSignature;
  bool _initialized = false;

  RoutingPreviewResult? _preview;
  String? _previewError;

  AppController get controller => widget.controller;

  ContractModel? _findContract() {
    for (final c in controller.contracts) {
      if (c.key == widget.contractKey) return c;
    }
    return null;
  }

  @override
  void initState() {
    super.initState();
    controller.addListener(_onControllerChanged);
    final c = _findContract();
    if (c != null) {
      _syncFromContract(c, force: true);
    }
  }

  @override
  void dispose() {
    controller.removeListener(_onControllerChanged);
    super.dispose();
  }

  void _onControllerChanged() {
    if (!mounted) return;
    final c = _findContract();
    if (c != null && !_dirty) {
      _syncFromContract(c, force: false);
    }
  }

  String _contractSignature(ContractModel c) {
    final lp = c.localPolicy;
    return [
      c.localTargetArchiveRoot ?? '',
      lp?.destinationRoot ?? '',
      lp?.presetId ?? '',
      c.routingTemplate ?? '',
      c.calendarTimezone ?? '',
      c.fallbackTemplate ?? '',
      lp?.collisionPolicy.name ?? '',
      lp?.shareLayoutPreviewWithSender.toString() ?? 'false',
    ].join('|');
  }

  void _syncFromContract(ContractModel contract, {required bool force}) {
    final sig = _contractSignature(contract);
    if (!force && sig == _lastSyncedSignature) return;
    _lastSyncedSignature = sig;

    final isSending = contract.isSourceFor(controller.myDeviceId);
    if (isSending || contract.state == 'proposed') {
      _initialized = true;
      return;
    }

    final presets = resolveIncomingPresets(controller);
    final template = contract.routingTemplate ?? '{rel_dir}/{filename}';
    final fallback =
        contract.fallbackTemplate ?? 'UNSORTED/{rel_dir}/{filename}';
    final presetId = resolveMatchingPresetId(
      presets: presets,
      explicitPresetId: contract.localPolicy?.presetId,
      template: template,
      fallbackTemplate: fallback,
    );

    final nextDest =
        contract.localTargetArchiveRoot ?? contract.localPolicy?.destinationRoot ?? '';
    final nextTz = contract.calendarTimezone ?? 'UTC';
    final nextOverrides = Map<String, String>.from(contract.categoryOverrides);
    final nextCollision =
        contract.localPolicy?.collisionPolicy ?? CollisionPolicyDto.replace;
    final nextShare = contract.oneTime
        ? false
        : (contract.localPolicy?.shareLayoutPreviewWithSender ?? false);

    void assign() {
      _destinationRoot = nextDest;
      _destinationCleared = false;
      _selectedPresetId = presetId;
      _template = template;
      _timezone = nextTz;
      _fallbackTemplate = fallback;
      _categoryOverrides = nextOverrides;
      _collisionPolicy = nextCollision;
      _shareLayoutPreview = nextShare;
      _submitOverlapError = null;
      _dirty = false;
      _initialized = true;
    }

    if (force) {
      assign();
    } else {
      setState(assign);
    }
    _refreshPreview(contract);
  }

  Future<void> _refreshPreview(ContractModel contract) async {
    final sourceName = controller.peerNameFor(contract.sourceDeviceId);
    try {
      final result = await controller.previewRouting(
        template: _template,
        calendarTimezone: _timezone,
        fallbackTemplate: _fallbackTemplate,
        peerName: sourceName,
        peerId: contract.sourceDeviceId,
        syncName: contract.mappingLabel,
        syncId: contract.contractId,
        categoryOverrides: _categoryOverrides,
      );
      if (mounted) {
        setState(() {
          _preview = result;
          _previewError = null;
        });
      }
    } catch (e) {
      if (mounted) {
        setState(() {
          _preview = null;
          _previewError = e is OrcsyncBackendException ? e.message : e.toString();
        });
      }
    }
  }

  void _applyPreset(ContractModel contract, OrganizationPresetRecordDto preset) {
    setState(() {
      _selectedPresetId = preset.presetId;
      _template = preset.template;
      _timezone = preset.calendarTimezone;
      _fallbackTemplate = preset.fallbackTemplate;
      _categoryOverrides = Map.of(preset.categoryOverrides);
      _dirty = true;
    });
    _refreshPreview(contract);
  }

  Future<void> _pickDestinationFolder(ContractModel contract) async {
    PickedFolderResult? picked;
    var pickerUnavailable = false;
    try {
      picked = await controller.platformIo.pickFolder(writable: true);
    } on SafWritePermissionDeniedException catch (e) {
      if (mounted) {
        showAppSnack(context, e.message, isError: true);
      }
      return;
    } on FolderPickerUnavailableException {
      pickerUnavailable = true;
    }
    if (!mounted) return;
    if (picked != null && picked.pathOrUri.trim().isNotEmpty) {
      setState(() {
        _destinationRoot = picked!.pathOrUri.trim();
        _destinationCleared = false;
        _submitOverlapError = null;
        _dirty = true;
      });
      return;
    }
    if (pickerUnavailable && !Platform.isAndroid && mounted) {
      final l10n = context.l10n;
      final ctrl = TextEditingController(text: _destinationRoot);
      final entered = await showDialog<String>(
        context: context,
        builder: (ctx) => AlertDialog(
          title: Text(l10n.contractDestDialogTitle),
          content: TextField(
            controller: ctrl,
            autofocus: true,
            decoration: InputDecoration(
              labelText: l10n.contractDestDialogLabel,
              hintText: Platform.isWindows
                  ? r'C:\Users\you\ORCSync\Camera'
                  : '/home/user/ORCSync/Camera',
              border: const OutlineInputBorder(),
            ),
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.of(ctx).pop(),
              child: Text(l10n.commonCancel),
            ),
            FilledButton(
              onPressed: () => Navigator.of(ctx).pop(ctrl.text.trim()),
              child: Text(l10n.approveUseFolder),
            ),
          ],
        ),
      );
      if (entered != null && mounted) {
        setState(() {
          _destinationRoot = entered;
          _destinationCleared = entered.isEmpty;
          _submitOverlapError = null;
          _dirty = true;
        });
      }
    }
  }

  Future<void> _moveToSharedFolderImmediately(ContractModel contract) async {
    PickedFolderResult? picked;
    try {
      picked = await controller.platformIo.pickFolder(writable: true);
    } on SafWritePermissionDeniedException catch (e) {
      if (mounted) {
        showAppSnack(context, e.message, isError: true);
      }
      return;
    } on FolderPickerUnavailableException {
      return;
    }
    if (picked == null || picked.pathOrUri.trim().isEmpty || !mounted) return;
    final nextRoot = picked.pathOrUri.trim();
    try {
      final mig = await controller.updateContractArchiveRoot(contract, nextRoot);
      if (mounted) {
        setState(() {
          _destinationRoot = nextRoot;
          _destinationCleared = false;
          _dirty = false;
        });
        showAppSnack(
          context,
          _postSaveMigrationMessage(context.l10n, mig, nextRoot: nextRoot),
        );
      }
    } catch (e) {
      if (mounted) {
        showAppSnack(
          context,
          ErrorTranslator.translate(e, l10n: context.l10n).detail,
          isError: true,
        );
      }
    }
  }

  Future<void> _openCustomizeEditor(ContractModel contract) async {
    final peerName = controller.peerNameFor(contract.sourceDeviceId);
    final result = await Navigator.of(context).push<PresetEditorResult>(
      MaterialPageRoute<PresetEditorResult>(
        builder: (_) => PresetEditorScreen(
          controller: controller,
          mode: PresetEditorMode.editContractLocalPolicy,
          initialDestinationRoot: _destinationRoot,
          initialTemplate: _template,
          initialTimezone: _timezone,
          initialFallbackTemplate: _fallbackTemplate,
          samplePeerName: peerName,
          samplePeerId: contract.sourceDeviceId,
          sampleSyncName: contract.mappingLabel,
          sampleSyncId: contract.contractId,
        ),
      ),
    );
    if (result == null || !mounted) return;
    setState(() {
      if (result.destinationCleared) {
        _destinationRoot = '';
        _destinationCleared = true;
      } else if (result.destinationRoot != null) {
        final nextDest = result.destinationRoot!.trim();
        if (nextDest != _destinationRoot.trim()) {
          _destinationRoot = nextDest;
          _destinationCleared = nextDest.isEmpty;
        }
      }
      _template = result.template;
      _timezone = result.calendarTimezone;
      _fallbackTemplate = result.fallbackTemplate;
      _selectedPresetId = result.savedPreset?.presetId ??
          resolveMatchingPresetId(
            presets: resolveIncomingPresets(controller),
            template: result.template,
            fallbackTemplate: result.fallbackTemplate,
          );
      _submitOverlapError = null;
      _dirty = true;
    });
    _refreshPreview(contract);
    if (result.savedPreset != null) {
      showAppSnack(
        context,
        context.l10n.approveSavedPreset(result.savedPreset!.name),
      );
    }
  }

  Future<void> _saveChanges(ContractModel contract) async {
    final l10n = context.l10n;
    setState(() => _saving = true);
    try {
      final String? destArg;
      if (_destinationCleared) {
        destArg = '';
      } else if (_destinationRoot.trim().isNotEmpty) {
        destArg = _destinationRoot.trim();
      } else {
        destArg = null;
      }
      final mig = await controller.updateContractLocalPolicy(
        contract: contract,
        destinationRoot: destArg,
        presetId: _selectedPresetId,
        routingTemplate: _template,
        calendarTimezone: _timezone,
        fallbackTemplate: _fallbackTemplate,
        categoryOverrides: _categoryOverrides,
        shareLayoutPreviewWithSender:
            contract.oneTime ? false : _shareLayoutPreview,
        collisionPolicy: _collisionPolicy,
      );
      if (!mounted) return;
      setState(() {
        _dirty = false;
        _destinationCleared = false;
        _submitOverlapError = null;
      });
      showAppSnack(
        context,
        _postSaveMigrationMessage(
          l10n,
          mig,
          nextRoot: destArg,
        ),
      );
    } catch (e) {
      if (mounted) {
        final detail = ErrorTranslator.translate(e, l10n: l10n).detail;
        if (detail.toLowerCase().contains('sync loop') ||
            detail.toLowerCase().contains('overlaps')) {
          setState(() => _submitOverlapError = detail);
        }
        showAppSnack(context, detail, isError: true);
      }
    } finally {
      if (mounted) setState(() => _saving = false);
    }
  }

  Future<void> _openIncomingFolder(
    BuildContext context,
    ContractModel contract,
    String rawTarget,
    String displayTarget,
  ) async {
    final l10n = context.l10n;
    final outcome = await controller.openFolderInExplorerDetailed(rawTarget);
    if (!context.mounted || outcome == OpenFolderOutcome.opened) return;
    if (outcome == OpenFolderOutcome.appPrivateInaccessible) {
      final move = await showDialog<bool>(
        context: context,
        builder: (ctx) => AlertDialog(
          title: Text(l10n.foldersAppPrivateTitle),
          content: Text(l10n.foldersAppPrivateBody),
          actions: [
            TextButton(
              onPressed: () => Navigator.of(ctx).pop(false),
              child: Text(l10n.commonCancel),
            ),
            FilledButton(
              onPressed: () => Navigator.of(ctx).pop(true),
              child: Text(l10n.incomingMoveToShared),
            ),
          ],
        ),
      );
      if (move == true && context.mounted) {
        await _moveToSharedFolderImmediately(contract);
      }
      return;
    }
    showAppSnack(
      context,
      l10n.commonCouldNotOpenFolder(displayTarget),
      isError: true,
    );
  }

  Future<void> _editAlias(BuildContext context, ContractModel contract) async {
    final l10n = context.l10n;
    final ctrl = TextEditingController(text: contract.localAlias ?? '');
    final result = await showDialog<String>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(l10n.contractEditAliasTitle),
        content: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              l10n.contractEditAliasBody(contract.rawMappingLabel),
              style: Theme.of(ctx).textTheme.bodySmall,
            ),
            const SizedBox(height: 12),
            TextField(
              key: const Key('contract_alias_text_field'),
              controller: ctrl,
              autofocus: true,
              maxLength: 64,
              decoration: InputDecoration(
                labelText: l10n.contractAliasLabel,
                hintText: contract.rawMappingLabel,
                border: const OutlineInputBorder(),
              ),
            ),
          ],
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(),
            child: Text(l10n.commonCancel),
          ),
          FilledButton(
            key: const Key('contract_alias_save_button'),
            onPressed: () => Navigator.of(ctx).pop(ctrl.text.trim()),
            child: Text(l10n.commonSave),
          ),
        ],
      ),
    );
    if (result == null || !context.mounted) return;
    try {
      final saved = await controller.setContractAlias(
        contract.contractId,
        result.isEmpty ? null : result,
      );
      if (context.mounted) {
        showAppSnack(
          context,
          saved != null
              ? l10n.contractRenamedSnack(saved)
              : l10n.contractAliasCleared(contract.rawMappingLabel),
        );
      }
    } catch (e) {
      if (context.mounted) {
        showAppSnack(
          context,
          ErrorTranslator.translate(e, l10n: l10n).detail,
          isError: true,
        );
      }
    }
  }

  Future<void> _confirmRevoke(
    BuildContext context,
    ContractModel contract,
  ) async {
    final l10n = context.l10n;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(l10n.contractStopTitle),
        content: Text(l10n.contractStopBody),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(false),
            child: Text(l10n.commonCancel),
          ),
          FilledButton(
            style: FilledButton.styleFrom(
              backgroundColor: Theme.of(ctx).colorScheme.error,
            ),
            onPressed: () => Navigator.of(ctx).pop(true),
            child: Text(l10n.contractStopButton),
          ),
        ],
      ),
    );
    if (confirmed == true && context.mounted) {
      try {
        await controller.revokeContract(contract);
        if (context.mounted) {
          showAppSnack(context, l10n.contractStoppedSnack);
        }
      } catch (e) {
        if (context.mounted) {
          showAppSnack(
            context,
            ErrorTranslator.translate(e, l10n: l10n).detail,
            isError: true,
          );
        }
      }
    }
  }

  Future<void> _confirmDelete(
    BuildContext context,
    ContractModel contract,
  ) async {
    final l10n = context.l10n;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(l10n.contractDeleteTitle),
        content: Text(l10n.contractDeleteBody(contract.mappingLabel)),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(false),
            child: Text(l10n.commonCancel),
          ),
          FilledButton(
            style: FilledButton.styleFrom(
              backgroundColor: Theme.of(ctx).colorScheme.error,
            ),
            onPressed: () => Navigator.of(ctx).pop(true),
            child: Text(l10n.commonDelete),
          ),
        ],
      ),
    );
    if (confirmed == true && context.mounted) {
      try {
        await controller.deleteContract(contract);
        if (context.mounted) {
          showAppSnack(context, l10n.contractDeletedSnack(contract.mappingLabel));
          Navigator.of(context).pop();
        }
      } catch (e) {
        if (context.mounted) {
          showAppSnack(
            context,
            ErrorTranslator.translate(e, l10n: l10n).detail,
            isError: true,
          );
        }
      }
    }
  }

  String _postSaveMigrationMessage(
    AppLocalizations l10n,
    ContractMigrationStatusModel? mig, {
    String? nextRoot,
  }) {
    if (mig != null && (mig.isActive || mig.isOutOfSync)) {
      return l10n.syncMovingFilesSnack;
    }
    if (mig != null && mig.hasMissing) {
      final missing = mig.job?.missingCount ?? 0;
      return l10n.contractMissingFoundSnack(missing);
    }
    if (nextRoot != null) {
      return nextRoot.isEmpty
          ? l10n.contractUpdatedDefaultSnack
          : l10n.contractUpdatedDestSnack;
    }
    return l10n.contractUpdatedRulesSnack;
  }

  Future<void> _confirmAndRequestRefresh(
    BuildContext context,
    ContractModel contract,
    String peerName,
    int missingCount,
  ) async {
    final l10n = context.l10n;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(l10n.contractRefreshTitle(peerName)),
        content: Text(l10n.contractRefreshBody(missingCount, peerName)),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(false),
            child: Text(l10n.commonCancel),
          ),
          FilledButton(
            onPressed: () => Navigator.of(ctx).pop(true),
            child: Text(l10n.contractRefreshButton),
          ),
        ],
      ),
    );
    if (confirmed == true && context.mounted) {
      try {
        final status = await controller.requestContractRefresh(contract);
        if (context.mounted) {
          final req = status.request;
          if (req == null) {
            showAppSnack(context, l10n.contractRefreshSent(peerName));
          } else if (req.status == RefreshRequestStatusDto.queuedForPeer) {
            showAppSnack(
              context,
              l10n.contractRefreshQueuedSnack(peerName),
            );
          } else if (req.availableOnSender == 0) {
            showAppSnack(
              context,
              l10n.contractRefreshNoneAvail(peerName),
            );
          } else {
            showAppSnack(
              context,
              l10n.contractRefreshStarting(
                req.availableOnSender,
                req.totalRequested,
                peerName,
              ),
            );
          }
        }
      } catch (e) {
        if (context.mounted) {
          showAppSnack(
            context,
            ErrorTranslator.translate(e, peerName: peerName, l10n: l10n).detail,
            isError: true,
          );
        }
      }
    }
  }

  String? _sendingSourcePath(ContractModel contract) {
    final colId = contract.localSourceCollectionId;
    if (colId == null) return null;
    for (final col in controller.collections) {
      if (col.collectionId == colId) return col.localPath;
    }
    return null;
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: controller,
      builder: (context, _) {
        final l10n = context.l10n;
        final contract = _findContract();
        if (contract == null) {
          return Scaffold(
            appBar: AppBar(title: Text(l10n.contractTitle)),
            body: EmptyStateView(
              icon: Icons.sync_disabled,
              title: l10n.contractNotFound,
              subtitle: l10n.contractNotFoundSub,
            ),
          );
        }

        final isSending = contract.isSourceFor(controller.myDeviceId);

        // Incoming share requests waiting for approval always open the full
        // Review Incoming Share form regardless of which tab opened them.
        if (!isSending && contract.state == 'proposed') {
          return ApproveContractScreen(
            controller: controller,
            contract: contract,
          );
        }

        if (!_initialized) {
          _syncFromContract(contract, force: true);
        }

        final isSyncing = controller.syncingContractKeys.contains(contract.key);
        final activeTransfer =
            controller.activeTransfersByContractKey[contract.key];
        final peerName = isSending
            ? controller.peerNameFor(contract.targetDeviceId)
            : controller.peerNameFor(contract.sourceDeviceId);
        final scheme = Theme.of(context).colorScheme;
        final t = context.orc;

        if (!isSending) {
          final presets = resolveIncomingPresets(controller);
          final effectiveCheckDest = _destinationRoot.trim().isNotEmpty
              ? _destinationRoot.trim()
              : (controller.diagnostics?.effectiveDefaultDestinationRoot ?? '');
          final destOptions = controller.saveDestinationOptions(
            currentDestination: _destinationRoot,
          );
          final trimmedDest = _destinationRoot.trim();
          final hasValidSafDest =
              trimmedDest.toLowerCase().startsWith('content://');
          final mustChooseSharedFolder =
              controller.requireSafTargetsOnly && !hasValidSafDest;
          final rawTargetForCheck = trimmedDest.isNotEmpty
              ? trimmedDest
              : (controller.diagnostics?.archiveDir ?? '');
          final isAppPrivate = isAppPrivateAndroidPath(rawTargetForCheck);
          final displayDest = trimmedDest.isEmpty
              ? (controller.diagnostics?.effectiveDefaultDestinationRoot
                          .isNotEmpty ==
                      true
                  ? l10n.contractDefaultSuffix(
                      formatReadableFolderPath(
                        controller.diagnostics!.effectiveDefaultDestinationRoot,
                      ),
                    )
                  : l10n.settingsDefaultFolder)
              : formatReadableFolderPath(trimmedDest);
          final overlapCheck = contract.oneTime
              ? const FolderOverlapCheckResult.none()
              : controller.checkFolderOverlap(
                  folderPath: effectiveCheckDest,
                  peerDeviceId: contract.sourceDeviceId,
                  isSending: false,
                  excludeContractId: contract.contractId,
                );

          return Scaffold(
            appBar: AppBar(
              title: Text(contract.mappingLabel),
              actions: [
                IconButton(
                  key: const Key('contract_edit_alias_button'),
                  tooltip: l10n.contractEditAliasTitle,
                  icon: const Icon(Icons.edit_outlined),
                  onPressed: () => _editAlias(context, contract),
                ),
              ],
            ),
            bottomNavigationBar: _dirty
                ? SafeArea(
                    child: Container(
                      padding: const EdgeInsets.fromLTRB(16, 10, 16, 12),
                      decoration: BoxDecoration(
                        color: scheme.surface,
                        border:
                            Border(top: BorderSide(color: scheme.outlineVariant)),
                      ),
                      child: Center(
                        heightFactor: 1,
                        child: ConstrainedBox(
                          constraints: const BoxConstraints(maxWidth: 720),
                          child: Row(
                            children: [
                              Expanded(
                                child: OutlinedButton(
                                  onPressed: _saving
                                      ? null
                                      : () =>
                                          _syncFromContract(contract, force: true),
                                  child: Text(l10n.commonDiscard),
                                ),
                              ),
                              const SizedBox(width: 12),
                              Expanded(
                                flex: 2,
                                child: FilledButton.icon(
                                  key: const Key('save_contract_changes_button'),
                                  onPressed: (_saving ||
                                          _previewError != null ||
                                          mustChooseSharedFolder ||
                                          overlapCheck.isBlockingConflict)
                                      ? null
                                      : () => _saveChanges(contract),
                                  icon: _saving
                                      ? const SizedBox(
                                          width: 16,
                                          height: 16,
                                          child: CircularProgressIndicator(
                                              strokeWidth: 2),
                                        )
                                      : const Icon(Icons.check_circle_outline),
                                  label: Text(l10n.contractSaveChanges),
                                ),
                              ),
                            ],
                          ),
                        ),
                      ),
                    ),
                  )
                : null,
            body: Center(
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 720),
                child: ListView(
                  padding: EdgeInsets.fromLTRB(
                    16,
                    12,
                    16,
                    scrollBottomPadding(context),
                  ),
                  children: [
                    // Card 1 — Header, Status, Counts & Lifecycle Actions
                    _buildHeaderCard(
                      context,
                      contract: contract,
                      isSending: false,
                      isSyncing: isSyncing,
                      peerName: peerName,
                      activeTransfer: activeTransfer,
                    ),
                    const SizedBox(height: 10),

                    // Section 1 — Save destination (same rich card as Review Incoming Share)
                    IncomingDestinationSection(
                      destinationRoot: _destinationRoot,
                      destOptions: destOptions,
                      mustChooseSharedFolder: mustChooseSharedFolder,
                      isAppPrivate: isAppPrivate,
                      displayDest: displayDest,
                      overlapCheck: overlapCheck,
                      submitOverlapError: _submitOverlapError,
                      changeButtonKey:
                          const Key('contract_detail_change_dest_button'),
                      onOpenFolder: rawTargetForCheck.isEmpty
                          ? null
                          : () => _openIncomingFolder(
                                context,
                                contract,
                                rawTargetForCheck,
                                displayDest,
                              ),
                      onMoveToSharedFolder: () =>
                          _moveToSharedFolderImmediately(contract),
                      onPickDestinationFolder: () =>
                          _pickDestinationFolder(contract),
                      onSelectDestinationOption: (pickedOpt) {
                        setState(() {
                          _destinationRoot = pickedOpt.path;
                          _destinationCleared = false;
                          _submitOverlapError = null;
                          _dirty = true;
                        });
                      },
                    ),
                    const SizedBox(height: 10),

                    // Section 2 — Organize files with visual suggested layout presets & live preview
                    IncomingOrganizationSection(
                      presets: presets,
                      selectedPresetId: _selectedPresetId,
                      template: _template,
                      preview: _preview,
                      previewError: _previewError,
                      onSelectPreset: (preset) => _applyPreset(contract, preset),
                      onOpenCustomize: () => _openCustomizeEditor(contract),
                    ),
                    const SizedBox(height: 10),

                    // Section 3 — Full Collision Policy Picker (continuous syncs only)
                    if (!contract.oneTime) ...[
                      IncomingCollisionSection(
                        value: _collisionPolicy,
                        onChanged: (next) => setState(() {
                          _collisionPolicy = next;
                          _dirty = true;
                        }),
                      ),
                      const SizedBox(height: 10),

                      // Section 4 — More options (layout preview sharing)
                      IncomingMoreOptionsSection(
                        initiallyExpanded: _showMoreOptions,
                        onExpansionChanged: (v) =>
                            setState(() => _showMoreOptions = v),
                        showMaxFileSizePicker: false,
                        shareLayoutPreview: _shareLayoutPreview,
                        onShareLayoutPreviewChanged: (v) => setState(() {
                          _shareLayoutPreview = v;
                          _dirty = true;
                        }),
                      ),
                    ],

                    if (contract.state != 'rejected' &&
                        !contract.isExpired) ...[
                      const SizedBox(height: 10),
                      DestinationMigrationStatusCard(
                        contract: contract,
                        peerName: peerName,
                        migrationStatus: controller
                            .migrationStatusByContractId[contract.contractId],
                        refreshStatus: controller
                            .refreshStatusByContractId[contract.contractId],
                        onCheckAndReorganize: () async {
                          try {
                            final st =
                                await controller.validateContractDestination(
                              contract,
                              autoMigrate: true,
                            );
                            if (context.mounted) {
                              showAppSnack(
                                context,
                                _postSaveMigrationMessage(context.l10n, st),
                              );
                            }
                          } catch (e) {
                            if (context.mounted) {
                              showAppSnack(
                                context,
                                ErrorTranslator.translate(
                                  e,
                                  l10n: context.l10n,
                                ).detail,
                                isError: true,
                              );
                            }
                          }
                        },
                        onCancelMove: () async {
                          try {
                            await controller.cancelContractMigration(contract);
                            if (context.mounted) {
                              showAppSnack(
                                context,
                                context.l10n.contractMoveCancelled,
                              );
                            }
                          } catch (e) {
                            if (context.mounted) {
                              showAppSnack(
                                context,
                                ErrorTranslator.translate(
                                  e,
                                  l10n: context.l10n,
                                ).detail,
                                isError: true,
                              );
                            }
                          }
                        },
                        onRequestRefresh: (missingCount) =>
                            _confirmAndRequestRefresh(
                          context,
                          contract,
                          peerName,
                          missingCount,
                        ),
                        onAcknowledgeMissing: () async {
                          try {
                            await controller
                                .acknowledgeMissingEntries(contract);
                            if (context.mounted) {
                              showAppSnack(
                                context,
                                context.l10n.syncMissingCleared,
                              );
                            }
                          } catch (e) {
                            if (context.mounted) {
                              showAppSnack(
                                context,
                                ErrorTranslator.translate(
                                  e,
                                  l10n: context.l10n,
                                ).detail,
                                isError: true,
                              );
                            }
                          }
                        },
                      ),
                    ],
                    const SizedBox(height: 10),
                    _buildDangerAndTechnicalSections(context, contract, scheme),
                  ],
                ),
              ),
            ),
          );
        }

        // Outgoing (sending) sync view
        final srcPath = _sendingSourcePath(contract);
        return Scaffold(
          appBar: AppBar(
            title: Text(contract.mappingLabel),
            actions: [
              IconButton(
                key: const Key('contract_edit_alias_button'),
                tooltip: l10n.contractEditAliasTitle,
                icon: const Icon(Icons.edit_outlined),
                onPressed: () => _editAlias(context, contract),
              ),
            ],
          ),
          body: Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 720),
              child: ListView(
                padding: EdgeInsets.fromLTRB(
                  16,
                  12,
                  16,
                  scrollBottomPadding(context),
                ),
                children: [
                  _buildHeaderCard(
                    context,
                    contract: contract,
                    isSending: true,
                    isSyncing: isSyncing,
                    peerName: peerName,
                    activeTransfer: activeTransfer,
                  ),
                  const SizedBox(height: 10),
                  if (srcPath != null && srcPath.trim().isNotEmpty) ...[
                    OrcCard(
                      padding: const EdgeInsets.all(14),
                      child: Row(
                        children: [
                          Expanded(
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                Text(
                                  l10n.contractSourceFolder,
                                  style: Theme.of(context)
                                      .textTheme
                                      .titleSmall
                                      ?.copyWith(fontWeight: FontWeight.w700),
                                ),
                                const SizedBox(height: 4),
                                Text(
                                  formatReadableFolderPath(srcPath),
                                  style: OrcTypography.mono(
                                    fontSize: 12,
                                    color: t.textSecondary,
                                  ),
                                ),
                              ],
                            ),
                          ),
                          IconButton(
                            tooltip: l10n.commonOpenFolderTooltip,
                            icon: const Icon(Icons.folder_open_outlined),
                            onPressed: () async {
                              final outcome = await controller
                                  .openFolderInExplorerDetailed(srcPath);
                              if (!context.mounted ||
                                  outcome == OpenFolderOutcome.opened) {
                                return;
                              }
                              showAppSnack(
                                context,
                                context.l10n.commonCouldNotOpenFolder(
                                  formatReadableFolderPath(srcPath),
                                ),
                                isError: true,
                              );
                            },
                          ),
                        ],
                      ),
                    ),
                    const SizedBox(height: 10),
                  ],
                  OrcCard(
                    padding: const EdgeInsets.all(14),
                    child: Row(
                      children: [
                        Icon(
                          contract.sharedLayoutPreview != null
                              ? Icons.visibility_outlined
                              : Icons.lock_outline,
                          size: 20,
                          color: t.textSecondary,
                        ),
                        const SizedBox(width: 10),
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text(
                                l10n.contractReceiverLayout,
                                style: Theme.of(context)
                                    .textTheme
                                    .titleSmall
                                    ?.copyWith(fontWeight: FontWeight.w700),
                              ),
                              const SizedBox(height: 4),
                              Text(
                                contract.sharedLayoutPreview ??
                                    l10n.contractOrganizedPrivately(peerName),
                                style: contract.sharedLayoutPreview != null
                                    ? OrcTypography.mono(
                                        fontSize: 12,
                                        color: t.textSecondary,
                                      )
                                    : TextStyle(
                                        fontSize: 12.5,
                                        color: t.textSecondary,
                                      ),
                              ),
                            ],
                          ),
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(height: 10),
                  _buildDangerAndTechnicalSections(context, contract, scheme),
                ],
              ),
            ),
          ),
        );
      },
    );
  }

  StatusPill _contractStatusPill(ContractModel contract, AppLocalizations l10n) {
    final label = contract.localizedStateLabel(l10n);
    if (contract.state == 'proposed' && contract.isExpired) {
      return StatusPill(
        label: label,
        color: const Color(0xFF64748B),
        icon: Icons.timer_off_outlined,
      );
    }
    return switch (contract.state) {
      'active' => StatusPill(
          label: label,
          color: const Color(0xFF0F766E),
          icon: Icons.check_circle_outline,
        ),
      'proposed' => StatusPill(
          label: label,
          color: const Color(0xFFD97706),
          icon: Icons.hourglass_top_rounded,
        ),
      'paused' => StatusPill(
          label: label,
          color: const Color(0xFF64748B),
          icon: Icons.pause_circle_outline,
        ),
      'rejected' => StatusPill(
          label: label,
          color: const Color(0xFFDC2626),
          icon: Icons.cancel_outlined,
        ),
      'revoked' => StatusPill(
          label: label,
          color: const Color(0xFFDC2626),
          icon: Icons.stop_circle_outlined,
        ),
      'completed' => StatusPill(
          label: label,
          color: const Color(0xFF0F766E),
          icon: Icons.check_circle_outline,
        ),
      _ => StatusPill(label: label, color: const Color(0xFF64748B)),
    };
  }

  Widget _buildHeaderCard(
    BuildContext context, {
    required ContractModel contract,
    required bool isSending,
    required bool isSyncing,
    required String peerName,
    required ActiveTransferSnapshotDto? activeTransfer,
  }) {
    final l10n = context.l10n;
    final scheme = Theme.of(context).colorScheme;
    final t = context.orc;

    return OrcCard(
      tone: isSending ? OrcCardTone.outgoing : OrcCardTone.incoming,
      padding: const EdgeInsets.all(14),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              CircleAvatar(
                backgroundColor: scheme.primaryContainer,
                child: Icon(
                  isSending ? Icons.upload_rounded : Icons.download_rounded,
                  color: scheme.onPrimaryContainer,
                ),
              ),
              const SizedBox(width: 12),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      isSending
                          ? l10n.contractSendingTo(peerName)
                          : l10n.contractReceivingFrom(peerName),
                      style: Theme.of(context).textTheme.titleMedium?.copyWith(
                            fontWeight: FontWeight.w700,
                          ),
                    ),
                    if (contract.hasCustomAlias)
                      Text(
                        l10n.contractOriginalName(contract.rawMappingLabel),
                        style: Theme.of(context).textTheme.bodySmall?.copyWith(
                              color: scheme.onSurfaceVariant,
                            ),
                      ),
                  ],
                ),
              ),
              _contractStatusPill(contract, l10n),
            ],
          ),
          const SizedBox(height: 10),
          Wrap(
            spacing: 8,
            runSpacing: 6,
            children: [
              Chip(
                avatar: const Icon(Icons.filter_list, size: 15),
                label: Text(
                  contract.includeExtensions.isEmpty
                      ? l10n.commonAllFiles
                      : contract.includeExtensions.join(', '),
                ),
                visualDensity: VisualDensity.compact,
              ),
              Chip(
                avatar: const Icon(Icons.schedule, size: 15),
                label: Text(
                  contract.selectionStartMode == 'from_activation'
                      ? l10n.wizardNewOnly
                      : l10n.approveExistingAndNew,
                ),
                visualDensity: VisualDensity.compact,
              ),
              if (contract.maxFileBytes != null)
                Chip(
                  avatar: const Icon(Icons.data_usage_outlined, size: 15),
                  label: Text(
                    l10n.sizeLimitMax(formatBytes(contract.maxFileBytes!)),
                  ),
                  visualDensity: VisualDensity.compact,
                ),
            ],
          ),
          if (contract.progress != null) ...[
            const SizedBox(height: 10),
            Text(
              l10n.contractProgressSummary(
                l10n.commonFileCount(contract.progress!.committedCount),
                contract.progress!.pendingCount +
                    contract.progress!.inFlightCount,
              ),
              style: TextStyle(
                color: isSending ? t.oliveText : t.amberText,
                fontWeight: FontWeight.w600,
                fontSize: 13,
              ),
            ),
          ],
          if (activeTransfer != null) ...[
            const SizedBox(height: 12),
            LiveBatchProgressView(transfer: activeTransfer),
          ],
          if (contract.state == 'active' ||
              contract.state == 'paused' ||
              (isSending &&
                  contract.state == 'proposed' &&
                  !contract.isExpired)) ...[
            const SizedBox(height: 12),
            Wrap(
              spacing: 10,
              runSpacing: 10,
              children: [
                if (isSending && contract.state == 'active')
                  FilledButton.icon(
                    onPressed: isSyncing
                        ? null
                        : () async {
                            try {
                              final res = await controller.syncNow(contract);
                              if (context.mounted) {
                                final s = context.l10n;
                                showAppSnack(
                                  context,
                                  res.deliveriesCommitted == 0
                                      ? s.contractUpToDate
                                      : s.syncSyncedCount(
                                          res.deliveriesCommitted,
                                        ),
                                );
                              }
                            } catch (e) {
                              if (context.mounted) {
                                showAppSnack(
                                  context,
                                  ErrorTranslator.translate(
                                    e,
                                    peerName: peerName,
                                    l10n: context.l10n,
                                  ).detail,
                                  isError: true,
                                );
                              }
                            }
                          },
                    icon: isSyncing
                        ? const SizedBox(
                            width: 16,
                            height: 16,
                            child: CircularProgressIndicator(strokeWidth: 2),
                          )
                        : const Icon(Icons.sync),
                    label: Text(l10n.commonSyncNow),
                  ),
                if (contract.state == 'active')
                  OutlinedButton.icon(
                    onPressed: () async {
                      try {
                        await controller.pauseContract(contract);
                      } catch (e) {
                        if (context.mounted) {
                          showAppSnack(
                            context,
                            ErrorTranslator.translate(
                              e,
                              l10n: context.l10n,
                            ).detail,
                            isError: true,
                          );
                        }
                      }
                    },
                    icon: const Icon(Icons.pause),
                    label: Text(l10n.commonPause),
                  ),
                if (contract.state == 'paused')
                  FilledButton.tonalIcon(
                    onPressed: () async {
                      try {
                        await controller.resumeContract(contract);
                      } catch (e) {
                        if (context.mounted) {
                          showAppSnack(
                            context,
                            ErrorTranslator.translate(
                              e,
                              l10n: context.l10n,
                            ).detail,
                            isError: true,
                          );
                        }
                      }
                    },
                    icon: const Icon(Icons.play_arrow),
                    label: Text(l10n.commonResume),
                  ),
                if (isSending &&
                    contract.state == 'proposed' &&
                    !contract.isExpired)
                  FilledButton.tonalIcon(
                    key: const Key('resend_invite_button'),
                    onPressed: () async {
                      try {
                        await controller.resendProposal(contract);
                        if (context.mounted) {
                          showAppSnack(
                            context,
                            context.l10n.contractInviteSent(peerName),
                          );
                        }
                      } catch (e) {
                        if (context.mounted) {
                          showAppSnack(
                            context,
                            ErrorTranslator.translate(
                              e,
                              peerName: peerName,
                              l10n: context.l10n,
                            ).detail,
                            isError: true,
                          );
                        }
                      }
                    },
                    icon: const Icon(Icons.send_outlined),
                    label: Text(l10n.contractResendInvite),
                  ),
              ],
            ),
          ],
        ],
      ),
    );
  }

  Widget _buildDangerAndTechnicalSections(
    BuildContext context,
    ContractModel contract,
    ColorScheme scheme,
  ) {
    final l10n = context.l10n;
    return Column(
      children: [
        if (!contract.isDeletable)
          OrcCard(
            padding: EdgeInsets.zero,
            child: ListTile(
              leading: Icon(Icons.stop_circle_outlined, color: scheme.error),
              title: Text(
                l10n.contractStopButton,
                style: TextStyle(
                  color: scheme.error,
                  fontWeight: FontWeight.w600,
                ),
              ),
              subtitle: Text(l10n.contractStopSub),
              onTap: () => _confirmRevoke(context, contract),
            ),
          )
        else
          OrcCard(
            padding: EdgeInsets.zero,
            child: ListTile(
              leading: Icon(Icons.delete_outline, color: scheme.error),
              title: Text(
                l10n.contractDeleteTileTitle,
                style: TextStyle(
                  color: scheme.error,
                  fontWeight: FontWeight.w600,
                ),
              ),
              subtitle: Text(l10n.contractDeleteTileSub),
              onTap: () => _confirmDelete(context, contract),
            ),
          ),
        const SizedBox(height: 8),
        ExpansionTile(
          title: Text(l10n.contractTechDetails),
          children: [
            ListTile(
              dense: true,
              title: Text(l10n.contractSyncId),
              subtitle: SelectableText(
                contract.contractId,
                style: const TextStyle(fontFamily: 'monospace'),
              ),
            ),
            ListTile(
              dense: true,
              title: Text(l10n.contractProtocol),
              subtitle: SelectableText(
                'v${contract.protocolVersion}',
                style: const TextStyle(fontFamily: 'monospace'),
              ),
            ),
          ],
        ),
      ],
    );
  }
}
