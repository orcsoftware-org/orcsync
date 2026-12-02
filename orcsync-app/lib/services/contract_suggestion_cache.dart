import 'dart:convert';
import 'dart:io';

import '../models/orcsync_models.dart';
import '../utils/folder_display_utils.dart';

class SuggestionEntry<T> {
  final String key;
  final T value;
  final String label;
  final String? sourceLabel;
  final int useCount;
  final DateTime lastUsedAt;
  final bool isBuiltIn;

  const SuggestionEntry({
    required this.key,
    required this.value,
    required this.label,
    this.sourceLabel,
    required this.useCount,
    required this.lastUsedAt,
    this.isBuiltIn = false,
  });

  SuggestionEntry<T> bump({String? sourceLabel, DateTime? usedAt}) {
    return SuggestionEntry<T>(
      key: key,
      value: value,
      label: label,
      sourceLabel: sourceLabel ?? this.sourceLabel,
      useCount: useCount + 1,
      lastUsedAt: usedAt ?? DateTime.now().toUtc(),
      isBuiltIn: false,
    );
  }
}

class ContractPreset {
  final String id;
  final String title;
  final String role; // 'source' or 'target'
  final DateTime lastUsedAt;
  // Source fields
  final List<String> includeExtensions;
  final String selectionStartMode;
  final String renamePolicy;
  final int? maxFileBytes;
  // Target fields
  final String? archiveRoot;
  final String? routingTemplate;
  final String? calendarTimezone;
  final String? fallbackTemplate;
  final Map<String, String> categoryOverrides;
  final int? maxAcceptedFileBytes;

  const ContractPreset({
    required this.id,
    required this.title,
    required this.role,
    required this.lastUsedAt,
    this.includeExtensions = const [],
    this.selectionStartMode = 'include_existing',
    this.renamePolicy = 'create_new_entry',
    this.maxFileBytes,
    this.archiveRoot,
    this.routingTemplate,
    this.calendarTimezone,
    this.fallbackTemplate,
    this.categoryOverrides = const {},
    this.maxAcceptedFileBytes,
  });

  Map<String, dynamic> toJson() => {
        'id': id,
        'title': title,
        'role': role,
        'last_used_at': lastUsedAt.toUtc().toIso8601String(),
        'include_extensions': includeExtensions,
        'selection_start_mode': selectionStartMode,
        'rename_policy': renamePolicy,
        'max_file_bytes': maxFileBytes,
        'archive_root': archiveRoot,
        'routing_template': routingTemplate,
        'calendar_timezone': calendarTimezone,
        'fallback_template': fallbackTemplate,
        'category_overrides': categoryOverrides,
        'max_accepted_file_bytes': maxAcceptedFileBytes,
      };

  factory ContractPreset.fromJson(Map<String, dynamic> json) {
    final overridesRaw = json['category_overrides'];
    final overrides = <String, String>{};
    if (overridesRaw is Map) {
      overridesRaw.forEach((k, v) => overrides[k.toString()] = v.toString());
    }
    return ContractPreset(
      id: json['id']?.toString() ?? '',
      title: json['title']?.toString() ?? 'Saved Sync',
      role: json['role']?.toString() ?? 'source',
      lastUsedAt: DateTime.tryParse(json['last_used_at']?.toString() ?? '') ??
          DateTime.fromMillisecondsSinceEpoch(0, isUtc: true),
      includeExtensions: (json['include_extensions'] as List?)
              ?.map((e) => e.toString().toLowerCase())
              .where((e) => e.isNotEmpty)
              .toList() ??
          const [],
      selectionStartMode: json['selection_start_mode']?.toString() ?? 'include_existing',
      renamePolicy: json['rename_policy']?.toString() ?? 'create_new_entry',
      maxFileBytes: (json['max_file_bytes'] as num?)?.toInt(),
      archiveRoot: json['archive_root']?.toString(),
      routingTemplate: json['routing_template']?.toString(),
      calendarTimezone: json['calendar_timezone']?.toString(),
      fallbackTemplate: json['fallback_template']?.toString(),
      categoryOverrides: overrides,
      maxAcceptedFileBytes: (json['max_accepted_file_bytes'] as num?)?.toInt(),
    );
  }
}

