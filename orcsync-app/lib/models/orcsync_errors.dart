import '../l10n/l10n.dart';

/// Semantic version of `orcsync-app` (synchronized with `pubspec.yaml`).
const String kOrcsyncAppVersion = '0.5.1';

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
    AppLocalizations? l10n,
  }) {
    final s = l10n ?? resolveAppLocalizations(null);
    final peer = peerName ?? s.commonThisDevice.toLowerCase();
    final remotePeer = peerName ?? s.commonOtherDevice;
    final folder = folderName ?? s.commonFolder.toLowerCase();
    if (error is OrcsyncBackendException) {
      final isRemotePeerError =
          error.message.trim().toLowerCase().startsWith('remote peer:');
      switch (error.code) {
        case 'peer_unavailable':
          return FriendlyError(
            title: s.errorPeerUnavailableTitle(peer),
            detail: s.errorPeerUnavailableDetail,
            actionLabel: s.commonRetry,
            rawCode: error.code,
          );
        case 'missing_permission':
          if (isRemotePeerError) {
            return FriendlyError(
              title: s.errorRemotePermissionTitle,
              detail: s.errorRemotePermissionDetail(remotePeer, error.message),
              actionLabel: s.commonViewLogs,
              rawCode: error.code,
            );
          }
          return FriendlyError(
            title: s.errorFolderAccessTitle,
            detail: s.errorFolderAccessDetail(folder),
            actionLabel: s.errorRegrantAccess,
            rawCode: error.code,
          );
        case 'unavailable_source':
          if (isRemotePeerError) {
            return FriendlyError(
              title: s.errorRemoteUnavailableTitle,
              detail: s.errorRemoteUnavailableDetail(remotePeer),
              actionLabel: s.commonRetry,
              rawCode: error.code,
            );
          }
          return FriendlyError(
            title: s.errorFolderUnavailableTitle,
            detail: s.errorFolderUnavailableDetail(folder),
            actionLabel: s.commonRetry,
            rawCode: error.code,
          );
        case 'insufficient_space':
          return FriendlyError(
            title: s.errorStorageFullTitle,
            detail: s.errorStorageFullDetail,
            actionLabel: s.errorCheckStorage,
            rawCode: error.code,
          );
        case 'contract_mismatch':
          return FriendlyError(
            title: s.errorOutOfDateTitle,
            detail: s.errorOutOfDateDetail(peer),
            actionLabel: s.commonViewLogs,
            rawCode: error.code,
          );
        case 'integrity_failure':
          return FriendlyError(
            title: s.errorIntegrityTitle,
            detail: s.errorIntegrityDetail,
            actionLabel: s.commonRetry,
            rawCode: error.code,
          );
        case 'unsupported_capability':
          return FriendlyError(
            title: s.errorUnsupportedTitle,
            detail: s.errorUnsupportedDetail(peer),
            actionLabel: s.errorAdjustOptions,
            rawCode: error.code,
          );
        case 'revoked':
          return FriendlyError(
            title: s.errorRevokedTitle,
            detail: s.errorRevokedDetail(peer),
            actionLabel: s.commonViewLogs,
            rawCode: error.code,
          );
        case 'validation_error':
          return FriendlyError(
            title: s.errorValidationTitle,
            detail: error.message,
            actionLabel: s.commonReview,
            rawCode: error.code,
          );
        default:
          return FriendlyError(
            title: s.errorGenericTitle,
            detail: error.message,
            actionLabel: s.commonViewLogs,
            rawCode: error.code,
          );
      }
    }
    return FriendlyError(
      title: s.errorActionFailedTitle,
      detail: error.toString(),
      actionLabel: s.commonViewLogs,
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
