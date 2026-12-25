import 'dart:async';

import '../backend/generated/orcsync_api_client.g.dart';
import '../backend/orcsync_backend.dart';
import '../models/orcsync_models.dart';
import '../models/pairing_invite_codec.dart';
import '../services/app_log_store.dart';
import '../services/wifi_direct_service.dart';
import 'peer_reachability_store.dart';

class DirectLinkSecurityException implements Exception {
  final String message;
  const DirectLinkSecurityException(this.message);

  @override
  String toString() => message;
}

class DirectLinkJoinResult {
  final bool alreadyTrusted;
  final String peerDeviceId;
  final String peerDisplayName;
  final OutboundPairingSessionModel? pendingPairingSession;
  final String? hostIp;
  final int peerPort;
  final String? directSsid;
  final String? directPassphrase;

  const DirectLinkJoinResult({
    required this.alreadyTrusted,
    required this.peerDeviceId,
    required this.peerDisplayName,
    this.pendingPairingSession,
    this.hostIp,
    this.peerPort = 49210,
    this.directSsid,
    this.directPassphrase,
  });
}

/// Orchestrates Android Wi-Fi Direct ("Direct Link") Host/Joiner lifecycles,
/// 1-tap reconnect, ephemeral peer endpoints, and idle teardown (ADR-0005 D2–D6).
class DirectLinkController {
  final OrcsyncBackend backend;
  final OrcsyncApiClient api;
  final WifiDirectService wifiDirect;
  final AppLogStore logStore;
  final PeerReachabilityStore reachability;
  final Duration idleTimeout;
  final bool Function() isDisposed;
  final String Function() getMyDeviceId;
  final NodeDiagnostics? Function() getDiagnostics;
  final int? Function() getFixedPeerPort;
  final List<TrustedPeerRecordDto> Function() getPeers;
  final String Function(String deviceId) peerNameFor;
  final bool Function() isTransferOrMigrationActive;
  final bool Function() isForegroundResponderActive;
  final Future<OutboundPairingSessionModel> Function(PairingOfferV2Dto offer)
      initiateQrPairingV2;
  final Future<void> Function({bool silent}) refreshLocalState;
  final Future<void> Function({bool force}) syncPeerControlPlane;
  final Future<void> Function() updateAndroidBackgroundService;
  final void Function() notifyChanged;

  WifiDirectState state = const WifiDirectState.idle();
  String? peerId;
  String? peerName;
  String? qrPayload;
  String? statusMessage;
  bool isBusy = false;

  StreamSubscription<WifiDirectState>? _eventSub;
  Timer? _idleTimer;

  DirectLinkController({
    required this.backend,
    required this.api,
    required this.wifiDirect,
    required this.logStore,
    required this.reachability,
    required this.idleTimeout,
    required this.isDisposed,
    required this.getMyDeviceId,
    required this.getDiagnostics,
    required this.getFixedPeerPort,
    required this.getPeers,
    required this.peerNameFor,
    required this.isTransferOrMigrationActive,
    required this.isForegroundResponderActive,
    required this.initiateQrPairingV2,
    required this.refreshLocalState,
    required this.syncPeerControlPlane,
    required this.updateAndroidBackgroundService,
    required this.notifyChanged,
  });

  bool get isSupported => wifiDirect.isSupported;
  bool get isActive => state.isActive;

  /// Paired non-revoked peers that have cached Direct Link credentials for 1-tap reconnect.
  List<TrustedPeerRecordDto> get reconnectPeers => getPeers()
      .where((p) =>
          !p.revoked &&
          reachability.peerIdsWithDirectCredentials.contains(p.deviceId))
      .toList(growable: false);

  String get bannerSubtitle {
    if (peerName != null && peerName!.isNotEmpty) {
      return peerName!;
    }
    if (state.isHost) {
      if (state.clientCount > 0) {
        return '${state.clientCount} device(s) connected';
      }
      return 'Waiting to join';
    }
    if (state.status == WifiDirectStatus.joining) {
      return 'Connecting…';
    }
    return 'Connected';
  }

  int _localPeerPort() {
    final listen = getDiagnostics()?.peerListenAddr?.trim() ?? '';
    final colon = listen.lastIndexOf(':');
    if (colon > 0 && colon < listen.length - 1) {
      final parsed = int.tryParse(listen.substring(colon + 1));
      if (parsed != null && parsed > 0 && parsed <= 65535) return parsed;
    }
    return getFixedPeerPort() ?? 49210;
  }

