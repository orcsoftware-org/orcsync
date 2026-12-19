import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:qr_flutter/qr_flutter.dart';

import '../models/orcsync_models.dart';
import '../models/pairing_invite_codec.dart';
import '../state/app_controller.dart';
import '../widgets/common_widgets.dart';

/// Android-only Wi-Fi Direct ("Direct Link") screen (ADR-0005 D2–D6).
///
/// Two clean modes:
/// - **Host Direct Link**: starts a local Wi-Fi Direct group with persistent
///   credentials, displays the compact `orcsync://direct?v=1` QR for first-time /
///   new devices, and approves incoming pairing requests in place.
/// - **Join / Reconnect**: 1-tap **Connect Direct** cards for paired peers with
///   saved Direct credentials, plus **Scan Direct Link QR** for new or rotated peers.
class DirectLinkScreen extends StatefulWidget {
  final AppController controller;
  final int initialMode; // 0 = Host, 1 = Join / Reconnect

  const DirectLinkScreen({
    super.key,
    required this.controller,
    this.initialMode = 0,
  });

  @override
  State<DirectLinkScreen> createState() => _DirectLinkScreenState();
}

class _DirectLinkScreenState extends State<DirectLinkScreen> {
  late int _mode;
  final TextEditingController _pasteCtrl = TextEditingController();
  bool _showManualPaste = false;
  String? _errorText;
  String? _connectingPeerId;

  // Host incoming pairing approval polling
  Timer? _incomingPollTimer;
  List<PendingPairingRequestModel> _incomingRequests = const [];

  // Joiner unpaired Pairing v2 polling
  DirectLinkJoinResult? _pendingUnpairedJoin;
  Timer? _outboundPollTimer;

  AppController get c => widget.controller;

  @override
  void initState() {
    super.initState();
    _mode = widget.initialMode;
    if (c.isDirectLinkActive && c.directLinkState.isHost) {
      _mode = 0;
      _startIncomingRequestPolling();
    } else if (c.isDirectLinkActive && c.directLinkState.isJoiner) {
      _mode = 1;
    }
  }

  @override
  void dispose() {
    _incomingPollTimer?.cancel();
    _outboundPollTimer?.cancel();
    _pasteCtrl.dispose();
    super.dispose();
  }

  void _startIncomingRequestPolling() {
    _incomingPollTimer?.cancel();
    _incomingPollTimer = Timer.periodic(
      const Duration(milliseconds: 1200),
      (_) => _pollIncomingRequests(),
    );
    unawaited(_pollIncomingRequests());
  }

  Future<void> _pollIncomingRequests() async {
    if (!mounted || !c.isDirectLinkActive || !c.directLinkState.isHost) return;
    unawaited(c.syncDirectLinkHostState());
    try {
      final items = await c.fetchPendingPairingRequests();
      if (mounted) setState(() => _incomingRequests = items);
    } catch (_) {}
  }

  Future<void> _startHost() async {
    setState(() => _errorText = null);
    try {
      await c.startDirectHost();
      if (mounted) {
        _startIncomingRequestPolling();
        showAppSnack(context, 'Direct Link is active — ready for another phone');
      }
    } catch (e) {
      if (mounted) {
        setState(() => _errorText = _friendlyMessage(e));
      }
    }
  }

  Future<void> _endDirectLink() async {
    _incomingPollTimer?.cancel();
    _outboundPollTimer?.cancel();
    setState(() {
      _pendingUnpairedJoin = null;
      _incomingRequests = const [];
      _errorText = null;
    });
    await c.stopDirectLink();
    if (mounted) {
      showAppSnack(context, 'Direct Link ended');
    }
  }

  Future<void> _approveIncoming(PendingPairingRequestModel req) async {
    try {
      await c.approvePendingPairing(req.requestId);
      if (mounted) {
        setState(() {
          _incomingRequests = _incomingRequests
              .where((r) => r.requestId != req.requestId)
              .toList();
        });
        showAppSnack(context, 'Paired with ${req.peerDisplayName} over Direct Link!');
        await c.refreshDirectHostQr();
      }
    } catch (e) {
      if (mounted) {
        showAppSnack(context, ErrorTranslator.translate(e).detail, isError: true);
      }
    }
  }

