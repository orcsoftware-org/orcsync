import 'dart:async';
import 'dart:collection';
import 'dart:convert';
import 'dart:ffi' as ffi;
import 'dart:isolate';

import 'package:ffi/ffi.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

import '../models/orcsync_models.dart';
import 'orcsync_backend.dart';

typedef _InitAndroidNative = ffi.Pointer<Utf8> Function(
  ffi.Pointer<Utf8> dataDir,
  ffi.Pointer<Utf8> displayName,
  ffi.Pointer<Utf8> peerBind,
  ffi.Pointer<Utf8> safAddr,
  ffi.Pointer<Utf8> safToken,
);
typedef _InitAndroidDart = ffi.Pointer<Utf8> Function(
  ffi.Pointer<Utf8> dataDir,
  ffi.Pointer<Utf8> displayName,
  ffi.Pointer<Utf8> peerBind,
  ffi.Pointer<Utf8> safAddr,
  ffi.Pointer<Utf8> safToken,
);

typedef _ExecNative = ffi.Pointer<Utf8> Function(ffi.Pointer<Utf8> envelopeJson);
typedef _ExecDart = ffi.Pointer<Utf8> Function(ffi.Pointer<Utf8> envelopeJson);

typedef _ShutdownNative = ffi.Void Function();
typedef _ShutdownDart = void Function();

typedef _FreeStrNative = ffi.Void Function(ffi.Pointer<Utf8> ptr);
typedef _FreeStrDart = void Function(ffi.Pointer<Utf8> ptr);

class _LoadedCoreFfi {
  final _InitAndroidDart initFn;
  final _ExecDart execFn;
  final _ShutdownDart shutdownFn;
  final _FreeStrDart freeStrFn;

  _LoadedCoreFfi(ffi.DynamicLibrary lib)
      : initFn = lib.lookupFunction<_InitAndroidNative, _InitAndroidDart>(
          'orcsync_core_init_android',
        ),
        execFn = lib.lookupFunction<_ExecNative, _ExecDart>(
          'orcsync_core_execute_json',
        ),
        shutdownFn = lib.lookupFunction<_ShutdownNative, _ShutdownDart>(
          'orcsync_core_shutdown',
        ),
        freeStrFn = lib.lookupFunction<_FreeStrNative, _FreeStrDart>(
          'orcsync_core_free_string',
        );
}

/// Entrypoint for a long-lived Android FFI worker isolate.
/// Loads `liborcsync_core.so` and looks up function pointers once, then serves
/// correlated `[id, op, payload]` requests until receiving `close` or `shutdown`.
void _androidFfiWorkerMain(SendPort mainReplyPort) {
  final commandPort = ReceivePort();
  mainReplyPort.send(commandPort.sendPort);

  _LoadedCoreFfi? cachedFfi;
  _LoadedCoreFfi ensureLoaded() {
    return cachedFfi ??= _LoadedCoreFfi(ffi.DynamicLibrary.open('liborcsync_core.so'));
  }

  commandPort.listen((message) {
    if (message is! List || message.length < 3) return;
    final id = message[0] as int;
    final op = message[1] as String;
    final payload = message[2];

    if (op == 'close') {
      mainReplyPort.send(<Object?>[id, true, '']);
      commandPort.close();
      return;
    }

    try {
      final core = ensureLoaded();
      switch (op) {
        case 'init':
          final args = (payload as List).cast<String>();
          final dirPtr = args[0].toNativeUtf8();
          final namePtr = args[1].toNativeUtf8();
          final bindPtr = args[2].toNativeUtf8();
          final safAddrPtr = args[3].toNativeUtf8();
          final safTokenPtr = args[4].toNativeUtf8();
          try {
            final resPtr = core.initFn(dirPtr, namePtr, bindPtr, safAddrPtr, safTokenPtr);
            final raw = resPtr.toDartString();
            core.freeStrFn(resPtr);
            mainReplyPort.send(<Object?>[id, true, raw]);
          } finally {
            malloc.free(dirPtr);
            malloc.free(namePtr);
            malloc.free(bindPtr);
            malloc.free(safAddrPtr);
            malloc.free(safTokenPtr);
          }
          break;
        case 'exec':
          final envPtr = (payload as String).toNativeUtf8();
          try {
            final resPtr = core.execFn(envPtr);
            final raw = resPtr.toDartString();
            core.freeStrFn(resPtr);
            mainReplyPort.send(<Object?>[id, true, raw]);
          } finally {
            malloc.free(envPtr);
          }
          break;
        case 'shutdown':
          core.shutdownFn();
          mainReplyPort.send(<Object?>[id, true, '']);
          commandPort.close();
          break;
        default:
          mainReplyPort.send(<Object?>[id, false, 'Unknown FFI worker op: $op']);
      }
    } catch (e) {
      mainReplyPort.send(<Object?>[id, false, e.toString()]);
      if (op == 'shutdown') {
        commandPort.close();
      }
    }
  });
}

