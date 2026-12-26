import 'dart:io';

import 'package:material_ui/material_ui.dart';

import '../models/orcsync_models.dart';
import '../services/platform_io_service.dart';
import '../state/app_controller.dart';
import '../theme/orcsync_theme.dart';
import '../utils/folder_display_utils.dart';
import '../widgets/common_widgets.dart';
import '../widgets/preset_widgets.dart';
import 'file_types_screen.dart';

class PresetEditorResult {
  final String? destinationRoot;
  final bool destinationCleared;
  final String template;
  final String calendarTimezone;
  final String fallbackTemplate;
  final int? maxAcceptedFileBytes;
  final OrganizationPresetRecordDto? savedPreset;

  const PresetEditorResult({
    this.destinationRoot,
    this.destinationCleared = false,
    required this.template,
    required this.calendarTimezone,
    required this.fallbackTemplate,
    this.maxAcceptedFileBytes,
    this.savedPreset,
  });
}

enum _UnsavedEditAction { keepEditing, discard, applyAndReturn }

enum PresetEditorMode {
  /// Creating or editing a saved preset in Settings -> Organization Presets.
  managePreset,

  /// Customizing rules for an incoming proposal from ApproveContractScreen.
  customizeApproval,

  /// Editing private local destination & rules on an existing receiving sync.
  editContractLocalPolicy,
}

/// Dedicated spacious Preset & Rule Editor screen (Mockup C — Screen 2, spec/app.md §5.2.1).
class PresetEditorScreen extends StatefulWidget {
  final AppController controller;
  final PresetEditorMode mode;
  final OrganizationPresetRecordDto? initialPreset;
  final String? initialDestinationRoot;
  final String? initialTemplate;
  final String? initialTimezone;
  final String? initialFallbackTemplate;
  final int? initialMaxAcceptedBytes;
  final String samplePeerName;
  final String samplePeerId;
  final String sampleSyncName;
  final String sampleSyncId;

  const PresetEditorScreen({
    super.key,
    required this.controller,
    required this.mode,
    this.initialPreset,
    this.initialDestinationRoot,
    this.initialTemplate,
    this.initialTimezone,
    this.initialFallbackTemplate,
    this.initialMaxAcceptedBytes,
    this.samplePeerName = 'Pixel 6',
    this.samplePeerId = 'dev_a1b2c3d4',
    this.sampleSyncName = 'Vacation Photos',
    this.sampleSyncId = 'ctr_12345678',
  });

  @override
  State<PresetEditorScreen> createState() => _PresetEditorScreenState();
}

class _PresetEditorScreenState extends State<PresetEditorScreen> {
  late final TextEditingController _nameCtrl;
  late final TextEditingController _subtitleCtrl;
  late final TextEditingController _destCtrl;
  late final TextEditingController _templateCtrl;
  late final TextEditingController _tzCtrl;
  late final TextEditingController _fallbackCtrl;

  late final String _initialName;
  late final String _initialSubtitle;
  late final String _initialDest;
  late final String _initialTemplate;
  late final String _initialTimezone;
  late final String _initialFallback;
  late final String _initialIconKey;
  late final int? _initialMaxAcceptedBytes;
  late final bool _initialSaveAsPreset;

  late String _iconKey;
  int? _maxAcceptedBytes;
  bool _saveAsPreset = false;
  bool _saving = false;
  bool _allowPop = false;

  String? _previewError;
  List<(String, String)> _samplePreviews = const [];

  bool get _isDirty =>
      _nameCtrl.text.trim() != _initialName ||
      _subtitleCtrl.text.trim() != _initialSubtitle ||
      _destCtrl.text.trim() != _initialDest ||
      _templateCtrl.text.trim() != _initialTemplate ||
      _tzCtrl.text.trim() != _initialTimezone ||
      _fallbackCtrl.text.trim() != _initialFallback ||
      _iconKey != _initialIconKey ||
      _maxAcceptedBytes != _initialMaxAcceptedBytes ||
      _saveAsPreset != _initialSaveAsPreset;

  void _onControllerTextChanged() {
    if (mounted) setState(() {});
  }

