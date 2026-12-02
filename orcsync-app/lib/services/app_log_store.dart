import '../models/orcsync_models.dart';

/// Unified chronological log store merging core runtime logs, audit events, and app actions (spec/app.md §4.4).
class AppLogStore {
  static const int maxLines = 5000;

  final List<LogLineModel> _lines = [];
  final Set<String> _seenKeys = {};
  int _appSeq = 0;

  List<LogLineModel> get allLines => List.unmodifiable(_lines);

  void addAppLog(LogLevel level, String tag, String message) {
    _appSeq++;
    _insert(
      LogLineModel(
        uniqueKey: 'app:$_appSeq',
        timestamp: DateTime.now().toUtc(),
        level: level,
        sourceTag: tag,
        message: message,
      ),
    );
  }

  void ingestCoreRuntimeLogs(List<Map<String, dynamic>> rawItems) {
    for (final item in rawItems) {
      final seq = item['seq_no']?.toString() ?? '';
      if (seq.isEmpty) continue;
      final levelStr = (item['level']?.toString() ?? 'INFO').toUpperCase();
      final level = switch (levelStr) {
        'ERROR' => LogLevel.error,
        'WARN' || 'WARNING' => LogLevel.warn,
        _ => LogLevel.info,
      };
      final ts = DateTime.tryParse(item['timestamp']?.toString() ?? '') ?? DateTime.now().toUtc();
      _insert(
        LogLineModel(
          uniqueKey: 'core:$seq',
          timestamp: ts,
          level: level,
          sourceTag: item['target']?.toString() ?? 'core',
          message: item['message']?.toString() ?? '',
        ),
      );
    }
  }

  void ingestAuditEvents(List<Map<String, dynamic>> rawItems) {
    for (final ev in rawItems) {
      final seq = ev['seq_no']?.toString() ?? '';
      if (seq.isEmpty) continue;
      final ts = DateTime.tryParse(ev['occurred_at']?.toString() ?? '') ?? DateTime.now().toUtc();
      final category = ev['category']?.toString() ?? 'audit';
      final action = ev['action']?.toString() ?? '';
      final details = ev['details_json']?.toString() ?? '';
      final msg = details.isEmpty || details == '{}'
          ? action
          : '$action $details';
      _insert(
        LogLineModel(
          uniqueKey: 'audit:$seq',
          timestamp: ts,
          level: LogLevel.info,
          sourceTag: 'audit/$category',
          message: msg,
        ),
      );
    }
  }

  void clearView() {
    _lines.clear();
    // Keep _seenKeys intact so previously fetched audit/core items don't immediately flood back
    // unless a full reload is requested; clear app keys if needed.
  }

  List<LogLineModel> filtered({
    required String levelFilter, // 'all', 'info', 'warn_error'
    required String query,
  }) {
    final q = query.trim().toLowerCase();
    return _lines.where((line) {
      if (levelFilter == 'info' && line.level != LogLevel.info) return false;
      if (levelFilter == 'warn_error' &&
          line.level != LogLevel.warn &&
          line.level != LogLevel.error) {
        return false;
      }
      if (q.isNotEmpty) {
        final hay = '${line.sourceTag} ${line.message} ${line.levelLabel}'.toLowerCase();
        if (!hay.contains(q)) return false;
      }
      return true;
    }).toList(growable: false);
  }

  String buildExportDocument({
    NodeDiagnostics? diagnostics,
    String appVersion = kOrcsyncAppVersion,
    String levelFilter = 'all',
    String query = '',
  }) {
    final now = DateTime.now().toUtc().toIso8601String();
    final lines = filtered(levelFilter: levelFilter, query: query);
    final buf = StringBuffer()
      ..writeln('# ORCSync Diagnostic Log Export')
      ..writeln('# Exported At: $now')
      ..writeln('# App Version: $appVersion')
      ..writeln('# Core Version: ${diagnostics?.coreVersion ?? kOrcsyncAppVersion}')
      ..writeln('# Platform: ${diagnostics?.platform ?? "unknown"}')
      ..writeln('# Device Name: ${diagnostics?.displayName ?? "unknown"}')
      ..writeln('# Device ID: ${diagnostics?.deviceId ?? "unknown"}')
      ..writeln('# LAN Peer Address: ${diagnostics?.peerListenAddr ?? "offline"}')
      ..writeln('# Trusted Peers: ${diagnostics?.trustedPeersCount ?? 0}')
      ..writeln('# Active Contracts: ${diagnostics?.activeContractsCount ?? 0}')
      ..writeln('# Total Lines: ${lines.length}')
      ..writeln('# ------------------------------------------------------------');
    for (final l in lines) {
      buf.writeln(l.formatPlainText());
    }
    return buf.toString();
  }

  String suggestedExportFilename(NodeDiagnostics? diagnostics) {
    final rawName = (diagnostics?.displayName ?? 'device')
        .toLowerCase()
        .replaceAll(RegExp(r'[^a-z0-9]+'), '-')
        .replaceAll(RegExp(r'^-+|-+$'), '');
    final safeName = rawName.isEmpty ? 'device' : rawName;
    final now = DateTime.now().toUtc();
    String two(int n) => n.toString().padLeft(2, '0');
    final stamp =
        '${now.year}${two(now.month)}${two(now.day)}-${two(now.hour)}${two(now.minute)}${two(now.second)}';
    return 'orcsync-logs-$safeName-$stamp.log';
  }

  void _insert(LogLineModel line) {
    if (!_seenKeys.add(line.uniqueKey)) return;
    _lines.add(line);
    _lines.sort((a, b) => a.timestamp.compareTo(b.timestamp));
    while (_lines.length > maxLines) {
      _lines.removeAt(0);
    }
  }
}
