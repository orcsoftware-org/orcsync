import 'dart:io';

import 'package:material_ui/material_ui.dart';

import '../models/orcsync_models.dart';
import '../services/platform_io_service.dart';
import '../state/app_controller.dart';
import '../theme/orcsync_theme.dart';
import '../utils/folder_display_utils.dart';
import '../widgets/collision_policy_picker.dart';
import '../widgets/common_widgets.dart';
import '../widgets/cycle_overlap_banner.dart';
import '../widgets/preset_widgets.dart';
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

  static const List<OrganizationPresetModel> _fallbackStarterPresets = [
    OrganizationPresetModel(
      presetId: 'preset_keep_folders',
      name: 'Keep Folders',
      subtitle: 'Original folders',
      iconKey: 'folder_copy',
      template: '{rel_dir}/{filename}',
      fallbackTemplate: 'UNSORTED/{rel_dir}/{filename}',
    ),
    OrganizationPresetModel(
      presetId: 'preset_by_date',
      name: 'By Date',
      subtitle: 'Year / Month',
      iconKey: 'calendar_month',
      template: '{yyyy}/{yyyy}-{mm}/{filename}',
      fallbackTemplate: 'UNSORTED/{filename}',
    ),
    OrganizationPresetModel(
      presetId: 'preset_type_date',
      name: 'Type & Date',
      subtitle: 'PHOTO / 2026-11',
      iconKey: 'perm_media',
      template: '{category}/{yyyy}-{mm}/{filename}',
      fallbackTemplate: '{category}/UNSORTED/{filename}',
    ),
    OrganizationPresetModel(
      presetId: 'preset_sender_date',
      name: 'By Sender & Date',
      subtitle: 'Device / Month',
      iconKey: 'group',
      template: '{peer_name}/{yyyy}-{mm}/{filename}',
      fallbackTemplate: '{peer_name}/UNSORTED/{filename}',
    ),
  ];

  List<OrganizationPresetModel> get _presets {
    final live = widget.controller.organizationPresets;
    return live.isNotEmpty ? live : _fallbackStarterPresets;
  }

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
    if (base.toLowerCase().startsWith('content://')) {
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

  void _applyPresetFields(OrganizationPresetModel preset) {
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

  void _applyPreset(OrganizationPresetModel preset, {bool triggerPreview = true}) {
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
      final ctrl = TextEditingController(text: _destinationRoot);
      final entered = await showDialog<String>(
        context: context,
        builder: (ctx) => AlertDialog(
          title: const Text('Destination Folder Path'),
          content: TextField(
            controller: ctrl,
            autofocus: true,
            decoration: InputDecoration(
              labelText: 'Destination folder path',
              hintText: Platform.isWindows
                  ? r'C:\Users\you\ORCSync\Camera'
                  : '/home/user/ORCSync/Camera',
              border: const OutlineInputBorder(),
            ),
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.of(ctx).pop(),
              child: const Text('Cancel'),
            ),
            FilledButton(
              onPressed: () => Navigator.of(ctx).pop(ctrl.text.trim()),
              child: const Text('Use Folder'),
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
        showAppSnack(context, 'Saved preset "${result.savedPreset!.name}"');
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
    var chosenDest = _destinationRoot.trim();
    if (widget.controller.requireSafTargetsOnly &&
        !chosenDest.toLowerCase().startsWith('content://')) {
      showAppSnack(
        context,
        'Please choose a shared folder on this device before accepting.',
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

      // If saving under the configured Android SAF default root (unmodified), create/use a clean
      // per-sync subfolder (`<Default SAF Folder>/<SyncName>`) so different syncs stay organized.
      if (chosenDest.toLowerCase().startsWith('content://') &&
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
        shareLayoutPreviewWithSender: _shareLayoutPreview,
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
          defaultWarning = ErrorTranslator.translate(e).detail;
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
                    ? 'Accepted "${widget.contract.mappingLabel}".'
                    : 'Accepted "${widget.contract.mappingLabel}", but could not save default folder ($defaultWarning)',
              ),
              behavior: SnackBarBehavior.floating,
              backgroundColor: defaultWarning != null ? errorBg : null,
            ),
          );
      }
    } catch (e) {
      if (mounted) {
        final detail = ErrorTranslator.translate(e).detail;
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
    setState(() => _submitting = true);
    try {
      await widget.controller.declineIncomingSync(widget.contract);
      if (mounted) {
        Navigator.of(context).pop(false);
        showAppSnack(context, 'Declined sync request');
      }
    } catch (e) {
      if (mounted) {
        showAppSnack(context, ErrorTranslator.translate(e).detail, isError: true);
      }
    } finally {
      if (mounted) setState(() => _submitting = false);
    }
  }

  static const String _otherFolderSentinel = '__orcsync_other_folder__';

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: widget.controller,
      builder: (context, _) {
        final scheme = Theme.of(context).colorScheme;
        final c = widget.contract;
        final sourceName = widget.controller.peerNameFor(c.sourceDeviceId);
        final presets = _presets;
        final destOptions = widget.controller.saveDestinationOptions(
          currentDestination: _destinationRoot,
          suggestedDefault: _suggestedDefaultSubfolder(),
        );
        final selectedDestKey = normalizeLocationKey(_destinationRoot);
        final hasSelectedOption = selectedDestKey.isNotEmpty &&
            destOptions.any((o) => o.canonicalKey == selectedDestKey);
        final needsOnboarding = _needsSharedFolderOnboarding;
        final trimmedDest = _destinationRoot.trim();
        final hasValidSafDest = trimmedDest.toLowerCase().startsWith('content://');
        final mustChooseSharedFolder = widget.controller.requireSafTargetsOnly
            ? !hasValidSafDest
            : (needsOnboarding && trimmedDest.isEmpty);
        final effectiveCheckDest = trimmedDest.isNotEmpty
            ? trimmedDest
            : (widget.controller.diagnostics?.effectiveDefaultDestinationRoot ?? '');
        final overlapCheck = widget.controller.checkFolderOverlap(
          folderPath: effectiveCheckDest,
          peerDeviceId: c.sourceDeviceId,
          isSending: false,
          excludeContractId: c.contractId,
        );
        final displayDest = trimmedDest.isEmpty
            ? (mustChooseSharedFolder
                ? 'No shared folder selected yet'
                : (widget.controller.diagnostics?.effectiveDefaultDestinationRoot.isNotEmpty == true
                    ? formatReadableFolderPath(
                        widget.controller.diagnostics!.effectiveDefaultDestinationRoot,
                      )
                    : 'Default Received Folder'))
            : formatReadableFolderPath(trimmedDest);

        return Scaffold(
      appBar: AppBar(title: const Text('Review Incoming Share')),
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
                      child: const Text('Decline'),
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
                      label: const Text('Accept & Start'),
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
                              Text(
                                c.mappingLabel,
                                style: Theme.of(context).textTheme.titleMedium?.copyWith(
                                      fontWeight: FontWeight.w700,
                                    ),
                              ),
                              Text(
                                'Shared by $sourceName',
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
                        Chip(
                          avatar: const Icon(Icons.filter_list, size: 15),
                          label: Text(
                            c.includeExtensions.isEmpty
                                ? 'All files'
                                : c.includeExtensions.join(', '),
                          ),
                          visualDensity: VisualDensity.compact,
                        ),
                        Chip(
                          avatar: const Icon(Icons.schedule, size: 15),
                          label: Text(
                            c.selectionStartMode == 'from_activation'
                                ? 'New files only'
                                : 'Existing & new files',
                          ),
                          visualDensity: VisualDensity.compact,
                        ),
                        if (c.maxFileBytes != null)
                          Chip(
                            avatar: const Icon(Icons.data_usage_outlined, size: 15),
                            label: Text('Max ${formatBytes(c.maxFileBytes!)}'),
                            visualDensity: VisualDensity.compact,
                          ),
                      ],
                    ),
                  ],
                ),
              ),
              const SizedBox(height: 10),

              // Section 1 — Save destination folder
              OrcCard(
                key: const Key('approve_destination_section'),
                padding: const EdgeInsets.all(14),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(
                      children: [
                        Expanded(
                          child: Text(
                            'Save destination',
                            style: Theme.of(context).textTheme.titleSmall?.copyWith(
                                  fontWeight: FontWeight.w700,
                                ),
                          ),
                        ),
                        FilledButton.tonal(
                          key: const Key('change_destination_button'),
                          onPressed: _pickDestinationFolder,
                          child: Text(mustChooseSharedFolder ? 'Choose Folder' : 'Change'),
                        ),
                      ],
                    ),
                    if (mustChooseSharedFolder) ...[
                      const SizedBox(height: 8),
                      Container(
                        key: const Key('android_choose_shared_folder_banner'),
                        width: double.infinity,
                        padding: const EdgeInsets.all(10),
                        decoration: BoxDecoration(
                          color: scheme.primaryContainer.withValues(alpha: 0.45),
                          borderRadius: BorderRadius.circular(10),
                        ),
                        child: Row(
                          children: [
                            Icon(Icons.folder_special_outlined,
                                size: 18, color: scheme.primary),
                            const SizedBox(width: 8),
                            Expanded(
                              child: Text(
                                'Choose where to save received files on this device (such as Download/ORCSync). Files are saved directly in your chosen folder, never hidden in app storage.',
                                style: Theme.of(context).textTheme.bodySmall,
                              ),
                            ),
                          ],
                        ),
                      ),
                    ],
                    if (needsOnboarding && _destinationRoot.trim().isNotEmpty) ...[
                      const SizedBox(height: 4),
                      CheckboxListTile(
                        key: const Key('set_as_default_folder_checkbox'),
                        contentPadding: EdgeInsets.zero,
                        dense: true,
                        controlAffinity: ListTileControlAffinity.leading,
                        title: const Text('Set as default folder for future syncs'),
                        value: _alsoSetAsDefault,
                        onChanged: (v) => setState(() => _alsoSetAsDefault = v ?? true),
                      ),
                    ],
                    const SizedBox(height: 8),
                    if (destOptions.isNotEmpty) ...[
                      InputDecorator(
                        decoration: const InputDecoration(
                          border: OutlineInputBorder(),
                          isDense: true,
                          contentPadding: EdgeInsets.symmetric(horizontal: 12, vertical: 4),
                        ),
                        child: DropdownButtonHideUnderline(
                          child: DropdownButton<String>(
                            key: const Key('save_destination_dropdown'),
                            isExpanded: true,
                            hint: const Text('Select a shared folder…'),
                            value: hasSelectedOption
                                ? selectedDestKey
                                : (mustChooseSharedFolder
                                    ? null
                                    : destOptions.first.canonicalKey),
                            items: [
                              for (final opt in destOptions)
                                DropdownMenuItem<String>(
                                  value: opt.canonicalKey,
                                  child: Text(
                                    opt.displayName,
                                    maxLines: 1,
                                    overflow: TextOverflow.ellipsis,
                                  ),
                                ),
                              const DropdownMenuItem<String>(
                                value: _otherFolderSentinel,
                                child: Text('Other folder…'),
                              ),
                            ],
                            onChanged: (val) {
                              if (val == null) return;
                              if (val == _otherFolderSentinel) {
                                _pickDestinationFolder();
                                return;
                              }
                              final pickedOpt = destOptions.firstWhere(
                                (o) => o.canonicalKey == val,
                                orElse: () => destOptions.first,
                              );
                              setState(() {
                                _destinationRoot = pickedOpt.path;
                                _userEditedDestination = true;
                              });
                            },
                          ),
                        ),
                      ),
                      const SizedBox(height: 6),
                    ],
                    Text(
                      displayDest,
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                      style: Theme.of(context).textTheme.bodySmall?.copyWith(
                            fontFamily: 'monospace',
                            color: scheme.onSurfaceVariant,
                          ),
                    ),
                    CycleOverlapBanner(
                      result: overlapCheck,
                      isSending: false,
                      serverErrorMessage: _submitOverlapError,
                    ),
                  ],
                ),
              ),
              const SizedBox(height: 10),

              // Section 2 — Organization structure choice
              OrcCard(
                key: const Key('approve_structure_section'),
                padding: const EdgeInsets.all(14),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(
                      children: [
                        Text(
                          'Organize files',
                          style: Theme.of(context).textTheme.titleSmall?.copyWith(
                                fontWeight: FontWeight.w700,
                              ),
                        ),
                        if (_selectedPresetId == null) ...[
                          const SizedBox(width: 8),
                          Chip(
                            key: const Key('custom_layout_badge'),
                            avatar: Icon(Icons.tune, size: 14, color: scheme.primary),
                            label: const Text('Custom layout'),
                            visualDensity: VisualDensity.compact,
                            padding: EdgeInsets.zero,
                            backgroundColor: scheme.primaryContainer.withValues(alpha: 0.55),
                            labelStyle: Theme.of(context).textTheme.labelSmall?.copyWith(
                                  color: scheme.primary,
                                  fontWeight: FontWeight.w700,
                                ),
                          ),
                        ],
                        const Spacer(),
                        TextButton.icon(
                          key: const Key('customize_organization_button'),
                          onPressed: _openCustomizeEditor,
                          icon: const Icon(Icons.tune, size: 17),
                          label: const Text('Customize…'),
                        ),
                      ],
                    ),
                    if (_selectedPresetId == null) ...[
                      const SizedBox(height: 6),
                      Container(
                        key: const Key('custom_layout_summary'),
                        width: double.infinity,
                        padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
                        decoration: BoxDecoration(
                          color: scheme.secondaryContainer.withValues(alpha: 0.45),
                          borderRadius: BorderRadius.circular(10),
                          border: Border.all(color: scheme.primary.withValues(alpha: 0.35)),
                        ),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text(
                              _template,
                              style: const TextStyle(
                                fontFamily: 'monospace',
                                fontSize: 12,
                                fontWeight: FontWeight.w600,
                              ),
                            ),
                            const SizedBox(height: 2),
                            Text(
                              'Custom rules active — tapping a preset below switches from Custom.',
                              style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                    color: scheme.onSurfaceVariant,
                                    fontSize: 11,
                                  ),
                            ),
                          ],
                        ),
                      ),
                    ],
                    const SizedBox(height: 8),
                    Wrap(
                      spacing: 10,
                      runSpacing: 10,
                      children: [
                        for (final preset in presets)
                          PresetIconCard(
                            preset: preset,
                            selected: _selectedPresetId == preset.presetId,
                            onTap: () => _applyPreset(preset),
                          ),
                      ],
                    ),
                    const SizedBox(height: 12),

                    // Live single-line example preview (distinct recessed surface)
                    Container(
                      key: const Key('approve_example_preview'),
                      width: double.infinity,
                      padding: const EdgeInsets.all(12),
                      decoration: BoxDecoration(
                        color: _previewError != null
                            ? scheme.errorContainer.withValues(alpha: 0.45)
                            : context.orc.wellBg,
                        borderRadius: BorderRadius.circular(10),
                        border: Border.all(
                          color: _previewError != null
                              ? scheme.error.withValues(alpha: 0.5)
                              : context.orc.borderSubtle,
                        ),
                      ),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            _previewError != null ? 'Template issue' : 'Example saved file',
                            style: Theme.of(context).textTheme.labelSmall?.copyWith(
                                  fontWeight: FontWeight.w700,
                                  color: _previewError != null
                                      ? scheme.error
                                      : context.orc.amberText,
                                ),
                          ),
                          const SizedBox(height: 4),
                          Text(
                            _previewError ??
                                'IMG_1234.jpg  →  ${_preview?.routedPath ?? "…"}',
                            style: TextStyle(
                              fontFamily: _previewError == null ? 'monospace' : null,
                              fontSize: 12.5,
                              fontWeight: FontWeight.w500,
                            ),
                          ),
                        ],
                      ),
                    ),
                    const SizedBox(height: 10),

                    // Privacy lock callout
                    Row(
                      children: [
                        Icon(
                          Icons.lock_outline,
                          size: 16,
                          color: scheme.onSurfaceVariant,
                        ),
                        const SizedBox(width: 6),
                        Expanded(
                          child: Text(
                            'Your destination path and folder layout stay private on this device.',
                            style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                  color: scheme.onSurfaceVariant,
                                ),
                          ),
                        ),
                      ],
                    ),
                  ],
                ),
              ),
              const SizedBox(height: 10),

              // Section 3 — Same-name file collision policy picker (ADR-0006 D1 / ADR-0007 D6)
              OrcCard(
                key: const Key('approve_collision_section'),
                padding: const EdgeInsets.all(14),
                child: CollisionPolicyPicker(
                  value: _collisionPolicy,
                  onChanged: (next) =>
                      setState(() => _collisionPolicy = next),
                ),
              ),
              const SizedBox(height: 10),

              // Section 4 — Collapsed More options
              OrcCard(
                key: const Key('approve_more_options_section'),
                padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 4),
                child: ExpansionTile(
                  tilePadding: EdgeInsets.zero,
                  shape: const Border(),
                  collapsedShape: const Border(),
                  initiallyExpanded: _showMoreOptions,
                  onExpansionChanged: (v) => setState(() => _showMoreOptions = v),
                  title: const Text('More options'),
                  subtitle: Text(
                    '${_maxAcceptedBytes == null ? "Unlimited file size" : "Max ${formatBytes(_maxAcceptedBytes!)}"} • ${_shareLayoutPreview ? "Sharing layout preview" : "Layout private"}',
                    style: Theme.of(context).textTheme.bodySmall,
                  ),
                  children: [
                    const SizedBox(height: 4),
                    Align(
                      alignment: Alignment.centerLeft,
                      child: Text(
                        'Max accepted file size',
                        style: Theme.of(context).textTheme.labelLarge,
                      ),
                    ),
                    const SizedBox(height: 8),
                    Align(
                      alignment: Alignment.centerLeft,
                      child: FileSizeLimitPicker(
                        valueBytes: _maxAcceptedBytes,
                        onChanged: (v) => setState(() {
                          _maxAcceptedBytes = v;
                          _userEditedMaxAcceptedBytes = true;
                        }),
                      ),
                    ),
                    const SizedBox(height: 10),
                    SwitchListTile(
                      contentPadding: EdgeInsets.zero,
                      title: const Text('Share folder layout preview with sender'),
                      subtitle: const Text(
                        'Off by default. Useful when syncing your own phone to your home PC.',
                      ),
                      value: _shareLayoutPreview,
                      onChanged: (v) => setState(() => _shareLayoutPreview = v),
                    ),
                  ],
                ),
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