class _QueuedFfiCall {
  final String op;
  final Object? payload;
  final Completer<String> completer;

  _QueuedFfiCall(this.op, this.payload, this.completer);
}

class _PersistentFfiWorker {
  final Isolate isolate;
  final SendPort sendPort;
  final ReceivePort responsePort;
  final ReceivePort exitPort;
  final Map<int, Completer<String>> pending = {};
  bool busy = false;
  bool closed = false;

  _PersistentFfiWorker({
    required this.isolate,
    required this.sendPort,
    required this.responsePort,
    required this.exitPort,
  });
}

/// Manages a small pool of long-lived worker isolates (typically 1 when idle, up to
/// [maxWorkers] when long transfers overlap with live progress polling or cancellation).
/// Avoids spawning ~145k isolates / `dlopen` calls while ensuring control commands like
/// `cancel_active_transfers` never queue behind an active mTLS upload.
@visibleForTesting
class PersistentFfiWorkerPool {
  final int maxWorkers;
  final void Function(SendPort) _workerEntryPoint;

  final List<_PersistentFfiWorker> _workers = [];
  final Queue<_QueuedFfiCall> _queue = Queue<_QueuedFfiCall>();
  int _nextRequestId = 1;
  int _spawningCount = 0;
  int _totalSpawnedCount = 0;
  bool _disposing = false;

  PersistentFfiWorkerPool({
    this.maxWorkers = 3,
    void Function(SendPort)? workerEntryPoint,
  }) : _workerEntryPoint = workerEntryPoint ?? _androidFfiWorkerMain;

  @visibleForTesting
  int get totalSpawnedWorkers => _totalSpawnedCount;

  @visibleForTesting
  int get activeWorkerCount => _workers.length;

  Future<String> execute(String op, Object? payload, {bool highPriority = false}) {
    if (_disposing && op != 'shutdown' && op != 'close') {
      return Future<String>.error(
        const OrcsyncBackendException(
          code: 'internal_failure',
          disposition: 'retryable',
          message: 'Embedded FFI worker pool is shutting down',
        ),
      );
    }
    final completer = Completer<String>();
    final call = _QueuedFfiCall(op, payload, completer);
    if (highPriority) {
      _queue.addFirst(call);
    } else {
      _queue.addLast(call);
    }
    _pumpQueue();
    return completer.future;
  }

  void _pumpQueue() {
    while (_queue.isNotEmpty) {
      _PersistentFfiWorker? idle;
      for (final w in _workers) {
        if (!w.busy && !w.closed) {
          idle = w;
          break;
        }
      }
      if (idle != null) {
        final next = _queue.removeFirst();
        _dispatchToWorker(idle, next);
      } else if (_workers.length + _spawningCount < maxWorkers && !_disposing) {
        _spawnWorker();
        break;
      } else {
        break;
      }
    }
  }

  Future<void> _spawnWorker() async {
    _spawningCount++;
    final responsePort = ReceivePort();
    final exitPort = ReceivePort();
    final handshake = Completer<SendPort>();
    Isolate? spawned;
    _PersistentFfiWorker? worker;

    responsePort.listen((message) {
      if (!handshake.isCompleted && message is SendPort) {
        handshake.complete(message);
        return;
      }
      final w = worker;
      if (w == null || message is! List || message.length < 3) return;
      final id = message[0] as int;
      final ok = message[1] == true;
      final data = message[2]?.toString() ?? '';
      final completer = w.pending.remove(id);
      w.busy = false;
      if (completer != null && !completer.isCompleted) {
        if (ok) {
          completer.complete(data);
        } else {
          completer.completeError(StateError(data));
        }
      }
      if (!w.closed) {
        _pumpQueue();
      }
    });

    exitPort.listen((_) {
      if (!handshake.isCompleted) {
        handshake.completeError(StateError('FFI worker isolate exited before handshake'));
      }
      final w = worker;
      if (w != null) {
        _cleanupWorker(w, reason: 'FFI worker isolate exited unexpectedly');
      }
    });

    try {
      _totalSpawnedCount++;
      spawned = await Isolate.spawn(
        _workerEntryPoint,
        responsePort.sendPort,
        onExit: exitPort.sendPort,
        debugName: 'orcsync_ffi_worker_$_totalSpawnedCount',
      );
      final workerSendPort = await handshake.future.timeout(const Duration(seconds: 10));
      worker = _PersistentFfiWorker(
        isolate: spawned,
        sendPort: workerSendPort,
        responsePort: responsePort,
        exitPort: exitPort,
      );
      if (_disposing) {
        worker.closed = true;
        worker.sendPort.send(<Object?>[_nextRequestId++, 'close', null]);
        responsePort.close();
        exitPort.close();
        return;
      }
      _workers.add(worker);
    } catch (e) {
      responsePort.close();
      exitPort.close();
      spawned?.kill(priority: Isolate.immediate);
      if (_workers.isEmpty && _spawningCount <= 1) {
        while (_queue.isNotEmpty) {
          final q = _queue.removeFirst();
          if (!q.completer.isCompleted) {
            q.completer.completeError(e);
          }
        }
      }
    } finally {
      _spawningCount--;
      _pumpQueue();
    }
  }

