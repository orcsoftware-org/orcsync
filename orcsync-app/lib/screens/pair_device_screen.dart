import 'dart:async';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:qr_flutter/qr_flutter.dart';

import '../l10n/l10n.dart';
import '../models/orcsync_models.dart';
import '../models/pairing_invite_codec.dart';
import '../state/app_controller.dart';
import '../widgets/common_widgets.dart';

class PairDeviceScreen extends StatefulWidget {
  final AppController controller;
  final int initialTab;

  const PairDeviceScreen({
    super.key,
    required this.controller,
    this.initialTab = 0,
  });

  @override
  State<PairDeviceScreen> createState() => _PairDeviceScreenState();
}

class _PairDeviceScreenState extends State<PairDeviceScreen> {
  late int _segment;
  final TextEditingController _pasteCtrl = TextEditingController();

  // Host v2 QR session
  PairingOfferV2Dto? _offerV2;
  bool _startingV2 = false;
  List<PendingPairingRequestDto> _incomingRequests = const [];
  Timer? _incomingPollTimer;

  // Outbound v2 QR or LAN SAS session
  OutboundPairingSessionModel? _outboundSession;
  DirectLinkJoinResult? _pendingDirectLinkJoin;
  String? _outboundStatus; // 'waiting' | 'sas_verify' | 'approved' | 'rejected' | 'expired'
  Timer? _outboundPollTimer;
  bool _sasLocallyConfirmed = false;

  // Legacy v1 fallback
  PairingOfferDto? _parsedLegacyOffer;
  String? _parseError;
  bool _pairing = false;
  String? _justPairedName;

  @override
  void initState() {
    super.initState();
    _segment = widget.initialTab;
    _startOrRefreshV2Qr();
    _incomingPollTimer = Timer.periodic(const Duration(milliseconds: 1200), (_) {
      _pollIncomingRequests();
    });
    unawaited(widget.controller.discoverLanPeers(reason: 'pair_screen', triggerRefresh: false));
  }

  @override
  void dispose() {
    _incomingPollTimer?.cancel();
    _outboundPollTimer?.cancel();
    _pasteCtrl.dispose();
    unawaited(widget.controller.cancelPairingSessionV2());
    super.dispose();
  }

  Future<void> _startOrRefreshV2Qr() async {
    setState(() => _startingV2 = true);
    try {
      final offer = await widget.controller.startPairingSessionV2();
      if (mounted) setState(() => _offerV2 = offer);
    } catch (_) {
      // Fallback to v1 offer if backend doesn't support v2 yet
    } finally {
      if (mounted) setState(() => _startingV2 = false);
    }
  }

  Future<void> _pollIncomingRequests() async {
    if (!mounted) return;
    try {
      final items = await widget.controller.fetchPendingPairingRequests();
      if (mounted) setState(() => _incomingRequests = items);
    } catch (_) {}
  }

