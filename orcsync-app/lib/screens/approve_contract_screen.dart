import 'dart:io';

import 'package:material_ui/material_ui.dart';

import '../l10n/l10n.dart';
import '../models/orcsync_models.dart';
import '../services/platform_io_service.dart';
import '../state/app_controller.dart';
import '../utils/folder_display_utils.dart';
import '../widgets/common_widgets.dart';
import '../widgets/incoming_sync_form_sections.dart';
import '../widgets/tactile/tactile_widgets.dart';
import 'preset_editor_screen.dart';

/// Clean 2-card receiver approval screen combining Mockup A (visual preset icon cards),
/// Mockup B (user-owned presets & opt-in preview toggle), and Mockup C (dedicated editor).
class ApproveContractScreen extends StatefulWidget {
  final AppController controller;
  final ContractModel contract;

  const ApproveContractScreen({
    super.key,
    required this.controller,
    required this.contract,
  });

  @override
  State<ApproveContractScreen> createState() => _ApproveContractScreenState();
}

class _ApproveContractScreenState extends State<ApproveContractScreen> {
  String _destinationRoot = '';
  bool _userEditedDestination = false;
  bool _alsoSetAsDefault = true;
  String? _selectedPresetId;
  String _template = '{rel_dir}/{filename}';
  String _timezone = 'UTC';
  String _fallbackTemplate = 'UNSORTED/{rel_dir}/{filename}';
  int? _maxAcceptedBytes; // Defaults to sender's maxFileBytes
  bool _userEditedMaxAcceptedBytes = false;
  Map<String, String> _categoryOverrides = const {};
  bool _shareLayoutPreview = false; // OFF by default (ADR-0001 D4)
  CollisionPolicyDto _collisionPolicy = CollisionPolicyDto.replace;
  bool _showMoreOptions = false;
  bool _submitting = false;
  String? _submitOverlapError;

  RoutingPreviewResult? _preview;
  String? _previewError;

  List<OrganizationPresetRecordDto> get _presets =>
      resolveIncomingPresets(widget.controller);

  bool get _needsSharedFolderOnboarding {
    final diag = widget.controller.diagnostics;
    if (diag == null) return widget.controller.requireSafTargetsOnly;
    if (widget.controller.requireSafTargetsOnly) {
      return !diag.defaultDestinationIsConfigured ||
          diag.defaultDestinationIsAppPrivate ||
          !diag.effectiveDefaultDestinationRoot.toLowerCase().startsWith('content://');
    }
    return !diag.defaultDestinationIsConfigured || diag.defaultDestinationIsAppPrivate;
  }

  String _sanitizedSyncFolderName() {
    return widget.contract.mappingLabel
        .replaceAll(RegExp(r'[/\\<>:"|?*]'), '_')
        .trim();
  }

  String _suggestedDefaultSubfolder() {
    final diag = widget.controller.diagnostics;
    if (diag == null) return '';
    final base = diag.effectiveDefaultDestinationRoot.trim();
    if (base.isEmpty) return '';
    if (widget.controller.requireSafTargetsOnly &&
        !base.toLowerCase().startsWith('content://')) {
      return '';
    }
    if (base.toLowerCase().startsWith('content://') || widget.contract.oneTime) {
      return base;
    }
    final cleanName = _sanitizedSyncFolderName();
    if (cleanName.isEmpty) return base;
    return joinLocalFolder(base, cleanName);
  }

  @override
  void initState() {
    super.initState();
    _destinationRoot = _suggestedDefaultSubfolder();
    _maxAcceptedBytes = widget.contract.maxFileBytes;
    final presets = _presets;
    final initial = presets.firstWhere(
      (p) => p.presetId == 'preset_keep_folders',
      orElse: () => presets.first,
    );
    _applyPresetFields(initial);
    _refreshPreview();
  }