  int _portFromEndpoint(String? endpointAddr) {
    final ep = endpointAddr?.trim() ?? '';
    final colon = ep.lastIndexOf(':');
    if (colon > 0 && colon < ep.length - 1) {
      final parsed = int.tryParse(ep.substring(colon + 1));
      if (parsed != null && parsed > 0 && parsed <= 65535) return parsed;
    }
    return 49210;
  }

  /// Hydrates active Wi-Fi Direct (`192.168.49.x`) peer endpoints learned by Rust core
  /// (from Joiner unicast `AnnounceDirectPresence` or mTLS `ReconcileContracts`) so the
  /// Host immediately badges joined peers as **Direct Link** instead of Wi-Fi.
  Future<bool> syncEphemeralEndpointsFromCore() async {
    try {
      final entries = await api.listEphemeralPeerEndpoints();
      var changed = false;
      final nextIds = entries.map((e) => e.peerDeviceId).toSet();
      final peers = getPeers();

      for (final staleId in List<String>.of(reachability.coreEphemeralPeerIds)) {
        if (!nextIds.contains(staleId)) {
          reachability.coreEphemeralPeerIds.remove(staleId);
          if (reachability.directLinkEndpointsByPeerId.remove(staleId) != null) {
            final prev = reachability.byPeerId[staleId];
            if (prev != null && prev.state == PeerReachabilityState.directLink) {
              reachability.byPeerId[staleId] = prev.copyWith(
                state: PeerReachabilityState.offline,
                clearActiveEndpoint: true,
                lastCheckedAt: DateTime.now().toUtc(),
              );
            }
            changed = true;
          }
        }
      }

      for (final entry in entries) {
        final pid = entry.peerDeviceId;
        final ep = entry.endpointAddr;
        final isRevoked = peers.any((p) => p.deviceId == pid && p.revoked);
        if (isRevoked) continue;
        reachability.coreEphemeralPeerIds.add(pid);
        if (reachability.directLinkEndpointsByPeerId[pid] != ep) {
          reachability.directLinkEndpointsByPeerId[pid] = ep;
          changed = true;
        }
        if (reachability.recordPeerReachable(pid, activeEndpoint: ep)) {
          changed = true;
        }
      }

      if (isActive && state.isHost) {
        if (entries.isNotEmpty) {
          final firstId = entries.first.peerDeviceId;
          final label = entries.length == 1
              ? peerNameFor(firstId)
              : '${peerNameFor(firstId)} + ${entries.length - 1} more';
          if (peerId != firstId || peerName != label) {
            peerId = firstId;
            peerName = label;
            changed = true;
          }
        } else if (peerId != null || peerName != null) {
          peerId = null;
          peerName = null;
          changed = true;
        }
      }

      return changed;
    } catch (_) {
      return false;
    }
  }

  /// Lightweight local-only sync called while hosting Direct Link to surface newly
  /// joined Direct Link peers and newly exchanged reverse Direct Link credentials.
  Future<void> syncHostState() async {
    if (isDisposed()) return;
    var changed = await syncEphemeralEndpointsFromCore();
    try {
      final credIds = (await api.listPeerDirectCredentialIds()).toSet();
      if (credIds.length != reachability.peerIdsWithDirectCredentials.length ||
          !credIds.containsAll(reachability.peerIdsWithDirectCredentials)) {
        reachability.peerIdsWithDirectCredentials = credIds;
        reachability.syncMetadataFromLocalState();
        changed = true;
      }
    } catch (_) {}
    if (changed && !isDisposed()) {
      notifyChanged();
    }
  }

  void _ensureEventSubscription() {
    if (!isSupported || _eventSub != null) return;
    _eventSub = wifiDirect.events().listen((event) {
      if (isDisposed()) return;
      final wasActive = state.isActive;
      state = event;
      if (event.status == WifiDirectStatus.disconnected && wasActive) {
        unawaited(_handleUnexpectedDrop());
        return;
      }
      if (event.status == WifiDirectStatus.connected && event.isHost) {
        resetIdleTimer();
        unawaited(syncHostState());
        unawaited(refreshLocalState(silent: true));
        unawaited(syncPeerControlPlane(force: true));
        Future<void>.delayed(const Duration(milliseconds: 900), () {
          if (!isDisposed() && isActive && state.isHost) {
            unawaited(syncHostState());
            unawaited(syncPeerControlPlane(force: true));
          }
        });
      }
      notifyChanged();
    });
  }

