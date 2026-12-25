import 'dart:async';

import '../backend/generated/orcsync_api_client.g.dart';
import '../models/orcsync_models.dart';
import '../services/app_log_store.dart';
import '../services/platform_io_service.dart';
import 'peer_reachability_store.dart';

/// Handles LAN discovery, Pairing v1/v2, peer management (aliases, endpoints,
/// revoke/delete), and database backup export/import.
class PeerActionsController {
  final OrcsyncApiClient api;
  final PlatformIoService platformIo;
  final AppLogStore logStore;
  final PeerReachabilityStore reachability;
  final bool Function() isDisposed;
  final bool Function() isForegroundResponderActive;
  final List<TrustedPeerRecordDto> Function() getPeers;
  final void Function(List<TrustedPeerRecordDto>) setPeers;
  final void Function(List<PeerDiscoveryBeaconDto>) setDiscoveredPeers;
  final void Function(List<PendingPairingRequestDto>) setPendingPairingRequests;
  final List<ContractModel> Function() getContracts;
  final String Function(String deviceId) peerNameFor;
  final void Function(List<String> contractKeys) clearContractRuntimeForKeys;
  final void Function() clearAllRuntimeStateOnImport;
  final Future<void> Function({bool silent}) refreshAll;
  final Future<void> Function({bool silent}) refreshLocalState;
  final Future<void> Function({bool force}) syncPeerControlPlane;
  final void Function() notifyChanged;

  bool isDiscoveringPeers = false;

  PeerActionsController({
    required this.api,
    required this.platformIo,
    required this.logStore,
    required this.reachability,
    required this.isDisposed,
    required this.isForegroundResponderActive,
    required this.getPeers,
    required this.setPeers,
    required this.setDiscoveredPeers,
    required this.setPendingPairingRequests,
    required this.getContracts,
    required this.peerNameFor,
    required this.clearContractRuntimeForKeys,
    required this.clearAllRuntimeStateOnImport,
    required this.refreshAll,
    required this.refreshLocalState,
    required this.syncPeerControlPlane,
    required this.notifyChanged,
  });

  /// Runs a single bounded battery-friendly UDP 42024 discovery burst (only on startup,
  /// Wi-Fi connect, manual refresh, or unreachable-peer recovery).
  Future<int> discoverLanPeers({
    String reason = 'manual',
    bool triggerRefresh = true,
  }) async {
    if (isDiscoveringPeers) return 0;
    isDiscoveringPeers = true;
    notifyChanged();
    try {
      await platformIo.setAndroidMulticastLock(true);
      logStore.addAppLog(
        LogLevel.info,
        'discovery',
        'Scanning Wi-Fi for ORCSync devices on UDP 42024 ($reason)…',
      );
      final summary = await api.discoverLanPeers(
        timeoutMs: 1800,
        discoveryPort: 42024,
      );
      final discovered = List<PeerDiscoveryBeaconDto>.unmodifiable(
        summary.peersDiscovered,
      );
      setDiscoveredPeers(discovered);
      final peers = getPeers();
      for (final beacon in discovered) {
        final match = peers.where((p) => p.deviceId == beacon.deviceId);
        if (match.isNotEmpty && !match.first.revoked) {
          final observed = beacon.observedAt.isNotEmpty
              ? DateTime.tryParse(beacon.observedAt)?.toUtc()
              : null;
          reachability.recordPeerUdpHint(
            beacon.deviceId,
            endpointAddr: beacon.endpointAddr,
            observedAt: observed,
          );
        }
      }
      final updated = summary.trustedEndpointsUpdated;
      logStore.addAppLog(
        LogLevel.info,
        'discovery',
        'Found ${discovered.length} device(s) on Wi-Fi ($updated trusted address updated)',
      );
      if (triggerRefresh) {
        await refreshAll(silent: true);
      }
      return discovered.length;
    } catch (e) {
      logStore.addAppLog(LogLevel.warn, 'discovery', 'LAN discovery skipped: $e');
      return 0;
    } finally {
      if (!isForegroundResponderActive()) {
        await platformIo.setAndroidMulticastLock(false);
      }
      isDiscoveringPeers = false;
      notifyChanged();
    }
  }

