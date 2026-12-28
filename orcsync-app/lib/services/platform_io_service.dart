import 'dart:io';

import 'package:file_selector/file_selector.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

import '../utils/folder_display_utils.dart';

class PickedFolderResult {
  final String pathOrUri;
  final String suggestedLabel;

  const PickedFolderResult({
    required this.pathOrUri,
    required this.suggestedLabel,
  });
}

class PickedFileResult {
  final String pathOrUri;
  final String displayName;
  final int? sizeBytes;

  const PickedFileResult({
    required this.pathOrUri,
    required this.displayName,
    this.sizeBytes,
  });
}

/// Thrown by [PlatformIoService.pickFolder] ONLY when the native OS folder picker
/// throws an exception (e.g. headless Linux / missing portal), NOT when the user cancels.
class FolderPickerUnavailableException implements Exception {
  final Object cause;

  const FolderPickerUnavailableException(this.cause);

  @override
  String toString() => 'FolderPickerUnavailableException($cause)';
}

/// Thrown on Android when the user picked a SAF folder that does not grant persisted write access.
class SafWritePermissionDeniedException implements Exception {
  final String message;

  const SafWritePermissionDeniedException(this.message);

  @override
  String toString() => message;
}

/// Structured outcome of attempting to open a folder in the OS file explorer (ADR-0003 D4).
enum OpenFolderOutcome {
  opened,
  appPrivateInaccessible,
  permissionDenied,
  noHandler,
}

/// Native OS integrations for picking folders, saving/sharing log exports, and saving archived files.
class PlatformIoService {
  static const MethodChannel _androidChannel = MethodChannel('com.orcsync.app/platform');
  static const EventChannel _networkEventsChannel =
      EventChannel('com.orcsync.app/network_events');
  static const EventChannel _sourceHintsChannel =
      EventChannel('com.orcsync.app/source_hints');

  final bool Function() _isAndroid;
  final Future<String?> Function({String? confirmButtonText}) _getDirectoryPath;
  @visibleForTesting
  final Future<String?> Function({
    required String suggestedFilename,
    required String content,
  })? exportBackupOverride;
  @visibleForTesting
  final Future<({String? path, String? content})?> Function()?
      pickBackupSourceOverride;
  @visibleForTesting
  final Future<List<PickedFileResult>?> Function()? pickFilesOverride;
  @visibleForTesting
  final Future<bool> Function(Uri uri)? openExternalUrlOverride;

  PlatformIoService({
    @visibleForTesting bool Function()? isAndroidOverride,
    @visibleForTesting
    Future<String?> Function({String? confirmButtonText})? getDirectoryPathOverride,
    this.exportBackupOverride,
    this.pickBackupSourceOverride,
    this.pickFilesOverride,
    this.openExternalUrlOverride,
  })  : _isAndroid = isAndroidOverride ?? (() => Platform.isAndroid),
        _getDirectoryPath = getDirectoryPathOverride ??
            (({String? confirmButtonText}) =>
                getDirectoryPath(confirmButtonText: confirmButtonText));

  Future<PickedFolderResult?> pickFolder({
    bool writable = false,
    bool preferDownloadOrSync = false,
  }) async {
    if (_isAndroid()) {
      try {
        final result = await _androidChannel.invokeMapMethod<String, dynamic>(
          'pickSafFolder',
          {
            'writable': writable,
            'prefer_download_orcsync': preferDownloadOrSync,
          },
        );
        if (result == null) return null;
        final uri = result['uri']?.toString() ?? '';
        if (uri.isEmpty) return null;
        final label = result['label']?.toString() ?? 'Selected Folder';
        return PickedFolderResult(pathOrUri: uri, suggestedLabel: label);
      } on PlatformException catch (e) {
        if (e.code == 'SAF_WRITE_PERMISSION_DENIED') {
          throw SafWritePermissionDeniedException(
            e.message ??
                'Selected folder does not allow writing files. Please choose a subfolder under Download, Documents, Pictures, or SD card.',
          );
        }
        rethrow;
      } on MissingPluginException {
        // Fallback below
      }
    }

    final String? dirPath;
    try {
      dirPath = await _getDirectoryPath(confirmButtonText: 'Select Folder');
    } catch (e) {
      throw FolderPickerUnavailableException(e);
    }
    if (dirPath == null || dirPath.trim().isEmpty) return null;
    final parts = dirPath.split(Platform.pathSeparator).where((p) => p.isNotEmpty).toList();
    final label = parts.isNotEmpty ? parts.last : 'Folder';
    return PickedFolderResult(pathOrUri: dirPath, suggestedLabel: label);
  }

