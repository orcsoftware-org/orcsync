import 'dart:io';

import 'package:material_ui/material_ui.dart';

import '../models/orcsync_models.dart';
import '../services/platform_io_service.dart';
import '../state/app_controller.dart';
import '../utils/folder_display_utils.dart';
import '../widgets/collision_policy_picker.dart';
import '../widgets/common_widgets.dart';
import '../widgets/migration_status_widgets.dart';
import 'approve_contract_screen.dart';
import 'preset_editor_screen.dart';

class ContractDetailScreen extends StatelessWidget {
  final AppController controller;
  final String contractKey;
  final VoidCallback onOpenLogs;

  const ContractDetailScreen({
    super.key,
    required this.controller,
    required this.contractKey,
    required this.onOpenLogs,
  });

  ContractModel? _findContract() {
    for (final c in controller.contracts) {
      if (c.key == contractKey) return c;
    }
    return null;
  }

  Future<void> _editAlias(BuildContext context, ContractModel contract) async {
    final ctrl = TextEditingController(text: contract.localAlias ?? '');
    final result = await showDialog<String>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Edit Sync Alias'),
        content: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              'Give "${contract.rawMappingLabel}" a local nickname on this device (leave empty to reset).',
              style: Theme.of(ctx).textTheme.bodySmall,
            ),
            const SizedBox(height: 12),
            TextField(
              key: const Key('contract_alias_text_field'),
              controller: ctrl,
              autofocus: true,
              maxLength: 64,
              decoration: InputDecoration(
                labelText: 'Custom alias',
                hintText: contract.rawMappingLabel,
                border: const OutlineInputBorder(),
              ),
            ),
          ],
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(),
            child: const Text('Cancel'),
          ),
          FilledButton(
            key: const Key('contract_alias_save_button'),
            onPressed: () => Navigator.of(ctx).pop(ctrl.text.trim()),
            child: const Text('Save Alias'),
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
              ? 'Sync renamed to "$saved"'
              : 'Sync alias cleared — using "${contract.rawMappingLabel}"',
        );
      }
    } catch (e) {
      if (context.mounted) {
        showAppSnack(context, ErrorTranslator.translate(e).detail, isError: true);
      }
    }
  }

  Future<void> _confirmRevoke(BuildContext context, ContractModel contract) async {
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Stop this sync permanently?'),
        content: const Text(
          'Stopping (revoking) a sync rule is permanent for this revision and notifies the paired device. Previously saved files are never deleted.',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(false),
            child: const Text('Cancel'),
          ),
          FilledButton(
            style: FilledButton.styleFrom(
              backgroundColor: Theme.of(ctx).colorScheme.error,
            ),
            onPressed: () => Navigator.of(ctx).pop(true),
            child: const Text('Stop Permanently'),
          ),
        ],
      ),
    );
    if (confirmed == true && context.mounted) {
      try {
        await controller.revokeContract(contract);
        if (context.mounted) {
          showAppSnack(context, 'Sync stopped permanently');
        }
      } catch (e) {
        if (context.mounted) {
          showAppSnack(context, ErrorTranslator.translate(e).detail, isError: true);
        }
      }
    }
  }

  Future<void> _confirmDelete(BuildContext context, ContractModel contract) async {
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Delete this sync?'),
        content: Text(
          'Remove "${contract.mappingLabel}" from this device? Previously saved files are never deleted.',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(false),
            child: const Text('Cancel'),
          ),
          FilledButton(
            style: FilledButton.styleFrom(
              backgroundColor: Theme.of(ctx).colorScheme.error,
            ),
            onPressed: () => Navigator.of(ctx).pop(true),
            child: const Text('Delete'),
          ),
        ],
      ),
    );
    if (confirmed == true && context.mounted) {
      try {
        await controller.deleteContract(contract);
        if (context.mounted) {
          showAppSnack(context, 'Deleted "${contract.mappingLabel}"');
          Navigator.of(context).pop();
        }
      } catch (e) {
        if (context.mounted) {
          showAppSnack(context, ErrorTranslator.translate(e).detail, isError: true);
        }
      }
    }
  }

  Future<void> _changeArchiveRoot(BuildContext context, ContractModel contract) async {
    PickedFolderResult? picked;
    var pickerUnavailable = false;
    try {
      picked = await controller.platformIo.pickFolder(writable: true);
    } on SafWritePermissionDeniedException catch (e) {
      if (context.mounted) {
        showAppSnack(context, e.message, isError: true);
      }
      return;
    } on FolderPickerUnavailableException {
      pickerUnavailable = true;
    }
    String? nextRoot;
    if (picked != null && picked.pathOrUri.trim().isNotEmpty) {
      nextRoot = picked.pathOrUri.trim();
    } else if (pickerUnavailable && !Platform.isAndroid && context.mounted) {
      final ctrl = TextEditingController(text: contract.localTargetArchiveRoot ?? '');
      final knownDests = controller.saveDestinationOptions(
        currentDestination: contract.localTargetArchiveRoot,
      );
      nextRoot = await showDialog<String>(
        context: context,
        builder: (ctx) => StatefulBuilder(
          builder: (ctx, setDialogState) => AlertDialog(
            title: const Text('Destination Folder for This Sync'),
            content: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                if (knownDests.isNotEmpty) ...[
                  Wrap(
                    spacing: 8,
                    runSpacing: 6,
                    children: [
                      for (final opt in knownDests)
                        ActionChip(
                          avatar: const Icon(Icons.folder_outlined, size: 16),
                          label: Text(opt.displayName),
                          onPressed: () {
                            setDialogState(() => ctrl.text = opt.path);
                          },
                        ),
                    ],
                  ),
                  const SizedBox(height: 12),
                ],
                TextField(
                  controller: ctrl,
                  autofocus: true,
                  decoration: InputDecoration(
                    labelText: 'Destination folder (leave empty for default)',
                    hintText: Platform.isWindows
                        ? r'C:\Users\you\ORCSync\Camera'
                        : '/home/user/ORCSync/Camera',
                    border: const OutlineInputBorder(),
                  ),
                ),
              ],
            ),
            actions: [
              TextButton(
                onPressed: () => Navigator.of(ctx).pop(),
                child: const Text('Cancel'),
              ),
              FilledButton(
                onPressed: () => Navigator.of(ctx).pop(ctrl.text.trim()),
                child: const Text('Save'),
              ),
            ],
          ),
        ),
      );
    }

    if (nextRoot != null && context.mounted) {
      try {
        final mig = await controller.updateContractArchiveRoot(contract, nextRoot);
        if (context.mounted) {
          showAppSnack(context, _postSaveMigrationMessage(mig, nextRoot: nextRoot));
        }
      } catch (e) {
        if (context.mounted) {
          showAppSnack(context, ErrorTranslator.translate(e).detail, isError: true);
        }
      }
    }
  }

  String _postSaveMigrationMessage(
    ContractMigrationStatusModel? mig, {
    String? nextRoot,
  }) {
    if (mig != null && (mig.isActive || mig.isOutOfSync)) {
      return 'Folder is out of sync — moving saved files to the new location…';
    }
    if (mig != null && mig.hasMissing) {
      final missing = mig.job?.missingCount ?? 0;
      return "Couldn't find all files locally — $missing not found in previous folders";
    }
    if (nextRoot != null) {
      return nextRoot.isEmpty
          ? 'Using default received folder for future files'
          : 'Updated destination folder for future files';
    }
    return 'Updated destination & organization rules for future files';
  }

  Future<void> _confirmAndRequestRefresh(
    BuildContext context,
    ContractModel contract,
    String peerName,
    int missingCount,
  ) async {
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text('Request Refresh from $peerName?'),
        content: Text(
          '$missingCount saved ${missingCount == 1 ? "file was" : "files were"} not found locally. '
          'ORCSync can ask $peerName to re-transfer only those missing files into your current destination folder. '
          'If $peerName is offline right now, it will start automatically when it reconnects to Wi-Fi.',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(false),
            child: const Text('Cancel'),
          ),
          FilledButton(
            onPressed: () => Navigator.of(ctx).pop(true),
            child: const Text('Request Refresh'),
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
            showAppSnack(context, 'Refresh request sent to $peerName');
          } else if (req.status == 'queued_for_peer') {
            showAppSnack(
              context,
              'Refresh queued — $peerName will send missing files when it reconnects',
            );
          } else if (req.availableOnSender == 0) {
            showAppSnack(
              context,
              'No missing files are still available unchanged on $peerName',
            );
          } else {
            showAppSnack(
              context,
              'Refreshing ${req.availableOnSender} of ${req.totalRequested} missing files from $peerName…',
            );
          }
        }
      } catch (e) {
        if (context.mounted) {
          showAppSnack(context, ErrorTranslator.translate(e, peerName: peerName).detail,
              isError: true);
        }
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: controller,
      builder: (context, _) {
        final contract = _findContract();
        if (contract == null) {
          return Scaffold(
            appBar: AppBar(title: const Text('Sync Details')),
            body: const EmptyStateView(
              icon: Icons.sync_disabled,
              title: 'Sync not found',
              subtitle: 'This sync rule is no longer present.',
            ),
          );
        }

        final isSending = contract.isSourceFor(controller.myDeviceId);
        final isSyncing = controller.syncingContractKeys.contains(contract.key);
        final activeTransfer = controller.activeTransfersByContractKey[contract.key];
        final peerName = isSending
            ? controller.peerNameFor(contract.targetDeviceId)
            : controller.peerNameFor(contract.sourceDeviceId);
        final scheme = Theme.of(context).colorScheme;

        return Scaffold(
          appBar: AppBar(
            title: Text(contract.mappingLabel),
            actions: [
              IconButton(
                key: const Key('contract_edit_alias_button'),
                tooltip: contract.hasCustomAlias ? 'Edit Sync Alias' : 'Rename Sync',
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
                  16,
                  16,
                  scrollBottomPadding(context),
                ),
                children: [
                  Card(
                    child: Padding(
                      padding: const EdgeInsets.all(16),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Row(
                            mainAxisAlignment: MainAxisAlignment.spaceBetween,
                            children: [
                              Text(
                                isSending ? 'Sending to $peerName' : 'Receiving from $peerName',
                                style: Theme.of(context).textTheme.titleMedium?.copyWith(
                                      fontWeight: FontWeight.w600,
                                    ),
                              ),
                              StatusPill.forContractState(
                                contract.state,
                                readyToActivate: contract.targetApprovedReadyToConfirm,
                              ),
                            ],
                          ),
                          if (contract.hasCustomAlias) ...[
                            const SizedBox(height: 4),
                            Text(
                              'Original name: ${contract.rawMappingLabel}',
                              style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                    color: scheme.onSurfaceVariant,
                                  ),
                            ),
                          ],
                          if (contract.progress != null) ...[
                            const SizedBox(height: 12),
                            Text(
                              '${contract.progress!.committedCount} files synced • '
                              '${contract.progress!.pendingCount + contract.progress!.inFlightCount} pending',
                              style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                                    color: scheme.primary,
                                    fontWeight: FontWeight.w600,
                                  ),
                            ),
                          ],
                          if (activeTransfer != null) ...[
                            const SizedBox(height: 12),
                            LiveBatchProgressView(transfer: activeTransfer),
                          ],
                          const SizedBox(height: 16),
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
                                              showAppSnack(
                                                context,
                                                res.deliveriesCommitted == 0
                                                    ? 'Already up to date'
                                                    : 'Synced ${res.deliveriesCommitted} files',
                                              );
                                            }
                                          } catch (e) {
                                            if (context.mounted) {
                                              showAppSnack(
                                                context,
                                                ErrorTranslator.translate(e, peerName: peerName)
                                                    .detail,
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
                                  label: const Text('Sync Now'),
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
                                          ErrorTranslator.translate(e).detail,
                                          isError: true,
                                        );
                                      }
                                    }
                                  },
                                  icon: const Icon(Icons.pause),
                                  label: const Text('Pause'),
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
                                          ErrorTranslator.translate(e).detail,
                                          isError: true,
                                        );
                                      }
                                    }
                                  },
                                  icon: const Icon(Icons.play_arrow),
                                  label: const Text('Resume'),
                                ),
                              if (isSending &&
                                  contract.state == 'proposed' &&
                                  !contract.targetApprovedReadyToConfirm)
                                FilledButton.tonalIcon(
                                  key: const Key('resend_invite_button'),
                                  onPressed: () async {
                                    try {
                                      await controller.resendProposal(contract);
                                      if (context.mounted) {
                                        showAppSnack(
                                          context,
                                          'Sent sync invite to $peerName',
                                        );
                                      }
                                    } catch (e) {
                                      if (context.mounted) {
                                        showAppSnack(
                                          context,
                                          ErrorTranslator.translate(e, peerName: peerName)
                                              .detail,
                                          isError: true,
                                        );
                                      }
                                    }
                                  },
                                  icon: const Icon(Icons.send_outlined),
                                  label: const Text('Resend Invite'),
                                ),
                              if (!isSending && contract.state == 'proposed')
                                FilledButton.icon(
                                  onPressed: () {
                                    Navigator.of(context).push(
                                      MaterialPageRoute<void>(
                                        builder: (_) => ApproveContractScreen(
                                          controller: controller,
                                          contract: contract,
                                        ),
                                      ),
                                    );
                                  },
                                  icon: const Icon(Icons.rate_review_outlined),
                                  label: const Text('Review & Approve'),
                                ),
                              if (isSending &&
                                  (contract.state == 'needs_confirmation' ||
                                      (contract.state == 'proposed' &&
                                          contract.targetApprovedReadyToConfirm)))
                                FilledButton.icon(
                                  onPressed: () async {
                                    try {
                                      final res = await controller.confirmAndActivateSync(contract);
                                      if (context.mounted) {
                                        if (res.confirmedOnPeer) {
                                          showAppSnack(context, 'Sync activated!');
                                        } else {
                                          showAppSnack(
                                            context,
                                            'Sync activated locally, but $peerName couldn\'t be reached to confirm.',
                                            isError: true,
                                          );
                                        }
                                      }
                                    } catch (e) {
                                      if (context.mounted) {
                                        showAppSnack(
                                          context,
                                          ErrorTranslator.translate(e, peerName: peerName).detail,
                                          isError: true,
                                        );
                                      }
                                    }
                                  },
                                  icon: const Icon(Icons.verified_outlined),
                                  label: const Text('Confirm & Activate'),
                                ),
                            ],
                          ),
                        ],
                      ),
                    ),
                  ),
                  const SizedBox(height: 12),
                  Card(
                    child: Column(
                      children: [
                        ListTile(
                          title: const Text('File types'),
                          subtitle: Text(
                            contract.includeExtensions.isEmpty
                                ? 'All files'
                                : contract.includeExtensions.join(', '),
                          ),
                        ),
                        const Divider(height: 1),
                        ListTile(
                          title: const Text('Starting point'),
                          subtitle: Text(
                            contract.selectionStartMode == 'from_activation'
                                ? 'New files only'
                                : 'Existing & new files',
                          ),
                        ),
                        if (!isSending) ...[
                          const Divider(height: 1),
                          Builder(
                            builder: (context) {
                              final rawTarget = contract.localTargetArchiveRoot ??
                                  controller.diagnostics?.archiveDir ??
                                  '';
                              final isAppPrivate = isAppPrivateAndroidPath(rawTarget);
                              final displayTarget = rawTarget.isEmpty
                                  ? 'Default received folder'
                                  : (contract.localTargetArchiveRoot != null
                                      ? formatReadableFolderPath(rawTarget)
                                      : '${formatReadableFolderPath(rawTarget)} (default)');
                              return Column(
                                children: [
                                  ListTile(
                                    title: const Text('Save to (Destination folder)'),
                                    subtitle: Text(displayTarget),
                                    trailing: Row(
                                      mainAxisSize: MainAxisSize.min,
                                      children: [
                                        if (rawTarget.isNotEmpty)
                                          IconButton(
                                            tooltip: 'Open folder in file explorer',
                                            icon: const Icon(Icons.folder_open_outlined),
                                            onPressed: () async {
                                              final outcome = await controller
                                                  .openFolderInExplorerDetailed(rawTarget);
                                              if (!context.mounted ||
                                                  outcome == OpenFolderOutcome.opened) {
                                                return;
                                              }
                                              if (outcome ==
                                                  OpenFolderOutcome.appPrivateInaccessible) {
                                                final move = await showDialog<bool>(
                                                  context: context,
                                                  builder: (ctx) => AlertDialog(
                                                    title: const Text('Saved in App-Private Storage'),
                                                    content: const Text(
                                                      'Android file managers cannot browse app-private storage. '
                                                      'Move this sync to a shared folder (such as Download/ORCSync) to open and view your files directly.',
                                                    ),
                                                    actions: [
                                                      TextButton(
                                                        onPressed: () =>
                                                            Navigator.of(ctx).pop(false),
                                                        child: const Text('Cancel'),
                                                      ),
                                                      FilledButton(
                                                        onPressed: () =>
                                                            Navigator.of(ctx).pop(true),
                                                        child: const Text('Move to Shared Folder'),
                                                      ),
                                                    ],
                                                  ),
                                                );
                                                if (move == true && context.mounted) {
                                                  await _changeArchiveRoot(context, contract);
                                                }
                                              } else {
                                                showAppSnack(
                                                  context,
                                                  'Could not open folder in your file manager ($displayTarget)',
                                                  isError: true,
                                                );
                                              }
                                            },
                                          ),
                                        TextButton(
                                          key: const Key('contract_detail_change_dest_button'),
                                          onPressed: () => _changeArchiveRoot(context, contract),
                                          child: const Text('Change'),
                                        ),
                                      ],
                                    ),
                                  ),
                                  if (isAppPrivate)
                                    Padding(
                                      padding: const EdgeInsets.fromLTRB(16, 0, 16, 12),
                                      child: Container(
                                        key: const Key('app_private_storage_notice'),
                                        width: double.infinity,
                                        padding: const EdgeInsets.all(10),
                                        decoration: BoxDecoration(
                                          color: const Color(0xFFD97706).withValues(alpha: 0.12),
                                          borderRadius: BorderRadius.circular(10),
                                        ),
                                        child: Row(
                                          children: [
                                            const Icon(
                                              Icons.visibility_off_outlined,
                                              size: 18,
                                              color: Color(0xFFD97706),
                                            ),
                                            const SizedBox(width: 8),
                                            const Expanded(
                                              child: Text(
                                                'Saved in app-private storage (hidden from file managers).',
                                                style: TextStyle(fontSize: 12),
                                              ),
                                            ),
                                            const SizedBox(width: 8),
                                            FilledButton.tonal(
                                              key: const Key('move_to_shared_folder_button'),
                                              onPressed: () =>
                                                  _changeArchiveRoot(context, contract),
                                              child: const Text('Move to Shared Folder'),
                                            ),
                                          ],
                                        ),
                                      ),
                                    ),
                                ],
                              );
                            },
                          ),
                          const Divider(height: 1),
                          ListTile(
                            title: const Text('Organization layout (private)'),
                            subtitle: Text(
                              contract.routingTemplate ?? '{rel_dir}/{filename}',
                              style: const TextStyle(fontFamily: 'monospace'),
                            ),
                            trailing: TextButton(
                              onPressed: () async {
                                final res = await Navigator.of(context).push<PresetEditorResult>(
                                  MaterialPageRoute<PresetEditorResult>(
                                    builder: (_) => PresetEditorScreen(
                                      controller: controller,
                                      mode: PresetEditorMode.editContractLocalPolicy,
                                      initialDestinationRoot: contract.localTargetArchiveRoot,
                                      initialTemplate: contract.routingTemplate,
                                      initialTimezone: contract.calendarTimezone,
                                      initialFallbackTemplate: contract.fallbackTemplate,
                                      samplePeerName: peerName,
                                      samplePeerId: contract.sourceDeviceId,
                                      sampleSyncName: contract.mappingLabel,
                                      sampleSyncId: contract.contractId,
                                    ),
                                  ),
                                );
                                if (res != null && context.mounted) {
                                  try {
                                    final mig = await controller.updateContractLocalPolicy(
                                      contract: contract,
                                      destinationRoot:
                                          res.destinationCleared ? '' : res.destinationRoot,
                                      presetId: res.savedPreset?.presetId,
                                      routingTemplate: res.template,
                                      calendarTimezone: res.calendarTimezone,
                                      fallbackTemplate: res.fallbackTemplate,
                                    );
                                    if (context.mounted) {
                                      showAppSnack(context, _postSaveMigrationMessage(mig));
                                    }
                                  } catch (e) {
                                    if (context.mounted) {
                                      showAppSnack(
                                        context,
                                        ErrorTranslator.translate(e).detail,
                                        isError: true,
                                      );
                                    }
                                  }
                                }
                              },
                              child: const Text('Edit Rules'),
                            ),
                          ),
                          const Divider(height: 1),
                          Padding(
                            padding: const EdgeInsets.fromLTRB(16, 12, 16, 12),
                            child: CollisionPolicyPicker(
                              compact: true,
                              value: contract.localPolicy?.collisionPolicy ??
                                  CollisionPolicyDto.replace,
                              onChanged: (next) async {
                                try {
                                  await controller.updateContractLocalPolicy(
                                    contract: contract,
                                    collisionPolicy: next,
                                  );
                                  if (context.mounted) {
                                    showAppSnack(
                                      context,
                                      'Updated file conflict rule: ${CollisionPolicyPicker.shortLabelFor(next)}',
                                    );
                                  }
                                } catch (e) {
                                  if (context.mounted) {
                                    showAppSnack(
                                      context,
                                      ErrorTranslator.translate(e).detail,
                                      isError: true,
                                    );
                                  }
                                }
                              },
                            ),
                          ),
                          const Divider(height: 1),
                          SwitchListTile(
                            title: const Text('Share layout preview with sender'),
                            subtitle: const Text(
                              'Off by default. Lets the sender view a preview of your layout.',
                            ),
                            value: contract.localPolicy?.shareLayoutPreviewWithSender ?? false,
                            onChanged: (v) async {
                              try {
                                await controller.updateContractLocalPolicy(
                                  contract: contract,
                                  shareLayoutPreviewWithSender: v,
                                );
                              } catch (e) {
                                if (context.mounted) {
                                  showAppSnack(
                                    context,
                                    ErrorTranslator.translate(e).detail,
                                    isError: true,
                                  );
                                }
                              }
                            },
                          ),
                        ] else ...[
                          const Divider(height: 1),
                          ListTile(
                            leading: Icon(
                              contract.sharedLayoutPreview != null
                                  ? Icons.visibility_outlined
                                  : Icons.lock_outline,
                              size: 20,
                            ),
                            title: const Text('Receiver storage layout'),
                            subtitle: Text(
                              contract.sharedLayoutPreview ??
                                  'Organized privately by $peerName',
                              style: contract.sharedLayoutPreview != null
                                  ? const TextStyle(fontFamily: 'monospace')
                                  : null,
                            ),
                          ),
                        ],
                      ],
                    ),
                  ),
                  if (!isSending &&
                      contract.state != 'proposed' &&
                      contract.state != 'rejected' &&
                      contract.state != 'expired') ...[
                    const SizedBox(height: 12),
                    DestinationMigrationStatusCard(
                      contract: contract,
                      peerName: peerName,
                      migrationStatus:
                          controller.migrationStatusByContractId[contract.contractId],
                      refreshStatus:
                          controller.refreshStatusByContractId[contract.contractId],
                      onCheckAndReorganize: () async {
                        try {
                          final st = await controller.validateContractDestination(
                            contract,
                            autoMigrate: true,
                          );
                          if (context.mounted) {
                            showAppSnack(context, _postSaveMigrationMessage(st));
                          }
                        } catch (e) {
                          if (context.mounted) {
                            showAppSnack(
                              context,
                              ErrorTranslator.translate(e).detail,
                              isError: true,
                            );
                          }
                        }
                      },
                      onCancelMove: () async {
                        try {
                          await controller.cancelContractMigration(contract);
                          if (context.mounted) {
                            showAppSnack(context, 'File move cancelled');
                          }
                        } catch (e) {
                          if (context.mounted) {
                            showAppSnack(
                              context,
                              ErrorTranslator.translate(e).detail,
                              isError: true,
                            );
                          }
                        }
                      },
                      onRequestRefresh: (missingCount) => _confirmAndRequestRefresh(
                        context,
                        contract,
                        peerName,
                        missingCount,
                      ),
                      onAcknowledgeMissing: () async {
                        try {
                          await controller.acknowledgeMissingEntries(contract);
                          if (context.mounted) {
                            showAppSnack(
                              context,
                              'Missing files acknowledged and cleared.',
                            );
                          }
                        } catch (e) {
                          if (context.mounted) {
                            showAppSnack(
                              context,
                              ErrorTranslator.translate(e).detail,
                              isError: true,
                            );
                          }
                        }
                      },
                    ),
                  ],
                  const SizedBox(height: 12),
                  if (!contract.isDeletable)
                    Card(
                      child: ListTile(
                        leading: Icon(Icons.stop_circle_outlined, color: scheme.error),
                        title: Text(
                          'Stop Permanently',
                          style: TextStyle(
                            color: scheme.error,
                            fontWeight: FontWeight.w600,
                          ),
                        ),
                        subtitle: const Text(
                          'Revoke this sync rule on both devices. Saved copies remain safe.',
                        ),
                        onTap: () => _confirmRevoke(context, contract),
                      ),
                    )
                  else
                    Card(
                      child: ListTile(
                        leading: Icon(Icons.delete_outline, color: scheme.error),
                        title: Text(
                          'Delete Sync from This Device',
                          style: TextStyle(
                            color: scheme.error,
                            fontWeight: FontWeight.w600,
                          ),
                        ),
                        subtitle: const Text(
                          'Remove this stopped sync from your list. Saved copies remain untouched.',
                        ),
                        onTap: () => _confirmDelete(context, contract),
                      ),
                    ),
                  const SizedBox(height: 8),
                  ExpansionTile(
                    title: const Text('Technical details'),
                    children: [
                      ListTile(
                        dense: true,
                        title: const Text('Contract ID'),
                        subtitle: SelectableText(
                          '${contract.contractId} (rev ${contract.revision})',
                          style: const TextStyle(fontFamily: 'monospace'),
                        ),
                      ),
                      ListTile(
                        dense: true,
                        title: const Text('Agreement Digest'),
                        subtitle: SelectableText(
                          contract.documentDigestShort.isEmpty
                              ? 'Pending'
                              : '${contract.documentDigestShort}…',
                          style: const TextStyle(fontFamily: 'monospace'),
                        ),
                      ),
                      Align(
                        alignment: Alignment.centerLeft,
                        child: Padding(
                          padding: const EdgeInsets.fromLTRB(16, 0, 16, 12),
                          child: TextButton.icon(
                            onPressed: () {
                              Navigator.of(context).pop();
                              onOpenLogs();
                            },
                            icon: const Icon(Icons.receipt_long_outlined, size: 18),
                            label: const Text('Open Logs'),
                          ),
                        ),
                      ),
                    ],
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
