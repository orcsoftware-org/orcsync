import 'dart:async';
import 'dart:io';

import '../backend/generated/orcsync_api_client.g.dart';
import '../models/orcsync_models.dart';
import '../services/app_log_store.dart';

/// Tracks live peer reachability (mTLS-verified Wi-Fi, Direct Link ephemeral
/// overrides, and non-promoting UDP 42024 beacon hints) per ADR-0005 D5 & ADR-0008.
class PeerReachabilityStore {
  final OrcsyncApiClient api;
  final AppLogStore logStore;
  final bool Function() isDisposed;
  final bool Function() isAppForeground;
  final bool Function() isSyncingControlPlane;
  final List<TrustedPeerRecordDto> Function() getPeers;
  final List<PeerDiscoveryBeaconDto> Function() getDiscoveredPeers;
  final String Function(String deviceId) peerNameFor;
  final Future<int> Function({required String reason, required bool triggerRefresh})
      discoverLanPeers;
  final void Function() notifyChanged;

  final Map<String, PeerReachabilityInfo> byPeerId = {};
  Set<String> peerIdsWithDirectCredentials = const {};
  final Map<String, String> directLinkEndpointsByPeerId = {};
  final Set<String> coreEphemeralPeerIds = {};
  final Map<String, DateTime> _lastUdpTriggeredProbeAt = {};
  final Set<String> _loggedUdpFirewallHintPeers = {};

  bool isRefreshing = false;
  int activeProbes = 0;

  PeerReachabilityStore({
    required this.api,
    required this.logStore,
    required this.isDisposed,
    required this.isAppForeground,
    required this.isSyncingControlPlane,
    required this.getPeers,
    required this.getDiscoveredPeers,
    required this.peerNameFor,
    required this.discoverLanPeers,
    required this.notifyChanged,
  });

  static bool isRetryableNetworkError(Object e) {
    if (e is OrcsyncBackendException) {
      if (e.disposition == 'retryable' || e.code == 'peer_unavailable') {
        return true;
      }
      final msg = e.message.toLowerCase();
      return msg.contains('broken pipe') ||
          msg.contains('connection reset') ||
          msg.contains('connection closed') ||
          msg.contains('unexpected eof') ||
          msg.contains('timed out');
    }
    return e is SocketException || e is TimeoutException;
  }

  /// Returns live reachability metadata for [peer] (always non-null).
  PeerReachabilityInfo forPeer(TrustedPeerRecordDto peer) {
    if (peer.revoked) {
      return const PeerReachabilityInfo(
        state: PeerReachabilityState.revoked,
        hasDirectCredentials: false,
      );
    }
    final hasCreds = peerIdsWithDirectCredentials.contains(peer.deviceId);
    final existing = byPeerId[peer.deviceId];
    final directEndpoint = directLinkEndpointsByPeerId[peer.deviceId];
    if (directEndpoint != null) {
      return (existing ??
              PeerReachabilityInfo(
                state: PeerReachabilityState.directLink,
                activeEndpoint: directEndpoint,
                hasDirectCredentials: hasCreds,
              ))
          .copyWith(
        state: PeerReachabilityState.directLink,
        activeEndpoint: directEndpoint,
        hasDirectCredentials: hasCreds,
      );
    }
    if (existing != null) {
      return existing.copyWith(
        activeEndpoint: existing.activeEndpoint ?? peer.endpointAddr,
        hasDirectCredentials: hasCreds,
      );
    }
    return PeerReachabilityInfo(
      state: PeerReachabilityState.offline,
      activeEndpoint: peer.endpointAddr,
      hasDirectCredentials: hasCreds,
    );
  }

  /// Convenience lookup by device ID (returns null if peer is unknown).
  PeerReachabilityInfo? byDeviceId(String peerDeviceId) {
    for (final p in getPeers()) {
      if (p.deviceId == peerDeviceId) {
        return forPeer(p);
      }
    }
    return byPeerId[peerDeviceId];
  }

  /// Returns `true` when [peerDeviceId] is a non-revoked peer currently reported as reachable
  /// over Wi-Fi or Direct Link. Offline peers are skipped by automatic sync to avoid feed errors.
  bool isReachableForAutoSync(String peerDeviceId) {
    for (final p in getPeers()) {
      if (p.deviceId == peerDeviceId) {
        if (p.revoked) return false;
        return forPeer(p).isReachable;
      }
    }
    return false;
  }