  /// Picks one or more individual files for a one-time transfer.
  /// Returns `null` when the user cancels; throws [FolderPickerUnavailableException]
  /// only when the native OS file picker fails to open.
  Future<List<PickedFileResult>?> pickFiles() async {
    if (pickFilesOverride != null) {
      return pickFilesOverride!();
    }
    if (_isAndroid()) {
      try {
        final raw = await _androidChannel.invokeListMethod<dynamic>('pickSafFiles');
        if (raw == null || raw.isEmpty) return null;
        final results = <PickedFileResult>[];
        for (final item in raw) {
          if (item is Map) {
            final uri = item['uri']?.toString().trim() ?? '';
            if (uri.isEmpty) continue;
            final name = item['name']?.toString().trim() ?? 'file';
            final sizeRaw = item['size_bytes'];
            final sizeBytes = sizeRaw is int
                ? sizeRaw
                : (sizeRaw is num ? sizeRaw.toInt() : null);
            results.add(
              PickedFileResult(
                pathOrUri: uri,
                displayName: name.isEmpty ? 'file' : name,
                sizeBytes: sizeBytes,
              ),
            );
          }
        }
        return results.isEmpty ? null : results;
      } on MissingPluginException {
        // Fallback below
      }
    }

    final List<XFile> files;
    try {
      files = await openFiles(confirmButtonText: 'Select Files');
    } catch (e) {
      throw FolderPickerUnavailableException(e);
    }
    if (files.isEmpty) return null;
    final results = <PickedFileResult>[];
    for (final f in files) {
      final path = f.path.trim();
      if (path.isEmpty) continue;
      final parts = path.split(Platform.pathSeparator).where((p) => p.isNotEmpty).toList();
      final name = f.name.trim().isNotEmpty
          ? f.name.trim()
          : (parts.isNotEmpty ? parts.last : 'file');
      int? sizeBytes;
      try {
        sizeBytes = await File(path).length();
      } catch (_) {}
      results.add(
        PickedFileResult(
          pathOrUri: path,
          displayName: name,
          sizeBytes: sizeBytes,
        ),
      );
    }
    return results.isEmpty ? null : results;
  }

  /// Saves/exports plain-text log file and returns a user-friendly destination summary (or null if cancelled).
  Future<String?> exportTextFile({
    required String suggestedFilename,
    required String content,
    String? fallbackDir,
  }) async {
    if (Platform.isAndroid) {
      try {
        final saved = await _androidChannel.invokeMethod<String>('exportTextFile', {
          'filename': suggestedFilename,
          'content': content,
        });
        if (saved != null && saved.isNotEmpty) return saved;
      } on MissingPluginException {
        // Fallback to local file write below
      }
    } else {
      try {
        final location = await getSaveLocation(
          suggestedName: suggestedFilename,
          acceptedTypeGroups: const [
            XTypeGroup(label: 'Log files', extensions: ['log', 'txt']),
          ],
        );
        if (location != null && location.path.isNotEmpty) {
          final file = File(location.path);
          await file.writeAsString(content);
          return file.path;
        }
        return null;
      } catch (_) {
        // Headless/dialog fallback below
      }
    }

    final homeDir = Platform.environment['USERPROFILE'] ??
        Platform.environment['HOME'] ??
        Directory.systemTemp.path;
    final baseDir = fallbackDir ?? joinLocalFolder(homeDir, 'Downloads');
    await Directory(baseDir).create(recursive: true);
    final outFile = File(joinLocalFolder(baseDir, suggestedFilename));
    await outFile.writeAsString(content);
    return outFile.path;
  }