  void _dispatchToWorker(_PersistentFfiWorker worker, _QueuedFfiCall call) {
    final id = _nextRequestId++;
    worker.busy = true;
    worker.pending[id] = call.completer;
    try {
      worker.sendPort.send(<Object?>[id, call.op, call.payload]);
    } catch (e) {
      worker.pending.remove(id);
      worker.busy = false;
      if (!call.completer.isCompleted) {
        call.completer.completeError(e);
      }
      _cleanupWorker(worker, reason: 'Failed sending message to FFI worker: $e');
    }
  }

  void _cleanupWorker(_PersistentFfiWorker worker, {required String reason}) {
    worker.closed = true;
    _workers.remove(worker);
    for (final c in worker.pending.values) {
      if (!c.isCompleted) {
        c.completeError(
          OrcsyncBackendException(
            code: 'internal_failure',
            disposition: 'retryable',
            message: reason,
          ),
        );
      }
    }
    worker.pending.clear();
    worker.responsePort.close();
    worker.exitPort.close();
    if (!_disposing) {
      _pumpQueue();
    }
  }

  /// Shuts down the embedded core on a worker isolate (never blocking the Flutter UI thread),
  /// then gracefully terminates all workers in the pool.
  Future<void> shutdownAndClose({bool invokeCoreShutdown = true}) async {
    _disposing = true;
    while (_queue.isNotEmpty) {
      final q = _queue.removeFirst();
      if (!q.completer.isCompleted) {
        q.completer.completeError(
          const OrcsyncBackendException(
            code: 'internal_failure',
            disposition: 'retryable',
            message: 'Embedded core shutting down',
          ),
        );
      }
    }

    final snapshot = List<_PersistentFfiWorker>.of(_workers);
    var shutdownSent = false;

    if (invokeCoreShutdown) {
      // Prefer an idle worker so shutdown runs off the UI thread immediately even if
      // another worker is mid-transfer.
      _PersistentFfiWorker? shutdownWorker;
      for (final w in snapshot) {
        if (!w.busy && !w.closed) {
          shutdownWorker = w;
          break;
        }
      }
      if (shutdownWorker != null) {
        shutdownSent = true;
        final c = Completer<String>();
        _dispatchToWorker(shutdownWorker, _QueuedFfiCall('shutdown', null, c));
        shutdownWorker.closed = true;
        try {
          await c.future.timeout(const Duration(seconds: 5));
        } catch (_) {}
      } else {
        // All existing workers are busy or none were spawned yet; run shutdown in a
        // dedicated short-lived isolate so we never block the Flutter UI thread.
        final tempPort = ReceivePort();
        final handshake = Completer<SendPort>();
        final done = Completer<void>();
        final sub = tempPort.listen((m) {
          if (!handshake.isCompleted && m is SendPort) {
            handshake.complete(m);
          } else if (!done.isCompleted && m is List && m.isNotEmpty && m[0] == 1) {
            done.complete();
          }
        });
        Isolate? tempIso;
        try {
          tempIso = await Isolate.spawn(_workerEntryPoint, tempPort.sendPort);
          final sendPort = await handshake.future.timeout(const Duration(seconds: 5));
          sendPort.send(<Object?>[1, 'shutdown', null]);
          await done.future.timeout(const Duration(seconds: 5));
          shutdownSent = true;
        } catch (_) {
        } finally {
          await sub.cancel();
          tempPort.close();
          tempIso?.kill(priority: Isolate.immediate);
        }
      }
    }

    // Close all remaining workers gracefully.
    for (final w in snapshot) {
      if (!w.closed) {
        w.closed = true;
        if (!w.busy) {
          final c = Completer<String>();
          _dispatchToWorker(w, _QueuedFfiCall('close', null, c));
          try {
            await c.future.timeout(const Duration(seconds: 2));
          } catch (_) {}
        }
      }
      w.isolate.kill(priority: Isolate.immediate);
      _cleanupWorker(w, reason: 'Embedded core disposed');
    }

    if (!shutdownSent) {
      _workers.clear();
    }
    _disposing = false;
  }
}

