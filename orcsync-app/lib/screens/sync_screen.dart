import 'dart:async';

import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

import '../l10n/l10n.dart';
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
    await _openFolderPath(path);
  }

  Future<void> _openFolderPath(String path) async {
    final outcome = await widget.controller.openFolderInExplorerDetailed(path);
    if (!mounted || outcome == OpenFolderOutcome.opened) return;
    final l10n = context.l10n;
    if (outcome == OpenFolderOutcome.appPrivateInaccessible) {
      showAppSnack(
        context,
        l10n.devicesAppPrivateSnack,
        isError: true,
      );
      return;
    }
    showAppSnack(
      context,
      l10n.commonCouldNotOpenFolder(formatReadableFolderPath(path)),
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
        final l10n = context.l10n;
        final msg = result.deliveriesCommitted == 0
            ? l10n.devicesSyncUpToDate(contract.mappingLabel)
            : result.bytesSent > 0
                ? l10n.syncSyncedWithBytes(
                    result.deliveriesCommitted,
                    formatBytes(result.bytesSent),
                  )
                : l10n.syncSyncedCount(result.deliveriesCommitted);
        showAppSnack(context, msg);
      }
    } catch (e) {
      if (mounted) {
        final l10n = context.l10n;
        final friendly = ErrorTranslator.translate(
          e,
          peerName: widget.controller.peerNameFor(contract.targetDeviceId),
          l10n: l10n,
        );
        showAppSnack(
          context,
          '${friendly.title}: ${friendly.detail}',
          isError: true,
          actionLabel: l10n.commonLogs,
          onAction: widget.onOpenLogs,
        );
      }
    }
  }

  Future<void> _declineProposal(ContractModel contract) async {
    try {
      await widget.controller.declineIncomingSync(contract);
      if (mounted) {
        showAppSnack(context, context.l10n.syncDeclinedSnack(contract.mappingLabel));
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

  Future<void> _dismissEvent(SyncFeedEventRecordDto ev) async {
    try {
      await widget.controller.dismissFeedEvent(ev.eventId);
      if (mounted) {
        final l10n = context.l10n;
        showAppSnack(
          context,
          ev.eventKind == 'missing_files_detected' ||
                  ev.eventKind == 'source_files_missing'
              ? l10n.syncMissingCleared
              : l10n.syncNoticeDismissed,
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

  Future<void> _requestRefreshFromSender(ContractModel contract) async {
    try {
      await widget.controller.requestContractRefresh(contract);
      if (mounted) {
        showAppSnack(
          context,
          context.l10n.syncRequestedMissing(
            widget.controller.peerNameFor(contract.sourceDeviceId),
          ),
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

  String _dayBucketLabel(AppLocalizations l10n, DateTime? dt) {
    if (dt == null) return l10n.timeEarlier;
    final now = DateTime.now();
    final today = DateTime(now.year, now.month, now.day);
    final target = DateTime(dt.year, dt.month, dt.day);
    final diff = today.difference(target).inDays;
    if (diff == 0) return l10n.timeToday;
    if (diff == 1) return l10n.timeYesterday;
    if (dt.year == now.year) {
      return DateFormat.MMMd(l10n.localeName).format(dt);
    }
    return DateFormat.yMMMd(l10n.localeName).format(dt);
  }

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    final c = widget.controller;
    final t = context.orc;
    final myId = c.myDeviceId;

    final openFeedProposalContracts = <String>{
      for (final ev in c.feedEvents)
        if (ev.isOpen &&
            ev.eventKind == 'proposal_incoming' &&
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
            OrcSegmentOption(
              key: const Key('feed_filter_all'),
              value: SyncFeedFilterDto.all,
              label: l10n.syncFilterAll,
            ),
            OrcSegmentOption(
              key: const Key('feed_filter_attention'),
              value: SyncFeedFilterDto.needsAttention,
              label: l10n.syncFilterAttention(c.syncAttentionCount),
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
                label: l10n.commonRetry,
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
          mappingLabel: contract?.mappingLabel ?? l10n.syncTransferFallback,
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
                    Flexible(
                      child: OrcPill(
                        label: l10n.feedPillShareRequest,
                        tone: OrcPillTone.amber,
                      ),
                    ),
                  ],
                ),
                const SizedBox(height: 8),
                Text(
                  l10n.syncWantsToShare(peerName, proposal.mappingLabel),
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
                      label: l10n.feedReviewAccept,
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
                      label: l10n.commonDecline,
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
                    context.l10n.syncMovingFilesSnack,
                  );
                }
              } catch (e) {
                if (context.mounted) {
                  showAppSnack(
                    context,
                    ErrorTranslator.translate(e, l10n: context.l10n).detail,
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
                    context.l10n.syncMissingCleared,
                  );
                }
              } catch (e) {
                if (context.mounted) {
                  showAppSnack(
                    context,
                    ErrorTranslator.translate(e, l10n: context.l10n).detail,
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
        final dayLabel = _dayBucketLabel(l10n, ev.createdAtDateTime);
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

        final payloadDestRoot =
            ev.payload['destination_root']?.toString().trim();
        final openFolderPath = (rawFolderPath != null && rawFolderPath.isNotEmpty)
            ? rawFolderPath
            : (payloadDestRoot != null && payloadDestRoot.isNotEmpty
                ? payloadDestRoot
                : null);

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
              onOpenFolder: openFolderPath != null
                  ? () => _openFolderPath(openFolderPath)
                  : (contract != null && !contract.oneTime
                      ? () => _openContractFolder(contract)
                      : null),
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
                    ? l10n.commonLoading
                    : l10n.syncLoadEarlier,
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
                      ? l10n.syncEmptyAttentionTitle
                      : l10n.syncEmptyActivityTitle,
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
                        ? l10n.syncEmptyAttentionSub
                        : c.activePeers.isEmpty
                            ? l10n.syncEmptyNoPeersSub
                            : l10n.syncEmptyNoRulesSub,
                    textAlign: TextAlign.center,
                    style: TextStyle(color: t.textSecondary, fontSize: 13),
                  ),
                ),
                const SizedBox(height: 20),
                if (c.activeFeedFilter == SyncFeedFilterDto.needsAttention)
                  OrcButton(
                    label: l10n.syncShowAllActivity,
                    variant: OrcButtonVariant.steel,
                    size: OrcButtonSize.md,
                    onPressed: () => c.setFeedFilter(SyncFeedFilterDto.all),
                  )
                else
                  OrcButton(
                    label: c.activePeers.isEmpty
                        ? l10n.syncPairADevice
                        : l10n.syncCreateFirst,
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
            (_stickyDayLabel != l10n.timeToday && _stickyDividerOffScreen));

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
