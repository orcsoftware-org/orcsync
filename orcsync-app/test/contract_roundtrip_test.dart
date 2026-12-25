import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:orcsync_app/backend/generated/orcsync_api_client.g.dart';
import 'package:orcsync_app/backend/orcsync_backend.dart';
import 'package:orcsync_app/models/orcsync_models.dart';

class _ReplayBackend extends OrcsyncBackend {
  final Map<String, Map<String, dynamic>> responseByCmd;
  final List<Map<String, dynamic>> recorded = [];
  Map<String, dynamic>? overrideResponse;

  _ReplayBackend(this.responseByCmd);

  @override
  String get archiveDir => '/tmp/archive';

  @override
  String get backendLabel => 'replay';

  @override
  String get dataDir => '';

  @override
  Future<void> initialize({int? fixedPeerPort}) async {}

  @override
  Future<Map<String, dynamic>> sendCommand(
    Map<String, dynamic> requestPayload,
  ) async {
    recorded.add(requestPayload);
    if (overrideResponse != null) return overrideResponse!;
    final cmd = requestPayload['cmd']?.toString() ?? '';
    return responseByCmd[cmd] ?? {'status': 'error', 'code': 'validation_error', 'disposition': 'terminal', 'message': 'unmapped $cmd'};
  }
}

/// Recursively strips map entries whose value is `null` so Rust's default
/// `"field": null` serialization compares cleanly against Dart's omit-null
/// `toJson()` output while still verifying 100% lossless preservation of every
/// populated key, type, enum, list, and nested map.
dynamic _stripNullMapEntries(dynamic value) {
  if (value is Map) {
    final out = <String, dynamic>{};
    for (final entry in value.entries) {
      if (entry.value != null) {
        out[entry.key.toString()] = _stripNullMapEntries(entry.value);
      }
    }
    return out;
  }
  if (value is List) {
    return value.map(_stripNullMapEntries).toList();
  }
  return value;
}

void main() {
  final goldenFile = File('../spec/contracts/management_golden.json');
  late Map<String, dynamic> golden;
  late List<Map<String, dynamic>> goldenRequests;
  late List<Map<String, dynamic>> goldenResponses;
  late List<Map<String, dynamic>> goldenEvents;
  late Map<String, String> cmdRespMap;
  late Map<String, Map<String, dynamic>> responseByStatus;

  setUpAll(() {
    expect(
      goldenFile.existsSync(),
      isTrue,
      reason: 'spec/contracts/management_golden.json must exist (run make gen-contracts)',
    );
    golden = jsonDecode(goldenFile.readAsStringSync()) as Map<String, dynamic>;
    goldenRequests = (golden['requests'] as List<dynamic>)
        .map((e) => Map<String, dynamic>.from(e as Map))
        .toList();
    goldenResponses = (golden['responses'] as List<dynamic>)
        .map((e) => Map<String, dynamic>.from(e as Map))
        .toList();
    goldenEvents = (golden['events'] as List<dynamic>)
        .map((e) => Map<String, dynamic>.from(e as Map))
        .toList();
    cmdRespMap = (golden['command_response_map'] as Map<String, dynamic>)
        .map((k, v) => MapEntry(k, v.toString()));
    responseByStatus = {
      for (final r in goldenResponses) r['status'].toString(): r,
    };
  });

  test('every Rust-serialized ManagementResponse round-trips cleanly through generated Dart DTOs', () {
    expect(goldenResponses.length, greaterThanOrEqualTo(50));

    for (final raw in goldenResponses) {
      final status = raw['status'].toString();
      final parsed = ManagementResponseDto.fromJson(raw);
      expect(parsed.status, equals(status), reason: 'status mismatch for $status');

      final reencoded = parsed.toJson();
      expect(
        _stripNullMapEntries(reencoded),
        equals(_stripNullMapEntries(raw)),
        reason: 'Lossless round-trip failed for ManagementResponse "$status"',
      );
    }
  });

  test('every Rust-serialized ManagementRequest round-trips cleanly through generated Dart DTOs', () {
    expect(goldenRequests.length, greaterThanOrEqualTo(70));

    for (final raw in goldenRequests) {
      final cmd = raw['cmd'].toString();
      final parsed = ManagementRequestDto.fromJson(raw);
      expect(parsed.cmd, equals(cmd), reason: 'cmd mismatch for $cmd');

      final reencoded = parsed.toJson();
      expect(
        _stripNullMapEntries(reencoded),
        equals(_stripNullMapEntries(raw)),
        reason: 'Lossless round-trip failed for ManagementRequest "$cmd"',
      );
    }
  });

  test('every Rust-serialized SequencedManagementEvent round-trips cleanly through generated Dart DTOs', () {
    expect(goldenEvents.length, greaterThanOrEqualTo(10));

    for (final raw in goldenEvents) {
      final evType = (raw['payload'] as Map)['type'].toString();
      final parsed = SequencedManagementEventDto.fromJson(raw);
      expect(parsed.payload?.type, equals(evType), reason: 'payload type mismatch for $evType');

      final reencoded = parsed.toJson();
      expect(
        _stripNullMapEntries(reencoded),
        equals(_stripNullMapEntries(raw)),
        reason: 'Lossless round-trip failed for SequencedManagementEvent "$evType"',
      );
    }
  });

  test('OrcsyncApiClient executes typed commands, unwraps responses, and translates errors strictly', () async {
    final byCmd = <String, Map<String, dynamic>>{
      for (final entry in cmdRespMap.entries)
        entry.key: responseByStatus[entry.value]!,
    };
    final backend = _ReplayBackend(byCmd);
    final api = OrcsyncApiClient(backend);

    // 1. Newtype struct response unwrap
    final diag = await api.getDiagnostics();
    expect(diag.deviceId, equals('dev_local_1'));
    expect(diag.platform, equals(TargetPlatformDto.ubuntu));
    expect(diag.coreVersion, equals(kOrcsyncAppVersion));

    // 2. Single-items list response unwrap
    final peers = await api.listTrustedPeers();
    expect(peers, hasLength(1));
    expect(peers.first.displayName, equals('Ubuntu Desktop'));

    // 3. Multi-field struct response
    final defDest = await api.setDefaultDestinationRoot(
      destinationRoot: '/home/user/ORCSync',
    );
    expect(defDest.isConfigured, isTrue);
    expect(defDest.destinationRoot, equals('/home/user/ORCSync'));

    // 4. Unit response
    await api.cancelPairingSessionV2();
    expect(backend.recorded.last['cmd'], equals('cancel_pairing_session_v2'));

    // 5. Error response -> OrcsyncBackendException
    backend.overrideResponse = responseByStatus['error'];
    await expectLater(
      api.getDiagnostics(),
      throwsA(
        isA<OrcsyncBackendException>()
            .having((e) => e.code, 'code', 'validation_error')
            .having((e) => e.disposition, 'disposition', 'terminal')
            .having((e) => e.message, 'message', 'Sample validation error'),
      ),
    );

    // 6. Unexpected status mismatch -> FormatException (fail loud, never silent fallback)
    backend.overrideResponse = responseByStatus['peer_revoked'];
    await expectLater(
      api.getDiagnostics(),
      throwsA(isA<FormatException>()),
    );
  });
}
