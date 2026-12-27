import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../l10n/l10n.dart';
import '../models/orcsync_models.dart';
import '../models/pairing_invite_codec.dart';
import '../services/platform_io_service.dart';
import '../state/app_controller.dart';
import '../theme/orcsync_theme.dart';
import '../utils/folder_display_utils.dart';
import '../widgets/common_widgets.dart';
import '../widgets/sync_feed_cards.dart';
import '../widgets/tactile/tactile_widgets.dart';
import 'approve_contract_screen.dart';
import 'contract_detail_screen.dart';
import 'device_detail_screen.dart';
import 'direct_link_screen.dart';
import 'logs_screen.dart';
import 'new_sync_wizard.dart';
import 'pair_device_screen.dart';

export 'pair_device_screen.dart';

/// Left Tab: Collapsible Trusted Device Accordions + Nearby LAN discovery (ADR-0007 D4.1).
class DevicesScreen extends StatefulWidget {
  final AppController controller;
  final String? focusedPeerId;
  final int focusNonce;

  const DevicesScreen({
    super.key,
    required this.controller,
    this.focusedPeerId,
    this.focusNonce = 0,
  });

  @override
  State<DevicesScreen> createState() => _DevicesScreenState();
}

class _DevicesScreenState extends State<DevicesScreen> {
  final Map<String, bool> _expandedOverrides = {};

  AppController get controller => widget.controller;

