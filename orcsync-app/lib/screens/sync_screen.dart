import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../models/orcsync_models.dart';
import '../services/platform_io_service.dart';
import '../state/app_controller.dart';
import '../theme/orcsync_theme.dart';
import '../utils/folder_display_utils.dart';
import '../widgets/common_widgets.dart';
import '../widgets/migration_status_widgets.dart';
import '../widgets/sync_feed_cards.dart';
import '../widgets/tactile/tactile_widgets.dart';
import 'approve_contract_screen.dart';
import 'contract_detail_screen.dart';
import 'devices_screen.dart';
import 'new_sync_wizard.dart';

export 'contract_detail_screen.dart';

/// Center Tab (default): Chat-aligned, cursor-paginated Sync Feed (ADR-0007 D3).
class SyncScreen extends StatefulWidget {
  final AppController controller;
  final VoidCallback onOpenLogs;
  final ValueChanged<String>? onFocusDevice;

  const SyncScreen({
    super.key,
    required this.controller,
    required this.onOpenLogs,
    this.onFocusDevice,
  });

  @override
  State<SyncScreen> createState() => _SyncScreenState();
}

class _SyncScreenState extends State<SyncScreen> {
  final ScrollController _scrollCtrl = ScrollController();
  final GlobalKey _listViewportKey = GlobalKey();
  final Map<String, GlobalKey> _dayDividerKeys = {};
  final Map<String, GlobalKey> _eventCardKeys = {};
  List<({String dayLabel, GlobalKey key})> _renderedEvents = const [];

  Timer? _scrollIdleTimer;
  bool _isScrolling = false;
  String? _stickyDayLabel;
  bool _stickyDividerOffScreen = false;
  bool _dayBucketUpdateScheduled = false;

  @override
  void initState() {
    super.initState();
    _scrollCtrl.addListener(_onScroll);
  }

  @override
  void dispose() {
    _scrollIdleTimer?.cancel();
    _scrollCtrl.removeListener(_onScroll);
    _scrollCtrl.dispose();
    super.dispose();
  }

  void _onScroll() {
    if (!_scrollCtrl.hasClients) return;
    final pos = _scrollCtrl.position;
    if (pos.pixels >= pos.maxScrollExtent - 250) {
      widget.controller.loadMoreSyncFeed();
    }
    _updateVisibleDayBucket();
  }

  bool _onScrollNotification(ScrollNotification notification) {
    if (notification is ScrollStartNotification ||
        notification is ScrollUpdateNotification) {
      if (!_isScrolling) {
        setState(() => _isScrolling = true);
      }
      _scrollIdleTimer?.cancel();
      _scrollIdleTimer = Timer(const Duration(milliseconds: 1400), () {
        if (mounted && _isScrolling) {
          setState(() => _isScrolling = false);
        }
      });
      _updateVisibleDayBucket();
    } else if (notification is ScrollEndNotification) {
      _updateVisibleDayBucket();
    }
    return false;
  }

