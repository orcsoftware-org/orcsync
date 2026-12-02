import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:orcsync_app/models/orcsync_models.dart';
import 'package:orcsync_app/models/pairing_invite_codec.dart';
import 'package:orcsync_app/screens/device_detail_screen.dart';
import 'package:orcsync_app/screens/devices_screen.dart';
import 'package:orcsync_app/screens/direct_link_screen.dart';
import 'package:orcsync_app/screens/home_shell.dart';
import 'package:orcsync_app/screens/settings_screen.dart';
import 'package:orcsync_app/services/wifi_direct_service.dart';
import 'package:orcsync_app/state/app_controller.dart';

import 'helpers/fake_orcsync_backend.dart';

class _FakeWifiDirectService extends WifiDirectService {
  final StreamController<WifiDirectState> _events =
      StreamController<WifiDirectState>.broadcast();
  WifiDirectState _state = const WifiDirectState.idle();
  bool permissionsGranted;
  int startHostCalls = 0;
  int joinCalls = 0;
  int stopAllCalls = 0;
  String? lastJoinedSsid;
  String? lastJoinedPassphrase;

  _FakeWifiDirectService({
    super.isSupportedOverride = true,
  }) : permissionsGranted = true;

  @override
  Future<bool> hasPermissions() async => isSupported && permissionsGranted;

  @override
  Future<bool> requestPermissions() async => isSupported && permissionsGranted;

  @override
  Future<WifiDirectState> startDirectHost({
    required String ssid,
    required String passphrase,
  }) async {
    startHostCalls++;
    _state = WifiDirectState(
      status: WifiDirectStatus.hosting,
      role: WifiDirectRole.host,
      ssid: ssid,
      passphrase: passphrase,
      hostIp: '192.168.49.1',
      localIp: '192.168.49.1',
    );
    _events.add(_state);
    return _state;
  }

  @override
  Future<WifiDirectState> joinDirectGroup({
    required String ssid,
    required String passphrase,
  }) async {
    joinCalls++;
    lastJoinedSsid = ssid;
    lastJoinedPassphrase = passphrase;
    _state = WifiDirectState(
      status: WifiDirectStatus.connected,
      role: WifiDirectRole.joiner,
      ssid: ssid,
      passphrase: passphrase,
      hostIp: '192.168.49.1',
      localIp: '192.168.49.24',
    );
    _events.add(_state);
    return _state;
  }

  @override
  Future<void> stopAll() async {
    stopAllCalls++;
    _state = const WifiDirectState.idle();
    _events.add(const WifiDirectState(status: WifiDirectStatus.disconnected));
  }

  @override
  Future<WifiDirectState> getState() async => _state;

  @override
  Stream<WifiDirectState> events() =>
      isSupported ? _events.stream : const Stream<WifiDirectState>.empty();

  void close() {
    _events.close();
  }
}

