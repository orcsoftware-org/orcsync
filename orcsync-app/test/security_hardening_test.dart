import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:orcsync_app/backend/desktop_ipc_backend.dart';
import 'package:orcsync_app/models/orcsync_models.dart';
import 'package:orcsync_app/models/pairing_invite_codec.dart';

void main() {
  group('ADR-0010 D6 legacy invite gzip bomb protection', () {
    test('rejects legacy v1 invite whose gzip expands past 64 KiB cap', () {
      // 256 KiB of zeros compresses to ~300 bytes with gzip, testing decompression ceiling.
      final zeros = List<int>.filled(256 * 1024, 0x41);
      final compressed = gzip.encode(zeros);
      final b64 = base64Url.encode(compressed).replaceAll('=', '');
      final bombUri = 'orcsync://pair?v=1&d=$b64';

      expect(
        () => PairingInviteCodec.decode(bombUri),
        throwsA(isA<FormatException>()),
      );
    });
  });

  group('ADR-0010 D8 DesktopIpcBackend hardening', () {
    test('accepts loopback IPC addresses and rejects non-loopback hosts', () {
      final v4 = DesktopIpcBackend.parseAndValidateLoopbackIpcAddr('127.0.0.1:49211');
      expect(v4.host, '127.0.0.1');
      expect(v4.port, 49211);

      final v6 = DesktopIpcBackend.parseAndValidateLoopbackIpcAddr('[::1]:49212');
      expect(v6.host, '::1');
      expect(v6.port, 49212);

      for (final bad in [
        '192.168.1.50:49211',
        '0.0.0.0:49211',
        'evil.attacker.com:49211',
        '127.0.0.1:0',
        '127.0.0.1:70000',
        '',
      ]) {
        expect(
          () => DesktopIpcBackend.parseAndValidateLoopbackIpcAddr(bad),
          throwsA(isA<OrcsyncBackendException>()),
          reason: 'Should reject IPC address: $bad',
        );
      }
    });

    test('release mode does not search CWD or parent Cargo target dirs for daemon binary', () {
      const attackerBinary = '/tmp/untrusted/orcsync-core/target/release/orcsync-daemon';
      final resolvedRelease = DesktopIpcBackend.resolveDaemonBinaryForPlatform(
        environment: const {},
        resolvedExecutablePath: '/opt/orcsync/orcsync_app',
        currentDirectoryPath: '/tmp/untrusted',
        isWindows: false,
        isMacOS: false,
        allowDevFallback: false,
        fileExistsSync: (p) => p == attackerBinary,
      );
      expect(resolvedRelease, '/opt/orcsync/orcsync-daemon');

      final resolvedDev = DesktopIpcBackend.resolveDaemonBinaryForPlatform(
        environment: const {},
        resolvedExecutablePath: '/opt/orcsync/orcsync_app',
        currentDirectoryPath: '/tmp/untrusted',
        isWindows: false,
        isMacOS: false,
        allowDevFallback: true,
        fileExistsSync: (p) => p == attackerBinary,
      );
      expect(resolvedDev, attackerBinary);
    });
  });
}