  /// Picks a destination path for exporting a committed archive file.
  Future<String?> pickExportFilePath({
    required String suggestedFilename,
    required String fallbackDir,
  }) async {
    if (!Platform.isAndroid) {
      try {
        final location = await getSaveLocation(suggestedName: suggestedFilename);
        if (location != null && location.path.isNotEmpty) {
          return location.path;
        }
        return null;
      } catch (_) {
        // Fallback below
      }
    }

    await Directory(fallbackDir).create(recursive: true);
    return joinLocalFolder(fallbackDir, suggestedFilename);
  }

  /// Picks a Desktop save path for a database backup file.
  /// On Android (or when [exportBackupOverride] is set), returns `(cancelled: false, path: null)`
  /// so the caller generates JSON first and then calls [saveAndroidBackupFile].
  Future<({bool cancelled, String? path})> pickDesktopBackupSavePath({
    required String suggestedFilename,
  }) async {
    if (_isAndroid() || exportBackupOverride != null) {
      return (cancelled: false, path: null);
    }
    try {
      final location = await getSaveLocation(
        suggestedName: suggestedFilename,
        acceptedTypeGroups: const [
          XTypeGroup(label: 'ORCSync Backup', extensions: ['orcsync', 'json']),
        ],
      );
      if (location != null && location.path.isNotEmpty) {
        return (cancelled: false, path: location.path);
      }
      return (cancelled: true, path: null);
    } catch (_) {
      final homeDir = Platform.environment['USERPROFILE'] ??
          Platform.environment['HOME'] ??
          Directory.systemTemp.path;
      final baseDir = joinLocalFolder(homeDir, 'Downloads');
      await Directory(baseDir).create(recursive: true);
      return (cancelled: false, path: joinLocalFolder(baseDir, suggestedFilename));
    }
  }

  /// Saves an exported database backup string via Android's `ACTION_CREATE_DOCUMENT`
  /// (or test override), returning the destination URI/path or `null` if cancelled.
  Future<String?> saveAndroidBackupFile({
    required String suggestedFilename,
    required String content,
  }) async {
    if (exportBackupOverride != null) {
      return exportBackupOverride!(
        suggestedFilename: suggestedFilename,
        content: content,
      );
    }
    if (_isAndroid()) {
      try {
        final saved = await _androidChannel.invokeMethod<String>('exportBackupFile', {
          'filename': suggestedFilename,
          'content': content,
        });
        if (saved != null && saved.isNotEmpty) return saved;
        return null;
      } on MissingPluginException {
        // Fallback below
      }
    }
    final homeDir = Platform.environment['USERPROFILE'] ??
        Platform.environment['HOME'] ??
        Directory.systemTemp.path;
    final baseDir = joinLocalFolder(homeDir, 'Downloads');
    await Directory(baseDir).create(recursive: true);
    final outFile = File(joinLocalFolder(baseDir, suggestedFilename));
    await outFile.writeAsString(content);
    return outFile.path;
  }

  /// Opens a database backup file via Android `ACTION_OPEN_DOCUMENT` or Desktop file picker.
  /// Returns `null` if the user cancelled.
  Future<({String? path, String? content})?> pickBackupSource() async {
    if (pickBackupSourceOverride != null) {
      return pickBackupSourceOverride!();
    }
    if (_isAndroid()) {
      try {
        final content = await _androidChannel.invokeMethod<String>('pickBackupFile');
        if (content == null) return null;
        return (path: null, content: content);
      } on MissingPluginException {
        return null;
      }
    }
    final file = await openFile(
      acceptedTypeGroups: const [
        XTypeGroup(label: 'ORCSync Backup', extensions: ['orcsync', 'json']),
      ],
    );
    if (file == null) return null;
    if (file.path.isNotEmpty) {
      return (path: file.path, content: null);
    }
    return (path: null, content: await file.readAsString());
  }

