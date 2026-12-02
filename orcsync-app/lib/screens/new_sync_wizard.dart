import 'dart:io';

import 'package:material_ui/material_ui.dart';

import '../models/orcsync_models.dart';
import '../services/contract_suggestion_cache.dart';
import '../services/platform_io_service.dart';
import '../state/app_controller.dart';
import '../utils/folder_display_utils.dart';
import '../widgets/common_widgets.dart';
import '../widgets/cycle_overlap_banner.dart';
import 'devices_screen.dart';

/// Guided source contract creation flow with cached contract suggestions (spec/app.md §5.1 & §6).
class NewSyncWizardScreen extends StatefulWidget {
  final AppController controller;
  final String? initialPeerId;

  const NewSyncWizardScreen({
    super.key,
    required this.controller,
    this.initialPeerId,
  });

  @override
  State<NewSyncWizardScreen> createState() => _NewSyncWizardScreenState();
}

class _NewSyncWizardScreenState extends State<NewSyncWizardScreen> {
  String? _selectedPeerId;
  String? _selectedCollectionId;
  SourceCollectionModel? _pickedCollectionInSession;
  final TextEditingController _titleCtrl = TextEditingController();
  final TextEditingController _customExtCtrl = TextEditingController();

  List<String> _extensions = const [];
  late String _startMode;
  late String _renamePolicy;
  int? _maxFileBytes;
  int _inviteExpiryDays = 7;
  bool _showMoreOptions = false;
  bool _submitting = false;
  String? _submitOverlapError;

  @override
  void initState() {
    super.initState();
    final peers = widget.controller.activePeers;
    if (widget.initialPeerId != null &&
        peers.any((p) => p.deviceId == widget.initialPeerId)) {
      _selectedPeerId = widget.initialPeerId;
    } else if (peers.length == 1) {
      _selectedPeerId = peers.first.deviceId;
    }
    final cols = widget.controller.activeSourceCollections;
    if (cols.length == 1) {
      _selectedCollectionId = cols.first.collectionId;
      _titleCtrl.text = cols.first.label;
    }
    _startMode = widget.controller.suggestionCache.lastStartMode;
    _renamePolicy = widget.controller.suggestionCache.lastRenamePolicy;
  }

  @override
  void dispose() {
    _titleCtrl.dispose();
    _customExtCtrl.dispose();
    super.dispose();
  }

  void _applyPreset(ContractPreset preset) {
    setState(() {
      _extensions = List.of(preset.includeExtensions);
      _customExtCtrl.text = _extensions.join(', ');
      _startMode = preset.selectionStartMode;
      _renamePolicy = preset.renamePolicy;
      _maxFileBytes = preset.maxFileBytes;
      if (_maxFileBytes != null || _renamePolicy != 'create_new_entry') {
        _showMoreOptions = true;
      }
    });
    showAppSnack(context, 'Applied settings from "${preset.title}"');
  }