  void _scheduleDayBucketUpdate() {
    if (_dayBucketUpdateScheduled) return;
    _dayBucketUpdateScheduled = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _dayBucketUpdateScheduled = false;
      if (mounted) {
        _updateVisibleDayBucket();
      }
    });
  }

  void _updateVisibleDayBucket() {
    if (!mounted || _renderedEvents.isEmpty) {
      if (_stickyDayLabel != null || _stickyDividerOffScreen) {
        setState(() {
          _stickyDayLabel = null;
          _stickyDividerOffScreen = false;
        });
      }
      return;
    }

    final viewportObj = _listViewportKey.currentContext?.findRenderObject();
    if (viewportObj is! RenderBox || !viewportObj.attached) return;

    const topThreshold = 14.0;
    String? nextLabel;

    for (final entry in _renderedEvents) {
      final box = entry.key.currentContext?.findRenderObject();
      if (box is! RenderBox || !box.attached || !box.hasSize) continue;
      final dy = box.localToGlobal(Offset.zero, ancestor: viewportObj).dy;
      if (dy + box.size.height > topThreshold) {
        nextLabel = entry.dayLabel;
        break;
      }
    }
    nextLabel ??= _renderedEvents.last.dayLabel;

    var nextOffScreen = true;
    final divBox = _dayDividerKeys[nextLabel]?.currentContext?.findRenderObject();
    if (divBox is RenderBox && divBox.attached && divBox.hasSize) {
      final divDy = divBox.localToGlobal(Offset.zero, ancestor: viewportObj).dy;
      if (divDy >= -4.0) {
        nextOffScreen = false;
      }
    }

    if (nextLabel != _stickyDayLabel || nextOffScreen != _stickyDividerOffScreen) {
      setState(() {
        _stickyDayLabel = nextLabel;
        _stickyDividerOffScreen = nextOffScreen;
      });
    }
  }

  ContractModel? _contractById(String? contractId) {
    if (contractId == null || contractId.isEmpty) return null;
    for (final c in widget.controller.contracts) {
      if (c.contractId == contractId) return c;
    }
    return null;
  }

  String? _folderPathForContract(ContractModel contract) {
    final c = widget.controller;
    if (contract.isTargetFor(c.myDeviceId)) {
      final dest = contract.localTargetArchiveRoot ??
          contract.localPolicy?.destinationRoot ??
          c.diagnostics?.effectiveDefaultDestinationRoot;
      if (dest != null && dest.trim().isNotEmpty) return dest.trim();
      return null;
    }
    final colId = contract.localSourceCollectionId;
    if (colId != null) {
      for (final col in c.collections) {
        if (col.collectionId == colId && col.localPath != null) {
          return col.localPath;
        }
      }
    }
    return null;
  }

  Future<void> _openContractFolder(ContractModel contract) async {
    final path = _folderPathForContract(contract);
    if (path == null || path.isEmpty) {
      _openContractDetail(contract);
      return;
    }
    final outcome = await widget.controller.openFolderInExplorerDetailed(path);
    if (!mounted || outcome == OpenFolderOutcome.opened) return;
    if (outcome == OpenFolderOutcome.appPrivateInaccessible) {
      showAppSnack(
        context,
        'Files are in app-private storage. Open Sync Rule to move them to a shared folder.',
        isError: true,
      );
      return;
    }
    showAppSnack(
      context,
      'Could not open folder (${formatReadableFolderPath(path)})',
      isError: true,
    );
  }

  void _openContractDetail(ContractModel contract) {
    final isIncomingProposal =
        !contract.isSourceFor(widget.controller.myDeviceId) &&
        contract.state == 'proposed';
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (_) => isIncomingProposal
            ? ApproveContractScreen(
                controller: widget.controller,
                contract: contract,
              )
            : ContractDetailScreen(
                controller: widget.controller,
                contractKey: contract.key,
                onOpenLogs: widget.onOpenLogs,
              ),
      ),
    );
  }

  Future<void> _runSync(ContractModel contract) async {
    try {
      final result = await widget.controller.syncNow(contract);
      if (mounted) {
        final msg = result.deliveriesCommitted == 0
            ? '"${contract.mappingLabel}" is up to date'
            : result.bytesSent > 0
                ? 'Synced ${result.deliveriesCommitted} files (${formatBytes(result.bytesSent)})'
                : 'Synced ${result.deliveriesCommitted} files';
        showAppSnack(context, msg);
      }
    } catch (e) {
      if (mounted) {
        final friendly = ErrorTranslator.translate(
          e,
          peerName: widget.controller.peerNameFor(contract.targetDeviceId),
        );
        showAppSnack(
          context,
          '${friendly.title}: ${friendly.detail}',
          isError: true,
          actionLabel: 'Logs',
          onAction: widget.onOpenLogs,
        );
      }
    }
  }

  Future<void> _openActivateDialog(ContractModel contract) async {
    final targetName = widget.controller.peerNameFor(contract.targetDeviceId);
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Activate Sync'),
        content: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text('$targetName approved "${contract.mappingLabel}".'),
            if (contract.routingTemplate != null) ...[
              const SizedBox(height: 12),
              Text(
                'Destination organization:',
                style: Theme.of(ctx).textTheme.labelMedium,
              ),
              const SizedBox(height: 4),
              OrcWell(
                child: Text(
                  contract.routingTemplate!,
                  style: OrcTypography.mono(fontSize: 12),
                ),
              ),
            ],
            const SizedBox(height: 12),
            const Text('Confirm to activate this sync rule on both devices.'),
          ],
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(false),
            child: const Text('Later'),
          ),
          FilledButton(
            onPressed: () => Navigator.of(ctx).pop(true),
            child: const Text('Confirm & Start'),
          ),
        ],
      ),
    );

    if (confirmed == true && mounted) {
      try {
        final res = await widget.controller.confirmAndActivateSync(contract);
        if (mounted) {
          if (res.confirmedOnPeer) {
            showAppSnack(context, '"${contract.mappingLabel}" is now active!');
          } else {
            showAppSnack(
              context,
              '"${contract.mappingLabel}" activated locally, but $targetName couldn\'t be reached to confirm.',
              isError: true,
            );
          }
        }
      } catch (e) {
        if (mounted) {
          showAppSnack(
            context,
            ErrorTranslator.translate(e, peerName: targetName).detail,
            isError: true,
          );
        }
      }
    }
  }

  Future<void> _declineProposal(ContractModel contract) async {
    try {
      await widget.controller.declineIncomingSync(contract);
      if (mounted) {
        showAppSnack(context, 'Declined "${contract.mappingLabel}"');
      }
    } catch (e) {
      if (mounted) {
        showAppSnack(context, ErrorTranslator.translate(e).detail, isError: true);
      }
    }
  }

  Future<void> _dismissEvent(SyncFeedEventRecordDto ev) async {
    try {
      await widget.controller.dismissFeedEvent(ev.eventId);
      if (mounted) {
        showAppSnack(
          context,
          ev.eventKind == 'missing_files_detected' ||
                  ev.eventKind == 'source_files_missing'
              ? 'Missing files acknowledged and cleared.'
              : 'Notice dismissed.',
        );
      }
    } catch (e) {
      if (mounted) {
        showAppSnack(context, ErrorTranslator.translate(e).detail, isError: true);
      }
    }
  }

  Future<void> _requestRefreshFromSender(ContractModel contract) async {
    try {
      await widget.controller.requestContractRefresh(contract);
      if (mounted) {
        showAppSnack(
          context,
          'Requested missing files from ${widget.controller.peerNameFor(contract.sourceDeviceId)}',
        );
      }
    } catch (e) {
      if (mounted) {
        showAppSnack(context, ErrorTranslator.translate(e).detail, isError: true);
      }
    }
  }

  String _dayBucketLabel(DateTime? dt) {
    if (dt == null) return 'Earlier';
    final now = DateTime.now();
    final today = DateTime(now.year, now.month, now.day);
    final target = DateTime(dt.year, dt.month, dt.day);
    final diff = today.difference(target).inDays;
    if (diff == 0) return 'Today';
    if (diff == 1) return 'Yesterday';
    const months = [
      'Jan',
      'Feb',
      'Mar',
      'Apr',
      'May',
      'Jun',
      'Jul',
      'Aug',
      'Sep',
      'Oct',
      'Nov',
      'Dec',
    ];
    final m = months[(dt.month - 1).clamp(0, 11)];
    if (dt.year == now.year) return '$m ${dt.day}';
    return '$m ${dt.day}, ${dt.year}';
  }

  @override
  Widget build(BuildContext context) {
    final c = widget.controller;
    final t = context.orc;
    final myId = c.myDeviceId;

    final openFeedProposalContracts = <String>{
      for (final ev in c.feedEvents)
        if (ev.isOpen &&
            (ev.eventKind == 'proposal_incoming' ||
                ev.eventKind == 'proposal_countered') &&
            ev.contractId != null)
          ev.contractId!,
    };
    final openFeedMissingContracts = <String>{
      for (final ev in c.feedEvents)
        if (ev.isOpen &&
            ev.eventKind == 'missing_files_detected' &&
            ev.contractId != null)
          ev.contractId!,
    };

    final unrepresentedProposals = c.incomingProposals
        .where((p) => !openFeedProposalContracts.contains(p.contractId))
        .toList(growable: false);
    final unrepresentedReady = c.readyToActivateContracts
        .where((r) => !openFeedProposalContracts.contains(r.contractId))
        .toList(growable: false);
    final pinnedMigrations = c.contracts
        .where((x) {
          if (!x.isTargetFor(myId)) return false;
          final st = c.migrationStatusByContractId[x.contractId];
          if (st == null || !st.needsAttention) return false;
          if (st.hasMissing &&
              !st.isActive &&
              !st.isOutOfSync &&
              openFeedMissingContracts.contains(x.contractId)) {
            return false;
          }
          return true;
        })
        .toList(growable: false);

    final liveTransfers =
        c.activeTransfersByContractKey.values.toList(growable: false);
    final feedItems = c.feedEvents;

    final hasAnyContent = liveTransfers.isNotEmpty ||
        unrepresentedProposals.isNotEmpty ||
        unrepresentedReady.isNotEmpty ||
        pinnedMigrations.isNotEmpty ||
        feedItems.isNotEmpty ||
        c.bannerError != null;

    final showAttentionToggle = c.syncAttentionCount > 0 ||
        c.activeFeedFilter == SyncFeedFilterDto.needsAttention;

    final children = <Widget>[
      if (showAttentionToggle) ...[
        OrcSegmentedControl<SyncFeedFilterDto>(
          key: const Key('sync_feed_filter_control'),
          expand: true,
          selected: c.activeFeedFilter == SyncFeedFilterDto.needsAttention
              ? SyncFeedFilterDto.needsAttention
              : SyncFeedFilterDto.all,
          onChanged: (next) => c.setFeedFilter(next),
          options: [
            const OrcSegmentOption(
              key: Key('feed_filter_all'),
              value: SyncFeedFilterDto.all,
              label: 'All Activity',
            ),
            OrcSegmentOption(
              key: const Key('feed_filter_attention'),
              value: SyncFeedFilterDto.needsAttention,
              label: 'Needs Attention (${c.syncAttentionCount})',
            ),
          ],
        ),
        const SizedBox(height: 12),
      ],
    ];

    if (c.bannerError != null) {
      children.add(
        OrcCard(
          tone: OrcCardTone.error,
          margin: const EdgeInsets.only(bottom: 10),
          child: Row(
            children: [
              const OrcStatusLed(color: OrcLedColor.red, size: 9),
              const SizedBox(width: 10),
              Expanded(
                child: Text(
                  '${c.bannerError!.title} — ${c.bannerError!.detail}',
                  style: TextStyle(
                    fontSize: 13,
                    fontWeight: FontWeight.w500,
                    color: t.textPrimary,
                  ),
                ),
              ),
              const SizedBox(width: 8),
              OrcButton(
                label: 'Retry',
                variant: OrcButtonVariant.danger,
                size: OrcButtonSize.xs,
                onPressed: () => c.refreshAll(),
              ),
            ],
          ),
        ),
      );
    }

    // 2. Pinned Live Active Transfers (Ephemeral, Chat-Aligned)
    for (final tr in liveTransfers) {
      final contract = _contractById(tr.contractId);
      final peerName = c.peerNameFor(tr.peerDeviceId);
      final location =
          contract != null ? _folderPathForContract(contract) : null;
      children.add(
        LiveTransferFeedCard(
          transfer: tr,
          peerName: peerName,
          mappingLabel: contract?.mappingLabel ?? 'Sync Transfer',
          locationPath: location,
          onTapCard:
              contract != null ? () => _openContractDetail(contract) : null,
          onOpenFolder: (tr.isDownloading && contract != null)
              ? () => _openContractFolder(contract)
              : null,
          onJumpToPeer: widget.onFocusDevice != null
              ? () => widget.onFocusDevice!(tr.peerDeviceId)
              : null,
          onCancel: () => c.cancelActiveTransfers(),
        ),
      );
    }

    // Fallback pinned proposals/confirmations when not yet represented in feed
    for (final proposal in unrepresentedProposals) {
      final peerName = c.peerNameFor(proposal.sourceDeviceId);
      children.add(
        SpatialAlignBox(
          direction: SyncFeedDirectionDto.incoming,
          child: OrcCard(
            key: Key('pinned_proposal_${proposal.contractId}'),
            tone: OrcCardTone.attention,
            margin: const EdgeInsets.only(bottom: 10),
            onTap: () => _openContractDetail(proposal),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(
                  children: [
                    const OrcStatusLed(color: OrcLedColor.amber, size: 8.5),
                    const SizedBox(width: 8),
                    const Flexible(
                      child: OrcPill(
                        label: 'Share Request',
                        tone: OrcPillTone.amber,
                      ),
                    ),
                  ],
                ),
                const SizedBox(height: 8),
                Text(
                  '$peerName wants to share "${proposal.mappingLabel}"',
                  style: TextStyle(
                    fontWeight: FontWeight.w700,
                    fontSize: 14.5,
                    color: t.textPrimary,
                  ),
                ),
                const SizedBox(height: 10),
                Wrap(
                  spacing: 8,
                  runSpacing: 6,
                  children: [
                    OrcButton(
                      label: 'Review & Accept',
                      variant: OrcButtonVariant.primary,
                      size: OrcButtonSize.xs,
                      onPressed: () {
                        Navigator.of(context).push(
                          MaterialPageRoute<void>(
                            builder: (_) => ApproveContractScreen(
                              controller: c,
                              contract: proposal,
                            ),
                          ),
                        );
                      },
                    ),
                    OrcButton(
                      label: 'Decline',
                      variant: OrcButtonVariant.steel,
                      size: OrcButtonSize.xs,
                      onPressed: () => _declineProposal(proposal),
                    ),
                    if (widget.onFocusDevice != null)
                      OrcButton(
                        label: peerName,
                        icon: Icons.devices_outlined,
                        variant: OrcButtonVariant.steel,
                        size: OrcButtonSize.xs,
                        onPressed: () =>
                            widget.onFocusDevice!(proposal.sourceDeviceId),
                      ),
                  ],
                ),
              ],
            ),
          ),
        ),
      );
    }

    for (final ready in unrepresentedReady) {
      final peerName = c.peerNameFor(ready.targetDeviceId);
      final title = ready.state == 'needs_confirmation' &&
              ready.maxAcceptedFileBytes != null
          ? '$peerName accepted "${ready.mappingLabel}" with a ${formatBytes(ready.maxAcceptedFileBytes!)} file limit'
          : '$peerName accepted "${ready.mappingLabel}"';
      children.add(
        SpatialAlignBox(
          direction: SyncFeedDirectionDto.outgoing,
          child: OrcCard(
            key: Key('pinned_counter_${ready.contractId}'),
            tone: OrcCardTone.attention,
            margin: const EdgeInsets.only(bottom: 10),
            onTap: () => _openContractDetail(ready),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(
                  children: [
                    const OrcStatusLed(color: OrcLedColor.amber, size: 8.5),
                    const SizedBox(width: 8),
                    const Flexible(
                      child: OrcPill(
                        label: 'Needs Confirmation',
                        tone: OrcPillTone.amber,
                      ),
                    ),
                  ],
                ),
                const SizedBox(height: 8),
                Text(
                  title,
                  style: TextStyle(
                    fontWeight: FontWeight.w700,
                    fontSize: 14.5,
                    color: t.textPrimary,
                  ),
                ),
                const SizedBox(height: 10),
                Wrap(
                  spacing: 8,
                  runSpacing: 6,
                  children: [
                    OrcButton(
                      label: 'Review & Confirm',
                      variant: OrcButtonVariant.primary,
                      size: OrcButtonSize.xs,
                      onPressed: () => _openActivateDialog(ready),
                    ),
                    if (widget.onFocusDevice != null)
                      OrcButton(
                        label: peerName,
                        icon: Icons.devices_outlined,
                        variant: OrcButtonVariant.steel,
                        size: OrcButtonSize.xs,
                        onPressed: () =>
                            widget.onFocusDevice!(ready.targetDeviceId),
                      ),
                  ],
                ),
              ],
            ),
          ),
        ),
      );
    }

    // Active / attention migrations not already represented in the feed
    for (final contract in pinnedMigrations) {
      final status = c.migrationStatusByContractId[contract.contractId]!;
      children.add(
        SpatialAlignBox(
          direction: SyncFeedDirectionDto.incoming,
          child: MigrationAttentionBanner(
            contract: contract,
            status: status,
            onOpenDetail: () => _openContractDetail(contract),
            onReorganize: () async {
              try {
                await c.validateContractDestination(
                  contract,
                  autoMigrate: true,
                );
                if (context.mounted) {
                  showAppSnack(
                    context,
                    'Folder is out of sync — moving saved files to the new location…',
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
            onAcknowledgeMissing: () async {
              try {
                await c.acknowledgeMissingEntries(contract);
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
        ),
      );
    }

    // 3. Persistent Chronological Feed (Day-Divided, Cursor-Paginated)
    final nextRenderedEvents = <({String dayLabel, GlobalKey key})>[];
    if (feedItems.isNotEmpty) {
      final activeIds = {for (final ev in feedItems) ev.eventId};
      _eventCardKeys.removeWhere((id, _) => !activeIds.contains(id));

      String? lastDayLabel;
      for (final ev in feedItems) {
        final dayLabel = _dayBucketLabel(ev.createdAtDateTime);
        if (dayLabel != lastDayLabel) {
          final dividerKey = _dayDividerKeys.putIfAbsent(
            dayLabel,
            () => GlobalKey(debugLabel: 'day_divider_$dayLabel'),
          );
          children.add(OrcDayDivider(key: dividerKey, label: dayLabel));
          lastDayLabel = dayLabel;
        }
        final cardKey = _eventCardKeys.putIfAbsent(
          ev.eventId,
          () => GlobalKey(debugLabel: 'feed_card_slot_${ev.eventId}'),
        );
        nextRenderedEvents.add((dayLabel: dayLabel, key: cardKey));
        final contract = _contractById(ev.contractId);
        final peerId = ev.peerDeviceId ??
            (contract != null
                ? (contract.isSourceFor(myId)
                    ? contract.targetDeviceId
                    : contract.sourceDeviceId)
                : null);
        final peerName = peerId != null ? c.peerNameFor(peerId) : null;
        final rawFolderPath =
            contract != null ? _folderPathForContract(contract) : null;
        String? resolvedFolderName;
        if (rawFolderPath != null && rawFolderPath.isNotEmpty) {
          final segs = extractDisplaySegments(rawFolderPath);
          resolvedFolderName = segs.isNotEmpty
              ? segs.last
              : formatReadableFolderPath(rawFolderPath);
        } else {
          final payloadFolder =
              ev.payload['folder_name']?.toString().trim() ?? '';
          if (payloadFolder.isNotEmpty) {
            resolvedFolderName = payloadFolder;
          } else if (ev.mappingLabel != null &&
              ev.mappingLabel!.trim().isNotEmpty) {
            resolvedFolderName = ev.mappingLabel!.trim();
          } else {
            resolvedFolderName = contract?.mappingLabel;
          }
        }
        final canRefresh = contract != null &&
            contract.state == 'active' &&
            contract.selectionStartMode == 'include_existing';

        children.add(
          KeyedSubtree(
            key: cardKey,
            child: SyncFeedEventCard(
              event: ev,
              peerName: peerName,
              folderName: resolvedFolderName,
              contract: contract,
              canRefreshFromSender: canRefresh,
              onTapCard:
                  contract != null ? () => _openContractDetail(contract) : null,
              onJumpToPeer: (peerId != null && widget.onFocusDevice != null)
                  ? () => widget.onFocusDevice!(peerId)
                  : null,
              onOpenFolder:
                  contract != null ? () => _openContractFolder(contract) : null,
              onReviewProposal: contract != null
                  ? () {
                      Navigator.of(context).push(
                        MaterialPageRoute<void>(
                          builder: (_) => ApproveContractScreen(
                            controller: c,
                            contract: contract,
                          ),
                        ),
                      );
                    }
                  : null,
              onDeclineProposal:
                  contract != null ? () => _declineProposal(contract) : null,
              onConfirmCounterProposal:
                  contract != null ? () => _openActivateDialog(contract) : null,
              onRetryError: contract != null && contract.isSourceFor(myId)
                  ? () => _runSync(contract)
                  : null,
              onDismiss: () => _dismissEvent(ev),
              onAcknowledgeMissing: () async {
                await _dismissEvent(ev);
              },
              onRefreshFromSender: contract != null && canRefresh
                  ? () => _requestRefreshFromSender(contract)
                  : null,
            ),
          ),
        );
      }

      if (c.feedHasMore) {
        children.add(
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 10),
            child: Center(
              child: OrcButton(
                key: const Key('load_more_feed_button'),
                label: c.isLoadingMoreFeed
                    ? 'Loading earlier events…'
                    : 'Load earlier sync events…',
                icon: Icons.history,
                loading: c.isLoadingMoreFeed,
                variant: OrcButtonVariant.steel,
                size: OrcButtonSize.sm,
                onPressed: c.isLoadingMoreFeed ? null : c.loadMoreSyncFeed,
              ),
            ),
          ),
        );
      }
    }

    // 4. Empty State
    if (!hasAnyContent) {
      children.add(
        Padding(
          padding: const EdgeInsets.only(top: 28),
          child: Center(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                Container(
                  width: 68,
                  height: 68,
                  decoration: BoxDecoration(
                    color: t.wellBg,
                    shape: BoxShape.circle,
                    border: Border.all(color: t.borderStrong),
                  ),
                  child: Center(
                    child: Image.asset(
                      'assets/images/orcsync_icon.png',
                      width: 36,
                      height: 36,
                      errorBuilder: (_, _, _) => Icon(
                        Icons.shield_outlined,
                        size: 32,
                        color: t.amberText,
                      ),
                    ),
                  ),
                ),
                const SizedBox(height: 16),
                Text(
                  c.activeFeedFilter == SyncFeedFilterDto.needsAttention
                      ? 'Nothing needs attention'
                      : 'No sync activity yet',
                  style: Theme.of(context)
                      .textTheme
                      .titleMedium
                      ?.copyWith(fontWeight: FontWeight.w700),
                ),
                const SizedBox(height: 6),
                Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 24),
                  child: Text(
                    c.activeFeedFilter == SyncFeedFilterDto.needsAttention
                        ? 'All proposals, errors, and folder notices are resolved.'
                        : c.activePeers.isEmpty
                            ? 'Pair another device on your local network first, then choose a folder to share.'
                            : 'Create your first rule to start sending or receiving files directly over LAN.',
                    textAlign: TextAlign.center,
                    style: TextStyle(color: t.textSecondary, fontSize: 13),
                  ),
                ),
                const SizedBox(height: 20),
                if (c.activeFeedFilter == SyncFeedFilterDto.needsAttention)
                  OrcButton(
                    label: 'Show All Activity',
                    variant: OrcButtonVariant.steel,
                    size: OrcButtonSize.md,
                    onPressed: () => c.setFeedFilter(SyncFeedFilterDto.all),
                  )
                else
                  OrcButton(
                    label: c.activePeers.isEmpty
                        ? 'Pair a Device'
                        : 'Create Your First Sync',
                    icon: c.activePeers.isEmpty ? Icons.qr_code_2 : Icons.add,
                    variant: OrcButtonVariant.primary,
                    size: OrcButtonSize.md,
                    onPressed: () {
                      if (c.activePeers.isEmpty) {
                        Navigator.of(context).push(
                          MaterialPageRoute<void>(
                            builder: (_) => PairDeviceScreen(controller: c),
                          ),
                        );
                      } else {
                        Navigator.of(context).push(
                          MaterialPageRoute<void>(
                            builder: (_) => NewSyncWizardScreen(controller: c),
                          ),
                        );
                      }
                    },
                  ),
              ],
            ),
          ),
        ),
      );
    }

    _renderedEvents = nextRenderedEvents;
    if (_renderedEvents.isNotEmpty) {
      _scheduleDayBucketUpdate();
    } else if (_stickyDayLabel != null || _stickyDividerOffScreen) {
      _stickyDayLabel = null;
      _stickyDividerOffScreen = false;
    }

    final showFloatingDate = _stickyDayLabel != null &&
        _renderedEvents.isNotEmpty &&
        (_isScrolling ||
            (_stickyDayLabel != 'Today' && _stickyDividerOffScreen));

    return Stack(
      children: [
        NotificationListener<ScrollNotification>(
          onNotification: _onScrollNotification,
          child: RefreshIndicator(
            onRefresh: () => c.refreshAll(),
            child: ListView(
              key: _listViewportKey,
              controller: _scrollCtrl,
              physics: const AlwaysScrollableScrollPhysics(),
              padding: EdgeInsets.fromLTRB(
                16,
                12,
                16,
                scrollBottomPadding(context, hasFab: true),
              ),
              children: children,
            ),
          ),
        ),
        if (_stickyDayLabel != null && _renderedEvents.isNotEmpty)
          Positioned(
            top: 8,
            left: 0,
            right: 0,
            child: IgnorePointer(
              child: Center(
                child: AnimatedOpacity(
                  opacity: showFloatingDate ? 1.0 : 0.0,
                  duration: const Duration(milliseconds: 180),
                  child: Container(
                    key: const Key('sync_feed_floating_date_pill'),
                    padding: const EdgeInsets.symmetric(
                      horizontal: 12,
                      vertical: 4,
                    ),
                    decoration: BoxDecoration(
                      color: t.wellDeepBg.withValues(alpha: 0.92),
                      borderRadius: BorderRadius.circular(999),
                      border: Border.all(color: t.borderStrong),
                      boxShadow: [
                        BoxShadow(
                          color: t.cardAmbientShadow,
                          offset: const Offset(0, 3),
                          blurRadius: 8,
                        ),
                      ],
                    ),
                    child: Text(
                      _stickyDayLabel!,
                      style: TextStyle(
                        fontSize: 11.5,
                        fontWeight: FontWeight.w700,
                        color: t.textPrimary,
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ),
      ],
    );
  }
}