  /// On Android, triggers the system share sheet for an exported file.
  Future<void> shareExportedFileIfMobile(String filePath, String mimeType) async {
    if (!Platform.isAndroid) return;
    try {
      await _androidChannel.invokeMethod<void>('shareFile', {
        'path': filePath,
        'mime_type': mimeType,
      });
    } catch (_) {}
  }

  /// Launches the native Android Google Code Scanner (zero camera permission needed).
  /// Returns the scanned QR string, `null` if user cancelled, or throws on scanner error.
  Future<String?> scanQrCodeIfSupported() async {
    if (!Platform.isAndroid) return null;
    try {
      return await _androidChannel.invokeMethod<String>('scanQrCode');
    } on MissingPluginException {
      return null;
    }
  }

  /// Starts, updates, or stops the Android Foreground Service.
  /// `highPower` holds WakeLock + WifiLock ONLY during active transfers; when false, locks are released to save battery.
  Future<void> setAndroidBackgroundSyncService({
    required bool active,
    bool highPower = false,
    String statusText = 'Background sync active on Wi-Fi',
  }) async {
    if (!Platform.isAndroid) return;
    try {
      await _androidChannel.invokeMethod<void>('setBackgroundSyncService', {
        'active': active,
        'high_power': highPower,
        'status_text': statusText,
      });
    } catch (_) {}
  }

  /// Acquires or releases Android's `WifiManager.MulticastLock` ONLY for bounded discovery bursts.
  Future<void> setAndroidMulticastLock(bool enabled) async {
    if (!Platform.isAndroid) return;
    try {
      await _androidChannel.invokeMethod<void>('setMulticastLock', {'enabled': enabled});
    } catch (_) {}
  }

  /// Stream of native Android Wi-Fi connectivity events (`"wifi_connected"` / `"wifi_lost"`).
  Stream<String> androidWifiEvents() {
    if (!Platform.isAndroid) return const Stream<String>.empty();
    try {
      return _networkEventsChannel
          .receiveBroadcastStream()
          .map((e) => e?.toString() ?? '')
          .where((s) => s.isNotEmpty);
    } catch (_) {
      return const Stream<String>.empty();
    }
  }

  /// Registers or clears Android SAF `content://` source tree URIs watched by `SourceChangeObserver`.
  /// Passing an empty list unconditionally unregisters all ContentObservers (zero idle battery drain).
  Future<void> setAndroidWatchedSafUris(List<String> uris) async {
    if (!_isAndroid()) return;
    try {
      await _androidChannel.invokeMethod<void>('setWatchedSafUris', {
        'uris': uris,
      });
    } catch (_) {}
  }

  /// Stream of debounced Android `ContentObserver` source-change hints (SAF tree URI or `"media_store"`).
  Stream<String> androidSourceChangeHints() {
    if (!_isAndroid()) return const Stream<String>.empty();
    try {
      return _sourceHintsChannel
          .receiveBroadcastStream()
          .map((e) => e?.toString() ?? '')
          .where((s) => s.isNotEmpty);
    } catch (_) {
      return const Stream<String>.empty();
    }
  }

  /// Returns true if Android is exempt from battery optimizations (or on non-Android platforms).
  Future<bool> isIgnoringBatteryOptimizations() async {
    if (!Platform.isAndroid) return true;
    try {
      final res = await _androidChannel.invokeMethod<bool>('isIgnoringBatteryOptimizations');
      return res ?? true;
    } catch (_) {
      return true;
    }
  }

  /// Opens Android's native permission prompts for background sync & battery optimization exemption.
  Future<void> requestAndroidBackgroundPermissions() async {
    if (!Platform.isAndroid) return;
    try {
      await _androidChannel.invokeMethod<void>('requestBackgroundPermissions');
    } catch (_) {}
  }