/// Device-local contract suggestion cache (spec/app.md §6).
///
/// Hydrates automatically from existing contracts and persists recent choices locally
/// so users get one-tap suggestions and full-preset shortcuts without clutter.
class ContractSuggestionCache {
  static const int maxInlineChips = 5;

  final File? storageFile;

  final Map<String, SuggestionEntry<List<String>>> _extensionSets = {};
  final Map<String, SuggestionEntry<int>> _sourceMaxBytes = {};
  final Map<String, SuggestionEntry<String>> _archiveRoots = {};
  final Map<String, SuggestionEntry<String>> _routingTemplates = {};
  final Map<String, SuggestionEntry<String>> _timezones = {};
  final Map<String, SuggestionEntry<String>> _fallbackTemplates = {};
  final Map<String, SuggestionEntry<int>> _targetMaxBytes = {};
  final Map<String, ContractPreset> _presets = {};

  String lastStartMode = 'include_existing';
  String lastRenamePolicy = 'create_new_entry';

  ContractSuggestionCache({this.storageFile});

  static final List<SuggestionEntry<List<String>>> builtInExtensionSets = [
    SuggestionEntry(
      key: '',
      value: const [],
      label: 'All files',
      useCount: 0,
      lastUsedAt: DateTime.fromMillisecondsSinceEpoch(0, isUtc: true),
      isBuiltIn: true,
    ),
    SuggestionEntry(
      key: 'heic,jpeg,jpg,mov,mp4,png,webp',
      value: const ['jpg', 'jpeg', 'png', 'heic', 'webp', 'mp4', 'mov'],
      label: 'Photos & Videos',
      useCount: 0,
      lastUsedAt: DateTime.fromMillisecondsSinceEpoch(0, isUtc: true),
      isBuiltIn: true,
    ),
    SuggestionEntry(
      key: 'doc,docx,md,pdf,txt',
      value: const ['pdf', 'doc', 'docx', 'txt', 'md'],
      label: 'Documents',
      useCount: 0,
      lastUsedAt: DateTime.fromMillisecondsSinceEpoch(0, isUtc: true),
      isBuiltIn: true,
    ),
  ];

  static final List<SuggestionEntry<String>> builtInTemplates = [
    SuggestionEntry(
      key: '{category}/{yyyy}-{mm}/{filename}',
      value: '{category}/{yyyy}-{mm}/{filename}',
      label: 'Category / Year-Month',
      useCount: 0,
      lastUsedAt: DateTime.fromMillisecondsSinceEpoch(0, isUtc: true),
      isBuiltIn: true,
    ),
    SuggestionEntry(
      key: '{yyyy}/{yyyy}-{mm}/{filename}',
      value: '{yyyy}/{yyyy}-{mm}/{filename}',
      label: 'Year / Year-Month',
      useCount: 0,
      lastUsedAt: DateTime.fromMillisecondsSinceEpoch(0, isUtc: true),
      isBuiltIn: true,
    ),
    SuggestionEntry(
      key: '{rel_dir}/{filename}',
      value: '{rel_dir}/{filename}',
      label: 'Keep Original Folders',
      useCount: 0,
      lastUsedAt: DateTime.fromMillisecondsSinceEpoch(0, isUtc: true),
      isBuiltIn: true,
    ),
    SuggestionEntry(
      key: '{yyyy}-{mm}-{dd}_{filename}',
      value: '{yyyy}-{mm}-{dd}_{filename}',
      label: 'Date Prefix',
      useCount: 0,
      lastUsedAt: DateTime.fromMillisecondsSinceEpoch(0, isUtc: true),
      isBuiltIn: true,
    ),
  ];

  static final List<SuggestionEntry<String>> builtInFallbacks = [
    SuggestionEntry(
      key: '{category}/UNSORTED/{filename}',
      value: '{category}/UNSORTED/{filename}',
      label: '{category}/UNSORTED',
      useCount: 0,
      lastUsedAt: DateTime.fromMillisecondsSinceEpoch(0, isUtc: true),
      isBuiltIn: true,
    ),
    SuggestionEntry(
      key: 'UNSORTED/{rel_dir}/{filename}',
      value: 'UNSORTED/{rel_dir}/{filename}',
      label: 'UNSORTED / Original Folders',
      useCount: 0,
      lastUsedAt: DateTime.fromMillisecondsSinceEpoch(0, isUtc: true),
      isBuiltIn: true,
    ),
  ];

