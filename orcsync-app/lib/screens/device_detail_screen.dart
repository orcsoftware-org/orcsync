import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../l10n/l10n.dart';
import '../models/orcsync_models.dart';
import '../models/pairing_invite_codec.dart';
import '../state/app_controller.dart';
import '../theme/orcsync_theme.dart';
import '../widgets/common_widgets.dart';
import '../widgets/tactile/tactile_widgets.dart';
import 'approve_contract_screen.dart';
import 'contract_detail_screen.dart';
import 'direct_link_screen.dart';
import 'logs_screen.dart';
import 'new_sync_wizard.dart';

/// Full-page device management screen replacing [PeerDetailSheet] (ADR-0007 D4.2).
class DeviceDetailScreen extends StatefulWidget {
  final AppController controller;
  final String peerDeviceId;

  const DeviceDetailScreen({
    super.key,
    required this.controller,
    required this.peerDeviceId,
  });

  @override
  State<DeviceDetailScreen> createState() => _DeviceDetailScreenState();
}

class _DeviceDetailScreenState extends State<DeviceDetailScreen> {
  bool _refreshingStatus = false;
  bool _showFullFingerprint = false;

  TrustedPeerRecordDto? _findPeer() {
    for (final p in widget.controller.peers) {
      if (p.deviceId == widget.peerDeviceId) return p;
    }
    return null;
  }