  /// Marks or clears an active Direct Link transport override for [peerDeviceId].
  void setDirectLinkReachability(
    String peerDeviceId, {
    required bool active,
    String? activeEndpoint,
  }) {
    if (isDisposed()) return;
    if (active) {
      final ep = (activeEndpoint?.trim().isNotEmpty ?? false)
          ? activeEndpoint!.trim()
          : '192.168.49.1:49210';
      directLinkEndpointsByPeerId[peerDeviceId] = ep;
      final prev = byPeerId[peerDeviceId];
      byPeerId[peerDeviceId] = (prev ??
              PeerReachabilityInfo(
                state: PeerReachabilityState.directLink,
                hasDirectCredentials:
                    peerIdsWithDirectCredentials.contains(peerDeviceId),
              ))
          .copyWith(
        state: PeerReachabilityState.directLink,
        activeEndpoint: ep,
        lastCheckedAt: DateTime.now().toUtc(),
        hasDirectCredentials:
            peerIdsWithDirectCredentials.contains(peerDeviceId),
      );
    } else {
      final removed = directLinkEndpointsByPeerId.remove(peerDeviceId);
      if (removed != null) {
        final prev = byPeerId[peerDeviceId];
        if (prev != null && prev.state == PeerReachabilityState.directLink) {
          byPeerId[peerDeviceId] = prev.copyWith(
            state: PeerReachabilityState.offline,
            clearActiveEndpoint: true,
            lastCheckedAt: DateTime.now().toUtc(),
          );
        }
      }
    }
    notifyChanged();
  }

  void clearAllDirectLinkReachability() {
    if (directLinkEndpointsByPeerId.isEmpty && coreEphemeralPeerIds.isEmpty) {
      return;
    }
    final ids = List<String>.of(directLinkEndpointsByPeerId.keys);
    directLinkEndpointsByPeerId.clear();
    coreEphemeralPeerIds.clear();
    for (final id in ids) {
      final prev = byPeerId[id];
      if (prev != null && prev.state == PeerReachabilityState.directLink) {
        byPeerId[id] = prev.copyWith(
          state: PeerReachabilityState.offline,
          clearActiveEndpoint: true,
          lastCheckedAt: DateTime.now().toUtc(),
        );
      }
    }
    if (!isDisposed()) notifyChanged();
  }

  bool recordPeerReachable(
    String peerDeviceId, {
    int? availableCapacityBytes,
    String? activeEndpoint,
  }) {
    final isRevoked =
        getPeers().any((p) => p.deviceId == peerDeviceId && p.revoked);
    if (isRevoked) return false;
    _loggedUdpFirewallHintPeers.remove(peerDeviceId);
    final directEp = directLinkEndpointsByPeerId[peerDeviceId];
    final nextState = directEp != null
        ? PeerReachabilityState.directLink
        : PeerReachabilityState.onlineWifi;
    final prev = byPeerId[peerDeviceId];
    final next = PeerReachabilityInfo(
      state: nextState,
      availableCapacityBytes:
          availableCapacityBytes ?? prev?.availableCapacityBytes,
      lastCheckedAt: DateTime.now().toUtc(),
      activeEndpoint: directEp ?? activeEndpoint ?? prev?.activeEndpoint,
      hasDirectCredentials:
          peerIdsWithDirectCredentials.contains(peerDeviceId),
      lastUdpBeaconAt: prev?.lastUdpBeaconAt,
      lastUdpEndpoint: prev?.lastUdpEndpoint,
    );
    final changed = prev == null ||
        prev.state != next.state ||
        prev.availableCapacityBytes != next.availableCapacityBytes ||
        prev.activeEndpoint != next.activeEndpoint ||
        prev.hasDirectCredentials != next.hasDirectCredentials;
    byPeerId[peerDeviceId] = next;
    return changed;
  }