  static const List<String> _commonTimezones = [
    'UTC',
    'Europe/Berlin',
    'Europe/London',
    'America/New_York',
    'America/Los_Angeles',
    'Asia/Tokyo',
  ];

  static const List<(String, String, String?, String?)> _samples = [
    ('Photo', 'DCIM/IMG_1234.jpg', '2026-11-15T14:30:00+01:00', 'image/jpeg'),
    ('Video', 'DCIM/VID_0042.mp4', '2026-11-15T18:45:00+01:00', 'video/mp4'),
    ('Document', 'Docs/Tickets.pdf', '2026-11-12T09:10:00+01:00', 'application/pdf'),
    ('No date', 'Downloads/scan.png', null, 'image/png'),
  ];

  @override
  void initState() {
    super.initState();
    final p = widget.initialPreset;
    _initialName = (p?.name ?? '').trim();
    _initialSubtitle = (p?.subtitle ?? '').trim();
    _initialDest = (widget.initialDestinationRoot ?? p?.defaultDestinationRoot ?? '').trim();
    _initialTemplate =
        (widget.initialTemplate ?? p?.template ?? '{rel_dir}/{filename}').trim();
    _initialTimezone = (widget.initialTimezone ?? p?.calendarTimezone ?? 'UTC').trim();
    _initialFallback = (widget.initialFallbackTemplate ??
            p?.fallbackTemplate ??
            'UNSORTED/{rel_dir}/{filename}')
        .trim();
    _initialIconKey = p?.iconKey ?? 'folder_copy';
    _initialMaxAcceptedBytes = widget.initialMaxAcceptedBytes ?? p?.maxAcceptedFileBytes;
    _initialSaveAsPreset = widget.mode == PresetEditorMode.managePreset;

    _nameCtrl = TextEditingController(text: _initialName)..addListener(_onControllerTextChanged);
    _subtitleCtrl = TextEditingController(text: _initialSubtitle)
      ..addListener(_onControllerTextChanged);
    _destCtrl = TextEditingController(text: _initialDest)..addListener(_onControllerTextChanged);
    _templateCtrl = TextEditingController(text: _initialTemplate)
      ..addListener(_onControllerTextChanged);
    _tzCtrl = TextEditingController(text: _initialTimezone)..addListener(_onControllerTextChanged);
    _fallbackCtrl = TextEditingController(text: _initialFallback)
      ..addListener(_onControllerTextChanged);
    _iconKey = _initialIconKey;
    _maxAcceptedBytes = _initialMaxAcceptedBytes;
    _saveAsPreset = _initialSaveAsPreset;

    _refreshPreviews();
  }

  @override
  void dispose() {
    _nameCtrl.removeListener(_onControllerTextChanged);
    _subtitleCtrl.removeListener(_onControllerTextChanged);
    _destCtrl.removeListener(_onControllerTextChanged);
    _templateCtrl.removeListener(_onControllerTextChanged);
    _tzCtrl.removeListener(_onControllerTextChanged);
    _fallbackCtrl.removeListener(_onControllerTextChanged);
    _nameCtrl.dispose();
    _subtitleCtrl.dispose();
    _destCtrl.dispose();
    _templateCtrl.dispose();
    _tzCtrl.dispose();
    _fallbackCtrl.dispose();
    super.dispose();
  }

  Future<void> _refreshPreviews() async {
    final tpl = _templateCtrl.text.trim();
    if (tpl.isEmpty) {
      setState(() {
        _previewError = 'Template cannot be empty';
        _samplePreviews = const [];
      });
      return;
    }

    final results = <(String, String)>[];
    String? err;
    for (final sample in _samples) {
      try {
        final res = await widget.controller.previewRouting(
          template: tpl,
          calendarTimezone: _tzCtrl.text.trim().isEmpty ? 'UTC' : _tzCtrl.text.trim(),
          fallbackTemplate: _fallbackCtrl.text.trim().isEmpty
              ? 'UNSORTED/{rel_dir}/{filename}'
              : _fallbackCtrl.text.trim(),
          samplePath: sample.$2,
          sampleTimestamp: sample.$3,
          sampleMime: sample.$4,
          peerName: widget.samplePeerName,
          peerId: widget.samplePeerId,
          syncName: widget.sampleSyncName,
          syncId: widget.sampleSyncId,
        );
        results.add((sample.$1, res.routedPath ?? res.explanation));
      } catch (e) {
        err = ErrorTranslator.translate(e).detail;
        break;
      }
    }
    if (mounted) {
      setState(() {
        _previewError = err;
        _samplePreviews = results;
      });
    }
  }

