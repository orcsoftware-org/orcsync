/// Utilities for canonicalizing folder paths / Android SAF URIs, deduplicating
/// folder options, and computing concise disambiguated display names.
library;

import 'dart:convert';
import 'dart:io' show Platform;

class FolderDestinationOption {
  final String path;
  final String canonicalKey;
  final String displayName;
  final bool isDefault;

  const FolderDestinationOption({
    required this.path,
    required this.canonicalKey,
    required this.displayName,
    this.isDefault = false,
  });
}

/// Produces a canonical comparison key for a local folder path, `file://` URI,
/// or Android SAF `content://` URI so trailing slashes, redundant separators,
/// dot segments, percent-encoding case, and `/tree/X/document/X` forms pointing
/// to the exact same location resolve identically.
String normalizeLocationKey(String raw) {
  final trimmed = raw.trim();
  if (trimmed.isEmpty) return '';

  if (trimmed.length >= 10 &&
      trimmed.substring(0, 10).toLowerCase() == 'content://') {
    final afterScheme = trimmed.substring(10);
    final slashIdx = afterScheme.indexOf('/');
    final authority =
        (slashIdx >= 0 ? afterScheme.substring(0, slashIdx) : afterScheme)
            .toLowerCase();
    final rawPath = slashIdx >= 0 ? afterScheme.substring(slashIdx) : '';

    final rawSegs = <String>[];
    for (final seg in rawPath.split('/')) {
      if (seg.isEmpty) continue;
      final decoded = _percentDecodeLossy(seg).replaceAll('\\', '/');
      final cleaned = decoded
          .split('/')
          .where((p) => p.isNotEmpty && p != '.')
          .join('/');
      if (cleaned.isNotEmpty) {
        rawSegs.add(cleaned);
      }
    }

    // Collapse `/tree/<id>/document/<id>` when both IDs refer to the same folder.
    final collapsed = (rawSegs.length == 4 &&
            rawSegs[0] == 'tree' &&
            rawSegs[2] == 'document' &&
            rawSegs[1] == rawSegs[3])
        ? <String>[rawSegs[0], rawSegs[1]]
        : rawSegs;

    final normPath = collapsed.isEmpty ? '' : '/${collapsed.join('/')}';
    return 'content://$authority$normPath';
  }

  var pathText = trimmed;
  if (pathText.length >= 7 &&
      pathText.substring(0, 7).toLowerCase() == 'file://') {
    final parsed = Uri.tryParse(pathText);
    if (parsed != null && parsed.path.isNotEmpty) {
      pathText = _percentDecodeLossy(parsed.path);
      // Handle `file:///C:/Users/...` -> `C:/Users/...`
      if (pathText.length >= 3 &&
          pathText[0] == '/' &&
          _isAsciiLetter(pathText.codeUnitAt(1)) &&
          pathText[2] == ':') {
        pathText = pathText.substring(1);
      }
    }
  }

  final unified = pathText.replaceAll('\\', '/');
  final isAbsUnix = unified.startsWith('/');
  final parts = <String>[];
  String? drivePrefix;

  final split = unified.split('/');
  for (var idx = 0; idx < split.length; idx++) {
    final seg = split[idx];
    if (idx == 0 &&
        seg.length == 2 &&
        seg.codeUnitAt(1) == 0x3A /* ':' */ &&
        _isAsciiLetter(seg.codeUnitAt(0))) {
      drivePrefix = seg.toUpperCase();
      continue;
    }
    if (seg.isEmpty || seg == '.') continue;
    if (seg == '..') {
      if (parts.isNotEmpty && parts.last != '..') {
        parts.removeLast();
        continue;
      }
      if (!isAbsUnix && drivePrefix == null) {
        parts.add('..');
      }
      continue;
    }
    parts.add(seg);
  }

  if (drivePrefix != null) {
    return parts.isEmpty ? '$drivePrefix/' : '$drivePrefix/${parts.join('/')}';
  }
  if (isAbsUnix) {
    return parts.isEmpty ? '/' : '/${parts.join('/')}';
  }
  return parts.join('/');
}