  bool recordPeerOffline(String peerDeviceId) {
    final isRevoked =
        getPeers().any((p) => p.deviceId == peerDeviceId && p.revoked);
    if (isRevoked) return false;
    if (directLinkEndpointsByPeerId.containsKey(peerDeviceId)) {
      return false;
    }
    final prev = byPeerId[peerDeviceId];
    final next = PeerReachabilityInfo(
      state: PeerReachabilityState.offline,
      availableCapacityBytes: null,
      lastCheckedAt: DateTime.now().toUtc(),
      activeEndpoint: prev?.activeEndpoint,
      hasDirectCredentials:
          peerIdsWithDirectCredentials.contains(peerDeviceId),
      lastUdpBeaconAt: prev?.lastUdpBeaconAt,
      lastUdpEndpoint: prev?.lastUdpEndpoint,
    );
    if (next.udpHeardRecently &&
        _loggedUdpFirewallHintPeers.add(peerDeviceId)) {
      final ep = next.lastUdpEndpoint ?? next.activeEndpoint ?? 'LAN';
      logStore.addAppLog(
        LogLevel.warn,
        'network',
        'Heard UDP beacon from ${peerNameFor(peerDeviceId)} ($ep), but mTLS TCP connection failed — check firewall on the other device.',
      );
    }
    final changed = prev == null ||
        prev.state != next.state ||
        prev.availableCapacityBytes != next.availableCapacityBytes ||
        prev.hasDirectCredentials != next.hasDirectCredentials;
    byPeerId[peerDeviceId] = next;
    return changed;
  }

  /// Records a UDP 42024 beacon sighting/endpoint hint WITHOUT promoting an offline peer to
  /// `onlineWifi` (green). Actual mTLS TCP reachability must be verified before marking Online,
  /// preventing blinking when a peer's outbound UDP reaches us while its inbound TCP port is blocked.
  bool recordPeerUdpHint(
    String peerDeviceId, {
    required String endpointAddr,
    DateTime? observedAt,
  }) {
    final isRevoked =
        getPeers().any((p) => p.deviceId == peerDeviceId && p.revoked);
    if (isRevoked) return false;
    final hasCreds = peerIdsWithDirectCredentials.contains(peerDeviceId);
    final prev = byPeerId[peerDeviceId];
    final isDirect = directLinkEndpointsByPeerId.containsKey(peerDeviceId);
    final cleanEndpoint = endpointAddr.trim();
    final nextBeaconAt = observedAt ?? prev?.lastUdpBeaconAt;
    final next = (prev ??
            PeerReachabilityInfo(
              state: isDirect
                  ? PeerReachabilityState.directLink
                  : PeerReachabilityState.offline,
              hasDirectCredentials: hasCreds,
            ))
        .copyWith(
      activeEndpoint: isDirect
          ? directLinkEndpointsByPeerId[peerDeviceId]
          : (cleanEndpoint.isNotEmpty ? cleanEndpoint : prev?.activeEndpoint),
      hasDirectCredentials: hasCreds,
      lastUdpBeaconAt: nextBeaconAt,
      lastUdpEndpoint:
          cleanEndpoint.isNotEmpty ? cleanEndpoint : prev?.lastUdpEndpoint,
    );
    final changed = prev == null ||
        prev.activeEndpoint != next.activeEndpoint ||
        prev.lastUdpBeaconAt != next.lastUdpBeaconAt ||
        prev.lastUdpEndpoint != next.lastUdpEndpoint;
    byPeerId[peerDeviceId] = next;
    return changed;
  }

  bool applyCorePeerReachability(
    String peerDeviceId,
    PeerReachabilityStateDto reachability, {
    String? endpointAddr,
    String? lastVerifiedAt,
  }) {
    final isRevoked =
        getPeers().any((p) => p.deviceId == peerDeviceId && p.revoked);
    if (isRevoked) return false;

    final verifiedAt = lastVerifiedAt != null
        ? DateTime.tryParse(lastVerifiedAt)?.toUtc()
        : null;

    switch (reachability) {
      case PeerReachabilityStateDto.onlineDirect:
        final ep = (endpointAddr?.trim().isNotEmpty ?? false)
            ? endpointAddr!.trim()
            : (directLinkEndpointsByPeerId[peerDeviceId] ??
                '192.168.49.1:49210');
        final prev = byPeerId[peerDeviceId];
        final next = (prev ??
                PeerReachabilityInfo(
                  state: PeerReachabilityState.directLink,
                  hasDirectCredentials:
                      peerIdsWithDirectCredentials.contains(peerDeviceId),
                ))
            .copyWith(
          state: PeerReachabilityState.directLink,
          activeEndpoint: ep,
          lastCheckedAt: verifiedAt ?? DateTime.now().toUtc(),
          hasDirectCredentials:
              peerIdsWithDirectCredentials.contains(peerDeviceId),
        );
        final changed = prev == null ||
            prev.state != next.state ||
            prev.activeEndpoint != next.activeEndpoint;
        byPeerId[peerDeviceId] = next;
        return changed;
      case PeerReachabilityStateDto.onlineWifi:
        return recordPeerReachable(
          peerDeviceId,
          activeEndpoint: endpointAddr,
        );
      case PeerReachabilityStateDto.offline:
      case PeerReachabilityStateDto.authFailed:
        return recordPeerOffline(peerDeviceId);
      case PeerReachabilityStateDto.unknown:
        return false;
    }
  }