  @override
  void initState() {
    super.initState();
    if (widget.focusedPeerId != null) {
      _expandedOverrides[widget.focusedPeerId!] = true;
    }
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) {
        unawaited(controller.refreshPeerReachability());
      }
    });
  }

  @override
  void didUpdateWidget(covariant DevicesScreen oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.focusedPeerId != null &&
        (widget.focusedPeerId != oldWidget.focusedPeerId ||
            widget.focusNonce != oldWidget.focusNonce)) {
      setState(() {
        _expandedOverrides[widget.focusedPeerId!] = true;
      });
    }
  }

  void _openPairDevice(BuildContext context, {int initialTab = 0}) {
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (_) => PairDeviceScreen(
          controller: controller,
          initialTab: initialTab,
        ),
      ),
    );
  }

  void _openDirectLink(BuildContext context, {int initialMode = 0}) {
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (_) => DirectLinkScreen(
          controller: controller,
          initialMode: initialMode,
        ),
      ),
    );
  }

  void _openDeviceDetail(BuildContext context, TrustedPeerRecordDto peer) {
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (_) => DeviceDetailScreen(
          controller: controller,
          peerDeviceId: peer.deviceId,
        ),
      ),
    );
  }

  void _openShareWithPeer(BuildContext context, TrustedPeerRecordDto peer) {
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (_) => NewSyncWizardScreen(
          controller: controller,
          initialPeerId: peer.deviceId,
        ),
      ),
    );
  }

  void _openSendFilesToPeer(BuildContext context, TrustedPeerRecordDto peer) {
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (_) => NewSyncWizardScreen(
          controller: controller,
          initialPeerId: peer.deviceId,
          initialOneTime: true,
        ),
      ),
    );
  }

  void _openContract(BuildContext context, ContractModel contract) {
    final isIncomingProposal =
        !contract.isSourceFor(controller.myDeviceId) &&
        contract.state == 'proposed';
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (_) => isIncomingProposal
            ? ApproveContractScreen(
                controller: controller,
                contract: contract,
              )
            : ContractDetailScreen(
                controller: controller,
                contractKey: contract.key,
                onOpenLogs: () {
                  Navigator.of(context).push(
                    MaterialPageRoute<void>(
                      builder: (_) => LogsScreen(controller: controller),
                    ),
                  );
                },
              ),
      ),
    );
  }

  Future<void> _connectDirectFromCard(
    BuildContext context,
    TrustedPeerRecordDto peer,
  ) async {
    try {
      await controller.connectDirectToPeer(peer);
      if (context.mounted) {
        showAppSnack(
          context,
          context.l10n.devicesConnectedDirectly(peer.effectiveDisplayName),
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
  }

  Future<void> _confirmDeletePeer(
    BuildContext context,
    TrustedPeerRecordDto peer,
  ) async {
    final l10n = context.l10n;
    final myId = controller.myDeviceId;
    final peerContracts = controller.contracts
        .where((c) =>
            c.sourceDeviceId == peer.deviceId ||
            c.targetDeviceId == peer.deviceId)
        .toList(growable: false);
    final incomingCount = peerContracts
        .where((c) => c.sourceDeviceId == peer.deviceId && c.isTargetFor(myId))
        .length;
    final sendingCount = peerContracts
        .where((c) => c.targetDeviceId == peer.deviceId && c.isSourceFor(myId))
        .length;
    final hasSyncs = peerContracts.isNotEmpty;

    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(
          hasSyncs
              ? l10n.devicesDeleteAllTitle(peer.effectiveDisplayName)
              : l10n.devicesRemoveTitle(peer.effectiveDisplayName),
        ),
        content: Text(
          hasSyncs
              ? l10n.devicesDeleteAllBody(
                  peer.effectiveDisplayName,
                  incomingCount,
                  sendingCount,
                )
              : l10n.devicesRemoveRevokedBody,
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(false),
            child: Text(l10n.commonCancel),
          ),
          FilledButton(
            key: const Key('confirm_delete_peer_button'),
            style: FilledButton.styleFrom(
              backgroundColor: Theme.of(ctx).colorScheme.error,
            ),
            onPressed: () => Navigator.of(ctx).pop(true),
            child: Text(
              hasSyncs ? l10n.devicesDeleteAllConfirm : l10n.devicesRemoveConfirm,
            ),
          ),
        ],
      ),
    );
    if (confirmed == true && context.mounted) {
      try {
        await controller.deletePeer(peer);
        if (context.mounted) {
          final s = context.l10n;
          showAppSnack(
            context,
            hasSyncs
                ? s.devicesDeletedSnack(peer.effectiveDisplayName)
                : s.devicesRemovedSnack(peer.effectiveDisplayName),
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
    }
  }

  Future<void> _scanLan(BuildContext context) async {
    final found = await controller.discoverLanPeers(
      reason: 'manual',
      triggerRefresh: false,
    );
    await controller.refreshLocalState(silent: true);
    unawaited(controller.refreshPeerReachability(discoverIfNeeded: false));
    if (context.mounted) {
      final l10n = context.l10n;
      showAppSnack(
        context,
        found == 0
            ? l10n.devicesNoneNearby
            : l10n.devicesFoundNearby(found),
      );
    }
  }

  Future<void> _onPullToRefresh() async {
    await controller.discoverLanPeers(
      reason: 'manual',
      triggerRefresh: false,
    );
    await controller.refreshLocalState(silent: true);
    await controller.refreshPeerReachability(discoverIfNeeded: false);
  }

  Future<void> _openContractFolder(
    BuildContext context,
    ContractModel contract,
  ) async {
    final dest = contract.localTargetArchiveRoot ??
        contract.localPolicy?.destinationRoot ??
        controller.diagnostics?.effectiveDefaultDestinationRoot ??
        '';
    if (dest.isEmpty) {
      _openContract(context, contract);
      return;
    }
    final outcome = await controller.openFolderInExplorerDetailed(dest);
    if (!context.mounted || outcome == OpenFolderOutcome.opened) return;
    final l10n = context.l10n;
    showAppSnack(
      context,
      outcome == OpenFolderOutcome.appPrivateInaccessible
          ? l10n.devicesAppPrivateSnack
          : l10n.commonCouldNotOpenFolder(formatReadableFolderPath(dest)),
      isError: true,
    );
  }

  Future<void> _toggleContractPause(
    BuildContext context,
    ContractModel contract,
    bool enable,
  ) async {
    try {
      if (enable) {
        await controller.resumeContract(contract);
      } else {
        await controller.pauseContract(contract);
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
  }

  Future<void> _runSyncNow(BuildContext context, ContractModel contract) async {
    try {
      final result = await controller.syncNow(contract);
      if (context.mounted) {
        final l10n = context.l10n;
        showAppSnack(
          context,
          result.deliveriesCommitted == 0
              ? l10n.devicesSyncUpToDate(contract.mappingLabel)
              : l10n.devicesSyncedFiles(
                  result.deliveriesCommitted,
                  contract.mappingLabel,
                ),
        );
      }
    } catch (e) {
      if (context.mounted) {
        showAppSnack(
          context,
          ErrorTranslator.translate(
            e,
            peerName: controller.peerNameFor(contract.targetDeviceId),
            l10n: context.l10n,
          ).detail,
          isError: true,
        );
      }
    }
  }

  bool _isPeerExpanded(
    TrustedPeerRecordDto peer,
    List<ContractModel> peerContracts,
    PeerReachabilityInfo reachability,
    String? firstOnlinePeerId,
  ) {
    final override = _expandedOverrides[peer.deviceId];
    if (override != null) return override;
    if (widget.focusedPeerId == peer.deviceId) return true;

    final hasActiveTransfer = controller.activeTransfersByContractKey.values
        .any((tr) => tr.peerDeviceId == peer.deviceId);
    if (hasActiveTransfer) return true;

    final hasUrgentRule = peerContracts.any((c) {
      if (c.state == 'proposed' && !c.isExpired) return true;
      if ((c.progress?.failedCount ?? 0) > 0) return true;
      final mig = controller.migrationStatusByContractId[c.contractId];
      if (mig != null && mig.needsAttention) return true;
      return false;
    });
    if (hasUrgentRule) return true;

    if (controller.peers.length <= 3 &&
        firstOnlinePeerId == peer.deviceId &&
        reachability.isReachable) {
      return true;
    }
    return false;
  }

  OrcLedColor _ledFor(PeerReachabilityState state) => switch (state) {
        PeerReachabilityState.directLink => OrcLedColor.amber,
        PeerReachabilityState.onlineWifi => OrcLedColor.green,
        PeerReachabilityState.checking => OrcLedColor.amber,
        PeerReachabilityState.offline => OrcLedColor.muted,
        PeerReachabilityState.revoked => OrcLedColor.red,
      };

  OrcPillTone _pillToneFor(PeerReachabilityState state) => switch (state) {
        PeerReachabilityState.directLink => OrcPillTone.amber,
        PeerReachabilityState.onlineWifi => OrcPillTone.green,
        PeerReachabilityState.checking => OrcPillTone.amber,
        PeerReachabilityState.offline => OrcPillTone.muted,
        PeerReachabilityState.revoked => OrcPillTone.red,
      };

  String _peerSubtitle(
    AppLocalizations l10n,
    TrustedPeerRecordDto peer,
    List<ContractModel> activeContracts,
  ) {
    if (peer.revoked) return l10n.devicesTrustRemoved;
    if (activeContracts.isEmpty) return l10n.devicesNoSyncRulesYet;
    final recv = activeContracts
        .where((c) => c.isTargetFor(controller.myDeviceId))
        .length;
    final send = activeContracts
        .where((c) => c.isSourceFor(controller.myDeviceId))
        .length;
    final ruleBits = <String>[];
    if (recv > 0) ruleBits.add(l10n.devicesReceivingCount(recv));
    if (send > 0) ruleBits.add(l10n.devicesSendingCount(send));
    final total = activeContracts.length;
    return '${l10n.commonSyncRuleCount(total)}'
        '${ruleBits.isNotEmpty ? ' • ${ruleBits.join(', ')}' : ''}';
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: controller,
      builder: (context, _) {
        final l10n = context.l10n;
        final peers = controller.peers;
        final trustedIds = peers.map((p) => p.deviceId).toSet();
        final nearbyUnpaired = controller.discoveredPeers
            .where((d) => !trustedIds.contains(d.deviceId))
            .toList(growable: false);
        final t = context.orc;

        String? firstOnlinePeerId;
        for (final p in peers) {
          if (controller.peerReachabilityFor(p).isReachable) {
            firstOnlinePeerId = p.deviceId;
            break;
          }
        }

        return RefreshIndicator(
          onRefresh: _onPullToRefresh,
          child: peers.isEmpty && nearbyUnpaired.isEmpty
              ? ListView(
                  physics: const AlwaysScrollableScrollPhysics(),
                  padding: EdgeInsets.fromLTRB(
                    0,
                    0,
                    0,
                    scrollBottomPadding(context, hasFab: true),
                  ),
                  children: [
                    EmptyStateView(
                      icon: Icons.devices_outlined,
                      title: l10n.devicesEmptyTitle,
                      subtitle: l10n.devicesEmptySubtitle,
                      actionLabel: l10n.homePairDevice,
                      onAction: () => _openPairDevice(context),
                    ),
                    Padding(
                      padding: const EdgeInsets.symmetric(horizontal: 24),
                      child: Wrap(
                        alignment: WrapAlignment.center,
                        spacing: 10,
                        runSpacing: 8,
                        children: [
                          OrcButton(
                            label: controller.isDiscoveringPeers
                                ? l10n.commonScanning
                                : l10n.devicesFindOnNetwork,
                            icon: Icons.radar,
                            loading: controller.isDiscoveringPeers,
                            variant: OrcButtonVariant.steel,
                            size: OrcButtonSize.sm,
                            onPressed: controller.isDiscoveringPeers
                                ? null
                                : () => _scanLan(context),
                          ),
                          if (controller.isDirectLinkSupported)
                            OrcButton(
                              key: const Key('open_direct_link_button'),
                              label: l10n.commonDirectLink,
                              icon: Icons.wifi_tethering,
                              variant: OrcButtonVariant.olive,
                              size: OrcButtonSize.sm,
                              onPressed: () => _openDirectLink(context),
                            ),
                        ],
                      ),
                    ),
                  ],
                )
              : ListView(
                  physics: const AlwaysScrollableScrollPhysics(),
                  padding: EdgeInsets.fromLTRB(
                    16,
                    12,
                    16,
                    scrollBottomPadding(context, hasFab: true),
                  ),
                  children: [
                    for (final req in controller.pendingPairingRequests)
                      OrcCard(
                        tone: OrcCardTone.attention,
                        margin: const EdgeInsets.only(bottom: 12),
                        child: Row(
                          children: [
                            Icon(
                              req.mode == PendingPairingModeDto.lanSas
                                  ? Icons.wifi
                                  : Icons.qr_code_scanner,
                              color: t.amberText,
                            ),
                            const SizedBox(width: 12),
                            Expanded(
                              child: Column(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: [
                                  Text(
                                    l10n.devicesWantsToPair(req.peerDisplayName),
                                    style: TextStyle(
                                      fontWeight: FontWeight.w700,
                                      color: t.textPrimary,
                                    ),
                                  ),
                                  const SizedBox(height: 2),
                                  Text(
                                    l10n.devicesPairCode(req.sasCode),
                                    style: OrcTypography.mono(
                                      fontSize: 12,
                                      color: t.amberText,
                                    ),
                                  ),
                                ],
                              ),
                            ),
                            OrcButton(
                              label: l10n.commonDecline,
                              variant: OrcButtonVariant.steel,
                              size: OrcButtonSize.xs,
                              onPressed: () => controller
                                  .rejectPendingPairing(req.requestId),
                            ),
                            const SizedBox(width: 6),
                            OrcButton(
                              label: l10n.commonTrust,
                              variant: OrcButtonVariant.primary,
                              size: OrcButtonSize.xs,
                              onPressed: () => controller
                                  .approvePendingPairing(req.requestId),
                            ),
                          ],
                        ),
                      ),
                    Padding(
                      padding: const EdgeInsets.only(bottom: 10),
                      child: Row(
                        children: [
                          Expanded(
                            child: Text(
                              l10n.devicesSectionTrusted,
                              style: TextStyle(
                                fontSize: 11.5,
                                letterSpacing: 0.8,
                                fontWeight: FontWeight.w700,
                                color: t.textSecondary,
                              ),
                            ),
                          ),
                          if (controller.isDirectLinkSupported) ...[
                            OrcButton(
                              key: const Key('open_direct_link_button'),
                              label: l10n.commonDirectLink,
                              icon: Icons.wifi_tethering,
                              variant: OrcButtonVariant.outline,
                              size: OrcButtonSize.xs,
                              onPressed: () => _openDirectLink(context),
                            ),
                            const SizedBox(width: 6),
                          ],
                          OrcButton(
                            key: const Key('find_lan_devices_button'),
                            label: controller.isDiscoveringPeers
                                ? l10n.commonScanning
                                : l10n.devicesFindOnNetwork,
                            icon: Icons.radar,
                            loading: controller.isDiscoveringPeers,
                            variant: OrcButtonVariant.steel,
                            size: OrcButtonSize.xs,
                            onPressed: controller.isDiscoveringPeers
                                ? null
                                : () => _scanLan(context),
                          ),
                        ],
                      ),
                    ),
                    for (final peer in peers)
                      _buildPeerAccordionCard(
                        context,
                        peer,
                        firstOnlinePeerId,
                      ),
                    if (nearbyUnpaired.isNotEmpty) ...[
                      const SizedBox(height: 14),
                      Padding(
                        padding: const EdgeInsets.only(bottom: 8),
                        child: Text(
                          l10n.devicesSectionNearby,
                          style: TextStyle(
                            fontSize: 11.5,
                            letterSpacing: 0.8,
                            fontWeight: FontWeight.w700,
                            color: t.textSecondary,
                          ),
                        ),
                      ),
                      for (final nearby in nearbyUnpaired)
                        OrcCard(
                          margin: const EdgeInsets.only(bottom: 10),
                          child: Row(
                            children: [
                              OrcStatusLed(
                                color: OrcLedColor.amber,
                                size: 9,
                              ),
                              const SizedBox(width: 10),
                              Expanded(
                                child: Column(
                                  crossAxisAlignment: CrossAxisAlignment.start,
                                  children: [
                                    Text(
                                      nearby.displayName,
                                      style: TextStyle(
                                        fontWeight: FontWeight.w600,
                                        color: t.textPrimary,
                                      ),
                                    ),
                                    const SizedBox(height: 2),
                                    Text(
                                      '${nearby.endpointAddr} • ${PairingInviteCodec.formatVerificationCode(nearby.certFingerprintBlake3)}',
                                      maxLines: 1,
                                      overflow: TextOverflow.ellipsis,
                                      style: OrcTypography.mono(
                                        fontSize: 11.5,
                                        color: t.textSecondary,
                                      ),
                                    ),
                                  ],
                                ),
                              ),
                              const SizedBox(width: 8),
                              OrcButton(
                                label: l10n.commonPair,
                                variant: OrcButtonVariant.olive,
                                size: OrcButtonSize.xs,
                                onPressed: () =>
                                    _openPairDevice(context, initialTab: 1),
                              ),
                            ],
                          ),
                        ),
                    ],
                  ],
                ),
        );
      },
    );
  }

  Widget _buildPeerAccordionCard(
    BuildContext context,
    TrustedPeerRecordDto peer,
    String? firstOnlinePeerId,
  ) {
    final l10n = context.l10n;
    final t = context.orc;
    final reachability = controller.peerReachabilityFor(peer);
    final peerContracts = controller.contracts
        .where((c) =>
            (c.sourceDeviceId == peer.deviceId ||
                c.targetDeviceId == peer.deviceId) &&
            !c.isDeletable &&
            !c.oneTime)
        .toList(growable: false);
    final receivingContracts = peerContracts
        .where((c) => c.isTargetFor(controller.myDeviceId))
        .toList(growable: false);
    final sendingContracts = peerContracts
        .where((c) => !c.isTargetFor(controller.myDeviceId))
        .toList(growable: false);
    final expanded = _isPeerExpanded(
      peer,
      peerContracts,
      reachability,
      firstOnlinePeerId,
    );
    final showDirectReconnect = controller.isDirectLinkSupported &&
        !peer.revoked &&
        reachability.hasDirectCredentials &&
        reachability.state == PeerReachabilityState.offline;

    return OrcCard(
      key: Key('peer_accordion_${peer.deviceId}'),
      tone: peer.revoked
          ? OrcCardTone.error
          : (widget.focusedPeerId == peer.deviceId
              ? OrcCardTone.attention
              : OrcCardTone.neutral),
      margin: const EdgeInsets.only(bottom: 12),
      padding: EdgeInsets.zero,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          InkWell(
            key: Key('peer_accordion_header_${peer.deviceId}'),
            onTap: () => setState(() {
              _expandedOverrides[peer.deviceId] = !expanded;
            }),
            borderRadius: BorderRadius.vertical(
              top: const Radius.circular(12),
              bottom: expanded ? Radius.zero : const Radius.circular(12),
            ),
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
              child: Row(
                children: [
                  OrcStatusLed(color: _ledFor(reachability.state), size: 10),
                  const SizedBox(width: 10),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Row(
                          children: [
                            Flexible(
                              child: Text(
                                peer.effectiveDisplayName,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: TextStyle(
                                  fontWeight: FontWeight.w700,
                                  fontSize: 15,
                                  color: t.textPrimary,
                                ),
                              ),
                            ),
                            const SizedBox(width: 8),
                            OrcPill(
                              label: reachability.localizedStatusLabel(l10n),
                              tone: _pillToneFor(reachability.state),
                            ),
                          ],
                        ),
                        const SizedBox(height: 3),
                        Text(
                          _peerSubtitle(l10n, peer, peerContracts),
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: TextStyle(
                            fontSize: 12,
                            color: t.textSecondary,
                          ),
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(width: 6),
                  Icon(
                    expanded ? Icons.expand_less : Icons.expand_more,
                    color: t.textSecondary,
                  ),
                ],
              ),
            ),
          ),
          if (showDirectReconnect && !expanded)
            Padding(
              padding: const EdgeInsets.fromLTRB(14, 0, 14, 10),
              child: Align(
                alignment: Alignment.centerRight,
                child: OrcButton(
                  key: Key('peer_card_connect_direct_${peer.deviceId}'),
                  label: l10n.devicesConnectDirect,
                  icon: Icons.wifi_tethering,
                  variant: OrcButtonVariant.primary,
                  size: OrcButtonSize.xs,
                  onPressed: controller.isDirectLinkBusy
                      ? null
                      : () => _connectDirectFromCard(context, peer),
                ),
              ),
            ),
          if (expanded) ...[
            Divider(height: 1, color: t.borderSubtle),
            Padding(
              padding: const EdgeInsets.fromLTRB(14, 10, 14, 12),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  if (peerContracts.isEmpty)
                    Padding(
                      padding: const EdgeInsets.symmetric(vertical: 6),
                      child: Text(
                        peer.revoked
                            ? l10n.devicesTrustRevokedNoRules
                            : l10n.devicesNoActiveRulesWith(
                                peer.effectiveDisplayName,
                              ),
                        style: TextStyle(fontSize: 12.5, color: t.textMuted),
                      ),
                    )
                  else ...[
                    for (final c in receivingContracts)
                      _buildRuleSubRow(context, c),
                    for (final c in sendingContracts)
                      _buildRuleSubRow(context, c),
                  ],
                  const SizedBox(height: 8),
                  Wrap(
                    spacing: 8,
                    runSpacing: 6,
                    alignment: WrapAlignment.spaceBetween,
                    children: [
                      OrcButton(
                        key: Key('peer_detail_btn_${peer.deviceId}'),
                        label: l10n.devicesDeviceInfo,
                        icon: Icons.tune,
                        variant: OrcButtonVariant.steel,
                        size: OrcButtonSize.xs,
                        onPressed: () => _openDeviceDetail(context, peer),
                      ),
                      if (showDirectReconnect)
                        OrcButton(
                          key: Key('peer_card_connect_direct_${peer.deviceId}'),
                          label: l10n.devicesConnectDirect,
                          icon: Icons.wifi_tethering,
                          variant: OrcButtonVariant.primary,
                          size: OrcButtonSize.xs,
                          onPressed: controller.isDirectLinkBusy
                              ? null
                              : () => _connectDirectFromCard(context, peer),
                        ),
                      if (!peer.revoked) ...[
                        OrcButton(
                          key: Key('peer_send_files_btn_${peer.deviceId}'),
                          label: l10n.devicesSendFiles,
                          icon: Icons.send_outlined,
                          variant: OrcButtonVariant.primary,
                          size: OrcButtonSize.xs,
                          onPressed: () => _openSendFilesToPeer(context, peer),
                        ),
                        OrcButton(
                          key: Key('peer_share_folder_btn_${peer.deviceId}'),
                          label: l10n.devicesShareFolder,
                          icon: Icons.add,
                          variant: OrcButtonVariant.olive,
                          size: OrcButtonSize.xs,
                          onPressed: () => _openShareWithPeer(context, peer),
                        ),
                      ] else
                        OrcButton(
                          key: Key('remove_peer_device_btn_${peer.deviceId}'),
                          label: l10n.devicesRemoveConfirm,
                          icon: Icons.delete_outline,
                          variant: OrcButtonVariant.danger,
                          size: OrcButtonSize.xs,
                          onPressed: () => _confirmDeletePeer(context, peer),
                        ),
                    ],
                  ),
                ],
              ),
            ),
          ],
        ],
      ),
    );
  }

  Widget _buildRuleSubRow(BuildContext context, ContractModel contract) {
    final l10n = context.l10n;
    final t = context.orc;
    final isIncoming = contract.isTargetFor(controller.myDeviceId);
    final isSyncing = controller.syncingContractKeys.contains(contract.key);
    final isPendingApproval = isIncoming && contract.state == 'proposed';
    final isActive = contract.state == 'active';
    final isPaused = contract.state == 'paused';
    final accent = isIncoming ? t.amberBorder : t.oliveBorder;
    final committed = contract.progress?.committedCount ?? 0;
    final failed = contract.progress?.failedCount ?? 0;
    final hasActionButton = isPendingApproval || isIncoming || isActive;
    final hasToggle = isActive || isPaused;

    final statusSummary = isPendingApproval
        ? l10n.devicesWaitingApproval
        : isPaused
            ? l10n.devicesPausedFiles(committed)
            : failed > 0
                ? (isIncoming
                    ? l10n.devicesFailedReceived(failed, committed)
                    : l10n.devicesFailedSent(failed, committed))
                : (isIncoming
                    ? l10n.devicesFilesReceived(committed)
                    : l10n.devicesFilesSent(committed));

    return SpatialAlignBox(
      direction: isIncoming
          ? SyncFeedDirectionDto.incoming
          : SyncFeedDirectionDto.outgoing,
      child: _PeerRuleSubCard(
        key: Key('peer_rule_card_${contract.contractId}'),
        isIncoming: isIncoming,
        accent: accent,
        mappingLabel: contract.mappingLabel,
        statusSummary: statusSummary,
        hasError: failed > 0,
        hasBottomRow: hasActionButton || hasToggle,
        onTap: () => _openContract(context, contract),
        bottomRow: (hasActionButton || hasToggle)
            ? Row(
                children: [
                  if (isPendingApproval)
                    OrcButton(
                      label: l10n.commonReview,
                      variant: OrcButtonVariant.primary,
                      size: OrcButtonSize.xs,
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
                    )
                  else if (isIncoming)
                    OrcButton(
                      label: l10n.commonOpenFolder,
                      variant: OrcButtonVariant.steel,
                      size: OrcButtonSize.xs,
                      onPressed: () => _openContractFolder(context, contract),
                    )
                  else if (isActive)
                    OrcButton(
                      label: failed > 0 ? l10n.commonRetry : l10n.commonSyncNow,
                      variant: failed > 0
                          ? OrcButtonVariant.danger
                          : OrcButtonVariant.olive,
                      size: OrcButtonSize.xs,
                      loading: isSyncing,
                      onPressed: isSyncing
                          ? null
                          : () => _runSyncNow(context, contract),
                    ),
                  const Spacer(),
                  if (hasToggle)
                    OrcSwitch(
                      value: isActive,
                      semanticLabel: isActive
                          ? l10n.devicesSwitchPause(contract.mappingLabel)
                          : l10n.devicesSwitchResume(contract.mappingLabel),
                      onChanged: (next) =>
                          _toggleContractPause(context, contract, next),
                    ),
                ],
              )
            : null,
      ),
    );
  }
}

