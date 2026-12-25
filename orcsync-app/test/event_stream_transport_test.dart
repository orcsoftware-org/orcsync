import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:isolate';
import 'dart:typed_data';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:orcsync_app/backend/android_core_backend.dart';
import 'package:orcsync_app/backend/desktop_ipc_backend.dart';
import 'package:orcsync_app/models/orcsync_models.dart';

Uint8List _encodeFrame(Map<String, dynamic> obj) {
  final body = utf8.encode(jsonEncode(obj));
  final header = ByteData(4)..setUint32(0, body.length, Endian.big);
  final out = Uint8List(4 + body.length);
  out.setAll(0, header.buffer.asUint8List());
  out.setAll(4, body);
  return out;
}

void _fakeFfiCommandWorker(SendPort mainReplyPort) {
  final cmdPort = ReceivePort();
  mainReplyPort.send(cmdPort.sendPort);
  cmdPort.listen((msg) {
    if (msg is! List || msg.length < 3) return;
    final id = msg[0] as int;
    final op = msg[1] as String;
    if (op == 'init') {
      mainReplyPort.send(<Object?>[
        id,
        true,
        jsonEncode({
          'ok': true,
          'auth_token': 'tok_test_android',
          'archive_dir': '/tmp/orcsync_test/archive',
        }),
      ]);
    } else if (op == 'shutdown' || op == 'close') {
      mainReplyPort.send(<Object?>[id, true, '']);
      cmdPort.close();
    } else {
      mainReplyPort.send(<Object?>[id, true, jsonEncode({'status': 'ok'})]);
    }
  });
}