  Future<void> _handleUnexpectedDrop() async {
    _cancelIdleTimer();
    state = const WifiDirectState.idle();
    peerId = null;
    peerName = null;
    qrPayload = null;
    statusMessage = 'Direct Link disconnected';
    reachability.clearAllDirectLinkReachability();
    try {
      await api.clearEphemeralPeerEndpoints();
    } catch (_) {}
    await updateAndroidBackgroundService();
    if (!isDisposed()) notifyChanged();
  }

  void resetIdleTimer() {
    _idleTimer?.cancel();
    _idleTimer = null;
    if (isDisposed() || !isActive) return;
    _idleTimer = Timer(idleTimeout, () {
      if (isDisposed() || !isActive) return;
      if (isTransferOrMigrationActive()) {
        resetIdleTimer();
        return;
      }
      logStore.addAppLog(
        LogLevel.info,
        'direct_link',
        'Direct Link idle timeout reached — ending Direct Link automatically',
      );
      unawaited(stop());
    });
  }

  void _cancelIdleTimer() {
    _idleTimer?.cancel();
    _idleTimer = null;
  }

  /// Host mode (Android-only): starts a Wi-Fi Direct group with persistent credentials,
  /// enables the passive UDP 42024 responder for Joiner unicast presence, and generates
  /// an `orcsync://direct?v=1` QR payload carrying a fresh 5-minute Pairing v2 token.
  Future<void> startHost() async {
    if (!isSupported) {
      throw UnsupportedError('Direct Link is only supported on Android');
    }
    if (isBusy) return;
    isBusy = true;
    statusMessage = 'Starting Direct Link…';
    notifyChanged();
    try {
      var granted = await wifiDirect.hasPermissions();
      if (!granted) {
        granted = await wifiDirect.requestPermissions();
      }
      if (!granted) {
        throw Exception(
          'Nearby Wi-Fi device permission is required to host a Direct Link.',
        );
      }

      _ensureEventSubscription();
      final creds = await api.getOrCreateDirectLinkCredentials();
      final nextState = await wifiDirect.startDirectHost(
        ssid: creds.ssid,
        passphrase: creds.passphrase,
      );
      state = nextState;
      peerId = null;
      peerName = null;

      try {
        await api.setLanDiscoveryResponder(enabled: true, discoveryPort: 42024);
      } catch (_) {}

      await _buildHostQrPayload(
        ssid: nextState.ssid ?? creds.ssid,
        passphrase: nextState.passphrase ?? creds.passphrase,
        hostIp: nextState.hostIp ?? '192.168.49.1',
      );
      statusMessage = 'Hosting Direct Link • Ready for another device';
      resetIdleTimer();
      await updateAndroidBackgroundService();
      logStore.addAppLog(
        LogLevel.info,
        'direct_link',
        'Started Direct Link host on ${nextState.hostIp ?? "192.168.49.1"}',
      );
    } catch (e) {
      statusMessage = 'Could not start Direct Link';
      rethrow;
    } finally {
      isBusy = false;
      if (!isDisposed()) notifyChanged();
    }
  }

  Future<void> refreshHostQr() async {
    if (!state.isActive || !state.isHost) return;
    final ssid = state.ssid;
    final pass = state.passphrase;
    if (ssid == null || pass == null) return;
    await _buildHostQrPayload(
      ssid: ssid,
      passphrase: pass,
      hostIp: state.hostIp ?? '192.168.49.1',
    );
    if (!isDisposed()) notifyChanged();
  }

  Future<void> _buildHostQrPayload({
    required String ssid,
    required String passphrase,
    required String hostIp,
  }) async {
    final hostEndpoint = '$hostIp:${_localPeerPort()}';
    final offer = await api.startPairingSessionV2(
      endpointAddr: hostEndpoint,
      ttlSecs: 300,
    );
    qrPayload = PairingInviteCodec.encodeDirectLink(
      DirectLinkInviteModel(
        ssid: ssid,
        passphrase: passphrase,
        endpointAddr: hostEndpoint,
        deviceId: offer.deviceId,
        displayName: offer.displayName,
        certFingerprintBlake3: offer.certFingerprintBlake3,
        pairingToken: offer.pairingToken,
        expiresAt: offer.expiresAt,
      ),
    );
  }