  void syncMetadataFromLocalState() {
    final peers = getPeers();
    final knownIds = peers.map((p) => p.deviceId).toSet();
    byPeerId.removeWhere((id, _) => !knownIds.contains(id));
    directLinkEndpointsByPeerId.removeWhere((id, _) => !knownIds.contains(id));
    _lastUdpTriggeredProbeAt.removeWhere((id, _) => !knownIds.contains(id));
    _loggedUdpFirewallHintPeers.removeWhere((id) => !knownIds.contains(id));

    for (final peer in peers) {
      if (peer.revoked) {
        directLinkEndpointsByPeerId.remove(peer.deviceId);
        byPeerId[peer.deviceId] = const PeerReachabilityInfo(
          state: PeerReachabilityState.revoked,
          hasDirectCredentials: false,
        );
        continue;
      }
      final hasCreds = peerIdsWithDirectCredentials.contains(peer.deviceId);
      final prev = byPeerId[peer.deviceId];
      if (directLinkEndpointsByPeerId.containsKey(peer.deviceId)) {
        byPeerId[peer.deviceId] = (prev ??
                PeerReachabilityInfo(
                  state: PeerReachabilityState.directLink,
                  hasDirectCredentials: hasCreds,
                ))
            .copyWith(
          state: PeerReachabilityState.directLink,
          activeEndpoint: directLinkEndpointsByPeerId[peer.deviceId],
          hasDirectCredentials: hasCreds,
        );
      } else if (prev != null) {
        byPeerId[peer.deviceId] = prev.copyWith(
          activeEndpoint: peer.endpointAddr ?? prev.activeEndpoint,
          hasDirectCredentials: hasCreds,
        );
      }
    }

    // Record recent UDP 42024 beacon hints and, only for a genuinely newer beacon
    // on a currently-offline peer, schedule a single foreground mTLS probe rather than
    // blindly blinking the peer green before TCP/mTLS is verified.
    final now = DateTime.now().toUtc();
    for (final beacon in getDiscoveredPeers()) {
      final match = peers.where((p) => p.deviceId == beacon.deviceId);
      if (match.isEmpty || match.first.revoked) continue;
      final observedRaw = beacon.observedAt;
      final observed =
          observedRaw.isNotEmpty ? DateTime.tryParse(observedRaw)?.toUtc() : null;
      if (observed == null ||
          now.difference(observed) > const Duration(seconds: 60)) {
        continue;
      }
      recordPeerUdpHint(
        beacon.deviceId,
        endpointAddr: beacon.endpointAddr,
        observedAt: observed,
      );
      final prev = byPeerId[beacon.deviceId];
      final lastTriggered = _lastUdpTriggeredProbeAt[beacon.deviceId];
      final isOffline =
          prev == null || prev.state == PeerReachabilityState.offline;
      final newerThanCheck =
          prev?.lastCheckedAt == null || observed.isAfter(prev!.lastCheckedAt!);
      final newerThanTrigger =
          lastTriggered == null || observed.isAfter(lastTriggered);
      if (isOffline &&
          newerThanCheck &&
          newerThanTrigger &&
          isAppForeground() &&
          !isRefreshing &&
          !isSyncingControlPlane()) {
        _lastUdpTriggeredProbeAt[beacon.deviceId] = observed;
        unawaited(
          refreshPeerReachability(
            peerDeviceId: beacon.deviceId,
            discoverIfNeeded: false,
          ),
        );
      }
    }
  }