  Future<void> _pickNewFolder() async {
    PickedFolderResult? picked;
    var pickerUnavailable = false;
    try {
      picked = await widget.controller.platformIo.pickFolder();
    } on FolderPickerUnavailableException {
      pickerUnavailable = true;
    }
    if (!mounted) return;
    if (picked != null) {
      try {
        final col = await widget.controller.addSourceFolder(
          picked.suggestedLabel,
          picked.pathOrUri,
        );
        if (mounted) {
          setState(() {
            _pickedCollectionInSession = col;
            _selectedCollectionId = col.collectionId;
            if (_titleCtrl.text.trim().isEmpty) {
              _titleCtrl.text = col.label;
            }
          });
        }
      } catch (e) {
        if (mounted) {
          showAppSnack(context, ErrorTranslator.translate(e).detail, isError: true);
        }
      }
      return;
    }

    if (pickerUnavailable && !Platform.isAndroid && mounted) {
      final pathCtrl = TextEditingController();
      final labelCtrl = TextEditingController(text: 'Photos');
      final ok = await showDialog<bool>(
        context: context,
        builder: (ctx) => AlertDialog(
          title: const Text('Add Folder Path'),
          content: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              TextField(
                controller: labelCtrl,
                decoration: const InputDecoration(
                  labelText: 'Label',
                  border: OutlineInputBorder(),
                ),
              ),
              const SizedBox(height: 10),
              TextField(
                controller: pathCtrl,
                decoration: const InputDecoration(
                  labelText: 'Folder path',
                  border: OutlineInputBorder(),
                ),
              ),
            ],
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.of(ctx).pop(false),
              child: const Text('Cancel'),
            ),
            FilledButton(
              onPressed: () => Navigator.of(ctx).pop(true),
              child: const Text('Add'),
            ),
          ],
        ),
      );
      if (ok == true && pathCtrl.text.trim().isNotEmpty && mounted) {
        try {
          final col = await widget.controller.addSourceFolder(
            labelCtrl.text.trim().isEmpty ? 'Folder' : labelCtrl.text.trim(),
            pathCtrl.text.trim(),
          );
          if (mounted) {
            setState(() {
              _pickedCollectionInSession = col;
              _selectedCollectionId = col.collectionId;
              _titleCtrl.text = col.label;
            });
          }
        } catch (e) {
          if (mounted) {
            showAppSnack(context, ErrorTranslator.translate(e).detail, isError: true);
          }
        }
      }
    }
  }

  Future<void> _submit() async {
    if (_selectedPeerId == null || _selectedCollectionId == null) return;
    setState(() => _submitting = true);
    try {
      final title = _titleCtrl.text.trim().isEmpty
          ? widget.controller.collectionNameFor(_selectedCollectionId)
          : _titleCtrl.text.trim();
      await widget.controller.proposeSync(
        targetDeviceId: _selectedPeerId!,
        collectionId: _selectedCollectionId!,
        syncTitle: title,
        includeExtensions: _extensions,
        selectionStartMode: _startMode,
        renamePolicy: _renamePolicy,
        maxFileBytes: _maxFileBytes,
        inviteExpiry: Duration(days: _inviteExpiryDays),
      );
      if (mounted) {
        Navigator.of(context).pop(true);
        showAppSnack(
          context,
          'Sent sync request "$title" to ${widget.controller.peerNameFor(_selectedPeerId!)}',
        );
      }
    } catch (e) {
      if (mounted) {
        final friendly = ErrorTranslator.translate(
          e,
          peerName: widget.controller.peerNameFor(_selectedPeerId!),
        );
        if (friendly.detail.toLowerCase().contains('sync loop') ||
            friendly.detail.toLowerCase().contains('overlaps')) {
          setState(() => _submitOverlapError = friendly.detail);
        }
        showAppSnack(context, '${friendly.title}: ${friendly.detail}', isError: true);
      }
    } finally {
      if (mounted) setState(() => _submitting = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final peers = widget.controller.activePeers;
    final cols = AppController.deduplicateSourceCollections([
      ...widget.controller.activeSourceCollections,
      ?_pickedCollectionInSession,
    ]);
    final colLabels = disambiguateFolderLabels<SourceCollectionModel>(
      cols,
      pathOf: (c) => c.localPath ?? '',
      baseNameOf: (c) => c.label,
    );
    final cache = widget.controller.suggestionCache;
    final sourcePresets = cache.sourcePresets();
    final extSuggestions = cache.extensionSuggestions();
    SourceCollectionModel? selectedCol;
    for (final col in cols) {
      if (col.collectionId == _selectedCollectionId) {
        selectedCol = col;
        break;
      }
    }
    final overlapCheck = (_selectedPeerId != null &&
            selectedCol?.localPath != null &&
            selectedCol!.localPath!.trim().isNotEmpty)
        ? widget.controller.checkFolderOverlap(
            folderPath: selectedCol.localPath!,
            peerDeviceId: _selectedPeerId!,
            isSending: true,
          )
        : const FolderOverlapCheckResult.none();
    final canSubmit = _selectedPeerId != null &&
        _selectedCollectionId != null &&
        !_submitting &&
        !overlapCheck.isBlockingConflict;

    return Scaffold(
      appBar: AppBar(title: const Text('New Sync')),
      body: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 680),
          child: ListView(
            padding: const EdgeInsets.fromLTRB(16, 12, 16, 32),
            children: [
              // Reuse shortcut from existing/cached contracts
              if (sourcePresets.isNotEmpty) ...[
                Text(
                  'Reuse settings from a previous sync',
                  style: Theme.of(context).textTheme.labelLarge?.copyWith(
                        color: scheme.primary,
                        fontWeight: FontWeight.w600,
                      ),
                ),
                const SizedBox(height: 8),
                Wrap(
                  spacing: 8,
                  runSpacing: 8,
                  children: [
                    for (final preset in sourcePresets)
                      ActionChip(
                        avatar: const Icon(Icons.auto_awesome, size: 16),
                        label: Text(preset.title),
                        onPressed: () => _applyPreset(preset),
                      ),
                  ],
                ),
                const SizedBox(height: 16),
              ],

              // Step 1: Target device
              _stepTitle(context, '1. Send to device'),
              if (peers.isEmpty)
                Card(
                  child: ListTile(
                    leading: const Icon(Icons.devices_outlined),
                    title: const Text('No paired devices yet'),
                    subtitle: const Text('Pair a target device first.'),
                    trailing: FilledButton.tonal(
                      onPressed: () async {
                        await Navigator.of(context).push(
                          MaterialPageRoute<void>(
                            builder: (_) => PairDeviceScreen(controller: widget.controller),
                          ),
                        );
                        if (mounted) setState(() {});
                      },
                      child: const Text('Pair'),
                    ),
                  ),
                )
              else
                Wrap(
                  spacing: 8,
                  runSpacing: 8,
                  children: [
                    for (final p in peers)
                      ChoiceChip(
                        avatar: const Icon(Icons.devices, size: 16),
                        label: Text(p.effectiveDisplayName),
                        selected: _selectedPeerId == p.deviceId,
                        onSelected: (_) => setState(() {
                          _selectedPeerId = p.deviceId;
                          _submitOverlapError = null;
                        }),
                      ),
                  ],
                ),
              const SizedBox(height: 20),

              // Step 2: Source folder
              Row(
                mainAxisAlignment: MainAxisAlignment.spaceBetween,
                children: [
                  _stepTitle(context, '2. Send from folder'),
                  TextButton.icon(
                    onPressed: _pickNewFolder,
                    icon: const Icon(Icons.add, size: 18),
                    label: const Text('Pick Folder'),
                  ),
                ],
              ),
              if (cols.isEmpty)
                Card(
                  child: ListTile(
                    leading: const Icon(Icons.folder_outlined),
                    title: const Text('No active folders yet'),
                    subtitle: const Text('Pick a folder from this device to share.'),
                    trailing: FilledButton.tonal(
                      onPressed: _pickNewFolder,
                      child: const Text('Pick'),
                    ),
                  ),
                )
              else
                Wrap(
                  spacing: 8,
                  runSpacing: 8,
                  children: [
                    for (var i = 0; i < cols.length; i++)
                      ChoiceChip(
                        avatar: const Icon(Icons.folder_outlined, size: 16),
                        label: Text(colLabels[i]),
                        selected: _selectedCollectionId == cols[i].collectionId,
                        onSelected: (_) {
                          setState(() {
                            _selectedCollectionId = cols[i].collectionId;
                            _titleCtrl.text = colLabels[i];
                            _submitOverlapError = null;
                          });
                        },
                      ),
                  ],
                ),
              CycleOverlapBanner(
                result: overlapCheck,
                isSending: true,
                serverErrorMessage: _submitOverlapError,
              ),
              const SizedBox(height: 20),

              // Step 3: Options & cached suggestions
              _stepTitle(context, '3. Sync options'),
              const SizedBox(height: 8),
              TextField(
                controller: _titleCtrl,
                decoration: const InputDecoration(
                  labelText: 'Sync name',
                  hintText: 'e.g. Camera Roll',
                  border: OutlineInputBorder(),
                ),
              ),
              const SizedBox(height: 16),
              Text(
                'Which files',
                style: Theme.of(context).textTheme.labelLarge,
              ),
              const SizedBox(height: 8),
              Wrap(
                spacing: 8,
                runSpacing: 8,
                children: [
                  for (final s in extSuggestions)
                    ChoiceChip(
                      label: Text(
                        s.sourceLabel != null ? '${s.label} (${s.sourceLabel})' : s.label,
                      ),
                      selected: _extKey(_extensions) == s.key,
                      onSelected: (_) {
                        setState(() {
                          _extensions = List.of(s.value);
                          _customExtCtrl.text = _extensions.join(', ');
                        });
                      },
                    ),
                ],
              ),
              const SizedBox(height: 10),
              TextField(
                controller: _customExtCtrl,
                decoration: const InputDecoration(
                  labelText: 'Custom file extensions (optional)',
                  hintText: 'Leave empty for all files, or e.g. jpg, png, mp4',
                  isDense: true,
                  border: OutlineInputBorder(),
                ),
                onChanged: (val) {
                  setState(() {
                    _extensions = ContractSuggestionCache.normalizeExtensions(
                      val.split(RegExp(r'[\s,;]+')),
                    );
                  });
                },
              ),
              const SizedBox(height: 16),
              Text(
                'Starting point',
                style: Theme.of(context).textTheme.labelLarge,
              ),
              const SizedBox(height: 8),
              SegmentedButton<String>(
                segments: const [
                  ButtonSegment(
                    value: 'include_existing',
                    label: Text('Existing & new'),
                  ),
                  ButtonSegment(
                    value: 'from_activation',
                    label: Text('New files only'),
                  ),
                ],
                selected: {_startMode},
                onSelectionChanged: (s) => setState(() => _startMode = s.first),
              ),
              const SizedBox(height: 12),

              // Collapsible advanced options
              ExpansionTile(
                tilePadding: EdgeInsets.zero,
                initiallyExpanded: _showMoreOptions,
                onExpansionChanged: (v) => setState(() => _showMoreOptions = v),
                title: const Text('More options'),
                subtitle: Text(
                  _maxFileBytes == null
                      ? 'No size limit • Renamed files saved as new'
                      : 'Max ${formatBytes(_maxFileBytes!)}',
                  style: Theme.of(context).textTheme.bodySmall,
                ),
                children: [
                  Align(
                    alignment: Alignment.centerLeft,
                    child: Text(
                      'Maximum file size',
                      style: Theme.of(context).textTheme.labelLarge,
                    ),
                  ),
                  const SizedBox(height: 8),
                  Align(
                    alignment: Alignment.centerLeft,
                    child: FileSizeLimitPicker(
                      valueBytes: _maxFileBytes,
                      onChanged: (v) => setState(() => _maxFileBytes = v),
                    ),
                  ),
                  const SizedBox(height: 14),
                  Align(
                    alignment: Alignment.centerLeft,
                    child: Text(
                      'When a file is renamed',
                      style: Theme.of(context).textTheme.labelLarge,
                    ),
                  ),
                  const SizedBox(height: 8),
                  SegmentedButton<String>(
                    segments: const [
                      ButtonSegment(
                        value: 'create_new_entry',
                        label: Text('Save new copy'),
                      ),
                      ButtonSegment(
                        value: 'provenance_event_only',
                        label: Text('Track only'),
                      ),
                    ],
                    selected: {_renamePolicy},
                    onSelectionChanged: (s) => setState(() => _renamePolicy = s.first),
                  ),
                  const SizedBox(height: 14),
                  Align(
                    alignment: Alignment.centerLeft,
                    child: Text(
                      'Invite expires in',
                      style: Theme.of(context).textTheme.labelLarge,
                    ),
                  ),
                  const SizedBox(height: 8),
                  SegmentedButton<int>(
                    segments: const [
                      ButtonSegment(value: 1, label: Text('24 hours')),
                      ButtonSegment(value: 7, label: Text('7 days')),
                      ButtonSegment(value: 30, label: Text('30 days')),
                    ],
                    selected: {_inviteExpiryDays},
                    onSelectionChanged: (s) => setState(() => _inviteExpiryDays = s.first),
                  ),
                  const SizedBox(height: 12),
                ],
              ),
              const SizedBox(height: 20),
              FilledButton.icon(
                key: const Key('send_sync_request_button'),
                onPressed: canSubmit ? _submit : null,
                icon: _submitting
                    ? const SizedBox(
                        width: 18,
                        height: 18,
                        child: CircularProgressIndicator(strokeWidth: 2),
                      )
                    : const Icon(Icons.send_outlined),
                label: const Text('Send Invite'),
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _stepTitle(BuildContext context, String text) {
    return Padding(
      padding: const EdgeInsets.only(bottom: 8),
      child: Text(
        text,
        style: Theme.of(context).textTheme.titleSmall?.copyWith(
              fontWeight: FontWeight.w700,
            ),
      ),
    );
  }

  String _extKey(List<String> exts) =>
      ContractSuggestionCache.normalizeExtensions(exts).join(',');
}