/// Extracts logical human-readable path segments for display & ancestor
/// disambiguation from POSIX paths, Windows paths, `file://` URIs, or
/// Android SAF `content://` URIs.
List<String> extractDisplaySegments(String rawPath) {
  final norm = normalizeLocationKey(rawPath);
  if (norm.isEmpty) return const [];

  if (norm.startsWith('content://')) {
    final afterScheme = norm.substring(10);
    final slashIdx = afterScheme.indexOf('/');
    if (slashIdx < 0) return const [];
    final rest = afterScheme.substring(slashIdx + 1);
    final rawSegs = rest.split('/').where((s) => s.isNotEmpty).toList();
    if (rawSegs.isEmpty) return const [];

    // Locate the document ID (prefer `/document/<id>` if present, else `/tree/<id>`).
    String? docId;
    final docIdx = rawSegs.indexOf('document');
    if (docIdx >= 0 && docIdx + 1 < rawSegs.length) {
      docId = rawSegs.sublist(docIdx + 1).join('/');
    } else {
      final treeIdx = rawSegs.indexOf('tree');
      if (treeIdx >= 0 && treeIdx + 1 < rawSegs.length) {
        docId = rawSegs.sublist(treeIdx + 1).join('/');
      }
    }

    if (docId != null && docId.isNotEmpty) {
      final colonIdx = docId.indexOf(':');
      if (colonIdx >= 0) {
        final volume = docId.substring(0, colonIdx).trim();
        final rel = docId.substring(colonIdx + 1).replaceAll('\\', '/');
        final relParts =
            rel.split('/').where((s) => s.isNotEmpty && s != '.').toList();
        // `raw:/storage/emulated/0/...` -> drop synthetic `raw` prefix.
        if (volume.toLowerCase() == 'raw' && relParts.isNotEmpty) {
          return relParts;
        }
        if (volume.isEmpty) return relParts;
        return [volume, ...relParts];
      }
      return docId.split('/').where((s) => s.isNotEmpty && s != '.').toList();
    }
    return rawSegs;
  }

  if (norm == '/') return const ['/'];
  final parts = norm.split('/').where((s) => s.isNotEmpty).toList();
  return parts;
}

/// Returns true when [rawPath] points to Android internal app-private storage
/// (`/data/user/...` or `/data/data/...`) which external file managers cannot browse.
bool isAppPrivateAndroidPath(String rawPath) {
  final trimmed = rawPath.trim().replaceAll('\\', '/');
  return trimmed.startsWith('/data/user/') || trimmed.startsWith('/data/data/');
}

/// Returns the OS path separator to use when joining or formatting [basePath]
/// (`/` for `content://` or POSIX paths, `\` for Windows paths or when running on Windows).
String osPathSeparatorFor(String basePath, {String? separatorOverride}) {
  if (separatorOverride != null) return separatorOverride;
  final trimmed = basePath.trim();
  if (trimmed.toLowerCase().startsWith('content://')) return '/';
  if (RegExp(r'^[A-Za-z]:([\\/]|$)').hasMatch(trimmed) ||
      trimmed.startsWith(r'\\')) {
    return r'\';
  }
  if (trimmed.startsWith('/')) return '/';
  return Platform.pathSeparator;
}