  static final List<SuggestionEntry<String>> builtInTimezones = [
    SuggestionEntry(
      key: 'UTC',
      value: 'UTC',
      label: 'UTC',
      useCount: 0,
      lastUsedAt: DateTime.fromMillisecondsSinceEpoch(0, isUtc: true),
      isBuiltIn: true,
    ),
    SuggestionEntry(
      key: 'Europe/Berlin',
      value: 'Europe/Berlin',
      label: 'Europe/Berlin',
      useCount: 0,
      lastUsedAt: DateTime.fromMillisecondsSinceEpoch(0, isUtc: true),
      isBuiltIn: true,
    ),
    SuggestionEntry(
      key: 'America/New_York',
      value: 'America/New_York',
      label: 'America/New_York',
      useCount: 0,
      lastUsedAt: DateTime.fromMillisecondsSinceEpoch(0, isUtc: true),
      isBuiltIn: true,
    ),
  ];

  static final List<SuggestionEntry<int>> builtInSizeLimits = [
    SuggestionEntry(
      key: '${500 * 1024 * 1024}',
      value: 500 * 1024 * 1024,
      label: '500 MB',
      useCount: 0,
      lastUsedAt: DateTime.fromMillisecondsSinceEpoch(0, isUtc: true),
      isBuiltIn: true,
    ),
    SuggestionEntry(
      key: '${2 * 1024 * 1024 * 1024}',
      value: 2 * 1024 * 1024 * 1024,
      label: '2 GB',
      useCount: 0,
      lastUsedAt: DateTime.fromMillisecondsSinceEpoch(0, isUtc: true),
      isBuiltIn: true,
    ),
    SuggestionEntry(
      key: '${10 * 1024 * 1024 * 1024}',
      value: 10 * 1024 * 1024 * 1024,
      label: '10 GB',
      useCount: 0,
      lastUsedAt: DateTime.fromMillisecondsSinceEpoch(0, isUtc: true),
      isBuiltIn: true,
    ),
    SuggestionEntry(
      key: '${50 * 1024 * 1024 * 1024}',
      value: 50 * 1024 * 1024 * 1024,
      label: '50 GB',
      useCount: 0,
      lastUsedAt: DateTime.fromMillisecondsSinceEpoch(0, isUtc: true),
      isBuiltIn: true,
    ),
    SuggestionEntry(
      key: '${100 * 1024 * 1024 * 1024}',
      value: 100 * 1024 * 1024 * 1024,
      label: '100 GB',
      useCount: 0,
      lastUsedAt: DateTime.fromMillisecondsSinceEpoch(0, isUtc: true),
      isBuiltIn: true,
    ),
  ];

  int get totalCachedItems =>
      _extensionSets.length +
      _sourceMaxBytes.length +
      _archiveRoots.length +
      _routingTemplates.length +
      _timezones.length +
      _fallbackTemplates.length +
      _targetMaxBytes.length;

  Future<void> loadFromDisk() async {
    final file = storageFile;
    if (file == null || !await file.exists()) return;
    try {
      final raw = jsonDecode(await file.readAsString()) as Map<String, dynamic>;
      lastStartMode = raw['last_start_mode']?.toString() ?? 'include_existing';
      lastRenamePolicy = raw['last_rename_policy']?.toString() ?? 'create_new_entry';

      final presetsList = raw['presets'] as List? ?? const [];
      for (final item in presetsList) {
        if (item is Map<String, dynamic>) {
          final p = ContractPreset.fromJson(item);
          if (p.id.isNotEmpty) {
            _presets[p.id] = p;
            _indexPreset(p);
          }
        }
      }
    } catch (_) {
      // Ignore corrupt cache; will rebuild from contracts.
    }
  }

  Future<void> saveToDisk() async {
    final file = storageFile;
    if (file == null) return;
    try {
      await file.parent.create(recursive: true);
      final payload = {
        'version': 1,
        'last_start_mode': lastStartMode,
        'last_rename_policy': lastRenamePolicy,
        'presets': _presets.values.map((p) => p.toJson()).toList(),
      };
      await file.writeAsString(const JsonEncoder.withIndent('  ').convert(payload));
    } catch (_) {}
  }

