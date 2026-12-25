import '../models/orcsync_models.dart';

/// Abstract backend connecting the Flutter UI to a single-node Orcsync Core agent.
///
/// Desktop uses [DesktopIpcBackend] over loopback TCP IPC to `orcsync-daemon`;
/// Android uses [AndroidCoreBackend] embedding `liborcsync_core.so` via FFI.
abstract class OrcsyncBackend {
  String get dataDir;
  String get archiveDir;
  String get backendLabel;

  /// Live stream of typed, sequenced events pushed by `orcsync-core`.
  /// Defaults to an empty stream for lightweight test doubles that do not emit push events.
  Stream<SequencedManagementEventDto> get events => const Stream.empty();

  Future<void> initialize({int? fixedPeerPort});

  Future<Map<String, dynamic>> sendCommand(Map<String, dynamic> requestPayload);

  /// Best-effort cancellation of any active transfers in the core.
  /// Safely returns 0 if the command fails or an older daemon does not support it.
  Future<int> cancelActiveTransfers() async {
    try {
      final resp = await sendCommand({'cmd': 'cancel_active_transfers'});
      return (resp['cancelled_count'] as num?)?.toInt() ?? 0;
    } catch (_) {
      return 0;
    }
  }

  Future<void> restartWithPeerPort(int? fixedPeerPort) async {}

  Future<void> dispose() async {}
}