/// Android embedded backend loading `liborcsync_core.so` via FFI (spec/app.md §7.3).
///
/// Uses the Kotlin `com.orcsync.app/platform` MethodChannel to resolve app-private storage,
/// device display name, and the loopback Android SAF bridge, then executes all FFI calls
/// on a persistent worker isolate pool so folder scans and mTLS transfers remain smooth
/// without per-command isolate creation overhead.
class AndroidCoreBackend extends OrcsyncBackend {
  static const MethodChannel _channel = MethodChannel('com.orcsync.app/platform');

  final PersistentFfiWorkerPool _workerPool;
  String _dataDir = '';
  String _archiveDir = '';
  String _authToken = '';
  bool _initializedCore = false;

  AndroidCoreBackend({
    @visibleForTesting PersistentFfiWorkerPool? workerPool,
  }) : _workerPool = workerPool ?? PersistentFfiWorkerPool();

  @override
  String get dataDir => _dataDir;

  @override
  String get archiveDir => _archiveDir;

  @override
  String get backendLabel => 'Android Embedded Core (FFI + SAF)';

  @override
  Future<void> initialize({int? fixedPeerPort}) async {
    final envInfo = await _channel.invokeMapMethod<String, dynamic>('getAppEnvironment') ?? {};
    _dataDir = envInfo['data_dir']?.toString() ?? '/data/user/0/com.orcsync.orcsync_app/files/orcsync';
    final deviceName = envInfo['device_name']?.toString() ?? 'Android Device';
    final safAddr = envInfo['saf_bridge_addr']?.toString() ?? '';
    final safToken = envInfo['saf_bridge_token']?.toString() ?? '';
    final peerBind = '0.0.0.0:${fixedPeerPort ?? 49210}';

    final String raw;
    try {
      raw = await _workerPool.execute(
        'init',
        <String>[_dataDir, deviceName, peerBind, safAddr, safToken],
      );
    } catch (e) {
      throw OrcsyncBackendException(
        code: 'internal_failure',
        disposition: 'terminal',
        message: 'Could not load liborcsync_core.so on Android: $e',
      );
    }

    final decoded = jsonDecode(raw) as Map<String, dynamic>;
    if (decoded['ok'] != true) {
      throw OrcsyncBackendException(
        code: 'internal_failure',
        disposition: 'terminal',
        message: decoded['error']?.toString() ?? 'Failed to initialize embedded core',
      );
    }
    _authToken = decoded['auth_token']?.toString() ?? '';
    _archiveDir = decoded['archive_dir']?.toString() ?? '$_dataDir/archive';
    _initializedCore = true;
  }

  @override
  Future<void> restartWithPeerPort(int? fixedPeerPort) async {
    await dispose();
    await initialize(fixedPeerPort: fixedPeerPort);
  }

  @override
  Future<Map<String, dynamic>> sendCommand(Map<String, dynamic> requestPayload) async {
    if (_authToken.isEmpty) {
      throw const OrcsyncBackendException(
        code: 'internal_failure',
        disposition: 'retryable',
        message: 'Embedded ORCSync core is not initialized',
      );
    }
    final envelopeJson = jsonEncode({
      'auth_token': _authToken,
      'request': requestPayload,
    });
    final isPriority = requestPayload['cmd'] == 'cancel_active_transfers';
    final raw = await _workerPool.execute('exec', envelopeJson, highPriority: isPriority);
    final decoded = jsonDecode(raw) as Map<String, dynamic>;
    if (decoded['status'] == 'error') {
      throw OrcsyncBackendException(
        code: decoded['code']?.toString() ?? 'unknown_error',
        disposition: decoded['disposition']?.toString() ?? 'terminal',
        message: decoded['message']?.toString() ?? 'Core command failed',
      );
    }
    return decoded;
  }

  @override
  Future<int> cancelActiveTransfers() async {
    if (_authToken.isEmpty) return 0;
    return super.cancelActiveTransfers();
  }

  @override
  Future<void> dispose() async {
    final shouldShutdown = _initializedCore;
    _initializedCore = false;
    _authToken = '';
    try {
      await _workerPool.shutdownAndClose(invokeCoreShutdown: shouldShutdown);
    } catch (_) {}
  }
}
