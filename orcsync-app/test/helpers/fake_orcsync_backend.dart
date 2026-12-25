import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:orcsync_app/backend/orcsync_backend.dart';
import 'package:orcsync_app/models/orcsync_models.dart';

/// Builds a valid [ContractRecordDto]-backed [ContractModel] for tests.
ContractModel makeTestContractModel({
  required String contractId,
  required String sourceDeviceId,
  required String targetDeviceId,
  ContractStateDto state = ContractStateDto.proposed,
  String? label,
  String? documentJson,
  String updatedAt = '2026-11-28T09:00:00Z',
}) {
  final normalized = normalizeTestContractJson({
    'contract_id': contractId,
    'source_device_id': sourceDeviceId,
    'target_device_id': targetDeviceId,
    'state': state.wireValue,
    'label': ?label,
    'document_json': ?documentJson,
    'updated_at': updatedAt,
  });
  return ContractModel.fromDto(ContractRecordDto.fromJson(normalized));
}

/// Ensures a raw test map has all required Rust wire fields for a Protocol v2
/// [ContractRecordDto] (automatically extracting flat fields from any legacy
/// `document_json` test fixture).
Map<String, dynamic> normalizeTestContractJson(Map<String, dynamic> raw) {
  final out = Map<String, dynamic>.from(raw);
  if (out['document_json'] is String) {
    try {
      final doc = jsonDecode(out['document_json'] as String);
      if (doc is Map) {
        if (doc['expires_at'] != null) {
          out.putIfAbsent('expires_at', () => doc['expires_at']);
        }
        final mappings = doc['source_mappings'];
        if (mappings is List && mappings.isNotEmpty && mappings.first is Map) {
          final m = mappings.first as Map;
          if (m['label'] != null) out.putIfAbsent('label', () => m['label']);
          if (m['selection_start_mode'] != null) {
            out.putIfAbsent(
              'selection_start_mode',
              () => m['selection_start_mode'],
            );
          }
          if (m['rename_policy'] != null) {
            out.putIfAbsent('rename_policy', () => m['rename_policy']);
          }
          if (m['include_extensions'] != null) {
            out.putIfAbsent(
              'include_extensions',
              () => m['include_extensions'],
            );
          }
          if (m['max_file_bytes'] != null) {
            out.putIfAbsent('max_file_bytes', () => m['max_file_bytes']);
          }
        }
      }
    } catch (_) {}
  }
  out.putIfAbsent('protocol_version', () => 2);
  out.putIfAbsent('label', () => 'Sync');
  out.putIfAbsent('selection_start_mode', () => 'include_existing');
  out.putIfAbsent('rename_policy', () => 'rename_existing');
  out.putIfAbsent('include_extensions', () => const <String>[]);
  out.putIfAbsent('activated_at_seq_no', () => 0);
  out.putIfAbsent('updated_at', () => '2026-11-28T09:00:00Z');
  return out;
}

/// Ensures a raw test map has all required Rust wire fields for a
/// [TrustedPeerRecordDto].
Map<String, dynamic> normalizeTestPeerJson(Map<String, dynamic> raw) {
  final out = Map<String, dynamic>.from(raw);
  out.putIfAbsent(
    'cert_pem',
    () => '-----BEGIN CERTIFICATE-----\nTEST\n-----END CERTIFICATE-----',
  );
  out.putIfAbsent('paired_at', () => '2026-11-28T00:00:00Z');
  out.putIfAbsent('revoked', () => false);
  out.putIfAbsent('capabilities_generation', () => 1);
  return out;
}

/// Ensures a raw test map has all required Rust wire fields for a
/// [SourceCollectionOverviewDto].
Map<String, dynamic> normalizeTestCollectionJson(Map<String, dynamic> raw) {
  final out = Map<String, dynamic>.from(raw);
  out.putIfAbsent('adapter_kind', () => 'local_fs');
  out.putIfAbsent('latest_generation', () => 1);
  out.putIfAbsent('indexed_files_count', () => 0);
  out.putIfAbsent('captured_versions_count', () => 0);
  return out;
}

/// Ensures a raw test map has all required Rust wire fields for an
/// [OrganizationPresetRecordDto].
Map<String, dynamic> normalizeTestPresetJson(Map<String, dynamic> raw) {
  final out = Map<String, dynamic>.from(raw);
  out.putIfAbsent('sort_order', () => 50);
  out.putIfAbsent('created_at', () => '2026-11-28T00:00:00Z');
  out.putIfAbsent('updated_at', () => '2026-11-28T00:00:00Z');
  final rr = out['routing_rule'];
  if (rr is Map) {
    final rrMap = Map<String, dynamic>.from(rr);
    rrMap.putIfAbsent('template_version', () => 2);
    rrMap.putIfAbsent('primary_timestamp_field', () => 'exif.capture_time');
    rrMap.putIfAbsent(
      'fallback_timestamp_fields',
      () => const ['media.creation_time', 'fs.mtime', 'fs.created'],
    );
    rrMap.putIfAbsent('naive_timestamp_policy', () => const {'policy': 'assume_utc'});
    rrMap.putIfAbsent('category_overrides', () => const <String, String>{});
    out['routing_rule'] = rrMap;
  }
  return out;
}

/// Ensures a raw test map has all required Rust wire fields for a
/// [FileTypeMappingRecordDto].
Map<String, dynamic> normalizeTestFileTypeJson(Map<String, dynamic> raw) {
  final out = Map<String, dynamic>.from(raw);
  out.putIfAbsent('updated_at', () => '2026-11-28T00:00:00Z');
  return out;
}