  Future<void> _rejectIncoming(PendingPairingRequestModel req) async {
    try {
      await c.rejectPendingPairing(req.requestId);
      if (mounted) {
        setState(() {
          _incomingRequests = _incomingRequests
              .where((r) => r.requestId != req.requestId)
              .toList();
        });
      }
    } catch (_) {}
  }

  Future<void> _connectDirectToPeer(TrustedPeerModel peer) async {
    setState(() {
      _errorText = null;
      _connectingPeerId = peer.deviceId;
    });
    try {
      await c.connectDirectToPeer(peer);
      if (mounted) {
        showAppSnack(
          context,
          'Connected directly to ${peer.displayName} — ready to sync!',
        );
      }
    } catch (e) {
      if (mounted) {
        setState(() => _errorText = _friendlyMessage(e));
      }
    } finally {
      if (mounted) setState(() => _connectingPeerId = null);
    }
  }

  Future<void> _scanDirectQr() async {
    setState(() => _errorText = null);
    try {
      final scanned = await c.platformIo.scanQrCodeIfSupported();
      if (scanned == null || scanned.trim().isEmpty || !mounted) return;
      await _handleRawDirectQr(scanned);
    } catch (e) {
      if (mounted) {
        setState(() => _errorText = _friendlyMessage(e));
      }
    }
  }

  Future<void> _handleRawDirectQr(String raw) async {
    setState(() => _errorText = null);
    final DirectLinkInviteModel? invite;
    try {
      invite = PairingInviteCodec.tryDecodeDirectLink(raw);
    } on FormatException catch (e) {
      setState(() => _errorText = e.message);
      return;
    }
    if (invite == null) {
      setState(() {
        _errorText =
            'Not an ORCSync Direct Link QR code. Scan the QR shown under Host Direct Link on the other phone.';
      });
      return;
    }

    try {
      final result = await c.joinDirectLinkFromQr(invite);
      if (!mounted) return;
      _pasteCtrl.clear();
      if (result.alreadyTrusted) {
        showAppSnack(
          context,
          'Connected directly to ${result.peerDisplayName}!',
        );
        return;
      }

      // Unpaired device: wait for Host to tap Trust / Approve.
      setState(() => _pendingUnpairedJoin = result);
      _beginPollingUnpairedJoin(result);
    } catch (e) {
      if (mounted) {
        setState(() => _errorText = _friendlyMessage(e));
      }
    }
  }

  void _beginPollingUnpairedJoin(DirectLinkJoinResult join) {
    final session = join.pendingPairingSession;
    if (session == null) return;
    _outboundPollTimer?.cancel();
    _outboundPollTimer = Timer.periodic(
      const Duration(milliseconds: 1200),
      (_) async {
        if (!mounted || _pendingUnpairedJoin == null) {
          _outboundPollTimer?.cancel();
          return;
        }
        try {
          final status = await c.pollOutboundPairingV2(
            session,
            autoTrustOnApproved: true,
          );
          if (!mounted) return;
          if (status == 'approved') {
            _outboundPollTimer?.cancel();
            String? directSetupWarning;
            try {
              await c.completeDirectLinkPairingAfterApproval(
                peerDeviceId: join.peerDeviceId,
                peerDisplayName: join.peerDisplayName,
                hostIp: join.hostIp ?? '192.168.49.1',
                peerPort: join.peerPort,
                ssid: join.directSsid ?? '',
                passphrase: join.directPassphrase ?? '',
              );
            } catch (e) {
              directSetupWarning = _friendlyMessage(e);
            }
            if (mounted) {
              setState(() {
                _pendingUnpairedJoin = null;
                if (directSetupWarning != null) {
                  _errorText =
                      'Paired with ${join.peerDisplayName}, but Direct Link setup failed: $directSetupWarning';
                }
              });
              if (directSetupWarning == null) {
                showAppSnack(
                  context,
                  'Paired & connected directly to ${join.peerDisplayName}!',
                );
              }
            }
          } else if (status == 'rejected' || status == 'expired') {
            _outboundPollTimer?.cancel();
            setState(() {
              _pendingUnpairedJoin = null;
              _errorText = status == 'rejected'
                  ? '${join.peerDisplayName} declined the pairing request.'
                  : 'The Direct Link QR expired. Refresh the QR on the Host phone and try again.';
            });
          }
        } catch (_) {}
      },
    );
  }

