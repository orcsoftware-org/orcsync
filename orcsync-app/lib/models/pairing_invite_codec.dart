import 'dart:convert';
import 'dart:io';

import 'orcsync_models.dart';

/// Compact QR-friendly pairing invite codec (spec/app.md §4.2 & §7.4, ADR-0005 D3).
///
/// Supports:
/// - `orcsync://pair?v=2&...` (compact PEM-less LAN pairing v2)
/// - `orcsync://direct?v=1&...` (Android Wi-Fi Direct "Direct Link" QR with embedded Pairing v2 token)
/// - `orcsync://pair?v=1&d=<base64url(gzip(json))>` and raw JSON offers (legacy / superapp)
class DirectLinkInviteModel {
  final int version;
  final String ssid;
  final String passphrase;
  final String endpointAddr;
  final String deviceId;
  final String displayName;
  final String certFingerprintBlake3;
  final String pairingToken;
  final String expiresAt;

  const DirectLinkInviteModel({
    this.version = 1,
    required this.ssid,
    required this.passphrase,
    required this.endpointAddr,
    required this.deviceId,
    required this.displayName,
    required this.certFingerprintBlake3,
    required this.pairingToken,
    required this.expiresAt,
  });

  /// Extracts the host IPv4/host component from [endpointAddr] (e.g. `192.168.49.1`).
  String get hostIp {
    final trimmed = endpointAddr.trim();
    final colon = trimmed.lastIndexOf(':');
    if (colon <= 0) return trimmed;
    return trimmed.substring(0, colon);
  }

  /// Extracts the TCP peer port from [endpointAddr], defaulting to `49210`.
  int get peerPort {
    final trimmed = endpointAddr.trim();
    final colon = trimmed.lastIndexOf(':');
    if (colon <= 0) return 49210;
    return int.tryParse(trimmed.substring(colon + 1)) ?? 49210;
  }

  PairingOfferV2Dto toPairingOfferV2() => PairingOfferV2Dto(
        version: 2,
        deviceId: deviceId,
        displayName: displayName,
        endpointAddr: endpointAddr,
        certFingerprintBlake3: certFingerprintBlake3,
        pairingToken: pairingToken,
        expiresAt: expiresAt,
      );
}

class PairingInviteCodec {
  static const String scheme = 'orcsync';
  static const String host = 'pair';
  static const String directHost = 'direct';

  static String encode(PairingOfferDto offer) {
    final compactMap = <String, dynamic>{
      'i': offer.deviceId,
      'n': offer.displayName,
      'c': offer.certPem,
      'f': offer.certFingerprintBlake3,
      if (offer.endpointAddr != null && offer.endpointAddr!.isNotEmpty)
        'a': offer.endpointAddr,
    };
    final rawJsonBytes = utf8.encode(jsonEncode(compactMap));
    final compressed = gzip.encode(rawJsonBytes);
    final b64 = base64Url.encode(compressed).replaceAll('=', '');
    return '$scheme://$host?v=1&d=$b64';
  }

  /// Compact PEM-less v2 invite URI (~150 chars, zero X.509 PEM) for crisp QR codes and easy copy-paste.
  static String encodeV2(PairingOfferV2Dto offer) {
    final expMs = DateTime.tryParse(offer.expiresAt)?.toUtc().millisecondsSinceEpoch ??
        DateTime.now().toUtc().add(const Duration(minutes: 5)).millisecondsSinceEpoch;
    final expSecs = (expMs ~/ 1000).toString();
    final uri = Uri(
      scheme: scheme,
      host: host,
      queryParameters: {
        'v': '2',
        'a': offer.endpointAddr,
        'i': offer.deviceId,
        'n': offer.displayName,
        'f': offer.certFingerprintBlake3,
        't': offer.pairingToken,
        'e': expSecs,
      },
    );
    return uri.toString();
  }

  /// Returns a [PairingOfferV2Dto] if [input] is a `v=2` compact URI, or `null` if it is a legacy `v=1`/JSON invite.
  static PairingOfferV2Dto? tryDecodeV2(String input) {
    final trimmed = input.trim();
    if (!trimmed.startsWith('$scheme://')) return null;
    final uri = Uri.tryParse(trimmed);
    if (uri == null || uri.host != host || uri.queryParameters['v'] != '2') {
      return null;
    }
    final endpoint = uri.queryParameters['a']?.trim() ?? '';
    final deviceId = uri.queryParameters['i']?.trim() ?? '';
    final name = uri.queryParameters['n']?.trim() ?? 'ORCSync Device';
    final fp = uri.queryParameters['f']?.trim() ?? '';
    final token = uri.queryParameters['t']?.trim() ?? '';
    final expSecs = int.tryParse(uri.queryParameters['e']?.trim() ?? '');
    if (endpoint.isEmpty || deviceId.isEmpty || fp.length < 32 || token.isEmpty) {
      throw const FormatException('Compact v2 pairing invite is incomplete');
    }
    final expiresAt = expSecs != null
        ? DateTime.fromMillisecondsSinceEpoch(expSecs * 1000, isUtc: true).toIso8601String()
        : DateTime.now().toUtc().add(const Duration(minutes: 5)).toIso8601String();
    return PairingOfferV2Dto(
      version: 2,
      deviceId: deviceId,
      displayName: name,
      endpointAddr: endpoint,
      certFingerprintBlake3: fp,
      pairingToken: token,
      expiresAt: expiresAt,
    );
  }

