import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:orcsync_app/models/orcsync_models.dart';
import 'package:orcsync_app/screens/device_detail_screen.dart';
import 'package:orcsync_app/screens/devices_screen.dart';
import 'package:orcsync_app/state/app_controller.dart';

import 'helpers/fake_orcsync_backend.dart';

Map<String, dynamic> _peerCapabilitiesOk({
  required String peerId,
  required int availableBytes,
}) {
  return PeerCapabilitiesResponseDto(
    targetDeviceId: peerId,
    manifest: ReceivingCapabilityManifestDto(
      schemaVersion: 1,
      generation: 1,
      supportedProtocolVersions: const [1],
      supportedRoutingTemplateVersions: const [1, 2],
      supportedMetadataFields: const ['exif.capture_time'],
      maxTransferBytes: 10 * 1024 * 1024 * 1024,
      maxConcurrentTransfers: 4,
      supportsResumableStaging: true,
      namingPolicy: const TargetNamingPolicyDto(
        caseSensitivity: CaseSensitivityDto.caseInsensitivePreserving,
        unicodeNormalization: UnicodeNormalizationPolicyDto.nfc,
        maxComponentBytes: 200,
        maxRelativePathBytes: 1024,
        rejectWindowsReservedNames: true,
        rejectTrailingDotsAndSpaces: true,
      ),
      availableGuarantees: const [DurabilityGuaranteeDto.atomicVisibility],
    ),
    operationalStatus: TargetOperationalStatusDto(
      availableCapacityBytes: availableBytes,
      temporarilyPausedBackground: false,
    ),
  ).toJson();
}