  /// Hydrates suggestions from existing contracts returned by `list_contracts`.
  Future<void> hydrateFromContracts(List<ContractModel> contracts, String myDeviceId) async {
    for (final c in contracts) {
      final ts = DateTime.tryParse(c.updatedAt) ?? DateTime.now().toUtc();
      if (c.isSourceFor(myDeviceId)) {
        final preset = ContractPreset(
          id: 'src:${c.contractId}',
          title: c.mappingLabel,
          role: 'source',
          lastUsedAt: ts,
          includeExtensions: c.includeExtensions,
          selectionStartMode: c.selectionStartMode,
          renamePolicy: c.renamePolicy,
          maxFileBytes: c.maxFileBytes,
        );
        _upsertPreset(preset);
      }
      if (c.isTargetFor(myDeviceId) && c.routingTemplate != null && c.routingTemplate!.isNotEmpty) {
        final preset = ContractPreset(
          id: 'tgt:${c.contractId}',
          title: c.mappingLabel,
          role: 'target',
          lastUsedAt: ts,
          archiveRoot: c.localTargetArchiveRoot,
          routingTemplate: c.routingTemplate,
          calendarTimezone: c.calendarTimezone,
          fallbackTemplate: c.fallbackTemplate,
          categoryOverrides: c.categoryOverrides,
          maxAcceptedFileBytes: c.maxAcceptedFileBytes,
        );
        _upsertPreset(preset);
      }
    }
    await saveToDisk();
  }

  Future<void> recordSourceProposal({
    required String contractId,
    required String title,
    required List<String> includeExtensions,
    required String selectionStartMode,
    required String renamePolicy,
    int? maxFileBytes,
  }) async {
    lastStartMode = selectionStartMode;
    lastRenamePolicy = renamePolicy;
    final preset = ContractPreset(
      id: 'src:$contractId',
      title: title,
      role: 'source',
      lastUsedAt: DateTime.now().toUtc(),
      includeExtensions: normalizeExtensions(includeExtensions),
      selectionStartMode: selectionStartMode,
      renamePolicy: renamePolicy,
      maxFileBytes: maxFileBytes,
    );
    _upsertPreset(preset);
    await saveToDisk();
  }

  Future<void> recordTargetApproval({
    required String contractId,
    required String title,
    String? archiveRoot,
    required String routingTemplate,
    required String calendarTimezone,
    required String fallbackTemplate,
    Map<String, String> categoryOverrides = const {},
    int? maxAcceptedFileBytes,
  }) async {
    final cleanedRoot = archiveRoot?.trim();
    final preset = ContractPreset(
      id: 'tgt:$contractId',
      title: title,
      role: 'target',
      lastUsedAt: DateTime.now().toUtc(),
      archiveRoot: (cleanedRoot != null && cleanedRoot.isNotEmpty && cleanedRoot != 'default_archive')
          ? cleanedRoot
          : null,
      routingTemplate: routingTemplate.trim(),
      calendarTimezone: calendarTimezone.trim(),
      fallbackTemplate: fallbackTemplate.trim(),
      categoryOverrides: categoryOverrides,
      maxAcceptedFileBytes: maxAcceptedFileBytes,
    );
    _upsertPreset(preset);
    await saveToDisk();
  }

  Future<void> clear() async {
    _extensionSets.clear();
    _sourceMaxBytes.clear();
    _archiveRoots.clear();
    _routingTemplates.clear();
    _timezones.clear();
    _fallbackTemplates.clear();
    _targetMaxBytes.clear();
    _presets.clear();
    lastStartMode = 'include_existing';
    lastRenamePolicy = 'create_new_entry';
    final file = storageFile;
    if (file != null && await file.exists()) {
      try {
        await file.delete();
      } catch (_) {}
    }
  }

  void _upsertPreset(ContractPreset preset) {
    final existing = _presets[preset.id];
    if (existing != null && existing.lastUsedAt.isAfter(preset.lastUsedAt)) {
      return;
    }
    _presets[preset.id] = preset;
    _rebuildIndexesFromPresets();
  }

