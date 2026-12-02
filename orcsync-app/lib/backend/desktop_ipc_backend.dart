import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import '../models/orcsync_models.dart';
import 'orcsync_backend.dart';

/// Single-node desktop backend communicating with a local `orcsync-daemon` over loopback IPC,
/// while binding the peer mTLS listener on LAN (`0.0.0.0:<port>`).
class DesktopIpcBackend extends OrcsyncBackend {
  @override
  final String dataDir;
  final String defaultDisplayName;
  final String daemonBinaryPath;

  String _archiveDir = '';
  String _host = '127.0.0.1';
  int _port = 0;
  String _authToken = '';
  Process? _spawnedProcess;

  DesktopIpcBackend({
    required this.dataDir,
    required this.defaultDisplayName,
    String? daemonBinaryPath,
  }) : daemonBinaryPath = daemonBinaryPath ?? resolveDefaultDaemonBinary();

  @override
  String get archiveDir => _archiveDir.isNotEmpty ? _archiveDir : '$dataDir/archive';

  @override
  String get backendLabel => 'Desktop Daemon (IPC)';

  static String resolveDefaultDaemonBinary() {
    final envOverride = Platform.environment['ORCSYNC_DAEMON_BIN'];
    if (envOverride != null && envOverride.isNotEmpty && File(envOverride).existsSync()) {
      return envOverride;
    }
    final candidates = <String>[
      '${File(Platform.resolvedExecutable).parent.path}/orcsync-daemon',
      '${Directory.current.path}/../orcsync-core/target/release/orcsync-daemon',
      '${Directory.current.path}/orcsync-core/target/release/orcsync-daemon',
      '${Directory.current.path}/../orcsync-core/target/debug/orcsync-daemon',
      '${Directory.current.path}/orcsync-core/target/debug/orcsync-daemon',
    ];
    // Walk up from the executable directory so launching a built desktop bundle
    // directly from `orcsync-app/build/...` still locates `orcsync-core/target/`.
    var dir = File(Platform.resolvedExecutable).parent;
    for (var i = 0; i < 8; i++) {
      candidates.add('${dir.path}/orcsync-core/target/release/orcsync-daemon');
      candidates.add('${dir.path}/orcsync-core/target/debug/orcsync-daemon');
      final parent = dir.parent;
      if (parent.path == dir.path) break;
      dir = parent;
    }
    for (final c in candidates) {
      final f = File(c);
      if (f.existsSync()) return f.absolute.path;
    }
    return candidates.first;
  }

  static String resolveDefaultDataDir() {
    final envDir = Platform.environment['ORCSYNC_DATA_DIR'];
    if (envDir != null && envDir.trim().isNotEmpty) return envDir.trim();
    final home = Platform.environment['HOME'] ?? Directory.systemTemp.path;
    return '$home/.local/share/orcsync';
  }

  static String resolveDefaultDisplayName() {
    final envName = Platform.environment['ORCSYNC_DISPLAY_NAME'];
    if (envName != null && envName.trim().isNotEmpty) return envName.trim();
    final host = Platform.localHostname.trim();
    if (host.isNotEmpty) return host;
    return 'Linux Desktop';
  }

  @override
  Future<void> initialize({int? fixedPeerPort}) async {
    await Directory(dataDir).create(recursive: true);
    final infoFile = File('$dataDir/daemon_info.json');
    final tokenFile = File('$dataDir/management.token');

    if (fixedPeerPort == null && await infoFile.exists() && await tokenFile.exists()) {
      try {
        final info = jsonDecode(await infoFile.readAsString()) as Map<String, dynamic>;
        final ipcAddr = info['ipc_addr']?.toString() ?? '';
        final token = (await tokenFile.readAsString()).trim();
        final runningMtime = (info['binary_mtime_ms'] as num?)?.toInt() ?? 0;
        final binFile = File(daemonBinaryPath);
        final diskMtime = await binFile.exists()
            ? (await binFile.lastModified()).millisecondsSinceEpoch
            : 0;
        final isOutdated = diskMtime > 0 && (runningMtime == 0 || runningMtime < diskMtime);

        if (isOutdated) {
          final oldPid = (info['pid'] as num?)?.toInt();
          if (oldPid != null && oldPid > 0) {
            await _terminatePidAndWait(oldPid);
          }
        } else if (ipcAddr.isNotEmpty && token.isNotEmpty) {
          _applyConnection(ipcAddr, token, info['archive_dir']?.toString() ?? '');
          await sendCommand({'cmd': 'get_diagnostics'});
          return;
        }
      } catch (_) {
        // Stale daemon_info.json — ensure any lingering PID from daemon_info is stopped before respawning.
        try {
          final info = jsonDecode(await infoFile.readAsString()) as Map<String, dynamic>;
          final oldPid = (info['pid'] as num?)?.toInt();
          if (oldPid != null && oldPid > 0) {
            await _terminatePidAndWait(oldPid);
          }
        } catch (_) {}
      }
    }

    if (await infoFile.exists()) {
      await infoFile.delete();
    }

    final peerBind = '0.0.0.0:${fixedPeerPort ?? 49210}';
    _spawnedProcess = await Process.start(
      daemonBinaryPath,
      [
        '--data-dir',
        dataDir,
        '--display-name',
        defaultDisplayName,
        '--peer-addr',
        peerBind,
      ],
      mode: ProcessStartMode.detachedWithStdio,
    );

    final deadline = DateTime.now().add(const Duration(seconds: 12));
    while (DateTime.now().isBefore(deadline)) {
      if (await infoFile.exists() && await tokenFile.exists()) {
        try {
          final rawInfo = await infoFile.readAsString();
          final rawToken = (await tokenFile.readAsString()).trim();
          if (rawInfo.isNotEmpty && rawToken.isNotEmpty) {
            final info = jsonDecode(rawInfo) as Map<String, dynamic>;
            final ipcAddr = info['ipc_addr']?.toString() ?? '';
            if (ipcAddr.isNotEmpty) {
              _applyConnection(ipcAddr, rawToken, info['archive_dir']?.toString() ?? '');
              await sendCommand({'cmd': 'get_diagnostics'});
              return;
            }
          }
        } catch (_) {
          // Wait for listener bind
        }
      }
      await Future<void>.delayed(const Duration(milliseconds: 100));
    }

    throw OrcsyncBackendException(
      code: 'internal_failure',
      disposition: 'retryable',
      message: 'Timed out waiting for orcsync-daemon to start (binary: $daemonBinaryPath)',
    );
  }