  Future<void> _approveIncoming(PendingPairingRequestDto req) async {
    try {
      await widget.controller.approvePendingPairing(req.requestId);
      if (mounted) {
        setState(() {
          _incomingRequests = _incomingRequests
              .where((r) => r.requestId != req.requestId)
              .toList();
          _justPairedName = req.peerDisplayName;
        });
        showAppSnack(context, context.l10n.pairPairedWith(req.peerDisplayName));
        await _startOrRefreshV2Qr();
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

  Future<void> _rejectIncoming(PendingPairingRequestDto req) async {
    try {
      await widget.controller.rejectPendingPairing(req.requestId);
      if (mounted) {
        setState(() {
          _incomingRequests = _incomingRequests
              .where((r) => r.requestId != req.requestId)
              .toList();
        });
        showAppSnack(
          context,
          context.l10n.pairDeclinedFrom(req.peerDisplayName),
        );
      }
    } catch (_) {}
  }

  void _tryParseInvite(String raw) {
    final l10n = context.l10n;
    final trimmed = raw.trim();
    if (trimmed.isEmpty) {
      setState(() {
        _parsedLegacyOffer = null;
        _parseError = null;
      });
      return;
    }

    // 0. Check Android Wi-Fi Direct ("Direct Link") QR first (`orcsync://direct?v=1&...`, ADR-0005 D3)
    try {
      final direct = PairingInviteCodec.tryDecodeDirectLink(trimmed);
      if (direct != null) {
        if (!widget.controller.isDirectLinkSupported) {
          setState(() {
            _parsedLegacyOffer = null;
            _parseError = l10n.pairDirectAndroidOnly;
          });
          return;
        }
        setState(() {
          _parsedLegacyOffer = null;
          _parseError = null;
        });
        unawaited(_startDirectLinkJoin(direct));
        return;
      }
    } on FormatException catch (e) {
      setState(() {
        _parsedLegacyOffer = null;
        _parseError = e.message;
      });
      return;
    }

    // 1. Check compact v2 invite first (PEM-less, ~150 chars)
    try {
      final v2 = PairingInviteCodec.tryDecodeV2(trimmed);
      if (v2 != null) {
        if (v2.deviceId == widget.controller.myDeviceId) {
          setState(() {
            _parsedLegacyOffer = null;
            _parseError = l10n.pairOwnCodeError;
          });
          return;
        }
        setState(() {
          _parsedLegacyOffer = null;
          _parseError = null;
        });
        unawaited(_startOutboundQrV2(v2));
        return;
      }
    } on FormatException catch (e) {
      setState(() {
        _parsedLegacyOffer = null;
        _parseError = e.message;
      });
      return;
    }

    // 2. Fallback to legacy v1 URI or raw JSON
    try {
      final offer = PairingInviteCodec.decode(trimmed);
      if (offer.deviceId == widget.controller.myDeviceId) {
        setState(() {
          _parsedLegacyOffer = null;
          _parseError = l10n.pairOwnCodeError;
        });
        return;
      }
      setState(() {
        _parsedLegacyOffer = offer;
        _parseError = null;
      });
    } catch (_) {
      setState(() {
        _parsedLegacyOffer = null;
        _parseError = l10n.pairInvalidCode;
      });
    }
  }

  Future<void> _startDirectLinkJoin(DirectLinkInviteModel invite) async {
    _outboundPollTimer?.cancel();
    setState(() {
      _pairing = true;
      _outboundSession = null;
      _pendingDirectLinkJoin = null;
      _outboundStatus = 'waiting';
      _parseError = null;
    });
    try {
      final join = await widget.controller.joinDirectLinkFromQr(invite);
      if (!mounted) return;
      if (join.alreadyTrusted) {
        setState(() {
          _pairing = false;
          _outboundSession = null;
          _outboundStatus = null;
          _justPairedName = join.peerDisplayName;
          _pasteCtrl.clear();
        });
        showAppSnack(
          context,
          context.l10n.pairConnectedDirect(join.peerDisplayName),
        );
        return;
      }
      final session = join.pendingPairingSession;
      if (session == null) {
        setState(() {
          _pairing = false;
          _outboundStatus = null;
        });
        return;
      }
      setState(() {
        _pairing = false;
        _outboundSession = session;
        _pendingDirectLinkJoin = join;
        _outboundStatus = 'waiting';
      });
      _beginPollingOutbound(session, autoTrustOnApproved: true);
    } on DirectLinkSecurityException catch (e) {
      if (mounted) {
        setState(() {
          _pairing = false;
          _outboundStatus = null;
          _parseError = e.message;
        });
      }
    } catch (e) {
      if (mounted) {
        setState(() {
          _pairing = false;
          _outboundStatus = null;
          _parseError = ErrorTranslator.translate(e, l10n: context.l10n).detail;
        });
      }
    }
  }

  Future<void> _startOutboundQrV2(PairingOfferV2Dto offer) async {
    _outboundPollTimer?.cancel();
    setState(() {
      _pairing = true;
      _outboundSession = null;
      _outboundStatus = 'waiting';
      _parseError = null;
    });
    try {
      final session = await widget.controller.initiateQrPairingV2(offer);
      if (!mounted) return;
      if (session.alreadyTrusted) {
        await widget.controller.pairPeer(
          PairingOfferDto(
            deviceId: session.peerDeviceId,
            displayName: session.peerDisplayName,
            certPem: session.peerCertPem,
            certFingerprintBlake3: session.peerCertFingerprintBlake3,
            endpointAddr: session.endpointAddr,
          ),
        );
        if (mounted) {
          setState(() {
            _pairing = false;
            _outboundSession = null;
            _outboundStatus = null;
            _justPairedName = session.peerDisplayName;
            _pasteCtrl.clear();
          });
          showAppSnack(
            context,
            context.l10n.pairPairedWith(session.peerDisplayName),
          );
        }
        return;
      }
      setState(() {
        _pairing = false;
        _outboundSession = session;
        _outboundStatus = 'waiting';
      });
      _beginPollingOutbound(session, autoTrustOnApproved: true);
    } catch (e) {
      if (mounted) {
        setState(() {
          _pairing = false;
          _outboundStatus = null;
          _parseError = ErrorTranslator.translate(e, l10n: context.l10n).detail;
        });
      }
    }
  }

  Future<void> _startOutboundSas(PeerDiscoveryBeaconDto peer) async {
    _outboundPollTimer?.cancel();
    setState(() {
      _pairing = true;
      _outboundSession = null;
      _outboundStatus = null;
      _sasLocallyConfirmed = false;
      _parseError = null;
    });
    try {
      final session = await widget.controller.initiateSasPairingV2(peer.endpointAddr);
      if (!mounted) return;
      setState(() {
        _pairing = false;
        _outboundSession = session;
        _outboundStatus = 'sas_verify';
      });
    } catch (e) {
      if (mounted) {
        setState(() => _pairing = false);
        showAppSnack(
          context,
          ErrorTranslator.translate(e, l10n: context.l10n).detail,
          isError: true,
        );
      }
    }
  }

  Future<void> _confirmOutboundSas() async {
    final session = _outboundSession;
    if (session == null) return;
    setState(() {
      _sasLocallyConfirmed = true;
      _outboundStatus = 'waiting';
    });
    // Persist trust for the peer whose 6-digit SAS code we just verified!
    try {
      await widget.controller.pairPeer(
        PairingOfferDto(
          deviceId: session.peerDeviceId,
          displayName: session.peerDisplayName,
          certPem: session.peerCertPem,
          certFingerprintBlake3: session.peerCertFingerprintBlake3,
          endpointAddr: session.endpointAddr,
        ),
      );
      if (!mounted) return;
      _beginPollingOutbound(session, autoTrustOnApproved: false);
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _sasLocallyConfirmed = false;
        _outboundStatus = 'sas_verify';
      });
      showAppSnack(
        context,
        ErrorTranslator.translate(e, l10n: context.l10n).detail,
        isError: true,
      );
    }
  }

  void _beginPollingOutbound(
    OutboundPairingSessionModel session, {
    required bool autoTrustOnApproved,
  }) {
    _outboundPollTimer?.cancel();
    _outboundPollTimer = Timer.periodic(const Duration(milliseconds: 900), (_) async {
      if (!mounted) return;
      try {
        final st = await widget.controller.pollOutboundPairingV2(
          session,
          autoTrustOnApproved: autoTrustOnApproved,
        );
        if (!mounted) return;
        if (st == 'approved') {
          _outboundPollTimer?.cancel();
          final pendingDirect = _pendingDirectLinkJoin;
          _pendingDirectLinkJoin = null;
          String? directSetupWarning;
          if (pendingDirect != null) {
            try {
              await widget.controller.completeDirectLinkPairingAfterApproval(
                peerDeviceId: pendingDirect.peerDeviceId,
                peerDisplayName: pendingDirect.peerDisplayName,
                hostIp: pendingDirect.hostIp ?? '192.168.49.1',
                peerPort: pendingDirect.peerPort,
                ssid: pendingDirect.directSsid ?? '',
                passphrase: pendingDirect.directPassphrase ?? '',
              );
            } catch (e) {
              directSetupWarning = mounted
                  ? ErrorTranslator.translate(e, l10n: context.l10n).detail
                  : ErrorTranslator.translate(e).detail;
            }
          }
          if (!mounted) return;
          final l10n = context.l10n;
          setState(() {
            _outboundSession = null;
            _outboundStatus = null;
            _justPairedName = session.peerDisplayName;
            _pasteCtrl.clear();
          });
          if (directSetupWarning != null) {
            showAppSnack(
              context,
              l10n.pairDirectWarning(
                session.peerDisplayName,
                directSetupWarning,
              ),
              isError: true,
            );
          } else {
            showAppSnack(
              context,
              pendingDirect != null
                  ? l10n.pairPairedAndDirect(session.peerDisplayName)
                  : l10n.pairPairedWith(session.peerDisplayName),
            );
          }
        } else if (st == 'rejected' || st == 'expired') {
          _outboundPollTimer?.cancel();
          _pendingDirectLinkJoin = null;
          setState(() {
            _outboundSession = null;
            _outboundStatus = null;
          });
          final l10n = context.l10n;
          showAppSnack(
            context,
            st == 'rejected'
                ? l10n.pairPeerDeclined(session.peerDisplayName)
                : l10n.pairSessionExpired,
            isError: true,
          );
        }
      } catch (_) {}
    });
  }

  Future<void> _pasteFromClipboard() async {
    final data = await Clipboard.getData(Clipboard.kTextPlain);
    final text = data?.text ?? '';
    if (text.trim().isEmpty) {
      if (mounted) showAppSnack(context, context.l10n.pairClipboardEmpty);
      return;
    }
    _pasteCtrl.text = text.trim();
    _tryParseInvite(text);
  }

  Future<void> _scanQr() async {
    try {
      final scanned = await widget.controller.platformIo.scanQrCodeIfSupported();
      if (scanned != null && scanned.isNotEmpty) {
        _pasteCtrl.text = scanned;
        _tryParseInvite(scanned);
      }
    } catch (_) {
      if (mounted) {
        showAppSnack(
          context,
          context.l10n.pairScannerUnavailable,
          isError: true,
        );
      }
    }
  }

  Future<void> _confirmAndTrustLegacy() async {
    final offer = _parsedLegacyOffer;
    if (offer == null) return;
    setState(() => _pairing = true);
    try {
      await widget.controller.pairPeer(offer);
      if (mounted) {
        setState(() {
          _justPairedName = offer.displayName;
          _parsedLegacyOffer = null;
          _pasteCtrl.clear();
        });
        showAppSnack(context, context.l10n.pairPairedWith(offer.displayName));
      }
    } catch (e) {
      if (mounted) {
        showAppSnack(
          context,
          ErrorTranslator.translate(e, l10n: context.l10n).detail,
          isError: true,
        );
      }
    } finally {
      if (mounted) setState(() => _pairing = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    final offer = widget.controller.myPairingOffer;

    return AnimatedBuilder(
      animation: widget.controller,
      builder: (context, _) => Scaffold(
        appBar: AppBar(title: Text(l10n.pairTitle)),
        body: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 640),
            child: ListView(
              padding: EdgeInsets.fromLTRB(
                16,
                16,
                16,
                scrollBottomPadding(context),
              ),
              children: [
                // 1-Click Incoming Pairing Request Cards (visible on either tab!)
                for (final req in _incomingRequests)
                  Card(
                    color: Theme.of(context)
                        .colorScheme
                        .primaryContainer
                        .withValues(alpha: 0.55),
                    margin: const EdgeInsets.only(bottom: 14),
                    child: Padding(
                      padding: const EdgeInsets.all(16),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        children: [
                          Row(
                            children: [
                              Icon(
                                req.mode == PendingPairingModeDto.lanSas
                                    ? Icons.wifi
                                    : Icons.qr_code_scanner,
                                color: Theme.of(context).colorScheme.primary,
                              ),
                              const SizedBox(width: 8),
                              Expanded(
                                child: Text(
                                  l10n.devicesWantsToPair(req.peerDisplayName),
                                  style: Theme.of(context).textTheme.titleMedium?.copyWith(
                                        fontWeight: FontWeight.w700,
                                      ),
                                ),
                              ),
                            ],
                          ),
                          const SizedBox(height: 8),
                          Text(
                            req.mode == PendingPairingModeDto.lanSas
                                ? l10n.pairConfirmCode(req.peerDisplayName)
                                : l10n.pairScannedQrCode,
                            style: Theme.of(context).textTheme.bodySmall,
                          ),
                          const SizedBox(height: 6),
                          Text(
                            req.sasCode,
                            textAlign: TextAlign.center,
                            style: Theme.of(context).textTheme.headlineSmall?.copyWith(
                                  fontFamily: 'monospace',
                                  fontWeight: FontWeight.w800,
                                  letterSpacing: 2,
                                ),
                          ),
                          const SizedBox(height: 12),
                          Row(
                            children: [
                              Expanded(
                                child: OutlinedButton(
                                  onPressed: () => _rejectIncoming(req),
                                  child: Text(l10n.commonDecline),
                                ),
                              ),
                              const SizedBox(width: 10),
                              Expanded(
                                flex: 2,
                                child: FilledButton.icon(
                                  key: Key('approve_incoming_pair_${req.requestId}'),
                                  onPressed: () => _approveIncoming(req),
                                  icon: const Icon(Icons.verified_user_outlined, size: 18),
                                  label: Text(
                                    req.mode == PendingPairingModeDto.lanSas
                                        ? l10n.pairCodesMatchTrust
                                        : l10n.pairTrustDevice,
                                  ),
                                ),
                              ),
                            ],
                          ),
                        ],
                      ),
                    ),
                  ),

                SegmentedButton<int>(
                  segments: [
                    ButtonSegment(
                      value: 0,
                      label: Text(l10n.pairTabShowQr),
                      icon: const Icon(Icons.qr_code_2),
                    ),
                    ButtonSegment(
                      value: 1,
                      label: Text(l10n.pairTabAddDevice),
                      icon: const Icon(Icons.add_link),
                    ),
                  ],
                  selected: {_segment},
                  onSelectionChanged: (set) => setState(() => _segment = set.first),
                ),
                const SizedBox(height: 20),
                if (_segment == 0)
                  _buildMyCodeTab(context, offer)
                else
                  _buildAddDeviceTab(context),
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget _buildMyCodeTab(BuildContext context, PairingOfferDto? legacyOffer) {
    final l10n = context.l10n;
    final v2 = _offerV2;
    if (v2 == null && legacyOffer == null) {
      return EmptyStateView(
        icon: Icons.qr_code_2,
        title: l10n.pairPreparingTitle,
        subtitle: l10n.pairPreparingSub,
      );
    }

    final encodedInvite = v2 != null
        ? PairingInviteCodec.encodeV2(v2)
        : PairingInviteCodec.encode(legacyOffer!);
    final displayName = v2?.displayName ?? legacyOffer!.displayName;
    final endpoint =
        v2?.endpointAddr ?? legacyOffer!.endpointAddr ?? l10n.statusOffline;
    final fp = v2?.certFingerprintBlake3 ?? legacyOffer!.certFingerprintBlake3;
    final scheme = Theme.of(context).colorScheme;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Card(
          child: Padding(
            padding: const EdgeInsets.all(20),
            child: Column(
              children: [
                Text(
                  displayName,
                  style: Theme.of(context).textTheme.titleMedium?.copyWith(
                        fontWeight: FontWeight.w600,
                      ),
                ),
                const SizedBox(height: 4),
                Text(
                  endpoint,
                  style: Theme.of(context).textTheme.bodySmall?.copyWith(
                        color: scheme.onSurfaceVariant,
                      ),
                ),
                const SizedBox(height: 16),
                Container(
                  padding: const EdgeInsets.all(14),
                  decoration: BoxDecoration(
                    color: Colors.white,
                    borderRadius: BorderRadius.circular(16),
                  ),
                  child: QrImageView(
                    data: encodedInvite,
                    version: QrVersions.auto,
                    size: 210,
                    backgroundColor: Colors.white,
                  ),
                ),
                const SizedBox(height: 12),
                Text(
                  v2 != null ? l10n.pairQrCaption : l10n.pairQrCaptionSimple,
                  textAlign: TextAlign.center,
                  style: Theme.of(context).textTheme.bodySmall?.copyWith(
                        color: scheme.primary,
                        fontWeight: FontWeight.w600,
                      ),
                ),
                const SizedBox(height: 14),
                VerificationCodeBox(
                  fullFingerprintHex: fp,
                  label: l10n.pairMySecurityCode,
                ),
                const SizedBox(height: 16),
                Row(
                  children: [
                    Expanded(
                      child: FilledButton.icon(
                        onPressed: () {
                          Clipboard.setData(ClipboardData(text: encodedInvite));
                          showAppSnack(context, l10n.pairInviteCopied);
                        },
                        icon: const Icon(Icons.copy_outlined, size: 18),
                        label: Text(l10n.pairCopyInvite),
                      ),
                    ),
                    const SizedBox(width: 8),
                    IconButton.filledTonal(
                      tooltip: l10n.pairRefreshQrTooltip,
                      onPressed: _startingV2 ? null : _startOrRefreshV2Qr,
                      icon: const Icon(Icons.refresh),
                    ),
                  ],
                ),
              ],
            ),
          ),
        ),
        const SizedBox(height: 12),
        Text(
          l10n.pairQrHelper,
          textAlign: TextAlign.center,
          style: Theme.of(context).textTheme.bodySmall?.copyWith(
                color: scheme.onSurfaceVariant,
              ),
        ),
      ],
    );
  }

  Widget _buildAddDeviceTab(BuildContext context) {
    final l10n = context.l10n;
    final scheme = Theme.of(context).colorScheme;
    final myId = widget.controller.myDeviceId;
    final trustedIds = widget.controller.activePeers.map((p) => p.deviceId).toSet();
    final nearbyPeers = widget.controller.discoveredPeers
        .where((p) => p.deviceId != myId && !trustedIds.contains(p.deviceId))
        .toList();

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (_justPairedName != null) ...[
          Card(
            color: const Color(0xFF0F766E).withValues(alpha: 0.1),
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Row(
                children: [
                  const Icon(Icons.check_circle, color: Color(0xFF0F766E)),
                  const SizedBox(width: 10),
                  Expanded(
                    child: Text(
                      l10n.pairSuccessBanner(_justPairedName!),
                      style: const TextStyle(
                        fontWeight: FontWeight.w600,
                        color: Color(0xFF0F766E),
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),
          const SizedBox(height: 14),
        ],

        // Active outbound v2 QR or LAN SAS session status card
        if (_outboundSession != null) ...[
          Card(
            color: scheme.primaryContainer.withValues(alpha: 0.45),
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Text(
                    _outboundStatus == 'sas_verify'
                        ? l10n.pairVerifyWith(_outboundSession!.peerDisplayName)
                        : l10n.pairWaitingForTrust(
                            _outboundSession!.peerDisplayName,
                          ),
                    style: Theme.of(context).textTheme.titleMedium?.copyWith(
                          fontWeight: FontWeight.w700,
                        ),
                  ),
                  const SizedBox(height: 8),
                  Text(
                    l10n.pairVerifyBothScreens,
                    style: Theme.of(context).textTheme.bodySmall,
                  ),
                  const SizedBox(height: 6),
                  Text(
                    _outboundSession!.sasCode,
                    textAlign: TextAlign.center,
                    style: Theme.of(context).textTheme.headlineMedium?.copyWith(
                          fontFamily: 'monospace',
                          fontWeight: FontWeight.w800,
                          letterSpacing: 2,
                        ),
                  ),
                  const SizedBox(height: 14),
                  if (_outboundStatus == 'sas_verify' && !_sasLocallyConfirmed)
                    FilledButton.icon(
                      key: const Key('confirm_sas_trust_button'),
                      onPressed: _confirmOutboundSas,
                      icon: const Icon(Icons.verified_user_outlined),
                      label: Text(l10n.pairCodesMatchTrust),
                    )
                  else
                    const LinearProgressIndicator(),
                ],
              ),
            ),
          ),
          const SizedBox(height: 14),
        ],

        if (Platform.isAndroid) ...[
          FilledButton.icon(
            onPressed: _pairing ? null : _scanQr,
            icon: const Icon(Icons.qr_code_scanner),
            label: Text(l10n.pairScanQrButton),
          ),
          const SizedBox(height: 12),
        ],

        // Nearby on LAN (camera-less Linux <-> Linux pairing via 6-digit SAS!)
        Card(
          child: Padding(
            padding: const EdgeInsets.all(14),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(
                  children: [
                    const Icon(Icons.radar, size: 18),
                    const SizedBox(width: 8),
                    Text(
                      l10n.pairNearbyTitle,
                      style: Theme.of(context).textTheme.titleSmall?.copyWith(
                            fontWeight: FontWeight.w600,
                          ),
                    ),
                    const Spacer(),
                    TextButton(
                      onPressed: widget.controller.isDiscoveringPeers
                          ? null
                          : () => widget.controller
                              .discoverLanPeers(reason: 'pair_scan', triggerRefresh: false),
                      child: Text(
                        widget.controller.isDiscoveringPeers
                            ? l10n.commonScanning
                            : l10n.commonScan,
                      ),
                    ),
                  ],
                ),
                if (nearbyPeers.isEmpty)
                  Text(
                    l10n.pairNoNearby,
                    style: Theme.of(context).textTheme.bodySmall?.copyWith(
                          color: scheme.onSurfaceVariant,
                        ),
                  )
                else
                  for (final peer in nearbyPeers)
                    ListTile(
                      contentPadding: EdgeInsets.zero,
                      leading: const Icon(Icons.devices),
                      title: Text(peer.displayName),
                      subtitle: Text(peer.endpointAddr),
                      trailing: FilledButton.tonal(
                        onPressed: _pairing ? null : () => _startOutboundSas(peer),
                        child: Text(l10n.commonPair),
                      ),
                    ),
              ],
            ),
          ),
        ),
        const SizedBox(height: 12),

        Card(
          child: Padding(
            padding: const EdgeInsets.all(16),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Row(
                  mainAxisAlignment: MainAxisAlignment.spaceBetween,
                  children: [
                    Text(
                      l10n.pairPasteSectionTitle,
                      style: Theme.of(context).textTheme.titleSmall?.copyWith(
                            fontWeight: FontWeight.w600,
                          ),
                    ),
                    TextButton.icon(
                      onPressed: _pasteFromClipboard,
                      icon: const Icon(Icons.content_paste, size: 18),
                      label: Text(l10n.commonPaste),
                    ),
                  ],
                ),
                TextField(
                  key: const Key('paste_invite_field'),
                  controller: _pasteCtrl,
                  minLines: 2,
                  maxLines: 3,
                  decoration: InputDecoration(
                    hintText: l10n.pairPasteHint,
                    border: const OutlineInputBorder(),
                    errorText: _parseError,
                  ),
                  onChanged: _tryParseInvite,
                ),
              ],
            ),
          ),
        ),
        if (_parsedLegacyOffer != null) ...[
          const SizedBox(height: 16),
          Card(
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Text(
                    l10n.pairVerifyIdentityTitle,
                    style: Theme.of(context).textTheme.titleMedium?.copyWith(
                          fontWeight: FontWeight.w600,
                        ),
                  ),
                  const SizedBox(height: 8),
                  Text(
                    '${_parsedLegacyOffer!.displayName} • ${_parsedLegacyOffer!.endpointAddr ?? l10n.pairNoAddress}',
                    style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                          color: scheme.onSurfaceVariant,
                        ),
                  ),
                  const SizedBox(height: 12),
                  VerificationCodeBox(
                    fullFingerprintHex: _parsedLegacyOffer!.certFingerprintBlake3,
                    label: l10n.pairCheckMatchesOn(_parsedLegacyOffer!.displayName),
                  ),
                  const SizedBox(height: 16),
                  FilledButton.icon(
                    key: const Key('confirm_trust_device_button'),
                    onPressed: _pairing ? null : _confirmAndTrustLegacy,
                    icon: _pairing
                        ? const SizedBox(
                            width: 16,
                            height: 16,
                            child: CircularProgressIndicator(strokeWidth: 2),
                          )
                        : const Icon(Icons.verified_user_outlined),
                    label: Text(l10n.pairCodesMatchTrust),
                  ),
                ],
              ),
            ),
          ),
        ],
      ],
    );
  }
}
