import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter/foundation.dart' show kDebugMode;

import '../models/orcsync_models.dart';
import '../utils/folder_display_utils.dart';
import 'orcsync_backend.dart';

/// Single-node desktop backend communicating with a local `orcsync-daemon` over loopback IPC,
/// while binding the peer mTLS listener on LAN (`0.0.0.0:<port>`).
class DesktopIpcBackend extends OrcsyncBackend {
  @override
  final String dataDir;
  final String defaultDisplayName;
  final String daemonBinaryPath;
  final String? archiveDirOverride;

  String _archiveDir = '';
  String _host = '127.0.0.1';
  int _port = 0;
  String _authToken = '';
  Process? _spawnedProcess;
  final StreamController<SequencedManagementEventDto> _eventController =
      StreamController<SequencedManagementEventDto>.broadcast();
  Socket? _eventSocket;
  StreamSubscription<Uint8List>? _eventSocketSub;
  int _eventLoopGeneration = 0;
  int _lastEventSeq = -1;
  bool _disposed = false;

  DesktopIpcBackend({
    required this.dataDir,
    required this.defaultDisplayName,
    String? daemonBinaryPath,
    this.archiveDirOverride,
  }) : daemonBinaryPath = daemonBinaryPath ?? resolveDefaultDaemonBinary();

  @override
  Stream<SequencedManagementEventDto> get events => _eventController.stream;

  @override
  String get archiveDir => _archiveDir.isNotEmpty
      ? _archiveDir
      : (archiveDirOverride != null && archiveDirOverride!.trim().isNotEmpty
          ? archiveDirOverride!.trim()
          : resolveDefaultArchiveDirForPlatform(
              environment: Platform.environment,
              isWindows: Platform.isWindows,
              fallbackDataDir: dataDir,
            ));

  /// Pre-initialization default received-files folder matching
  /// `orcsync-core/src/bin/orcsync_daemon.rs` (`%USERPROFILE%\ORCSync` on Windows
  /// so received files stay outside MSIX-virtualized `%LOCALAPPDATA%`).
  static String resolveDefaultArchiveDirForPlatform({
    required Map<String, String> environment,
    required bool isWindows,
    required String fallbackDataDir,
  }) {
    String? nonEmptyEnv(String key) {
      final value = environment[key]?.trim();
      return (value != null && value.isNotEmpty) ? value : null;
    }

    if (isWindows) {
      final userProfile = nonEmptyEnv('USERPROFILE');
      if (userProfile != null) {
        final trimmed = userProfile.replaceAll(RegExp(r'[\\/]+$'), '');
        return '$trimmed\\ORCSync';
      }
      final drive = nonEmptyEnv('HOMEDRIVE');
      final homePath = nonEmptyEnv('HOMEPATH');
      if (drive != null && homePath != null) {
        final trimmed = '$drive$homePath'.replaceAll(RegExp(r'[\\/]+$'), '');
        return '$trimmed\\ORCSync';
      }
    }
    final home = nonEmptyEnv('HOME');
    if (home != null) {
      return joinLocalFolder(home, 'ORCSync');
    }
    return joinLocalFolder(fallbackDataDir, 'ORCSync');
  }

  @override
  String get backendLabel => 'Desktop Daemon (IPC)';

  static String get daemonExecutableName =>
      Platform.isWindows ? 'orcsync-daemon.exe' : 'orcsync-daemon';

  static String resolveDefaultDaemonBinary() {
    return resolveDaemonBinaryForPlatform(
      environment: Platform.environment,
      resolvedExecutablePath: Platform.resolvedExecutable,
      currentDirectoryPath: Directory.current.path,
      isWindows: Platform.isWindows,
      isMacOS: Platform.isMacOS,
      allowDevFallback: kDebugMode,
    );
  }