/// Unified, configurable test fake for [OrcsyncBackend] shared across all
/// Flutter widget and controller test suites.
class FakeOrcsyncBackend extends OrcsyncBackend {
  @override
  final String dataDir;

  final String? _archiveDirOverride;

  @override
  String get archiveDir => _archiveDirOverride ?? '$dataDir/archive';

  @override
  final String backendLabel;

  String deviceId;
  String displayName;
  String certFingerprint;
  String peerListenAddr;
  String platform;
  String observationNotice;
  int archiveEntriesCount;
  int? activeContractsCountOverride;
  int availableArchiveBytes;
  String? defaultDestinationRoot;
  bool? defaultIsConfigured;
  bool? defaultIsAppPrivate;
  bool? requireSafTargetsOnly;
  String? currentContractTargetRoot;

  List<Map<String, dynamic>> peers;
  List<Map<String, dynamic>> collections;
  List<Map<String, dynamic>> contracts;
  List<Map<String, dynamic>> receivedDestinations;
  List<Map<String, dynamic>> migrationStatuses;
  List<Map<String, dynamic>> presets;
  List<Map<String, dynamic>> fileTypes;
  List<Map<String, dynamic>> recentLogs;
  List<Map<String, dynamic>> auditEvents;
  List<Map<String, dynamic>> syncFeedEvents;
  List<String> affectedAliasContractIds;
  Map<String, Map<String, dynamic>> bindingsByContract;
  Map<String, Map<String, dynamic>> localPolicyByContract;
  Map<String, Map<String, dynamic>> progressByContract;
  Map<String, dynamic>? refreshResponse;
  int defaultCommittedCount;

  final List<Map<String, dynamic>> sentCommands = [];
  int cancelActiveTransfersCalls = 0;
  SchedulerConfigDto schedulerConfig = const SchedulerConfigDto(
    autoSyncEnabled: true,
    fullReconcileIntervalSecs: 300,
    watcherDebounceMs: 1500,
    allowBackgroundLanDiscovery: false,
  );
  List<PeerReachabilitySnapshotDto> peerReachabilitySnapshots = [];
  final StreamController<SequencedManagementEventDto> _eventsController =
      StreamController<SequencedManagementEventDto>.broadcast();
  int _nextEventSeq = 1;

  @override
  Stream<SequencedManagementEventDto> get events => _eventsController.stream;

  void emitEvent(
    CoreEventPayloadDto payload, {
    String eventKind = 'test',
    String summary = '',
    int? seqNo,
  }) {
    if (_eventsController.isClosed) return;
    final seq = seqNo ?? _nextEventSeq++;
    _eventsController.add(
      SequencedManagementEventDto(
        seqNo: seq,
        eventKind: eventKind,
        summary: summary,
        occurredAt: DateTime.now().toUtc().toIso8601String(),
        payload: payload,
      ),
    );
  }

  @override
  Future<void> dispose() async {
    if (!_eventsController.isClosed) {
      await _eventsController.close();
    }
  }

  /// Optional per-command or catch-all override handler. Return a response map
  /// or call [defaultHandle] to fall through to standard fake behavior.
  Future<Map<String, dynamic>> Function(Map<String, dynamic> request)? handler;

  FakeOrcsyncBackend({
    this.dataDir = '',
    String? archiveDir,
    this.backendLabel = 'Fake Test Backend',
    this.deviceId = 'dev_me',
    this.displayName = 'My Device',
    this.certFingerprint =
        'a1b2c3d4e5f67890a1b2c3d4e5f67890a1b2c3d4e5f67890a1b2c3d4e5f67890',
    this.peerListenAddr = '192.168.1.10:49210',
    this.platform = 'linux',
    this.observationNotice = 'Captures observed versions only.',
    this.archiveEntriesCount = 0,
    this.activeContractsCountOverride,
    this.availableArchiveBytes = 10 * 1024 * 1024 * 1024,
    this.defaultDestinationRoot,
    this.defaultIsConfigured,
    this.defaultIsAppPrivate,
    this.requireSafTargetsOnly,
    this.currentContractTargetRoot,
    List<Map<String, dynamic>>? peers,
    List<Map<String, dynamic>>? collections,
    List<Map<String, dynamic>>? contracts,
    List<Map<String, dynamic>>? receivedDestinations,
    List<Map<String, dynamic>>? migrationStatuses,
    List<Map<String, dynamic>>? presets,
    List<Map<String, dynamic>>? fileTypes,
    List<Map<String, dynamic>>? recentLogs,
    List<Map<String, dynamic>>? auditEvents,
    List<Map<String, dynamic>>? syncFeedEvents,
    List<String>? affectedAliasContractIds,
    Map<String, Map<String, dynamic>>? bindingsByContract,
    Map<String, Map<String, dynamic>>? localPolicyByContract,
    Map<String, Map<String, dynamic>>? progressByContract,
    this.refreshResponse,
    this.defaultCommittedCount = 0,
    this.handler,
  })  : _archiveDirOverride = archiveDir,
        peers = peers != null ? List<Map<String, dynamic>>.from(peers) : [],
        collections =
            collections != null ? List<Map<String, dynamic>>.from(collections) : [],
        contracts =
            contracts != null ? List<Map<String, dynamic>>.from(contracts) : [],
        receivedDestinations = receivedDestinations != null
            ? List<Map<String, dynamic>>.from(receivedDestinations)
            : [],
        migrationStatuses = migrationStatuses != null
            ? List<Map<String, dynamic>>.from(migrationStatuses)
            : [],
        presets = presets != null ? List<Map<String, dynamic>>.from(presets) : [],
        fileTypes =
            fileTypes != null ? List<Map<String, dynamic>>.from(fileTypes) : [],
        recentLogs =
            recentLogs != null ? List<Map<String, dynamic>>.from(recentLogs) : [],
        auditEvents =
            auditEvents != null ? List<Map<String, dynamic>>.from(auditEvents) : [],
        syncFeedEvents = syncFeedEvents != null
            ? List<Map<String, dynamic>>.from(syncFeedEvents)
            : [],
        affectedAliasContractIds = affectedAliasContractIds != null
            ? List<String>.from(affectedAliasContractIds)
            : [],
        bindingsByContract = bindingsByContract != null
            ? Map<String, Map<String, dynamic>>.from(bindingsByContract)
            : {},
        localPolicyByContract = localPolicyByContract != null
            ? Map<String, Map<String, dynamic>>.from(localPolicyByContract)
            : {},
        progressByContract = progressByContract != null
            ? Map<String, Map<String, dynamic>>.from(progressByContract)
            : {};