  /// Encodes an Android Direct Link QR payload (`orcsync://direct?v=1&...`, ADR-0005 D3).
  static String encodeDirectLink(DirectLinkInviteModel invite) {
    final ssid = invite.ssid.trim();
    final endpoint = invite.endpointAddr.trim();
    final deviceId = invite.deviceId.trim();
    final fp = invite.certFingerprintBlake3.trim();
    final token = invite.pairingToken.trim();
    if (!ssid.startsWith('DIRECT-') || ssid.length > 32) {
      throw const FormatException('Direct Link SSID must start with DIRECT-');
    }
    if (invite.passphrase.length < 8 || invite.passphrase.length > 63) {
      throw const FormatException(
        'Direct Link passphrase must be between 8 and 63 characters',
      );
    }
    if (!_isValidHostPort(endpoint) ||
        deviceId.isEmpty ||
        fp.length < 32 ||
        token.isEmpty) {
      throw const FormatException('Direct Link invite fields are incomplete');
    }
    final expMs = DateTime.tryParse(invite.expiresAt)?.toUtc().millisecondsSinceEpoch ??
        DateTime.now().toUtc().add(const Duration(minutes: 5)).millisecondsSinceEpoch;
    final expSecs = (expMs ~/ 1000).toString();
    final uri = Uri(
      scheme: scheme,
      host: directHost,
      queryParameters: {
        'v': '1',
        's': ssid,
        'p': invite.passphrase,
        'a': endpoint,
        'i': deviceId,
        'n': invite.displayName.trim().isEmpty
            ? 'ORCSync Device'
            : invite.displayName.trim(),
        'f': fp,
        't': token,
        'e': expSecs,
      },
    );
    return uri.toString();
  }

  /// Decodes an `orcsync://direct?v=1&...` URI, returning `null` if [input] is not
  /// a Direct Link URI, or throwing [FormatException] if it is a malformed/unsafe
  /// Direct Link URI.
  static DirectLinkInviteModel? tryDecodeDirectLink(String input) {
    final trimmed = input.trim();
    if (!trimmed.startsWith('$scheme://$directHost')) return null;
    final uri = Uri.tryParse(trimmed);
    if (uri == null || uri.host != directHost) {
      throw const FormatException('Malformed ORCSync Direct Link QR code');
    }
    final version = uri.queryParameters['v']?.trim() ?? '';
    if (version != '1') {
      throw FormatException('Unsupported Direct Link version: $version');
    }
    final ssid = uri.queryParameters['s']?.trim() ?? '';
    final passphrase = uri.queryParameters['p'] ?? '';
    final endpoint = uri.queryParameters['a']?.trim() ?? '';
    final deviceId = uri.queryParameters['i']?.trim() ?? '';
    final name = uri.queryParameters['n']?.trim() ?? 'ORCSync Device';
    final fp = uri.queryParameters['f']?.trim() ?? '';
    final token = uri.queryParameters['t']?.trim() ?? '';
    final expSecs = int.tryParse(uri.queryParameters['e']?.trim() ?? '');

    if (!ssid.startsWith('DIRECT-') || ssid.length > 32) {
      throw const FormatException(
        'Direct Link QR code has an invalid Wi-Fi Direct network name',
      );
    }
    if (passphrase.length < 8 || passphrase.length > 63) {
      throw const FormatException(
        'Direct Link QR code has an invalid passphrase',
      );
    }
    if (!_isValidHostPort(endpoint)) {
      throw const FormatException(
        'Direct Link QR code has an invalid host address',
      );
    }
    if (deviceId.isEmpty || fp.length < 32 || token.isEmpty) {
      throw const FormatException('Direct Link QR code is incomplete');
    }

    final expiresAt = expSecs != null
        ? DateTime.fromMillisecondsSinceEpoch(expSecs * 1000, isUtc: true)
            .toIso8601String()
        : DateTime.now().toUtc().add(const Duration(minutes: 5)).toIso8601String();

    return DirectLinkInviteModel(
      version: 1,
      ssid: ssid,
      passphrase: passphrase,
      endpointAddr: endpoint,
      deviceId: deviceId,
      displayName: name.isEmpty ? 'ORCSync Device' : name,
      certFingerprintBlake3: fp,
      pairingToken: token,
      expiresAt: expiresAt,
    );
  }