  String _friendlyMessage(Object e) {
    if (e is DirectLinkSecurityException) return e.message;
    if (e is PlatformException) return e.message ?? e.code;
    return ErrorTranslator.translate(e).detail;
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: c,
      builder: (context, _) {
        final scheme = Theme.of(context).colorScheme;
        return Scaffold(
          appBar: AppBar(title: const Text('Direct Link')),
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
                  SegmentedButton<int>(
                    segments: const [
                      ButtonSegment(
                        value: 0,
                        icon: Icon(Icons.wifi_tethering),
                        label: Text('Host Direct Link'),
                      ),
                      ButtonSegment(
                        value: 1,
                        icon: Icon(Icons.phonelink_ring_outlined),
                        label: Text('Join / Reconnect'),
                      ),
                    ],
                    selected: {_mode},
                    onSelectionChanged: (s) => setState(() => _mode = s.first),
                  ),
                  if (_errorText != null) ...[
                    const SizedBox(height: 12),
                    Card(
                      color: scheme.errorContainer,
                      child: Padding(
                        padding: const EdgeInsets.all(12),
                        child: Row(
                          children: [
                            Icon(Icons.error_outline, color: scheme.onErrorContainer),
                            const SizedBox(width: 10),
                            Expanded(
                              child: Text(
                                _errorText!,
                                style: TextStyle(color: scheme.onErrorContainer),
                              ),
                            ),
                          ],
                        ),
                      ),
                    ),
                  ],
                  const SizedBox(height: 16),
                  if (_mode == 0) _buildHostTab(context) else _buildJoinTab(context),
                ],
              ),
            ),
          ),
        );
      },
    );
  }

  Widget _buildHostTab(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final isHosting = c.isDirectLinkActive && c.directLinkState.isHost;

    if (!isHosting) {
      return Card(
        child: Padding(
          padding: const EdgeInsets.all(20),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Icon(Icons.wifi_tethering, size: 44, color: scheme.primary),
              const SizedBox(height: 12),
              Text(
                'Sync phone-to-phone without Wi-Fi',
                textAlign: TextAlign.center,
                style: Theme.of(context).textTheme.titleMedium?.copyWith(
                      fontWeight: FontWeight.w700,
                    ),
              ),
              const SizedBox(height: 8),
              Text(
                'Start a private Wi-Fi Direct link on this phone. Already-paired phones can reconnect with 1 tap — no Settings screen or QR scan required. New phones can scan the QR once to pair and sync.',
                textAlign: TextAlign.center,
                style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
              ),
              const SizedBox(height: 20),
              FilledButton.icon(
                key: const Key('start_direct_host_button'),
                onPressed: c.isDirectLinkBusy ? null : _startHost,
                icon: c.isDirectLinkBusy
                    ? const SizedBox(
                        width: 16,
                        height: 16,
                        child: CircularProgressIndicator(strokeWidth: 2),
                      )
                    : const Icon(Icons.wifi_tethering),
                label: Text(
                  c.isDirectLinkBusy ? 'Starting Direct Link…' : 'Start Direct Link',
                ),
              ),
            ],
          ),
        ),
      );
    }

    final qrPayload = c.directLinkQrPayload;
      final connectedCount = c.directLinkState.clientCount;
      final connectedPeerLabel = c.directLinkPeerName;

      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Card(
            color: const Color(0xFF4F46E5).withValues(alpha: 0.1),
            child: ListTile(
              leading: const Icon(Icons.wifi_tethering, color: Color(0xFF4F46E5)),
              title: Text(
                connectedPeerLabel != null && connectedPeerLabel.isNotEmpty
                    ? 'Direct Link Connected • $connectedPeerLabel'
                    : (connectedCount > 0
                        ? 'Direct Link Connected • $connectedCount device(s)'
                        : 'Hosting Direct Link • Waiting for another phone'),
                style: const TextStyle(fontWeight: FontWeight.w600),
              ),
            subtitle: Text(
              'Network: ${c.directLinkState.ssid ?? "DIRECT-OR"} • Auto-ends after 10 min idle',
            ),
          ),
        ),
        for (final req in _incomingRequests) ...[
          const SizedBox(height: 12),
          Card(
            color: scheme.primaryContainer.withValues(alpha: 0.65),
            child: ListTile(
              leading: Icon(Icons.verified_user_outlined, color: scheme.primary),
              title: Text(
                '${req.peerDisplayName} wants to pair',
                style: const TextStyle(fontWeight: FontWeight.w700),
              ),
              subtitle: Text('Verification code: ${req.sasCode}'),
              trailing: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  TextButton(
                    onPressed: () => _rejectIncoming(req),
                    child: const Text('Reject'),
                  ),
                  FilledButton(
                    onPressed: () => _approveIncoming(req),
                    child: const Text('Trust'),
                  ),
                ],
              ),
            ),
          ),
        ],
        const SizedBox(height: 12),
        if (qrPayload != null)
          Card(
            child: Padding(
              padding: const EdgeInsets.all(20),
              child: Column(
                children: [
                  Text(
                    'First-time or new device? Scan this QR',
                    style: Theme.of(context).textTheme.titleSmall?.copyWith(
                          fontWeight: FontWeight.w600,
                        ),
                  ),
                  const SizedBox(height: 12),
                  Container(
                    padding: const EdgeInsets.all(12),
                    decoration: BoxDecoration(
                      color: Colors.white,
                      borderRadius: BorderRadius.circular(12),
                    ),
                    child: QrImageView(
                      data: qrPayload,
                      version: QrVersions.auto,
                      size: 220,
                    ),
                  ),
                  const SizedBox(height: 12),
                  Text(
                    'Already-paired phones with Direct Link saved can tap "Connect Direct" without scanning.',
                    textAlign: TextAlign.center,
                    style: Theme.of(context).textTheme.bodySmall?.copyWith(
                          color: scheme.onSurfaceVariant,
                        ),
                  ),
                  const SizedBox(height: 8),
                  OutlinedButton.icon(
                    onPressed: () => c.refreshDirectHostQr(),
                    icon: const Icon(Icons.refresh, size: 18),
                    label: const Text('Refresh QR Token'),
                  ),
                ],
              ),
            ),
          ),
        const SizedBox(height: 12),
        FilledButton.tonalIcon(
          key: const Key('end_direct_link_button'),
          style: FilledButton.styleFrom(foregroundColor: scheme.error),
          onPressed: _endDirectLink,
          icon: const Icon(Icons.stop_circle_outlined),
          label: const Text('End Direct Link'),
        ),
      ],
    );
  }

  Widget _buildJoinTab(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final reconnectPeers = c.directLinkReconnectPeers;
    final isJoined = c.isDirectLinkActive && c.directLinkState.isJoiner;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (isJoined) ...[
          Card(
            color: const Color(0xFF4F46E5).withValues(alpha: 0.1),
            child: ListTile(
              leading: const Icon(Icons.wifi_tethering, color: Color(0xFF4F46E5)),
              title: Text(
                'Connected to ${c.directLinkPeerName ?? "Host"}',
                style: const TextStyle(fontWeight: FontWeight.w600),
              ),
              subtitle: const Text(
                'You can now switch to the Feed tab and share folders directly.',
              ),
              trailing: TextButton(
                onPressed: _endDirectLink,
                child: const Text('End'),
              ),
            ),
          ),
          const SizedBox(height: 12),
        ],
        if (_pendingUnpairedJoin != null) ...[
          Card(
            color: scheme.primaryContainer.withValues(alpha: 0.65),
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Row(
                    children: [
                      const SizedBox(
                        width: 18,
                        height: 18,
                        child: CircularProgressIndicator(strokeWidth: 2),
                      ),
                      const SizedBox(width: 12),
                      Expanded(
                        child: Text(
                          'Waiting for ${_pendingUnpairedJoin!.peerDisplayName} to tap Trust…',
                          style: const TextStyle(fontWeight: FontWeight.w600),
                        ),
                      ),
                    ],
                  ),
                  if (_pendingUnpairedJoin!.pendingPairingSession != null) ...[
                    const SizedBox(height: 8),
                    Text(
                      'Verification code: ${_pendingUnpairedJoin!.pendingPairingSession!.sasCode}',
                      style: Theme.of(context).textTheme.bodyMedium,
                    ),
                  ],
                ],
              ),
            ),
          ),
          const SizedBox(height: 12),
        ],
        if (reconnectPeers.isNotEmpty) ...[
          Text(
            '1-Tap Direct Reconnect',
            style: Theme.of(context).textTheme.titleSmall?.copyWith(
                  fontWeight: FontWeight.w600,
                ),
          ),
          const SizedBox(height: 8),
          for (final peer in reconnectPeers)
            Card(
              margin: const EdgeInsets.only(bottom: 10),
              child: ListTile(
                leading: CircleAvatar(
                  backgroundColor:
                      const Color(0xFF4F46E5).withValues(alpha: 0.14),
                  child: const Icon(
                    Icons.wifi_tethering,
                    color: Color(0xFF4F46E5),
                  ),
                ),
                title: Text(
                  peer.displayName,
                  style: const TextStyle(fontWeight: FontWeight.w600),
                ),
                subtitle: const Text(
                  'Tap Host Direct Link on the other phone, then Connect Direct here.',
                ),
                trailing: FilledButton(
                  key: Key('direct_reconnect_${peer.deviceId}'),
                  onPressed: c.isDirectLinkBusy
                      ? null
                      : () => _connectDirectToPeer(peer),
                  child: _connectingPeerId == peer.deviceId
                      ? const SizedBox(
                          width: 16,
                          height: 16,
                          child: CircularProgressIndicator(strokeWidth: 2),
                        )
                      : const Text('Connect Direct'),
                ),
              ),
            ),
          const SizedBox(height: 12),
        ],
        Card(
          child: Padding(
            padding: const EdgeInsets.all(20),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Text(
                  reconnectPeers.isEmpty
                      ? 'Scan Host Direct Link QR'
                      : 'Or join a new device via QR',
                  style: Theme.of(context).textTheme.titleSmall?.copyWith(
                        fontWeight: FontWeight.w600,
                      ),
                ),
                const SizedBox(height: 6),
                Text(
                  'Scan the QR shown under Host Direct Link on the other Android phone. Works for both already-paired and brand-new phones in one scan.',
                  style: Theme.of(context).textTheme.bodySmall?.copyWith(
                        color: scheme.onSurfaceVariant,
                      ),
                ),
                const SizedBox(height: 14),
                FilledButton.icon(
                  key: const Key('scan_direct_link_qr_button'),
                  onPressed: c.isDirectLinkBusy ? null : _scanDirectQr,
                  icon: const Icon(Icons.qr_code_scanner),
                  label: const Text('Scan Direct Link QR'),
                ),
                const SizedBox(height: 8),
                TextButton(
                  onPressed: () =>
                      setState(() => _showManualPaste = !_showManualPaste),
                  child: Text(
                    _showManualPaste ? 'Hide Manual Code Entry' : 'Paste Code Manually',
                  ),
                ),
                if (_showManualPaste) ...[
                  const SizedBox(height: 8),
                  TextField(
                    key: const Key('direct_link_manual_input'),
                    controller: _pasteCtrl,
                    decoration: const InputDecoration(
                      labelText: 'Direct Link URI',
                      hintText: 'orcsync://direct?v=1&...',
                      border: OutlineInputBorder(),
                    ),
                    maxLines: 2,
                  ),
                  const SizedBox(height: 8),
                  OutlinedButton(
                    key: const Key('direct_link_manual_join_button'),
                    onPressed: c.isDirectLinkBusy
                        ? null
                        : () => _handleRawDirectQr(_pasteCtrl.text),
                    child: const Text('Join with Code'),
                  ),
                ],
              ],
            ),
          ),
        ),
      ],
    );
  }
}