  /// Opens a local folder path or Android SAF URI in the platform's external file explorer,
  /// returning a structured [OpenFolderOutcome] so Android UI can distinguish app-private paths
  /// from missing file-manager handlers (ADR-0003 D4).
  Future<OpenFolderOutcome> openDirectoryInFileExplorerDetailed(String pathOrUri) async {
    final target = pathOrUri.trim();
    if (target.isEmpty) return OpenFolderOutcome.noHandler;
    if (_isAndroid()) {
      try {
        final detailed = await _androidChannel.invokeMapMethod<String, dynamic>(
          'openFolderDetailed',
          {'path': target},
        );
        if (detailed != null) {
          if (detailed['opened'] == true) return OpenFolderOutcome.opened;
          switch (detailed['reason']?.toString()) {
            case 'app_private_inaccessible':
              return OpenFolderOutcome.appPrivateInaccessible;
            case 'permission_denied':
              return OpenFolderOutcome.permissionDenied;
            default:
              return OpenFolderOutcome.noHandler;
          }
        }
      } on MissingPluginException {
        // Fall through to legacy openFolder channel call
      } catch (_) {
        // Fall through to legacy openFolder channel call
      }
      if (target.startsWith('/data/user/') || target.startsWith('/data/data/')) {
        return OpenFolderOutcome.appPrivateInaccessible;
      }
      try {
        final opened = await _androidChannel.invokeMethod<bool>(
          'openFolder',
          {'path': target},
        );
        return opened == true ? OpenFolderOutcome.opened : OpenFolderOutcome.noHandler;
      } catch (_) {
        return OpenFolderOutcome.noHandler;
      }
    }
    final opened = await _openDesktopFolder(target);
    return opened ? OpenFolderOutcome.opened : OpenFolderOutcome.noHandler;
  }

  /// Opens a local folder path or Android SAF URI in the platform's external file explorer.
  Future<bool> openDirectoryInFileExplorer(String pathOrUri) async {
    final outcome = await openDirectoryInFileExplorerDetailed(pathOrUri);
    return outcome == OpenFolderOutcome.opened;
  }

  /// Opens an external `https://` URL in the OS default browser.
  /// Returns `false` if the URL is invalid/non-HTTPS or no browser handler is available.
  Future<bool> openExternalUrl(String rawUrl) async {
    final uri = Uri.tryParse(rawUrl.trim());
    if (uri == null || !uri.hasScheme || uri.scheme.toLowerCase() != 'https' || uri.host.isEmpty) {
      return false;
    }
    if (openExternalUrlOverride != null) {
      return openExternalUrlOverride!(uri);
    }
    if (_isAndroid()) {
      try {
        final opened = await _androidChannel.invokeMethod<bool>(
          'openExternalUrl',
          {'url': uri.toString()},
        );
        return opened == true;
      } catch (_) {
        return false;
      }
    }
    try {
      if (Platform.isLinux) {
        await Process.start('xdg-open', [uri.toString()], mode: ProcessStartMode.detached);
        return true;
      }
      if (Platform.isMacOS) {
        await Process.start('open', [uri.toString()], mode: ProcessStartMode.detached);
        return true;
      }
      if (Platform.isWindows) {
        await Process.start('explorer', [uri.toString()], mode: ProcessStartMode.detached);
        return true;
      }
    } catch (_) {
      return false;
    }
    return false;
  }

  Future<bool> _openDesktopFolder(String target) async {
    try {
      final dir = Directory(target);
      if (!await dir.exists()) {
        await dir.create(recursive: true);
      }
      if (Platform.isLinux) {
        await Process.start('xdg-open', [target], mode: ProcessStartMode.detached);
        return true;
      }
      if (Platform.isMacOS) {
        await Process.start('open', [target], mode: ProcessStartMode.detached);
        return true;
      }
      if (Platform.isWindows) {
        await Process.start('explorer', [target], mode: ProcessStartMode.detached);
        return true;
      }
    } catch (_) {
      return false;
    }
    return false;
  }
}
