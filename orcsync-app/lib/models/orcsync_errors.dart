/// Semantic version of `orcsync-app` (synchronized with `pubspec.yaml`).
const String kOrcsyncAppVersion = '0.4.4';

class OrcsyncBackendException implements Exception {
  final String code;
  final String disposition;
  final String message;

  const OrcsyncBackendException({
    required this.code,
    required this.disposition,
    required this.message,
  });

  @override
  String toString() => '[$code] $message';
}

class FriendlyError {
  final String title;
  final String detail;
  final String actionLabel;
  final String rawCode;

  const FriendlyError({
    required this.title,
    required this.detail,
    required this.actionLabel,
    required this.rawCode,
  });
}

class ErrorTranslator {
  static FriendlyError translate(
    Object error, {
    String? peerName,
    String? folderName,
  }) {
    final peer = peerName ?? 'this device';
    final remotePeer = peerName ?? 'the other device';
    final folder = folderName ?? 'this folder';
    if (error is OrcsyncBackendException) {
      final isRemotePeerError =
          error.message.trim().toLowerCase().startsWith('remote peer:');
      switch (error.code) {
        case 'peer_unavailable':
          return FriendlyError(
            title: "Can't reach $peer",
            detail: 'Check that both devices are on the same Wi-Fi network.',
            actionLabel: 'Retry',
            rawCode: error.code,
          );
        case 'missing_permission':
          if (isRemotePeerError) {
            return FriendlyError(
              title: 'Destination permission denied',
              detail:
                  'ORCSync on $remotePeer could not write to its destination folder (${error.message}).',
              actionLabel: 'View Logs',
              rawCode: error.code,
            );
          }
          return FriendlyError(
            title: 'Folder access needed',
            detail: 'ORCSync no longer has permission to read $folder.',
            actionLabel: 'Re-grant Access',
            rawCode: error.code,
          );
        case 'unavailable_source':
          if (isRemotePeerError) {
            return FriendlyError(
              title: 'Destination unavailable',
              detail:
                  'The destination folder on $remotePeer is not available right now.',
              actionLabel: 'Retry',
              rawCode: error.code,
            );
          }
          return FriendlyError(
            title: 'Folder unavailable',
            detail: '$folder is not available right now.',
            actionLabel: 'Retry',
            rawCode: error.code,
          );
        case 'insufficient_space':
          return FriendlyError(
            title: 'Storage full',
            detail: 'Not enough storage space to continue syncing.',
            actionLabel: 'Check Storage',
            rawCode: error.code,
          );
        case 'contract_mismatch':
          return FriendlyError(
            title: 'Sync rule out of date',
            detail: "This sync rule no longer matches $peer's settings.",
            actionLabel: 'View Logs',
            rawCode: error.code,
          );
        case 'integrity_failure':
          return FriendlyError(
            title: 'Verification failed',
            detail: 'A file failed verification and was not saved.',
            actionLabel: 'Retry',
            rawCode: error.code,
          );
        case 'unsupported_capability':
          return FriendlyError(
            title: 'Option not supported',
            detail: "$peer doesn't support one of the options in this sync.",
            actionLabel: 'Adjust Options',
            rawCode: error.code,
          );
        case 'revoked':
          return FriendlyError(
            title: 'Sync stopped',
            detail: 'This sync rule was permanently stopped on $peer.',
            actionLabel: 'View Logs',
            rawCode: error.code,
          );
        case 'validation_error':
          return FriendlyError(
            title: 'Invalid input',
            detail: error.message,
            actionLabel: 'Review',
            rawCode: error.code,
          );
        default:
          return FriendlyError(
            title: 'Something went wrong',
            detail: error.message,
            actionLabel: 'View Logs',
            rawCode: error.code,
          );
      }
    }
    return FriendlyError(
      title: 'Action failed',
      detail: error.toString(),
      actionLabel: 'View Logs',
      rawCode: 'unknown',
    );
  }
}

enum LogLevel { info, warn, error }

class LogLineModel {
  final String uniqueKey;
  final DateTime timestamp;
  final LogLevel level;
  final String sourceTag;
  final String message;

  const LogLineModel({
    required this.uniqueKey,
    required this.timestamp,
    required this.level,
    required this.sourceTag,
    required this.message,
  });

  String get levelLabel {
    switch (level) {
      case LogLevel.info:
        return 'INFO';
      case LogLevel.warn:
        return 'WARN';
      case LogLevel.error:
        return 'ERROR';
    }
  }

  String formatPlainText() {
    final ts = timestamp.toUtc().toIso8601String();
    return '$ts [$levelLabel] [$sourceTag] $message';
  }
}

String formatBytes(int bytes) {
  if (bytes < 1024) return '$bytes B';
  if (bytes < 1024 * 1024) return '${(bytes / 1024).toStringAsFixed(1)} KB';
  if (bytes < 1024 * 1024 * 1024) {
    return '${(bytes / (1024 * 1024)).toStringAsFixed(1)} MB';
  }
  final gb = bytes / (1024 * 1024 * 1024);
  if (gb == gb.roundToDouble()) return '${gb.toInt()} GB';
  return '${gb.toStringAsFixed(2)} GB';
}