void main() {
  testWidgets(
    'Paired 1-tap reconnect connects directly, shows HomeShell active banner, and End cleans up',
    (tester) async {
      final peerFp = 'a' * 64;
      final peerJson = normalizeTestPeerJson({
        'device_id': 'dev_pixel_host',
        'display_name': 'Pixel Host',
        'cert_fingerprint_blake3': peerFp,
        'endpoint_addr': '192.168.1.50:49210',
        'revoked': false,
      });

      late FakeOrcsyncBackend backend;
      backend = FakeOrcsyncBackend(
        peers: [peerJson],
        handler: (req) async {
          switch (req['cmd']) {
            case 'list_peer_direct_credential_ids':
              return const PeerDirectCredentialIdsResponseDto(
                items: ['dev_pixel_host'],
              ).toJson();
            case 'get_peer_direct_credentials':
              return PeerDirectCredentialsResponseDto(
                peerDeviceId: 'dev_pixel_host',
                credentials: const PeerDirectCredentialsSummaryDto(
                  peerDeviceId: 'dev_pixel_host',
                  ssid: 'DIRECT-OR-CAFEBABE',
                  passphrase: 'SavedPassphrase12345',
                  updatedAt: '2026-12-01T12:00:00Z',
                ),
              ).toJson();
            case 'query_peer_capabilities':
              return const {
                'status': 'error',
                'code': 'peer_unavailable',
                'disposition': 'retryable',
                'message': 'Offline on Wi-Fi',
              };
            default:
              return backend.defaultHandle(req);
          }
        },
      );

      final fakeWifi = _FakeWifiDirectService(isSupportedOverride: true);
      final controller = AppController(
        backend: backend,
        wifiDirect: fakeWifi,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      // Open DirectLinkScreen on Join / Reconnect tab and tap 1-tap Connect Direct
      await tester.pumpWidget(
        MaterialApp(
          home: DirectLinkScreen(controller: controller, initialMode: 1),
        ),
      );
      await tester.pumpAndSettle();

      expect(find.text('1-Tap Direct Reconnect'), findsOneWidget);
      await tester.tap(find.byKey(const Key('direct_reconnect_dev_pixel_host')));
      await tester.pumpAndSettle();

      expect(fakeWifi.joinCalls, 1);
      expect(fakeWifi.lastJoinedSsid, 'DIRECT-OR-CAFEBABE');
      expect(fakeWifi.lastJoinedPassphrase, 'SavedPassphrase12345');
      expect(
        backend.sentCommands.any(
          (c) =>
              c['cmd'] == 'set_ephemeral_peer_endpoint' &&
              c['peer_device_id'] == 'dev_pixel_host' &&
              c['endpoint_addr'] == '192.168.49.1:49210',
        ),
        isTrue,
      );
      expect(
        backend.sentCommands.any(
          (c) =>
              c['cmd'] == 'announce_direct_presence' &&
              c['target_host_ip'] == '192.168.49.1',
        ),
        isTrue,
      );
      expect(
        controller.peerReachabilityByDeviceId('dev_pixel_host')?.state,
        PeerReachabilityState.directLink,
      );

      // Verify persistent HomeShell banner & 1-tap End cleanup
      await tester.pumpWidget(MaterialApp(home: HomeShell(controller: controller)));
      await tester.pumpAndSettle();

      expect(find.byKey(const Key('direct_link_active_banner')), findsOneWidget);
      expect(find.textContaining('Direct Link active • Pixel Host'), findsOneWidget);

      await tester.tap(find.byKey(const Key('direct_link_banner_end_button')));
      await tester.pumpAndSettle();

      expect(controller.isDirectLinkActive, isFalse);
      expect(backend.cancelActiveTransfersCalls, greaterThanOrEqualTo(1));
      expect(
        backend.sentCommands.any((c) => c['cmd'] == 'clear_ephemeral_peer_endpoints'),
        isTrue,
      );
      expect(fakeWifi.stopAllCalls, greaterThanOrEqualTo(1));
      expect(find.byKey(const Key('direct_link_active_banner')), findsNothing);

      controller.dispose();
      fakeWifi.close();
    },
  );

  test(
    'Paired QR join skips pairing prompt, caches credentials, sets ephemeral endpoint & announces presence',
    () async {
      final peerFp = 'b' * 64;
      final backend = FakeOrcsyncBackend(
        peers: [
          normalizeTestPeerJson({
            'device_id': 'dev_paired_host',
            'display_name': 'Paired Phone',
            'cert_fingerprint_blake3': peerFp,
            'endpoint_addr': '192.168.1.99:49210',
            'revoked': false,
          }),
        ],
      );
      final fakeWifi = _FakeWifiDirectService(isSupportedOverride: true);
      final controller = AppController(
        backend: backend,
        wifiDirect: fakeWifi,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();
      backend.sentCommands.clear();

      final invite = DirectLinkInviteModel(
        ssid: 'DIRECT-OR-11223344',
        passphrase: 'PairedDirectPass1234',
        endpointAddr: '192.168.49.1:49210',
        deviceId: 'dev_paired_host',
        displayName: 'Paired Phone',
        certFingerprintBlake3: peerFp,
        pairingToken: 'unused_for_paired_peer',
        expiresAt: '2026-12-01T15:00:00Z',
      );

      final result = await controller.joinDirectLinkFromQr(invite);
      expect(result.alreadyTrusted, isTrue);
      expect(result.pendingPairingSession, isNull);
      expect(fakeWifi.joinCalls, 1);

      // Zero Pairing v2 initiation for already-trusted peer!
      expect(
        backend.sentCommands.any((c) => c['cmd'] == 'initiate_qr_pairing_v2'),
        isFalse,
      );
      expect(
        backend.sentCommands.any(
          (c) =>
              c['cmd'] == 'save_peer_direct_credentials' &&
              c['peer_device_id'] == 'dev_paired_host' &&
              c['ssid'] == 'DIRECT-OR-11223344',
        ),
        isTrue,
      );
      expect(
        backend.sentCommands.any(
          (c) =>
              c['cmd'] == 'set_ephemeral_peer_endpoint' &&
              c['endpoint_addr'] == '192.168.49.1:49210',
        ),
        isTrue,
      );
      expect(
        backend.sentCommands.any((c) => c['cmd'] == 'announce_direct_presence'),
        isTrue,
      );

      controller.dispose();
      fakeWifi.close();
    },
  );

  test(
    'Unpaired QR join initiates Pairing v2 over Direct Link and finalizes cleanly on approval',
    () async {
      final newPeerFp = 'c' * 64;
      late FakeOrcsyncBackend backend;
      backend = FakeOrcsyncBackend(
        peers: const [],
        handler: (req) async {
          if (req['cmd'] == 'initiate_qr_pairing_v2') {
            return OutboundPairingInitiatedResponseDto(
              requestId: 'prq_direct_1',
              sasCode: '111 • 222',
              peerDeviceId: 'dev_new_host',
              peerDisplayName: 'New Android',
              peerCertPem: '-----BEGIN CERTIFICATE-----\nNEW\n-----END CERTIFICATE-----',
              peerCertFingerprintBlake3: newPeerFp,
              endpointAddr: '192.168.49.1:49210',
              alreadyTrusted: false,
            ).toJson();
          }
          return backend.defaultHandle(req);
        },
      );
      final fakeWifi = _FakeWifiDirectService(isSupportedOverride: true);
      final controller = AppController(
        backend: backend,
        wifiDirect: fakeWifi,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      final invite = DirectLinkInviteModel(
        ssid: 'DIRECT-OR-55667788',
        passphrase: 'NewDeviceDirectPass1',
        endpointAddr: '192.168.49.1:49210',
        deviceId: 'dev_new_host',
        displayName: 'New Android',
        certFingerprintBlake3: newPeerFp,
        pairingToken: 'tok_new_device_123',
        expiresAt: '2026-12-01T15:00:00Z',
      );

      final result = await controller.joinDirectLinkFromQr(invite);
      expect(result.alreadyTrusted, isFalse);
      expect(result.pendingPairingSession?.requestId, 'prq_direct_1');
      expect(fakeWifi.joinCalls, 1);

      await controller.completeDirectLinkPairingAfterApproval(
        peerDeviceId: 'dev_new_host',
        peerDisplayName: 'New Android',
        hostIp: '192.168.49.1',
        peerPort: 49210,
        ssid: invite.ssid,
        passphrase: invite.passphrase,
      );

      expect(
        backend.sentCommands.any(
          (c) =>
              c['cmd'] == 'save_peer_direct_credentials' &&
              c['peer_device_id'] == 'dev_new_host',
        ),
        isTrue,
      );
      expect(
        backend.sentCommands.any(
          (c) =>
              c['cmd'] == 'set_ephemeral_peer_endpoint' &&
              c['peer_device_id'] == 'dev_new_host' &&
              c['endpoint_addr'] == '192.168.49.1:49210',
        ),
        isTrue,
      );
      expect(
        backend.sentCommands.any((c) => c['cmd'] == 'announce_direct_presence'),
        isTrue,
      );

      controller.dispose();
      fakeWifi.close();
    },
  );

  test(
    'Revoked peer and mismatched fingerprint QR codes are rejected BEFORE joining Wi-Fi Direct',
    () async {
      final goodFp = 'd' * 64;
      final evilFp = 'e' * 64;
      final backend = FakeOrcsyncBackend(
        peers: [
          normalizeTestPeerJson({
            'device_id': 'dev_revoked',
            'display_name': 'Revoked Phone',
            'cert_fingerprint_blake3': goodFp,
            'endpoint_addr': null,
            'revoked': true,
          }),
          normalizeTestPeerJson({
            'device_id': 'dev_trusted',
            'display_name': 'Trusted Phone',
            'cert_fingerprint_blake3': goodFp,
            'endpoint_addr': '192.168.1.30:49210',
            'revoked': false,
          }),
        ],
      );
      final fakeWifi = _FakeWifiDirectService(isSupportedOverride: true);
      final controller = AppController(
        backend: backend,
        wifiDirect: fakeWifi,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      // 1. Revoked peer rejected before joinDirectGroup
      await expectLater(
        controller.joinDirectLinkFromQr(
          DirectLinkInviteModel(
            ssid: 'DIRECT-OR-11112222',
            passphrase: 'RevokedPassphrase123',
            endpointAddr: '192.168.49.1:49210',
            deviceId: 'dev_revoked',
            displayName: 'Revoked Phone',
            certFingerprintBlake3: goodFp,
            pairingToken: 'tok1',
            expiresAt: '2026-12-01T15:00:00Z',
          ),
        ),
        throwsA(isA<DirectLinkSecurityException>()),
      );

      // 2. Mismatched fingerprint rejected before joinDirectGroup
      await expectLater(
        controller.joinDirectLinkFromQr(
          DirectLinkInviteModel(
            ssid: 'DIRECT-OR-33334444',
            passphrase: 'SpoofedPassphrase123',
            endpointAddr: '192.168.49.1:49210',
            deviceId: 'dev_trusted',
            displayName: 'Trusted Phone',
            certFingerprintBlake3: evilFp,
            pairingToken: 'tok2',
            expiresAt: '2026-12-01T15:00:00Z',
          ),
        ),
        throwsA(isA<DirectLinkSecurityException>()),
      );

      expect(fakeWifi.joinCalls, 0);

      controller.dispose();
      fakeWifi.close();
    },
  );

  test(
    'Direct Link auto-tears down after idle timeout when no transfer is active',
    () async {
      final backend = FakeOrcsyncBackend();
      final fakeWifi = _FakeWifiDirectService(isSupportedOverride: true);
      final controller = AppController(
        backend: backend,
        wifiDirect: fakeWifi,
        enablePeriodicRefresh: false,
        directLinkIdleTimeout: const Duration(milliseconds: 80),
      );
      await controller.initialize();

      await controller.startDirectHost();
      expect(controller.isDirectLinkActive, isTrue);
      expect(controller.directLinkQrPayload, startsWith('orcsync://direct?'));

      // Wait for idle timeout to fire and tear down automatically
      await Future<void>.delayed(const Duration(milliseconds: 180));

      expect(controller.isDirectLinkActive, isFalse);
      expect(fakeWifi.stopAllCalls, greaterThanOrEqualTo(1));
      expect(
        backend.sentCommands.any((c) => c['cmd'] == 'clear_ephemeral_peer_endpoints'),
        isTrue,
      );

      controller.dispose();
      fakeWifi.close();
    },
  );

  testWidgets(
    'Non-Android desktop renders ZERO Direct Link UI across DevicesScreen, HomeShell, DeviceDetailScreen, and SettingsScreen',
    (tester) async {
      final peerJson = normalizeTestPeerJson({
        'device_id': 'dev_phone',
        'display_name': 'Android Phone',
        'cert_fingerprint_blake3': 'f' * 64,
        'endpoint_addr': '192.168.1.44:49210',
        'revoked': false,
      });

      late FakeOrcsyncBackend backend;
      backend = FakeOrcsyncBackend(
        peers: [peerJson],
        handler: (req) async {
          if (req['cmd'] == 'list_peer_direct_credential_ids') {
            return const PeerDirectCredentialIdsResponseDto(
              items: ['dev_phone'],
            ).toJson();
          }
          if (req['cmd'] == 'query_peer_capabilities') {
            return const {
              'status': 'error',
              'code': 'peer_unavailable',
              'disposition': 'retryable',
              'message': 'Offline',
            };
          }
          return backend.defaultHandle(req);
        },
      );

      final desktopWifi = _FakeWifiDirectService(isSupportedOverride: false);
      final controller = AppController(
        backend: backend,
        wifiDirect: desktopWifi,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      // 1. DevicesScreen: no Direct Link button and no Connect Direct action
      await tester.pumpWidget(
        MaterialApp(home: Scaffold(body: DevicesScreen(controller: controller))),
      );
      await tester.pumpAndSettle();
      expect(find.byKey(const Key('open_direct_link_button')), findsNothing);
      expect(find.text('Direct Link'), findsNothing);
      expect(find.text('Connect Direct'), findsNothing);

      // 2. DeviceDetailScreen: no Connect Direct button
      await tester.tap(find.byKey(const Key('peer_accordion_header_dev_phone')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('peer_detail_btn_dev_phone')));
      await tester.pumpAndSettle();
      expect(find.byType(DeviceDetailScreen), findsOneWidget);
      expect(find.byKey(const Key('peer_sheet_connect_direct_button')), findsNothing);
      expect(find.text('Connect Direct'), findsNothing);

      // 3. SettingsScreen: no Reset Direct Link Credentials tile
      await tester.pumpWidget(
        MaterialApp(home: SettingsScreen(controller: controller)),
      );
      await tester.pumpAndSettle();
      expect(
        find.byKey(const Key('settings_reset_direct_credentials_tile')),
        findsNothing,
      );
      expect(find.text('Reset Direct Link Credentials'), findsNothing);

      // 4. HomeShell: no Direct Link banner
      await tester.pumpWidget(MaterialApp(home: HomeShell(controller: controller)));
      await tester.pumpAndSettle();
      expect(find.byKey(const Key('direct_link_active_banner')), findsNothing);

      controller.dispose();
      desktopWifi.close();
    },
  );

  testWidgets(
    'Direct Link Host labels peers in listEphemeralPeerEndpoints as Direct Link (overriding Wi-Fi) and shows peer name in banner',
    (tester) async {
      final joinerJson = normalizeTestPeerJson({
        'device_id': 'dev_joiner_phone',
        'display_name': 'Guest Phone',
        'cert_fingerprint_blake3': '1' * 64,
        'endpoint_addr': '192.168.1.33:49210',
        'revoked': false,
      });
      final desktopJson = normalizeTestPeerJson({
        'device_id': 'dev_lan_pc',
        'display_name': 'Home Desktop',
        'cert_fingerprint_blake3': '2' * 64,
        'endpoint_addr': '192.168.1.10:49210',
        'revoked': false,
      });

      var joinerConnected = false;
      late FakeOrcsyncBackend backend;
      backend = FakeOrcsyncBackend(
        peers: [joinerJson, desktopJson],
        handler: (req) async {
          switch (req['cmd']) {
            case 'list_ephemeral_peer_endpoints':
              return EphemeralPeerEndpointsResponseDto(
                items: joinerConnected
                    ? const [
                        EphemeralPeerEndpointEntryDto(
                          peerDeviceId: 'dev_joiner_phone',
                          endpointAddr: '192.168.49.42:49210',
                        ),
                      ]
                    : const [],
              ).toJson();
            case 'query_peer_capabilities':
              final pid = req['peer_device_id'] as String;
              return PeerCapabilitiesResponseDto(
                targetDeviceId: pid,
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
                    caseSensitivity:
                        CaseSensitivityDto.caseInsensitivePreserving,
                    unicodeNormalization: UnicodeNormalizationPolicyDto.nfc,
                    maxComponentBytes: 200,
                    maxRelativePathBytes: 1024,
                    rejectWindowsReservedNames: true,
                    rejectTrailingDotsAndSpaces: true,
                  ),
                  availableGuarantees: const [
                    DurabilityGuaranteeDto.atomicVisibility,
                  ],
                ),
                operationalStatus: const TargetOperationalStatusDto(
                  availableCapacityBytes: 8 * 1024 * 1024 * 1024,
                  temporarilyPausedBackground: false,
                ),
              ).toJson();
            default:
              return backend.defaultHandle(req);
          }
        },
      );

      final fakeWifi = _FakeWifiDirectService(isSupportedOverride: true);
      final controller = AppController(
        backend: backend,
        wifiDirect: fakeWifi,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();
      await controller.startDirectHost();

      // Simulate Joiner announcing presence / reconciling over 192.168.49.42
      joinerConnected = true;
      await controller.syncDirectLinkHostState();

      expect(
        controller.peerReachabilityByDeviceId('dev_joiner_phone')?.state,
        PeerReachabilityState.directLink,
      );
      expect(
        controller.peerReachabilityByDeviceId('dev_joiner_phone')?.activeEndpoint,
        '192.168.49.42:49210',
      );
      expect(controller.directLinkBannerSubtitle, 'Guest Phone');

      // Render DevicesScreen: Guest Phone shows Direct Link, Home Desktop shows Online (Wi-Fi)
      await tester.pumpWidget(
        MaterialApp(home: Scaffold(body: DevicesScreen(controller: controller))),
      );
      await tester.pumpAndSettle();

      expect(find.text('Direct Link'), findsWidgets);
      expect(find.text('Online'), findsOneWidget);
      // IP address is kept on DeviceDetailScreen rather than cluttering Devices list
      expect(find.textContaining('192.168.49.42:49210'), findsNothing);

      // Open Guest Phone DeviceDetailScreen: must say "Connected via Direct Link", NOT "Connected via Wi-Fi"
      // (First online peer is auto-expanded; if collapsed, tap header)
      if (find.byKey(const Key('peer_detail_btn_dev_joiner_phone')).evaluate().isEmpty) {
        await tester.tap(find.byKey(const Key('peer_accordion_header_dev_joiner_phone')));
        await tester.pumpAndSettle();
      }
      await tester.tap(find.byKey(const Key('peer_detail_btn_dev_joiner_phone')));
      await tester.pumpAndSettle();
      expect(find.text('Connected via Direct Link'), findsOneWidget);
      expect(find.text('Connected via Wi-Fi'), findsNothing);
      expect(find.textContaining('192.168.49.42:49210'), findsOneWidget);

      // Pop DeviceDetailScreen before mounting HomeShell in the same MaterialApp
      Navigator.of(tester.element(find.byType(DeviceDetailScreen))).pop();
      await tester.pumpAndSettle();

      // Render HomeShell: banner must show joined peer name
      await tester.pumpWidget(MaterialApp(home: HomeShell(controller: controller)));
      await tester.pumpAndSettle();
      expect(
        find.textContaining('Direct Link active • Guest Phone'),
        findsOneWidget,
      );

      controller.dispose();
      fakeWifi.close();
    },
  );
}