  @override
  Future<void> restartWithPeerPort(int? fixedPeerPort) async {
    final infoFile = File('$dataDir/daemon_info.json');
    if (await infoFile.exists()) {
      try {
        final info = jsonDecode(await infoFile.readAsString()) as Map<String, dynamic>;
        final pid = (info['pid'] as num?)?.toInt();
        if (pid != null && pid > 0) {
          await _terminatePidAndWait(pid);
        }
      } catch (_) {}
    }
    _spawnedProcess?.kill();
    _spawnedProcess = null;
    await initialize(fixedPeerPort: fixedPeerPort);
  }

  Future<void> _terminatePidAndWait(int pid) async {
    Process.killPid(pid, ProcessSignal.sigterm);
    final deadline = DateTime.now().add(const Duration(seconds: 2));
    while (DateTime.now().isBefore(deadline)) {
      if (Platform.isLinux && !Directory('/proc/$pid').existsSync()) {
        return;
      }
      await Future<void>.delayed(const Duration(milliseconds: 100));
    }
    Process.killPid(pid, ProcessSignal.sigkill);
    await Future<void>.delayed(const Duration(milliseconds: 150));
  }

  void _applyConnection(String ipcAddr, String token, String archiveDir) {
    final idx = ipcAddr.lastIndexOf(':');
    _host = idx > 0 ? ipcAddr.substring(0, idx) : '127.0.0.1';
    _port = idx > 0 ? int.parse(ipcAddr.substring(idx + 1)) : 0;
    _authToken = token;
    if (archiveDir.isNotEmpty) {
      _archiveDir = archiveDir;
    }
  }

  @override
  Future<Map<String, dynamic>> sendCommand(Map<String, dynamic> requestPayload) async {
    if (_port <= 0 || _authToken.isEmpty) {
      throw const OrcsyncBackendException(
        code: 'internal_failure',
        disposition: 'retryable',
        message: 'Local ORCSync service is not connected',
      );
    }

    final envelope = <String, dynamic>{
      'auth_token': _authToken,
      'request': requestPayload,
    };
    final jsonBytes = utf8.encode(jsonEncode(envelope));
    final header = ByteData(4)..setUint32(0, jsonBytes.length, Endian.big);

    final socket = await Socket.connect(
      _host,
      _port,
      timeout: const Duration(seconds: 10),
    );

    try {
      socket.add(header.buffer.asUint8List());
      socket.add(jsonBytes);
      await socket.flush();

      final responseBytes = await _readFramedMessage(socket);
      final decoded = jsonDecode(utf8.decode(responseBytes)) as Map<String, dynamic>;
      if (decoded['status'] == 'error') {
        throw OrcsyncBackendException(
          code: decoded['code']?.toString() ?? 'unknown_error',
          disposition: decoded['disposition']?.toString() ?? 'terminal',
          message: decoded['message']?.toString() ?? 'Unknown daemon error',
        );
      }
      return decoded;
    } finally {
      await socket.close();
    }
  }

  Future<Uint8List> _readFramedMessage(Socket socket) async {
    final completer = Completer<Uint8List>();
    final buffer = BytesBuilder(copy: false);
    int? expectedLength;
    late StreamSubscription<Uint8List> sub;

    sub = socket.listen(
      (chunk) {
        buffer.add(chunk);
        if (expectedLength == null && buffer.length >= 4) {
          final current = buffer.toBytes();
          final bd = ByteData.sublistView(current, 0, 4);
          expectedLength = bd.getUint32(0, Endian.big);
        }
        if (expectedLength != null && buffer.length >= 4 + expectedLength!) {
          final all = buffer.toBytes();
          final payload = Uint8List.sublistView(all, 4, 4 + expectedLength!);
          if (!completer.isCompleted) {
            completer.complete(Uint8List.fromList(payload));
          }
          sub.cancel();
        }
      },
      onError: (Object err, StackTrace st) {
        if (!completer.isCompleted) {
          completer.completeError(err, st);
        }
      },
      onDone: () {
        if (!completer.isCompleted) {
          completer.completeError(
            const SocketException('Daemon closed IPC connection before frame completed'),
          );
        }
      },
      cancelOnError: true,
    );

    return completer.future.timeout(const Duration(minutes: 5));
  }

  @override
  Future<int> cancelActiveTransfers() async {
    if (_port <= 0 || _authToken.isEmpty) return 0;
    return super.cancelActiveTransfers();
  }

  void disposeProcessIfSpawnedInTests() {
    _spawnedProcess?.kill();
    _spawnedProcess = null;
  }
}