class _PeerRuleSubCard extends StatefulWidget {
  final bool isIncoming;
  final Color accent;
  final String mappingLabel;
  final String statusSummary;
  final bool hasError;
  final bool hasBottomRow;
  final VoidCallback onTap;
  final Widget? bottomRow;

  const _PeerRuleSubCard({
    super.key,
    required this.isIncoming,
    required this.accent,
    required this.mappingLabel,
    required this.statusSummary,
    required this.hasError,
    required this.hasBottomRow,
    required this.onTap,
    this.bottomRow,
  });

  @override
  State<_PeerRuleSubCard> createState() => _PeerRuleSubCardState();
}

class _PeerRuleSubCardState extends State<_PeerRuleSubCard> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    final t = context.orc;
    final radius = BorderRadius.circular(9);
    final accentText = widget.isIncoming ? t.amberText : t.oliveText;
    final hoverTint = widget.isIncoming
        ? t.amberMid.withValues(alpha: t.isDark ? 0.10 : 0.12)
        : t.oliveMid.withValues(alpha: t.isDark ? 0.12 : 0.12);

    return AnimatedContainer(
      duration: const Duration(milliseconds: 120),
      margin: const EdgeInsets.only(bottom: 8),
      decoration: BoxDecoration(
        color: widget.isIncoming ? t.cardInBottom : t.cardOutBottom,
        borderRadius: radius,
        border: Border.all(
          color: _hovered ? widget.accent : t.borderSubtle,
        ),
      ),
      child: ClipRRect(
        borderRadius: radius,
        child: Stack(
          children: [
            Positioned(
              top: 0,
              bottom: 0,
              left: widget.isIncoming ? 0 : null,
              right: widget.isIncoming ? null : 0,
              width: 3,
              child: ColoredBox(color: widget.accent),
            ),
            Material(
              type: MaterialType.transparency,
              child: InkWell(
                onTap: widget.onTap,
                onHover: (hovered) {
                  if (_hovered != hovered) {
                    setState(() => _hovered = hovered);
                  }
                },
                mouseCursor: SystemMouseCursors.click,
                hoverColor: hoverTint,
                borderRadius: radius,
                child: Padding(
                  padding: EdgeInsets.fromLTRB(
                    widget.isIncoming ? 13 : 10,
                    8,
                    widget.isIncoming ? 10 : 13,
                    widget.hasBottomRow ? 2 : 8,
                  ),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      Row(
                        children: [
                          OrcPill(
                            label: widget.isIncoming
                                ? l10n.commonReceiving
                                : l10n.commonSending,
                            tone: widget.isIncoming
                                ? OrcPillTone.amber
                                : OrcPillTone.olive,
                          ),
                          const Spacer(),
                          const SizedBox(width: 8),
                          Flexible(
                            child: Text(
                              widget.statusSummary,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              textAlign: TextAlign.end,
                              style: TextStyle(
                                fontSize: 11.5,
                                color: widget.hasError
                                    ? t.statusRed
                                    : t.textSecondary,
                              ),
                            ),
                          ),
                        ],
                      ),
                      const SizedBox(height: 6),
                      Row(
                        children: [
                          Icon(
                            Icons.folder_outlined,
                            size: 15,
                            color: accentText,
                          ),
                          const SizedBox(width: 6),
                          Expanded(
                            child: Text(
                              widget.mappingLabel,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: TextStyle(
                                fontWeight: FontWeight.w600,
                                fontSize: 13.5,
                                color: t.textPrimary,
                              ),
                            ),
                          ),
                          const SizedBox(width: 6),
                          Icon(
                            Icons.chevron_right,
                            size: 18,
                            color: _hovered ? accentText : t.textMuted,
                          ),
                        ],
                      ),
                      if (widget.bottomRow != null) widget.bottomRow!,
                    ],
                  ),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