  /// Joiner mode via scanned `orcsync://direct?v=1` QR (ADR-0005 D3).
  Future<DirectLinkJoinResult> joinFromQr(DirectLinkInviteModel invite) async {
    if (!isSupported) {
      throw UnsupportedError('Direct Link is only supported on Android');
    }
    if (invite.deviceId == getMyDeviceId()) {
      throw const DirectLinkSecurityException(
        "That's this device's own Direct Link code. Scan another Android phone's code.",
      );
    }

    TrustedPeerRecordDto? existingPeer;
    for (final p in getPeers()) {
      if (p.deviceId == invite.deviceId) {
        existingPeer = p;
        break;
      }
    }
    if (existingPeer != null) {
      if (existingPeer.revoked) {
        throw const DirectLinkSecurityException(
          'This device was revoked. Forget it in Devices to pair again.',
        );
      }
      if (existingPeer.certFingerprintBlake3.toLowerCase() !=
          invite.certFingerprintBlake3.toLowerCase()) {
        throw const DirectLinkSecurityException(
          'Security mismatch: device fingerprint does not match the paired device.',
        );
      }
    }

    if (isBusy) {
      throw StateError('A Direct Link operation is already in progress.');
    }
    isBusy = true;
    statusMessage = 'Joining ${invite.displayName}…';
    notifyChanged();

    try {
      if (!await wifiDirect.hasPermissions()) {
        await wifiDirect.requestPermissions();
      }
      _ensureEventSubscription();
      final nextState = await wifiDirect.joinDirectGroup(
        ssid: invite.ssid,
        passphrase: invite.passphrase,
      );
      state = nextState;
      final hostIp = nextState.hostIp ?? invite.hostIp;
      final hostEndpoint = '$hostIp:${invite.peerPort}';
      peerId = invite.deviceId;
      peerName = existingPeer?.displayName ?? invite.displayName;
      qrPayload = null;
      resetIdleTimer();
      await updateAndroidBackgroundService();

      if (existingPeer != null) {
        await api.savePeerDirectCredentials(
          peerDeviceId: existingPeer.deviceId,
          ssid: invite.ssid,
          passphrase: invite.passphrase,
        );
        await api.setEphemeralPeerEndpoint(
          peerDeviceId: existingPeer.deviceId,
          endpointAddr: hostEndpoint,
        );
        reachability.setDirectLinkReachability(
          existingPeer.deviceId,
          active: true,
          activeEndpoint: hostEndpoint,
        );
        try {
          await api.announceDirectPresence(
            targetHostIp: hostIp,
            discoveryPort: 42024,
          );
        } catch (_) {}
        statusMessage = 'Connected directly to ${existingPeer.displayName}';
        logStore.addAppLog(
          LogLevel.info,
          'direct_link',
          'Joined Direct Link for already-trusted peer ${existingPeer.displayName} ($hostEndpoint)',
        );
        await refreshLocalState(silent: true);
        unawaited(syncPeerControlPlane(force: true));
        return DirectLinkJoinResult(
          alreadyTrusted: true,
          peerDeviceId: existingPeer.deviceId,
          peerDisplayName: existingPeer.displayName,
          hostIp: hostIp,
          peerPort: invite.peerPort,
          directSsid: invite.ssid,
          directPassphrase: invite.passphrase,
        );
      }

      final offerV2 = PairingOfferV2Dto(
        version: 2,
        deviceId: invite.deviceId,
        displayName: invite.displayName,
        endpointAddr: hostEndpoint,
        certFingerprintBlake3: invite.certFingerprintBlake3,
        pairingToken: invite.pairingToken,
        expiresAt: invite.expiresAt,
      );
      final session = await initiateQrPairingV2(offerV2);
      statusMessage = 'Waiting for ${invite.displayName} to approve pairing…';
      return DirectLinkJoinResult(
        alreadyTrusted: false,
        peerDeviceId: invite.deviceId,
        peerDisplayName: invite.displayName,
        pendingPairingSession: session,
        hostIp: hostIp,
        peerPort: invite.peerPort,
        directSsid: invite.ssid,
        directPassphrase: invite.passphrase,
      );
    } finally {
      isBusy = false;
      if (!isDisposed()) notifyChanged();
    }
  }

  /// Finalizes Direct Link setup after Host approves a new device's Pairing v2 request.
  Future<void> completePairingAfterApproval({
    required String peerDeviceId,
    required String peerDisplayName,
    required String hostIp,
    required int peerPort,
    required String ssid,
    required String passphrase,
  }) async {
    final hostEndpoint = '$hostIp:$peerPort';
    await api.savePeerDirectCredentials(
      peerDeviceId: peerDeviceId,
      ssid: ssid,
      passphrase: passphrase,
    );
    await api.setEphemeralPeerEndpoint(
      peerDeviceId: peerDeviceId,
      endpointAddr: hostEndpoint,
    );
    peerId = peerDeviceId;
    peerName = peerDisplayName;
    reachability.setDirectLinkReachability(
      peerDeviceId,
      active: true,
      activeEndpoint: hostEndpoint,
    );
    try {
      await api.announceDirectPresence(
        targetHostIp: hostIp,
        discoveryPort: 42024,
      );
    } catch (_) {}
    statusMessage = 'Paired & connected directly to $peerDisplayName';
    resetIdleTimer();
    await refreshLocalState(silent: true);
    unawaited(syncPeerControlPlane(force: true));
    if (!isDisposed()) notifyChanged();
  }