/// Joins [basePath] and [childName] using the OS-appropriate separator (`\` on
/// Windows, `/` on Linux/macOS/Android), avoiding duplicate or mixed separators.
String joinLocalFolder(
  String basePath,
  String childName, {
  String? separatorOverride,
}) {
  final base = basePath.trim();
  final child = childName.trim().replaceAll(RegExp(r'^[\\/]+'), '');
  if (base.isEmpty) return child;
  if (child.isEmpty) return base;
  final sep = osPathSeparatorFor(base, separatorOverride: separatorOverride);
  final normChild = child.replaceAll(RegExp(r'[\\/]+'), sep);
  // Preserve `C:\` or `/` roots while stripping redundant trailing separators.
  final isDriveRoot = RegExp(r'^[A-Za-z]:[\\/]+$').hasMatch(base);
  final cleanBase = isDriveRoot
      ? '${base.substring(0, 2)}$sep'
      : (base == '/'
          ? '/'
          : base.replaceAll(RegExp(r'[\\/]+$'), '').replaceAll(
              sep == r'\' ? '/' : r'\',
              sep,
            ));
  if (cleanBase.endsWith(sep)) {
    return '$cleanBase$normChild';
  }
  return '$cleanBase$sep$normChild';
}

/// Normalizes local filesystem separators in [rawPath] for display on the
/// target OS (`\` for Windows paths, `/` for POSIX), leaving `content://` and
/// `file://` URIs untouched.
String formatLocalPathForOs(String rawPath, {String? separatorOverride}) {
  final trimmed = rawPath.trim();
  if (trimmed.isEmpty) return '';
  final lower = trimmed.toLowerCase();
  if (lower.startsWith('content://') || lower.startsWith('file://')) {
    return trimmed;
  }
  final sep = osPathSeparatorFor(trimmed, separatorOverride: separatorOverride);
  return trimmed.replaceAll(sep == r'\' ? '/' : r'\', sep);
}

/// Formats a local path or Android SAF `content://` URI into a concise human-readable
/// location string (e.g. `Download/ORCSync/Camera` instead of an opaque URI).
String formatReadableFolderPath(String rawPath) {
  final trimmed = rawPath.trim();
  if (trimmed.isEmpty) return '';
  if (!trimmed.toLowerCase().startsWith('content://')) {
    return formatLocalPathForOs(trimmed);
  }
  final segs = extractDisplaySegments(trimmed);
  if (segs.isEmpty) return trimmed;
  if (segs.first.toLowerCase() == 'primary') {
    final rest = segs.skip(1).toList();
    return rest.isEmpty ? 'Internal storage' : rest.join('/');
  }
  return segs.join('/');
}

/// Returns the final folder name (basename) for [rawPath], or [fallbackLabel]
/// if the path is empty.
String folderBaseName(String rawPath, {String? fallbackLabel}) {
  final segs = extractDisplaySegments(rawPath);
  if (segs.isNotEmpty) return segs.last;
  final fb = fallbackLabel?.trim() ?? '';
  return fb.isNotEmpty ? fb : rawPath.trim();
}

/// Deduplicates [items] by their canonical location key (`normalizeLocationKey`).
///
/// Items with an empty path are kept as-is (not collapsed together).
/// When two items map to the same non-empty canonical location key, [prefer]
/// decides which one wins (positive means `candidate` beats `existing`; if
/// omitted, the first item wins).
List<T> deduplicateByLocation<T>(
  Iterable<T> items,
  String Function(T) pathOf, {
  int Function(T candidate, T existing)? prefer,
}) {
  final result = <T>[];
  final indexByKey = <String, int>{};

  for (final item in items) {
    final key = normalizeLocationKey(pathOf(item));
    if (key.isEmpty) {
      result.add(item);
      continue;
    }
    final existingIdx = indexByKey[key];
    if (existingIdx == null) {
      indexByKey[key] = result.length;
      result.add(item);
    } else if (prefer != null && prefer(item, result[existingIdx]) > 0) {
      result[existingIdx] = item;
    }
  }
  return result;
}

/// Computes concise, unique display labels for a list of folder items:
/// - Unique folder name -> `Name` (e.g. `Screenshots`).
/// - Same name, distinct immediate parent -> `Parent/Name` (e.g. `Pictures/Screenshots`).
/// - Same name AND same immediate parent -> first non-matching ancestor with ellipsis:
///   `foo/.../Screenshots` and `bar/.../Screenshots`.
///
/// Returns a list of display names aligned 1:1 with [items].
List<String> disambiguateFolderLabels<T>(
  List<T> items, {
  required String Function(T) pathOf,
  String? Function(T)? baseNameOf,
}) {
  if (items.isEmpty) return const [];

  final segmentsList = <List<String>>[];
  final normalizedList = <String>[];
  final baseNames = <String>[];

  for (final item in items) {
    final rawPath = pathOf(item);
    final norm = normalizeLocationKey(rawPath);
    final segs = extractDisplaySegments(rawPath);
    final explicitBase = baseNameOf?.call(item)?.trim() ?? '';
    final base = explicitBase.isNotEmpty
        ? explicitBase
        : (segs.isNotEmpty ? segs.last : (norm.isNotEmpty ? norm : 'Folder'));

    segmentsList.add(segs);
    normalizedList.add(norm);
    baseNames.add(base);
  }

  final labels = List<String>.filled(items.length, '');

  // Group indices by lowercase base name so visually colliding names disambiguate.
  final groups = <String, List<int>>{};
  for (var i = 0; i < items.length; i++) {
    groups.putIfAbsent(baseNames[i].toLowerCase(), () => <int>[]).add(i);
  }

  for (final group in groups.values) {
    if (group.length == 1) {
      final idx = group.first;
      labels[idx] = baseNames[idx];
      continue;
    }

    String? ancestorAt(int idx, int depth) {
      final segs = segmentsList[idx];
      final pos = segs.length - 1 - depth;
      if (pos < 0 || pos >= segs.length) return null;
      return segs[pos];
    }

    String fullDisplayPath(int idx) {
      final segs = segmentsList[idx];
      if (segs.isEmpty) return normalizedList[idx];
      if (segs.length == 1 && segs.first == '/') return '/';
      final norm = normalizedList[idx];
      final prefix = norm.startsWith('/') ? '/' : '';
      return '$prefix${segs.join('/')}';
    }

    void resolvePartition(List<int> indices, int depth) {
      final buckets = <String?, List<int>>{};
      for (final idx in indices) {
        buckets.putIfAbsent(ancestorAt(idx, depth), () => <int>[]).add(idx);
      }

      for (final entry in buckets.entries) {
        final anc = entry.key;
        final bucket = entry.value;

        if (bucket.length == 1) {
          final idx = bucket.first;
          final base = baseNames[idx];
          if (anc != null) {
            labels[idx] = depth == 1 ? '$anc/$base' : '$anc/.../$base';
          } else {
            // This path is shallower (ran out of ancestors at `depth`).
            final isAbs = normalizedList[idx].startsWith('/');
            if (depth == 1) {
              labels[idx] = isAbs ? '/$base' : base;
            } else if (depth == 2) {
              final parent = ancestorAt(idx, 1);
              labels[idx] =
                  parent != null ? '$parent/$base' : (isAbs ? '/$base' : base);
            } else {
              final top = ancestorAt(idx, depth - 1);
              if (top != null) {
                labels[idx] = isAbs ? '/$top/.../$base' : '$top/.../$base';
              } else {
                labels[idx] = fullDisplayPath(idx);
              }
            }
          }
        } else if (anc != null) {
          resolvePartition(bucket, depth + 1);
        } else {
          // Multiple entries ran out of ancestors at the same depth.
          for (final idx in bucket) {
            labels[idx] = fullDisplayPath(idx);
          }
        }
      }
    }

    resolvePartition(group, 1);

    // Prevent cross-branch collisions (e.g. `/x/foo/a/Screenshots` vs
    // `/y/foo/b/Screenshots` both producing `foo/.../Screenshots`).
    final byLabel = <String, List<int>>{};
    for (final idx in group) {
      byLabel.putIfAbsent(labels[idx], () => <int>[]).add(idx);
    }
    for (final colliding in byLabel.values) {
      if (colliding.length <= 1) continue;
      final otherLabels = <String>{
        for (final idx in group)
          if (!colliding.contains(idx)) labels[idx],
      };
      final maxLen = colliding
          .map((i) => segmentsList[i].length)
          .fold<int>(0, (a, b) => a > b ? a : b);
      var resolved = false;
      for (var k = 3; k <= maxLen; k++) {
        final candidates = <int, String>{};
        final seen = <String>{...otherLabels};
        var allUnique = true;
        for (final idx in colliding) {
          final segs = segmentsList[idx];
          final base = baseNames[idx];
          String cand;
          if (segs.length <= k) {
            cand = fullDisplayPath(idx);
          } else {
            final start = segs.length - k;
            final prefixSegs = segs.sublist(start, segs.length - 1);
            cand = '${prefixSegs.join('/')}/$base';
          }
          candidates[idx] = cand;
          if (!seen.add(cand)) {
            allUnique = false;
          }
        }
        if (allUnique) {
          candidates.forEach((idx, cand) => labels[idx] = cand);
          resolved = true;
          break;
        }
      }
      if (!resolved) {
        for (final idx in colliding) {
          labels[idx] = fullDisplayPath(idx);
        }
      }
    }
  }

  return labels;
}

/// Builds deduplicated, smartly disambiguated save destination options from
/// candidate paths (such as current selection, default archive dir, cached
/// suggestions, received destinations, and preset default roots).
List<FolderDestinationOption> buildDestinationOptions({
  Iterable<String> candidatePaths = const [],
  String? defaultArchiveDir,
}) {
  final defaultKey = defaultArchiveDir != null
      ? normalizeLocationKey(defaultArchiveDir)
      : '';

  final rawNonEmpty = <String>[];
  for (final p in candidatePaths) {
    final trimmed = p.trim();
    if (trimmed.isNotEmpty && trimmed != 'default_archive') {
      rawNonEmpty.add(trimmed);
    }
  }
  if (defaultArchiveDir != null &&
      defaultArchiveDir.trim().isNotEmpty &&
      defaultArchiveDir.trim() != 'default_archive') {
    rawNonEmpty.add(defaultArchiveDir.trim());
  }

  final deduped = deduplicateByLocation<String>(rawNonEmpty, (p) => p);
  final labels = disambiguateFolderLabels<String>(
    deduped,
    pathOf: (p) => p,
  );

  final out = <FolderDestinationOption>[];
  for (var i = 0; i < deduped.length; i++) {
    final path = deduped[i];
    final key = normalizeLocationKey(path);
    out.add(
      FolderDestinationOption(
        path: path,
        canonicalKey: key,
        displayName: labels[i],
        isDefault: defaultKey.isNotEmpty && key == defaultKey,
      ),
    );
  }
  return out;
}

bool _isAsciiLetter(int codeUnit) =>
    (codeUnit >= 0x41 && codeUnit <= 0x5A) ||
    (codeUnit >= 0x61 && codeUnit <= 0x7A);

String _percentDecodeLossy(String input) {
  final bytes = <int>[];
  final units = utf8.encode(input);
  var i = 0;
  while (i < units.length) {
    if (units[i] == 0x25 /* '%' */ && i + 2 < units.length) {
      final hi = _hexVal(units[i + 1]);
      final lo = _hexVal(units[i + 2]);
      if (hi != null && lo != null) {
        bytes.add((hi << 4) | lo);
        i += 3;
        continue;
      }
    }
    bytes.add(units[i]);
    i++;
  }
  return utf8.decode(bytes, allowMalformed: true);
}

int? _hexVal(int c) {
  if (c >= 0x30 && c <= 0x39) return c - 0x30;
  if (c >= 0x61 && c <= 0x66) return c - 0x61 + 10;
  if (c >= 0x41 && c <= 0x46) return c - 0x41 + 10;
  return null;
}