  static List<Map<String, dynamic>> defaultFileTypes() => [
        {
          'category_name': 'PHOTO',
          'extensions': ['jpg', 'png', 'heic'],
          'mime_types': ['image/*'],
          'is_system_fallback': false,
          'sort_order': 10,
        },
        {
          'category_name': 'VIDEO',
          'extensions': ['mp4', 'mov'],
          'mime_types': ['video/*'],
          'is_system_fallback': false,
          'sort_order': 20,
        },
        {
          'category_name': 'OTHER',
          'extensions': <String>[],
          'mime_types': <String>[],
          'is_system_fallback': true,
          'sort_order': 999,
        },
      ];

  static List<Map<String, dynamic>> defaultPresets() => [
        {
          'preset_id': 'preset_keep_folders',
          'name': 'Keep Folders',
          'subtitle': 'Original folders',
          'icon_key': 'folder_copy',
          'default_destination_root': null,
          'routing_rule': {
            'template_version': 2,
            'template': '{rel_dir}/{filename}',
            'calendar_timezone': 'UTC',
            'missing_metadata_policy': {
              'policy': 'route_to_fallback_dir',
              'value': 'UNSORTED/{rel_dir}/{filename}',
            },
            'category_overrides': <String, String>{},
          },
          'max_accepted_file_bytes': null,
          'sort_order': 10,
        },
        {
          'preset_id': 'preset_type_date',
          'name': 'Type & Date',
          'subtitle': 'PHOTO / 2026-11',
          'icon_key': 'perm_media',
          'default_destination_root': null,
          'routing_rule': {
            'template_version': 2,
            'template': '{category}/{yyyy}-{mm}/{filename}',
            'calendar_timezone': 'UTC',
            'missing_metadata_policy': {
              'policy': 'route_to_fallback_dir',
              'value': '{category}/UNSORTED/{filename}',
            },
            'category_overrides': <String, String>{},
          },
          'max_accepted_file_bytes': null,
          'sort_order': 30,
        },
        {
          'preset_id': 'preset_studio',
          'name': 'Studio Layout',
          'subtitle': 'Studio / Year',
          'icon_key': 'photo_camera',
          'default_destination_root': null,
          'routing_rule': {
            'template_version': 2,
            'template': 'Studio/{yyyy}/{filename}',
            'calendar_timezone': 'UTC',
            'missing_metadata_policy': {
              'policy': 'route_to_fallback_dir',
              'value': 'Studio/UNSORTED/{filename}',
            },
            'category_overrides': <String, String>{},
          },
          'max_accepted_file_bytes': null,
          'sort_order': 40,
        },
      ];

  @override
  Future<void> initialize({int? fixedPeerPort}) async {}

  @override
  Future<Map<String, dynamic>> sendCommand(
    Map<String, dynamic> requestPayload,
  ) async {
    sentCommands.add(Map<String, dynamic>.from(requestPayload));
    if (requestPayload['cmd'] == 'cancel_active_transfers') {
      cancelActiveTransfersCalls++;
    }
    if (handler != null) {
      return handler!(requestPayload);
    }
    return defaultHandle(requestPayload);
  }