  void _applyPresetFields(OrganizationPresetRecordDto preset) {
    _selectedPresetId = preset.presetId;
    _template = preset.template;
    _timezone = preset.calendarTimezone;
    _fallbackTemplate = preset.fallbackTemplate;
    if (!_userEditedMaxAcceptedBytes) {
      _maxAcceptedBytes =
          preset.maxAcceptedFileBytes ?? widget.contract.maxFileBytes;
    }
    _categoryOverrides = Map.of(preset.categoryOverrides);
    if (!_userEditedDestination) {
      final presetDest = preset.defaultDestinationRoot?.trim() ?? '';
      final presetDestAllowed = presetDest.isNotEmpty &&
          (!widget.controller.requireSafTargetsOnly ||
              presetDest.toLowerCase().startsWith('content://'));
      if (presetDestAllowed) {
        _destinationRoot = presetDest;
      } else if (_destinationRoot.isEmpty) {
        _destinationRoot = _suggestedDefaultSubfolder();
      }
    }
  }

  void _applyPreset(OrganizationPresetRecordDto preset, {bool triggerPreview = true}) {
    setState(() => _applyPresetFields(preset));
    if (triggerPreview) _refreshPreview();
  }

  Future<void> _pickDestinationFolder() async {
    PickedFolderResult? picked;
    var pickerUnavailable = false;
    try {
      picked = await widget.controller.platformIo.pickFolder(writable: true);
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
        _userEditedDestination = true;
      });
      return;
    }
    if (pickerUnavailable && !Platform.isAndroid && mounted) {
      final l10n = context.l10n;
      final ctrl = TextEditingController(text: _destinationRoot);
      final entered = await showDialog<String>(
        context: context,
        builder: (ctx) => AlertDialog(
          title: Text(l10n.approveDestPathTitle),
          content: TextField(
            controller: ctrl,
            autofocus: true,
            decoration: InputDecoration(
              labelText: l10n.approveDestPathLabel,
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
          _userEditedDestination = entered.isNotEmpty;
        });
      }
    }
  }

  Future<void> _openCustomizeEditor() async {
    final sourceName = widget.controller.peerNameFor(widget.contract.sourceDeviceId);
    final result = await Navigator.of(context).push<PresetEditorResult>(
      MaterialPageRoute<PresetEditorResult>(
        builder: (_) => PresetEditorScreen(
          controller: widget.controller,
          mode: PresetEditorMode.customizeApproval,
          initialDestinationRoot: _destinationRoot,
          initialTemplate: _template,
          initialTimezone: _timezone,
          initialFallbackTemplate: _fallbackTemplate,
          initialMaxAcceptedBytes: _maxAcceptedBytes,
          samplePeerName: sourceName,
          samplePeerId: widget.contract.sourceDeviceId,
          sampleSyncName: widget.contract.mappingLabel,
          sampleSyncId: widget.contract.contractId,
        ),
      ),
    );
    if (result != null && mounted) {
      setState(() {
        if (result.destinationCleared) {
          _destinationRoot = '';
          _userEditedDestination = false;
        } else if (result.destinationRoot != null) {
          final nextDest = result.destinationRoot!.trim();
          if (nextDest != _destinationRoot.trim()) {
            _destinationRoot = nextDest;
            _userEditedDestination = nextDest.isNotEmpty;
          }
        }
        _template = result.template;
        _timezone = result.calendarTimezone;
        _fallbackTemplate = result.fallbackTemplate;
        if (result.maxAcceptedFileBytes != _maxAcceptedBytes) {
          _userEditedMaxAcceptedBytes = true;
        }
        _maxAcceptedBytes = result.maxAcceptedFileBytes;
        _selectedPresetId = result.savedPreset?.presetId;
      });
      _refreshPreview();
      if (result.savedPreset != null) {
        showAppSnack(
          context,
          context.l10n.approveSavedPreset(result.savedPreset!.name),
        );
      }
    }
  }

  Future<void> _refreshPreview() async {
    final sourceName = widget.controller.peerNameFor(widget.contract.sourceDeviceId);
    try {
      final result = await widget.controller.previewRouting(
        template: _template,
        calendarTimezone: _timezone,
        fallbackTemplate: _fallbackTemplate,
        peerName: sourceName,
        peerId: widget.contract.sourceDeviceId,
        syncName: widget.contract.mappingLabel,
        syncId: widget.contract.contractId,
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

  Future<void> _approve() async {
    final l10n = context.l10n;
    var chosenDest = _destinationRoot.trim();
    if (widget.controller.requireSafTargetsOnly &&
        !chosenDest.toLowerCase().startsWith('content://')) {
      showAppSnack(
        context,
        l10n.approveChooseFolderFirst,
        isError: true,
      );
      return;
    }
    setState(() => _submitting = true);
    final messenger = ScaffoldMessenger.of(context);
    final errorBg = Theme.of(context).colorScheme.error;
    try {
      final wasOnboarding = _needsSharedFolderOnboarding;
      final defaultBase =
          widget.controller.diagnostics?.effectiveDefaultDestinationRoot.trim() ?? '';

      // If saving under the configured Android SAF default root (unmodified) for a continuous sync,
      // create/use a clean per-sync subfolder (`<Default SAF Folder>/<SyncName>`).
      if (!widget.contract.oneTime &&
          chosenDest.toLowerCase().startsWith('content://') &&
          !_userEditedDestination &&
          defaultBase.isNotEmpty &&
          normalizeLocationKey(chosenDest) == normalizeLocationKey(defaultBase)) {
        final cleanName = _sanitizedSyncFolderName();
        if (cleanName.isNotEmpty) {
          try {
            chosenDest = await widget.controller.resolveSafSubfolder(chosenDest, cleanName);
          } catch (_) {
            // Fall back to chosen SAF root directly if subfolder creation is unsupported
          }
        }
      }

      await widget.controller.approveIncomingSync(
        contract: widget.contract,
        archiveRoot: chosenDest.isEmpty ? null : chosenDest,
        routingTemplate: _template,
        calendarTimezone: _timezone,
        fallbackTemplate: _fallbackTemplate,
        maxAcceptedFileBytes: _maxAcceptedBytes,
        presetId: _selectedPresetId,
        shareLayoutPreviewWithSender:
            widget.contract.oneTime ? false : _shareLayoutPreview,
        categoryOverrides: _categoryOverrides,
        collisionPolicy: _collisionPolicy,
      );

      // Persist default folder only after the contract approval itself succeeded;
      // if saving the default fails, still exit because the sync was accepted.
      String? defaultWarning;
      if (wasOnboarding && _alsoSetAsDefault && chosenDest.isNotEmpty) {
        try {
          await widget.controller.setDefaultDestinationRoot(chosenDest);
        } catch (e) {
          defaultWarning = ErrorTranslator.translate(e, l10n: l10n).detail;
        }
      }

      if (mounted) {
        Navigator.of(context).pop(true);
        messenger
          ..hideCurrentSnackBar()
          ..showSnackBar(
            SnackBar(
              content: Text(
                defaultWarning == null
                    ? l10n.approveAccepted(widget.contract.mappingLabel)
                    : l10n.approveAcceptedDefaultWarn(
                        widget.contract.mappingLabel,
                        defaultWarning,
                      ),
              ),
              behavior: SnackBarBehavior.floating,
              backgroundColor: defaultWarning != null ? errorBg : null,
            ),
          );
      }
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
      if (mounted) setState(() => _submitting = false);
    }
  }

  Future<void> _decline() async {
    final l10n = context.l10n;
    setState(() => _submitting = true);
    try {
      await widget.controller.declineIncomingSync(widget.contract);
      if (mounted) {
        Navigator.of(context).pop(false);
        showAppSnack(context, l10n.approveDeclined);
      }
    } catch (e) {
      if (mounted) {
        showAppSnack(
          context,
          ErrorTranslator.translate(e, l10n: l10n).detail,
          isError: true,
        );
      }
    } finally {
      if (mounted) setState(() => _submitting = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: widget.controller,
      builder: (context, _) {
        final l10n = context.l10n;
        final scheme = Theme.of(context).colorScheme;
        final c = widget.contract;
        final sourceName = widget.controller.peerNameFor(c.sourceDeviceId);
        final presets = resolveIncomingPresets(widget.controller);
        final destOptions = widget.controller.saveDestinationOptions(
          currentDestination: _destinationRoot,
          suggestedDefault: _suggestedDefaultSubfolder(),
        );
        final needsOnboarding = _needsSharedFolderOnboarding;
        final trimmedDest = _destinationRoot.trim();
        final hasValidSafDest = trimmedDest.toLowerCase().startsWith('content://');
        final mustChooseSharedFolder = widget.controller.requireSafTargetsOnly
            ? !hasValidSafDest
            : (needsOnboarding && trimmedDest.isEmpty);
        final effectiveCheckDest = trimmedDest.isNotEmpty
            ? trimmedDest
            : (widget.controller.diagnostics?.effectiveDefaultDestinationRoot ?? '');
        final overlapCheck = c.oneTime
            ? const FolderOverlapCheckResult.none()
            : widget.controller.checkFolderOverlap(
                folderPath: effectiveCheckDest,
                peerDeviceId: c.sourceDeviceId,
                isSending: false,
                excludeContractId: c.contractId,
              );
        final displayDest = trimmedDest.isEmpty
            ? (mustChooseSharedFolder
                ? l10n.approveNoFolderSelected
                : (widget.controller.diagnostics?.effectiveDefaultDestinationRoot.isNotEmpty == true
                    ? formatReadableFolderPath(
                        widget.controller.diagnostics!.effectiveDefaultDestinationRoot,
                      )
                    : l10n.settingsDefaultFolder))
            : formatReadableFolderPath(trimmedDest);

        return Scaffold(
      appBar: AppBar(
        title: Text(
          c.oneTime ? l10n.approveTitleOneTime : l10n.approveTitleContinuous,
        ),
      ),
      bottomNavigationBar: SafeArea(
        child: Container(
          padding: const EdgeInsets.fromLTRB(16, 10, 16, 12),
          decoration: BoxDecoration(
            color: scheme.surface,
            border: Border(top: BorderSide(color: scheme.outlineVariant)),
          ),
          child: Center(
            heightFactor: 1,
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 720),
              child: Row(
                children: [
                  Expanded(
                    child: OutlinedButton(
                      onPressed: _submitting ? null : _decline,
                      child: Text(l10n.commonDecline),
                    ),
                  ),
                  const SizedBox(width: 12),
                  Expanded(
                    flex: 2,
                    child: FilledButton.icon(
                      key: const Key('approve_contract_button'),
                      onPressed: (_submitting ||
                              _previewError != null ||
                              mustChooseSharedFolder ||
                              overlapCheck.isBlockingConflict)
                          ? null
                          : _approve,
                      icon: _submitting
                          ? const SizedBox(
                              width: 16,
                              height: 16,
                              child: CircularProgressIndicator(strokeWidth: 2),
                            )
                          : const Icon(Icons.check_circle_outline),
                      label: Text(
                        c.oneTime
                            ? l10n.approveAcceptReceive
                            : l10n.approveAcceptStart,
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
      body: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 720),
          child: ListView(
            padding: const EdgeInsets.fromLTRB(16, 12, 16, 48),
            children: [
              // Card 1 — Incoming Share Summary
              OrcCard(
                tone: OrcCardTone.incoming,
                padding: const EdgeInsets.all(14),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(
                      children: [
                        CircleAvatar(
                          backgroundColor: scheme.primaryContainer,
                          child: Icon(
                            Icons.download_rounded,
                            color: scheme.onPrimaryContainer,
                          ),
                        ),
                        const SizedBox(width: 12),
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Row(
                                children: [
                                  Flexible(
                                    child: Text(
                                      c.mappingLabel,
                                      style: Theme.of(context).textTheme.titleMedium?.copyWith(
                                            fontWeight: FontWeight.w700,
                                          ),
                                    ),
                                  ),
                                  if (c.oneTime) ...[
                                    const SizedBox(width: 8),
                                    OrcPill(
                                      key: const Key('approve_one_time_pill'),
                                      label: l10n.commonOneTime,
                                      tone: OrcPillTone.amber,
                                    ),
                                  ],
                                ],
                              ),
                              Text(
                                c.oneTime
                                    ? l10n.approveSentOnceBy(sourceName)
                                    : l10n.approveSharedBy(sourceName),
                                style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                      color: scheme.onSurfaceVariant,
                                    ),
                              ),
                            ],
                          ),
                        ),
                      ],
                    ),
                    const SizedBox(height: 10),
                    Wrap(
                      spacing: 8,
                      runSpacing: 6,
                      children: [
                        if (c.oneTime) ...[
                          if (c.oneTimeFileCount != null)
                            Chip(
                              avatar: const Icon(Icons.insert_drive_file_outlined, size: 15),
                              label: Text(
                                c.oneTimeTotalBytes != null
                                    ? '${l10n.commonFileCount(c.oneTimeFileCount!)} • ${formatBytes(c.oneTimeTotalBytes!)}'
                                    : l10n.commonFileCount(c.oneTimeFileCount!),
                              ),
                              visualDensity: VisualDensity.compact,
                            ),
                          Chip(
                            avatar: const Icon(Icons.check_circle_outline, size: 15),
                            label: Text(l10n.approveAutoCompletes),
                            visualDensity: VisualDensity.compact,
                          ),
                        ] else ...[
                        Chip(
                          avatar: const Icon(Icons.filter_list, size: 15),
                          label: Text(
                            c.includeExtensions.isEmpty
                                ? l10n.commonAllFiles
                                : c.includeExtensions.join(', '),
                          ),
                          visualDensity: VisualDensity.compact,
                        ),
                        Chip(
                          avatar: const Icon(Icons.schedule, size: 15),
                          label: Text(
                            c.selectionStartMode == 'from_activation'
                                ? l10n.wizardNewOnly
                                : l10n.approveExistingAndNew,
                          ),
                          visualDensity: VisualDensity.compact,
                        ),
                        ],
                        if (c.maxFileBytes != null)
                          Chip(
                            avatar: const Icon(Icons.data_usage_outlined, size: 15),
                            label: Text(l10n.sizeLimitMax(formatBytes(c.maxFileBytes!))),
                            visualDensity: VisualDensity.compact,
                          ),
                      ],
                    ),
                  ],
                ),
              ),
              const SizedBox(height: 10),

              // Section 1 — Save destination folder
              IncomingDestinationSection(
                destinationRoot: _destinationRoot,
                destOptions: destOptions,
                mustChooseSharedFolder: mustChooseSharedFolder,
                needsOnboarding: needsOnboarding,
                alsoSetAsDefault: _alsoSetAsDefault,
                onAlsoSetAsDefaultChanged: (v) =>
                    setState(() => _alsoSetAsDefault = v),
                displayDest: displayDest,
                overlapCheck: overlapCheck,
                submitOverlapError: _submitOverlapError,
                onPickDestinationFolder: _pickDestinationFolder,
                onSelectDestinationOption: (pickedOpt) {
                  setState(() {
                    _destinationRoot = pickedOpt.path;
                    _userEditedDestination = true;
                  });
                },
              ),
              const SizedBox(height: 10),

              // Section 2 — Organization structure choice
              IncomingOrganizationSection(
                presets: presets,
                selectedPresetId: _selectedPresetId,
                template: _template,
                preview: _preview,
                previewError: _previewError,
                onSelectPreset: _applyPreset,
                onOpenCustomize: _openCustomizeEditor,
              ),
              const SizedBox(height: 10),

              // Section 3 — Same-name file collision policy picker (continuous syncs only)
              if (!c.oneTime) ...[
                IncomingCollisionSection(
                  value: _collisionPolicy,
                  onChanged: (next) => setState(() => _collisionPolicy = next),
                ),
                const SizedBox(height: 10),
              ],

              // Section 4 — Collapsed More options
              IncomingMoreOptionsSection(
                initiallyExpanded: _showMoreOptions,
                onExpansionChanged: (v) =>
                    setState(() => _showMoreOptions = v),
                showMaxFileSizePicker: true,
                maxAcceptedBytes: _maxAcceptedBytes,
                onMaxAcceptedBytesChanged: (v) => setState(() {
                  _maxAcceptedBytes = v;
                  _userEditedMaxAcceptedBytes = true;
                }),
                showShareLayoutPreview: !c.oneTime,
                shareLayoutPreview: c.oneTime ? false : _shareLayoutPreview,
                onShareLayoutPreviewChanged: c.oneTime
                    ? null
                    : (v) => setState(() => _shareLayoutPreview = v),
              ),
            ],
          ),
        ),
      ),
        );
      },
    );
  }
}