  void _insertToken(String token) {
    final sel = _templateCtrl.selection;
    final text = _templateCtrl.text;
    final start = sel.isValid ? sel.start : text.length;
    final end = sel.isValid ? sel.end : text.length;
    final updated = text.replaceRange(start, end, token);
    _templateCtrl.value = TextEditingValue(
      text: updated,
      selection: TextSelection.collapsed(offset: start + token.length),
    );
    _refreshPreviews();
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
      setState(() => _destCtrl.text = picked!.pathOrUri.trim());
      return;
    }
    if (pickerUnavailable && !Platform.isAndroid && mounted) {
      final ctrl = TextEditingController(text: _destCtrl.text);
      final entered = await showDialog<String>(
        context: context,
        builder: (ctx) => AlertDialog(
          title: const Text('Destination Folder Path'),
          content: TextField(
            controller: ctrl,
            autofocus: true,
            decoration: InputDecoration(
              labelText: 'Absolute folder path (optional)',
              hintText: Platform.isWindows
                  ? r'C:\Users\you\ORCSync\Photos'
                  : '/home/user/ORCSync/Photos',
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
              child: const Text('Use Path'),
            ),
          ],
        ),
      );
      if (entered != null && mounted) {
        setState(() => _destCtrl.text = entered);
      }
    }
  }

  Future<_UnsavedEditAction?> _confirmUnsavedChanges() {
    return showDialog<_UnsavedEditAction>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Discard unsaved changes?'),
        content: const Text(
          'You have unsaved destination or organization rule edits.',
        ),
        actions: [
          TextButton(
            key: const Key('unsaved_keep_editing_button'),
            onPressed: () => Navigator.of(ctx).pop(_UnsavedEditAction.keepEditing),
            child: const Text('Keep Editing'),
          ),
          TextButton(
            key: const Key('unsaved_discard_button'),
            onPressed: () => Navigator.of(ctx).pop(_UnsavedEditAction.discard),
            child: const Text('Discard'),
          ),
          FilledButton(
            key: const Key('unsaved_apply_button'),
            onPressed: _previewError != null
                ? null
                : () => Navigator.of(ctx).pop(_UnsavedEditAction.applyAndReturn),
            child: const Text('Apply & Return'),
          ),
        ],
      ),
    );
  }

  Future<void> _submit() async {
    if (_previewError != null) return;
    if (_saveAsPreset && _nameCtrl.text.trim().isEmpty) {
      showAppSnack(context, 'Enter a name for your preset', isError: true);
      return;
    }

    setState(() => _saving = true);
    try {
      OrganizationPresetRecordDto? savedPreset;
      final trimmedDest = _destCtrl.text.trim();
      final dest = trimmedDest.isEmpty ? null : trimmedDest;
      final destinationCleared = trimmedDest.isEmpty && _initialDest.isNotEmpty;
      final tpl = _templateCtrl.text.trim();
      final tz = _tzCtrl.text.trim().isEmpty ? 'UTC' : _tzCtrl.text.trim();
      final fb = _fallbackCtrl.text.trim().isEmpty
          ? 'UNSORTED/{rel_dir}/{filename}'
          : _fallbackCtrl.text.trim();

      if (_saveAsPreset) {
        savedPreset = await widget.controller.saveOrganizationPreset(
          presetId: widget.mode == PresetEditorMode.managePreset
              ? widget.initialPreset?.presetId
              : null,
          name: _nameCtrl.text.trim(),
          subtitle: _subtitleCtrl.text.trim().isEmpty ? tpl : _subtitleCtrl.text.trim(),
          iconKey: _iconKey,
          defaultDestinationRoot: dest,
          template: tpl,
          calendarTimezone: tz,
          fallbackTemplate: fb,
          maxAcceptedFileBytes: _maxAcceptedBytes,
          sortOrder: widget.initialPreset?.sortOrder,
        );
      }

      if (mounted) {
        _allowPop = true;
        Navigator.of(context).pop(
          PresetEditorResult(
            destinationRoot: dest,
            destinationCleared: destinationCleared,
            template: tpl,
            calendarTimezone: tz,
            fallbackTemplate: fb,
            maxAcceptedFileBytes: _maxAcceptedBytes,
            savedPreset: savedPreset,
          ),
        );
      }
    } catch (e) {
      if (mounted) {
        showAppSnack(context, ErrorTranslator.translate(e).detail, isError: true);
      }
    } finally {
      if (mounted) setState(() => _saving = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final title = switch (widget.mode) {
      PresetEditorMode.managePreset =>
        widget.initialPreset == null ? 'New Organization Preset' : 'Edit Preset',
      PresetEditorMode.customizeApproval => 'Customize Organization',
      PresetEditorMode.editContractLocalPolicy => 'Edit Destination & Rules',
    };

    return PopScope(
      canPop: !_isDirty || _saving || _allowPop,
      onPopInvokedWithResult: (didPop, result) async {
        if (didPop) return;
        final action = await _confirmUnsavedChanges();
        if (!mounted || action == null || action == _UnsavedEditAction.keepEditing) {
          return;
        }
        if (action == _UnsavedEditAction.discard) {
          setState(() => _allowPop = true);
          if (context.mounted) {
            Navigator.of(context).pop();
          }
        } else if (action == _UnsavedEditAction.applyAndReturn) {
          await _submit();
        }
      },
      child: Scaffold(
        appBar: AppBar(title: Text(title)),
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
                constraints: const BoxConstraints(maxWidth: 740),
                child: Row(
                  children: [
                    Expanded(
                      child: OutlinedButton(
                        key: const Key('cancel_preset_editor_button'),
                        onPressed: _saving ? null : () => Navigator.of(context).maybePop(),
                        child: const Text('Cancel'),
                      ),
                    ),
                    const SizedBox(width: 12),
                    Expanded(
                      flex: 2,
                      child: FilledButton.icon(
                        key: const Key('save_preset_editor_button'),
                        onPressed: (_saving || _previewError != null) ? null : _submit,
                        icon: _saving
                            ? const SizedBox(
                                width: 16,
                                height: 16,
                                child: CircularProgressIndicator(strokeWidth: 2),
                              )
                            : const Icon(Icons.check),
                        label: Text(
                          widget.mode == PresetEditorMode.managePreset
                              ? 'Save Preset'
                              : 'Apply Rules',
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
            constraints: const BoxConstraints(maxWidth: 740),
            child: ListView(
              padding: const EdgeInsets.fromLTRB(16, 12, 16, 48),
              children: [
              if (widget.mode != PresetEditorMode.managePreset)
                Card(
                  margin: const EdgeInsets.only(bottom: 14),
                  child: SwitchListTile(
                    secondary: const Icon(Icons.bookmark_add_outlined),
                    title: const Text('Save as reusable preset'),
                    subtitle: const Text('Add this layout to your Organization Presets'),
                    value: _saveAsPreset,
                    onChanged: (v) => setState(() => _saveAsPreset = v),
                  ),
                ),

              if (_saveAsPreset) ...[
                Text(
                  'Preset identity',
                  style: Theme.of(context).textTheme.titleSmall?.copyWith(
                        fontWeight: FontWeight.w700,
                      ),
                ),
                const SizedBox(height: 8),
                TextField(
                  key: const Key('preset_name_field'),
                  controller: _nameCtrl,
                  decoration: const InputDecoration(
                    labelText: 'Preset name',
                    hintText: 'e.g. Home Photo Library',
                    border: OutlineInputBorder(),
                    isDense: true,
                  ),
                ),
                const SizedBox(height: 10),
                TextField(
                  controller: _subtitleCtrl,
                  decoration: const InputDecoration(
                    labelText: 'Short subtitle (optional)',
                    hintText: 'e.g. Photos by month & device',
                    border: OutlineInputBorder(),
                    isDense: true,
                  ),
                ),
                const SizedBox(height: 12),
                Text(
                  'Icon',
                  style: Theme.of(context).textTheme.labelLarge,
                ),
                const SizedBox(height: 8),
                Wrap(
                  spacing: 8,
                  runSpacing: 8,
                  children: [
                    for (final opt in kPresetIconOptions)
                      ChoiceChip(
                        showCheckmark: false,
                        avatar: Icon(
                          opt.icon,
                          size: 18,
                          color: _iconKey == opt.key
                              ? context.orc.oliveOn
                              : context.orc.textSecondary,
                        ),
                        label: Text(opt.label),
                        selected: _iconKey == opt.key,
                        onSelected: (_) => setState(() => _iconKey = opt.key),
                      ),
                  ],
                ),
                const SizedBox(height: 18),
              ],

              // Destination folder (optional default for presets, or contract root)
              Text(
                widget.mode == PresetEditorMode.managePreset
                    ? 'Default destination folder (optional)'
                    : 'Destination folder',
                style: Theme.of(context).textTheme.titleSmall?.copyWith(
                      fontWeight: FontWeight.w700,
                    ),
              ),
              const SizedBox(height: 8),
              Row(
                children: [
                  Expanded(
                    child: TextField(
                      key: const Key('preset_destination_field'),
                      controller: _destCtrl,
                      readOnly: widget.controller.requireSafTargetsOnly,
                      onChanged: (_) => setState(() {}),
                      decoration: InputDecoration(
                        labelText: widget.controller.requireSafTargetsOnly
                            ? 'Shared folder (tap Browse to select)'
                            : 'Folder path (leave empty for automatic subfolder)',
                        hintText: widget.controller.requireSafTargetsOnly
                            ? 'Tap Browse to choose a shared folder'
                            : (Platform.isWindows
                                ? r'C:\Users\you\ORCSync'
                                : '/home/user/ORCSync'),
                        border: const OutlineInputBorder(),
                        isDense: true,
                        suffixIcon: _destCtrl.text.trim().isNotEmpty
                            ? IconButton(
                                tooltip: 'Clear folder',
                                icon: const Icon(Icons.clear, size: 18),
                                onPressed: () => setState(() => _destCtrl.clear()),
                              )
                            : null,
                      ),
                    ),
                  ),
                  const SizedBox(width: 8),
                  FilledButton.tonalIcon(
                    onPressed: _pickDestinationFolder,
                    icon: const Icon(Icons.folder_open, size: 18),
                    label: const Text('Browse'),
                  ),
                ],
              ),
              Builder(
                builder: (context) {
                  final knownDests = widget.controller.saveDestinationOptions(
                    currentDestination: _destCtrl.text,
                  );
                  if (knownDests.isEmpty) return const SizedBox.shrink();
                  final currentKey = normalizeLocationKey(_destCtrl.text);
                  return Padding(
                    padding: const EdgeInsets.only(top: 8),
                    child: Wrap(
                      spacing: 8,
                      runSpacing: 6,
                      children: [
                        for (final opt in knownDests)
                          ChoiceChip(
                            showCheckmark: false,
                            avatar: Icon(
                              Icons.folder_outlined,
                              size: 16,
                              color: currentKey.isNotEmpty &&
                                      currentKey == opt.canonicalKey
                                  ? context.orc.oliveOn
                                  : context.orc.textSecondary,
                            ),
                            label: Text(opt.displayName),
                            selected: currentKey.isNotEmpty && currentKey == opt.canonicalKey,
                            onSelected: (_) => setState(() => _destCtrl.text = opt.path),
                          ),
                      ],
                    ),
                  );
                },
              ),
              const SizedBox(height: 18),

              // Path & filename template
              Text(
                'Path & filename template',
                style: Theme.of(context).textTheme.titleSmall?.copyWith(
                      fontWeight: FontWeight.w700,
                    ),
              ),
              const SizedBox(height: 4),
              Text(
                'Placeholders work in both folders and filenames — e.g. {yyyy}-{mm}/{peer_name}_{filename} or {category}/{stem}_{peer_name}.{ext} to avoid conflicts across phones.',
                style: Theme.of(context).textTheme.bodySmall?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
              ),
              const SizedBox(height: 10),
              TextField(
                key: const Key('preset_template_field'),
                controller: _templateCtrl,
                style: const TextStyle(fontFamily: 'monospace'),
                decoration: const InputDecoration(
                  labelText: 'Template',
                  hintText: '{rel_dir}/{filename}',
                  border: OutlineInputBorder(),
                  isDense: true,
                ),
                onChanged: (_) => _refreshPreviews(),
              ),
              const SizedBox(height: 8),
              TemplateTokenPills(onInsertToken: _insertToken),
              const SizedBox(height: 14),

              // Live multi-file preview card
              Container(
                padding: const EdgeInsets.all(14),
                decoration: BoxDecoration(
                  color: _previewError != null
                      ? scheme.errorContainer.withValues(alpha: 0.45)
                      : scheme.primaryContainer.withValues(alpha: 0.35),
                  borderRadius: BorderRadius.circular(14),
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      _previewError != null ? 'Template issue' : 'Live multi-file preview',
                      style: Theme.of(context).textTheme.labelMedium?.copyWith(
                            fontWeight: FontWeight.w700,
                            color: _previewError != null ? scheme.error : scheme.primary,
                          ),
                    ),
                    const SizedBox(height: 6),
                    if (_previewError != null)
                      Text(_previewError!, style: TextStyle(color: scheme.error))
                    else
                      for (final row in _samplePreviews)
                        Padding(
                          padding: const EdgeInsets.only(bottom: 4),
                          child: Row(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              SizedBox(
                                width: 72,
                                child: Text(
                                  '${row.$1}:',
                                  style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                        fontWeight: FontWeight.w600,
                                        color: scheme.onSurfaceVariant,
                                      ),
                                ),
                              ),
                              Expanded(
                                child: Text(
                                  row.$2,
                                  style: const TextStyle(
                                    fontFamily: 'monospace',
                                    fontSize: 12.5,
                                  ),
                                ),
                              ),
                            ],
                          ),
                        ),
                  ],
                ),
              ),
              const SizedBox(height: 16),

              // Timezone & Fallback
              TextField(
                controller: _tzCtrl,
                decoration: const InputDecoration(
                  labelText: 'Calendar timezone (IANA)',
                  hintText: 'UTC or Europe/Berlin',
                  border: OutlineInputBorder(),
                  isDense: true,
                ),
                onChanged: (_) => _refreshPreviews(),
              ),
              const SizedBox(height: 6),
              Wrap(
                spacing: 6,
                runSpacing: 6,
                children: [
                  for (final tz in _commonTimezones)
                    ChoiceChip(
                      label: Text(tz),
                      selected: _tzCtrl.text.trim() == tz,
                      onSelected: (_) {
                        setState(() => _tzCtrl.text = tz);
                        _refreshPreviews();
                      },
                    ),
                ],
              ),
              const SizedBox(height: 14),
              TextField(
                controller: _fallbackCtrl,
                style: const TextStyle(fontFamily: 'monospace'),
                decoration: const InputDecoration(
                  labelText: 'Missing-date fallback template',
                  hintText: '{category}/UNSORTED/{filename}',
                  border: OutlineInputBorder(),
                  isDense: true,
                ),
                onChanged: (_) => _refreshPreviews(),
              ),
              const SizedBox(height: 16),

              // Max file size
              if (widget.mode != PresetEditorMode.editContractLocalPolicy) ...[
                Text(
                  'Max accepted file size',
                  style: Theme.of(context).textTheme.titleSmall?.copyWith(
                        fontWeight: FontWeight.w700,
                      ),
                ),
                const SizedBox(height: 8),
                FileSizeLimitPicker(
                  valueBytes: _maxAcceptedBytes,
                  onChanged: (v) => setState(() => _maxAcceptedBytes = v),
                ),
                const SizedBox(height: 16),
              ],

              // Link to File Types page
              Card(
                child: ListTile(
                  leading: const Icon(Icons.category_outlined),
                  title: const Text('Manage File Types (PHOTO, VIDEO, …)'),
                  subtitle: const Text('Customize extension & MIME rules used by {category}'),
                  trailing: const Icon(Icons.chevron_right),
                  onTap: () async {
                    await Navigator.of(context).push(
                      MaterialPageRoute<void>(
                        builder: (_) => FileTypesScreen(controller: widget.controller),
                      ),
                    );
                    if (mounted) _refreshPreviews();
                  },
                ),
              ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