  static bool _isValidHostPort(String endpoint) {
    final colon = endpoint.lastIndexOf(':');
    if (colon <= 0 || colon == endpoint.length - 1) return false;
    final hostPart = endpoint.substring(0, colon).trim();
    final portPart = int.tryParse(endpoint.substring(colon + 1).trim());
    if (hostPart.isEmpty || portPart == null || portPart < 1 || portPart > 65535) {
      return false;
    }
    return true;
  }

  static const int _maxLegacyCompressedBytes = 16 * 1024;
  static const int _maxLegacyDecompressedBytes = 64 * 1024;

  static List<int> _decodeGzipBounded(List<int> compressed) {
    if (compressed.length > _maxLegacyCompressedBytes) {
      throw const FormatException('Invite payload exceeds maximum allowed size');
    }
    final out = <int>[];
    final sink = ByteConversionSink.withCallback((List<int> chunk) {
      if (out.length + chunk.length > _maxLegacyDecompressedBytes) {
        throw const FormatException(
          'Invite payload exceeds maximum decompressed size',
        );
      }
      out.addAll(chunk);
    });
    final decoderSink = gzip.decoder.startChunkedConversion(sink);
    // Feed in small slices so a decompression bomb aborts before allocating large buffers.
    const sliceSize = 256;
    for (var i = 0; i < compressed.length; i += sliceSize) {
      final end = (i + sliceSize < compressed.length)
          ? i + sliceSize
          : compressed.length;
      decoderSink.add(compressed.sublist(i, end));
    }
    decoderSink.close();
    return out;
  }

  static PairingOfferDto decode(String input) {
    final trimmed = input.trim();
    if (trimmed.isEmpty) {
      throw const FormatException('Invite text is empty');
    }
    if (trimmed.length > _maxLegacyDecompressedBytes) {
      throw const FormatException('Invite text exceeds maximum allowed size');
    }

    if (trimmed.startsWith('$scheme://')) {
      final uri = Uri.parse(trimmed);
      if (uri.host != host) {
        throw const FormatException('Unsupported ORCSync invite link');
      }
      final payload = uri.queryParameters['d'];
      if (payload == null || payload.isEmpty) {
        throw const FormatException('Invite link is missing payload');
      }
      if (payload.length > _maxLegacyCompressedBytes * 2) {
        throw const FormatException('Invite link payload is too large');
      }
      final padded = _padBase64(payload);
      final compressed = base64Url.decode(padded);
      final jsonBytes = _decodeGzipBounded(compressed);
      final map = jsonDecode(utf8.decode(jsonBytes)) as Map<String, dynamic>;
      final offer = PairingOfferDto(
        deviceId: map['i']?.toString() ?? map['device_id']?.toString() ?? '',
        displayName: map['n']?.toString() ?? map['display_name']?.toString() ?? 'Unknown Device',
        certPem: map['c']?.toString() ?? map['cert_pem']?.toString() ?? '',
        certFingerprintBlake3:
            map['f']?.toString() ?? map['cert_fingerprint_blake3']?.toString() ?? '',
        endpointAddr: map['a']?.toString() ?? map['endpoint_addr']?.toString(),
      );
      _validateOffer(offer);
      return offer;
    }

    // Fallback: raw PairingOffer JSON (compatible with superapp)
    final parsed = jsonDecode(trimmed);
    if (parsed is! Map<String, dynamic>) {
      throw const FormatException('Invite is not a valid ORCSync code or JSON object');
    }
    final offer = PairingOfferDto.fromJson(parsed);
    _validateOffer(offer);
    return offer;
  }

  static void _validateOffer(PairingOfferDto offer) {
    if (offer.deviceId.isEmpty ||
        offer.certPem.isEmpty ||
        offer.certFingerprintBlake3.length < 12) {
      throw const FormatException('Invite is incomplete or corrupted');
    }
  }

  static String _padBase64(String input) {
    final rem = input.length % 4;
    if (rem == 0) return input;
    return input + ('=' * (4 - rem));
  }

  /// Formats the first 12 hex chars of a BLAKE3 fingerprint into 3 readable groups, e.g. `A4F2 • 9C1B • 7E03`.
  static String formatVerificationCode(String fingerprintHex) {
    final clean = fingerprintHex.replaceAll(RegExp(r'[^0-9a-fA-F]'), '').toUpperCase();
    if (clean.length < 12) return clean.isEmpty ? '----' : clean;
    return '${clean.substring(0, 4)} • ${clean.substring(4, 8)} • ${clean.substring(8, 12)}';
  }
}