  static String resolveDaemonBinaryForPlatform({
    required Map<String, String> environment,
    required String resolvedExecutablePath,
    required String currentDirectoryPath,
    required bool isWindows,
    required bool isMacOS,
    bool allowDevFallback = false,
    bool Function(String path)? fileExistsSync,
  }) {
    final exists = fileExistsSync ?? ((String path) => File(path).existsSync());
    final envOverride = environment['ORCSYNC_DAEMON_BIN'];
    if (envOverride != null && envOverride.isNotEmpty && exists(envOverride)) {
      return envOverride;
    }
    final exeName = isWindows ? 'orcsync-daemon.exe' : 'orcsync-daemon';
    final sep = isWindows ? r'\' : '/';
    String parentOf(String path) {
      final normalized = path.replaceAll(RegExp(r'[\\/]+$'), '');
      final idx = isWindows
          ? normalized.lastIndexOf(RegExp(r'[\\/]'))
          : normalized.lastIndexOf('/');
      if (idx <= 0) return idx == 0 ? '/' : '';
      final parent = normalized.substring(0, idx);
      if (isWindows && parent.length == 2 && parent[1] == ':') {
        return '$parent\\';
      }
      return parent;
    }

    final exeDir = parentOf(resolvedExecutablePath);
    final exeParentDir = parentOf(exeDir);
    final candidates = <String>[
      '$exeDir$sep$exeName',
      if (isMacOS && exeParentDir.isNotEmpty) '$exeParentDir/Resources/$exeName',
    ];
    // Only search CWD / ancestor Cargo target directories in debug/dev builds (ADR-0010 D8).
    if (allowDevFallback) {
      candidates.addAll([
        '$currentDirectoryPath$sep..${sep}orcsync-core${sep}target${sep}release$sep$exeName',
        '$currentDirectoryPath${sep}orcsync-core${sep}target${sep}release$sep$exeName',
        '$currentDirectoryPath$sep..${sep}orcsync-core${sep}target${sep}debug$sep$exeName',
        '$currentDirectoryPath${sep}orcsync-core${sep}target${sep}debug$sep$exeName',
      ]);
      var dir = exeDir;
      for (var i = 0; i < 8 && dir.isNotEmpty; i++) {
        final prefix = (dir == '/' || (isWindows && dir.endsWith('\\'))) ? dir : '$dir$sep';
        candidates.add('${prefix}orcsync-core${sep}target${sep}release$sep$exeName');
        candidates.add('${prefix}orcsync-core${sep}target${sep}debug$sep$exeName');
        final parent = parentOf(dir);
        if (parent == dir || parent.isEmpty) break;
        dir = parent;
      }
    }
    for (final c in candidates) {
      if (exists(c)) {
        return fileExistsSync == null ? File(c).absolute.path : c;
      }
    }
    return candidates.first;
  }

  static String resolveDefaultDataDir() {
    return resolveDataDirForPlatform(
      environment: Platform.environment,
      isWindows: Platform.isWindows,
      isMacOS: Platform.isMacOS,
      fallbackTempPath: Directory.systemTemp.path,
    );
  }

  static String resolveDataDirForPlatform({
    required Map<String, String> environment,
    required bool isWindows,
    required bool isMacOS,
    required String fallbackTempPath,
  }) {
    String? nonEmptyEnv(String key) {
      final value = environment[key]?.trim();
      return (value != null && value.isNotEmpty) ? value : null;
    }

    final envDir = nonEmptyEnv('ORCSYNC_DATA_DIR');
    if (envDir != null) return envDir;

    if (isWindows) {
      final base = nonEmptyEnv('LOCALAPPDATA') ??
          nonEmptyEnv('APPDATA') ??
          nonEmptyEnv('USERPROFILE') ??
          fallbackTempPath;
      final trimmed = base.replaceAll(RegExp(r'[\\/]+$'), '');
      return '$trimmed\\orcsync';
    }

    if (isMacOS) {
      final home = nonEmptyEnv('HOME') ?? fallbackTempPath;
      final trimmed = home.replaceAll(RegExp(r'/+$'), '');
      return '$trimmed/Library/Application Support/orcsync';
    }

    final xdgData = nonEmptyEnv('XDG_DATA_HOME');
    if (xdgData != null) {
      final trimmed = xdgData.replaceAll(RegExp(r'/+$'), '');
      return '$trimmed/orcsync';
    }
    final home = nonEmptyEnv('HOME') ?? fallbackTempPath;
    final trimmed = home.replaceAll(RegExp(r'/+$'), '');
    return '$trimmed/.local/share/orcsync';
  }

  static String resolveDefaultDisplayName() {
    final envName = Platform.environment['ORCSYNC_DISPLAY_NAME'];
    if (envName != null && envName.trim().isNotEmpty) return envName.trim();
    final host = Platform.localHostname.trim();
    if (host.isNotEmpty) return host;
    if (Platform.isWindows) return 'Windows Desktop';
    if (Platform.isMacOS) return 'macOS Desktop';
    return 'Linux Desktop';
  }

