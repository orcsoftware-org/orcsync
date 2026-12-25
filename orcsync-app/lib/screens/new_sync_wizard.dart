import 'dart:io';

import 'package:material_ui/material_ui.dart';

import '../models/orcsync_models.dart';
import '../services/contract_suggestion_cache.dart';
import '../services/platform_io_service.dart';
import '../state/app_controller.dart';
import '../theme/orcsync_theme.dart';
import '../utils/folder_display_utils.dart';
import '../widgets/common_widgets.dart';
import '../widgets/cycle_overlap_banner.dart';
import '../widgets/tactile/tactile_widgets.dart';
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
  SourceCollectionOverviewDto? _pickedCollectionInSession;
  final TextEditingController _titleCtrl = TextEditingController();
  final TextEditingController _customExtCtrl = TextEditingController();

  List<String> _extensions = const [];
  late String _startMode;
  late String _renamePolicy;
  int? _maxFileBytes;
  int _inviteExpiryDays = 7;
  bool _showMoreOptions = false;
  bool _submitting = false;
  bool _userEditedTitle = false;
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
      _titleCtrl.text = _resolvedFolderTitle(cols.first);
    }
    _startMode = widget.controller.suggestionCache.lastStartMode;
    _renamePolicy = widget.controller.suggestionCache.lastRenamePolicy;
  }

  String _resolvedFolderTitle(SourceCollectionOverviewDto col, {String? disambiguated}) {
    final path = col.localPath?.trim() ?? '';
    if (path.isNotEmpty) {
      final base = folderBaseName(path, fallbackLabel: col.label);
      if (base.isNotEmpty && base != 'Folder') return base;
    }
    final d = disambiguated?.trim() ?? '';
    if (d.isNotEmpty) return d;
    return col.label;
  }

  @override
  void dispose() {
    _titleCtrl.dispose();
    _customExtCtrl.dispose();
    super.dispose();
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
            if (!_userEditedTitle || _titleCtrl.text.trim().isEmpty) {
              _titleCtrl.text = _resolvedFolderTitle(
                col,
                disambiguated: picked!.suggestedLabel,
              );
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
              if (!_userEditedTitle || _titleCtrl.text.trim().isEmpty) {
                _titleCtrl.text = _resolvedFolderTitle(col);
              }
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
    final peerId = _selectedPeerId!;
    final peerName = widget.controller.peerNameFor(peerId);
    final messenger = ScaffoldMessenger.of(context);
    final errorBg = Theme.of(context).colorScheme.error;
    try {
      final title = _titleCtrl.text.trim().isEmpty
          ? widget.controller.collectionNameFor(_selectedCollectionId)
          : _titleCtrl.text.trim();
      final result = await widget.controller.proposeSync(
        targetDeviceId: peerId,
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
        if (result.deliveredToPeer) {
          messenger
            ..hideCurrentSnackBar()
            ..showSnackBar(
              SnackBar(
                content: Text('Sent sync request "$title" to $peerName'),
                behavior: SnackBarBehavior.floating,
              ),
            );
        } else {
          final friendly = ErrorTranslator.translate(
            result.deliveryError ?? 'Peer unreachable',
            peerName: peerName,
          );
          messenger
            ..hideCurrentSnackBar()
            ..showSnackBar(
              SnackBar(
                content: Text(
                  'Saved sync "$title", but $peerName couldn\'t be reached (${friendly.detail})',
                ),
                behavior: SnackBarBehavior.floating,
                backgroundColor: errorBg,
              ),
            );
        }
      }
    } catch (e) {
      if (mounted) {
        final friendly = ErrorTranslator.translate(e, peerName: peerName);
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
    final peers = widget.controller.activePeers;
    final cols = AppController.deduplicateSourceCollections([
      ...widget.controller.activeSourceCollections,
      ?_pickedCollectionInSession,
    ]);
    final colLabels = disambiguateFolderLabels<SourceCollectionOverviewDto>(
      cols,
      pathOf: (c) => c.localPath ?? '',
      baseNameOf: (c) => c.label,
    );
    final cache = widget.controller.suggestionCache;
    final extSuggestions = cache.extensionSuggestions();
    SourceCollectionOverviewDto? selectedCol;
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

    final t = context.orc;
    return Scaffold(
      appBar: AppBar(title: const Text('New Sync')),
      body: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 680),
          child: ListView(
            padding: EdgeInsets.fromLTRB(
              16,
              12,
              16,
              scrollBottomPadding(context),
            ),
            children: [
              // Target device
              OrcCard(
                key: const Key('new_sync_device_section'),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    _stepTitle(context, 'Send to device'),
                    if (peers.isEmpty)
                      ListTile(
                        contentPadding: EdgeInsets.zero,
                        leading: const Icon(Icons.devices_outlined),
                        title: const Text('No paired devices yet'),
                        subtitle: const Text('Pair a target device first.'),
                        trailing: FilledButton.tonal(
                          onPressed: () async {
                            await Navigator.of(context).push(
                              MaterialPageRoute<void>(
                                builder: (_) =>
                                    PairDeviceScreen(controller: widget.controller),
                              ),
                            );
                            if (mounted) setState(() {});
                          },
                          child: const Text('Pair'),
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
                  ],
                ),
              ),
              const SizedBox(height: 12),

              // Source folder
              OrcCard(
                key: const Key('new_sync_folder_section'),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(
                      mainAxisAlignment: MainAxisAlignment.spaceBetween,
                      children: [
                        _stepTitle(context, 'Send from folder', bottomPadding: 0),
                        TextButton.icon(
                          onPressed: _pickNewFolder,
                          icon: const Icon(Icons.add, size: 18),
                          label: const Text('Pick Folder'),
                        ),
                      ],
                    ),
                    const SizedBox(height: 8),
                    if (cols.isEmpty)
                      ListTile(
                        contentPadding: EdgeInsets.zero,
                        leading: const Icon(Icons.folder_outlined),
                        title: const Text('No active folders yet'),
                        subtitle: const Text('Pick a folder from this device to share.'),
                        trailing: FilledButton.tonal(
                          onPressed: _pickNewFolder,
                          child: const Text('Pick'),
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
                                  if (!_userEditedTitle ||
                                      _titleCtrl.text.trim().isEmpty) {
                                    _titleCtrl.text = _resolvedFolderTitle(
                                      cols[i],
                                      disambiguated: colLabels[i],
                                    );
                                  }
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
                  ],
                ),
              ),
              const SizedBox(height: 12),

              // Sync name
              OrcCard(
                key: const Key('new_sync_name_section'),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    _stepTitle(context, 'Sync name'),
                    TextField(
                      key: const Key('new_sync_name_field'),
                      controller: _titleCtrl,
                      onChanged: (val) {
                        _userEditedTitle = val.trim().isNotEmpty;
                      },
                      decoration: const InputDecoration(
                        labelText: 'Sync name',
                        hintText: 'e.g. Camera Roll',
                        border: OutlineInputBorder(),
                      ),
                    ),
                  ],
                ),
              ),
              const SizedBox(height: 12),

              // Which files
              OrcCard(
                key: const Key('new_sync_files_section'),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    _stepTitle(context, 'Which files'),
                    Wrap(
                      spacing: 8,
                      runSpacing: 8,
                      children: [
                        for (final s in extSuggestions)
                          ChoiceChip(
                            label: Text(
                              s.sourceLabel != null
                                  ? '${s.label} (${s.sourceLabel})'
                                  : s.label,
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
                      key: const Key('new_sync_custom_ext_field'),
                      controller: _customExtCtrl,
                      decoration: const InputDecoration(
                        labelText: 'Custom file extensions (optional)',
                        hintText:
                            'Leave empty for all files, or e.g. jpg, png, mp4',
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
                  ],
                ),
              ),
              const SizedBox(height: 12),

              // Starting point
              OrcCard(
                key: const Key('new_sync_start_mode_section'),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    _stepTitle(context, 'Starting point'),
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
                      onSelectionChanged: (s) => setState(() {
                        _startMode = s.first;
                      }),
                    ),
                  ],
                ),
              ),
              const SizedBox(height: 12),

              // Collapsible advanced options
              OrcCard(
                key: const Key('new_sync_more_options_section'),
                padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 4),
                child: ExpansionTile(
                  tilePadding: EdgeInsets.zero,
                  shape: const Border(),
                  collapsedShape: const Border(),
                  initiallyExpanded: _showMoreOptions,
                  onExpansionChanged: (v) => setState(() => _showMoreOptions = v),
                  title: const Text('More options'),
                  subtitle: Text(
                    '${_maxFileBytes == null ? "No size limit" : "Max ${formatBytes(_maxFileBytes!)}"} • ${_renamePolicyLabel(_renamePolicy)}',
                    style: Theme.of(context).textTheme.bodySmall,
                  ),
                  children: [
                    Divider(height: 16, color: t.borderSubtle),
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
                        onChanged: (v) => setState(() {
                          _maxFileBytes = v;
                        }),
                      ),
                    ),
                    Divider(height: 24, color: t.borderSubtle),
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
                          value: 'rename_existing',
                          label: Text('Rename'),
                        ),
                        ButtonSegment(
                          value: 'create_new_entry',
                          label: Text('Save copy'),
                        ),
                        ButtonSegment(
                          value: 'provenance_event_only',
                          label: Text('Track only'),
                        ),
                      ],
                      selected: {_renamePolicy},
                      onSelectionChanged: (s) => setState(() {
                        _renamePolicy = s.first;
                      }),
                    ),
                    Divider(height: 24, color: t.borderSubtle),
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
                      onSelectionChanged: (s) => setState(() {
                        _inviteExpiryDays = s.first;
                      }),
                    ),
                    const SizedBox(height: 12),
                  ],
                ),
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

  Widget _stepTitle(
    BuildContext context,
    String text, {
    double bottomPadding = 8,
  }) {
    return Padding(
      padding: EdgeInsets.only(bottom: bottomPadding),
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

  static String _renamePolicyLabel(String policy) => switch (policy) {
        'rename_existing' => 'Renames rename synced file',
        'create_new_entry' => 'Renamed files saved as new',
        'provenance_event_only' => 'Renames tracked only',
        _ => 'Renames rename synced file',
      };
}