void _fakeAndroidEventPoller(List<Object?> args) {
  final mainPort = args[0] as SendPort;
  final batch = jsonEncode({
    'ok': true,
    'last_seq': 7,
    'closed': true,
    'events': [
      {
        'seq_no': 7,
        'event_kind': 'trust',
        'summary': 'pairing_request_received',
        'occurred_at': '2026-12-01T12:00:00Z',
        'payload': {
          'type': 'pairing_requests_changed',
          'pending_count': 2,
        },
      },
    ],
  });
  mainPort.send(batch);
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  test('DesktopIpcBackend streams multiple coalesced frames and emits ResyncRequired on daemon seq reset', () async {
    final tmpDir = await Directory.systemTemp.createTemp('orcsync_ipc_events_');
    var subscribeCount = 0;
    final server = await ServerSocket.bind(InternetAddress.loopbackIPv4, 0);

    final subServer = server.listen((socket) {
      var buf = Uint8List(0);
      socket.listen((chunk) {
        final merged = Uint8List(buf.length + chunk.length);
        merged.setAll(0, buf);
        merged.setAll(buf.length, chunk);
        buf = merged;
        if (buf.length < 4) return;
        final len = ByteData.sublistView(buf, 0, 4).getUint32(0, Endian.big);
        if (buf.length < 4 + len) return;
        final reqJson = utf8.decode(Uint8List.sublistView(buf, 4, 4 + len));
        final env = jsonDecode(reqJson) as Map<String, dynamic>;
        final req = env['request'] as Map<String, dynamic>;
        final cmd = req['cmd']?.toString();

        if (cmd == 'get_diagnostics') {
          socket.add(_encodeFrame({
            'status': 'diagnostics',
            'device_id': 'dev_test',
            'display_name': 'Test Host',
            'cert_fingerprint_blake3': 'abc',
            'peer_listen_addr': '127.0.0.1:49210',
            'platform': 'linux',
            'observation_limitation_notice': 'notice',
            'total_spool_bytes': 0,
            'max_spool_bytes': 1024,
            'active_contracts_count': 0,
            'trusted_peers_count': 0,
            'archive_entries_count': 0,
            'schedule_policy': {},
          }));
          socket.flush();
        } else if (cmd == 'subscribe_events') {
          subscribeCount++;
          if (subscribeCount == 1) {
            // Coalesce handshake + 2 live events into a single TCP write, then close to trigger reconnect.
            final f0 = _encodeFrame({
              'status': 'event_subscription_started',
              'current_seq': 5,
            });
            final f1 = _encodeFrame({
              'seq_no': 6,
              'event_kind': 'peer',
              'summary': 'peer_online',
              'occurred_at': '2026-12-01T12:00:00Z',
              'payload': {
                'type': 'peer_reachability_changed',
                'peer_device_id': 'dev_phone_1',
                'reachability': 'online_wifi',
                'endpoint_addr': '192.168.1.20:49210',
              },
            });
            final f2 = _encodeFrame({
              'seq_no': 7,
              'event_kind': 'feed',
              'summary': 'feed_updated',
              'occurred_at': '2026-12-01T12:00:01Z',
              'payload': {
                'type': 'sync_feed_updated',
                'latest_seq': 12,
                'open_attention_count': 1,
              },
            });
            final combined = Uint8List(f0.length + f1.length + f2.length)
              ..setAll(0, f0)
              ..setAll(f0.length, f1)
              ..setAll(f0.length + f1.length, f2);
            socket.add(combined);
            socket.flush().then((_) => socket.close());
          } else {
            // Simulate daemon restart with current_seq < last_seq (0 < 7) -> client synthesizes ResyncRequired.
            socket.add(_encodeFrame({
              'status': 'event_subscription_started',
              'current_seq': 0,
            }));
            socket.flush();
          }
        }
      });
    });

    final fakeBin = File('${tmpDir.path}/fake-daemon');
    await fakeBin.writeAsString('bin');
    final mtime = (await fakeBin.lastModified()).millisecondsSinceEpoch + 60000;
    await File('${tmpDir.path}/management.token').writeAsString('tok_ipc_test');
    await File('${tmpDir.path}/daemon_info.json').writeAsString(jsonEncode({
      'ipc_addr': '127.0.0.1:${server.port}',
      'archive_dir': '${tmpDir.path}/archive',
      'binary_mtime_ms': mtime,
      'pid': 0,
    }));

    final backend = DesktopIpcBackend(
      dataDir: tmpDir.path,
      defaultDisplayName: 'Test',
      daemonBinaryPath: fakeBin.path,
    );

    final received = <SequencedManagementEventDto>[];
    final gotAll = Completer<void>();
    final eventSub = backend.events.listen((ev) {
      received.add(ev);
      if (received.length >= 3 && !gotAll.isCompleted) {
        gotAll.complete();
      }
    });

    await backend.initialize();
    await gotAll.future.timeout(const Duration(seconds: 5));

    expect(received.length, greaterThanOrEqualTo(3));
    expect(received[0].seqNo, 6);
    expect(received[0].payload, isA<CoreEventPayloadPeerReachabilityChangedDto>());
    expect(received[1].seqNo, 7);
    expect(received[1].payload, isA<CoreEventPayloadSyncFeedUpdatedDto>());
    expect(received[2].payload, isA<CoreEventPayloadResyncRequiredDto>());
    expect(
      (received[2].payload as CoreEventPayloadResyncRequiredDto).reason,
      'ipc_reconnected',
    );

    await eventSub.cancel();
    await backend.dispose();
    await subServer.cancel();
    await server.close();
    await tmpDir.delete(recursive: true);
  });

  test('AndroidCoreBackend streams typed events from dedicated poller isolate', () async {
    const channel = MethodChannel('com.orcsync.app/platform');
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(channel, (call) async {
      if (call.method == 'getAppEnvironment') {
        return <String, dynamic>{
          'data_dir': '/tmp/orcsync_android_test',
          'device_name': 'Pixel Test',
          'saf_bridge_addr': '',
          'saf_bridge_token': '',
        };
      }
      return null;
    });

    final pool = PersistentFfiWorkerPool(workerEntryPoint: _fakeFfiCommandWorker);
    final backend = AndroidCoreBackend(
      workerPool: pool,
      enableEventPoller: true,
      eventPollerEntryPoint: _fakeAndroidEventPoller,
    );

    final firstEvent = backend.events.first;
    await backend.initialize();

    final ev = await firstEvent.timeout(const Duration(seconds: 5));
    expect(ev.seqNo, 7);
    expect(ev.payload, isA<CoreEventPayloadPairingRequestsChangedDto>());
    expect(
      (ev.payload as CoreEventPayloadPairingRequestsChangedDto).pendingCount,
      2,
    );

    await backend.dispose();
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(channel, null);
  });
}