  void _rebuildIndexesFromPresets() {
    _extensionSets.clear();
    _sourceMaxBytes.clear();
    _archiveRoots.clear();
    _routingTemplates.clear();
    _timezones.clear();
    _fallbackTemplates.clear();
    _targetMaxBytes.clear();
    for (final p in _presets.values) {
      _indexPreset(p);
    }
  }

  void _indexPreset(ContractPreset p) {
    if (p.role == 'source') {
      final exts = normalizeExtensions(p.includeExtensions);
      if (exts.isNotEmpty) {
        final key = exts.join(',');
        final existing = _extensionSets[key];
        _extensionSets[key] = existing != null
            ? existing.bump(sourceLabel: p.title, usedAt: p.lastUsedAt)
            : SuggestionEntry<List<String>>(
                key: key,
                value: exts,
                label: exts.length <= 4 ? exts.join(', ') : '${exts.take(3).join(', ')} +${exts.length - 3}',
                sourceLabel: p.title,
                useCount: 1,
                lastUsedAt: p.lastUsedAt,
              );
      }
      if (p.maxFileBytes != null && p.maxFileBytes! > 0) {
        final key = '${p.maxFileBytes}';
        final existing = _sourceMaxBytes[key];
        _sourceMaxBytes[key] = existing != null
            ? existing.bump(sourceLabel: p.title, usedAt: p.lastUsedAt)
            : SuggestionEntry<int>(
                key: key,
                value: p.maxFileBytes!,
                label: formatBytes(p.maxFileBytes!),
                sourceLabel: p.title,
                useCount: 1,
                lastUsedAt: p.lastUsedAt,
              );
      }
    } else if (p.role == 'target') {
      final root = p.archiveRoot?.trim() ?? '';
      if (root.isNotEmpty && root != 'default_archive') {
        final normKey = normalizeLocationKey(root);
        final key = normKey.isNotEmpty ? normKey : root;
        final existing = _archiveRoots[key];
        final shortLabel = folderBaseName(root, fallbackLabel: root);
        _archiveRoots[key] = existing != null
            ? existing.bump(sourceLabel: p.title, usedAt: p.lastUsedAt)
            : SuggestionEntry<String>(
                key: key,
                value: root,
                label: shortLabel,
                sourceLabel: p.title,
                useCount: 1,
                lastUsedAt: p.lastUsedAt,
              );
      }
      final tpl = p.routingTemplate?.trim() ?? '';
      if (tpl.isNotEmpty) {
        final existing = _routingTemplates[tpl];
        _routingTemplates[tpl] = existing != null
            ? existing.bump(sourceLabel: p.title, usedAt: p.lastUsedAt)
            : SuggestionEntry<String>(
                key: tpl,
                value: tpl,
                label: _friendlyTemplateLabel(tpl),
                sourceLabel: p.title,
                useCount: 1,
                lastUsedAt: p.lastUsedAt,
              );
      }
      final tz = p.calendarTimezone?.trim() ?? '';
      if (tz.isNotEmpty) {
        final existing = _timezones[tz];
        _timezones[tz] = existing != null
            ? existing.bump(sourceLabel: p.title, usedAt: p.lastUsedAt)
            : SuggestionEntry<String>(
                key: tz,
                value: tz,
                label: tz,
                sourceLabel: p.title,
                useCount: 1,
                lastUsedAt: p.lastUsedAt,
              );
      }
      final fb = p.fallbackTemplate?.trim() ?? '';
      if (fb.isNotEmpty) {
        final existing = _fallbackTemplates[fb];
        _fallbackTemplates[fb] = existing != null
            ? existing.bump(sourceLabel: p.title, usedAt: p.lastUsedAt)
            : SuggestionEntry<String>(
                key: fb,
                value: fb,
                label: fb,
                sourceLabel: p.title,
                useCount: 1,
                lastUsedAt: p.lastUsedAt,
              );
      }
      if (p.maxAcceptedFileBytes != null && p.maxAcceptedFileBytes! > 0) {
        final key = '${p.maxAcceptedFileBytes}';
        final existing = _targetMaxBytes[key];
        _targetMaxBytes[key] = existing != null
            ? existing.bump(sourceLabel: p.title, usedAt: p.lastUsedAt)
            : SuggestionEntry<int>(
                key: key,
                value: p.maxAcceptedFileBytes!,
                label: formatBytes(p.maxAcceptedFileBytes!),
                sourceLabel: p.title,
                useCount: 1,
                lastUsedAt: p.lastUsedAt,
              );
      }
    }
  }