  @override
  Future<void> initialize({int? fixedPeerPort}) async {
    await Directory(dataDir).create(recursive: true);
    final infoFile = File(joinLocalFolder(dataDir, 'daemon_info.json'));
    final tokenFile = File(joinLocalFolder(dataDir, 'management.token'));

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
          _startEventSubscription();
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
    final args = <String>[
      '--data-dir',
      dataDir,
      '--display-name',
      defaultDisplayName,
      '--peer-addr',
      peerBind,
      if (archiveDirOverride != null && archiveDirOverride!.trim().isNotEmpty) ...[
        '--archive-dir',
        archiveDirOverride!.trim(),
      ],
    ];
    _spawnedProcess = await Process.start(
      daemonBinaryPath,
      args,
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
              _startEventSubscription();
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
    await shutdownDaemon();
    await initialize(fixedPeerPort: fixedPeerPort);
  }

  /// Requests a clean daemon shutdown via IPC and waits briefly for the process
  /// to exit (falling back to PID termination if it does not exit promptly).
  Future<void> shutdownDaemon() async {
    await _stopEventSubscription();
    int? pidFromInfo;
    final infoFile = File(joinLocalFolder(dataDir, 'daemon_info.json'));
    if (await infoFile.exists()) {
      try {
        final info = jsonDecode(await infoFile.readAsString()) as Map<String, dynamic>;
        pidFromInfo = (info['pid'] as num?)?.toInt();
      } catch (_) {}
    }

    if (_port > 0 && _authToken.isNotEmpty) {
      try {
        await sendCommand({'cmd': 'shutdown_daemon'}).timeout(
          const Duration(seconds: 2),
        );
        // Wait up to 1.5s for clean daemon exit (daemon removes daemon_info.json).
        final deadline = DateTime.now().add(const Duration(milliseconds: 1500));
        while (DateTime.now().isBefore(deadline)) {
          if (!await infoFile.exists()) break;
          await Future<void>.delayed(const Duration(milliseconds: 75));
        }
      } catch (_) {}
    }

    if (pidFromInfo != null && pidFromInfo > 0 && await infoFile.exists()) {
      await _terminatePidAndWait(pidFromInfo);
    }
    _spawnedProcess?.kill();
    _spawnedProcess = null;
    _port = 0;
    _authToken = '';
  }

  /// Verifies that [pid] actually corresponds to an `orcsync-daemon` process before
  /// delivering termination signals, preventing PID-reuse kills of unrelated processes (ADR-0010 D8).
  Future<bool> _isPidOrcsyncDaemon(int pid) async {
    try {
      if (Platform.isLinux) {
        final commFile = File('/proc/$pid/comm');
        if (await commFile.exists()) {
          final comm = (await commFile.readAsString()).trim().toLowerCase();
          if (comm.contains('orcsync-daemon')) return true;
        }
        final cmdlineFile = File('/proc/$pid/cmdline');
        if (await cmdlineFile.exists()) {
          final cmdline = (await cmdlineFile.readAsString()).toLowerCase();
          if (cmdline.contains('orcsync-daemon')) return true;
        }
        return false;
      }
      if (Platform.isMacOS) {
        final res = await Process.run('ps', ['-p', '$pid', '-o', 'comm=']);
        if (res.exitCode != 0) return false;
        return res.stdout.toString().toLowerCase().contains('orcsync-daemon');
      }
      if (Platform.isWindows) {
        final res = await Process.run(
          'tasklist',
          ['/FI', 'PID eq $pid', '/FO', 'CSV', '/NH'],
        );
        if (res.exitCode != 0) return false;
        return res.stdout.toString().toLowerCase().contains('orcsync-daemon');
      }
    } catch (_) {
      return false;
    }
    return false;
  }

  Future<void> _terminatePidAndWait(int pid) async {
    if (!await _isPidOrcsyncDaemon(pid)) return;
    final sent = Process.killPid(pid, ProcessSignal.sigterm);
    if (!sent) return;
    if (Platform.isWindows) {
      // On Windows, Process.killPid calls TerminateProcess directly.
      await Future<void>.delayed(const Duration(milliseconds: 150));
      return;
    }
    final deadline = DateTime.now().add(const Duration(seconds: 2));
    while (DateTime.now().isBefore(deadline)) {
      if (Platform.isLinux && !Directory('/proc/$pid').existsSync()) {
        return;
      }
      if (Platform.isMacOS) {
        try {
          final check = await Process.run('kill', ['-0', '$pid']);
          if (check.exitCode != 0) return;
        } catch (_) {
          return;
        }
      }
      await Future<void>.delayed(const Duration(milliseconds: 100));
    }
    if (await _isPidOrcsyncDaemon(pid)) {
      Process.killPid(pid, ProcessSignal.sigkill);
      await Future<void>.delayed(const Duration(milliseconds: 150));
    }
  }

  /// Parses `ipcAddr` and rejects any non-loopback host so a tampered `daemon_info.json`
  /// cannot redirect the management token to a remote network host (ADR-0010 D8).
  static ({String host, int port}) parseAndValidateLoopbackIpcAddr(String ipcAddr) {
    final trimmed = ipcAddr.trim();
    if (trimmed.isEmpty) {
      throw const OrcsyncBackendException(
        code: 'validation_error',
        disposition: 'terminal',
        message: 'Empty daemon IPC address',
      );
    }
    late final String rawHost;
    late final String portStr;
    if (trimmed.startsWith('[')) {
      final closeIdx = trimmed.indexOf(']:');
      if (closeIdx <= 1) {
        throw OrcsyncBackendException(
          code: 'validation_error',
          disposition: 'terminal',
          message: 'Malformed IPv6 daemon IPC address: $ipcAddr',
        );
      }
      rawHost = trimmed.substring(1, closeIdx);
      portStr = trimmed.substring(closeIdx + 2);
    } else {
      final idx = trimmed.lastIndexOf(':');
      if (idx <= 0 || idx == trimmed.length - 1) {
        throw OrcsyncBackendException(
          code: 'validation_error',
          disposition: 'terminal',
          message: 'Malformed daemon IPC address: $ipcAddr',
        );
      }
      rawHost = trimmed.substring(0, idx);
      portStr = trimmed.substring(idx + 1);
    }
    final parsedAddr = InternetAddress.tryParse(rawHost);
    if (parsedAddr == null || !parsedAddr.isLoopback) {
      throw OrcsyncBackendException(
        code: 'unauthorized',
        disposition: 'terminal',
        message: 'Refusing non-loopback daemon IPC address: $ipcAddr',
      );
    }
    final parsedPort = int.tryParse(portStr);
    if (parsedPort == null || parsedPort < 1 || parsedPort > 65535) {
      throw OrcsyncBackendException(
        code: 'validation_error',
        disposition: 'terminal',
        message: 'Invalid daemon IPC port in address: $ipcAddr',
      );
    }
    return (host: parsedAddr.address, port: parsedPort);
  }

  void _applyConnection(String ipcAddr, String token, String archiveDir) {
    final endpoint = parseAndValidateLoopbackIpcAddr(ipcAddr);
    _host = endpoint.host;
    _port = endpoint.port;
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

  void _startEventSubscription() {
    if (_disposed || _port <= 0 || _authToken.isEmpty) return;
    _eventLoopGeneration++;
    final gen = _eventLoopGeneration;
    _lastEventSeq = -1;
    unawaited(_closeEventSocketOnly());
    unawaited(_runEventSubscriptionLoop(gen));
  }

  Future<void> _closeEventSocketOnly() async {
    final sub = _eventSocketSub;
    _eventSocketSub = null;
    final sock = _eventSocket;
    _eventSocket = null;
    try {
      await sub?.cancel();
    } catch (_) {}
    try {
      sock?.destroy();
    } catch (_) {}
  }

  Future<void> _stopEventSubscription() async {
    _eventLoopGeneration++;
    await _closeEventSocketOnly();
  }

  Future<void> _runEventSubscriptionLoop(int gen) async {
    var backoffMs = 500;
    var hadPriorConnection = false;

    while (!_disposed && gen == _eventLoopGeneration && _port > 0 && _authToken.isNotEmpty) {
      Socket? socket;
      try {
        socket = await Socket.connect(
          _host,
          _port,
          timeout: const Duration(seconds: 5),
        );
        if (_disposed || gen != _eventLoopGeneration) {
          socket.destroy();
          return;
        }
        _eventSocket = socket;

        final request = <String, dynamic>{
          'cmd': 'subscribe_events',
          if (_lastEventSeq >= 0) 'after_seq': _lastEventSeq,
        };
        final envelope = <String, dynamic>{
          'auth_token': _authToken,
          'request': request,
        };
        final jsonBytes = utf8.encode(jsonEncode(envelope));
        final header = ByteData(4)..setUint32(0, jsonBytes.length, Endian.big);
        socket.add(header.buffer.asUint8List());
        socket.add(jsonBytes);
        await socket.flush();

        final done = Completer<void>();
        var buffer = Uint8List(0);
        var handshakeDone = false;
        var fatalHandshakeError = false;

        _eventSocketSub = socket.listen(
          (chunk) {
            if (_disposed || gen != _eventLoopGeneration) return;
            if (buffer.isEmpty) {
              buffer = Uint8List.fromList(chunk);
            } else {
              final merged = Uint8List(buffer.length + chunk.length);
              merged.setAll(0, buffer);
              merged.setAll(buffer.length, chunk);
              buffer = merged;
            }

            var offset = 0;
            while (buffer.length - offset >= 4) {
              final bd = ByteData.sublistView(buffer, offset, offset + 4);
              final frameLen = bd.getUint32(0, Endian.big);
              if (buffer.length - offset < 4 + frameLen) {
                break;
              }
              final payloadBytes = Uint8List.sublistView(
                buffer,
                offset + 4,
                offset + 4 + frameLen,
              );
              offset += 4 + frameLen;

              try {
                final decoded = jsonDecode(utf8.decode(payloadBytes)) as Map<String, dynamic>;
                if (!handshakeDone) {
                  handshakeDone = true;
                  if (decoded['status'] != 'event_subscription_started') {
                    fatalHandshakeError = true;
                    if (!done.isCompleted) done.complete();
                    return;
                  }
                  final currentSeq = (decoded['current_seq'] as num?)?.toInt() ?? 0;
                  final daemonRestarted = hadPriorConnection && currentSeq < _lastEventSeq;
                  if (_lastEventSeq < 0 || daemonRestarted) {
                    _lastEventSeq = currentSeq;
                  }
                  backoffMs = 500;
                  if (daemonRestarted && !_eventController.isClosed) {
                    _eventController.add(
                      SequencedManagementEventDto(
                        seqNo: currentSeq,
                        eventKind: 'system',
                        summary: 'resync_required',
                        occurredAt: DateTime.now().toUtc().toIso8601String(),
                        payload: const CoreEventPayloadResyncRequiredDto(
                          reason: 'ipc_reconnected',
                        ),
                      ),
                    );
                  }
                  hadPriorConnection = true;
                } else {
                  final ev = SequencedManagementEventDto.fromJson(decoded);
                  if (ev.seqNo > _lastEventSeq) {
                    _lastEventSeq = ev.seqNo;
                  }
                  if (!_eventController.isClosed) {
                    _eventController.add(ev);
                  }
                }
              } catch (_) {
                // Ignore malformed frame and let reconnect recover if stream broke.
              }
            }
            if (offset > 0) {
              buffer = offset >= buffer.length
                  ? Uint8List(0)
                  : Uint8List.sublistView(buffer, offset);
            }
          },
          onError: (_) {
            if (!done.isCompleted) done.complete();
          },
          onDone: () {
            if (!done.isCompleted) done.complete();
          },
          cancelOnError: true,
        );

        await done.future;
        await _closeEventSocketOnly();
        if (fatalHandshakeError) {
          // Older daemon without subscribe_events or unauthorized token; stop retrying.
          return;
        }
      } catch (_) {
        try {
          socket?.destroy();
        } catch (_) {}
        await _closeEventSocketOnly();
      }

      if (_disposed || gen != _eventLoopGeneration || _port <= 0 || _authToken.isEmpty) {
        return;
      }
      await Future<void>.delayed(Duration(milliseconds: backoffMs));
      backoffMs = (backoffMs * 2).clamp(500, 5000);
    }
  }

  @override
  Future<void> dispose() async {
    _disposed = true;
    await _stopEventSubscription();
    if (!_eventController.isClosed) {
      await _eventController.close();
    }
  }

  void disposeProcessIfSpawnedInTests() {
    unawaited(_stopEventSubscription());
    _spawnedProcess?.kill();
    _spawnedProcess = null;
  }
}