  /// 1-tap Direct Link reconnect for already-paired peers with cached Direct credentials (ADR-0005 D4).
  Future<void> connectToPeer(TrustedPeerRecordDto peer) async {
    if (!isSupported) {
      throw UnsupportedError('Direct Link is only supported on Android');
    }
    if (peer.revoked) {
      throw const DirectLinkSecurityException(
        'Cannot connect directly to a revoked device.',
      );
    }
    if (isBusy) return;
    isBusy = true;
    statusMessage = 'Connecting directly to ${peer.displayName}…';
    notifyChanged();
    try {
      final resp =
          await api.getPeerDirectCredentials(peerDeviceId: peer.deviceId);
      final creds = resp.credentials;
      if (creds == null) {
        throw Exception(
          'No saved Direct Link credentials for ${peer.displayName}. Scan their Direct Link QR code once first.',
        );
      }

      if (!await wifiDirect.hasPermissions()) {
        await wifiDirect.requestPermissions();
      }
      _ensureEventSubscription();
      final nextState = await wifiDirect.joinDirectGroup(
        ssid: creds.ssid,
        passphrase: creds.passphrase,
      );
      state = nextState;
      final hostIp = nextState.hostIp ?? '192.168.49.1';
      final port = _portFromEndpoint(peer.endpointAddr);
      final hostEndpoint = '$hostIp:$port';

      await api.setEphemeralPeerEndpoint(
        peerDeviceId: peer.deviceId,
        endpointAddr: hostEndpoint,
      );
      peerId = peer.deviceId;
      peerName = peer.displayName;
      qrPayload = null;
      reachability.setDirectLinkReachability(
        peer.deviceId,
        active: true,
        activeEndpoint: hostEndpoint,
      );
      try {
        await api.announceDirectPresence(
          targetHostIp: hostIp,
          discoveryPort: 42024,
        );
      } catch (_) {}
      statusMessage = 'Connected directly to ${peer.displayName}';
      resetIdleTimer();
      await updateAndroidBackgroundService();
      logStore.addAppLog(
        LogLevel.info,
        'direct_link',
        'Reconnected directly to ${peer.displayName} ($hostEndpoint)',
      );
      await refreshLocalState(silent: true);
      unawaited(syncPeerControlPlane(force: true));
    } finally {
      isBusy = false;
      if (!isDisposed()) notifyChanged();
    }
  }

  /// Unconditionally tears down Direct Link per ADR-0005 D6:
  /// 1) cancelActiveTransfers, 2) clearEphemeralPeerEndpoints, 3) wifiDirect.stopAll().
  Future<void> stop() async {
    _cancelIdleTimer();
    final wasHost = state.isHost;
    try {
      await backend.cancelActiveTransfers();
    } catch (_) {}
    try {
      await api.clearEphemeralPeerEndpoints();
    } catch (_) {}
    await wifiDirect.stopAll();
    if (wasHost) {
      try {
        await api.cancelPairingSessionV2();
      } catch (_) {}
      if (!isForegroundResponderActive()) {
        try {
          await api.setLanDiscoveryResponder(
              enabled: false, discoveryPort: 42024);
        } catch (_) {}
      }
    }
    state = const WifiDirectState.idle();
    peerId = null;
    peerName = null;
    qrPayload = null;
    statusMessage = null;
    reachability.clearAllDirectLinkReachability();
    await updateAndroidBackgroundService();
    logStore.addAppLog(LogLevel.info, 'direct_link', 'Ended Direct Link session');
    if (!isDisposed()) notifyChanged();
  }

  /// Rotates this device's local Direct Link SSID & passphrase (Settings action, ADR-0005 D5).
  Future<void> rotateCredentials() async {
    if (isActive && state.isHost) {
      await stop();
    }
    await api.rotateDirectLinkCredentials();
    logStore.addAppLog(
      LogLevel.info,
      'direct_link',
      'Rotated local Direct Link SSID and passphrase',
    );
    if (!isDisposed()) notifyChanged();
  }

  void dispose() {
    _cancelIdleTimer();
    _eventSub?.cancel();
    _eventSub = null;
    if (isActive) {
      unawaited(wifiDirect.stopAll());
    }
  }
}