  List<ContractPreset> sourcePresets({int limit = 4}) => _sortedPresets('source', limit);
  List<ContractPreset> targetPresets({int limit = 4}) => _sortedPresets('target', limit);

  List<ContractPreset> _sortedPresets(String role, int limit) {
    final list = _presets.values.where((p) => p.role == role).toList()
      ..sort((a, b) => b.lastUsedAt.compareTo(a.lastUsedAt));
    return list.take(limit).toList();
  }

  List<SuggestionEntry<List<String>>> extensionSuggestions({int limit = maxInlineChips}) =>
      _mergeAndRank(_extensionSets.values, builtInExtensionSets, limit);

  List<SuggestionEntry<String>> archiveRootSuggestions({int limit = maxInlineChips}) {
    final ranked = _mergeAndRank<String>(_archiveRoots.values, const [], limit);
    if (ranked.isEmpty) return ranked;
    final labels = disambiguateFolderLabels<SuggestionEntry<String>>(
      ranked,
      pathOf: (e) => e.value,
    );
    return [
      for (var i = 0; i < ranked.length; i++)
        SuggestionEntry<String>(
          key: ranked[i].key,
          value: ranked[i].value,
          label: labels[i],
          sourceLabel: ranked[i].sourceLabel,
          useCount: ranked[i].useCount,
          lastUsedAt: ranked[i].lastUsedAt,
          isBuiltIn: ranked[i].isBuiltIn,
        ),
    ];
  }

  List<SuggestionEntry<String>> templateSuggestions({int limit = maxInlineChips}) =>
      _mergeAndRank(_routingTemplates.values, builtInTemplates, limit);

  List<SuggestionEntry<String>> timezoneSuggestions({int limit = maxInlineChips}) =>
      _mergeAndRank(_timezones.values, builtInTimezones, limit);

  List<SuggestionEntry<String>> fallbackSuggestions({int limit = maxInlineChips}) =>
      _mergeAndRank(_fallbackTemplates.values, builtInFallbacks, limit);

  List<SuggestionEntry<int>> sourceSizeSuggestions({int limit = maxInlineChips}) =>
      _mergeAndRank(_sourceMaxBytes.values, builtInSizeLimits, limit);

  List<SuggestionEntry<int>> targetSizeSuggestions({int limit = maxInlineChips}) =>
      _mergeAndRank(_targetMaxBytes.values, builtInSizeLimits, limit);

  List<SuggestionEntry<T>> _mergeAndRank<T>(
    Iterable<SuggestionEntry<T>> cached,
    List<SuggestionEntry<T>> builtIns,
    int limit,
  ) {
    final cachedSorted = cached.toList()
      ..sort((a, b) {
        final cmpDate = b.lastUsedAt.compareTo(a.lastUsedAt);
        if (cmpDate != 0) return cmpDate;
        return b.useCount.compareTo(a.useCount);
      });

    final seenKeys = <String>{};
    final result = <SuggestionEntry<T>>[];
    for (final item in cachedSorted) {
      if (seenKeys.add(item.key)) {
        result.add(item);
      }
      if (result.length >= limit) return result;
    }
    for (final item in builtIns) {
      if (seenKeys.add(item.key)) {
        result.add(item);
      }
      if (result.length >= limit) return result;
    }
    return result;
  }

  static List<String> normalizeExtensions(List<String> exts) {
    final set = <String>{};
    for (final e in exts) {
      final clean = e.trim().toLowerCase().replaceFirst(RegExp(r'^\.+'), '');
      if (clean.isNotEmpty) set.add(clean);
    }
    final list = set.toList()..sort();
    return list;
  }

  static String _friendlyTemplateLabel(String tpl) {
    for (final b in builtInTemplates) {
      if (b.value == tpl) return b.label;
    }
    return tpl.length > 32 ? '${tpl.substring(0, 29)}…' : tpl;
  }
}
