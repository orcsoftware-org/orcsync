import 'dart:convert';

import 'generated/wire_models.g.dart';

/// Extracts the fallback directory / policy template string from a [RoutingRuleDto].
String fallbackTemplateOf(RoutingRuleDto rule) {
  return switch (rule.missingMetadataPolicy) {
    MissingMetadataPolicyRouteToFallbackDirDto(:final value) => value,
    MissingMetadataPolicyUseFallbackFieldDto(:final value) => value,
    MissingMetadataPolicyDeferWithReasonDto(:final value) => value,
    MissingMetadataPolicyRejectWithReasonDto(:final value) => value,
  };
}

extension DefaultDestinationRootResponseDtoX
    on DefaultDestinationRootResponseDto {
  String? get trimmedDestinationRoot {
    final raw = destinationRoot?.trim();
    return (raw != null && raw.isNotEmpty) ? raw : null;
  }
}

extension TrustedPeerRecordDtoX on TrustedPeerRecordDto {
  bool get hasCustomAlias =>
      localAlias != null && localAlias!.trim().isNotEmpty;

  String get safeDisplayName =>
      displayName.isEmpty ? 'Unnamed Device' : displayName;

  String get effectiveDisplayName =>
      hasCustomAlias ? localAlias!.trim() : safeDisplayName;
}

extension PeerDiscoveryBeaconDtoX on PeerDiscoveryBeaconDto {
  String get safeDisplayName =>
      displayName.isEmpty ? 'ORCSync Device' : displayName;
}

extension SourceCollectionOverviewDtoX on SourceCollectionOverviewDto {
  String get safeLabel => label.isEmpty ? 'Folder' : label;

  String get shortLocation {
    final p = localPath ?? '';
    if (p.isEmpty) {
      return adapterKind == 'android_saf' ? 'Android folder' : 'Local folder';
    }
    if (p.startsWith('content://')) {
      final decoded = Uri.decodeFull(p);
      final idx = decoded.lastIndexOf(':');
      if (idx >= 0 && idx + 1 < decoded.length) {
        return decoded.substring(idx + 1);
      }
      return 'Android folder';
    }
    final parts = p.split('/').where((s) => s.isNotEmpty).toList();
    if (parts.length <= 2) return p;
    return '…/${parts[parts.length - 2]}/${parts.last}';
  }
}

extension IndexedFileRecordDtoX on IndexedFileRecordDto {
  String get filename => fileName;
  int get sizeBytes => byteLen;
  bool get hasDigest => contentDigest != null;
}

extension ContractProgressSummaryDtoX on ContractProgressSummaryDto {
  int get failedCount => failedTerminalCount;
}

extension ActiveTransferSnapshotDtoX on ActiveTransferSnapshotDto {
  String get contractKey => contractId;
  bool get isUploading => direction == 'uploading';
  bool get isDownloading => direction == 'downloading';

  double? get progressFraction {
    if (batchBytesTotal > 0) {
      return (batchBytesTransferred / batchBytesTotal).clamp(0.0, 1.0);
    }
    if (batchFilesTotal > 0) {
      return (batchFilesDone / batchFilesTotal).clamp(0.0, 1.0);
    }
    return null;
  }
}

extension ArchiveEntryRecordDtoX on ArchiveEntryRecordDto {
  String get filename {
    final parts = routedRelativePath.split('/');
    return parts.isNotEmpty ? parts.last : routedRelativePath;
  }

  String get folderPath {
    final idx = routedRelativePath.lastIndexOf('/');
    return idx > 0 ? routedRelativePath.substring(0, idx) : '';
  }
}

extension MigrationJobSummaryDtoX on MigrationJobSummaryDto {
  bool get isActive =>
      status == MigrationJobStatusDto.validating ||
      status == MigrationJobStatusDto.migrating;

  double? get progressFraction {
    if (movableCount <= 0) return null;
    return (movedCount / movableCount).clamp(0.0, 1.0);
  }
}

extension ContractMigrationStatusSummaryDtoX
    on ContractMigrationStatusSummaryDto {
  bool get isActive =>
      syncState == 'validating' ||
      syncState == 'migrating' ||
      (job?.isActive ?? false);

  bool get isOutOfSync => syncState == 'out_of_sync';

  bool get hasMissing =>
      syncState == 'completed_with_missing' || ((job?.missingCount ?? 0) > 0);

  bool get needsAttention =>
      isActive || isOutOfSync || hasMissing || syncState == 'failed';
}

extension ContractRefreshRequestRecordDtoX on ContractRefreshRequestRecordDto {
  bool get isActive =>
      status == RefreshRequestStatusDto.queuedForPeer ||
      status == RefreshRequestStatusDto.requested ||
      status == RefreshRequestStatusDto.inProgress;
}

extension OrganizationPresetRecordDtoX on OrganizationPresetRecordDto {
  String get template => routingRule.template;
  String get calendarTimezone => routingRule.calendarTimezone;
  String get fallbackTemplate => fallbackTemplateOf(routingRule);
  Map<String, String> get categoryOverrides => routingRule.categoryOverrides;
}

extension SyncFeedEventRecordDtoX on SyncFeedEventRecordDto {
  bool get isOpen => actionState == SyncFeedActionStateDto.open;
  bool get isIncoming => direction == SyncFeedDirectionDto.incoming;
  bool get isOutgoing => direction == SyncFeedDirectionDto.outgoing;
  bool get isSystem => direction == SyncFeedDirectionDto.system;

  DateTime? get createdAtDateTime => DateTime.tryParse(createdAt)?.toLocal();

  Map<String, dynamic> get payload {
    try {
      final raw = jsonDecode(payloadJson);
      if (raw is Map) {
        return Map<String, dynamic>.from(raw);
      }
    } catch (_) {}
    return const {};
  }
}
