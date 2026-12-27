import 'dart:io';

import 'package:material_ui/material_ui.dart';

import '../l10n/l10n.dart';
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
  final bool initialOneTime;

  const NewSyncWizardScreen({
    super.key,
    required this.controller,
    this.initialPeerId,
    this.initialOneTime = false,
  });

  @override
  State<NewSyncWizardScreen> createState() => _NewSyncWizardScreenState();
}

class _NewSyncWizardScreenState extends State<NewSyncWizardScreen> {
  late bool _isOneTime;
  String? _selectedPeerId;
  String? _selectedCollectionId;
  SourceCollectionOverviewDto? _pickedCollectionInSession;
  final List<PickedFileResult> _selectedFiles = [];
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
    _isOneTime = widget.initialOneTime;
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
      if (!_isOneTime) {
        _titleCtrl.text = _resolvedFolderTitle(cols.first);
      }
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
          showAppSnack(
            context,
            ErrorTranslator.translate(e, l10n: context.l10n).detail,
            isError: true,
          );
        }
      }
      return;
    }

    if (pickerUnavailable && !Platform.isAndroid && mounted) {
      final l10n = context.l10n;
      final pathCtrl = TextEditingController();
      final labelCtrl = TextEditingController(
        text: l10n.wizardDefaultFolderLabel,
      );
      final ok = await showDialog<bool>(
        context: context,
        builder: (ctx) => AlertDialog(
          title: Text(l10n.wizardAddFolderTitle),
          content: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              TextField(
                controller: labelCtrl,
                decoration: InputDecoration(
                  labelText: l10n.wizardFolderLabel,
                  border: const OutlineInputBorder(),
                ),
              ),
              const SizedBox(height: 10),
              TextField(
                controller: pathCtrl,
                decoration: InputDecoration(
                  labelText: l10n.wizardFolderPath,
                  border: const OutlineInputBorder(),
                ),
              ),
            ],
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.of(ctx).pop(false),
              child: Text(l10n.commonCancel),
            ),
            FilledButton(
              onPressed: () => Navigator.of(ctx).pop(true),
              child: Text(l10n.commonAdd),
            ),
          ],
        ),
      );
      if (ok == true && pathCtrl.text.trim().isNotEmpty && mounted) {
        try {
          final col = await widget.controller.addSourceFolder(
            labelCtrl.text.trim().isEmpty
                ? l10n.commonFolder
                : labelCtrl.text.trim(),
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
            showAppSnack(
              context,
              ErrorTranslator.translate(e, l10n: context.l10n).detail,
              isError: true,
            );
          }
        }
      }
    }
  }

  void _updateAutoTitleForFiles() {
    if (_userEditedTitle) return;
    if (_selectedFiles.isEmpty) {
      _titleCtrl.text = '';
    } else if (_selectedFiles.length == 1) {
      _titleCtrl.text = _selectedFiles.first.displayName;
    } else {
      _titleCtrl.text = context.l10n.commonFileCount(_selectedFiles.length);
    }
  }

  Future<void> _pickFiles() async {
    List<PickedFileResult>? picked;
    var pickerUnavailable = false;
    try {
      picked = await widget.controller.platformIo.pickFiles();
    } on FolderPickerUnavailableException {
      pickerUnavailable = true;
    }
    if (!mounted) return;
    if (picked != null && picked.isNotEmpty) {
      setState(() {
        final existingPaths = _selectedFiles.map((f) => f.pathOrUri).toSet();
        for (final f in picked!) {
          if (existingPaths.add(f.pathOrUri)) {
            _selectedFiles.add(f);
          }
        }
        _updateAutoTitleForFiles();
      });
      return;
    }
    if (pickerUnavailable && !Platform.isAndroid && mounted) {
      final l10n = context.l10n;
      final pathCtrl = TextEditingController();
      final entered = await showDialog<String>(
        context: context,
        builder: (ctx) => AlertDialog(
          title: Text(l10n.wizardAddFileTitle),
          content: TextField(
            controller: pathCtrl,
            autofocus: true,
            decoration: InputDecoration(
              labelText: l10n.wizardFilePath,
              border: const OutlineInputBorder(),
            ),
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.of(ctx).pop(),
              child: Text(l10n.commonCancel),
            ),
            FilledButton(
              onPressed: () => Navigator.of(ctx).pop(pathCtrl.text.trim()),
              child: Text(l10n.commonAdd),
            ),
          ],
        ),
      );
      if (entered != null && entered.isNotEmpty && mounted) {
        final parts =
            entered.split(Platform.pathSeparator).where((p) => p.isNotEmpty).toList();
        final name = parts.isNotEmpty ? parts.last : entered;
        int? sizeBytes;
        try {
          sizeBytes = await File(entered).length();
        } catch (_) {}
        if (mounted) {
          setState(() {
            if (!_selectedFiles.any((f) => f.pathOrUri == entered)) {
              _selectedFiles.add(
                PickedFileResult(
                  pathOrUri: entered,
                  displayName: name,
                  sizeBytes: sizeBytes,
                ),
              );
              _updateAutoTitleForFiles();
            }
          });
        }
      }
    }
  }

  void _removeSelectedFile(int index) {
    setState(() {
      _selectedFiles.removeAt(index);
      _updateAutoTitleForFiles();
    });
  }

  Future<void> _submit() async {
    if (_selectedPeerId == null) return;
    if (_isOneTime) {
      if (_selectedFiles.isEmpty) return;
    } else if (_selectedCollectionId == null) {
      return;
    }
    setState(() => _submitting = true);
    final l10n = context.l10n;
    final peerId = _selectedPeerId!;
    final peerName = widget.controller.peerNameFor(peerId);
    final messenger = ScaffoldMessenger.of(context);
    final errorBg = Theme.of(context).colorScheme.error;
    try {
      if (_isOneTime) {
        final defaultLabel = _selectedFiles.length == 1
            ? _selectedFiles.first.displayName
            : l10n.commonFileCount(_selectedFiles.length);
        final title =
            _titleCtrl.text.trim().isEmpty ? defaultLabel : _titleCtrl.text.trim();
        final result = await widget.controller.proposeOneTimeSend(
          targetDeviceId: peerId,
          label: title,
          files: _selectedFiles
              .map(
                (f) => PinnedSourceFileInputDto(
                  sourceUriOrPath: f.pathOrUri,
                  displayName: f.displayName,
                ),
              )
              .toList(growable: false),
          inviteExpiry: Duration(days: _inviteExpiryDays),
        );
        if (mounted) {
          Navigator.of(context).pop(true);
          if (result.deliveredToPeer) {
            messenger
              ..hideCurrentSnackBar()
              ..showSnackBar(
                SnackBar(
                  content: Text(l10n.wizardSentOneTime(title, peerName)),
                  behavior: SnackBarBehavior.floating,
                ),
              );
          } else {
            final friendly = ErrorTranslator.translate(
              result.deliveryError ?? l10n.errorDeviceUnreachable,
              peerName: peerName,
              l10n: l10n,
            );
            messenger
              ..hideCurrentSnackBar()
              ..showSnackBar(
                SnackBar(
                  content: Text(
                    l10n.wizardSavedOneTimeOffline(
                      title,
                      peerName,
                      friendly.detail,
                    ),
                  ),
                  behavior: SnackBarBehavior.floating,
                  backgroundColor: errorBg,
                ),
              );
          }
        }
        return;
      }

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
                content: Text(l10n.wizardSentInvite(title, peerName)),
                behavior: SnackBarBehavior.floating,
              ),
            );
        } else {
          final friendly = ErrorTranslator.translate(
            result.deliveryError ?? l10n.errorDeviceUnreachable,
            peerName: peerName,
            l10n: l10n,
          );
          messenger
            ..hideCurrentSnackBar()
            ..showSnackBar(
              SnackBar(
                content: Text(
                  l10n.wizardSavedSyncOffline(
                    title,
                    peerName,
                    friendly.detail,
                  ),
                ),
                behavior: SnackBarBehavior.floating,
                backgroundColor: errorBg,
              ),
            );
        }
      }
    } catch (e) {
      if (mounted) {
        final friendly =
            ErrorTranslator.translate(e, peerName: peerName, l10n: l10n);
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
    final overlapCheck = (!_isOneTime &&
            _selectedPeerId != null &&
            selectedCol?.localPath != null &&
            selectedCol!.localPath!.trim().isNotEmpty)
        ? widget.controller.checkFolderOverlap(
            folderPath: selectedCol.localPath!,
            peerDeviceId: _selectedPeerId!,
            isSending: true,
          )
        : const FolderOverlapCheckResult.none();
    final canSubmit = _isOneTime
        ? (_selectedPeerId != null && _selectedFiles.isNotEmpty && !_submitting)
        : (_selectedPeerId != null &&
            _selectedCollectionId != null &&
            !_submitting &&
            !overlapCheck.isBlockingConflict);
    final totalSelectedBytes = _selectedFiles.fold<int>(
      0,
      (sum, f) => sum + (f.sizeBytes ?? 0),
    );
    final hasAnyFileSize = _selectedFiles.any((f) => f.sizeBytes != null);

    final l10n = context.l10n;
    final t = context.orc;
    return Scaffold(
      appBar: AppBar(
        title: Text(
          _isOneTime ? l10n.wizardTitleOneTime : l10n.wizardTitleContinuous,
        ),
      ),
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
              // Mode toggle: Continuous Sync vs Send Once
              OrcCard(
                key: const Key('new_sync_mode_section'),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    OrcSegmentedControl<bool>(
                      key: const Key('new_sync_mode_control'),
                      expand: true,
                      selected: _isOneTime,
                      onChanged: (next) {
                        if (next == _isOneTime) return;
                        setState(() {
                          _isOneTime = next;
                          _submitOverlapError = null;
                          if (!_userEditedTitle) {
                            if (_isOneTime) {
                              _updateAutoTitleForFiles();
                            } else if (selectedCol != null) {
                              _titleCtrl.text = _resolvedFolderTitle(selectedCol);
                            } else {
                              _titleCtrl.text = '';
                            }
                          }
                        });
                      },
                      options: [
                        OrcSegmentOption(
                          key: const Key('new_sync_mode_continuous'),
                          value: false,
                          label: l10n.wizardModeContinuous,
                        ),
                        OrcSegmentOption(
                          key: const Key('new_sync_mode_one_time'),
                          value: true,
                          label: l10n.wizardModeOneTime,
                        ),
                      ],
                    ),
                    const SizedBox(height: 8),
                    Text(
                      _isOneTime
                          ? l10n.wizardModeOneTimeHint
                          : l10n.wizardModeContinuousHint,
                      style: TextStyle(
                        fontSize: 12.5,
                        color: t.textSecondary,
                      ),
                    ),
                  ],
                ),
              ),
              const SizedBox(height: 12),

              // Target device
              OrcCard(
                key: const Key('new_sync_device_section'),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    _stepTitle(context, l10n.wizardSectionDevice),
                    if (peers.isEmpty)
                      ListTile(
                        contentPadding: EdgeInsets.zero,
                        leading: const Icon(Icons.devices_outlined),
                        title: Text(l10n.devicesEmptyTitle),
                        subtitle: Text(l10n.wizardNoPeersSub),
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
                          child: Text(l10n.commonPair),
                        ),
                      )
                    else
                      Wrap(
                        spacing: 8,
                        runSpacing: 8,
                        children: [
                          for (final p in peers)
                            ChoiceChip(
                              showCheckmark: false,
                              avatar: Icon(
                                Icons.devices_outlined,
                                size: 16,
                                color: _selectedPeerId == p.deviceId
                                    ? t.oliveOn
                                    : t.textSecondary,
                              ),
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

              if (_isOneTime) ...[
                // Selected files for one-time transfer
                OrcCard(
                  key: const Key('new_sync_pinned_files_section'),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Row(
                        mainAxisAlignment: MainAxisAlignment.spaceBetween,
                        children: [
                          _stepTitle(
                            context,
                            l10n.wizardSectionFiles,
                            bottomPadding: 0,
                          ),
                          TextButton.icon(
                            key: const Key('pick_one_time_files_button'),
                            onPressed: _pickFiles,
                            icon: const Icon(Icons.attach_file, size: 18),
                            label: Text(
                              _selectedFiles.isEmpty
                                  ? l10n.wizardChooseFiles
                                  : l10n.wizardAddMore,
                            ),
                          ),
                        ],
                      ),
                      const SizedBox(height: 8),
                      if (_selectedFiles.isEmpty)
                        ListTile(
                          contentPadding: EdgeInsets.zero,
                          leading: const Icon(Icons.insert_drive_file_outlined),
                          title: Text(l10n.wizardNoFilesTitle),
                          subtitle: Text(l10n.wizardNoFilesSub),
                          trailing: FilledButton.tonal(
                            onPressed: _pickFiles,
                            child: Text(l10n.commonChoose),
                          ),
                        )
                      else ...[
                        for (var i = 0; i < _selectedFiles.length; i++) ...[
                          if (i > 0) Divider(height: 12, color: t.borderSubtle),
                          Row(
                            children: [
                              Icon(
                                Icons.insert_drive_file_outlined,
                                size: 18,
                                color: t.amberText,
                              ),
                              const SizedBox(width: 10),
                              Expanded(
                                child: Column(
                                  crossAxisAlignment: CrossAxisAlignment.start,
                                  children: [
                                    Text(
                                      _selectedFiles[i].displayName,
                                      maxLines: 1,
                                      overflow: TextOverflow.ellipsis,
                                      style: TextStyle(
                                        fontWeight: FontWeight.w600,
                                        fontSize: 13.5,
                                        color: t.textPrimary,
                                      ),
                                    ),
                                    if (_selectedFiles[i].sizeBytes != null)
                                      Text(
                                        formatBytes(_selectedFiles[i].sizeBytes!),
                                        style: OrcTypography.mono(
                                          fontSize: 11.5,
                                          color: t.textSecondary,
                                        ),
                                      ),
                                  ],
                                ),
                              ),
                              IconButton(
                                key: Key('remove_one_time_file_$i'),
                                tooltip: l10n.wizardRemoveFile,
                                icon: const Icon(Icons.close, size: 18),
                                onPressed: () => _removeSelectedFile(i),
                              ),
                            ],
                          ),
                        ],
                        const SizedBox(height: 10),
                        OrcWell(
                          child: Row(
                            children: [
                              Icon(
                                Icons.inventory_2_outlined,
                                size: 14,
                                color: t.textMuted,
                              ),
                              const SizedBox(width: 6),
                              Text(
                                hasAnyFileSize
                                    ? '${l10n.commonFileCount(_selectedFiles.length)} • ${formatBytes(totalSelectedBytes)}'
                                    : l10n.wizardFilesSelected(
                                        l10n.commonFileCount(
                                          _selectedFiles.length,
                                        ),
                                      ),
                                style: OrcTypography.mono(
                                  fontSize: 11.5,
                                  color: t.textSecondary,
                                ),
                              ),
                            ],
                          ),
                        ),
                      ],
                    ],
                  ),
                ),
                const SizedBox(height: 12),

                // Optional transfer name
                OrcCard(
                  key: const Key('new_sync_name_section'),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      _stepTitle(context, l10n.wizardSectionTransferName),
                      TextField(
                        key: const Key('new_sync_name_field'),
                        controller: _titleCtrl,
                        onChanged: (val) {
                          _userEditedTitle = val.trim().isNotEmpty;
                        },
                        decoration: InputDecoration(
                          labelText: l10n.wizardTransferNameLabel,
                          hintText: l10n.wizardTransferNameHint,
                          border: const OutlineInputBorder(),
                        ),
                      ),
                    ],
                  ),
                ),
              ] else ...[
              // Source folder
              OrcCard(
                key: const Key('new_sync_folder_section'),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(
                      mainAxisAlignment: MainAxisAlignment.spaceBetween,
                      children: [
                        _stepTitle(
                          context,
                          l10n.wizardSectionFolder,
                          bottomPadding: 0,
                        ),
                        TextButton.icon(
                          onPressed: _pickNewFolder,
                          icon: const Icon(Icons.add, size: 18),
                          label: Text(l10n.wizardPickFolder),
                        ),
                      ],
                    ),
                    const SizedBox(height: 8),
                    if (cols.isEmpty)
                      ListTile(
                        contentPadding: EdgeInsets.zero,
                        leading: const Icon(Icons.folder_outlined),
                        title: Text(l10n.wizardNoFoldersTitle),
                        subtitle: Text(l10n.wizardNoFoldersSub),
                        trailing: FilledButton.tonal(
                          onPressed: _pickNewFolder,
                          child: Text(l10n.commonChoose),
                        ),
                      )
                    else
                      Wrap(
                        spacing: 8,
                        runSpacing: 8,
                        children: [
                          for (var i = 0; i < cols.length; i++)
                            ChoiceChip(
                              showCheckmark: false,
                              avatar: Icon(
                                Icons.folder_outlined,
                                size: 16,
                                color: _selectedCollectionId ==
                                        cols[i].collectionId
                                    ? t.oliveOn
                                    : t.textSecondary,
                              ),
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
                    _stepTitle(context, l10n.wizardSectionSyncName),
                    TextField(
                      key: const Key('new_sync_name_field'),
                      controller: _titleCtrl,
                      onChanged: (val) {
                        _userEditedTitle = val.trim().isNotEmpty;
                      },
                      decoration: InputDecoration(
                        labelText: l10n.wizardSectionSyncName,
                        hintText: l10n.wizardSyncNameHint,
                        border: const OutlineInputBorder(),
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
                    _stepTitle(context, l10n.wizardSectionWhichFiles),
                    Wrap(
                      spacing: 8,
                      runSpacing: 8,
                      children: [
                        for (final s in extSuggestions)
                          ChoiceChip(
                            label: Text(
                              s.sourceLabel != null
                                  ? '${_localizedExtSuggestionLabel(l10n, s)} (${s.sourceLabel})'
                                  : _localizedExtSuggestionLabel(l10n, s),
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
                      decoration: InputDecoration(
                        labelText: l10n.wizardCustomExtLabel,
                        hintText: l10n.wizardCustomExtHint,
                        isDense: true,
                        border: const OutlineInputBorder(),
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
                    _stepTitle(context, l10n.wizardSectionStartingPoint),
                    SegmentedButton<String>(
                      segments: [
                        ButtonSegment(
                          value: 'include_existing',
                          label: Text(l10n.wizardIncludeExisting),
                        ),
                        ButtonSegment(
                          value: 'from_activation',
                          label: Text(l10n.wizardNewOnly),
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
                  title: Text(l10n.commonMoreOptions),
                  subtitle: Text(
                    '${_maxFileBytes == null ? l10n.sizeLimitNoLimit : l10n.sizeLimitMax(formatBytes(_maxFileBytes!))} • ${_renamePolicyLabel(l10n, _renamePolicy)}',
                    style: Theme.of(context).textTheme.bodySmall,
                  ),
                  children: [
                    Divider(height: 16, color: t.borderSubtle),
                    Align(
                      alignment: Alignment.centerLeft,
                      child: Text(
                        l10n.incomingMaxAcceptedSize,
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
                        l10n.wizardWhenRenamed,
                        style: Theme.of(context).textTheme.labelLarge,
                      ),
                    ),
                    const SizedBox(height: 8),
                    SegmentedButton<String>(
                      segments: [
                        ButtonSegment(
                          value: 'rename_existing',
                          label: Text(l10n.wizardRenameUpdate),
                        ),
                        ButtonSegment(
                          value: 'create_new_entry',
                          label: Text(l10n.wizardRenameCopy),
                        ),
                        ButtonSegment(
                          value: 'provenance_event_only',
                          label: Text(l10n.wizardRenameKeep),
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
                        l10n.wizardExpiresIn,
                        style: Theme.of(context).textTheme.labelLarge,
                      ),
                    ),
                    const SizedBox(height: 8),
                    SegmentedButton<int>(
                      segments: [
                        ButtonSegment(value: 1, label: Text(l10n.wizardExpires24h)),
                        ButtonSegment(value: 7, label: Text(l10n.wizardExpires7d)),
                        ButtonSegment(value: 30, label: Text(l10n.wizardExpires30d)),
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
              ],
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
                label: Text(
                  _isOneTime ? l10n.wizardTitleOneTime : l10n.wizardSendInvite,
                ),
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

  static String _localizedExtSuggestionLabel(
    AppLocalizations l10n,
    SuggestionEntry<List<String>> s,
  ) {
    if (!s.isBuiltIn) return s.label;
    return switch (s.key) {
      '' => l10n.commonAllFiles,
      'heic,jpeg,jpg,mov,mp4,png,webp' => l10n.suggestionPhotosVideos,
      'doc,docx,md,pdf,txt' => l10n.suggestionDocuments,
      _ => s.label,
    };
  }

  static String _renamePolicyLabel(AppLocalizations l10n, String policy) =>
      switch (policy) {
        'rename_existing' => l10n.wizardRenameSummaryUpdate,
        'create_new_entry' => l10n.wizardRenameSummaryCopy,
        'provenance_event_only' => l10n.wizardRenameSummaryKeep,
        _ => l10n.wizardRenameSummaryUpdate,
      };
}