void main() {
  testWidgets(
    'DevicesScreen and DeviceDetailScreen render live Online, Direct Link, Offline, and Revoked badges',
    (tester) async {
      final peers = [
        normalizeTestPeerJson({
          'device_id': 'dev_online',
          'display_name': 'Ubuntu Desktop',
          'cert_fingerprint_blake3': '1' * 64,
          'endpoint_addr': '192.168.1.20:49210',
          'revoked': false,
        }),
        normalizeTestPeerJson({
          'device_id': 'dev_direct',
          'display_name': 'Field Pixel',
          'cert_fingerprint_blake3': '2' * 64,
          'endpoint_addr': '192.168.1.21:49210',
          'revoked': false,
        }),
        normalizeTestPeerJson({
          'device_id': 'dev_offline',
          'display_name': 'Laptop Away',
          'cert_fingerprint_blake3': '3' * 64,
          'endpoint_addr': '192.168.1.22:49210',
          'revoked': false,
        }),
        normalizeTestPeerJson({
          'device_id': 'dev_revoked',
          'display_name': 'Old Tablet',
          'cert_fingerprint_blake3': '4' * 64,
          'endpoint_addr': '192.168.1.23:49210',
          'revoked': true,
        }),
      ];

      late FakeOrcsyncBackend backend;
      backend = FakeOrcsyncBackend(
        peers: peers,
        handler: (req) async {
          final cmd = req['cmd'] as String?;
          if (cmd == 'query_peer_capabilities') {
            final pid = req['peer_device_id'] as String;
            if (pid == 'dev_online') {
              return _peerCapabilitiesOk(
                peerId: pid,
                availableBytes: 50 * 1024 * 1024 * 1024,
              );
            }
            if (pid == 'dev_direct') {
              return _peerCapabilitiesOk(
                peerId: pid,
                availableBytes: 12 * 1024 * 1024 * 1024,
              );
            }
            return const {
              'status': 'error',
              'code': 'peer_unavailable',
              'disposition': 'retryable',
              'message': 'Peer unreachable',
            };
          }
          if (cmd == 'reconcile_peer_contracts') {
            final pid = req['peer_device_id'] as String?;
            if (pid == 'dev_offline') {
              return const ContractsReconciledResponseDto(
                peersContacted: 0,
                contractsUpdated: 0,
              ).toJson();
            }
            return const ContractsReconciledResponseDto(
              peersContacted: 1,
              contractsUpdated: 0,
            ).toJson();
          }
          return backend.defaultHandle(req);
        },
      );

      final controller = AppController(
        backend: backend,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();
      controller.setPeerDirectLinkReachability(
        'dev_direct',
        active: true,
        activeEndpoint: '192.168.49.1:49210',
      );

      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(body: DevicesScreen(controller: controller)),
        ),
      );
      await tester.pumpAndSettle();

      // Static "Trusted" pill must be retired; live badges must appear distinctly.
      expect(find.text('Trusted'), findsNothing);
      expect(find.text('Online'), findsOneWidget);
      expect(find.text('Direct Link'), findsOneWidget);
      expect(find.text('Offline'), findsOneWidget);
      expect(find.text('Revoked'), findsOneWidget);

      // Expand Ubuntu Desktop accordion and open full-page DeviceDetailScreen
      await tester.tap(find.byKey(const Key('peer_accordion_header_dev_online')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('peer_detail_btn_dev_online')));
      await tester.pumpAndSettle();

      expect(find.byType(DeviceDetailScreen), findsOneWidget);
      expect(find.byKey(const Key('peer_connection_status_card')), findsOneWidget);
      expect(find.text('Connected via Wi-Fi'), findsOneWidget);
      expect(find.textContaining('50 GB free storage'), findsOneWidget);
      expect(find.text('Test Connection'), findsNothing);
      expect(find.text('Check Connection'), findsNothing);

      // Navigate back and open DeviceDetailScreen for Direct Link peer
      Navigator.of(tester.element(find.byType(DeviceDetailScreen))).pop();
      await tester.pumpAndSettle();

      await tester.tap(find.byKey(const Key('peer_accordion_header_dev_direct')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('peer_detail_btn_dev_direct')));
      await tester.pumpAndSettle();

      expect(find.text('Connected via Direct Link'), findsOneWidget);
      expect(find.text('192.168.49.1:49210'), findsOneWidget);
      expect(find.textContaining('12 GB free storage'), findsOneWidget);
      expect(find.text('Test Connection'), findsNothing);
      expect(find.text('Check Connection'), findsNothing);

      controller.dispose();
    },
  );

  test('refreshPeerReachability fires zero probes while app is backgrounded', () async {
    late FakeOrcsyncBackend backend;
    backend = FakeOrcsyncBackend(
      peers: [
        normalizeTestPeerJson({
          'device_id': 'dev_online',
          'display_name': 'Ubuntu Desktop',
          'cert_fingerprint_blake3': '1' * 64,
          'endpoint_addr': '192.168.1.20:49210',
          'revoked': false,
        }),
      ],
      handler: (req) async {
        if (req['cmd'] == 'query_peer_capabilities') {
          return _peerCapabilitiesOk(
            peerId: req['peer_device_id'] as String,
            availableBytes: 10 * 1024 * 1024 * 1024,
          );
        }
        return backend.defaultHandle(req);
      },
    );

    final controller = AppController(
      backend: backend,
      enablePeriodicRefresh: false,
    );
    await controller.initialize();
    backend.sentCommands.clear();

    // Background the app: reachability probes MUST be a strict no-op.
    controller.setAppForeground(false);
    await controller.refreshPeerReachability();
    await controller.refreshPeerReachability(peerDeviceId: 'dev_online');

    final bgProbes = backend.sentCommands
        .where((c) => c['cmd'] == 'query_peer_capabilities')
        .toList();
    expect(bgProbes, isEmpty);

    // Foreground the app: probe now runs and transitions peer to onlineWifi.
    controller.setAppForeground(true);
    await controller.refreshPeerReachability();

    final fgProbes = backend.sentCommands
        .where((c) => c['cmd'] == 'query_peer_capabilities')
        .toList();
    expect(fgProbes, isNotEmpty);
    expect(
      controller.peerReachabilityByDeviceId('dev_online')?.state,
      PeerReachabilityState.onlineWifi,
    );

    controller.dispose();
  });

  testWidgets(
    'UDP discovery beacon does not blink firewalled peer green and shows firewall hint in DeviceDetailScreen',
    (tester) async {
      final nowIso = DateTime.now().toUtc().toIso8601String();
      late FakeOrcsyncBackend backend;
      backend = FakeOrcsyncBackend(
        peers: [
          normalizeTestPeerJson({
            'device_id': 'dev_win',
            'display_name': 'Windows PC',
            'cert_fingerprint_blake3': '5' * 64,
            'endpoint_addr': '192.168.1.50:49210',
            'revoked': false,
          }),
        ],
        handler: (req) async {
          final cmd = req['cmd'] as String?;
          if (cmd == 'discover_lan_peers') {
            return {
              'status': 'lan_peers_discovered',
              'discovery_port': 42024,
              'peers_discovered': [
                {
                  'device_id': 'dev_win',
                  'display_name': 'Windows PC',
                  'protocol_version': 1,
                  'endpoint_addr': '192.168.1.50:49210',
                  'cert_fingerprint_blake3': '5' * 64,
                  'observed_at': nowIso,
                },
              ],
              'trusted_endpoints_updated': 0,
            };
          }
          if (cmd == 'list_discovered_peers') {
            return {
              'status': 'discovered_peers',
              'items': [
                {
                  'device_id': 'dev_win',
                  'display_name': 'Windows PC',
                  'protocol_version': 1,
                  'endpoint_addr': '192.168.1.50:49210',
                  'cert_fingerprint_blake3': '5' * 64,
                  'observed_at': nowIso,
                },
              ],
            };
          }
          if (cmd == 'query_peer_capabilities') {
            return const {
              'status': 'error',
              'code': 'peer_unavailable',
              'disposition': 'retryable',
              'message': 'Timed out connecting to 192.168.1.50:49210',
            };
          }
          if (cmd == 'reconcile_peer_contracts') {
            return const ContractsReconciledResponseDto(
              peersContacted: 0,
              contractsUpdated: 0,
            ).toJson();
          }
          return backend.defaultHandle(req);
        },
      );

      final controller = AppController(
        backend: backend,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      // Run UDP discovery without triggering refresh: peer must stay Offline, never blink Online.
      await controller.discoverLanPeers(
        reason: 'manual',
        triggerRefresh: false,
      );
      expect(
        controller.peerReachabilityByDeviceId('dev_win')?.state,
        PeerReachabilityState.offline,
      );
      expect(
        controller.peerReachabilityByDeviceId('dev_win')?.udpHeardRecently,
        isTrue,
      );

      await tester.pumpWidget(
        MaterialApp(
          home: DeviceDetailScreen(
            controller: controller,
            peerDeviceId: 'dev_win',
          ),
        ),
      );
      await tester.pumpAndSettle();

      expect(find.text('Offline'), findsOneWidget);
      expect(find.text('Online'), findsNothing);
      expect(
        find.byKey(const Key('peer_udp_firewall_hint_banner')),
        findsOneWidget,
      );

      controller.dispose();
    },
  );
}
