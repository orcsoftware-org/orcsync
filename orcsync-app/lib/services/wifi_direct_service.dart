import 'dart:async';
import 'dart:io';

import 'package:flutter/services.dart';

enum WifiDirectStatus {
  idle,
  hosting,
  joining,
  connected,
  disconnected,
  error;

  static WifiDirectStatus fromWire(String? raw) {
    switch (raw) {
      case 'hosting':
        return WifiDirectStatus.hosting;
      case 'joining':
        return WifiDirectStatus.joining;
      case 'connected':
        return WifiDirectStatus.connected;
      case 'disconnected':
        return WifiDirectStatus.disconnected;
      case 'error':
        return WifiDirectStatus.error;
      default:
        return WifiDirectStatus.idle;
    }
  }
}

enum WifiDirectRole {
  none,
  host,
  joiner;

  static WifiDirectRole fromWire(String? raw) {
    switch (raw) {
      case 'host':
        return WifiDirectRole.host;
      case 'joiner':
        return WifiDirectRole.joiner;
      default:
        return WifiDirectRole.none;
    }
  }
}

class WifiDirectState {
  final WifiDirectStatus status;
  final WifiDirectRole role;
  final String? ssid;
  final String? passphrase;
  final String? hostIp;
  final String? localIp;
  final int clientCount;
  final String? error;

  const WifiDirectState({
    this.status = WifiDirectStatus.idle,
    this.role = WifiDirectRole.none,
    this.ssid,
    this.passphrase,
    this.hostIp,
    this.localIp,
    this.clientCount = 0,
    this.error,
  });

  const WifiDirectState.idle() : this();

  bool get isActive =>
      status == WifiDirectStatus.hosting ||
      status == WifiDirectStatus.joining ||
      status == WifiDirectStatus.connected;

  bool get isHost => role == WifiDirectRole.host;
  bool get isJoiner => role == WifiDirectRole.joiner;

  factory WifiDirectState.fromMap(Map<Object?, Object?>? raw) {
    if (raw == null) return const WifiDirectState.idle();
    return WifiDirectState(
      status: WifiDirectStatus.fromWire(raw['state']?.toString()),
      role: WifiDirectRole.fromWire(raw['role']?.toString()),
      ssid: raw['ssid']?.toString(),
      passphrase: raw['passphrase']?.toString(),
      hostIp: raw['host_ip']?.toString(),
      localIp: raw['local_ip']?.toString(),
      clientCount: (raw['client_count'] as num?)?.toInt() ?? 0,
      error: raw['error']?.toString(),
    );
  }

  WifiDirectState copyWith({
    WifiDirectStatus? status,
    WifiDirectRole? role,
    String? ssid,
    String? passphrase,
    String? hostIp,
    String? localIp,
    int? clientCount,
    String? error,
  }) =>
      WifiDirectState(
        status: status ?? this.status,
        role: role ?? this.role,
        ssid: ssid ?? this.ssid,
        passphrase: passphrase ?? this.passphrase,
        hostIp: hostIp ?? this.hostIp,
        localIp: localIp ?? this.localIp,
        clientCount: clientCount ?? this.clientCount,
        error: error ?? this.error,
      );
}

/// Dart bridge to Android's `WifiDirectManager` (`com.orcsync.app/wifi_direct` and
/// `com.orcsync.app/wifi_direct_events`, ADR-0005 D2).
///
/// Safe no-op on non-Android platforms (Linux/macOS/Windows).
class WifiDirectService {
  static const MethodChannel defaultChannel =
      MethodChannel('com.orcsync.app/wifi_direct');
  static const EventChannel defaultEventChannel =
      EventChannel('com.orcsync.app/wifi_direct_events');

  final MethodChannel _channel;
  final EventChannel _eventChannel;
  final bool? isSupportedOverride;

  WifiDirectService({
    MethodChannel? channel,
    EventChannel? eventChannel,
    this.isSupportedOverride,
  })  : _channel = channel ?? defaultChannel,
        _eventChannel = eventChannel ?? defaultEventChannel;

  bool get isSupported => isSupportedOverride ?? Platform.isAndroid;

  Future<bool> hasPermissions() async {
    if (!isSupported) return false;
    try {
      final res = await _channel.invokeMethod<bool>('hasPermissions');
      return res ?? false;
    } on PlatformException {
      return false;
    } on MissingPluginException {
      return false;
    }
  }

  Future<bool> requestPermissions() async {
    if (!isSupported) return false;
    try {
      final res = await _channel.invokeMethod<bool>('requestPermissions');
      return res ?? false;
    } on PlatformException {
      return false;
    } on MissingPluginException {
      return false;
    }
  }

  Future<WifiDirectState> startDirectHost({
    required String ssid,
    required String passphrase,
  }) async {
    if (!isSupported) {
      throw UnsupportedError('Direct Link is only supported on Android');
    }
    final raw = await _channel.invokeMethod<Map<Object?, Object?>>(
      'startDirectHost',
      {'ssid': ssid, 'passphrase': passphrase},
    );
    return WifiDirectState.fromMap(raw);
  }

  Future<void> stopDirectHost() async {
    if (!isSupported) return;
    try {
      await _channel.invokeMethod<void>('stopDirectHost');
    } on PlatformException {
      // Best-effort teardown
    } on MissingPluginException {
      // Safe no-op in non-Android environments
    }
  }

  Future<WifiDirectState> joinDirectGroup({
    required String ssid,
    required String passphrase,
  }) async {
    if (!isSupported) {
      throw UnsupportedError('Direct Link is only supported on Android');
    }
    final raw = await _channel.invokeMethod<Map<Object?, Object?>>(
      'joinDirectGroup',
      {'ssid': ssid, 'passphrase': passphrase},
    );
    return WifiDirectState.fromMap(raw);
  }

  Future<void> leaveDirectGroup() async {
    if (!isSupported) return;
    try {
      await _channel.invokeMethod<void>('leaveDirectGroup');
    } on PlatformException {
      // Best-effort teardown
    } on MissingPluginException {
      // Safe no-op
    }
  }

  Future<void> stopAll() async {
    if (!isSupported) return;
    try {
      await _channel.invokeMethod<void>('stopAll');
    } on PlatformException {
      // Best-effort teardown
    } on MissingPluginException {
      // Safe no-op
    }
  }

  Future<WifiDirectState> getState() async {
    if (!isSupported) return const WifiDirectState.idle();
    try {
      final raw = await _channel.invokeMethod<Map<Object?, Object?>>('getState');
      return WifiDirectState.fromMap(raw);
    } on PlatformException {
      return const WifiDirectState.idle();
    } on MissingPluginException {
      return const WifiDirectState.idle();
    }
  }

  Stream<WifiDirectState> events() {
    if (!isSupported) return const Stream<WifiDirectState>.empty();
    return _eventChannel.receiveBroadcastStream().map((event) {
      if (event is Map) {
        return WifiDirectState.fromMap(event);
      }
      return const WifiDirectState.idle();
    });
  }
}