  @override
  void initState() {
    super.initState();
    final peer = _findPeer();
    if (peer != null && !peer.revoked) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) {
          unawaited(_refreshStatus(discoverIfNeeded: false));
        }
      });
    }
  }

  Future<void> _refreshStatus({bool discoverIfNeeded = true}) async {
    if (_refreshingStatus) return;
    setState(() => _refreshingStatus = true);
    try {
      await widget.controller.refreshPeerReachability(
        peerDeviceId: widget.peerDeviceId,
        discoverIfNeeded: discoverIfNeeded,
      );
    } finally {
      if (mounted) setState(() => _refreshingStatus = false);
    }
  }

  Future<void> _editAlias(TrustedPeerRecordDto peer) async {
    final l10n = context.l10n;
    final ctrl = TextEditingController(text: peer.localAlias ?? '');
    final result = await showDialog<String>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(l10n.deviceDetailEditAliasTitle),
        content: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              l10n.deviceDetailEditAliasBody(peer.displayName),
              style: Theme.of(ctx).textTheme.bodySmall,
            ),
            const SizedBox(height: 12),
            TextField(
              key: const Key('peer_alias_text_field'),
              controller: ctrl,
              autofocus: true,
              maxLength: 64,
              decoration: InputDecoration(
                labelText: l10n.deviceDetailAliasLabel,
                hintText: peer.displayName,
                border: const OutlineInputBorder(),
              ),
            ),
          ],
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(),
            child: Text(l10n.commonCancel),
          ),
          FilledButton(
            key: const Key('peer_alias_save_button'),
            onPressed: () => Navigator.of(ctx).pop(ctrl.text.trim()),
            child: Text(l10n.commonSave),
          ),
        ],
      ),
    );
    if (result == null || !mounted) return;
    await _applyAliasChange(peer, result.isEmpty ? null : result);
  }

  Future<void> _applyAliasChange(TrustedPeerRecordDto peer, String? nextAlias) async {
    try {
      final res = await widget.controller.setPeerAlias(peer.deviceId, nextAlias);
      if (!mounted) return;
      final l10n = context.l10n;
      showAppSnack(
        context,
        res.peer.hasCustomAlias
            ? l10n.deviceDetailAliasUpdated(res.peer.effectiveDisplayName)
            : l10n.deviceDetailAliasCleared(res.peer.displayName),
      );
      if (res.affectedContractIds.isNotEmpty) {
        await _promptReorganizeAffectedContracts(res.affectedContractIds);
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

  Future<void> _promptReorganizeAffectedContracts(
    List<String> affectedContractIds,
  ) async {
    final l10n = context.l10n;
    final reorganize = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        key: const Key('alias_reorganize_dialog'),
        title: Text(l10n.deviceDetailReorgTitle),
        content: Text(l10n.deviceDetailReorgBody(affectedContractIds.length)),
        actions: [
          TextButton(
            key: const Key('alias_reorganize_future_only_button'),
            onPressed: () => Navigator.of(ctx).pop(false),
            child: Text(l10n.deviceDetailFutureOnly),
          ),
          FilledButton(
            key: const Key('alias_reorganize_now_button'),
            onPressed: () => Navigator.of(ctx).pop(true),
            child: Text(l10n.deviceDetailReorgConfirm),
          ),
        ],
      ),
    );
    if (reorganize != true || !mounted) return;
    var started = 0;
    var failed = 0;
    for (final cid in affectedContractIds) {
      ContractModel? match;
      for (final c in widget.controller.contracts) {
        if (c.contractId == cid) {
          match = c;
          break;
        }
      }
      if (match != null) {
        try {
          await widget.controller.validateContractDestination(match);
          started++;
        } catch (_) {
          failed++;
        }
      }
    }
    if (mounted) {
      final s = context.l10n;
      if (failed > 0) {
        showAppSnack(
          context,
          started > 0
              ? s.deviceDetailReorgPartial(started, failed)
              : s.deviceDetailReorgFailed,
          isError: true,
        );
      } else {
        showAppSnack(context, s.deviceDetailReorgStarted);
      }
    }
  }

  Future<void> _editAddress(TrustedPeerRecordDto peer) async {
    final l10n = context.l10n;
    final ctrl = TextEditingController(text: peer.endpointAddr ?? '');
    final updated = await showDialog<String>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(l10n.deviceDetailAddressTitle),
        content: TextField(
          controller: ctrl,
          autofocus: true,
          decoration: InputDecoration(
            labelText: l10n.deviceDetailAddressLabel,
            hintText: '192.168.1.42:49210',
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
            child: Text(l10n.commonSave),
          ),
        ],
      ),
    );
    if (updated != null && mounted) {
      try {
        await widget.controller.updatePeerEndpoint(peer.deviceId, updated);
        if (mounted) {
          showAppSnack(
            context,
            context.l10n.deviceDetailAddressUpdated(peer.effectiveDisplayName),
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
  }

  Future<void> _confirmRevoke(TrustedPeerRecordDto peer) async {
    final l10n = context.l10n;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(l10n.deviceDetailRevokeTitle(peer.effectiveDisplayName)),
        content: Text(l10n.deviceDetailRevokeBody),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(false),
            child: Text(l10n.commonCancel),
          ),
          FilledButton(
            style: FilledButton.styleFrom(
              backgroundColor: Theme.of(ctx).colorScheme.error,
            ),
            onPressed: () => Navigator.of(ctx).pop(true),
            child: Text(l10n.deviceDetailRevokeButton),
          ),
        ],
      ),
    );
    if (confirmed == true && mounted) {
      try {
        await widget.controller.revokePeerTrust(peer.deviceId);
        if (mounted) {
          showAppSnack(
            context,
            context.l10n.deviceDetailRevokedSnack(peer.effectiveDisplayName),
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
  }

  Future<void> _confirmDelete(TrustedPeerRecordDto peer) async {
    final l10n = context.l10n;
    final myId = widget.controller.myDeviceId;
    final peerContracts = widget.controller.contracts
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
    if (confirmed == true && mounted) {
      try {
        await widget.controller.deletePeer(peer);
        if (mounted) {
          final s = context.l10n;
          showAppSnack(
            context,
            hasSyncs
                ? s.devicesDeletedSnack(peer.effectiveDisplayName)
                : s.devicesRemovedSnack(peer.effectiveDisplayName),
          );
          Navigator.of(context).pop();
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

  void _openContract(ContractModel contract) {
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
                onOpenLogs: () {
                  Navigator.of(context).push(
                    MaterialPageRoute<void>(
                      builder: (_) => LogsScreen(controller: widget.controller),
                    ),
                  );
                },
              ),
      ),
    );
  }

  void _openShareWithPeer(TrustedPeerRecordDto peer) {
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (_) => NewSyncWizardScreen(
          controller: widget.controller,
          initialPeerId: peer.deviceId,
        ),
      ),
    );
  }

  void _openSendFilesToPeer(TrustedPeerRecordDto peer) {
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (_) => NewSyncWizardScreen(
          controller: widget.controller,
          initialPeerId: peer.deviceId,
          initialOneTime: true,
        ),
      ),
    );
  }

  void _openDirectLink({int initialMode = 0}) {
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (_) => DirectLinkScreen(
          controller: widget.controller,
          initialMode: initialMode,
        ),
      ),
    );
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

  String _connectionSummary(AppLocalizations l10n, PeerReachabilityInfo info) =>
      switch (info.state) {
        PeerReachabilityState.directLink => l10n.deviceDetailConnectedDirect,
        PeerReachabilityState.onlineWifi => l10n.deviceDetailConnectedWifi,
        PeerReachabilityState.checking => l10n.deviceDetailCheckingConn,
        PeerReachabilityState.offline => l10n.deviceDetailOfflineStatus,
        PeerReachabilityState.revoked => l10n.deviceDetailRevokedStatus,
      };

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: widget.controller,
      builder: (context, _) {
        final l10n = context.l10n;
        final peer = _findPeer();
        final t = context.orc;

        if (peer == null) {
          return Scaffold(
            appBar: AppBar(title: Text(l10n.deviceDetailTitle)),
            body: EmptyStateView(
              icon: Icons.devices_outlined,
              title: l10n.deviceDetailNotFound,
              subtitle: l10n.deviceDetailNotFoundSub,
            ),
          );
        }

        final reachability = widget.controller.peerReachabilityFor(peer);
        final activeAddr = reachability.activeEndpoint ?? peer.endpointAddr;
        final peerContracts = widget.controller.contracts
            .where((c) =>
                (c.sourceDeviceId == peer.deviceId ||
                    c.targetDeviceId == peer.deviceId) &&
                !c.oneTime)
            .toList(growable: false);
        final shortCode =
            PairingInviteCodec.formatVerificationCode(peer.certFingerprintBlake3);

        return Scaffold(
          key: const Key('device_detail_screen'),
          appBar: AppBar(title: Text(peer.effectiveDisplayName)),
          body: Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 760),
              child: ListView(
                padding: EdgeInsets.fromLTRB(
                  16,
                  14,
                  16,
                  scrollBottomPadding(context),
                ),
                children: [
                  // 1. Identity Card
                  _sectionLabel(context, l10n.deviceDetailSectionIdentity),
                  OrcCard(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Row(
                          children: [
                            OrcStatusLed(
                              color: _ledFor(reachability.state),
                              size: 11,
                            ),
                            const SizedBox(width: 10),
                            Expanded(
                              child: Column(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: [
                                  Text(
                                    peer.effectiveDisplayName,
                                    style: Theme.of(context)
                                        .textTheme
                                        .titleLarge
                                        ?.copyWith(fontWeight: FontWeight.w700),
                                  ),
                                  if (peer.hasCustomAlias)
                                    Text(
                                      l10n.deviceDetailOriginalName(
                                        peer.displayName,
                                      ),
                                      style: TextStyle(
                                        fontSize: 12.5,
                                        color: t.textSecondary,
                                      ),
                                    ),
                                ],
                              ),
                            ),
                            OrcPill(
                              label: reachability.localizedStatusLabel(l10n),
                              tone: _pillToneFor(reachability.state),
                              led: _ledFor(reachability.state),
                            ),
                          ],
                        ),
                        const SizedBox(height: 12),
                        Wrap(
                          spacing: 8,
                          runSpacing: 6,
                          children: [
                            OrcButton(
                              key: const Key('edit_peer_alias_button'),
                              label: peer.hasCustomAlias
                                  ? l10n.deviceDetailEditNickname
                                  : l10n.deviceDetailSetNickname,
                              icon: Icons.edit_outlined,
                              variant: OrcButtonVariant.steel,
                              size: OrcButtonSize.sm,
                              onPressed: () => _editAlias(peer),
                            ),
                            if (peer.hasCustomAlias)
                              OrcButton(
                                key: const Key('clear_peer_alias_button'),
                                label: l10n.deviceDetailClearNickname,
                                icon: Icons.clear,
                                variant: OrcButtonVariant.outline,
                                size: OrcButtonSize.sm,
                                onPressed: () => _applyAliasChange(peer, null),
                              ),
                          ],
                        ),
                        const SizedBox(height: 14),
                        Text(
                          l10n.securityCodeLabel,
                          style: TextStyle(
                            fontSize: 11.5,
                            fontWeight: FontWeight.w600,
                            color: t.textSecondary,
                          ),
                        ),
                        const SizedBox(height: 6),
                        OrcWell(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Row(
                                children: [
                                  Expanded(
                                    child: Text(
                                      shortCode,
                                      style: OrcTypography.mono(
                                        fontSize: 14,
                                        fontWeight: FontWeight.w700,
                                        color: t.amberText,
                                      ),
                                    ),
                                  ),
                                  IconButton(
                                    tooltip: l10n.securityCodeCopyFull,
                                    icon: const Icon(
                                      Icons.copy_outlined,
                                      size: 16,
                                    ),
                                    onPressed: () {
                                      Clipboard.setData(
                                        ClipboardData(
                                          text: peer.certFingerprintBlake3,
                                        ),
                                      );
                                      showAppSnack(
                                        context,
                                        l10n.securityCodeCopied,
                                      );
                                    },
                                  ),
                                  TextButton(
                                    onPressed: () => setState(
                                      () => _showFullFingerprint =
                                          !_showFullFingerprint,
                                    ),
                                    child: Text(
                                      _showFullFingerprint
                                          ? l10n.commonHide
                                          : l10n.commonFull,
                                    ),
                                  ),
                                ],
                              ),
                              if (_showFullFingerprint) ...[
                                const SizedBox(height: 4),
                                SelectableText(
                                  peer.certFingerprintBlake3,
                                  style: OrcTypography.mono(
                                    fontSize: 11,
                                    color: t.textSecondary,
                                  ),
                                ),
                              ],
                            ],
                          ),
                        ),
                        const SizedBox(height: 8),
                        Text(
                          l10n.deviceDetailPairedAt(peer.pairedAt),
                          style: OrcTypography.mono(
                            fontSize: 11.5,
                            color: t.textMuted,
                          ),
                        ),
                      ],
                    ),
                  ),

                  const SizedBox(height: 18),

                  // 2. Connection & Direct Link Card
                  _sectionLabel(context, l10n.deviceDetailSectionConnectivity),
                  OrcCard(
                    key: const Key('peer_connection_status_card'),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Row(
                          children: [
                            Expanded(
                              child: Column(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: [
                                  Text(
                                    _connectionSummary(l10n, reachability),
                                    style: TextStyle(
                                      fontSize: 14,
                                      fontWeight: FontWeight.w600,
                                      color: t.textPrimary,
                                    ),
                                  ),
                                  const SizedBox(height: 4),
                                  Text(
                                    activeAddr ?? l10n.deviceDetailNoAddress,
                                    style: OrcTypography.mono(
                                      fontSize: 12,
                                      color: t.textSecondary,
                                    ),
                                  ),
                                  if (reachability.isReachable &&
                                      reachability.availableCapacityBytes !=
                                          null) ...[
                                    const SizedBox(height: 3),
                                    Text(
                                      l10n.deviceDetailFreeStorage(
                                        formatBytes(
                                          reachability.availableCapacityBytes!,
                                        ),
                                      ),
                                      style: OrcTypography.mono(
                                        fontSize: 11.5,
                                        color: t.statusGreen,
                                      ),
                                    ),
                                  ],
                                  if (!peer.revoked &&
                                      reachability.udpHeardRecently) ...[
                                    const SizedBox(height: 6),
                                    Container(
                                      key: const Key(
                                        'peer_udp_firewall_hint_banner',
                                      ),
                                      padding: const EdgeInsets.all(8),
                                      decoration: BoxDecoration(
                                        color: t.amberTint,
                                        borderRadius: BorderRadius.circular(8),
                                        border: Border.all(
                                          color: t.amberBorder,
                                        ),
                                      ),
                                      child: Text(
                                        l10n.deviceDetailFirewallWarn(
                                          reachability.lastUdpEndpoint ??
                                              activeAddr ??
                                              l10n.deviceDetailLocalNetwork,
                                          peer.effectiveDisplayName,
                                        ),
                                        style: TextStyle(
                                          fontSize: 11.5,
                                          color: t.amberText,
                                        ),
                                      ),
                                    ),
                                  ],
                                ],
                              ),
                            ),
                            if (!peer.revoked)
                              OrcButton(
                                key: const Key(
                                  'refresh_peer_reachability_button',
                                ),
                                label: l10n.deviceDetailCheckNow,
                                icon: Icons.refresh,
                                loading: _refreshingStatus,
                                variant: OrcButtonVariant.steel,
                                size: OrcButtonSize.sm,
                                onPressed: _refreshingStatus
                                    ? null
                                    : () =>
                                        _refreshStatus(discoverIfNeeded: true),
                              ),
                          ],
                        ),
                        if (!peer.revoked) ...[
                          const SizedBox(height: 12),
                          Wrap(
                            spacing: 8,
                            runSpacing: 6,
                            children: [
                              OrcButton(
                                label: l10n.deviceDetailEditAddress,
                                icon: Icons.edit_location_alt_outlined,
                                variant: OrcButtonVariant.steel,
                                size: OrcButtonSize.sm,
                                onPressed: () => _editAddress(peer),
                              ),
                              if (widget.controller.isDirectLinkSupported &&
                                  reachability.hasDirectCredentials &&
                                  reachability.state !=
                                      PeerReachabilityState.directLink)
                                OrcButton(
                                  key: const Key(
                                    'peer_sheet_connect_direct_button',
                                  ),
                                  label: l10n.devicesConnectDirect,
                                  icon: Icons.wifi_tethering,
                                  variant: OrcButtonVariant.primary,
                                  size: OrcButtonSize.sm,
                                  onPressed: widget.controller.isDirectLinkBusy
                                      ? null
                                      : () async {
                                          try {
                                            await widget.controller
                                                .connectDirectToPeer(peer);
                                            if (context.mounted) {
                                              showAppSnack(
                                                context,
                                                context.l10n
                                                    .devicesConnectedDirectly(
                                                  peer.effectiveDisplayName,
                                                ),
                                              );
                                            }
                                          } catch (e) {
                                            if (context.mounted) {
                                              showAppSnack(
                                                context,
                                                ErrorTranslator.translate(
                                                  e,
                                                  l10n: context.l10n,
                                                ).detail,
                                                isError: true,
                                              );
                                            }
                                          }
                                        },
                                ),
                              if (widget.controller.isDirectLinkSupported) ...[
                                OrcButton(
                                  label: l10n.deviceDetailHostDirect,
                                  icon: Icons.qr_code_2,
                                  variant: OrcButtonVariant.outline,
                                  size: OrcButtonSize.sm,
                                  onPressed: () =>
                                      _openDirectLink(initialMode: 0),
                                ),
                                OrcButton(
                                  label: l10n.deviceDetailScanDirect,
                                  icon: Icons.qr_code_scanner,
                                  variant: OrcButtonVariant.outline,
                                  size: OrcButtonSize.sm,
                                  onPressed: () =>
                                      _openDirectLink(initialMode: 1),
                                ),
                              ],
                            ],
                          ),
                        ],
                      ],
                    ),
                  ),

                  const SizedBox(height: 18),

                  // 3. Folders Synced with This Device
                  _sectionLabel(
                    context,
                    l10n.deviceDetailSectionFolders(peer.effectiveDisplayName),
                  ),
                  OrcCard(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        if (peerContracts.isEmpty)
                          Padding(
                            padding: const EdgeInsets.symmetric(vertical: 8),
                            child: Text(
                              l10n.deviceDetailNoFolders(
                                peer.effectiveDisplayName,
                              ),
                              style: TextStyle(
                                color: t.textSecondary,
                                fontSize: 13,
                              ),
                            ),
                          )
                        else
                          for (var i = 0; i < peerContracts.length; i++) ...[
                            if (i > 0) const Divider(height: 14),
                            _buildContractRow(context, peerContracts[i]),
                          ],
                        if (!peer.revoked) ...[
                          const SizedBox(height: 12),
                          OrcButton(
                            key: const Key('device_detail_send_files_button'),
                            label: l10n.deviceDetailSendOnceTo(
                              peer.effectiveDisplayName,
                            ),
                            icon: Icons.send_outlined,
                            variant: OrcButtonVariant.primary,
                            size: OrcButtonSize.md,
                            expand: true,
                            onPressed: () => _openSendFilesToPeer(peer),
                          ),
                          const SizedBox(height: 8),
                          OrcButton(
                            key: const Key('device_detail_share_folder_button'),
                            label: l10n.deviceDetailShareWith(
                              peer.effectiveDisplayName,
                            ),
                            icon: Icons.add,
                            variant: OrcButtonVariant.olive,
                            size: OrcButtonSize.md,
                            expand: true,
                            onPressed: () => _openShareWithPeer(peer),
                          ),
                        ],
                      ],
                    ),
                  ),

                  const SizedBox(height: 18),

                  // 4. Trust & Danger Zone
                  _sectionLabel(context, l10n.deviceDetailSectionTrust),
                  OrcCard(
                    tone: OrcCardTone.error,
                    child: Row(
                      children: [
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text(
                                peer.revoked
                                    ? l10n.deviceDetailRevokedCardTitle
                                    : l10n.deviceDetailRevokeCardTitle,
                                style: TextStyle(
                                  fontWeight: FontWeight.w700,
                                  color: t.textPrimary,
                                ),
                              ),
                              const SizedBox(height: 2),
                              Text(
                                peer.revoked
                                    ? l10n.deviceDetailRevokedCardBody
                                    : l10n.deviceDetailRevokeCardBody,
                                style: TextStyle(
                                  fontSize: 12.5,
                                  color: t.textSecondary,
                                ),
                              ),
                            ],
                          ),
                        ),
                        const SizedBox(width: 12),
                        if (!peer.revoked)
                          OrcButton(
                            key: const Key('revoke_peer_trust_button'),
                            label: l10n.deviceDetailRevokeButton,
                            icon: Icons.link_off,
                            variant: OrcButtonVariant.danger,
                            size: OrcButtonSize.sm,
                            onPressed: () => _confirmRevoke(peer),
                          )
                        else
                          OrcButton(
                            key: const Key('remove_peer_device_button'),
                            label: l10n.devicesRemoveConfirm,
                            icon: Icons.delete_outline,
                            variant: OrcButtonVariant.danger,
                            size: OrcButtonSize.sm,
                            onPressed: () => _confirmDelete(peer),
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

  Widget _buildContractRow(BuildContext context, ContractModel contract) {
    final l10n = context.l10n;
    final t = context.orc;
    final isIncoming = contract.isTargetFor(widget.controller.myDeviceId);
    final committed = contract.progress?.committedCount ?? 0;

    return InkWell(
      onTap: () => _openContract(contract),
      borderRadius: BorderRadius.circular(8),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 6),
        child: Row(
          children: [
            OrcPill(
              label: isIncoming ? l10n.commonReceiving : l10n.commonSending,
              tone: isIncoming ? OrcPillTone.amber : OrcPillTone.olive,
            ),
            const SizedBox(width: 10),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    contract.mappingLabel,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(
                      fontWeight: FontWeight.w600,
                      color: t.textPrimary,
                    ),
                  ),
                  Text(
                    l10n.deviceDetailRuleSubtitle(
                      contract.localizedStateLabel(l10n),
                      l10n.commonFileCount(committed),
                    ),
                    style: TextStyle(fontSize: 12, color: t.textSecondary),
                  ),
                ],
              ),
            ),
            Icon(Icons.chevron_right, size: 18, color: t.textMuted),
          ],
        ),
      ),
    );
  }

  Widget _sectionLabel(BuildContext context, String text) {
    final t = context.orc;
    return Padding(
      padding: const EdgeInsets.fromLTRB(4, 2, 4, 8),
      child: Text(
        text.toUpperCase(),
        style: TextStyle(
          fontSize: 11.5,
          letterSpacing: 0.8,
          color: t.amberText,
          fontWeight: FontWeight.w700,
        ),
      ),
    );
  }
}