  Future<void> pairPeer(PairingOfferDto offer) async {
    logStore.addAppLog(
      LogLevel.info,
      'pairing',
      'Trusting device "${offer.displayName}" (${offer.endpointAddr ?? "no address"})',
    );
    await api.approvePeerPairing(
      offer: offer,
      expectedFingerprintBlake3: offer.certFingerprintBlake3,
    );
    await refreshAll();
  }

  Future<PairingOfferV2Dto> startPairingSessionV2({
    String? endpointAddr,
    int ttlSecs = 300,
  }) async {
    return api.startPairingSessionV2(
      endpointAddr: endpointAddr,
      ttlSecs: ttlSecs,
    );
  }

  Future<void> cancelPairingSessionV2() async {
    try {
      await api.cancelPairingSessionV2();
    } catch (_) {}
  }

  Future<List<PendingPairingRequestDto>> fetchPendingPairingRequests() async {
    final pending = await api.listPendingPairingRequests();
    setPendingPairingRequests(pending);
    notifyChanged();
    return pending;
  }

  Future<void> approvePendingPairing(String requestId) async {
    await api.approvePendingPairing(requestId: requestId);
    logStore.addAppLog(
      LogLevel.info,
      'pairing',
      'Approved incoming pairing request $requestId',
    );
    await refreshAll();
  }

  Future<void> rejectPendingPairing(String requestId) async {
    await api.rejectPendingPairing(requestId: requestId);
    await fetchPendingPairingRequests();
  }

  Future<OutboundPairingSessionModel> initiateQrPairingV2(
    PairingOfferV2Dto offer,
  ) async {
    logStore.addAppLog(
      LogLevel.info,
      'pairing',
      'Connecting to ${offer.displayName} (${offer.endpointAddr}) via QR v2…',
    );
    final dto = await api.initiateQrPairingV2(offer: offer);
    return OutboundPairingSessionModel.fromDto(dto, isSasMode: false);
  }

  Future<OutboundPairingSessionModel> initiateSasPairingV2(
    String endpointAddr,
  ) async {
    logStore.addAppLog(
      LogLevel.info,
      'pairing',
      'Starting LAN SAS verification handshake with $endpointAddr…',
    );
    final dto = await api.initiateSasPairingV2(endpointAddr: endpointAddr.trim());
    return OutboundPairingSessionModel.fromDto(dto, isSasMode: true);
  }

  Future<String> pollOutboundPairingV2(
    OutboundPairingSessionModel session, {
    bool autoTrustOnApproved = true,
  }) async {
    final dto = await api.pollOutboundPairingV2(
      endpointAddr: session.endpointAddr,
      expectedFingerprintBlake3: session.peerCertFingerprintBlake3,
      requestId: session.requestId,
      peerDeviceId: session.peerDeviceId,
      peerDisplayName: session.peerDisplayName,
      peerCertPem: session.peerCertPem,
      autoTrustOnApproved: autoTrustOnApproved,
    );
    final st = dto.pairingStatus.wireValue;
    if (st == 'approved' && autoTrustOnApproved) {
      await refreshAll();
    }
    return st;
  }

  Future<String> testPeerConnection(TrustedPeerRecordDto peer) async {
    logStore.addAppLog(
      LogLevel.info,
      'network',
      'Testing mTLS connection to ${peer.displayName}…',
    );
    PeerCapabilitiesResponseDto resp;
    try {
      resp = await api.queryPeerCapabilities(peerDeviceId: peer.deviceId);
    } catch (e) {
      if (PeerReachabilityStore.isRetryableNetworkError(e)) {
        await discoverLanPeers(reason: 'peer_unreachable', triggerRefresh: false);
        try {
          resp = await api.queryPeerCapabilities(peerDeviceId: peer.deviceId);
        } catch (_) {
          reachability.recordPeerOffline(peer.deviceId);
          if (!isDisposed()) notifyChanged();
          rethrow;
        }
      } else {
        reachability.recordPeerOffline(peer.deviceId);
        if (!isDisposed()) notifyChanged();
        rethrow;
      }
    }
    final availBytes = resp.operationalStatus.availableCapacityBytes;
    reachability.recordPeerReachable(
      peer.deviceId,
      availableCapacityBytes: availBytes,
      activeEndpoint: reachability.directLinkEndpointsByPeerId[peer.deviceId] ??
          peer.endpointAddr,
    );
    if (!isDisposed()) notifyChanged();
    final msg = availBytes != null
        ? 'Connected • ${formatBytes(availBytes)} free'
        : 'Connected • Ready to receive';
    logStore.addAppLog(LogLevel.info, 'network', '${peer.displayName}: $msg');
    await refreshAll(silent: true);
    return msg;
  }