  Future<Map<String, dynamic>> defaultHandle(Map<String, dynamic> req) async {
    final cmd = req['cmd']?.toString() ?? '';
    switch (cmd) {
      case 'get_diagnostics':
        final effDefaultConfigured = defaultIsConfigured ??
            ((defaultDestinationRoot?.isNotEmpty ?? false) ||
                !(requireSafTargetsOnly ?? false));
        final effAppPrivate = defaultIsAppPrivate ??
            ((defaultDestinationRoot?.isEmpty ?? true) &&
                (requireSafTargetsOnly ?? false));
        return DiagnosticsResponseDto(
          AgentDiagnosticsReportDto(
            deviceId: deviceId,
            displayName: displayName,
            certFingerprintBlake3: certFingerprint,
            peerListenAddr: peerListenAddr,
            platform: _parsePlatform(platform),
            observationLimitationNotice: observationNotice,
            totalSpoolBytes: 0,
            maxSpoolBytes: 1024 * 1024,
            availableArchiveBytes: availableArchiveBytes,
            activeContractsCount: activeContractsCountOverride ??
                contracts.where((c) => c['state'] == 'active').length,
            trustedPeersCount: peers.length,
            archiveEntriesCount: archiveEntriesCount,
            schedulePolicy: const SchedulePolicyDto(
              scanIntervalSecs: 300,
              maxSpoolBytes: 1024 * 1024,
              minArchiveFreeBytes: 512 * 1024 * 1024,
              captureEnabled: true,
              deliveryEnabled: true,
            ),
            coreVersion: kOrcsyncAppVersion,
            defaultDestinationRoot: defaultDestinationRoot,
            defaultDestinationIsConfigured: effDefaultConfigured,
            defaultDestinationIsAppPrivate: effAppPrivate,
            requireSafTargetsOnly: requireSafTargetsOnly ?? false,
          ),
        ).toJson();
      case 'get_pairing_offer':
        return PairingOfferResponseDto(
          PairingOfferDto(
            deviceId: deviceId,
            displayName: displayName,
            certPem:
                '-----BEGIN CERTIFICATE-----\nTEST\n-----END CERTIFICATE-----',
            certFingerprintBlake3: certFingerprint,
            endpointAddr: peerListenAddr,
          ),
        ).toJson();
      case 'list_trusted_peers':
        return {
          'status': 'trusted_peers',
          'items': peers.map(normalizeTestPeerJson).toList(),
        };
      case 'list_source_collections':
        return {
          'status': 'source_collections',
          'items': collections.map(normalizeTestCollectionJson).toList(),
        };
      case 'list_contracts':
        return {
          'status': 'contracts',
          'items': contracts.map(normalizeTestContractJson).toList(),
        };
      case 'list_archive_catalog':
        return const ArchiveCatalogResponseDto(items: []).toJson();
      case 'query_received_destination_summaries':
        return {
          'status': 'received_destination_summaries',
          'items': receivedDestinations,
        };
      case 'list_migration_statuses':
        return {'status': 'migration_statuses', 'items': migrationStatuses};
      case 'acknowledge_missing_entries':
        final cid = req['contract_id']?.toString() ?? '';
        for (final st in migrationStatuses) {
          if (st['contract_id'] == cid) {
            st['sync_state'] = 'in_sync';
            final job = st['job'];
            if (job is Map<String, dynamic>) {
              final prevMissing = (job['missing_count'] as num?)?.toInt() ?? 0;
              job['missing_count'] = 0;
              job['acknowledged_count'] =
                  ((job['acknowledged_count'] as num?)?.toInt() ?? 0) + prevMissing;
              job['status'] = 'completed';
            }
          }
        }
        final matched = migrationStatuses.cast<Map<String, dynamic>?>().firstWhere(
              (s) => s?['contract_id'] == cid,
              orElse: () => null,
            );
        return {
          'status': 'migration_status',
          'contract_id': cid,
          'sync_state': matched?['sync_state'] ?? 'in_sync',
          'job': matched?['job'],
          'items': const <Map<String, dynamic>>[],
        };
      case 'list_file_type_mappings':
        return {
          'status': 'file_type_mappings',
          'items': fileTypes.map(normalizeTestFileTypeJson).toList(),
        };
      case 'upsert_file_type_mapping':
        final orig = req['original_category_name']?.toString();
        final name = req['category_name']?.toString() ?? 'CUSTOM';
        final existingIdx = fileTypes.indexWhere(
          (f) => f['category_name'] == (orig ?? name),
        );
        final wasFallback =
            existingIdx >= 0 && fileTypes[existingIdx]['is_system_fallback'] == true;
        if (existingIdx >= 0) {
          fileTypes.removeAt(existingIdx);
        }
        final updated = normalizeTestFileTypeJson({
          'category_name': name,
          'extensions': wasFallback
              ? <String>[]
              : List<String>.from(req['extensions'] as List? ?? const []),
          'mime_types': wasFallback
              ? <String>[]
              : List<String>.from(req['mime_types'] as List? ?? const []),
          'is_system_fallback': wasFallback,
          'sort_order': wasFallback ? 999 : 5,
        });
        fileTypes.insert(0, updated);
        return {'status': 'file_type_mapping', ...updated};
      case 'delete_file_type_mapping':
        final cat = req['category_name']?.toString() ?? '';
        fileTypes.removeWhere((f) => f['category_name'] == cat);
        return FileTypeMappingDeletedResponseDto(categoryName: cat).toJson();
      case 'restore_default_file_type_mappings':
        return {
          'status': 'file_type_mappings',
          'items': fileTypes.map(normalizeTestFileTypeJson).toList(),
        };
      case 'list_organization_presets':
        return {
          'status': 'organization_presets',
          'items': presets.map(normalizeTestPresetJson).toList(),
        };
      case 'upsert_organization_preset':
        final pid =
            req['preset_id']?.toString() ?? 'preset_custom_${presets.length + 1}';
        final entry = normalizeTestPresetJson({
          'preset_id': pid,
          'name': req['name']?.toString() ?? 'Custom',
          'subtitle': req['subtitle']?.toString() ?? '',
          'icon_key': req['icon_key']?.toString() ?? 'folder_copy',
          'default_destination_root': req['default_destination_root'],
          'routing_rule': req['routing_rule'],
          'max_accepted_file_bytes': req['max_accepted_file_bytes'],
          'sort_order': req['sort_order'] ?? 50,
        });
        presets.removeWhere((p) => p['preset_id'] == pid);
        presets.add(entry);
        return {'status': 'organization_preset', ...entry};
      case 'delete_organization_preset':
        final pid = req['preset_id']?.toString() ?? '';
        presets.removeWhere((p) => p['preset_id'] == pid);
        return OrganizationPresetDeletedResponseDto(presetId: pid).toJson();
      case 'restore_default_organization_presets':
        return {
          'status': 'organization_presets',
          'items': presets.map(normalizeTestPresetJson).toList(),
        };
      case 'get_contract_bindings':
        final cid = req['contract_id']?.toString() ?? '';
        final rawB = bindingsByContract[cid];
        if (rawB != null) {
          String? srcCol = rawB['source_collection_id']?.toString();
          String? tgtEp = rawB['target_endpoint']?.toString();
          if (srcCol == null && rawB['source_bindings'] is Map) {
            final sb = rawB['source_bindings'] as Map;
            if (sb.isNotEmpty) srcCol = sb.values.first?.toString();
          }
          if (tgtEp == null && rawB['target_endpoints'] is Map) {
            final te = rawB['target_endpoints'] as Map;
            if (te.isNotEmpty) tgtEp = te.values.first?.toString();
          }
          return ContractBindingsResponseDto(
            contractId: cid,
            sourceCollectionId: srcCol,
            targetEndpoint: tgtEp,
          ).toJson();
        }
        return ContractBindingsResponseDto(
          contractId: cid,
          sourceCollectionId: null,
          targetEndpoint: currentContractTargetRoot,
        ).toJson();
      case 'get_contract_local_policy':
        final cid = req['contract_id']?.toString() ?? '';
        return localPolicyByContract[cid] ??
            ContractLocalPolicyResponseDto(
              contractId: cid,
              destinationRoot: currentContractTargetRoot,
              policy: null,
            ).toJson();
      case 'update_contract_local_policy':
        final cid = req['contract_id']?.toString() ?? '';
        return ContractLocalPolicyResponseDto(
          contractId: cid,
          destinationRoot: req['destination_root']?.toString(),
          policy: null,
        ).toJson();
      case 'get_contract_progress':
        final cid = req['contract_id']?.toString() ?? '';
        final rawP = progressByContract[cid];
        if (rawP != null) {
          return {
            'status': 'contract_progress',
            'contract_id': cid,
            'contiguous_acknowledged_watermark_seq': 0,
            'committed_count': 0,
            'pending_count': 0,
            'in_flight_count': 0,
            'suspended_user_action_count': 0,
            'failed_terminal_count': 0,
            ...rawP,
          };
        }
        return ContractProgressResponseDto(
          ContractProgressSummaryDto(
            contractId: cid,
            contiguousAcknowledgedWatermarkSeq: 0,
            committedCount: defaultCommittedCount,
            pendingCount: 0,
            inFlightCount: 0,
            suspendedUserActionCount: 0,
            failedTerminalCount: 0,
          ),
        ).toJson();
      case 'preview_routing':
        final rule = req['rule'] as Map<String, dynamic>? ?? const {};
        final tpl =
            rule['template']?.toString() ?? '{category}/{yyyy}-{mm}/{filename}';
        if (tpl.contains('..')) {
          throw const OrcsyncBackendException(
            code: 'validation_error',
            disposition: 'terminal',
            message: 'Template contains forbidden traversal',
          );
        }
        return RoutingPreviewResponseDto(
          RoutingDecisionRoutedDto(
            routedRelativePath: tpl
                .replaceAll('{category}', 'PHOTO')
                .replaceAll('{yyyy}', '2026')
                .replaceAll('{mm}', '11')
                .replaceAll('{dd}', '15')
                .replaceAll('{rel_dir}', 'DCIM')
                .replaceAll('{filename}', 'IMG_1234.jpg'),
            usedFallback: false,
            explanation: 'Evaluated with EXIF capture time',
          ),
        ).toJson();
      case 'set_default_destination_root':
        defaultDestinationRoot = req['destination_root']?.toString();
        defaultIsConfigured =
            defaultDestinationRoot != null && defaultDestinationRoot!.isNotEmpty;
        defaultIsAppPrivate = false;
        return DefaultDestinationRootResponseDto(
          destinationRoot: defaultDestinationRoot,
          fallbackArchiveDir: archiveDir,
          isConfigured: defaultIsConfigured!,
          isAppPrivateFallback: defaultIsAppPrivate!,
          availableBytes: availableArchiveBytes,
        ).toJson();
      case 'register_local_source_collection':
        final colLabel = req['label']?.toString().trim() ?? 'Folder';
        final colPath = req['path']?.toString().trim() ?? '';
        final newCol = normalizeTestCollectionJson({
          'collection_id': 'col_${collections.length + 1}',
          'label': colLabel,
          'local_path': colPath,
          'adapter_kind': colPath.startsWith('content://')
              ? 'android_saf_source'
              : 'local_filesystem_source',
        });
        collections = [...collections, newCol];
        return {
          'status': 'source_collection_registered',
          ...newCol,
        };
      case 'set_contract_alias':
        final cid = req['contract_id']?.toString() ?? '';
        final rawAlias = req['alias']?.toString().trim();
        final nextAlias =
            (rawAlias != null && rawAlias.isNotEmpty) ? rawAlias : null;
        for (final c in contracts) {
          if (c['contract_id'] == cid) {
            if (nextAlias != null) {
              c['local_alias'] = nextAlias;
            } else {
              c.remove('local_alias');
            }
          }
        }
        return ContractAliasUpdatedResponseDto(
          contractId: cid,
          localAlias: nextAlias,
        ).toJson();
      case 'resolve_saf_subfolder':
        final root = req['root_uri']?.toString() ?? '';
        final sub = req['subfolder_name']?.toString() ?? 'Sync';
        return SafSubfolderResolvedResponseDto(
          documentUri: '$root/document/primary%3ADocuments%2FOrcsync%2F$sub',
        ).toJson();
      case 'ping_peer':
        return PeerPongResponseDto(
          peerDeviceId: req['peer_device_id']?.toString() ?? 'dev_peer',
          protocolVersion: 2,
          availableCapacityBytes: availableArchiveBytes,
        ).toJson();
      case 'target_approve_contract':
        return ContractResponseDto(
          ContractRecordDto(
            contractId: req['contract_id']?.toString() ?? 'ctr_1',
            protocolVersion: 2,
            sourceDeviceId: 'dev_src',
            targetDeviceId: deviceId,
            label: 'Sync',
            selectionStartMode: SelectionStartModeDto.includeExisting,
            renamePolicy: RenameHandlingPolicyDto.renameExisting,
            state: ContractStateDto.active,
            activatedAtSeqNo: 0,
            updatedAt: '2026-11-30T00:00:00Z',
          ),
        ).toJson();
      case 'propose_one_time_send':
        final filesRaw = req['files'];
        final fileCount = filesRaw is List ? filesRaw.length : 1;
        return ContractResponseDto(
          ContractRecordDto(
            contractId: req['contract_id']?.toString() ?? 'ctr_ot_1',
            protocolVersion: 2,
            sourceDeviceId: deviceId,
            targetDeviceId: req['target_device_id']?.toString() ?? 'dev_peer',
            label: req['label']?.toString() ?? 'Files',
            selectionStartMode: SelectionStartModeDto.includeExisting,
            renamePolicy: RenameHandlingPolicyDto.createNewEntry,
            state: ContractStateDto.proposed,
            activatedAtSeqNo: 0,
            updatedAt: '2026-11-30T00:00:00Z',
            oneTime: true,
            oneTimeFileCount: fileCount,
            oneTimeTotalBytes: 1024,
          ),
        ).toJson();
      case 'propose_contract':
      case 'submit_proposal_to_peer':
      case 'pause_contract':
      case 'resume_contract':
      case 'revoke_contract':
      case 'target_reject_contract':
        return ContractResponseDto(
          ContractRecordDto(
            contractId: req['contract_id']?.toString() ?? 'ctr_1',
            protocolVersion: 2,
            sourceDeviceId: deviceId,
            targetDeviceId: req['target_device_id']?.toString() ?? 'dev_peer',
            label: req['label']?.toString() ?? 'Sync',
            selectionStartMode: SelectionStartModeDto.includeExisting,
            renamePolicy: RenameHandlingPolicyDto.renameExisting,
            state: ContractStateDto.active,
            activatedAtSeqNo: 0,
            updatedAt: '2026-11-30T00:00:00Z',
          ),
        ).toJson();
      case 'delete_contract':
        return ContractDeletedResponseDto(
          contractId: req['contract_id']?.toString() ?? 'ctr_1',
        ).toJson();
      case 'update_contract_target_root':
        currentContractTargetRoot = req['archive_root']?.toString() ?? '';
        return ContractTargetRootUpdatedResponseDto(
          contractId: req['contract_id']?.toString() ?? 'ctr_1',
          archiveRoot: currentContractTargetRoot!,
        ).toJson();
      case 'request_contract_refresh':
        return refreshResponse ??
            RefreshStatusResponseDto(
              ContractRefreshStatusSummaryDto(
                contractId: req['contract_id']?.toString() ?? 'ctr_1',
                refreshEligible: true,
                request: ContractRefreshRequestRecordDto(
                  refreshRequestId: 'rfr_1',
                  contractId: req['contract_id']?.toString() ?? 'ctr_1',
                  peerDeviceId: 'dev_sender',
                  direction: 'receiver_requested',
                  status: RefreshRequestStatusDto.inProgress,
                  totalRequested: 2,
                  availableOnSender: 2,
                  refreshedCount: 0,
                  unavailableOnSender: 0,
                  modifiedOnSender: 0,
                  createdAt: '2026-11-29T18:00:00Z',
                  updatedAt: '2026-11-29T18:00:00Z',
                ),
                items: const [],
              ),
            ).toJson();
      case 'cancel_active_transfers':
        return const ActiveTransfersCancelledResponseDto(cancelledCount: 1)
            .toJson();
      case 'reconcile_peer_contracts':
        return const ContractsReconciledResponseDto(
          peersContacted: 1,
          contractsUpdated: 0,
        ).toJson();
      case 'discover_lan_peers':
        return const LanPeersDiscoveredResponseDto(
          DiscoveryRunSummaryDto(
            discoveryPort: 42024,
            peersDiscovered: [],
            trustedEndpointsUpdated: 0,
          ),
        ).toJson();
      case 'set_lan_discovery_responder':
        return LanDiscoveryResponderStateResponseDto(
          enabled: req['enabled'] == true,
        ).toJson();
      case 'get_recent_logs':
        return {'status': 'recent_logs', 'items': recentLogs};
      case 'query_audit_events':
        return {
          'status': 'audit_events',
          'items': auditEvents
              .map((e) => {'audit_event_id': 'aud_${e['seq_no'] ?? 1}', ...e})
              .toList(),
        };
      case 'list_pending_pairing_requests':
        return const PendingPairingRequestsResponseDto(items: []).toJson();
      case 'list_discovered_peers':
        return const DiscoveredPeersResponseDto(items: []).toJson();
      case 'get_active_transfers':
        return const ActiveTransfersResponseDto(items: []).toJson();
      case 'update_display_name':
        return DisplayNameUpdatedResponseDto(
          displayName: req['display_name']?.toString() ?? displayName,
        ).toJson();
      case 'revoke_peer_trust':
        final revPid = req['peer_device_id']?.toString() ?? '';
        for (final p in peers) {
          if (p['device_id'] == revPid) {
            p['revoked'] = true;
          }
        }
        return const PeerRevokedResponseDto().toJson();
      case 'delete_trusted_peer':
        final delPid = req['peer_device_id']?.toString() ?? '';
        peers.removeWhere((p) => p['device_id'] == delPid);
        contracts.removeWhere((c) =>
            c['source_device_id'] == delPid || c['target_device_id'] == delPid);
        receivedDestinations.removeWhere((d) => d['source_device_id'] == delPid);
        return PeerDeletedResponseDto(peerDeviceId: delPid).toJson();
      case 'cancel_pairing_session_v2':
        return const PairingSessionCancelledResponseDto().toJson();
      case 'start_pairing_session_v2':
        return PairingOfferV2ResponseDto(
          PairingOfferV2Dto(
            version: 2,
            deviceId: deviceId,
            displayName: displayName,
            endpointAddr:
                req['endpoint_addr']?.toString() ?? peerListenAddr,
            certFingerprintBlake3: certFingerprint,
            pairingToken: 'tok_fake_v2_session_1234',
            expiresAt: '2026-12-01T15:00:00Z',
          ),
        ).toJson();
      case 'set_ephemeral_peer_endpoint':
        return EphemeralPeerEndpointUpdatedResponseDto(
          peerDeviceId: req['peer_device_id']?.toString() ?? '',
          endpointAddr: req['endpoint_addr']?.toString() ?? '',
        ).toJson();
      case 'clear_ephemeral_peer_endpoints':
        return const EphemeralPeerEndpointsClearedResponseDto(clearedCount: 1)
            .toJson();
      case 'list_ephemeral_peer_endpoints':
        return const EphemeralPeerEndpointsResponseDto(items: []).toJson();
      case 'get_or_create_direct_link_credentials':
      case 'rotate_direct_link_credentials':
        return const DirectLinkCredentialsResponseDto(
          ssid: 'DIRECT-OR-A1B2C3D4',
          passphrase: 'TestDirectPass123456',
        ).toJson();
      case 'save_peer_direct_credentials':
        return PeerDirectCredentialsSavedResponseDto(
          peerDeviceId: req['peer_device_id']?.toString() ?? '',
        ).toJson();
      case 'get_peer_direct_credentials':
        return PeerDirectCredentialsResponseDto(
          peerDeviceId: req['peer_device_id']?.toString() ?? '',
          credentials: null,
        ).toJson();
      case 'list_peer_direct_credential_ids':
        return const PeerDirectCredentialIdsResponseDto(items: []).toJson();
      case 'query_sync_feed':
        final beforeSeq = (req['before_seq'] as num?)?.toInt();
        final limit = (req['limit'] as num?)?.toInt() ?? 30;
        final filter = req['filter']?.toString() ?? 'all';
        final sorted = List<Map<String, dynamic>>.from(syncFeedEvents)
          ..sort((a, b) =>
              ((b['seq_no'] as num?)?.toInt() ?? 0)
                  .compareTo((a['seq_no'] as num?)?.toInt() ?? 0));
        final openAttentionCount =
            sorted.where((e) => e['action_state'] == 'open').length;
        final filtered = sorted.where((e) {
          final seq = (e['seq_no'] as num?)?.toInt() ?? 0;
          if (beforeSeq != null && seq >= beforeSeq) return false;
          if (filter == 'needs_attention') return e['action_state'] == 'open';
          if (filter == 'incoming') return e['direction'] == 'incoming';
          if (filter == 'outgoing') return e['direction'] == 'outgoing';
          return true;
        }).toList();
        final hasMore = filtered.length > limit;
        final page = filtered.take(limit).toList();
        final nextBefore =
            hasMore && page.isNotEmpty ? (page.last['seq_no'] as num?)?.toInt() : null;
        return {
          'status': 'sync_feed_page',
          'items': page,
          'next_before_seq': nextBefore,
          'has_more': hasMore,
          'open_attention_count': openAttentionCount,
        };
      case 'dismiss_feed_event':
        final eventId = req['event_id']?.toString() ?? '';
        Map<String, dynamic>? updated;
        for (final e in syncFeedEvents) {
          if (e['event_id'] == eventId) {
            e['action_state'] = 'dismissed';
            updated = Map<String, dynamic>.from(e);
            break;
          }
        }
        updated ??= {
          'seq_no': 1,
          'event_id': eventId,
          'event_kind': 'transfer_error',
          'direction': 'outgoing',
          'severity': 'error',
          'action_state': 'dismissed',
          'title': 'Dismissed',
          'payload_json': '{}',
          'created_at': '2026-12-01T10:00:00Z',
          'updated_at': '2026-12-01T10:01:00Z',
        };
        return {'status': 'sync_feed_event_updated', ...updated};
      case 'set_peer_alias':
        final pid = req['peer_device_id']?.toString() ?? '';
        final rawAlias = req['alias']?.toString().trim();
        final nextAlias =
            (rawAlias != null && rawAlias.isNotEmpty) ? rawAlias : null;
        Map<String, dynamic>? matchedPeer;
        for (final p in peers) {
          if (p['device_id'] == pid) {
            p['local_alias'] = nextAlias;
            matchedPeer = normalizeTestPeerJson(p);
            break;
          }
        }
        matchedPeer ??= normalizeTestPeerJson({
          'device_id': pid,
          'display_name': 'Peer',
          'local_alias': nextAlias,
          'cert_fingerprint_blake3': '0' * 64,
        });
        return {
          'status': 'peer_alias_updated',
          'peer': matchedPeer,
          'affected_contract_ids': affectedAliasContractIds,
        };
      case 'announce_direct_presence':
        return DirectPresenceAnnouncedResponseDto(
          targetAddr:
              '${req['target_host_ip']}:${req['discovery_port'] ?? 42024}',
        ).toJson();
      case 'export_database_backup':
        final incHist = req['include_history'] == true;
        final pass = req['passphrase']?.toString();
        final outPath = req['output_path']?.toString();
        final envelope = {
          'format_version': 1,
          'exported_at': '2026-12-06T12:00:00Z',
          'core_version': '0.4.2',
          'include_history': incHist,
          'encrypted': pass != null && pass.trim().isNotEmpty,
          'device_display_name': displayName,
          'trusted_peers_count': peers.length,
          'contracts_count': contracts.length,
          'history_entries_count': incHist ? archiveEntriesCount : 0,
          'payload': {
            'device_id': deviceId,
            'display_name': displayName,
            'peers': peers,
            'contracts': contracts,
            if (incHist) 'archive_entries_count': archiveEntriesCount,
          },
        };
        final encoded = jsonEncode(envelope);
        if (outPath != null && outPath.trim().isNotEmpty) {
          File(outPath).writeAsStringSync(encoded);
        }
        return DatabaseBackupExportedResponseDto(
          backupJson: (outPath != null && outPath.trim().isNotEmpty) ? '' : encoded,
          outputPath: outPath,
          includeHistory: incHist,
          encrypted: pass != null && pass.trim().isNotEmpty,
          trustedPeersCount: peers.length,
          contractsCount: contracts.length,
          historyEntriesCount: incHist ? archiveEntriesCount : 0,
        ).toJson();
      case 'import_database_backup':
        final inPath = req['input_path']?.toString();
        final rawJson = (inPath != null && inPath.trim().isNotEmpty)
            ? File(inPath).readAsStringSync()
            : (req['backup_json']?.toString() ?? '{}');
        final parsed = jsonDecode(rawJson) as Map<String, dynamic>;
        final payload = parsed['payload'] as Map<String, dynamic>? ?? const {};
        if (payload['display_name'] != null) {
          displayName = payload['display_name'].toString();
        }
        if (payload['device_id'] != null) {
          deviceId = payload['device_id'].toString();
        }
        if (payload['peers'] is List) {
          peers
            ..clear()
            ..addAll((payload['peers'] as List).cast<Map<String, dynamic>>());
        }
        if (payload['contracts'] is List) {
          contracts
            ..clear()
            ..addAll((payload['contracts'] as List).cast<Map<String, dynamic>>());
        }
        return DatabaseBackupImportedResponseDto(
          deviceId: deviceId,
          displayName: displayName,
          includeHistory: parsed['include_history'] == true,
          trustedPeersCount: peers.length,
          contractsCount: contracts.length,
          historyEntriesCount: (parsed['history_entries_count'] as num?)?.toInt() ?? 0,
        ).toJson();
      case 'get_scheduler_status':
        return SchedulerStatusResponseDto(
          config: schedulerConfig,
          summary: SchedulerStatusSummaryDto(
            autoSyncEnabled: schedulerConfig.autoSyncEnabled,
            activeSyncCount: 0,
            watcherActiveCollections: 0,
          ),
          peerReachability: peerReachabilitySnapshots,
        ).toJson();
      case 'update_scheduler_config':
        if (req['config'] is Map) {
          schedulerConfig = SchedulerConfigDto.fromJson(
            Map<String, dynamic>.from(req['config'] as Map),
          );
        }
        return SchedulerStatusResponseDto(
          config: schedulerConfig,
          summary: SchedulerStatusSummaryDto(
            autoSyncEnabled: schedulerConfig.autoSyncEnabled,
            activeSyncCount: 0,
            watcherActiveCollections: 0,
          ),
          peerReachability: peerReachabilitySnapshots,
        ).toJson();
      case 'trigger_sync_now':
        return SyncTriggeredResponseDto(
          contractId: req['contract_id']?.toString() ?? '',
          alreadyRunning: false,
        ).toJson();
      case 'trigger_sync_all':
        final outgoingIds = contracts
            .where((c) =>
                c['source_device_id'] == deviceId && c['state'] == 'active')
            .map((c) => c['contract_id']?.toString() ?? '')
            .where((id) => id.isNotEmpty)
            .toList();
        return SyncAllTriggeredResponseDto(contractIds: outgoingIds).toJson();
      case 'notify_network_state':
      case 'set_app_foreground':
      case 'notify_source_hint':
        return const SchedulerAcknowledgedResponseDto().toJson();
      default:
        return {'status': 'ok'};
    }
  }

  static TargetPlatformDto _parsePlatform(String raw) {
    for (final v in TargetPlatformDto.values) {
      if (v.wireValue == raw) return v;
    }
    return TargetPlatformDto.ubuntu;
  }
}
