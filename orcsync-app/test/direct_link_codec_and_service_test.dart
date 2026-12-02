import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:orcsync_app/models/pairing_invite_codec.dart';
import 'package:orcsync_app/services/wifi_direct_service.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  group('PairingInviteCodec Direct Link (orcsync://direct?v=1)', () {
    test('round-trips valid DirectLinkInviteModel cleanly', () {
      final invite = DirectLinkInviteModel(
        ssid: 'DIRECT-OR-A1B2C3D4',
        passphrase: 'Passphrase1234567890',
        endpointAddr: '192.168.49.1:49210',
        deviceId: 'dev_host_android',
        displayName: 'Pixel 9 Pro',
        certFingerprintBlake3: 'a' * 64,
        pairingToken: 'tok_single_use_12345',
        expiresAt: '2026-12-01T15:00:00.000Z',
      );

      final encoded = PairingInviteCodec.encodeDirectLink(invite);
      expect(encoded.startsWith('orcsync://direct?'), isTrue);
      expect(encoded.length, lessThan(320));

      final decoded = PairingInviteCodec.tryDecodeDirectLink(encoded);
      expect(decoded, isNotNull);
      expect(decoded!.version, 1);
      expect(decoded.ssid, invite.ssid);
      expect(decoded.passphrase, invite.passphrase);
      expect(decoded.endpointAddr, invite.endpointAddr);
      expect(decoded.hostIp, '192.168.49.1');
      expect(decoded.peerPort, 49210);
      expect(decoded.deviceId, invite.deviceId);
      expect(decoded.displayName, invite.displayName);
      expect(decoded.certFingerprintBlake3, invite.certFingerprintBlake3);
      expect(decoded.pairingToken, invite.pairingToken);

      final v2 = decoded.toPairingOfferV2();
      expect(v2.version, 2);
      expect(v2.endpointAddr, '192.168.49.1:49210');
      expect(v2.pairingToken, invite.pairingToken);
    });

    test('returns null for non-direct URIs (e.g. orcsync://pair?v=2)', () {
      const pairV2 =
          'orcsync://pair?v=2&a=192.168.1.10:49210&i=dev_1&n=PC&f=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa&t=tok1&e=1800000000';
      expect(PairingInviteCodec.tryDecodeDirectLink(pairV2), isNull);
      expect(PairingInviteCodec.tryDecodeDirectLink('hello world'), isNull);
    });

    test('rejects non-DIRECT- SSID, short passphrase, bad port, or missing fingerprint', () {
      final fp = 'b' * 64;
      expect(
        () => PairingInviteCodec.tryDecodeDirectLink(
          'orcsync://direct?v=1&s=HomeWifi&p=ValidPass123&a=192.168.49.1:49210&i=dev1&n=Phone&f=$fp&t=tok1&e=1800000000',
        ),
        throwsFormatException,
      );
      expect(
        () => PairingInviteCodec.tryDecodeDirectLink(
          'orcsync://direct?v=1&s=DIRECT-OR-12345678&p=short&a=192.168.49.1:49210&i=dev1&n=Phone&f=$fp&t=tok1&e=1800000000',
        ),
        throwsFormatException,
      );
      expect(
        () => PairingInviteCodec.tryDecodeDirectLink(
          'orcsync://direct?v=1&s=DIRECT-OR-12345678&p=ValidPass123&a=192.168.49.1:99999&i=dev1&n=Phone&f=$fp&t=tok1&e=1800000000',
        ),
        throwsFormatException,
      );
      expect(
        () => PairingInviteCodec.tryDecodeDirectLink(
          'orcsync://direct?v=1&s=DIRECT-OR-12345678&p=ValidPass123&a=192.168.49.1:49210&i=dev1&n=Phone&f=shortfp&t=tok1&e=1800000000',
        ),
        throwsFormatException,
      );
      expect(
        () => PairingInviteCodec.tryDecodeDirectLink(
          'orcsync://direct?v=2&s=DIRECT-OR-12345678&p=ValidPass123&a=192.168.49.1:49210&i=dev1&n=Phone&f=$fp&t=tok1&e=1800000000',
        ),
        throwsFormatException,
      );
    });
  });

  group('WifiDirectService channel bridge', () {
    const methodChannelName = 'com.orcsync.app/wifi_direct_test';
    const eventChannelName = 'com.orcsync.app/wifi_direct_events_test';
    final methodChannel = const MethodChannel(methodChannelName);
    final eventChannel = const EventChannel(eventChannelName);

    tearDown(() {
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
          .setMockMethodCallHandler(methodChannel, null);
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
          .setMockStreamHandler(eventChannel, null);
    });

    test('acts as safe no-op when unsupported (non-Android desktop)', () async {
      final svc = WifiDirectService(
        channel: methodChannel,
        eventChannel: eventChannel,
        isSupportedOverride: false,
      );
      expect(svc.isSupported, isFalse);
      expect(await svc.hasPermissions(), isFalse);
      expect(await svc.requestPermissions(), isFalse);
      expect((await svc.getState()).status, WifiDirectStatus.idle);
      await svc.stopAll();
      await svc.stopDirectHost();
      await svc.leaveDirectGroup();
      expect(await svc.events().toList(), isEmpty);
      expect(
        () => svc.startDirectHost(
          ssid: 'DIRECT-OR-12345678',
          passphrase: 'Passphrase1234567890',
        ),
        throwsUnsupportedError,
      );
    });

    test('handles host, join, stop, and EventChannel state stream transitions', () async {
      final calls = <MethodCall>[];
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
          .setMockMethodCallHandler(methodChannel, (call) async {
        calls.add(call);
        switch (call.method) {
          case 'hasPermissions':
            return true;
          case 'startDirectHost':
            return <String, Object?>{
              'state': 'hosting',
              'role': 'host',
              'ssid': call.arguments['ssid'],
              'passphrase': call.arguments['passphrase'],
              'host_ip': '192.168.49.1',
              'local_ip': '192.168.49.1',
              'client_count': 0,
            };
          case 'joinDirectGroup':
            return <String, Object?>{
              'state': 'connected',
              'role': 'joiner',
              'ssid': call.arguments['ssid'],
              'passphrase': call.arguments['passphrase'],
              'host_ip': '192.168.49.1',
              'local_ip': '192.168.49.23',
              'client_count': 0,
            };
          case 'stopAll':
          case 'stopDirectHost':
          case 'leaveDirectGroup':
            return true;
          case 'getState':
            return <String, Object?>{'state': 'idle'};
          default:
            return null;
        }
      });

      final emitted = <WifiDirectState>[];
      MockStreamHandlerEventSink? eventSink;
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
          .setMockStreamHandler(
        eventChannel,
        MockStreamHandler.inline(
          onListen: (_, sink) {
            eventSink = sink;
          },
          onCancel: (_) {
            eventSink = null;
          },
        ),
      );

      final svc = WifiDirectService(
        channel: methodChannel,
        eventChannel: eventChannel,
        isSupportedOverride: true,
      );

      final sub = svc.events().listen(emitted.add);

      expect(await svc.hasPermissions(), isTrue);
      final hostState = await svc.startDirectHost(
        ssid: 'DIRECT-OR-A1B2C3D4',
        passphrase: 'Passphrase1234567890',
      );
      expect(hostState.status, WifiDirectStatus.hosting);
      expect(hostState.role, WifiDirectRole.host);
      expect(hostState.isActive, isTrue);
      expect(hostState.hostIp, '192.168.49.1');

      eventSink?.success(<String, Object?>{
        'state': 'connected',
        'role': 'host',
        'ssid': 'DIRECT-OR-A1B2C3D4',
        'host_ip': '192.168.49.1',
        'client_count': 1,
      });
      await Future<void>.delayed(const Duration(milliseconds: 20));
      expect(emitted.length, 1);
      expect(emitted.first.status, WifiDirectStatus.connected);
      expect(emitted.first.clientCount, 1);

      final joinState = await svc.joinDirectGroup(
        ssid: 'DIRECT-OR-CAFEBABE',
        passphrase: 'JoinPassphrase123456',
      );
      expect(joinState.status, WifiDirectStatus.connected);
      expect(joinState.role, WifiDirectRole.joiner);
      expect(joinState.localIp, '192.168.49.23');

      await svc.stopAll();
      expect(calls.map((c) => c.method), containsAll(<String>[
        'hasPermissions',
        'startDirectHost',
        'joinDirectGroup',
        'stopAll',
      ]));

      await sub.cancel();
    });
  });
}