  /// Foreground-only live peer reachability probe (ADR-0005 D5).
  /// Strictly no-ops when the app is backgrounded so zero background battery is spent.
  Future<void> refreshPeerReachability({
    String? peerDeviceId,
    bool discoverIfNeeded = false,
  }) async {
    if (isDisposed() || !isAppForeground()) return;
    if (peerDeviceId == null && isRefreshing) return;

    final peers = getPeers();
    final targets = peerDeviceId != null
        ? peers.where((p) => p.deviceId == peerDeviceId && !p.revoked).toList()
        : peers.where((p) => !p.revoked).toList();
    if (targets.isEmpty) return;

    if (peerDeviceId == null) {
      isRefreshing = true;
    }
    activeProbes++;
    if (!isDisposed()) notifyChanged();

    var stateChanged = false;
    final probeList = <TrustedPeerRecordDto>[];
    for (final peer in targets) {
      final hasEndpoint = (peer.endpointAddr?.trim().isNotEmpty ?? false) ||
          directLinkEndpointsByPeerId.containsKey(peer.deviceId);
      if (!hasEndpoint) {
        if (recordPeerOffline(peer.deviceId)) stateChanged = true;
        continue;
      }
      probeList.add(peer);
    }
    if (stateChanged && !isDisposed()) notifyChanged();

    try {
      if (probeList.isEmpty) return;
      var retryableFailure = false;
      final failedPeers = <TrustedPeerRecordDto>[];

      await Future.wait(
        probeList.map((peer) async {
          if (isDisposed() || !isAppForeground()) return;
          try {
            final resp = await api
                .queryPeerCapabilities(peerDeviceId: peer.deviceId)
                .timeout(const Duration(seconds: 4));
            if (isDisposed()) return;
            recordPeerReachable(
              peer.deviceId,
              availableCapacityBytes:
                  resp.operationalStatus.availableCapacityBytes,
              activeEndpoint: directLinkEndpointsByPeerId[peer.deviceId] ??
                  peer.endpointAddr,
            );
          } catch (e) {
            if (isDisposed()) return;
            if (discoverIfNeeded && isRetryableNetworkError(e)) {
              retryableFailure = true;
              failedPeers.add(peer);
            } else {
              recordPeerOffline(peer.deviceId);
            }
          }
        }),
      );

      if (retryableFailure &&
          discoverIfNeeded &&
          failedPeers.isNotEmpty &&
          !isDisposed() &&
          isAppForeground()) {
        await discoverLanPeers(
          reason: 'reachability_refresh',
          triggerRefresh: false,
        );
        await Future.wait(
          failedPeers.map((peer) async {
            if (isDisposed() || !isAppForeground()) return;
            try {
              final resp = await api
                  .queryPeerCapabilities(peerDeviceId: peer.deviceId)
                  .timeout(const Duration(seconds: 4));
              if (isDisposed()) return;
              recordPeerReachable(
                peer.deviceId,
                availableCapacityBytes:
                    resp.operationalStatus.availableCapacityBytes,
                activeEndpoint: directLinkEndpointsByPeerId[peer.deviceId] ??
                    peer.endpointAddr,
              );
            } catch (_) {
              if (!isDisposed()) recordPeerOffline(peer.deviceId);
            }
          }),
        );
      }
    } finally {
      if (activeProbes > 0) activeProbes--;
      if (peerDeviceId == null) {
        isRefreshing = false;
      }
      if (!isDisposed()) notifyChanged();
    }
  }

  void removePeer(String peerDeviceId) {
    byPeerId.remove(peerDeviceId);
    directLinkEndpointsByPeerId.remove(peerDeviceId);
    coreEphemeralPeerIds.remove(peerDeviceId);
    _lastUdpTriggeredProbeAt.remove(peerDeviceId);
    _loggedUdpFirewallHintPeers.remove(peerDeviceId);
  }

  void clearAll() {
    directLinkEndpointsByPeerId.clear();
    coreEphemeralPeerIds.clear();
    byPeerId.clear();
    _lastUdpTriggeredProbeAt.clear();
    _loggedUdpFirewallHintPeers.clear();
  }
}
