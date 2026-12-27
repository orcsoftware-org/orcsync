import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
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
}