  Future<PeerAliasUpdatedResponseDto> setPeerAlias(
    String peerDeviceId,
    String? alias,
  ) async {
    final trimmed = alias?.trim();
    final result = await api.setPeerAlias(
      peerDeviceId: peerDeviceId,
      alias: (trimmed != null && trimmed.isNotEmpty) ? trimmed : null,
    );
    setPeers(
      getPeers()
          .map((p) => p.deviceId == peerDeviceId ? result.peer : p)
          .toList(growable: false),
    );
    logStore.addAppLog(
      LogLevel.info,
      'peers',
      result.peer.hasCustomAlias
          ? 'Set alias "${result.peer.effectiveDisplayName}" for ${result.peer.displayName}'
          : 'Cleared custom alias for ${result.peer.displayName}',
    );
    notifyChanged();
    await refreshLocalState(silent: true);
    return result;
  }

  Future<void> updatePeerEndpoint(
    String peerDeviceId,
    String? endpointAddr,
  ) async {
    await api.updatePeerEndpoint(
      peerDeviceId: peerDeviceId,
      endpointAddr: endpointAddr,
    );
    logStore.addAppLog(
      LogLevel.info,
      'network',
      'Updated address for ${peerNameFor(peerDeviceId)} to ${endpointAddr ?? "none"}',
    );
    await refreshAll();
  }

  Future<void> revokePeerTrust(String peerDeviceId) async {
    final name = peerNameFor(peerDeviceId);
    await api.revokePeerTrust(peerDeviceId: peerDeviceId);
    logStore.addAppLog(LogLevel.warn, 'pairing', 'Removed trust for $name');
    await refreshAll();
  }

  Future<void> deletePeer(TrustedPeerRecordDto peer) async {
    final removedKeys = getContracts()
        .where((c) =>
            c.sourceDeviceId == peer.deviceId ||
            c.targetDeviceId == peer.deviceId)
        .map((c) => c.key)
        .toList(growable: false);
    await api.deleteTrustedPeer(peerDeviceId: peer.deviceId);
    clearContractRuntimeForKeys(removedKeys);
    reachability.removePeer(peer.deviceId);
    logStore.addAppLog(
      LogLevel.info,
      'pairing',
      'Removed revoked device "${peer.displayName}" and its sync rules',
    );
    await refreshAll();
  }

  Future<DatabaseBackupExportedResponseDto> exportDatabaseBackup({
    required bool includeHistory,
    String? passphrase,
    String? outputPath,
  }) async {
    final res = await api.exportDatabaseBackup(
      includeHistory: includeHistory,
      passphrase: passphrase?.trim().isEmpty == true ? null : passphrase,
      outputPath: outputPath,
    );
    logStore.addAppLog(
      LogLevel.info,
      'backup',
      'Exported backup (${res.trustedPeersCount} devices, ${res.contractsCount} syncs, history=${res.includeHistory})',
    );
    return res;
  }

  Future<DatabaseBackupImportedResponseDto> importDatabaseBackup({
    String? backupJson,
    String? inputPath,
    String? passphrase,
  }) async {
    final res = await api.importDatabaseBackup(
      backupJson: backupJson,
      inputPath: inputPath,
      passphrase: passphrase?.trim().isEmpty == true ? null : passphrase,
    );
    clearAllRuntimeStateOnImport();
    logStore.addAppLog(
      LogLevel.info,
      'backup',
      'Restored backup for "${res.displayName}" (${res.trustedPeersCount} devices, ${res.contractsCount} syncs)',
    );
    await refreshAll();
    unawaited(syncPeerControlPlane(force: true));
    unawaited(reachability.refreshPeerReachability(discoverIfNeeded: false));
    return res;
  }
}
