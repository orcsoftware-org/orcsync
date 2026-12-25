// GENERATED CODE - DO NOT MODIFY BY HAND.
// Source: spec/contracts/management.schema.json (ADR-0004)
// Regenerate via: make gen-contracts

// ignore_for_file: constant_identifier_names, non_constant_identifier_names

enum ArchiveEntryStateDto {
  active('active'),
  superseded('superseded'),
  missingAcknowledged('missing_acknowledged');

  final String wireValue;
  const ArchiveEntryStateDto(this.wireValue);

  static ArchiveEntryStateDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException('Unknown ArchiveEntryStateDto wire value: $raw');
  }
}

enum AvailabilityStateDto {
  available('available'),
  unavailable('unavailable'),
  permissionDenied('permission_denied'),
  disappeared('disappeared'),
  missed('missed');

  final String wireValue;
  const AvailabilityStateDto(this.wireValue);

  static AvailabilityStateDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException('Unknown AvailabilityStateDto wire value: $raw');
  }
}

enum CaseSensitivityDto {
  caseSensitive('case_sensitive'),
  caseInsensitivePreserving('case_insensitive_preserving'),
  caseInsensitive('case_insensitive');

  final String wireValue;
  const CaseSensitivityDto(this.wireValue);

  static CaseSensitivityDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException('Unknown CaseSensitivityDto wire value: $raw');
  }
}

enum CollisionPolicyDto {
  addTimestamp('add_timestamp'),
  renameAndReplace('rename_and_replace'),
  replace('replace');

  final String wireValue;
  const CollisionPolicyDto(this.wireValue);

  static CollisionPolicyDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException('Unknown CollisionPolicyDto wire value: $raw');
  }
}

enum ContractStateDto {
  proposed('proposed'),
  targetApproved('target_approved'),
  needsConfirmation('needs_confirmation'),
  active('active'),
  rejected('rejected'),
  expired('expired'),
  paused('paused'),
  revoked('revoked'),
  suspendedCapabilityLoss('suspended_capability_loss');

  final String wireValue;
  const ContractStateDto(this.wireValue);

  static ContractStateDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException('Unknown ContractStateDto wire value: $raw');
  }
}

enum DeliveryStateDto {
  pending('pending'),
  offered('offered'),
  transferring('transferring'),
  committed('committed'),
  deferredMetadata('deferred_metadata'),
  suspendedUserAction('suspended_user_action'),
  failedTerminal('failed_terminal'),
  skippedMissing('skipped_missing');

  final String wireValue;
  const DeliveryStateDto(this.wireValue);

  static DeliveryStateDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException('Unknown DeliveryStateDto wire value: $raw');
  }
}

enum DigestAlgorithmDto {
  blake3('blake3');

  final String wireValue;
  const DigestAlgorithmDto(this.wireValue);

  static DigestAlgorithmDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException('Unknown DigestAlgorithmDto wire value: $raw');
  }
}

enum DurabilityGuaranteeDto {
  atomicVisibility('atomic_visibility'),
  powerLossDurable('power_loss_durable'),
  readBackVerified('read_back_verified');

  final String wireValue;
  const DurabilityGuaranteeDto(this.wireValue);

  static DurabilityGuaranteeDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException('Unknown DurabilityGuaranteeDto wire value: $raw');
  }
}

enum ErrorCodeDto {
  unauthorized('unauthorized'),
  unsupportedCapability('unsupported_capability'),
  missingPermission('missing_permission'),
  unavailableSource('unavailable_source'),
  invalidMetadata('invalid_metadata'),
  sourceChanged('source_changed'),
  insufficientSpace('insufficient_space'),
  contractMismatch('contract_mismatch'),
  peerUnavailable('peer_unavailable'),
  integrityFailure('integrity_failure'),
  validationError('validation_error'),
  notFound('not_found'),
  conflict('conflict'),
  revoked('revoked'),
  cancelled('cancelled'),
  internalFailure('internal_failure');

  final String wireValue;
  const ErrorCodeDto(this.wireValue);

  static ErrorCodeDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException('Unknown ErrorCodeDto wire value: $raw');
  }
}

enum ErrorDispositionDto {
  retryable('retryable'),
  userActionRequired('user_action_required'),
  terminal('terminal');

  final String wireValue;
  const ErrorDispositionDto(this.wireValue);

  static ErrorDispositionDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException('Unknown ErrorDispositionDto wire value: $raw');
  }
}

enum MetadataProvenanceDto {
  filesystemMtime('filesystem_mtime'),
  filesystemCreated('filesystem_created'),
  exifCaptureTime('exif_capture_time'),
  exifCameraModel('exif_camera_model'),
  mediaContainerCreationTime('media_container_creation_time'),
  providerSupplied('provider_supplied'),
  configuredFallback('configured_fallback');

  final String wireValue;
  const MetadataProvenanceDto(this.wireValue);

  static MetadataProvenanceDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException('Unknown MetadataProvenanceDto wire value: $raw');
  }
}

enum MigrationItemClassificationDto {
  alreadyInPlace('already_in_place'),
  movable('movable'),
  missing('missing'),
  conflict('conflict'),
  unroutable('unroutable');

  final String wireValue;
  const MigrationItemClassificationDto(this.wireValue);

  static MigrationItemClassificationDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException(
      'Unknown MigrationItemClassificationDto wire value: $raw',
    );
  }
}

enum MigrationItemStateDto {
  planned('planned'),
  copying('copying'),
  verifiedAtTarget('verified_at_target'),
  ledgerUpdated('ledger_updated'),
  completed('completed'),
  skippedMissing('skipped_missing'),
  skippedUnroutable('skipped_unroutable'),
  failed('failed'),
  acknowledged('acknowledged');

  final String wireValue;
  const MigrationItemStateDto(this.wireValue);

  static MigrationItemStateDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException('Unknown MigrationItemStateDto wire value: $raw');
  }
}

enum MigrationJobStatusDto {
  validating('validating'),
  outOfSync('out_of_sync'),
  migrating('migrating'),
  completed('completed'),
  completedWithMissing('completed_with_missing'),
  failed('failed'),
  cancelled('cancelled'),
  superseded('superseded');

  final String wireValue;
  const MigrationJobStatusDto(this.wireValue);

  static MigrationJobStatusDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException('Unknown MigrationJobStatusDto wire value: $raw');
  }
}

enum NetworkTransportKindDto {
  none('none'),
  wifi('wifi'),
  ethernet('ethernet'),
  directLink('direct_link');

  final String wireValue;
  const NetworkTransportKindDto(this.wireValue);

  static NetworkTransportKindDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException('Unknown NetworkTransportKindDto wire value: $raw');
  }
}

enum PeerReachabilityStateDto {
  unknown('unknown'),
  onlineWifi('online_wifi'),
  onlineDirect('online_direct'),
  offline('offline'),
  authFailed('auth_failed');

  final String wireValue;
  const PeerReachabilityStateDto(this.wireValue);

  static PeerReachabilityStateDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException('Unknown PeerReachabilityStateDto wire value: $raw');
  }
}

enum PendingPairingModeDto {
  qrToken('qr_token'),
  lanSas('lan_sas');

  final String wireValue;
  const PendingPairingModeDto(this.wireValue);

  static PendingPairingModeDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException('Unknown PendingPairingModeDto wire value: $raw');
  }
}

enum PendingPairingStatusDto {
  pending('pending'),
  approved('approved'),
  rejected('rejected'),
  expired('expired');

  final String wireValue;
  const PendingPairingStatusDto(this.wireValue);

  static PendingPairingStatusDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException('Unknown PendingPairingStatusDto wire value: $raw');
  }
}

enum RefreshItemStateDto {
  pending('pending'),
  available('available'),
  transferring('transferring'),
  refreshed('refreshed'),
  missingOnSender('missing_on_sender'),
  modifiedOnSender('modified_on_sender'),
  failed('failed');

  final String wireValue;
  const RefreshItemStateDto(this.wireValue);

  static RefreshItemStateDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException('Unknown RefreshItemStateDto wire value: $raw');
  }
}

enum RefreshRequestStatusDto {
  queuedForPeer('queued_for_peer'),
  requested('requested'),
  inProgress('in_progress'),
  completed('completed'),
  completedPartial('completed_partial'),
  failed('failed'),
  rejected('rejected');

  final String wireValue;
  const RefreshRequestStatusDto(this.wireValue);

  static RefreshRequestStatusDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException('Unknown RefreshRequestStatusDto wire value: $raw');
  }
}

enum RenameHandlingPolicyDto {
  renameExisting('rename_existing'),
  createNewEntry('create_new_entry'),
  provenanceEventOnly('provenance_event_only');

  final String wireValue;
  const RenameHandlingPolicyDto(this.wireValue);

  static RenameHandlingPolicyDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException('Unknown RenameHandlingPolicyDto wire value: $raw');
  }
}

enum ScanOutcomeDto {
  complete('complete'),
  partial('partial'),
  unavailable('unavailable'),
  permissionDenied('permission_denied'),
  cancelled('cancelled');

  final String wireValue;
  const ScanOutcomeDto(this.wireValue);

  static ScanOutcomeDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException('Unknown ScanOutcomeDto wire value: $raw');
  }
}

enum SelectionStartModeDto {
  includeExisting('include_existing'),
  fromActivation('from_activation');

  final String wireValue;
  const SelectionStartModeDto(this.wireValue);

  static SelectionStartModeDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException('Unknown SelectionStartModeDto wire value: $raw');
  }
}

enum SyncFeedActionStateDto {
  none('none'),
  open('open'),
  resolved('resolved'),
  dismissed('dismissed');

  final String wireValue;
  const SyncFeedActionStateDto(this.wireValue);

  static SyncFeedActionStateDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException('Unknown SyncFeedActionStateDto wire value: $raw');
  }
}

enum SyncFeedDirectionDto {
  incoming('incoming'),
  outgoing('outgoing'),
  system('system');

  final String wireValue;
  const SyncFeedDirectionDto(this.wireValue);

  static SyncFeedDirectionDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException('Unknown SyncFeedDirectionDto wire value: $raw');
  }
}

enum SyncFeedFilterDto {
  all('all'),
  needsAttention('needs_attention'),
  incoming('incoming'),
  outgoing('outgoing');

  final String wireValue;
  const SyncFeedFilterDto(this.wireValue);

  static SyncFeedFilterDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException('Unknown SyncFeedFilterDto wire value: $raw');
  }
}

enum SyncFeedSeverityDto {
  info('info'),
  success('success'),
  warning('warning'),
  error('error');

  final String wireValue;
  const SyncFeedSeverityDto(this.wireValue);

  static SyncFeedSeverityDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException('Unknown SyncFeedSeverityDto wire value: $raw');
  }
}

enum SyncRunPhaseDto {
  idle('idle'),
  scanning('scanning'),
  uploading('uploading'),
  retrying('retrying'),
  waitingForWifi('waiting_for_wifi'),
  completed('completed'),
  failed('failed');

  final String wireValue;
  const SyncRunPhaseDto(this.wireValue);

  static SyncRunPhaseDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException('Unknown SyncRunPhaseDto wire value: $raw');
  }
}

enum TargetPlatformDto {
  ubuntu('ubuntu'),
  windows('windows'),
  macOs('mac_os'),
  android('android');

  final String wireValue;
  const TargetPlatformDto(this.wireValue);

  static TargetPlatformDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException('Unknown TargetPlatformDto wire value: $raw');
  }
}

enum UnicodeNormalizationPolicyDto {
  preserve('preserve'),
  nfc('nfc'),
  nfd('nfd');

  final String wireValue;
  const UnicodeNormalizationPolicyDto(this.wireValue);

  static UnicodeNormalizationPolicyDto fromWire(String raw) {
    for (final v in values) {
      if (v.wireValue == raw) return v;
    }
    throw FormatException(
      'Unknown UnicodeNormalizationPolicyDto wire value: $raw',
    );
  }
}

sealed class CoreEventPayloadDto {
  const CoreEventPayloadDto();
  String get type;
  Map<String, dynamic> toJson();

  factory CoreEventPayloadDto.fromJson(Map<String, dynamic> json) {
    final tag = json['type']?.toString();
    switch (tag) {
      case 'transfer_progress':
        return CoreEventPayloadTransferProgressDto.fromJson(json);
      case 'contract_sync_state_changed':
        return CoreEventPayloadContractSyncStateChangedDto.fromJson(json);
      case 'contracts_changed':
        return CoreEventPayloadContractsChangedDto.fromJson(json);
      case 'peers_changed':
        return CoreEventPayloadPeersChangedDto.fromJson(json);
      case 'peer_reachability_changed':
        return CoreEventPayloadPeerReachabilityChangedDto.fromJson(json);
      case 'sync_feed_updated':
        return CoreEventPayloadSyncFeedUpdatedDto.fromJson(json);
      case 'migration_progress':
        return CoreEventPayloadMigrationProgressDto.fromJson(json);
      case 'pairing_requests_changed':
        return CoreEventPayloadPairingRequestsChangedDto.fromJson(json);
      case 'collections_changed':
        return CoreEventPayloadCollectionsChangedDto.fromJson(json);
      case 'scheduler_state_changed':
        return CoreEventPayloadSchedulerStateChangedDto.fromJson(json);
      case 'power_requirement_changed':
        return CoreEventPayloadPowerRequirementChangedDto.fromJson(json);
      case 'resync_required':
        return CoreEventPayloadResyncRequiredDto.fromJson(json);
      case 'generic':
        return CoreEventPayloadGenericDto.fromJson(json);
      default:
        throw FormatException('Unknown CoreEventPayloadDto type: $tag');
    }
  }
}

final class CoreEventPayloadTransferProgressDto extends CoreEventPayloadDto {
  final List<ActiveTransferSnapshotDto> transfers;

  const CoreEventPayloadTransferProgressDto({required this.transfers});

  @override
  String get type => 'transfer_progress';

  factory CoreEventPayloadTransferProgressDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return CoreEventPayloadTransferProgressDto(
      transfers: (json['transfers'] as List<dynamic>)
          .map(
            (e) => ActiveTransferSnapshotDto.fromJson(
              Map<String, dynamic>.from(e as Map),
            ),
          )
          .toList(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'type': 'transfer_progress',
    'transfers': transfers.map((e) => e.toJson()).toList(),
  };
}

final class CoreEventPayloadContractSyncStateChangedDto
    extends CoreEventPayloadDto {
  final String contractId;
  final CoreErrorDto? error;
  final SyncRunPhaseDto phase;
  final int revision;
  final String statusText;

  const CoreEventPayloadContractSyncStateChangedDto({
    required this.contractId,
    this.error,
    required this.phase,
    required this.revision,
    required this.statusText,
  });

  @override
  String get type => 'contract_sync_state_changed';

  factory CoreEventPayloadContractSyncStateChangedDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return CoreEventPayloadContractSyncStateChangedDto(
      contractId: json['contract_id'].toString(),
      error: json['error'] == null
          ? null
          : CoreErrorDto.fromJson(
              Map<String, dynamic>.from(json['error'] as Map),
            ),
      phase: SyncRunPhaseDto.fromWire(json['phase'].toString()),
      revision: (json['revision'] as num).toInt(),
      statusText: json['status_text'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'type': 'contract_sync_state_changed',
    'contract_id': contractId,
    if (error != null) 'error': error?.toJson(),
    'phase': phase.wireValue,
    'revision': revision,
    'status_text': statusText,
  };
}

final class CoreEventPayloadContractsChangedDto extends CoreEventPayloadDto {
  final String? contractId;
  final String reason;

  const CoreEventPayloadContractsChangedDto({
    this.contractId,
    required this.reason,
  });

  @override
  String get type => 'contracts_changed';

  factory CoreEventPayloadContractsChangedDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return CoreEventPayloadContractsChangedDto(
      contractId: json['contract_id']?.toString(),
      reason: json['reason'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'type': 'contracts_changed',
    if (contractId != null) 'contract_id': contractId,
    'reason': reason,
  };
}

final class CoreEventPayloadPeersChangedDto extends CoreEventPayloadDto {
  final String? peerDeviceId;
  final String reason;

  const CoreEventPayloadPeersChangedDto({
    this.peerDeviceId,
    required this.reason,
  });

  @override
  String get type => 'peers_changed';

  factory CoreEventPayloadPeersChangedDto.fromJson(Map<String, dynamic> json) {
    return CoreEventPayloadPeersChangedDto(
      peerDeviceId: json['peer_device_id']?.toString(),
      reason: json['reason'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'type': 'peers_changed',
    if (peerDeviceId != null) 'peer_device_id': peerDeviceId,
    'reason': reason,
  };
}

final class CoreEventPayloadPeerReachabilityChangedDto
    extends CoreEventPayloadDto {
  final String? endpointAddr;
  final String? lastVerifiedAt;
  final String peerDeviceId;
  final PeerReachabilityStateDto reachability;

  const CoreEventPayloadPeerReachabilityChangedDto({
    this.endpointAddr,
    this.lastVerifiedAt,
    required this.peerDeviceId,
    required this.reachability,
  });

  @override
  String get type => 'peer_reachability_changed';

  factory CoreEventPayloadPeerReachabilityChangedDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return CoreEventPayloadPeerReachabilityChangedDto(
      endpointAddr: json['endpoint_addr']?.toString(),
      lastVerifiedAt: json['last_verified_at']?.toString(),
      peerDeviceId: json['peer_device_id'].toString(),
      reachability: PeerReachabilityStateDto.fromWire(
        json['reachability'].toString(),
      ),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'type': 'peer_reachability_changed',
    if (endpointAddr != null) 'endpoint_addr': endpointAddr,
    if (lastVerifiedAt != null) 'last_verified_at': lastVerifiedAt,
    'peer_device_id': peerDeviceId,
    'reachability': reachability.wireValue,
  };
}

final class CoreEventPayloadSyncFeedUpdatedDto extends CoreEventPayloadDto {
  final int? latestSeq;
  final int openAttentionCount;

  const CoreEventPayloadSyncFeedUpdatedDto({
    this.latestSeq,
    required this.openAttentionCount,
  });

  @override
  String get type => 'sync_feed_updated';

  factory CoreEventPayloadSyncFeedUpdatedDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return CoreEventPayloadSyncFeedUpdatedDto(
      latestSeq: (json['latest_seq'] as num?)?.toInt(),
      openAttentionCount: (json['open_attention_count'] as num).toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'type': 'sync_feed_updated',
    if (latestSeq != null) 'latest_seq': latestSeq,
    'open_attention_count': openAttentionCount,
  };
}

final class CoreEventPayloadMigrationProgressDto extends CoreEventPayloadDto {
  final String contractId;
  final ContractMigrationStatusSummaryDto summary;

  const CoreEventPayloadMigrationProgressDto({
    required this.contractId,
    required this.summary,
  });

  @override
  String get type => 'migration_progress';

  factory CoreEventPayloadMigrationProgressDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return CoreEventPayloadMigrationProgressDto(
      contractId: json['contract_id'].toString(),
      summary: ContractMigrationStatusSummaryDto.fromJson(
        Map<String, dynamic>.from(json['summary'] as Map),
      ),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'type': 'migration_progress',
    'contract_id': contractId,
    'summary': summary.toJson(),
  };
}

final class CoreEventPayloadPairingRequestsChangedDto
    extends CoreEventPayloadDto {
  final int pendingCount;

  const CoreEventPayloadPairingRequestsChangedDto({required this.pendingCount});

  @override
  String get type => 'pairing_requests_changed';

  factory CoreEventPayloadPairingRequestsChangedDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return CoreEventPayloadPairingRequestsChangedDto(
      pendingCount: (json['pending_count'] as num).toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'type': 'pairing_requests_changed',
    'pending_count': pendingCount,
  };
}

final class CoreEventPayloadCollectionsChangedDto extends CoreEventPayloadDto {
  final String? collectionId;
  final String reason;

  const CoreEventPayloadCollectionsChangedDto({
    this.collectionId,
    required this.reason,
  });

  @override
  String get type => 'collections_changed';

  factory CoreEventPayloadCollectionsChangedDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return CoreEventPayloadCollectionsChangedDto(
      collectionId: json['collection_id']?.toString(),
      reason: json['reason'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'type': 'collections_changed',
    if (collectionId != null) 'collection_id': collectionId,
    'reason': reason,
  };
}

final class CoreEventPayloadSchedulerStateChangedDto
    extends CoreEventPayloadDto {
  final SchedulerStatusSummaryDto status;

  const CoreEventPayloadSchedulerStateChangedDto({required this.status});

  @override
  String get type => 'scheduler_state_changed';

  factory CoreEventPayloadSchedulerStateChangedDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return CoreEventPayloadSchedulerStateChangedDto(
      status: SchedulerStatusSummaryDto.fromJson(
        Map<String, dynamic>.from(json['status'] as Map),
      ),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'type': 'scheduler_state_changed',
    'status': status.toJson(),
  };
}

final class CoreEventPayloadPowerRequirementChangedDto
    extends CoreEventPayloadDto {
  final bool highPower;
  final bool keepAlive;
  final String statusText;

  const CoreEventPayloadPowerRequirementChangedDto({
    required this.highPower,
    required this.keepAlive,
    required this.statusText,
  });

  @override
  String get type => 'power_requirement_changed';

  factory CoreEventPayloadPowerRequirementChangedDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return CoreEventPayloadPowerRequirementChangedDto(
      highPower: json['high_power'] as bool,
      keepAlive: json['keep_alive'] as bool,
      statusText: json['status_text'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'type': 'power_requirement_changed',
    'high_power': highPower,
    'keep_alive': keepAlive,
    'status_text': statusText,
  };
}

final class CoreEventPayloadResyncRequiredDto extends CoreEventPayloadDto {
  final String reason;

  const CoreEventPayloadResyncRequiredDto({required this.reason});

  @override
  String get type => 'resync_required';

  factory CoreEventPayloadResyncRequiredDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return CoreEventPayloadResyncRequiredDto(reason: json['reason'].toString());
  }

  @override
  Map<String, dynamic> toJson() => {
    'type': 'resync_required',
    'reason': reason,
  };
}

final class CoreEventPayloadGenericDto extends CoreEventPayloadDto {
  final String detail;

  const CoreEventPayloadGenericDto({required this.detail});

  @override
  String get type => 'generic';

  factory CoreEventPayloadGenericDto.fromJson(Map<String, dynamic> json) {
    return CoreEventPayloadGenericDto(detail: json['detail'].toString());
  }

  @override
  Map<String, dynamic> toJson() => {'type': 'generic', 'detail': detail};
}

sealed class MissingMetadataPolicyDto {
  const MissingMetadataPolicyDto();
  String get policy;
  Map<String, dynamic> toJson();

  factory MissingMetadataPolicyDto.fromJson(Map<String, dynamic> json) {
    final tag = json['policy']?.toString();
    switch (tag) {
      case 'use_fallback_field':
        return MissingMetadataPolicyUseFallbackFieldDto.fromJson(json);
      case 'route_to_fallback_dir':
        return MissingMetadataPolicyRouteToFallbackDirDto.fromJson(json);
      case 'defer_with_reason':
        return MissingMetadataPolicyDeferWithReasonDto.fromJson(json);
      case 'reject_with_reason':
        return MissingMetadataPolicyRejectWithReasonDto.fromJson(json);
      default:
        throw FormatException('Unknown MissingMetadataPolicyDto policy: $tag');
    }
  }
}

final class MissingMetadataPolicyUseFallbackFieldDto
    extends MissingMetadataPolicyDto {
  final String value;

  const MissingMetadataPolicyUseFallbackFieldDto({required this.value});

  @override
  String get policy => 'use_fallback_field';

  factory MissingMetadataPolicyUseFallbackFieldDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return MissingMetadataPolicyUseFallbackFieldDto(
      value: json['value'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'policy': 'use_fallback_field',
    'value': value,
  };
}

final class MissingMetadataPolicyRouteToFallbackDirDto
    extends MissingMetadataPolicyDto {
  final String value;

  const MissingMetadataPolicyRouteToFallbackDirDto({required this.value});

  @override
  String get policy => 'route_to_fallback_dir';

  factory MissingMetadataPolicyRouteToFallbackDirDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return MissingMetadataPolicyRouteToFallbackDirDto(
      value: json['value'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'policy': 'route_to_fallback_dir',
    'value': value,
  };
}

final class MissingMetadataPolicyDeferWithReasonDto
    extends MissingMetadataPolicyDto {
  final String value;

  const MissingMetadataPolicyDeferWithReasonDto({required this.value});

  @override
  String get policy => 'defer_with_reason';

  factory MissingMetadataPolicyDeferWithReasonDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return MissingMetadataPolicyDeferWithReasonDto(
      value: json['value'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'policy': 'defer_with_reason',
    'value': value,
  };
}

final class MissingMetadataPolicyRejectWithReasonDto
    extends MissingMetadataPolicyDto {
  final String value;

  const MissingMetadataPolicyRejectWithReasonDto({required this.value});

  @override
  String get policy => 'reject_with_reason';

  factory MissingMetadataPolicyRejectWithReasonDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return MissingMetadataPolicyRejectWithReasonDto(
      value: json['value'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'policy': 'reject_with_reason',
    'value': value,
  };
}

sealed class NaiveTimestampPolicyDto {
  const NaiveTimestampPolicyDto();
  String get policy;
  Map<String, dynamic> toJson();

  factory NaiveTimestampPolicyDto.fromJson(Map<String, dynamic> json) {
    final tag = json['policy']?.toString();
    switch (tag) {
      case 'assume_utc':
        return NaiveTimestampPolicyAssumeUtcDto.fromJson(json);
      case 'assume_timezone':
        return NaiveTimestampPolicyAssumeTimezoneDto.fromJson(json);
      case 'treat_as_missing':
        return NaiveTimestampPolicyTreatAsMissingDto.fromJson(json);
      default:
        throw FormatException('Unknown NaiveTimestampPolicyDto policy: $tag');
    }
  }
}

final class NaiveTimestampPolicyAssumeUtcDto extends NaiveTimestampPolicyDto {
  const NaiveTimestampPolicyAssumeUtcDto();

  @override
  String get policy => 'assume_utc';

  factory NaiveTimestampPolicyAssumeUtcDto.fromJson(Map<String, dynamic> json) {
    return const NaiveTimestampPolicyAssumeUtcDto();
  }

  @override
  Map<String, dynamic> toJson() => {'policy': 'assume_utc'};
}

final class NaiveTimestampPolicyAssumeTimezoneDto
    extends NaiveTimestampPolicyDto {
  final String zone;

  const NaiveTimestampPolicyAssumeTimezoneDto({required this.zone});

  @override
  String get policy => 'assume_timezone';

  factory NaiveTimestampPolicyAssumeTimezoneDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return NaiveTimestampPolicyAssumeTimezoneDto(zone: json['zone'].toString());
  }

  @override
  Map<String, dynamic> toJson() => {'policy': 'assume_timezone', 'zone': zone};
}

final class NaiveTimestampPolicyTreatAsMissingDto
    extends NaiveTimestampPolicyDto {
  const NaiveTimestampPolicyTreatAsMissingDto();

  @override
  String get policy => 'treat_as_missing';

  factory NaiveTimestampPolicyTreatAsMissingDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return const NaiveTimestampPolicyTreatAsMissingDto();
  }

  @override
  Map<String, dynamic> toJson() => {'policy': 'treat_as_missing'};
}

sealed class PreservedTimestampDto {
  const PreservedTimestampDto();
  String get kind;
  Map<String, dynamic> toJson();

  factory PreservedTimestampDto.fromJson(Map<String, dynamic> json) {
    final tag = json['kind']?.toString();
    switch (tag) {
      case 'with_offset':
        return PreservedTimestampWithOffsetDto.fromJson(json);
      case 'naive_iso':
        return PreservedTimestampNaiveIsoDto.fromJson(json);
      default:
        throw FormatException('Unknown PreservedTimestampDto kind: $tag');
    }
  }
}

final class PreservedTimestampWithOffsetDto extends PreservedTimestampDto {
  final String value;

  const PreservedTimestampWithOffsetDto({required this.value});

  @override
  String get kind => 'with_offset';

  factory PreservedTimestampWithOffsetDto.fromJson(Map<String, dynamic> json) {
    return PreservedTimestampWithOffsetDto(value: json['value'].toString());
  }

  @override
  Map<String, dynamic> toJson() => {'kind': 'with_offset', 'value': value};
}

final class PreservedTimestampNaiveIsoDto extends PreservedTimestampDto {
  final String value;

  const PreservedTimestampNaiveIsoDto({required this.value});

  @override
  String get kind => 'naive_iso';

  factory PreservedTimestampNaiveIsoDto.fromJson(Map<String, dynamic> json) {
    return PreservedTimestampNaiveIsoDto(value: json['value'].toString());
  }

  @override
  Map<String, dynamic> toJson() => {'kind': 'naive_iso', 'value': value};
}

sealed class RoutingDecisionDto {
  const RoutingDecisionDto();
  String get outcome;
  Map<String, dynamic> toJson();

  factory RoutingDecisionDto.fromJson(Map<String, dynamic> json) {
    final tag = json['outcome']?.toString();
    switch (tag) {
      case 'routed':
        return RoutingDecisionRoutedDto.fromJson(json);
      case 'deferred':
        return RoutingDecisionDeferredDto.fromJson(json);
      case 'rejected':
        return RoutingDecisionRejectedDto.fromJson(json);
      default:
        throw FormatException('Unknown RoutingDecisionDto outcome: $tag');
    }
  }
}

final class RoutingDecisionRoutedDto extends RoutingDecisionDto {
  final String explanation;
  final String routedRelativePath;
  final String? selectedTimestampField;
  final bool usedFallback;

  const RoutingDecisionRoutedDto({
    required this.explanation,
    required this.routedRelativePath,
    this.selectedTimestampField,
    required this.usedFallback,
  });

  @override
  String get outcome => 'routed';

  factory RoutingDecisionRoutedDto.fromJson(Map<String, dynamic> json) {
    return RoutingDecisionRoutedDto(
      explanation: json['explanation'].toString(),
      routedRelativePath: json['routed_relative_path'].toString(),
      selectedTimestampField: json['selected_timestamp_field']?.toString(),
      usedFallback: json['used_fallback'] as bool,
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'outcome': 'routed',
    'explanation': explanation,
    'routed_relative_path': routedRelativePath,
    if (selectedTimestampField != null)
      'selected_timestamp_field': selectedTimestampField,
    'used_fallback': usedFallback,
  };
}

final class RoutingDecisionDeferredDto extends RoutingDecisionDto {
  final String reason;

  const RoutingDecisionDeferredDto({required this.reason});

  @override
  String get outcome => 'deferred';

  factory RoutingDecisionDeferredDto.fromJson(Map<String, dynamic> json) {
    return RoutingDecisionDeferredDto(reason: json['reason'].toString());
  }

  @override
  Map<String, dynamic> toJson() => {'outcome': 'deferred', 'reason': reason};
}

final class RoutingDecisionRejectedDto extends RoutingDecisionDto {
  final String reason;

  const RoutingDecisionRejectedDto({required this.reason});

  @override
  String get outcome => 'rejected';

  factory RoutingDecisionRejectedDto.fromJson(Map<String, dynamic> json) {
    return RoutingDecisionRejectedDto(reason: json['reason'].toString());
  }

  @override
  Map<String, dynamic> toJson() => {'outcome': 'rejected', 'reason': reason};
}

final class ActiveTransferSnapshotDto {
  final int batchBytesTotal;
  final int batchBytesTransferred;
  final int batchFilesDone;
  final int batchFilesTotal;
  final int bytesPerSec;
  final String contractId;
  final int contractRevision;
  final int currentFileByteLen;
  final int currentFileBytesTransferred;
  final String? currentFileName;
  final String direction;
  final String peerDeviceId;
  final String phase;
  final String startedAt;
  final String updatedAt;

  const ActiveTransferSnapshotDto({
    required this.batchBytesTotal,
    required this.batchBytesTransferred,
    required this.batchFilesDone,
    required this.batchFilesTotal,
    required this.bytesPerSec,
    required this.contractId,
    required this.contractRevision,
    required this.currentFileByteLen,
    required this.currentFileBytesTransferred,
    this.currentFileName,
    required this.direction,
    required this.peerDeviceId,
    required this.phase,
    required this.startedAt,
    required this.updatedAt,
  });

  factory ActiveTransferSnapshotDto.fromJson(Map<String, dynamic> json) {
    return ActiveTransferSnapshotDto(
      batchBytesTotal: (json['batch_bytes_total'] as num).toInt(),
      batchBytesTransferred: (json['batch_bytes_transferred'] as num).toInt(),
      batchFilesDone: (json['batch_files_done'] as num).toInt(),
      batchFilesTotal: (json['batch_files_total'] as num).toInt(),
      bytesPerSec: (json['bytes_per_sec'] as num).toInt(),
      contractId: json['contract_id'].toString(),
      contractRevision: (json['contract_revision'] as num).toInt(),
      currentFileByteLen: (json['current_file_byte_len'] as num).toInt(),
      currentFileBytesTransferred:
          (json['current_file_bytes_transferred'] as num).toInt(),
      currentFileName: json['current_file_name']?.toString(),
      direction: json['direction'].toString(),
      peerDeviceId: json['peer_device_id'].toString(),
      phase: json['phase'].toString(),
      startedAt: json['started_at'].toString(),
      updatedAt: json['updated_at'].toString(),
    );
  }

  Map<String, dynamic> toJson() => {
    'batch_bytes_total': batchBytesTotal,
    'batch_bytes_transferred': batchBytesTransferred,
    'batch_files_done': batchFilesDone,
    'batch_files_total': batchFilesTotal,
    'bytes_per_sec': bytesPerSec,
    'contract_id': contractId,
    'contract_revision': contractRevision,
    'current_file_byte_len': currentFileByteLen,
    'current_file_bytes_transferred': currentFileBytesTransferred,
    if (currentFileName != null) 'current_file_name': currentFileName,
    'direction': direction,
    'peer_device_id': peerDeviceId,
    'phase': phase,
    'started_at': startedAt,
    'updated_at': updatedAt,
  };
}

final class AgentDiagnosticsReportDto {
  final int activeContractsCount;
  final int archiveEntriesCount;
  final int? availableArchiveBytes;
  final String certFingerprintBlake3;
  final String coreVersion;
  final bool defaultDestinationIsAppPrivate;
  final bool defaultDestinationIsConfigured;
  final String? defaultDestinationRoot;
  final String deviceId;
  final String displayName;
  final int maxSpoolBytes;
  final String observationLimitationNotice;
  final String? peerListenAddr;
  final TargetPlatformDto platform;
  final bool requireSafTargetsOnly;
  final SchedulePolicyDto schedulePolicy;
  final int totalSpoolBytes;
  final int trustedPeersCount;
  final int watcherActiveCollections;

  const AgentDiagnosticsReportDto({
    required this.activeContractsCount,
    required this.archiveEntriesCount,
    this.availableArchiveBytes,
    required this.certFingerprintBlake3,
    this.coreVersion = '0.4.4',
    this.defaultDestinationIsAppPrivate = false,
    this.defaultDestinationIsConfigured = false,
    this.defaultDestinationRoot,
    required this.deviceId,
    required this.displayName,
    required this.maxSpoolBytes,
    required this.observationLimitationNotice,
    this.peerListenAddr,
    required this.platform,
    this.requireSafTargetsOnly = false,
    required this.schedulePolicy,
    required this.totalSpoolBytes,
    required this.trustedPeersCount,
    this.watcherActiveCollections = 0,
  });

  factory AgentDiagnosticsReportDto.fromJson(Map<String, dynamic> json) {
    return AgentDiagnosticsReportDto(
      activeContractsCount: (json['active_contracts_count'] as num).toInt(),
      archiveEntriesCount: (json['archive_entries_count'] as num).toInt(),
      availableArchiveBytes: (json['available_archive_bytes'] as num?)?.toInt(),
      certFingerprintBlake3: json['cert_fingerprint_blake3'].toString(),
      coreVersion: json['core_version'] == null
          ? '0.4.4'
          : json['core_version'].toString(),
      defaultDestinationIsAppPrivate:
          json['default_destination_is_app_private'] == null
          ? false
          : json['default_destination_is_app_private'] as bool,
      defaultDestinationIsConfigured:
          json['default_destination_is_configured'] == null
          ? false
          : json['default_destination_is_configured'] as bool,
      defaultDestinationRoot: json['default_destination_root']?.toString(),
      deviceId: json['device_id'].toString(),
      displayName: json['display_name'].toString(),
      maxSpoolBytes: (json['max_spool_bytes'] as num).toInt(),
      observationLimitationNotice: json['observation_limitation_notice']
          .toString(),
      peerListenAddr: json['peer_listen_addr']?.toString(),
      platform: TargetPlatformDto.fromWire(json['platform'].toString()),
      requireSafTargetsOnly: json['require_saf_targets_only'] == null
          ? false
          : json['require_saf_targets_only'] as bool,
      schedulePolicy: SchedulePolicyDto.fromJson(
        Map<String, dynamic>.from(json['schedule_policy'] as Map),
      ),
      totalSpoolBytes: (json['total_spool_bytes'] as num).toInt(),
      trustedPeersCount: (json['trusted_peers_count'] as num).toInt(),
      watcherActiveCollections: json['watcher_active_collections'] == null
          ? 0
          : (json['watcher_active_collections'] as num).toInt(),
    );
  }

  Map<String, dynamic> toJson() => {
    'active_contracts_count': activeContractsCount,
    'archive_entries_count': archiveEntriesCount,
    if (availableArchiveBytes != null)
      'available_archive_bytes': availableArchiveBytes,
    'cert_fingerprint_blake3': certFingerprintBlake3,
    'core_version': coreVersion,
    'default_destination_is_app_private': defaultDestinationIsAppPrivate,
    'default_destination_is_configured': defaultDestinationIsConfigured,
    if (defaultDestinationRoot != null)
      'default_destination_root': defaultDestinationRoot,
    'device_id': deviceId,
    'display_name': displayName,
    'max_spool_bytes': maxSpoolBytes,
    'observation_limitation_notice': observationLimitationNotice,
    if (peerListenAddr != null) 'peer_listen_addr': peerListenAddr,
    'platform': platform.wireValue,
    'require_saf_targets_only': requireSafTargetsOnly,
    'schedule_policy': schedulePolicy.toJson(),
    'total_spool_bytes': totalSpoolBytes,
    'trusted_peers_count': trustedPeersCount,
    'watcher_active_collections': watcherActiveCollections,
  };
}

final class ArchiveEntryRecordDto {
  final String archiveEntryId;
  final int byteLen;
  final String capturedVersionId;
  final String committedAt;
  final ContentDigestDto contentDigest;
  final ContentDigestDto contractDigest;
  final String contractId;
  final int contractRevision;
  final String deliveryId;
  final ArchiveEntryStateDto entryState;
  final String mappingId;
  final ExtractedMetadataDto metadata;
  final String? migratedAt;
  final String? missingAcknowledgedAt;
  final int? policySeq;
  final List<String> provenanceHops;
  final String recoveryRecordRef;
  final String? refreshedAt;
  final String routedRelativePath;
  final String sourceDeviceId;
  final String sourceRelativePath;
  final String storageRoot;
  final String? supersededByEntryId;

  const ArchiveEntryRecordDto({
    required this.archiveEntryId,
    required this.byteLen,
    required this.capturedVersionId,
    required this.committedAt,
    required this.contentDigest,
    required this.contractDigest,
    required this.contractId,
    required this.contractRevision,
    required this.deliveryId,
    this.entryState = ArchiveEntryStateDto.active,
    required this.mappingId,
    required this.metadata,
    this.migratedAt,
    this.missingAcknowledgedAt,
    this.policySeq,
    this.provenanceHops = const [],
    required this.recoveryRecordRef,
    this.refreshedAt,
    required this.routedRelativePath,
    required this.sourceDeviceId,
    required this.sourceRelativePath,
    this.storageRoot = '',
    this.supersededByEntryId,
  });

  factory ArchiveEntryRecordDto.fromJson(Map<String, dynamic> json) {
    return ArchiveEntryRecordDto(
      archiveEntryId: json['archive_entry_id'].toString(),
      byteLen: (json['byte_len'] as num).toInt(),
      capturedVersionId: json['captured_version_id'].toString(),
      committedAt: json['committed_at'].toString(),
      contentDigest: ContentDigestDto.fromJson(
        Map<String, dynamic>.from(json['content_digest'] as Map),
      ),
      contractDigest: ContentDigestDto.fromJson(
        Map<String, dynamic>.from(json['contract_digest'] as Map),
      ),
      contractId: json['contract_id'].toString(),
      contractRevision: (json['contract_revision'] as num).toInt(),
      deliveryId: json['delivery_id'].toString(),
      entryState: json['entry_state'] == null
          ? ArchiveEntryStateDto.active
          : ArchiveEntryStateDto.fromWire(json['entry_state'].toString()),
      mappingId: json['mapping_id'].toString(),
      metadata: ExtractedMetadataDto.fromJson(
        Map<String, dynamic>.from(json['metadata'] as Map),
      ),
      migratedAt: json['migrated_at']?.toString(),
      missingAcknowledgedAt: json['missing_acknowledged_at']?.toString(),
      policySeq: (json['policy_seq'] as num?)?.toInt(),
      provenanceHops: json['provenance_hops'] == null
          ? const []
          : (json['provenance_hops'] as List<dynamic>)
                .map((e) => e.toString())
                .toList(),
      recoveryRecordRef: json['recovery_record_ref'].toString(),
      refreshedAt: json['refreshed_at']?.toString(),
      routedRelativePath: json['routed_relative_path'].toString(),
      sourceDeviceId: json['source_device_id'].toString(),
      sourceRelativePath: json['source_relative_path'].toString(),
      storageRoot: json['storage_root'] == null
          ? ''
          : json['storage_root'].toString(),
      supersededByEntryId: json['superseded_by_entry_id']?.toString(),
    );
  }

  Map<String, dynamic> toJson() => {
    'archive_entry_id': archiveEntryId,
    'byte_len': byteLen,
    'captured_version_id': capturedVersionId,
    'committed_at': committedAt,
    'content_digest': contentDigest.toJson(),
    'contract_digest': contractDigest.toJson(),
    'contract_id': contractId,
    'contract_revision': contractRevision,
    'delivery_id': deliveryId,
    'entry_state': entryState.wireValue,
    'mapping_id': mappingId,
    'metadata': metadata.toJson(),
    if (migratedAt != null) 'migrated_at': migratedAt,
    if (missingAcknowledgedAt != null)
      'missing_acknowledged_at': missingAcknowledgedAt,
    if (policySeq != null) 'policy_seq': policySeq,
    'provenance_hops': provenanceHops.map((e) => e).toList(),
    'recovery_record_ref': recoveryRecordRef,
    if (refreshedAt != null) 'refreshed_at': refreshedAt,
    'routed_relative_path': routedRelativePath,
    'source_device_id': sourceDeviceId,
    'source_relative_path': sourceRelativePath,
    'storage_root': storageRoot,
    if (supersededByEntryId != null)
      'superseded_by_entry_id': supersededByEntryId,
  };
}

final class AuditEventRecordDto {
  final String action;
  final String actor;
  final String auditEventId;
  final String category;
  final String detailsJson;
  final String occurredAt;
  final int seqNo;

  const AuditEventRecordDto({
    required this.action,
    required this.actor,
    required this.auditEventId,
    required this.category,
    required this.detailsJson,
    required this.occurredAt,
    required this.seqNo,
  });

  factory AuditEventRecordDto.fromJson(Map<String, dynamic> json) {
    return AuditEventRecordDto(
      action: json['action'].toString(),
      actor: json['actor'].toString(),
      auditEventId: json['audit_event_id'].toString(),
      category: json['category'].toString(),
      detailsJson: json['details_json'].toString(),
      occurredAt: json['occurred_at'].toString(),
      seqNo: (json['seq_no'] as num).toInt(),
    );
  }

  Map<String, dynamic> toJson() => {
    'action': action,
    'actor': actor,
    'audit_event_id': auditEventId,
    'category': category,
    'details_json': detailsJson,
    'occurred_at': occurredAt,
    'seq_no': seqNo,
  };
}

final class AuthenticatedManagementEnvelopeDto {
  final String authToken;
  final ManagementRequestDto request;

  const AuthenticatedManagementEnvelopeDto({
    required this.authToken,
    required this.request,
  });

  factory AuthenticatedManagementEnvelopeDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return AuthenticatedManagementEnvelopeDto(
      authToken: json['auth_token'].toString(),
      request: ManagementRequestDto.fromJson(
        Map<String, dynamic>.from(json['request'] as Map),
      ),
    );
  }

  Map<String, dynamic> toJson() => {
    'auth_token': authToken,
    'request': request.toJson(),
  };
}

final class ContentDigestDto {
  final DigestAlgorithmDto algorithm;
  final String value;

  const ContentDigestDto({required this.algorithm, required this.value});

  factory ContentDigestDto.fromJson(Map<String, dynamic> json) {
    return ContentDigestDto(
      algorithm: DigestAlgorithmDto.fromWire(json['algorithm'].toString()),
      value: json['value'].toString(),
    );
  }

  Map<String, dynamic> toJson() => {
    'algorithm': algorithm.wireValue,
    'value': value,
  };
}

final class ContractDocumentDto {
  final String contractId;
  final String? expiresAt;
  final int protocolVersion;
  final int revision;
  final int schemaVersion;
  final String sourceDeviceId;
  final List<SourceMappingOfferDto> sourceMappings;
  final String targetDeviceId;
  final Map<String, TargetMappingTermsDto> targetTerms;

  const ContractDocumentDto({
    required this.contractId,
    this.expiresAt,
    required this.protocolVersion,
    required this.revision,
    required this.schemaVersion,
    required this.sourceDeviceId,
    required this.sourceMappings,
    required this.targetDeviceId,
    required this.targetTerms,
  });

  factory ContractDocumentDto.fromJson(Map<String, dynamic> json) {
    return ContractDocumentDto(
      contractId: json['contract_id'].toString(),
      expiresAt: json['expires_at']?.toString(),
      protocolVersion: (json['protocol_version'] as num).toInt(),
      revision: (json['revision'] as num).toInt(),
      schemaVersion: (json['schema_version'] as num).toInt(),
      sourceDeviceId: json['source_device_id'].toString(),
      sourceMappings: (json['source_mappings'] as List<dynamic>)
          .map(
            (e) => SourceMappingOfferDto.fromJson(
              Map<String, dynamic>.from(e as Map),
            ),
          )
          .toList(),
      targetDeviceId: json['target_device_id'].toString(),
      targetTerms: (json['target_terms'] as Map<String, dynamic>).map(
        (k, v) => MapEntry(
          k,
          TargetMappingTermsDto.fromJson(Map<String, dynamic>.from(v as Map)),
        ),
      ),
    );
  }

  Map<String, dynamic> toJson() => {
    'contract_id': contractId,
    if (expiresAt != null) 'expires_at': expiresAt,
    'protocol_version': protocolVersion,
    'revision': revision,
    'schema_version': schemaVersion,
    'source_device_id': sourceDeviceId,
    'source_mappings': sourceMappings.map((e) => e.toJson()).toList(),
    'target_device_id': targetDeviceId,
    'target_terms': targetTerms.map((k, v) => MapEntry(k, v.toJson())),
  };
}

final class ContractLocalRoutingPolicyRecordDto {
  final CollisionPolicyDto collisionPolicy;
  final String contractId;
  final String mappingId;
  final String? presetId;
  final RoutingRuleDto routingRule;
  final bool shareLayoutPreviewWithSender;
  final String updatedAt;

  const ContractLocalRoutingPolicyRecordDto({
    this.collisionPolicy = CollisionPolicyDto.replace,
    required this.contractId,
    required this.mappingId,
    this.presetId,
    required this.routingRule,
    required this.shareLayoutPreviewWithSender,
    required this.updatedAt,
  });

  factory ContractLocalRoutingPolicyRecordDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return ContractLocalRoutingPolicyRecordDto(
      collisionPolicy: json['collision_policy'] == null
          ? CollisionPolicyDto.replace
          : CollisionPolicyDto.fromWire(json['collision_policy'].toString()),
      contractId: json['contract_id'].toString(),
      mappingId: json['mapping_id'].toString(),
      presetId: json['preset_id']?.toString(),
      routingRule: RoutingRuleDto.fromJson(
        Map<String, dynamic>.from(json['routing_rule'] as Map),
      ),
      shareLayoutPreviewWithSender:
          json['share_layout_preview_with_sender'] as bool,
      updatedAt: json['updated_at'].toString(),
    );
  }

  Map<String, dynamic> toJson() => {
    'collision_policy': collisionPolicy.wireValue,
    'contract_id': contractId,
    'mapping_id': mappingId,
    if (presetId != null) 'preset_id': presetId,
    'routing_rule': routingRule.toJson(),
    'share_layout_preview_with_sender': shareLayoutPreviewWithSender,
    'updated_at': updatedAt,
  };
}

final class ContractMigrationStatusSummaryDto {
  final String contractId;
  final MigrationJobSummaryDto? job;
  final String syncState;

  const ContractMigrationStatusSummaryDto({
    required this.contractId,
    this.job,
    required this.syncState,
  });

  factory ContractMigrationStatusSummaryDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return ContractMigrationStatusSummaryDto(
      contractId: json['contract_id'].toString(),
      job: json['job'] == null
          ? null
          : MigrationJobSummaryDto.fromJson(
              Map<String, dynamic>.from(json['job'] as Map),
            ),
      syncState: json['sync_state'].toString(),
    );
  }

  Map<String, dynamic> toJson() => {
    'contract_id': contractId,
    if (job != null) 'job': job?.toJson(),
    'sync_state': syncState,
  };
}

final class ContractProgressSummaryDto {
  final int committedCount;
  final int contiguousAcknowledgedWatermarkSeq;
  final String contractId;
  final int contractRevision;
  final int failedTerminalCount;
  final int inFlightCount;
  final int pendingCount;
  final int suspendedUserActionCount;

  const ContractProgressSummaryDto({
    required this.committedCount,
    required this.contiguousAcknowledgedWatermarkSeq,
    required this.contractId,
    required this.contractRevision,
    required this.failedTerminalCount,
    required this.inFlightCount,
    required this.pendingCount,
    required this.suspendedUserActionCount,
  });

  factory ContractProgressSummaryDto.fromJson(Map<String, dynamic> json) {
    return ContractProgressSummaryDto(
      committedCount: (json['committed_count'] as num).toInt(),
      contiguousAcknowledgedWatermarkSeq:
          (json['contiguous_acknowledged_watermark_seq'] as num).toInt(),
      contractId: json['contract_id'].toString(),
      contractRevision: (json['contract_revision'] as num).toInt(),
      failedTerminalCount: (json['failed_terminal_count'] as num).toInt(),
      inFlightCount: (json['in_flight_count'] as num).toInt(),
      pendingCount: (json['pending_count'] as num).toInt(),
      suspendedUserActionCount: (json['suspended_user_action_count'] as num)
          .toInt(),
    );
  }

  Map<String, dynamic> toJson() => {
    'committed_count': committedCount,
    'contiguous_acknowledged_watermark_seq': contiguousAcknowledgedWatermarkSeq,
    'contract_id': contractId,
    'contract_revision': contractRevision,
    'failed_terminal_count': failedTerminalCount,
    'in_flight_count': inFlightCount,
    'pending_count': pendingCount,
    'suspended_user_action_count': suspendedUserActionCount,
  };
}

final class ContractRefreshItemRecordDto {
  final String archiveEntryId;
  final String? errorMessage;
  final int expectedByteLen;
  final ContentDigestDto expectedContentDigest;
  final String mappingId;
  final String originalDeliveryId;
  final String? refreshDeliveryId;
  final String refreshRequestId;
  final RefreshItemStateDto state;
  final String updatedAt;

  const ContractRefreshItemRecordDto({
    required this.archiveEntryId,
    this.errorMessage,
    required this.expectedByteLen,
    required this.expectedContentDigest,
    required this.mappingId,
    required this.originalDeliveryId,
    this.refreshDeliveryId,
    required this.refreshRequestId,
    required this.state,
    required this.updatedAt,
  });

  factory ContractRefreshItemRecordDto.fromJson(Map<String, dynamic> json) {
    return ContractRefreshItemRecordDto(
      archiveEntryId: json['archive_entry_id'].toString(),
      errorMessage: json['error_message']?.toString(),
      expectedByteLen: (json['expected_byte_len'] as num).toInt(),
      expectedContentDigest: ContentDigestDto.fromJson(
        Map<String, dynamic>.from(json['expected_content_digest'] as Map),
      ),
      mappingId: json['mapping_id'].toString(),
      originalDeliveryId: json['original_delivery_id'].toString(),
      refreshDeliveryId: json['refresh_delivery_id']?.toString(),
      refreshRequestId: json['refresh_request_id'].toString(),
      state: RefreshItemStateDto.fromWire(json['state'].toString()),
      updatedAt: json['updated_at'].toString(),
    );
  }

  Map<String, dynamic> toJson() => {
    'archive_entry_id': archiveEntryId,
    if (errorMessage != null) 'error_message': errorMessage,
    'expected_byte_len': expectedByteLen,
    'expected_content_digest': expectedContentDigest.toJson(),
    'mapping_id': mappingId,
    'original_delivery_id': originalDeliveryId,
    if (refreshDeliveryId != null) 'refresh_delivery_id': refreshDeliveryId,
    'refresh_request_id': refreshRequestId,
    'state': state.wireValue,
    'updated_at': updatedAt,
  };
}

final class ContractRefreshRequestRecordDto {
  final int availableOnSender;
  final String? completedAt;
  final String contractId;
  final int contractRevision;
  final String createdAt;
  final String direction;
  final String? lastError;
  final int modifiedOnSender;
  final String peerDeviceId;
  final String refreshRequestId;
  final int refreshedCount;
  final RefreshRequestStatusDto status;
  final int totalRequested;
  final int unavailableOnSender;
  final String updatedAt;

  const ContractRefreshRequestRecordDto({
    required this.availableOnSender,
    this.completedAt,
    required this.contractId,
    required this.contractRevision,
    required this.createdAt,
    required this.direction,
    this.lastError,
    required this.modifiedOnSender,
    required this.peerDeviceId,
    required this.refreshRequestId,
    required this.refreshedCount,
    required this.status,
    required this.totalRequested,
    required this.unavailableOnSender,
    required this.updatedAt,
  });

  factory ContractRefreshRequestRecordDto.fromJson(Map<String, dynamic> json) {
    return ContractRefreshRequestRecordDto(
      availableOnSender: (json['available_on_sender'] as num).toInt(),
      completedAt: json['completed_at']?.toString(),
      contractId: json['contract_id'].toString(),
      contractRevision: (json['contract_revision'] as num).toInt(),
      createdAt: json['created_at'].toString(),
      direction: json['direction'].toString(),
      lastError: json['last_error']?.toString(),
      modifiedOnSender: (json['modified_on_sender'] as num).toInt(),
      peerDeviceId: json['peer_device_id'].toString(),
      refreshRequestId: json['refresh_request_id'].toString(),
      refreshedCount: (json['refreshed_count'] as num).toInt(),
      status: RefreshRequestStatusDto.fromWire(json['status'].toString()),
      totalRequested: (json['total_requested'] as num).toInt(),
      unavailableOnSender: (json['unavailable_on_sender'] as num).toInt(),
      updatedAt: json['updated_at'].toString(),
    );
  }

  Map<String, dynamic> toJson() => {
    'available_on_sender': availableOnSender,
    if (completedAt != null) 'completed_at': completedAt,
    'contract_id': contractId,
    'contract_revision': contractRevision,
    'created_at': createdAt,
    'direction': direction,
    if (lastError != null) 'last_error': lastError,
    'modified_on_sender': modifiedOnSender,
    'peer_device_id': peerDeviceId,
    'refresh_request_id': refreshRequestId,
    'refreshed_count': refreshedCount,
    'status': status.wireValue,
    'total_requested': totalRequested,
    'unavailable_on_sender': unavailableOnSender,
    'updated_at': updatedAt,
  };
}

final class ContractRefreshStatusSummaryDto {
  final String contractId;
  final List<ContractRefreshItemRecordDto> items;
  final bool refreshEligible;
  final ContractRefreshRequestRecordDto? request;

  const ContractRefreshStatusSummaryDto({
    required this.contractId,
    this.items = const [],
    required this.refreshEligible,
    this.request,
  });

  factory ContractRefreshStatusSummaryDto.fromJson(Map<String, dynamic> json) {
    return ContractRefreshStatusSummaryDto(
      contractId: json['contract_id'].toString(),
      items: json['items'] == null
          ? const []
          : (json['items'] as List<dynamic>)
                .map(
                  (e) => ContractRefreshItemRecordDto.fromJson(
                    Map<String, dynamic>.from(e as Map),
                  ),
                )
                .toList(),
      refreshEligible: json['refresh_eligible'] as bool,
      request: json['request'] == null
          ? null
          : ContractRefreshRequestRecordDto.fromJson(
              Map<String, dynamic>.from(json['request'] as Map),
            ),
    );
  }

  Map<String, dynamic> toJson() => {
    'contract_id': contractId,
    'items': items.map((e) => e.toJson()).toList(),
    'refresh_eligible': refreshEligible,
    if (request != null) 'request': request?.toJson(),
  };
}

final class CoreErrorDto {
  final ErrorCodeDto code;
  final ErrorDispositionDto disposition;
  final String message;

  const CoreErrorDto({
    required this.code,
    required this.disposition,
    required this.message,
  });

  factory CoreErrorDto.fromJson(Map<String, dynamic> json) {
    return CoreErrorDto(
      code: ErrorCodeDto.fromWire(json['code'].toString()),
      disposition: ErrorDispositionDto.fromWire(json['disposition'].toString()),
      message: json['message'].toString(),
    );
  }

  Map<String, dynamic> toJson() => {
    'code': code.wireValue,
    'disposition': disposition.wireValue,
    'message': message,
  };
}

final class DeliveryRecordDto {
  final int attemptCount;
  final int byteLen;
  final int bytesTransferred;
  final String? committedArchiveEntryId;
  final ContentDigestDto contentDigest;
  final ContentDigestDto contractDigest;
  final String contractId;
  final int contractRevision;
  final String createdAt;
  final String deliveryId;
  final int journalSeqNo;
  final String? lastErrorCode;
  final String? lastErrorMessage;
  final String mappingId;
  final ExtractedMetadataDto metadata;
  final List<String> provenanceHops;
  final String sourceRelativePath;
  final DeliveryStateDto state;
  final String updatedAt;
  final String versionId;

  const DeliveryRecordDto({
    required this.attemptCount,
    required this.byteLen,
    required this.bytesTransferred,
    this.committedArchiveEntryId,
    required this.contentDigest,
    required this.contractDigest,
    required this.contractId,
    required this.contractRevision,
    required this.createdAt,
    required this.deliveryId,
    required this.journalSeqNo,
    this.lastErrorCode,
    this.lastErrorMessage,
    required this.mappingId,
    required this.metadata,
    this.provenanceHops = const [],
    required this.sourceRelativePath,
    required this.state,
    required this.updatedAt,
    required this.versionId,
  });

  factory DeliveryRecordDto.fromJson(Map<String, dynamic> json) {
    return DeliveryRecordDto(
      attemptCount: (json['attempt_count'] as num).toInt(),
      byteLen: (json['byte_len'] as num).toInt(),
      bytesTransferred: (json['bytes_transferred'] as num).toInt(),
      committedArchiveEntryId: json['committed_archive_entry_id']?.toString(),
      contentDigest: ContentDigestDto.fromJson(
        Map<String, dynamic>.from(json['content_digest'] as Map),
      ),
      contractDigest: ContentDigestDto.fromJson(
        Map<String, dynamic>.from(json['contract_digest'] as Map),
      ),
      contractId: json['contract_id'].toString(),
      contractRevision: (json['contract_revision'] as num).toInt(),
      createdAt: json['created_at'].toString(),
      deliveryId: json['delivery_id'].toString(),
      journalSeqNo: (json['journal_seq_no'] as num).toInt(),
      lastErrorCode: json['last_error_code']?.toString(),
      lastErrorMessage: json['last_error_message']?.toString(),
      mappingId: json['mapping_id'].toString(),
      metadata: ExtractedMetadataDto.fromJson(
        Map<String, dynamic>.from(json['metadata'] as Map),
      ),
      provenanceHops: json['provenance_hops'] == null
          ? const []
          : (json['provenance_hops'] as List<dynamic>)
                .map((e) => e.toString())
                .toList(),
      sourceRelativePath: json['source_relative_path'].toString(),
      state: DeliveryStateDto.fromWire(json['state'].toString()),
      updatedAt: json['updated_at'].toString(),
      versionId: json['version_id'].toString(),
    );
  }

  Map<String, dynamic> toJson() => {
    'attempt_count': attemptCount,
    'byte_len': byteLen,
    'bytes_transferred': bytesTransferred,
    if (committedArchiveEntryId != null)
      'committed_archive_entry_id': committedArchiveEntryId,
    'content_digest': contentDigest.toJson(),
    'contract_digest': contractDigest.toJson(),
    'contract_id': contractId,
    'contract_revision': contractRevision,
    'created_at': createdAt,
    'delivery_id': deliveryId,
    'journal_seq_no': journalSeqNo,
    if (lastErrorCode != null) 'last_error_code': lastErrorCode,
    if (lastErrorMessage != null) 'last_error_message': lastErrorMessage,
    'mapping_id': mappingId,
    'metadata': metadata.toJson(),
    'provenance_hops': provenanceHops.map((e) => e).toList(),
    'source_relative_path': sourceRelativePath,
    'state': state.wireValue,
    'updated_at': updatedAt,
    'version_id': versionId,
  };
}

final class DiscoveryRunSummaryDto {
  final int discoveryPort;
  final List<PeerDiscoveryBeaconDto> peersDiscovered;
  final int trustedEndpointsUpdated;

  const DiscoveryRunSummaryDto({
    required this.discoveryPort,
    required this.peersDiscovered,
    required this.trustedEndpointsUpdated,
  });

  factory DiscoveryRunSummaryDto.fromJson(Map<String, dynamic> json) {
    return DiscoveryRunSummaryDto(
      discoveryPort: (json['discovery_port'] as num).toInt(),
      peersDiscovered: (json['peers_discovered'] as List<dynamic>)
          .map(
            (e) => PeerDiscoveryBeaconDto.fromJson(
              Map<String, dynamic>.from(e as Map),
            ),
          )
          .toList(),
      trustedEndpointsUpdated: (json['trusted_endpoints_updated'] as num)
          .toInt(),
    );
  }

  Map<String, dynamic> toJson() => {
    'discovery_port': discoveryPort,
    'peers_discovered': peersDiscovered.map((e) => e.toJson()).toList(),
    'trusted_endpoints_updated': trustedEndpointsUpdated,
  };
}

final class EphemeralPeerEndpointEntryDto {
  final String endpointAddr;
  final String peerDeviceId;

  const EphemeralPeerEndpointEntryDto({
    required this.endpointAddr,
    required this.peerDeviceId,
  });

  factory EphemeralPeerEndpointEntryDto.fromJson(Map<String, dynamic> json) {
    return EphemeralPeerEndpointEntryDto(
      endpointAddr: json['endpoint_addr'].toString(),
      peerDeviceId: json['peer_device_id'].toString(),
    );
  }

  Map<String, dynamic> toJson() => {
    'endpoint_addr': endpointAddr,
    'peer_device_id': peerDeviceId,
  };
}

final class ExtractedMetadataDto {
  final String? containerFormat;
  final String? detectedMime;
  final List<String> extractionWarnings;
  final int extractorVersion;
  final Map<String, MetadataFieldValueDto> fields;

  const ExtractedMetadataDto({
    this.containerFormat,
    this.detectedMime,
    required this.extractionWarnings,
    required this.extractorVersion,
    required this.fields,
  });

  factory ExtractedMetadataDto.fromJson(Map<String, dynamic> json) {
    return ExtractedMetadataDto(
      containerFormat: json['container_format']?.toString(),
      detectedMime: json['detected_mime']?.toString(),
      extractionWarnings: (json['extraction_warnings'] as List<dynamic>)
          .map((e) => e.toString())
          .toList(),
      extractorVersion: (json['extractor_version'] as num).toInt(),
      fields: (json['fields'] as Map<String, dynamic>).map(
        (k, v) => MapEntry(
          k,
          MetadataFieldValueDto.fromJson(Map<String, dynamic>.from(v as Map)),
        ),
      ),
    );
  }

  Map<String, dynamic> toJson() => {
    if (containerFormat != null) 'container_format': containerFormat,
    if (detectedMime != null) 'detected_mime': detectedMime,
    'extraction_warnings': extractionWarnings.map((e) => e).toList(),
    'extractor_version': extractorVersion,
    'fields': fields.map((k, v) => MapEntry(k, v.toJson())),
  };
}

final class FileTypeMappingRecordDto {
  final String categoryName;
  final List<String> extensions;
  final bool isSystemFallback;
  final List<String> mimeTypes;
  final int sortOrder;
  final String updatedAt;

  const FileTypeMappingRecordDto({
    required this.categoryName,
    required this.extensions,
    this.isSystemFallback = false,
    required this.mimeTypes,
    this.sortOrder = 0,
    required this.updatedAt,
  });

  factory FileTypeMappingRecordDto.fromJson(Map<String, dynamic> json) {
    return FileTypeMappingRecordDto(
      categoryName: json['category_name'].toString(),
      extensions: (json['extensions'] as List<dynamic>)
          .map((e) => e.toString())
          .toList(),
      isSystemFallback: json['is_system_fallback'] == null
          ? false
          : json['is_system_fallback'] as bool,
      mimeTypes: (json['mime_types'] as List<dynamic>)
          .map((e) => e.toString())
          .toList(),
      sortOrder: json['sort_order'] == null
          ? 0
          : (json['sort_order'] as num).toInt(),
      updatedAt: json['updated_at'].toString(),
    );
  }

  Map<String, dynamic> toJson() => {
    'category_name': categoryName,
    'extensions': extensions.map((e) => e).toList(),
    'is_system_fallback': isSystemFallback,
    'mime_types': mimeTypes.map((e) => e).toList(),
    'sort_order': sortOrder,
    'updated_at': updatedAt,
  };
}

final class IndexedFileRecordDto {
  final AvailabilityStateDto availabilityState;
  final int byteLen;
  final String? changeIndicator;
  final String collectionId;
  final ContentDigestDto? contentDigest;
  final String fileId;
  final String fileName;
  final int lastObservedGeneration;
  final ExtractedMetadataDto metadata;
  final String? providerIdentity;
  final String providerRef;
  final String relativePath;
  final String updatedAt;

  const IndexedFileRecordDto({
    required this.availabilityState,
    required this.byteLen,
    this.changeIndicator,
    required this.collectionId,
    this.contentDigest,
    required this.fileId,
    required this.fileName,
    required this.lastObservedGeneration,
    required this.metadata,
    this.providerIdentity,
    required this.providerRef,
    required this.relativePath,
    required this.updatedAt,
  });

  factory IndexedFileRecordDto.fromJson(Map<String, dynamic> json) {
    return IndexedFileRecordDto(
      availabilityState: AvailabilityStateDto.fromWire(
        json['availability_state'].toString(),
      ),
      byteLen: (json['byte_len'] as num).toInt(),
      changeIndicator: json['change_indicator']?.toString(),
      collectionId: json['collection_id'].toString(),
      contentDigest: json['content_digest'] == null
          ? null
          : ContentDigestDto.fromJson(
              Map<String, dynamic>.from(json['content_digest'] as Map),
            ),
      fileId: json['file_id'].toString(),
      fileName: json['file_name'].toString(),
      lastObservedGeneration: (json['last_observed_generation'] as num).toInt(),
      metadata: ExtractedMetadataDto.fromJson(
        Map<String, dynamic>.from(json['metadata'] as Map),
      ),
      providerIdentity: json['provider_identity']?.toString(),
      providerRef: json['provider_ref'].toString(),
      relativePath: json['relative_path'].toString(),
      updatedAt: json['updated_at'].toString(),
    );
  }

  Map<String, dynamic> toJson() => {
    'availability_state': availabilityState.wireValue,
    'byte_len': byteLen,
    if (changeIndicator != null) 'change_indicator': changeIndicator,
    'collection_id': collectionId,
    if (contentDigest != null) 'content_digest': contentDigest?.toJson(),
    'file_id': fileId,
    'file_name': fileName,
    'last_observed_generation': lastObservedGeneration,
    'metadata': metadata.toJson(),
    if (providerIdentity != null) 'provider_identity': providerIdentity,
    'provider_ref': providerRef,
    'relative_path': relativePath,
    'updated_at': updatedAt,
  };
}

final class MetadataFieldValueDto {
  final int extractorVersion;
  final MetadataProvenanceDto provenance;
  final String? text;
  final PreservedTimestampDto? timestamp;

  const MetadataFieldValueDto({
    required this.extractorVersion,
    required this.provenance,
    this.text,
    this.timestamp,
  });

  factory MetadataFieldValueDto.fromJson(Map<String, dynamic> json) {
    return MetadataFieldValueDto(
      extractorVersion: (json['extractor_version'] as num).toInt(),
      provenance: MetadataProvenanceDto.fromWire(json['provenance'].toString()),
      text: json['text']?.toString(),
      timestamp: json['timestamp'] == null
          ? null
          : PreservedTimestampDto.fromJson(
              Map<String, dynamic>.from(json['timestamp'] as Map),
            ),
    );
  }

  Map<String, dynamic> toJson() => {
    'extractor_version': extractorVersion,
    'provenance': provenance.wireValue,
    if (text != null) 'text': text,
    if (timestamp != null) 'timestamp': timestamp?.toJson(),
  };
}

final class MigrationItemSummaryDto {
  final String archiveEntryId;
  final int byteLen;
  final MigrationItemClassificationDto classification;
  final String? errorMessage;
  final bool keepSourceCopy;
  final String? resolvedTargetRelPath;
  final String? sourceRelPath;
  final String? sourceRoot;
  final MigrationItemStateDto state;
  final String targetRelPath;
  final String targetRoot;
  final String updatedAt;

  const MigrationItemSummaryDto({
    required this.archiveEntryId,
    required this.byteLen,
    required this.classification,
    this.errorMessage,
    required this.keepSourceCopy,
    this.resolvedTargetRelPath,
    this.sourceRelPath,
    this.sourceRoot,
    required this.state,
    required this.targetRelPath,
    required this.targetRoot,
    required this.updatedAt,
  });

  factory MigrationItemSummaryDto.fromJson(Map<String, dynamic> json) {
    return MigrationItemSummaryDto(
      archiveEntryId: json['archive_entry_id'].toString(),
      byteLen: (json['byte_len'] as num).toInt(),
      classification: MigrationItemClassificationDto.fromWire(
        json['classification'].toString(),
      ),
      errorMessage: json['error_message']?.toString(),
      keepSourceCopy: json['keep_source_copy'] as bool,
      resolvedTargetRelPath: json['resolved_target_rel_path']?.toString(),
      sourceRelPath: json['source_rel_path']?.toString(),
      sourceRoot: json['source_root']?.toString(),
      state: MigrationItemStateDto.fromWire(json['state'].toString()),
      targetRelPath: json['target_rel_path'].toString(),
      targetRoot: json['target_root'].toString(),
      updatedAt: json['updated_at'].toString(),
    );
  }

  Map<String, dynamic> toJson() => {
    'archive_entry_id': archiveEntryId,
    'byte_len': byteLen,
    'classification': classification.wireValue,
    if (errorMessage != null) 'error_message': errorMessage,
    'keep_source_copy': keepSourceCopy,
    if (resolvedTargetRelPath != null)
      'resolved_target_rel_path': resolvedTargetRelPath,
    if (sourceRelPath != null) 'source_rel_path': sourceRelPath,
    if (sourceRoot != null) 'source_root': sourceRoot,
    'state': state.wireValue,
    'target_rel_path': targetRelPath,
    'target_root': targetRoot,
    'updated_at': updatedAt,
  };
}

final class MigrationJobSummaryDto {
  final int acknowledgedCount;
  final int alreadyInPlaceCount;
  final int bytesMigrated;
  final int bytesTotal;
  final String? completedAt;
  final int conflictCount;
  final String contractId;
  final String? currentFileName;
  final int failedCount;
  final String jobId;
  final String? lastError;
  final int missingCount;
  final int movableCount;
  final int movedCount;
  final String startedAt;
  final MigrationJobStatusDto status;
  final String targetDestinationRoot;
  final int targetPolicySeq;
  final int totalEntries;
  final int unroutableCount;
  final String updatedAt;

  const MigrationJobSummaryDto({
    this.acknowledgedCount = 0,
    required this.alreadyInPlaceCount,
    required this.bytesMigrated,
    required this.bytesTotal,
    this.completedAt,
    required this.conflictCount,
    required this.contractId,
    this.currentFileName,
    required this.failedCount,
    required this.jobId,
    this.lastError,
    required this.missingCount,
    required this.movableCount,
    required this.movedCount,
    required this.startedAt,
    required this.status,
    required this.targetDestinationRoot,
    required this.targetPolicySeq,
    required this.totalEntries,
    required this.unroutableCount,
    required this.updatedAt,
  });

  factory MigrationJobSummaryDto.fromJson(Map<String, dynamic> json) {
    return MigrationJobSummaryDto(
      acknowledgedCount: json['acknowledged_count'] == null
          ? 0
          : (json['acknowledged_count'] as num).toInt(),
      alreadyInPlaceCount: (json['already_in_place_count'] as num).toInt(),
      bytesMigrated: (json['bytes_migrated'] as num).toInt(),
      bytesTotal: (json['bytes_total'] as num).toInt(),
      completedAt: json['completed_at']?.toString(),
      conflictCount: (json['conflict_count'] as num).toInt(),
      contractId: json['contract_id'].toString(),
      currentFileName: json['current_file_name']?.toString(),
      failedCount: (json['failed_count'] as num).toInt(),
      jobId: json['job_id'].toString(),
      lastError: json['last_error']?.toString(),
      missingCount: (json['missing_count'] as num).toInt(),
      movableCount: (json['movable_count'] as num).toInt(),
      movedCount: (json['moved_count'] as num).toInt(),
      startedAt: json['started_at'].toString(),
      status: MigrationJobStatusDto.fromWire(json['status'].toString()),
      targetDestinationRoot: json['target_destination_root'].toString(),
      targetPolicySeq: (json['target_policy_seq'] as num).toInt(),
      totalEntries: (json['total_entries'] as num).toInt(),
      unroutableCount: (json['unroutable_count'] as num).toInt(),
      updatedAt: json['updated_at'].toString(),
    );
  }

  Map<String, dynamic> toJson() => {
    'acknowledged_count': acknowledgedCount,
    'already_in_place_count': alreadyInPlaceCount,
    'bytes_migrated': bytesMigrated,
    'bytes_total': bytesTotal,
    if (completedAt != null) 'completed_at': completedAt,
    'conflict_count': conflictCount,
    'contract_id': contractId,
    if (currentFileName != null) 'current_file_name': currentFileName,
    'failed_count': failedCount,
    'job_id': jobId,
    if (lastError != null) 'last_error': lastError,
    'missing_count': missingCount,
    'movable_count': movableCount,
    'moved_count': movedCount,
    'started_at': startedAt,
    'status': status.wireValue,
    'target_destination_root': targetDestinationRoot,
    'target_policy_seq': targetPolicySeq,
    'total_entries': totalEntries,
    'unroutable_count': unroutableCount,
    'updated_at': updatedAt,
  };
}

final class OrganizationPresetRecordDto {
  final String createdAt;
  final String? defaultDestinationRoot;
  final String iconKey;
  final int? maxAcceptedFileBytes;
  final String name;
  final String presetId;
  final RoutingRuleDto routingRule;
  final int sortOrder;
  final String subtitle;
  final String updatedAt;

  const OrganizationPresetRecordDto({
    required this.createdAt,
    this.defaultDestinationRoot,
    required this.iconKey,
    this.maxAcceptedFileBytes,
    required this.name,
    required this.presetId,
    required this.routingRule,
    required this.sortOrder,
    required this.subtitle,
    required this.updatedAt,
  });

  factory OrganizationPresetRecordDto.fromJson(Map<String, dynamic> json) {
    return OrganizationPresetRecordDto(
      createdAt: json['created_at'].toString(),
      defaultDestinationRoot: json['default_destination_root']?.toString(),
      iconKey: json['icon_key'].toString(),
      maxAcceptedFileBytes: (json['max_accepted_file_bytes'] as num?)?.toInt(),
      name: json['name'].toString(),
      presetId: json['preset_id'].toString(),
      routingRule: RoutingRuleDto.fromJson(
        Map<String, dynamic>.from(json['routing_rule'] as Map),
      ),
      sortOrder: (json['sort_order'] as num).toInt(),
      subtitle: json['subtitle'].toString(),
      updatedAt: json['updated_at'].toString(),
    );
  }

  Map<String, dynamic> toJson() => {
    'created_at': createdAt,
    if (defaultDestinationRoot != null)
      'default_destination_root': defaultDestinationRoot,
    'icon_key': iconKey,
    if (maxAcceptedFileBytes != null)
      'max_accepted_file_bytes': maxAcceptedFileBytes,
    'name': name,
    'preset_id': presetId,
    'routing_rule': routingRule.toJson(),
    'sort_order': sortOrder,
    'subtitle': subtitle,
    'updated_at': updatedAt,
  };
}

final class PairingOfferDto {
  final String certFingerprintBlake3;
  final String certPem;
  final String deviceId;
  final String displayName;
  final String? endpointAddr;

  const PairingOfferDto({
    required this.certFingerprintBlake3,
    required this.certPem,
    required this.deviceId,
    required this.displayName,
    this.endpointAddr,
  });

  factory PairingOfferDto.fromJson(Map<String, dynamic> json) {
    return PairingOfferDto(
      certFingerprintBlake3: json['cert_fingerprint_blake3'].toString(),
      certPem: json['cert_pem'].toString(),
      deviceId: json['device_id'].toString(),
      displayName: json['display_name'].toString(),
      endpointAddr: json['endpoint_addr']?.toString(),
    );
  }

  Map<String, dynamic> toJson() => {
    'cert_fingerprint_blake3': certFingerprintBlake3,
    'cert_pem': certPem,
    'device_id': deviceId,
    'display_name': displayName,
    if (endpointAddr != null) 'endpoint_addr': endpointAddr,
  };
}

final class PairingOfferV2Dto {
  final String certFingerprintBlake3;
  final String deviceId;
  final String displayName;
  final String endpointAddr;
  final String expiresAt;
  final String pairingToken;
  final int version;

  const PairingOfferV2Dto({
    required this.certFingerprintBlake3,
    required this.deviceId,
    required this.displayName,
    required this.endpointAddr,
    required this.expiresAt,
    required this.pairingToken,
    required this.version,
  });

  factory PairingOfferV2Dto.fromJson(Map<String, dynamic> json) {
    return PairingOfferV2Dto(
      certFingerprintBlake3: json['cert_fingerprint_blake3'].toString(),
      deviceId: json['device_id'].toString(),
      displayName: json['display_name'].toString(),
      endpointAddr: json['endpoint_addr'].toString(),
      expiresAt: json['expires_at'].toString(),
      pairingToken: json['pairing_token'].toString(),
      version: (json['version'] as num).toInt(),
    );
  }

  Map<String, dynamic> toJson() => {
    'cert_fingerprint_blake3': certFingerprintBlake3,
    'device_id': deviceId,
    'display_name': displayName,
    'endpoint_addr': endpointAddr,
    'expires_at': expiresAt,
    'pairing_token': pairingToken,
    'version': version,
  };
}

final class PeerDirectCredentialsSummaryDto {
  final String passphrase;
  final String peerDeviceId;
  final String ssid;
  final String updatedAt;

  const PeerDirectCredentialsSummaryDto({
    required this.passphrase,
    required this.peerDeviceId,
    required this.ssid,
    required this.updatedAt,
  });

  factory PeerDirectCredentialsSummaryDto.fromJson(Map<String, dynamic> json) {
    return PeerDirectCredentialsSummaryDto(
      passphrase: json['passphrase'].toString(),
      peerDeviceId: json['peer_device_id'].toString(),
      ssid: json['ssid'].toString(),
      updatedAt: json['updated_at'].toString(),
    );
  }

  Map<String, dynamic> toJson() => {
    'passphrase': passphrase,
    'peer_device_id': peerDeviceId,
    'ssid': ssid,
    'updated_at': updatedAt,
  };
}

final class PeerDiscoveryBeaconDto {
  final String certFingerprintBlake3;
  final String deviceId;
  final String displayName;
  final String endpointAddr;
  final String observedAt;
  final int protocolVersion;

  const PeerDiscoveryBeaconDto({
    required this.certFingerprintBlake3,
    required this.deviceId,
    required this.displayName,
    required this.endpointAddr,
    required this.observedAt,
    required this.protocolVersion,
  });

  factory PeerDiscoveryBeaconDto.fromJson(Map<String, dynamic> json) {
    return PeerDiscoveryBeaconDto(
      certFingerprintBlake3: json['cert_fingerprint_blake3'].toString(),
      deviceId: json['device_id'].toString(),
      displayName: json['display_name'].toString(),
      endpointAddr: json['endpoint_addr'].toString(),
      observedAt: json['observed_at'].toString(),
      protocolVersion: (json['protocol_version'] as num).toInt(),
    );
  }

  Map<String, dynamic> toJson() => {
    'cert_fingerprint_blake3': certFingerprintBlake3,
    'device_id': deviceId,
    'display_name': displayName,
    'endpoint_addr': endpointAddr,
    'observed_at': observedAt,
    'protocol_version': protocolVersion,
  };
}

final class PeerReachabilitySnapshotDto {
  final int consecutiveFailures;
  final String? endpointAddr;
  final String? lastVerifiedAt;
  final String? nextRetryAt;
  final String peerDeviceId;
  final PeerReachabilityStateDto reachability;

  const PeerReachabilitySnapshotDto({
    this.consecutiveFailures = 0,
    this.endpointAddr,
    this.lastVerifiedAt,
    this.nextRetryAt,
    required this.peerDeviceId,
    required this.reachability,
  });

  factory PeerReachabilitySnapshotDto.fromJson(Map<String, dynamic> json) {
    return PeerReachabilitySnapshotDto(
      consecutiveFailures: json['consecutive_failures'] == null
          ? 0
          : (json['consecutive_failures'] as num).toInt(),
      endpointAddr: json['endpoint_addr']?.toString(),
      lastVerifiedAt: json['last_verified_at']?.toString(),
      nextRetryAt: json['next_retry_at']?.toString(),
      peerDeviceId: json['peer_device_id'].toString(),
      reachability: PeerReachabilityStateDto.fromWire(
        json['reachability'].toString(),
      ),
    );
  }

  Map<String, dynamic> toJson() => {
    'consecutive_failures': consecutiveFailures,
    if (endpointAddr != null) 'endpoint_addr': endpointAddr,
    if (lastVerifiedAt != null) 'last_verified_at': lastVerifiedAt,
    if (nextRetryAt != null) 'next_retry_at': nextRetryAt,
    'peer_device_id': peerDeviceId,
    'reachability': reachability.wireValue,
  };
}

final class PendingPairingRequestDto {
  final String createdAt;
  final String expiresAt;
  final PendingPairingModeDto mode;
  final String peerCertFingerprintBlake3;
  final String peerCertPem;
  final String peerDeviceId;
  final String peerDisplayName;
  final String? peerEndpointAddr;
  final String requestId;
  final String sasCode;
  final PendingPairingStatusDto status;

  const PendingPairingRequestDto({
    required this.createdAt,
    required this.expiresAt,
    required this.mode,
    required this.peerCertFingerprintBlake3,
    required this.peerCertPem,
    required this.peerDeviceId,
    required this.peerDisplayName,
    this.peerEndpointAddr,
    required this.requestId,
    required this.sasCode,
    required this.status,
  });

  factory PendingPairingRequestDto.fromJson(Map<String, dynamic> json) {
    return PendingPairingRequestDto(
      createdAt: json['created_at'].toString(),
      expiresAt: json['expires_at'].toString(),
      mode: PendingPairingModeDto.fromWire(json['mode'].toString()),
      peerCertFingerprintBlake3: json['peer_cert_fingerprint_blake3']
          .toString(),
      peerCertPem: json['peer_cert_pem'].toString(),
      peerDeviceId: json['peer_device_id'].toString(),
      peerDisplayName: json['peer_display_name'].toString(),
      peerEndpointAddr: json['peer_endpoint_addr']?.toString(),
      requestId: json['request_id'].toString(),
      sasCode: json['sas_code'].toString(),
      status: PendingPairingStatusDto.fromWire(json['status'].toString()),
    );
  }

  Map<String, dynamic> toJson() => {
    'created_at': createdAt,
    'expires_at': expiresAt,
    'mode': mode.wireValue,
    'peer_cert_fingerprint_blake3': peerCertFingerprintBlake3,
    'peer_cert_pem': peerCertPem,
    'peer_device_id': peerDeviceId,
    'peer_display_name': peerDisplayName,
    if (peerEndpointAddr != null) 'peer_endpoint_addr': peerEndpointAddr,
    'request_id': requestId,
    'sas_code': sasCode,
    'status': status.wireValue,
  };
}

final class ReceivedDestinationSummaryDto {
  final String contractId;
  final int contractRevision;
  final ContractStateDto contractState;
  final String destinationRoot;
  final int lastSyncAddedFiles;
  final String? lastSyncAt;
  final ContractMigrationStatusSummaryDto? migrationStatus;
  final String sourceDeviceId;
  final String sourceDeviceName;
  final String syncName;
  final int totalFiles;

  const ReceivedDestinationSummaryDto({
    required this.contractId,
    required this.contractRevision,
    required this.contractState,
    required this.destinationRoot,
    required this.lastSyncAddedFiles,
    this.lastSyncAt,
    this.migrationStatus,
    required this.sourceDeviceId,
    required this.sourceDeviceName,
    required this.syncName,
    required this.totalFiles,
  });

  factory ReceivedDestinationSummaryDto.fromJson(Map<String, dynamic> json) {
    return ReceivedDestinationSummaryDto(
      contractId: json['contract_id'].toString(),
      contractRevision: (json['contract_revision'] as num).toInt(),
      contractState: ContractStateDto.fromWire(
        json['contract_state'].toString(),
      ),
      destinationRoot: json['destination_root'].toString(),
      lastSyncAddedFiles: (json['last_sync_added_files'] as num).toInt(),
      lastSyncAt: json['last_sync_at']?.toString(),
      migrationStatus: json['migration_status'] == null
          ? null
          : ContractMigrationStatusSummaryDto.fromJson(
              Map<String, dynamic>.from(json['migration_status'] as Map),
            ),
      sourceDeviceId: json['source_device_id'].toString(),
      sourceDeviceName: json['source_device_name'].toString(),
      syncName: json['sync_name'].toString(),
      totalFiles: (json['total_files'] as num).toInt(),
    );
  }

  Map<String, dynamic> toJson() => {
    'contract_id': contractId,
    'contract_revision': contractRevision,
    'contract_state': contractState.wireValue,
    'destination_root': destinationRoot,
    'last_sync_added_files': lastSyncAddedFiles,
    if (lastSyncAt != null) 'last_sync_at': lastSyncAt,
    if (migrationStatus != null) 'migration_status': migrationStatus?.toJson(),
    'source_device_id': sourceDeviceId,
    'source_device_name': sourceDeviceName,
    'sync_name': syncName,
    'total_files': totalFiles,
  };
}

final class ReceivingCapabilityManifestDto {
  final List<DurabilityGuaranteeDto> availableGuarantees;
  final int generation;
  final int maxConcurrentTransfers;
  final int maxTransferBytes;
  final TargetNamingPolicyDto namingPolicy;
  final int schemaVersion;
  final List<String> supportedMetadataFields;
  final List<int> supportedProtocolVersions;
  final List<int> supportedRoutingTemplateVersions;
  final bool supportsResumableStaging;

  const ReceivingCapabilityManifestDto({
    required this.availableGuarantees,
    required this.generation,
    required this.maxConcurrentTransfers,
    required this.maxTransferBytes,
    required this.namingPolicy,
    required this.schemaVersion,
    required this.supportedMetadataFields,
    required this.supportedProtocolVersions,
    required this.supportedRoutingTemplateVersions,
    required this.supportsResumableStaging,
  });

  factory ReceivingCapabilityManifestDto.fromJson(Map<String, dynamic> json) {
    return ReceivingCapabilityManifestDto(
      availableGuarantees: (json['available_guarantees'] as List<dynamic>)
          .map((e) => DurabilityGuaranteeDto.fromWire(e.toString()))
          .toList(),
      generation: (json['generation'] as num).toInt(),
      maxConcurrentTransfers: (json['max_concurrent_transfers'] as num).toInt(),
      maxTransferBytes: (json['max_transfer_bytes'] as num).toInt(),
      namingPolicy: TargetNamingPolicyDto.fromJson(
        Map<String, dynamic>.from(json['naming_policy'] as Map),
      ),
      schemaVersion: (json['schema_version'] as num).toInt(),
      supportedMetadataFields:
          (json['supported_metadata_fields'] as List<dynamic>)
              .map((e) => e.toString())
              .toList(),
      supportedProtocolVersions:
          (json['supported_protocol_versions'] as List<dynamic>)
              .map((e) => (e as num).toInt())
              .toList(),
      supportedRoutingTemplateVersions:
          (json['supported_routing_template_versions'] as List<dynamic>)
              .map((e) => (e as num).toInt())
              .toList(),
      supportsResumableStaging: json['supports_resumable_staging'] as bool,
    );
  }

  Map<String, dynamic> toJson() => {
    'available_guarantees': availableGuarantees
        .map((e) => e.wireValue)
        .toList(),
    'generation': generation,
    'max_concurrent_transfers': maxConcurrentTransfers,
    'max_transfer_bytes': maxTransferBytes,
    'naming_policy': namingPolicy.toJson(),
    'schema_version': schemaVersion,
    'supported_metadata_fields': supportedMetadataFields.map((e) => e).toList(),
    'supported_protocol_versions': supportedProtocolVersions
        .map((e) => e)
        .toList(),
    'supported_routing_template_versions': supportedRoutingTemplateVersions
        .map((e) => e)
        .toList(),
    'supports_resumable_staging': supportsResumableStaging,
  };
}

final class RoutingRuleDto {
  final String calendarTimezone;
  final Map<String, String> categoryOverrides;
  final List<String> fallbackTimestampFields;
  final MissingMetadataPolicyDto missingMetadataPolicy;
  final NaiveTimestampPolicyDto naiveTimestampPolicy;
  final String primaryTimestampField;
  final String template;
  final int templateVersion;

  const RoutingRuleDto({
    required this.calendarTimezone,
    required this.categoryOverrides,
    required this.fallbackTimestampFields,
    required this.missingMetadataPolicy,
    required this.naiveTimestampPolicy,
    required this.primaryTimestampField,
    required this.template,
    required this.templateVersion,
  });

  factory RoutingRuleDto.fromJson(Map<String, dynamic> json) {
    return RoutingRuleDto(
      calendarTimezone: json['calendar_timezone'].toString(),
      categoryOverrides: (json['category_overrides'] as Map<String, dynamic>)
          .map((k, v) => MapEntry(k, v.toString())),
      fallbackTimestampFields:
          (json['fallback_timestamp_fields'] as List<dynamic>)
              .map((e) => e.toString())
              .toList(),
      missingMetadataPolicy: MissingMetadataPolicyDto.fromJson(
        Map<String, dynamic>.from(json['missing_metadata_policy'] as Map),
      ),
      naiveTimestampPolicy: NaiveTimestampPolicyDto.fromJson(
        Map<String, dynamic>.from(json['naive_timestamp_policy'] as Map),
      ),
      primaryTimestampField: json['primary_timestamp_field'].toString(),
      template: json['template'].toString(),
      templateVersion: (json['template_version'] as num).toInt(),
    );
  }

  Map<String, dynamic> toJson() => {
    'calendar_timezone': calendarTimezone,
    'category_overrides': categoryOverrides.map((k, v) => MapEntry(k, v)),
    'fallback_timestamp_fields': fallbackTimestampFields.map((e) => e).toList(),
    'missing_metadata_policy': missingMetadataPolicy.toJson(),
    'naive_timestamp_policy': naiveTimestampPolicy.toJson(),
    'primary_timestamp_field': primaryTimestampField,
    'template': template,
    'template_version': templateVersion,
  };
}

final class RuntimeLogEntryDto {
  final String level;
  final String message;
  final int seqNo;
  final String target;
  final String timestamp;

  const RuntimeLogEntryDto({
    required this.level,
    required this.message,
    required this.seqNo,
    required this.target,
    required this.timestamp,
  });

  factory RuntimeLogEntryDto.fromJson(Map<String, dynamic> json) {
    return RuntimeLogEntryDto(
      level: json['level'].toString(),
      message: json['message'].toString(),
      seqNo: (json['seq_no'] as num).toInt(),
      target: json['target'].toString(),
      timestamp: json['timestamp'].toString(),
    );
  }

  Map<String, dynamic> toJson() => {
    'level': level,
    'message': message,
    'seq_no': seqNo,
    'target': target,
    'timestamp': timestamp,
  };
}

final class ScanAndCaptureOptionsDto {
  final bool captureEnabled;
  final bool directStreamNoSpool;
  final bool forceContentVerification;
  final int? maxCaptureBytes;
  final int? maxCaptureEntries;
  final int maxSpoolBytes;
  final bool pauseCaptureWhenSpoolFull;
  final RenameHandlingPolicyDto renamePolicy;
  final bool reuseCachedEnumeration;

  const ScanAndCaptureOptionsDto({
    required this.captureEnabled,
    this.directStreamNoSpool = false,
    required this.forceContentVerification,
    this.maxCaptureBytes,
    this.maxCaptureEntries,
    required this.maxSpoolBytes,
    this.pauseCaptureWhenSpoolFull = false,
    required this.renamePolicy,
    this.reuseCachedEnumeration = false,
  });

  factory ScanAndCaptureOptionsDto.fromJson(Map<String, dynamic> json) {
    return ScanAndCaptureOptionsDto(
      captureEnabled: json['capture_enabled'] as bool,
      directStreamNoSpool: json['direct_stream_no_spool'] == null
          ? false
          : json['direct_stream_no_spool'] as bool,
      forceContentVerification: json['force_content_verification'] as bool,
      maxCaptureBytes: (json['max_capture_bytes'] as num?)?.toInt(),
      maxCaptureEntries: (json['max_capture_entries'] as num?)?.toInt(),
      maxSpoolBytes: (json['max_spool_bytes'] as num).toInt(),
      pauseCaptureWhenSpoolFull: json['pause_capture_when_spool_full'] == null
          ? false
          : json['pause_capture_when_spool_full'] as bool,
      renamePolicy: RenameHandlingPolicyDto.fromWire(
        json['rename_policy'].toString(),
      ),
      reuseCachedEnumeration: json['reuse_cached_enumeration'] == null
          ? false
          : json['reuse_cached_enumeration'] as bool,
    );
  }

  Map<String, dynamic> toJson() => {
    'capture_enabled': captureEnabled,
    'direct_stream_no_spool': directStreamNoSpool,
    'force_content_verification': forceContentVerification,
    if (maxCaptureBytes != null) 'max_capture_bytes': maxCaptureBytes,
    if (maxCaptureEntries != null) 'max_capture_entries': maxCaptureEntries,
    'max_spool_bytes': maxSpoolBytes,
    'pause_capture_when_spool_full': pauseCaptureWhenSpoolFull,
    'rename_policy': renamePolicy.wireValue,
    'reuse_cached_enumeration': reuseCachedEnumeration,
  };
}

final class ScanSummaryDto {
  final int capturesMissed;
  final String collectionId;
  final int disappearedDetected;
  final int entriesEnumerated;
  final int generation;
  final int modifiedDetected;
  final int newlyDiscovered;
  final ScanOutcomeDto outcome;
  final int renamedDetected;
  final String scanRunId;
  final int skippedSpecialFiles;
  final int skippedSymlinks;
  final int versionsCaptured;

  const ScanSummaryDto({
    required this.capturesMissed,
    required this.collectionId,
    required this.disappearedDetected,
    required this.entriesEnumerated,
    required this.generation,
    required this.modifiedDetected,
    required this.newlyDiscovered,
    required this.outcome,
    required this.renamedDetected,
    required this.scanRunId,
    required this.skippedSpecialFiles,
    required this.skippedSymlinks,
    required this.versionsCaptured,
  });

  factory ScanSummaryDto.fromJson(Map<String, dynamic> json) {
    return ScanSummaryDto(
      capturesMissed: (json['captures_missed'] as num).toInt(),
      collectionId: json['collection_id'].toString(),
      disappearedDetected: (json['disappeared_detected'] as num).toInt(),
      entriesEnumerated: (json['entries_enumerated'] as num).toInt(),
      generation: (json['generation'] as num).toInt(),
      modifiedDetected: (json['modified_detected'] as num).toInt(),
      newlyDiscovered: (json['newly_discovered'] as num).toInt(),
      outcome: ScanOutcomeDto.fromWire(json['outcome'].toString()),
      renamedDetected: (json['renamed_detected'] as num).toInt(),
      scanRunId: json['scan_run_id'].toString(),
      skippedSpecialFiles: (json['skipped_special_files'] as num).toInt(),
      skippedSymlinks: (json['skipped_symlinks'] as num).toInt(),
      versionsCaptured: (json['versions_captured'] as num).toInt(),
    );
  }

  Map<String, dynamic> toJson() => {
    'captures_missed': capturesMissed,
    'collection_id': collectionId,
    'disappeared_detected': disappearedDetected,
    'entries_enumerated': entriesEnumerated,
    'generation': generation,
    'modified_detected': modifiedDetected,
    'newly_discovered': newlyDiscovered,
    'outcome': outcome.wireValue,
    'renamed_detected': renamedDetected,
    'scan_run_id': scanRunId,
    'skipped_special_files': skippedSpecialFiles,
    'skipped_symlinks': skippedSymlinks,
    'versions_captured': versionsCaptured,
  };
}

final class SchedulePolicyDto {
  final bool captureEnabled;
  final bool deliveryEnabled;
  final int maxSpoolBytes;
  final int minArchiveFreeBytes;
  final int scanIntervalSecs;

  const SchedulePolicyDto({
    required this.captureEnabled,
    required this.deliveryEnabled,
    required this.maxSpoolBytes,
    required this.minArchiveFreeBytes,
    required this.scanIntervalSecs,
  });

  factory SchedulePolicyDto.fromJson(Map<String, dynamic> json) {
    return SchedulePolicyDto(
      captureEnabled: json['capture_enabled'] as bool,
      deliveryEnabled: json['delivery_enabled'] as bool,
      maxSpoolBytes: (json['max_spool_bytes'] as num).toInt(),
      minArchiveFreeBytes: (json['min_archive_free_bytes'] as num).toInt(),
      scanIntervalSecs: (json['scan_interval_secs'] as num).toInt(),
    );
  }

  Map<String, dynamic> toJson() => {
    'capture_enabled': captureEnabled,
    'delivery_enabled': deliveryEnabled,
    'max_spool_bytes': maxSpoolBytes,
    'min_archive_free_bytes': minArchiveFreeBytes,
    'scan_interval_secs': scanIntervalSecs,
  };
}

final class SchedulerConfigDto {
  final bool allowBackgroundLanDiscovery;
  final bool autoSyncEnabled;
  final int fullReconcileIntervalSecs;
  final int watcherDebounceMs;

  const SchedulerConfigDto({
    this.allowBackgroundLanDiscovery = false,
    required this.autoSyncEnabled,
    required this.fullReconcileIntervalSecs,
    required this.watcherDebounceMs,
  });

  factory SchedulerConfigDto.fromJson(Map<String, dynamic> json) {
    return SchedulerConfigDto(
      allowBackgroundLanDiscovery:
          json['allow_background_lan_discovery'] == null
          ? false
          : json['allow_background_lan_discovery'] as bool,
      autoSyncEnabled: json['auto_sync_enabled'] as bool,
      fullReconcileIntervalSecs: (json['full_reconcile_interval_secs'] as num)
          .toInt(),
      watcherDebounceMs: (json['watcher_debounce_ms'] as num).toInt(),
    );
  }

  Map<String, dynamic> toJson() => {
    'allow_background_lan_discovery': allowBackgroundLanDiscovery,
    'auto_sync_enabled': autoSyncEnabled,
    'full_reconcile_interval_secs': fullReconcileIntervalSecs,
    'watcher_debounce_ms': watcherDebounceMs,
  };
}

final class SchedulerStatusSummaryDto {
  final int activeSyncCount;
  final bool autoSyncEnabled;
  final String? nextReconcileAt;
  final int watcherActiveCollections;

  const SchedulerStatusSummaryDto({
    required this.activeSyncCount,
    required this.autoSyncEnabled,
    this.nextReconcileAt,
    required this.watcherActiveCollections,
  });

  factory SchedulerStatusSummaryDto.fromJson(Map<String, dynamic> json) {
    return SchedulerStatusSummaryDto(
      activeSyncCount: (json['active_sync_count'] as num).toInt(),
      autoSyncEnabled: json['auto_sync_enabled'] as bool,
      nextReconcileAt: json['next_reconcile_at']?.toString(),
      watcherActiveCollections: (json['watcher_active_collections'] as num)
          .toInt(),
    );
  }

  Map<String, dynamic> toJson() => {
    'active_sync_count': activeSyncCount,
    'auto_sync_enabled': autoSyncEnabled,
    if (nextReconcileAt != null) 'next_reconcile_at': nextReconcileAt,
    'watcher_active_collections': watcherActiveCollections,
  };
}

final class SequencedManagementEventDto {
  final String eventKind;
  final String occurredAt;
  final CoreEventPayloadDto? payload;
  final int seqNo;
  final String summary;

  const SequencedManagementEventDto({
    required this.eventKind,
    required this.occurredAt,
    this.payload,
    required this.seqNo,
    required this.summary,
  });

  factory SequencedManagementEventDto.fromJson(Map<String, dynamic> json) {
    return SequencedManagementEventDto(
      eventKind: json['event_kind'].toString(),
      occurredAt: json['occurred_at'].toString(),
      payload: json['payload'] == null
          ? null
          : CoreEventPayloadDto.fromJson(
              Map<String, dynamic>.from(json['payload'] as Map),
            ),
      seqNo: (json['seq_no'] as num).toInt(),
      summary: json['summary'].toString(),
    );
  }

  Map<String, dynamic> toJson() => {
    'event_kind': eventKind,
    'occurred_at': occurredAt,
    if (payload != null) 'payload': payload?.toJson(),
    'seq_no': seqNo,
    'summary': summary,
  };
}

final class SourceCollectionOverviewDto {
  final String adapterKind;
  final int capturedVersionsCount;
  final String collectionId;
  final int indexedFilesCount;
  final String label;
  final int latestGeneration;
  final String? localPath;

  const SourceCollectionOverviewDto({
    required this.adapterKind,
    required this.capturedVersionsCount,
    required this.collectionId,
    required this.indexedFilesCount,
    required this.label,
    required this.latestGeneration,
    this.localPath,
  });

  factory SourceCollectionOverviewDto.fromJson(Map<String, dynamic> json) {
    return SourceCollectionOverviewDto(
      adapterKind: json['adapter_kind'].toString(),
      capturedVersionsCount: (json['captured_versions_count'] as num).toInt(),
      collectionId: json['collection_id'].toString(),
      indexedFilesCount: (json['indexed_files_count'] as num).toInt(),
      label: json['label'].toString(),
      latestGeneration: (json['latest_generation'] as num).toInt(),
      localPath: json['local_path']?.toString(),
    );
  }

  Map<String, dynamic> toJson() => {
    'adapter_kind': adapterKind,
    'captured_versions_count': capturedVersionsCount,
    'collection_id': collectionId,
    'indexed_files_count': indexedFilesCount,
    'label': label,
    'latest_generation': latestGeneration,
    if (localPath != null) 'local_path': localPath,
  };
}

final class SourceMappingOfferDto {
  final List<String> includeExtensions;
  final String label;
  final String mappingId;
  final int? maxFileBytes;
  final List<String> offeredMetadataFields;
  final RenameHandlingPolicyDto renamePolicy;
  final SelectionStartModeDto selectionStartMode;

  const SourceMappingOfferDto({
    required this.includeExtensions,
    required this.label,
    required this.mappingId,
    this.maxFileBytes,
    required this.offeredMetadataFields,
    required this.renamePolicy,
    required this.selectionStartMode,
  });

  factory SourceMappingOfferDto.fromJson(Map<String, dynamic> json) {
    return SourceMappingOfferDto(
      includeExtensions: (json['include_extensions'] as List<dynamic>)
          .map((e) => e.toString())
          .toList(),
      label: json['label'].toString(),
      mappingId: json['mapping_id'].toString(),
      maxFileBytes: (json['max_file_bytes'] as num?)?.toInt(),
      offeredMetadataFields: (json['offered_metadata_fields'] as List<dynamic>)
          .map((e) => e.toString())
          .toList(),
      renamePolicy: RenameHandlingPolicyDto.fromWire(
        json['rename_policy'].toString(),
      ),
      selectionStartMode: SelectionStartModeDto.fromWire(
        json['selection_start_mode'].toString(),
      ),
    );
  }

  Map<String, dynamic> toJson() => {
    'include_extensions': includeExtensions.map((e) => e).toList(),
    'label': label,
    'mapping_id': mappingId,
    if (maxFileBytes != null) 'max_file_bytes': maxFileBytes,
    'offered_metadata_fields': offeredMetadataFields.map((e) => e).toList(),
    'rename_policy': renamePolicy.wireValue,
    'selection_start_mode': selectionStartMode.wireValue,
  };
}

final class StoredContractRevisionDto {
  final int activatedAtSeqNo;
  final String contractId;
  final ContentDigestDto documentDigest;
  final String documentJson;
  final String? localAlias;
  final int revision;
  final String? sourceApprovedAt;
  final String? sourceConfirmedAt;
  final String sourceDeviceId;
  final ContractStateDto state;
  final String? targetApprovedAt;
  final String targetDeviceId;
  final String updatedAt;

  const StoredContractRevisionDto({
    required this.activatedAtSeqNo,
    required this.contractId,
    required this.documentDigest,
    required this.documentJson,
    this.localAlias,
    required this.revision,
    this.sourceApprovedAt,
    this.sourceConfirmedAt,
    required this.sourceDeviceId,
    required this.state,
    this.targetApprovedAt,
    required this.targetDeviceId,
    required this.updatedAt,
  });

  factory StoredContractRevisionDto.fromJson(Map<String, dynamic> json) {
    return StoredContractRevisionDto(
      activatedAtSeqNo: (json['activated_at_seq_no'] as num).toInt(),
      contractId: json['contract_id'].toString(),
      documentDigest: ContentDigestDto.fromJson(
        Map<String, dynamic>.from(json['document_digest'] as Map),
      ),
      documentJson: json['document_json'].toString(),
      localAlias: json['local_alias']?.toString(),
      revision: (json['revision'] as num).toInt(),
      sourceApprovedAt: json['source_approved_at']?.toString(),
      sourceConfirmedAt: json['source_confirmed_at']?.toString(),
      sourceDeviceId: json['source_device_id'].toString(),
      state: ContractStateDto.fromWire(json['state'].toString()),
      targetApprovedAt: json['target_approved_at']?.toString(),
      targetDeviceId: json['target_device_id'].toString(),
      updatedAt: json['updated_at'].toString(),
    );
  }

  Map<String, dynamic> toJson() => {
    'activated_at_seq_no': activatedAtSeqNo,
    'contract_id': contractId,
    'document_digest': documentDigest.toJson(),
    'document_json': documentJson,
    if (localAlias != null) 'local_alias': localAlias,
    'revision': revision,
    if (sourceApprovedAt != null) 'source_approved_at': sourceApprovedAt,
    if (sourceConfirmedAt != null) 'source_confirmed_at': sourceConfirmedAt,
    'source_device_id': sourceDeviceId,
    'state': state.wireValue,
    if (targetApprovedAt != null) 'target_approved_at': targetApprovedAt,
    'target_device_id': targetDeviceId,
    'updated_at': updatedAt,
  };
}

final class SyncFeedEventRecordDto {
  final SyncFeedActionStateDto actionState;
  final String? contractId;
  final String createdAt;
  final String? dedupKey;
  final String? detail;
  final SyncFeedDirectionDto direction;
  final String eventId;
  final String eventKind;
  final String? mappingLabel;
  final String payloadJson;
  final String? peerDeviceId;
  final int seqNo;
  final SyncFeedSeverityDto severity;
  final String title;
  final String updatedAt;

  const SyncFeedEventRecordDto({
    required this.actionState,
    this.contractId,
    required this.createdAt,
    this.dedupKey,
    this.detail,
    required this.direction,
    required this.eventId,
    required this.eventKind,
    this.mappingLabel,
    required this.payloadJson,
    this.peerDeviceId,
    required this.seqNo,
    required this.severity,
    required this.title,
    required this.updatedAt,
  });

  factory SyncFeedEventRecordDto.fromJson(Map<String, dynamic> json) {
    return SyncFeedEventRecordDto(
      actionState: SyncFeedActionStateDto.fromWire(
        json['action_state'].toString(),
      ),
      contractId: json['contract_id']?.toString(),
      createdAt: json['created_at'].toString(),
      dedupKey: json['dedup_key']?.toString(),
      detail: json['detail']?.toString(),
      direction: SyncFeedDirectionDto.fromWire(json['direction'].toString()),
      eventId: json['event_id'].toString(),
      eventKind: json['event_kind'].toString(),
      mappingLabel: json['mapping_label']?.toString(),
      payloadJson: json['payload_json'].toString(),
      peerDeviceId: json['peer_device_id']?.toString(),
      seqNo: (json['seq_no'] as num).toInt(),
      severity: SyncFeedSeverityDto.fromWire(json['severity'].toString()),
      title: json['title'].toString(),
      updatedAt: json['updated_at'].toString(),
    );
  }

  Map<String, dynamic> toJson() => {
    'action_state': actionState.wireValue,
    if (contractId != null) 'contract_id': contractId,
    'created_at': createdAt,
    if (dedupKey != null) 'dedup_key': dedupKey,
    if (detail != null) 'detail': detail,
    'direction': direction.wireValue,
    'event_id': eventId,
    'event_kind': eventKind,
    if (mappingLabel != null) 'mapping_label': mappingLabel,
    'payload_json': payloadJson,
    if (peerDeviceId != null) 'peer_device_id': peerDeviceId,
    'seq_no': seqNo,
    'severity': severity.wireValue,
    'title': title,
    'updated_at': updatedAt,
  };
}

final class TargetMappingTermsDto {
  final String mappingId;
  final int? maxAcceptedFileBytes;
  final TargetNamingPolicyDto namingPolicy;
  final List<DurabilityGuaranteeDto> requiredGuarantees;
  final RoutingRuleDto? routingRule;

  const TargetMappingTermsDto({
    required this.mappingId,
    this.maxAcceptedFileBytes,
    required this.namingPolicy,
    required this.requiredGuarantees,
    this.routingRule,
  });

  factory TargetMappingTermsDto.fromJson(Map<String, dynamic> json) {
    return TargetMappingTermsDto(
      mappingId: json['mapping_id'].toString(),
      maxAcceptedFileBytes: (json['max_accepted_file_bytes'] as num?)?.toInt(),
      namingPolicy: TargetNamingPolicyDto.fromJson(
        Map<String, dynamic>.from(json['naming_policy'] as Map),
      ),
      requiredGuarantees: (json['required_guarantees'] as List<dynamic>)
          .map((e) => DurabilityGuaranteeDto.fromWire(e.toString()))
          .toList(),
      routingRule: json['routing_rule'] == null
          ? null
          : RoutingRuleDto.fromJson(
              Map<String, dynamic>.from(json['routing_rule'] as Map),
            ),
    );
  }

  Map<String, dynamic> toJson() => {
    'mapping_id': mappingId,
    if (maxAcceptedFileBytes != null)
      'max_accepted_file_bytes': maxAcceptedFileBytes,
    'naming_policy': namingPolicy.toJson(),
    'required_guarantees': requiredGuarantees.map((e) => e.wireValue).toList(),
    if (routingRule != null) 'routing_rule': routingRule?.toJson(),
  };
}

final class TargetNamingPolicyDto {
  final CaseSensitivityDto caseSensitivity;
  final int maxComponentBytes;
  final int maxRelativePathBytes;
  final bool rejectTrailingDotsAndSpaces;
  final bool rejectWindowsReservedNames;
  final UnicodeNormalizationPolicyDto unicodeNormalization;

  const TargetNamingPolicyDto({
    required this.caseSensitivity,
    required this.maxComponentBytes,
    required this.maxRelativePathBytes,
    required this.rejectTrailingDotsAndSpaces,
    required this.rejectWindowsReservedNames,
    required this.unicodeNormalization,
  });

  factory TargetNamingPolicyDto.fromJson(Map<String, dynamic> json) {
    return TargetNamingPolicyDto(
      caseSensitivity: CaseSensitivityDto.fromWire(
        json['case_sensitivity'].toString(),
      ),
      maxComponentBytes: (json['max_component_bytes'] as num).toInt(),
      maxRelativePathBytes: (json['max_relative_path_bytes'] as num).toInt(),
      rejectTrailingDotsAndSpaces:
          json['reject_trailing_dots_and_spaces'] as bool,
      rejectWindowsReservedNames: json['reject_windows_reserved_names'] as bool,
      unicodeNormalization: UnicodeNormalizationPolicyDto.fromWire(
        json['unicode_normalization'].toString(),
      ),
    );
  }

  Map<String, dynamic> toJson() => {
    'case_sensitivity': caseSensitivity.wireValue,
    'max_component_bytes': maxComponentBytes,
    'max_relative_path_bytes': maxRelativePathBytes,
    'reject_trailing_dots_and_spaces': rejectTrailingDotsAndSpaces,
    'reject_windows_reserved_names': rejectWindowsReservedNames,
    'unicode_normalization': unicodeNormalization.wireValue,
  };
}

final class TargetOperationalStatusDto {
  final int? availableCapacityBytes;
  final bool temporarilyPausedBackground;

  const TargetOperationalStatusDto({
    this.availableCapacityBytes,
    required this.temporarilyPausedBackground,
  });

  factory TargetOperationalStatusDto.fromJson(Map<String, dynamic> json) {
    return TargetOperationalStatusDto(
      availableCapacityBytes: (json['available_capacity_bytes'] as num?)
          ?.toInt(),
      temporarilyPausedBackground:
          json['temporarily_paused_background'] as bool,
    );
  }

  Map<String, dynamic> toJson() => {
    if (availableCapacityBytes != null)
      'available_capacity_bytes': availableCapacityBytes,
    'temporarily_paused_background': temporarilyPausedBackground,
  };
}

final class TransferRunSummaryDto {
  final int bytesSentInSession;
  final String contractId;
  final int contractRevision;
  final int deliveriesCommitted;
  final int deliveriesDeferred;
  final int deliveriesPlanned;
  final int deliveriesRejected;

  const TransferRunSummaryDto({
    required this.bytesSentInSession,
    required this.contractId,
    required this.contractRevision,
    required this.deliveriesCommitted,
    required this.deliveriesDeferred,
    required this.deliveriesPlanned,
    required this.deliveriesRejected,
  });

  factory TransferRunSummaryDto.fromJson(Map<String, dynamic> json) {
    return TransferRunSummaryDto(
      bytesSentInSession: (json['bytes_sent_in_session'] as num).toInt(),
      contractId: json['contract_id'].toString(),
      contractRevision: (json['contract_revision'] as num).toInt(),
      deliveriesCommitted: (json['deliveries_committed'] as num).toInt(),
      deliveriesDeferred: (json['deliveries_deferred'] as num).toInt(),
      deliveriesPlanned: (json['deliveries_planned'] as num).toInt(),
      deliveriesRejected: (json['deliveries_rejected'] as num).toInt(),
    );
  }

  Map<String, dynamic> toJson() => {
    'bytes_sent_in_session': bytesSentInSession,
    'contract_id': contractId,
    'contract_revision': contractRevision,
    'deliveries_committed': deliveriesCommitted,
    'deliveries_deferred': deliveriesDeferred,
    'deliveries_planned': deliveriesPlanned,
    'deliveries_rejected': deliveriesRejected,
  };
}

final class TrustedPeerRecordDto {
  final int capabilitiesGeneration;
  final String? capabilitiesJson;
  final String certFingerprintBlake3;
  final String certPem;
  final String deviceId;
  final String displayName;
  final String? endpointAddr;
  final String? localAlias;
  final String pairedAt;
  final bool revoked;

  const TrustedPeerRecordDto({
    required this.capabilitiesGeneration,
    this.capabilitiesJson,
    required this.certFingerprintBlake3,
    required this.certPem,
    required this.deviceId,
    required this.displayName,
    this.endpointAddr,
    this.localAlias,
    required this.pairedAt,
    required this.revoked,
  });

  factory TrustedPeerRecordDto.fromJson(Map<String, dynamic> json) {
    return TrustedPeerRecordDto(
      capabilitiesGeneration: (json['capabilities_generation'] as num).toInt(),
      capabilitiesJson: json['capabilities_json']?.toString(),
      certFingerprintBlake3: json['cert_fingerprint_blake3'].toString(),
      certPem: json['cert_pem'].toString(),
      deviceId: json['device_id'].toString(),
      displayName: json['display_name'].toString(),
      endpointAddr: json['endpoint_addr']?.toString(),
      localAlias: json['local_alias']?.toString(),
      pairedAt: json['paired_at'].toString(),
      revoked: json['revoked'] as bool,
    );
  }

  Map<String, dynamic> toJson() => {
    'capabilities_generation': capabilitiesGeneration,
    if (capabilitiesJson != null) 'capabilities_json': capabilitiesJson,
    'cert_fingerprint_blake3': certFingerprintBlake3,
    'cert_pem': certPem,
    'device_id': deviceId,
    'display_name': displayName,
    if (endpointAddr != null) 'endpoint_addr': endpointAddr,
    if (localAlias != null) 'local_alias': localAlias,
    'paired_at': pairedAt,
    'revoked': revoked,
  };
}

sealed class ManagementRequestDto {
  const ManagementRequestDto();
  String get cmd;
  Map<String, dynamic> toJson();

  factory ManagementRequestDto.fromJson(Map<String, dynamic> json) {
    final cmd = json['cmd']?.toString();
    switch (cmd) {
      case 'get_diagnostics':
        return GetDiagnosticsRequestDto.fromJson(json);
      case 'get_pairing_offer':
        return GetPairingOfferRequestDto.fromJson(json);
      case 'start_pairing_session_v2':
        return StartPairingSessionV2RequestDto.fromJson(json);
      case 'cancel_pairing_session_v2':
        return CancelPairingSessionV2RequestDto.fromJson(json);
      case 'list_pending_pairing_requests':
        return ListPendingPairingRequestsRequestDto.fromJson(json);
      case 'approve_pending_pairing':
        return ApprovePendingPairingRequestDto.fromJson(json);
      case 'reject_pending_pairing':
        return RejectPendingPairingRequestDto.fromJson(json);
      case 'initiate_qr_pairing_v2':
        return InitiateQrPairingV2RequestDto.fromJson(json);
      case 'initiate_sas_pairing_v2':
        return InitiateSasPairingV2RequestDto.fromJson(json);
      case 'poll_outbound_pairing_v2':
        return PollOutboundPairingV2RequestDto.fromJson(json);
      case 'approve_peer_pairing':
        return ApprovePeerPairingRequestDto.fromJson(json);
      case 'revoke_peer_trust':
        return RevokePeerTrustRequestDto.fromJson(json);
      case 'delete_trusted_peer':
        return DeleteTrustedPeerRequestDto.fromJson(json);
      case 'list_trusted_peers':
        return ListTrustedPeersRequestDto.fromJson(json);
      case 'rotate_device_credentials':
        return RotateDeviceCredentialsRequestDto.fromJson(json);
      case 'revoke_management_token':
        return RevokeManagementTokenRequestDto.fromJson(json);
      case 'register_local_source_collection':
        return RegisterLocalSourceCollectionRequestDto.fromJson(json);
      case 'list_source_collections':
        return ListSourceCollectionsRequestDto.fromJson(json);
      case 'list_indexed_files':
        return ListIndexedFilesRequestDto.fromJson(json);
      case 'query_peer_capabilities':
        return QueryPeerCapabilitiesRequestDto.fromJson(json);
      case 'list_contracts':
        return ListContractsRequestDto.fromJson(json);
      case 'submit_proposal_to_peer':
        return SubmitProposalToPeerRequestDto.fromJson(json);
      case 'sync_and_confirm_contract_with_peer':
        return SyncAndConfirmContractWithPeerRequestDto.fromJson(json);
      case 'preview_routing':
        return PreviewRoutingRequestDto.fromJson(json);
      case 'list_file_type_mappings':
        return ListFileTypeMappingsRequestDto.fromJson(json);
      case 'upsert_file_type_mapping':
        return UpsertFileTypeMappingRequestDto.fromJson(json);
      case 'delete_file_type_mapping':
        return DeleteFileTypeMappingRequestDto.fromJson(json);
      case 'restore_default_file_type_mappings':
        return RestoreDefaultFileTypeMappingsRequestDto.fromJson(json);
      case 'list_organization_presets':
        return ListOrganizationPresetsRequestDto.fromJson(json);
      case 'upsert_organization_preset':
        return UpsertOrganizationPresetRequestDto.fromJson(json);
      case 'delete_organization_preset':
        return DeleteOrganizationPresetRequestDto.fromJson(json);
      case 'restore_default_organization_presets':
        return RestoreDefaultOrganizationPresetsRequestDto.fromJson(json);
      case 'get_contract_local_policy':
        return GetContractLocalPolicyRequestDto.fromJson(json);
      case 'update_contract_local_policy':
        return UpdateContractLocalPolicyRequestDto.fromJson(json);
      case 'propose_contract':
        return ProposeContractRequestDto.fromJson(json);
      case 'target_approve_contract':
        return TargetApproveContractRequestDto.fromJson(json);
      case 'target_reject_contract':
        return TargetRejectContractRequestDto.fromJson(json);
      case 'source_confirm_contract':
        return SourceConfirmContractRequestDto.fromJson(json);
      case 'target_activate_confirmed_contract':
        return TargetActivateConfirmedContractRequestDto.fromJson(json);
      case 'pause_contract':
        return PauseContractRequestDto.fromJson(json);
      case 'resume_contract':
        return ResumeContractRequestDto.fromJson(json);
      case 'revoke_contract':
        return RevokeContractRequestDto.fromJson(json);
      case 'delete_contract':
        return DeleteContractRequestDto.fromJson(json);
      case 'reconcile_peer_contracts':
        return ReconcilePeerContractsRequestDto.fromJson(json);
      case 'discover_lan_peers':
        return DiscoverLanPeersRequestDto.fromJson(json);
      case 'set_lan_discovery_responder':
        return SetLanDiscoveryResponderRequestDto.fromJson(json);
      case 'list_discovered_peers':
        return ListDiscoveredPeersRequestDto.fromJson(json);
      case 'get_active_transfers':
        return GetActiveTransfersRequestDto.fromJson(json);
      case 'cancel_active_transfers':
        return CancelActiveTransfersRequestDto.fromJson(json);
      case 'run_scan_and_capture':
        return RunScanAndCaptureRequestDto.fromJson(json);
      case 'run_local_ingestion':
        return RunLocalIngestionRequestDto.fromJson(json);
      case 'run_remote_ingestion':
        return RunRemoteIngestionRequestDto.fromJson(json);
      case 'get_contract_progress':
        return GetContractProgressRequestDto.fromJson(json);
      case 'list_deliveries':
        return ListDeliveriesRequestDto.fromJson(json);
      case 'list_archive_catalog':
        return ListArchiveCatalogRequestDto.fromJson(json);
      case 'query_received_destination_summaries':
        return QueryReceivedDestinationSummariesRequestDto.fromJson(json);
      case 'export_archive_entry':
        return ExportArchiveEntryRequestDto.fromJson(json);
      case 'evict_spool_object':
        return EvictSpoolObjectRequestDto.fromJson(json);
      case 'query_audit_events':
        return QueryAuditEventsRequestDto.fromJson(json);
      case 'get_recent_logs':
        return GetRecentLogsRequestDto.fromJson(json);
      case 'update_display_name':
        return UpdateDisplayNameRequestDto.fromJson(json);
      case 'update_peer_endpoint':
        return UpdatePeerEndpointRequestDto.fromJson(json);
      case 'set_peer_alias':
        return SetPeerAliasRequestDto.fromJson(json);
      case 'set_contract_alias':
        return SetContractAliasRequestDto.fromJson(json);
      case 'acknowledge_missing_entries':
        return AcknowledgeMissingEntriesRequestDto.fromJson(json);
      case 'fetch_peer_contract_revision':
        return FetchPeerContractRevisionRequestDto.fromJson(json);
      case 'get_contract_bindings':
        return GetContractBindingsRequestDto.fromJson(json);
      case 'update_contract_target_root':
        return UpdateContractTargetRootRequestDto.fromJson(json);
      case 'validate_contract_destination':
        return ValidateContractDestinationRequestDto.fromJson(json);
      case 'cancel_contract_migration':
        return CancelContractMigrationRequestDto.fromJson(json);
      case 'get_contract_migration_status':
        return GetContractMigrationStatusRequestDto.fromJson(json);
      case 'list_migration_statuses':
        return ListMigrationStatusesRequestDto.fromJson(json);
      case 'request_contract_refresh':
        return RequestContractRefreshRequestDto.fromJson(json);
      case 'get_contract_refresh_status':
        return GetContractRefreshStatusRequestDto.fromJson(json);
      case 'get_default_destination_root':
        return GetDefaultDestinationRootRequestDto.fromJson(json);
      case 'set_default_destination_root':
        return SetDefaultDestinationRootRequestDto.fromJson(json);
      case 'resolve_saf_subfolder':
        return ResolveSafSubfolderRequestDto.fromJson(json);
      case 'set_ephemeral_peer_endpoint':
        return SetEphemeralPeerEndpointRequestDto.fromJson(json);
      case 'clear_ephemeral_peer_endpoints':
        return ClearEphemeralPeerEndpointsRequestDto.fromJson(json);
      case 'list_ephemeral_peer_endpoints':
        return ListEphemeralPeerEndpointsRequestDto.fromJson(json);
      case 'get_or_create_direct_link_credentials':
        return GetOrCreateDirectLinkCredentialsRequestDto.fromJson(json);
      case 'rotate_direct_link_credentials':
        return RotateDirectLinkCredentialsRequestDto.fromJson(json);
      case 'save_peer_direct_credentials':
        return SavePeerDirectCredentialsRequestDto.fromJson(json);
      case 'get_peer_direct_credentials':
        return GetPeerDirectCredentialsRequestDto.fromJson(json);
      case 'list_peer_direct_credential_ids':
        return ListPeerDirectCredentialIdsRequestDto.fromJson(json);
      case 'announce_direct_presence':
        return AnnounceDirectPresenceRequestDto.fromJson(json);
      case 'query_sync_feed':
        return QuerySyncFeedRequestDto.fromJson(json);
      case 'dismiss_feed_event':
        return DismissFeedEventRequestDto.fromJson(json);
      case 'export_database_backup':
        return ExportDatabaseBackupRequestDto.fromJson(json);
      case 'import_database_backup':
        return ImportDatabaseBackupRequestDto.fromJson(json);
      case 'subscribe_events':
        return SubscribeEventsRequestDto.fromJson(json);
      case 'get_scheduler_status':
        return GetSchedulerStatusRequestDto.fromJson(json);
      case 'update_scheduler_config':
        return UpdateSchedulerConfigRequestDto.fromJson(json);
      case 'trigger_sync_now':
        return TriggerSyncNowRequestDto.fromJson(json);
      case 'trigger_sync_all':
        return TriggerSyncAllRequestDto.fromJson(json);
      case 'notify_network_state':
        return NotifyNetworkStateRequestDto.fromJson(json);
      case 'set_app_foreground':
        return SetAppForegroundRequestDto.fromJson(json);
      case 'notify_source_hint':
        return NotifySourceHintRequestDto.fromJson(json);
      case 'shutdown_daemon':
        return ShutdownDaemonRequestDto.fromJson(json);
      default:
        throw FormatException('Unknown ManagementRequest cmd: $cmd');
    }
  }
}

final class GetDiagnosticsRequestDto extends ManagementRequestDto {
  const GetDiagnosticsRequestDto();

  @override
  String get cmd => 'get_diagnostics';

  factory GetDiagnosticsRequestDto.fromJson(Map<String, dynamic> json) {
    return const GetDiagnosticsRequestDto();
  }

  @override
  Map<String, dynamic> toJson() => {'cmd': 'get_diagnostics'};
}

final class GetPairingOfferRequestDto extends ManagementRequestDto {
  final String? endpointAddr;

  const GetPairingOfferRequestDto({this.endpointAddr});

  @override
  String get cmd => 'get_pairing_offer';

  factory GetPairingOfferRequestDto.fromJson(Map<String, dynamic> json) {
    return GetPairingOfferRequestDto(
      endpointAddr: json['endpoint_addr']?.toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'get_pairing_offer',
    if (endpointAddr != null) 'endpoint_addr': endpointAddr,
  };
}

final class StartPairingSessionV2RequestDto extends ManagementRequestDto {
  final String? endpointAddr;
  final int? ttlSecs;

  const StartPairingSessionV2RequestDto({this.endpointAddr, this.ttlSecs});

  @override
  String get cmd => 'start_pairing_session_v2';

  factory StartPairingSessionV2RequestDto.fromJson(Map<String, dynamic> json) {
    return StartPairingSessionV2RequestDto(
      endpointAddr: json['endpoint_addr']?.toString(),
      ttlSecs: (json['ttl_secs'] as num?)?.toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'start_pairing_session_v2',
    if (endpointAddr != null) 'endpoint_addr': endpointAddr,
    if (ttlSecs != null) 'ttl_secs': ttlSecs,
  };
}

final class CancelPairingSessionV2RequestDto extends ManagementRequestDto {
  const CancelPairingSessionV2RequestDto();

  @override
  String get cmd => 'cancel_pairing_session_v2';

  factory CancelPairingSessionV2RequestDto.fromJson(Map<String, dynamic> json) {
    return const CancelPairingSessionV2RequestDto();
  }

  @override
  Map<String, dynamic> toJson() => {'cmd': 'cancel_pairing_session_v2'};
}

final class ListPendingPairingRequestsRequestDto extends ManagementRequestDto {
  const ListPendingPairingRequestsRequestDto();

  @override
  String get cmd => 'list_pending_pairing_requests';

  factory ListPendingPairingRequestsRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return const ListPendingPairingRequestsRequestDto();
  }

  @override
  Map<String, dynamic> toJson() => {'cmd': 'list_pending_pairing_requests'};
}

final class ApprovePendingPairingRequestDto extends ManagementRequestDto {
  final String requestId;

  const ApprovePendingPairingRequestDto({required this.requestId});

  @override
  String get cmd => 'approve_pending_pairing';

  factory ApprovePendingPairingRequestDto.fromJson(Map<String, dynamic> json) {
    return ApprovePendingPairingRequestDto(
      requestId: json['request_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'approve_pending_pairing',
    'request_id': requestId,
  };
}

final class RejectPendingPairingRequestDto extends ManagementRequestDto {
  final String requestId;

  const RejectPendingPairingRequestDto({required this.requestId});

  @override
  String get cmd => 'reject_pending_pairing';

  factory RejectPendingPairingRequestDto.fromJson(Map<String, dynamic> json) {
    return RejectPendingPairingRequestDto(
      requestId: json['request_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'reject_pending_pairing',
    'request_id': requestId,
  };
}

final class InitiateQrPairingV2RequestDto extends ManagementRequestDto {
  final PairingOfferV2Dto offer;

  const InitiateQrPairingV2RequestDto({required this.offer});

  @override
  String get cmd => 'initiate_qr_pairing_v2';

  factory InitiateQrPairingV2RequestDto.fromJson(Map<String, dynamic> json) {
    return InitiateQrPairingV2RequestDto(
      offer: PairingOfferV2Dto.fromJson(
        Map<String, dynamic>.from(json['offer'] as Map),
      ),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'initiate_qr_pairing_v2',
    'offer': offer.toJson(),
  };
}

final class InitiateSasPairingV2RequestDto extends ManagementRequestDto {
  final String endpointAddr;

  const InitiateSasPairingV2RequestDto({required this.endpointAddr});

  @override
  String get cmd => 'initiate_sas_pairing_v2';

  factory InitiateSasPairingV2RequestDto.fromJson(Map<String, dynamic> json) {
    return InitiateSasPairingV2RequestDto(
      endpointAddr: json['endpoint_addr'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'initiate_sas_pairing_v2',
    'endpoint_addr': endpointAddr,
  };
}

final class PollOutboundPairingV2RequestDto extends ManagementRequestDto {
  final bool autoTrustOnApproved;
  final String endpointAddr;
  final String expectedFingerprintBlake3;
  final String peerCertPem;
  final String peerDeviceId;
  final String peerDisplayName;
  final String requestId;

  const PollOutboundPairingV2RequestDto({
    this.autoTrustOnApproved = false,
    required this.endpointAddr,
    required this.expectedFingerprintBlake3,
    required this.peerCertPem,
    required this.peerDeviceId,
    required this.peerDisplayName,
    required this.requestId,
  });

  @override
  String get cmd => 'poll_outbound_pairing_v2';

  factory PollOutboundPairingV2RequestDto.fromJson(Map<String, dynamic> json) {
    return PollOutboundPairingV2RequestDto(
      autoTrustOnApproved: json['auto_trust_on_approved'] == null
          ? false
          : json['auto_trust_on_approved'] as bool,
      endpointAddr: json['endpoint_addr'].toString(),
      expectedFingerprintBlake3: json['expected_fingerprint_blake3'].toString(),
      peerCertPem: json['peer_cert_pem'].toString(),
      peerDeviceId: json['peer_device_id'].toString(),
      peerDisplayName: json['peer_display_name'].toString(),
      requestId: json['request_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'poll_outbound_pairing_v2',
    'auto_trust_on_approved': autoTrustOnApproved,
    'endpoint_addr': endpointAddr,
    'expected_fingerprint_blake3': expectedFingerprintBlake3,
    'peer_cert_pem': peerCertPem,
    'peer_device_id': peerDeviceId,
    'peer_display_name': peerDisplayName,
    'request_id': requestId,
  };
}

final class ApprovePeerPairingRequestDto extends ManagementRequestDto {
  final String expectedFingerprintBlake3;
  final PairingOfferDto offer;

  const ApprovePeerPairingRequestDto({
    required this.expectedFingerprintBlake3,
    required this.offer,
  });

  @override
  String get cmd => 'approve_peer_pairing';

  factory ApprovePeerPairingRequestDto.fromJson(Map<String, dynamic> json) {
    return ApprovePeerPairingRequestDto(
      expectedFingerprintBlake3: json['expected_fingerprint_blake3'].toString(),
      offer: PairingOfferDto.fromJson(
        Map<String, dynamic>.from(json['offer'] as Map),
      ),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'approve_peer_pairing',
    'expected_fingerprint_blake3': expectedFingerprintBlake3,
    'offer': offer.toJson(),
  };
}

final class RevokePeerTrustRequestDto extends ManagementRequestDto {
  final String peerDeviceId;

  const RevokePeerTrustRequestDto({required this.peerDeviceId});

  @override
  String get cmd => 'revoke_peer_trust';

  factory RevokePeerTrustRequestDto.fromJson(Map<String, dynamic> json) {
    return RevokePeerTrustRequestDto(
      peerDeviceId: json['peer_device_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'revoke_peer_trust',
    'peer_device_id': peerDeviceId,
  };
}

final class DeleteTrustedPeerRequestDto extends ManagementRequestDto {
  final String peerDeviceId;

  const DeleteTrustedPeerRequestDto({required this.peerDeviceId});

  @override
  String get cmd => 'delete_trusted_peer';

  factory DeleteTrustedPeerRequestDto.fromJson(Map<String, dynamic> json) {
    return DeleteTrustedPeerRequestDto(
      peerDeviceId: json['peer_device_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'delete_trusted_peer',
    'peer_device_id': peerDeviceId,
  };
}

final class ListTrustedPeersRequestDto extends ManagementRequestDto {
  const ListTrustedPeersRequestDto();

  @override
  String get cmd => 'list_trusted_peers';

  factory ListTrustedPeersRequestDto.fromJson(Map<String, dynamic> json) {
    return const ListTrustedPeersRequestDto();
  }

  @override
  Map<String, dynamic> toJson() => {'cmd': 'list_trusted_peers'};
}

final class RotateDeviceCredentialsRequestDto extends ManagementRequestDto {
  const RotateDeviceCredentialsRequestDto();

  @override
  String get cmd => 'rotate_device_credentials';

  factory RotateDeviceCredentialsRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return const RotateDeviceCredentialsRequestDto();
  }

  @override
  Map<String, dynamic> toJson() => {'cmd': 'rotate_device_credentials'};
}

final class RevokeManagementTokenRequestDto extends ManagementRequestDto {
  final String tokenId;

  const RevokeManagementTokenRequestDto({required this.tokenId});

  @override
  String get cmd => 'revoke_management_token';

  factory RevokeManagementTokenRequestDto.fromJson(Map<String, dynamic> json) {
    return RevokeManagementTokenRequestDto(
      tokenId: json['token_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'revoke_management_token',
    'token_id': tokenId,
  };
}

final class RegisterLocalSourceCollectionRequestDto
    extends ManagementRequestDto {
  final String label;
  final String path;

  const RegisterLocalSourceCollectionRequestDto({
    required this.label,
    required this.path,
  });

  @override
  String get cmd => 'register_local_source_collection';

  factory RegisterLocalSourceCollectionRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return RegisterLocalSourceCollectionRequestDto(
      label: json['label'].toString(),
      path: json['path'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'register_local_source_collection',
    'label': label,
    'path': path,
  };
}

final class ListSourceCollectionsRequestDto extends ManagementRequestDto {
  const ListSourceCollectionsRequestDto();

  @override
  String get cmd => 'list_source_collections';

  factory ListSourceCollectionsRequestDto.fromJson(Map<String, dynamic> json) {
    return const ListSourceCollectionsRequestDto();
  }

  @override
  Map<String, dynamic> toJson() => {'cmd': 'list_source_collections'};
}

final class ListIndexedFilesRequestDto extends ManagementRequestDto {
  final String collectionId;

  const ListIndexedFilesRequestDto({required this.collectionId});

  @override
  String get cmd => 'list_indexed_files';

  factory ListIndexedFilesRequestDto.fromJson(Map<String, dynamic> json) {
    return ListIndexedFilesRequestDto(
      collectionId: json['collection_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'list_indexed_files',
    'collection_id': collectionId,
  };
}

final class QueryPeerCapabilitiesRequestDto extends ManagementRequestDto {
  final String peerDeviceId;

  const QueryPeerCapabilitiesRequestDto({required this.peerDeviceId});

  @override
  String get cmd => 'query_peer_capabilities';

  factory QueryPeerCapabilitiesRequestDto.fromJson(Map<String, dynamic> json) {
    return QueryPeerCapabilitiesRequestDto(
      peerDeviceId: json['peer_device_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'query_peer_capabilities',
    'peer_device_id': peerDeviceId,
  };
}

final class ListContractsRequestDto extends ManagementRequestDto {
  const ListContractsRequestDto();

  @override
  String get cmd => 'list_contracts';

  factory ListContractsRequestDto.fromJson(Map<String, dynamic> json) {
    return const ListContractsRequestDto();
  }

  @override
  Map<String, dynamic> toJson() => {'cmd': 'list_contracts'};
}

final class SubmitProposalToPeerRequestDto extends ManagementRequestDto {
  final String contractId;
  final int revision;

  const SubmitProposalToPeerRequestDto({
    required this.contractId,
    required this.revision,
  });

  @override
  String get cmd => 'submit_proposal_to_peer';

  factory SubmitProposalToPeerRequestDto.fromJson(Map<String, dynamic> json) {
    return SubmitProposalToPeerRequestDto(
      contractId: json['contract_id'].toString(),
      revision: (json['revision'] as num).toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'submit_proposal_to_peer',
    'contract_id': contractId,
    'revision': revision,
  };
}

final class SyncAndConfirmContractWithPeerRequestDto
    extends ManagementRequestDto {
  final String contractId;
  final int revision;

  const SyncAndConfirmContractWithPeerRequestDto({
    required this.contractId,
    required this.revision,
  });

  @override
  String get cmd => 'sync_and_confirm_contract_with_peer';

  factory SyncAndConfirmContractWithPeerRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return SyncAndConfirmContractWithPeerRequestDto(
      contractId: json['contract_id'].toString(),
      revision: (json['revision'] as num).toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'sync_and_confirm_contract_with_peer',
    'contract_id': contractId,
    'revision': revision,
  };
}

final class PreviewRoutingRequestDto extends ManagementRequestDto {
  final ContentDigestDto contentDigest;
  final ExtractedMetadataDto metadata;
  final TargetNamingPolicyDto namingPolicy;
  final String? peerId;
  final String? peerName;
  final RoutingRuleDto rule;
  final String sourceRelativePath;
  final String? syncId;
  final String? syncName;

  const PreviewRoutingRequestDto({
    required this.contentDigest,
    required this.metadata,
    required this.namingPolicy,
    this.peerId,
    this.peerName,
    required this.rule,
    required this.sourceRelativePath,
    this.syncId,
    this.syncName,
  });

  @override
  String get cmd => 'preview_routing';

  factory PreviewRoutingRequestDto.fromJson(Map<String, dynamic> json) {
    return PreviewRoutingRequestDto(
      contentDigest: ContentDigestDto.fromJson(
        Map<String, dynamic>.from(json['content_digest'] as Map),
      ),
      metadata: ExtractedMetadataDto.fromJson(
        Map<String, dynamic>.from(json['metadata'] as Map),
      ),
      namingPolicy: TargetNamingPolicyDto.fromJson(
        Map<String, dynamic>.from(json['naming_policy'] as Map),
      ),
      peerId: json['peer_id']?.toString(),
      peerName: json['peer_name']?.toString(),
      rule: RoutingRuleDto.fromJson(
        Map<String, dynamic>.from(json['rule'] as Map),
      ),
      sourceRelativePath: json['source_relative_path'].toString(),
      syncId: json['sync_id']?.toString(),
      syncName: json['sync_name']?.toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'preview_routing',
    'content_digest': contentDigest.toJson(),
    'metadata': metadata.toJson(),
    'naming_policy': namingPolicy.toJson(),
    if (peerId != null) 'peer_id': peerId,
    if (peerName != null) 'peer_name': peerName,
    'rule': rule.toJson(),
    'source_relative_path': sourceRelativePath,
    if (syncId != null) 'sync_id': syncId,
    if (syncName != null) 'sync_name': syncName,
  };
}

final class ListFileTypeMappingsRequestDto extends ManagementRequestDto {
  const ListFileTypeMappingsRequestDto();

  @override
  String get cmd => 'list_file_type_mappings';

  factory ListFileTypeMappingsRequestDto.fromJson(Map<String, dynamic> json) {
    return const ListFileTypeMappingsRequestDto();
  }

  @override
  Map<String, dynamic> toJson() => {'cmd': 'list_file_type_mappings'};
}

final class UpsertFileTypeMappingRequestDto extends ManagementRequestDto {
  final String categoryName;
  final List<String> extensions;
  final List<String> mimeTypes;
  final String? originalCategoryName;
  final bool reassignConflicts;
  final int? sortOrder;

  const UpsertFileTypeMappingRequestDto({
    required this.categoryName,
    required this.extensions,
    required this.mimeTypes,
    this.originalCategoryName,
    this.reassignConflicts = false,
    this.sortOrder,
  });

  @override
  String get cmd => 'upsert_file_type_mapping';

  factory UpsertFileTypeMappingRequestDto.fromJson(Map<String, dynamic> json) {
    return UpsertFileTypeMappingRequestDto(
      categoryName: json['category_name'].toString(),
      extensions: (json['extensions'] as List<dynamic>)
          .map((e) => e.toString())
          .toList(),
      mimeTypes: (json['mime_types'] as List<dynamic>)
          .map((e) => e.toString())
          .toList(),
      originalCategoryName: json['original_category_name']?.toString(),
      reassignConflicts: json['reassign_conflicts'] == null
          ? false
          : json['reassign_conflicts'] as bool,
      sortOrder: (json['sort_order'] as num?)?.toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'upsert_file_type_mapping',
    'category_name': categoryName,
    'extensions': extensions.map((e) => e).toList(),
    'mime_types': mimeTypes.map((e) => e).toList(),
    if (originalCategoryName != null)
      'original_category_name': originalCategoryName,
    'reassign_conflicts': reassignConflicts,
    if (sortOrder != null) 'sort_order': sortOrder,
  };
}

final class DeleteFileTypeMappingRequestDto extends ManagementRequestDto {
  final String categoryName;

  const DeleteFileTypeMappingRequestDto({required this.categoryName});

  @override
  String get cmd => 'delete_file_type_mapping';

  factory DeleteFileTypeMappingRequestDto.fromJson(Map<String, dynamic> json) {
    return DeleteFileTypeMappingRequestDto(
      categoryName: json['category_name'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'delete_file_type_mapping',
    'category_name': categoryName,
  };
}

final class RestoreDefaultFileTypeMappingsRequestDto
    extends ManagementRequestDto {
  const RestoreDefaultFileTypeMappingsRequestDto();

  @override
  String get cmd => 'restore_default_file_type_mappings';

  factory RestoreDefaultFileTypeMappingsRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return const RestoreDefaultFileTypeMappingsRequestDto();
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'restore_default_file_type_mappings',
  };
}

final class ListOrganizationPresetsRequestDto extends ManagementRequestDto {
  const ListOrganizationPresetsRequestDto();

  @override
  String get cmd => 'list_organization_presets';

  factory ListOrganizationPresetsRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return const ListOrganizationPresetsRequestDto();
  }

  @override
  Map<String, dynamic> toJson() => {'cmd': 'list_organization_presets'};
}

final class UpsertOrganizationPresetRequestDto extends ManagementRequestDto {
  final String? defaultDestinationRoot;
  final String iconKey;
  final int? maxAcceptedFileBytes;
  final String name;
  final String? presetId;
  final RoutingRuleDto routingRule;
  final int? sortOrder;
  final String subtitle;

  const UpsertOrganizationPresetRequestDto({
    this.defaultDestinationRoot,
    this.iconKey = '',
    this.maxAcceptedFileBytes,
    required this.name,
    this.presetId,
    required this.routingRule,
    this.sortOrder,
    this.subtitle = '',
  });

  @override
  String get cmd => 'upsert_organization_preset';

  factory UpsertOrganizationPresetRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return UpsertOrganizationPresetRequestDto(
      defaultDestinationRoot: json['default_destination_root']?.toString(),
      iconKey: json['icon_key'] == null ? '' : json['icon_key'].toString(),
      maxAcceptedFileBytes: (json['max_accepted_file_bytes'] as num?)?.toInt(),
      name: json['name'].toString(),
      presetId: json['preset_id']?.toString(),
      routingRule: RoutingRuleDto.fromJson(
        Map<String, dynamic>.from(json['routing_rule'] as Map),
      ),
      sortOrder: (json['sort_order'] as num?)?.toInt(),
      subtitle: json['subtitle'] == null ? '' : json['subtitle'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'upsert_organization_preset',
    if (defaultDestinationRoot != null)
      'default_destination_root': defaultDestinationRoot,
    'icon_key': iconKey,
    if (maxAcceptedFileBytes != null)
      'max_accepted_file_bytes': maxAcceptedFileBytes,
    'name': name,
    if (presetId != null) 'preset_id': presetId,
    'routing_rule': routingRule.toJson(),
    if (sortOrder != null) 'sort_order': sortOrder,
    'subtitle': subtitle,
  };
}

final class DeleteOrganizationPresetRequestDto extends ManagementRequestDto {
  final String presetId;

  const DeleteOrganizationPresetRequestDto({required this.presetId});

  @override
  String get cmd => 'delete_organization_preset';

  factory DeleteOrganizationPresetRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return DeleteOrganizationPresetRequestDto(
      presetId: json['preset_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'delete_organization_preset',
    'preset_id': presetId,
  };
}

final class RestoreDefaultOrganizationPresetsRequestDto
    extends ManagementRequestDto {
  const RestoreDefaultOrganizationPresetsRequestDto();

  @override
  String get cmd => 'restore_default_organization_presets';

  factory RestoreDefaultOrganizationPresetsRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return const RestoreDefaultOrganizationPresetsRequestDto();
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'restore_default_organization_presets',
  };
}

final class GetContractLocalPolicyRequestDto extends ManagementRequestDto {
  final String contractId;

  const GetContractLocalPolicyRequestDto({required this.contractId});

  @override
  String get cmd => 'get_contract_local_policy';

  factory GetContractLocalPolicyRequestDto.fromJson(Map<String, dynamic> json) {
    return GetContractLocalPolicyRequestDto(
      contractId: json['contract_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'get_contract_local_policy',
    'contract_id': contractId,
  };
}

final class UpdateContractLocalPolicyRequestDto extends ManagementRequestDto {
  final CollisionPolicyDto? collisionPolicy;
  final String contractId;
  final String? destinationRoot;
  final String? presetId;
  final RoutingRuleDto? routingRule;
  final bool? shareLayoutPreviewWithSender;

  const UpdateContractLocalPolicyRequestDto({
    this.collisionPolicy,
    required this.contractId,
    this.destinationRoot,
    this.presetId,
    this.routingRule,
    this.shareLayoutPreviewWithSender,
  });

  @override
  String get cmd => 'update_contract_local_policy';

  factory UpdateContractLocalPolicyRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return UpdateContractLocalPolicyRequestDto(
      collisionPolicy: json['collision_policy'] == null
          ? null
          : CollisionPolicyDto.fromWire(json['collision_policy'].toString()),
      contractId: json['contract_id'].toString(),
      destinationRoot: json['destination_root']?.toString(),
      presetId: json['preset_id']?.toString(),
      routingRule: json['routing_rule'] == null
          ? null
          : RoutingRuleDto.fromJson(
              Map<String, dynamic>.from(json['routing_rule'] as Map),
            ),
      shareLayoutPreviewWithSender:
          json['share_layout_preview_with_sender'] as bool?,
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'update_contract_local_policy',
    if (collisionPolicy != null) 'collision_policy': collisionPolicy?.wireValue,
    'contract_id': contractId,
    if (destinationRoot != null) 'destination_root': destinationRoot,
    if (presetId != null) 'preset_id': presetId,
    if (routingRule != null) 'routing_rule': routingRule?.toJson(),
    if (shareLayoutPreviewWithSender != null)
      'share_layout_preview_with_sender': shareLayoutPreviewWithSender,
  };
}

final class ProposeContractRequestDto extends ManagementRequestDto {
  final Map<String, String> localSourceBindings;
  final ContractDocumentDto proposal;

  const ProposeContractRequestDto({
    required this.localSourceBindings,
    required this.proposal,
  });

  @override
  String get cmd => 'propose_contract';

  factory ProposeContractRequestDto.fromJson(Map<String, dynamic> json) {
    return ProposeContractRequestDto(
      localSourceBindings:
          (json['local_source_bindings'] as Map<String, dynamic>).map(
            (k, v) => MapEntry(k, v.toString()),
          ),
      proposal: ContractDocumentDto.fromJson(
        Map<String, dynamic>.from(json['proposal'] as Map),
      ),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'propose_contract',
    'local_source_bindings': localSourceBindings.map((k, v) => MapEntry(k, v)),
    'proposal': proposal.toJson(),
  };
}

final class TargetApproveContractRequestDto extends ManagementRequestDto {
  final CollisionPolicyDto? collisionPolicy;
  final Map<String, RoutingRuleDto> localRoutingRules;
  final Map<String, String> localTargetEndpoints;
  final String? presetId;
  final ContractDocumentDto proposal;
  final bool shareLayoutPreviewWithSender;
  final Map<String, TargetMappingTermsDto> targetTerms;

  const TargetApproveContractRequestDto({
    this.collisionPolicy,
    this.localRoutingRules = const {},
    required this.localTargetEndpoints,
    this.presetId,
    required this.proposal,
    this.shareLayoutPreviewWithSender = false,
    required this.targetTerms,
  });

  @override
  String get cmd => 'target_approve_contract';

  factory TargetApproveContractRequestDto.fromJson(Map<String, dynamic> json) {
    return TargetApproveContractRequestDto(
      collisionPolicy: json['collision_policy'] == null
          ? null
          : CollisionPolicyDto.fromWire(json['collision_policy'].toString()),
      localRoutingRules: json['local_routing_rules'] == null
          ? const {}
          : (json['local_routing_rules'] as Map<String, dynamic>).map(
              (k, v) => MapEntry(
                k,
                RoutingRuleDto.fromJson(Map<String, dynamic>.from(v as Map)),
              ),
            ),
      localTargetEndpoints:
          (json['local_target_endpoints'] as Map<String, dynamic>).map(
            (k, v) => MapEntry(k, v.toString()),
          ),
      presetId: json['preset_id']?.toString(),
      proposal: ContractDocumentDto.fromJson(
        Map<String, dynamic>.from(json['proposal'] as Map),
      ),
      shareLayoutPreviewWithSender:
          json['share_layout_preview_with_sender'] == null
          ? false
          : json['share_layout_preview_with_sender'] as bool,
      targetTerms: (json['target_terms'] as Map<String, dynamic>).map(
        (k, v) => MapEntry(
          k,
          TargetMappingTermsDto.fromJson(Map<String, dynamic>.from(v as Map)),
        ),
      ),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'target_approve_contract',
    if (collisionPolicy != null) 'collision_policy': collisionPolicy?.wireValue,
    'local_routing_rules': localRoutingRules.map(
      (k, v) => MapEntry(k, v.toJson()),
    ),
    'local_target_endpoints': localTargetEndpoints.map(
      (k, v) => MapEntry(k, v),
    ),
    if (presetId != null) 'preset_id': presetId,
    'proposal': proposal.toJson(),
    'share_layout_preview_with_sender': shareLayoutPreviewWithSender,
    'target_terms': targetTerms.map((k, v) => MapEntry(k, v.toJson())),
  };
}

final class TargetRejectContractRequestDto extends ManagementRequestDto {
  final ContractDocumentDto proposal;
  final String reason;

  const TargetRejectContractRequestDto({
    required this.proposal,
    required this.reason,
  });

  @override
  String get cmd => 'target_reject_contract';

  factory TargetRejectContractRequestDto.fromJson(Map<String, dynamic> json) {
    return TargetRejectContractRequestDto(
      proposal: ContractDocumentDto.fromJson(
        Map<String, dynamic>.from(json['proposal'] as Map),
      ),
      reason: json['reason'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'target_reject_contract',
    'proposal': proposal.toJson(),
    'reason': reason,
  };
}

final class SourceConfirmContractRequestDto extends ManagementRequestDto {
  final ContractDocumentDto completedDoc;
  final ContentDigestDto expectedTargetDigest;

  const SourceConfirmContractRequestDto({
    required this.completedDoc,
    required this.expectedTargetDigest,
  });

  @override
  String get cmd => 'source_confirm_contract';

  factory SourceConfirmContractRequestDto.fromJson(Map<String, dynamic> json) {
    return SourceConfirmContractRequestDto(
      completedDoc: ContractDocumentDto.fromJson(
        Map<String, dynamic>.from(json['completed_doc'] as Map),
      ),
      expectedTargetDigest: ContentDigestDto.fromJson(
        Map<String, dynamic>.from(json['expected_target_digest'] as Map),
      ),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'source_confirm_contract',
    'completed_doc': completedDoc.toJson(),
    'expected_target_digest': expectedTargetDigest.toJson(),
  };
}

final class TargetActivateConfirmedContractRequestDto
    extends ManagementRequestDto {
  final ContentDigestDto confirmedDigest;
  final String contractId;
  final int revision;

  const TargetActivateConfirmedContractRequestDto({
    required this.confirmedDigest,
    required this.contractId,
    required this.revision,
  });

  @override
  String get cmd => 'target_activate_confirmed_contract';

  factory TargetActivateConfirmedContractRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return TargetActivateConfirmedContractRequestDto(
      confirmedDigest: ContentDigestDto.fromJson(
        Map<String, dynamic>.from(json['confirmed_digest'] as Map),
      ),
      contractId: json['contract_id'].toString(),
      revision: (json['revision'] as num).toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'target_activate_confirmed_contract',
    'confirmed_digest': confirmedDigest.toJson(),
    'contract_id': contractId,
    'revision': revision,
  };
}

final class PauseContractRequestDto extends ManagementRequestDto {
  final String contractId;
  final int revision;

  const PauseContractRequestDto({
    required this.contractId,
    required this.revision,
  });

  @override
  String get cmd => 'pause_contract';

  factory PauseContractRequestDto.fromJson(Map<String, dynamic> json) {
    return PauseContractRequestDto(
      contractId: json['contract_id'].toString(),
      revision: (json['revision'] as num).toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'pause_contract',
    'contract_id': contractId,
    'revision': revision,
  };
}

final class ResumeContractRequestDto extends ManagementRequestDto {
  final String contractId;
  final int revision;

  const ResumeContractRequestDto({
    required this.contractId,
    required this.revision,
  });

  @override
  String get cmd => 'resume_contract';

  factory ResumeContractRequestDto.fromJson(Map<String, dynamic> json) {
    return ResumeContractRequestDto(
      contractId: json['contract_id'].toString(),
      revision: (json['revision'] as num).toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'resume_contract',
    'contract_id': contractId,
    'revision': revision,
  };
}

final class RevokeContractRequestDto extends ManagementRequestDto {
  final String contractId;
  final int revision;

  const RevokeContractRequestDto({
    required this.contractId,
    required this.revision,
  });

  @override
  String get cmd => 'revoke_contract';

  factory RevokeContractRequestDto.fromJson(Map<String, dynamic> json) {
    return RevokeContractRequestDto(
      contractId: json['contract_id'].toString(),
      revision: (json['revision'] as num).toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'revoke_contract',
    'contract_id': contractId,
    'revision': revision,
  };
}

final class DeleteContractRequestDto extends ManagementRequestDto {
  final String contractId;
  final int revision;

  const DeleteContractRequestDto({
    required this.contractId,
    required this.revision,
  });

  @override
  String get cmd => 'delete_contract';

  factory DeleteContractRequestDto.fromJson(Map<String, dynamic> json) {
    return DeleteContractRequestDto(
      contractId: json['contract_id'].toString(),
      revision: (json['revision'] as num).toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'delete_contract',
    'contract_id': contractId,
    'revision': revision,
  };
}

final class ReconcilePeerContractsRequestDto extends ManagementRequestDto {
  final String? peerDeviceId;

  const ReconcilePeerContractsRequestDto({this.peerDeviceId});

  @override
  String get cmd => 'reconcile_peer_contracts';

  factory ReconcilePeerContractsRequestDto.fromJson(Map<String, dynamic> json) {
    return ReconcilePeerContractsRequestDto(
      peerDeviceId: json['peer_device_id']?.toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'reconcile_peer_contracts',
    if (peerDeviceId != null) 'peer_device_id': peerDeviceId,
  };
}

final class DiscoverLanPeersRequestDto extends ManagementRequestDto {
  final int? discoveryPort;
  final int? timeoutMs;

  const DiscoverLanPeersRequestDto({this.discoveryPort, this.timeoutMs});

  @override
  String get cmd => 'discover_lan_peers';

  factory DiscoverLanPeersRequestDto.fromJson(Map<String, dynamic> json) {
    return DiscoverLanPeersRequestDto(
      discoveryPort: (json['discovery_port'] as num?)?.toInt(),
      timeoutMs: (json['timeout_ms'] as num?)?.toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'discover_lan_peers',
    if (discoveryPort != null) 'discovery_port': discoveryPort,
    if (timeoutMs != null) 'timeout_ms': timeoutMs,
  };
}

final class SetLanDiscoveryResponderRequestDto extends ManagementRequestDto {
  final int? discoveryPort;
  final bool enabled;

  const SetLanDiscoveryResponderRequestDto({
    this.discoveryPort,
    required this.enabled,
  });

  @override
  String get cmd => 'set_lan_discovery_responder';

  factory SetLanDiscoveryResponderRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return SetLanDiscoveryResponderRequestDto(
      discoveryPort: (json['discovery_port'] as num?)?.toInt(),
      enabled: json['enabled'] as bool,
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'set_lan_discovery_responder',
    if (discoveryPort != null) 'discovery_port': discoveryPort,
    'enabled': enabled,
  };
}

final class ListDiscoveredPeersRequestDto extends ManagementRequestDto {
  const ListDiscoveredPeersRequestDto();

  @override
  String get cmd => 'list_discovered_peers';

  factory ListDiscoveredPeersRequestDto.fromJson(Map<String, dynamic> json) {
    return const ListDiscoveredPeersRequestDto();
  }

  @override
  Map<String, dynamic> toJson() => {'cmd': 'list_discovered_peers'};
}

final class GetActiveTransfersRequestDto extends ManagementRequestDto {
  const GetActiveTransfersRequestDto();

  @override
  String get cmd => 'get_active_transfers';

  factory GetActiveTransfersRequestDto.fromJson(Map<String, dynamic> json) {
    return const GetActiveTransfersRequestDto();
  }

  @override
  Map<String, dynamic> toJson() => {'cmd': 'get_active_transfers'};
}

final class CancelActiveTransfersRequestDto extends ManagementRequestDto {
  const CancelActiveTransfersRequestDto();

  @override
  String get cmd => 'cancel_active_transfers';

  factory CancelActiveTransfersRequestDto.fromJson(Map<String, dynamic> json) {
    return const CancelActiveTransfersRequestDto();
  }

  @override
  Map<String, dynamic> toJson() => {'cmd': 'cancel_active_transfers'};
}

final class RunScanAndCaptureRequestDto extends ManagementRequestDto {
  final String collectionId;
  final ScanAndCaptureOptionsDto options;

  const RunScanAndCaptureRequestDto({
    required this.collectionId,
    required this.options,
  });

  @override
  String get cmd => 'run_scan_and_capture';

  factory RunScanAndCaptureRequestDto.fromJson(Map<String, dynamic> json) {
    return RunScanAndCaptureRequestDto(
      collectionId: json['collection_id'].toString(),
      options: ScanAndCaptureOptionsDto.fromJson(
        Map<String, dynamic>.from(json['options'] as Map),
      ),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'run_scan_and_capture',
    'collection_id': collectionId,
    'options': options.toJson(),
  };
}

final class RunLocalIngestionRequestDto extends ManagementRequestDto {
  final String contractId;
  final int revision;

  const RunLocalIngestionRequestDto({
    required this.contractId,
    required this.revision,
  });

  @override
  String get cmd => 'run_local_ingestion';

  factory RunLocalIngestionRequestDto.fromJson(Map<String, dynamic> json) {
    return RunLocalIngestionRequestDto(
      contractId: json['contract_id'].toString(),
      revision: (json['revision'] as num).toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'run_local_ingestion',
    'contract_id': contractId,
    'revision': revision,
  };
}

final class RunRemoteIngestionRequestDto extends ManagementRequestDto {
  final String contractId;
  final int revision;
  final String targetAddr;

  const RunRemoteIngestionRequestDto({
    required this.contractId,
    required this.revision,
    required this.targetAddr,
  });

  @override
  String get cmd => 'run_remote_ingestion';

  factory RunRemoteIngestionRequestDto.fromJson(Map<String, dynamic> json) {
    return RunRemoteIngestionRequestDto(
      contractId: json['contract_id'].toString(),
      revision: (json['revision'] as num).toInt(),
      targetAddr: json['target_addr'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'run_remote_ingestion',
    'contract_id': contractId,
    'revision': revision,
    'target_addr': targetAddr,
  };
}

final class GetContractProgressRequestDto extends ManagementRequestDto {
  final String contractId;
  final int revision;

  const GetContractProgressRequestDto({
    required this.contractId,
    required this.revision,
  });

  @override
  String get cmd => 'get_contract_progress';

  factory GetContractProgressRequestDto.fromJson(Map<String, dynamic> json) {
    return GetContractProgressRequestDto(
      contractId: json['contract_id'].toString(),
      revision: (json['revision'] as num).toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'get_contract_progress',
    'contract_id': contractId,
    'revision': revision,
  };
}

final class ListDeliveriesRequestDto extends ManagementRequestDto {
  final String contractId;
  final int revision;

  const ListDeliveriesRequestDto({
    required this.contractId,
    required this.revision,
  });

  @override
  String get cmd => 'list_deliveries';

  factory ListDeliveriesRequestDto.fromJson(Map<String, dynamic> json) {
    return ListDeliveriesRequestDto(
      contractId: json['contract_id'].toString(),
      revision: (json['revision'] as num).toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'list_deliveries',
    'contract_id': contractId,
    'revision': revision,
  };
}

final class ListArchiveCatalogRequestDto extends ManagementRequestDto {
  const ListArchiveCatalogRequestDto();

  @override
  String get cmd => 'list_archive_catalog';

  factory ListArchiveCatalogRequestDto.fromJson(Map<String, dynamic> json) {
    return const ListArchiveCatalogRequestDto();
  }

  @override
  Map<String, dynamic> toJson() => {'cmd': 'list_archive_catalog'};
}

final class QueryReceivedDestinationSummariesRequestDto
    extends ManagementRequestDto {
  const QueryReceivedDestinationSummariesRequestDto();

  @override
  String get cmd => 'query_received_destination_summaries';

  factory QueryReceivedDestinationSummariesRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return const QueryReceivedDestinationSummariesRequestDto();
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'query_received_destination_summaries',
  };
}

final class ExportArchiveEntryRequestDto extends ManagementRequestDto {
  final String archiveEntryId;
  final String destinationPath;

  const ExportArchiveEntryRequestDto({
    required this.archiveEntryId,
    required this.destinationPath,
  });

  @override
  String get cmd => 'export_archive_entry';

  factory ExportArchiveEntryRequestDto.fromJson(Map<String, dynamic> json) {
    return ExportArchiveEntryRequestDto(
      archiveEntryId: json['archive_entry_id'].toString(),
      destinationPath: json['destination_path'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'export_archive_entry',
    'archive_entry_id': archiveEntryId,
    'destination_path': destinationPath,
  };
}

final class EvictSpoolObjectRequestDto extends ManagementRequestDto {
  final String spoolObjectId;

  const EvictSpoolObjectRequestDto({required this.spoolObjectId});

  @override
  String get cmd => 'evict_spool_object';

  factory EvictSpoolObjectRequestDto.fromJson(Map<String, dynamic> json) {
    return EvictSpoolObjectRequestDto(
      spoolObjectId: json['spool_object_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'evict_spool_object',
    'spool_object_id': spoolObjectId,
  };
}

final class QueryAuditEventsRequestDto extends ManagementRequestDto {
  final int afterSeqNo;

  const QueryAuditEventsRequestDto({required this.afterSeqNo});

  @override
  String get cmd => 'query_audit_events';

  factory QueryAuditEventsRequestDto.fromJson(Map<String, dynamic> json) {
    return QueryAuditEventsRequestDto(
      afterSeqNo: (json['after_seq_no'] as num).toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'query_audit_events',
    'after_seq_no': afterSeqNo,
  };
}

final class GetRecentLogsRequestDto extends ManagementRequestDto {
  final int afterSeqNo;
  final int? limit;

  const GetRecentLogsRequestDto({required this.afterSeqNo, this.limit});

  @override
  String get cmd => 'get_recent_logs';

  factory GetRecentLogsRequestDto.fromJson(Map<String, dynamic> json) {
    return GetRecentLogsRequestDto(
      afterSeqNo: (json['after_seq_no'] as num).toInt(),
      limit: (json['limit'] as num?)?.toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'get_recent_logs',
    'after_seq_no': afterSeqNo,
    if (limit != null) 'limit': limit,
  };
}

final class UpdateDisplayNameRequestDto extends ManagementRequestDto {
  final String displayName;

  const UpdateDisplayNameRequestDto({required this.displayName});

  @override
  String get cmd => 'update_display_name';

  factory UpdateDisplayNameRequestDto.fromJson(Map<String, dynamic> json) {
    return UpdateDisplayNameRequestDto(
      displayName: json['display_name'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'update_display_name',
    'display_name': displayName,
  };
}

final class UpdatePeerEndpointRequestDto extends ManagementRequestDto {
  final String? endpointAddr;
  final String peerDeviceId;

  const UpdatePeerEndpointRequestDto({
    this.endpointAddr,
    required this.peerDeviceId,
  });

  @override
  String get cmd => 'update_peer_endpoint';

  factory UpdatePeerEndpointRequestDto.fromJson(Map<String, dynamic> json) {
    return UpdatePeerEndpointRequestDto(
      endpointAddr: json['endpoint_addr']?.toString(),
      peerDeviceId: json['peer_device_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'update_peer_endpoint',
    if (endpointAddr != null) 'endpoint_addr': endpointAddr,
    'peer_device_id': peerDeviceId,
  };
}

final class SetPeerAliasRequestDto extends ManagementRequestDto {
  final String? alias;
  final String peerDeviceId;

  const SetPeerAliasRequestDto({this.alias, required this.peerDeviceId});

  @override
  String get cmd => 'set_peer_alias';

  factory SetPeerAliasRequestDto.fromJson(Map<String, dynamic> json) {
    return SetPeerAliasRequestDto(
      alias: json['alias']?.toString(),
      peerDeviceId: json['peer_device_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'set_peer_alias',
    if (alias != null) 'alias': alias,
    'peer_device_id': peerDeviceId,
  };
}

final class SetContractAliasRequestDto extends ManagementRequestDto {
  final String? alias;
  final String contractId;

  const SetContractAliasRequestDto({this.alias, required this.contractId});

  @override
  String get cmd => 'set_contract_alias';

  factory SetContractAliasRequestDto.fromJson(Map<String, dynamic> json) {
    return SetContractAliasRequestDto(
      alias: json['alias']?.toString(),
      contractId: json['contract_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'set_contract_alias',
    if (alias != null) 'alias': alias,
    'contract_id': contractId,
  };
}

final class AcknowledgeMissingEntriesRequestDto extends ManagementRequestDto {
  final List<String>? archiveEntryIds;
  final String contractId;

  const AcknowledgeMissingEntriesRequestDto({
    this.archiveEntryIds,
    required this.contractId,
  });

  @override
  String get cmd => 'acknowledge_missing_entries';

  factory AcknowledgeMissingEntriesRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return AcknowledgeMissingEntriesRequestDto(
      archiveEntryIds: json['archive_entry_ids'] == null
          ? null
          : (json['archive_entry_ids'] as List<dynamic>)
                .map((e) => e.toString())
                .toList(),
      contractId: json['contract_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'acknowledge_missing_entries',
    if (archiveEntryIds != null)
      'archive_entry_ids': archiveEntryIds?.map((e) => e).toList(),
    'contract_id': contractId,
  };
}

final class FetchPeerContractRevisionRequestDto extends ManagementRequestDto {
  final String contractId;
  final int revision;

  const FetchPeerContractRevisionRequestDto({
    required this.contractId,
    required this.revision,
  });

  @override
  String get cmd => 'fetch_peer_contract_revision';

  factory FetchPeerContractRevisionRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return FetchPeerContractRevisionRequestDto(
      contractId: json['contract_id'].toString(),
      revision: (json['revision'] as num).toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'fetch_peer_contract_revision',
    'contract_id': contractId,
    'revision': revision,
  };
}

final class GetContractBindingsRequestDto extends ManagementRequestDto {
  final String contractId;

  const GetContractBindingsRequestDto({required this.contractId});

  @override
  String get cmd => 'get_contract_bindings';

  factory GetContractBindingsRequestDto.fromJson(Map<String, dynamic> json) {
    return GetContractBindingsRequestDto(
      contractId: json['contract_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'get_contract_bindings',
    'contract_id': contractId,
  };
}

final class UpdateContractTargetRootRequestDto extends ManagementRequestDto {
  final String archiveRoot;
  final String contractId;

  const UpdateContractTargetRootRequestDto({
    required this.archiveRoot,
    required this.contractId,
  });

  @override
  String get cmd => 'update_contract_target_root';

  factory UpdateContractTargetRootRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return UpdateContractTargetRootRequestDto(
      archiveRoot: json['archive_root'].toString(),
      contractId: json['contract_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'update_contract_target_root',
    'archive_root': archiveRoot,
    'contract_id': contractId,
  };
}

final class ValidateContractDestinationRequestDto extends ManagementRequestDto {
  final bool autoMigrate;
  final String contractId;
  final bool deepVerify;

  const ValidateContractDestinationRequestDto({
    this.autoMigrate = true,
    required this.contractId,
    this.deepVerify = false,
  });

  @override
  String get cmd => 'validate_contract_destination';

  factory ValidateContractDestinationRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return ValidateContractDestinationRequestDto(
      autoMigrate: json['auto_migrate'] == null
          ? true
          : json['auto_migrate'] as bool,
      contractId: json['contract_id'].toString(),
      deepVerify: json['deep_verify'] == null
          ? false
          : json['deep_verify'] as bool,
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'validate_contract_destination',
    'auto_migrate': autoMigrate,
    'contract_id': contractId,
    'deep_verify': deepVerify,
  };
}

final class CancelContractMigrationRequestDto extends ManagementRequestDto {
  final String contractId;

  const CancelContractMigrationRequestDto({required this.contractId});

  @override
  String get cmd => 'cancel_contract_migration';

  factory CancelContractMigrationRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return CancelContractMigrationRequestDto(
      contractId: json['contract_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'cancel_contract_migration',
    'contract_id': contractId,
  };
}

final class GetContractMigrationStatusRequestDto extends ManagementRequestDto {
  final String contractId;
  final bool includeItems;

  const GetContractMigrationStatusRequestDto({
    required this.contractId,
    this.includeItems = false,
  });

  @override
  String get cmd => 'get_contract_migration_status';

  factory GetContractMigrationStatusRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return GetContractMigrationStatusRequestDto(
      contractId: json['contract_id'].toString(),
      includeItems: json['include_items'] == null
          ? false
          : json['include_items'] as bool,
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'get_contract_migration_status',
    'contract_id': contractId,
    'include_items': includeItems,
  };
}

final class ListMigrationStatusesRequestDto extends ManagementRequestDto {
  const ListMigrationStatusesRequestDto();

  @override
  String get cmd => 'list_migration_statuses';

  factory ListMigrationStatusesRequestDto.fromJson(Map<String, dynamic> json) {
    return const ListMigrationStatusesRequestDto();
  }

  @override
  Map<String, dynamic> toJson() => {'cmd': 'list_migration_statuses'};
}

final class RequestContractRefreshRequestDto extends ManagementRequestDto {
  final List<String>? archiveEntryIds;
  final String contractId;

  const RequestContractRefreshRequestDto({
    this.archiveEntryIds,
    required this.contractId,
  });

  @override
  String get cmd => 'request_contract_refresh';

  factory RequestContractRefreshRequestDto.fromJson(Map<String, dynamic> json) {
    return RequestContractRefreshRequestDto(
      archiveEntryIds: json['archive_entry_ids'] == null
          ? null
          : (json['archive_entry_ids'] as List<dynamic>)
                .map((e) => e.toString())
                .toList(),
      contractId: json['contract_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'request_contract_refresh',
    if (archiveEntryIds != null)
      'archive_entry_ids': archiveEntryIds?.map((e) => e).toList(),
    'contract_id': contractId,
  };
}

final class GetContractRefreshStatusRequestDto extends ManagementRequestDto {
  final String contractId;

  const GetContractRefreshStatusRequestDto({required this.contractId});

  @override
  String get cmd => 'get_contract_refresh_status';

  factory GetContractRefreshStatusRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return GetContractRefreshStatusRequestDto(
      contractId: json['contract_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'get_contract_refresh_status',
    'contract_id': contractId,
  };
}

final class GetDefaultDestinationRootRequestDto extends ManagementRequestDto {
  const GetDefaultDestinationRootRequestDto();

  @override
  String get cmd => 'get_default_destination_root';

  factory GetDefaultDestinationRootRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return const GetDefaultDestinationRootRequestDto();
  }

  @override
  Map<String, dynamic> toJson() => {'cmd': 'get_default_destination_root'};
}

final class SetDefaultDestinationRootRequestDto extends ManagementRequestDto {
  final String destinationRoot;

  const SetDefaultDestinationRootRequestDto({required this.destinationRoot});

  @override
  String get cmd => 'set_default_destination_root';

  factory SetDefaultDestinationRootRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return SetDefaultDestinationRootRequestDto(
      destinationRoot: json['destination_root'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'set_default_destination_root',
    'destination_root': destinationRoot,
  };
}

final class ResolveSafSubfolderRequestDto extends ManagementRequestDto {
  final String rootUri;
  final String subfolderName;

  const ResolveSafSubfolderRequestDto({
    required this.rootUri,
    required this.subfolderName,
  });

  @override
  String get cmd => 'resolve_saf_subfolder';

  factory ResolveSafSubfolderRequestDto.fromJson(Map<String, dynamic> json) {
    return ResolveSafSubfolderRequestDto(
      rootUri: json['root_uri'].toString(),
      subfolderName: json['subfolder_name'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'resolve_saf_subfolder',
    'root_uri': rootUri,
    'subfolder_name': subfolderName,
  };
}

final class SetEphemeralPeerEndpointRequestDto extends ManagementRequestDto {
  final String endpointAddr;
  final String peerDeviceId;

  const SetEphemeralPeerEndpointRequestDto({
    required this.endpointAddr,
    required this.peerDeviceId,
  });

  @override
  String get cmd => 'set_ephemeral_peer_endpoint';

  factory SetEphemeralPeerEndpointRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return SetEphemeralPeerEndpointRequestDto(
      endpointAddr: json['endpoint_addr'].toString(),
      peerDeviceId: json['peer_device_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'set_ephemeral_peer_endpoint',
    'endpoint_addr': endpointAddr,
    'peer_device_id': peerDeviceId,
  };
}

final class ClearEphemeralPeerEndpointsRequestDto extends ManagementRequestDto {
  final String? peerDeviceId;

  const ClearEphemeralPeerEndpointsRequestDto({this.peerDeviceId});

  @override
  String get cmd => 'clear_ephemeral_peer_endpoints';

  factory ClearEphemeralPeerEndpointsRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return ClearEphemeralPeerEndpointsRequestDto(
      peerDeviceId: json['peer_device_id']?.toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'clear_ephemeral_peer_endpoints',
    if (peerDeviceId != null) 'peer_device_id': peerDeviceId,
  };
}

final class ListEphemeralPeerEndpointsRequestDto extends ManagementRequestDto {
  const ListEphemeralPeerEndpointsRequestDto();

  @override
  String get cmd => 'list_ephemeral_peer_endpoints';

  factory ListEphemeralPeerEndpointsRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return const ListEphemeralPeerEndpointsRequestDto();
  }

  @override
  Map<String, dynamic> toJson() => {'cmd': 'list_ephemeral_peer_endpoints'};
}

final class GetOrCreateDirectLinkCredentialsRequestDto
    extends ManagementRequestDto {
  const GetOrCreateDirectLinkCredentialsRequestDto();

  @override
  String get cmd => 'get_or_create_direct_link_credentials';

  factory GetOrCreateDirectLinkCredentialsRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return const GetOrCreateDirectLinkCredentialsRequestDto();
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'get_or_create_direct_link_credentials',
  };
}

final class RotateDirectLinkCredentialsRequestDto extends ManagementRequestDto {
  const RotateDirectLinkCredentialsRequestDto();

  @override
  String get cmd => 'rotate_direct_link_credentials';

  factory RotateDirectLinkCredentialsRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return const RotateDirectLinkCredentialsRequestDto();
  }

  @override
  Map<String, dynamic> toJson() => {'cmd': 'rotate_direct_link_credentials'};
}

final class SavePeerDirectCredentialsRequestDto extends ManagementRequestDto {
  final String passphrase;
  final String peerDeviceId;
  final String ssid;

  const SavePeerDirectCredentialsRequestDto({
    required this.passphrase,
    required this.peerDeviceId,
    required this.ssid,
  });

  @override
  String get cmd => 'save_peer_direct_credentials';

  factory SavePeerDirectCredentialsRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return SavePeerDirectCredentialsRequestDto(
      passphrase: json['passphrase'].toString(),
      peerDeviceId: json['peer_device_id'].toString(),
      ssid: json['ssid'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'save_peer_direct_credentials',
    'passphrase': passphrase,
    'peer_device_id': peerDeviceId,
    'ssid': ssid,
  };
}

final class GetPeerDirectCredentialsRequestDto extends ManagementRequestDto {
  final String peerDeviceId;

  const GetPeerDirectCredentialsRequestDto({required this.peerDeviceId});

  @override
  String get cmd => 'get_peer_direct_credentials';

  factory GetPeerDirectCredentialsRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return GetPeerDirectCredentialsRequestDto(
      peerDeviceId: json['peer_device_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'get_peer_direct_credentials',
    'peer_device_id': peerDeviceId,
  };
}

final class ListPeerDirectCredentialIdsRequestDto extends ManagementRequestDto {
  const ListPeerDirectCredentialIdsRequestDto();

  @override
  String get cmd => 'list_peer_direct_credential_ids';

  factory ListPeerDirectCredentialIdsRequestDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return const ListPeerDirectCredentialIdsRequestDto();
  }

  @override
  Map<String, dynamic> toJson() => {'cmd': 'list_peer_direct_credential_ids'};
}

final class AnnounceDirectPresenceRequestDto extends ManagementRequestDto {
  final int? discoveryPort;
  final String targetHostIp;

  const AnnounceDirectPresenceRequestDto({
    this.discoveryPort,
    required this.targetHostIp,
  });

  @override
  String get cmd => 'announce_direct_presence';

  factory AnnounceDirectPresenceRequestDto.fromJson(Map<String, dynamic> json) {
    return AnnounceDirectPresenceRequestDto(
      discoveryPort: (json['discovery_port'] as num?)?.toInt(),
      targetHostIp: json['target_host_ip'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'announce_direct_presence',
    if (discoveryPort != null) 'discovery_port': discoveryPort,
    'target_host_ip': targetHostIp,
  };
}

final class QuerySyncFeedRequestDto extends ManagementRequestDto {
  final int? beforeSeq;
  final String? contractId;
  final SyncFeedFilterDto? filter;
  final int? limit;
  final String? peerDeviceId;

  const QuerySyncFeedRequestDto({
    this.beforeSeq,
    this.contractId,
    this.filter,
    this.limit,
    this.peerDeviceId,
  });

  @override
  String get cmd => 'query_sync_feed';

  factory QuerySyncFeedRequestDto.fromJson(Map<String, dynamic> json) {
    return QuerySyncFeedRequestDto(
      beforeSeq: (json['before_seq'] as num?)?.toInt(),
      contractId: json['contract_id']?.toString(),
      filter: json['filter'] == null
          ? null
          : SyncFeedFilterDto.fromWire(json['filter'].toString()),
      limit: (json['limit'] as num?)?.toInt(),
      peerDeviceId: json['peer_device_id']?.toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'query_sync_feed',
    if (beforeSeq != null) 'before_seq': beforeSeq,
    if (contractId != null) 'contract_id': contractId,
    if (filter != null) 'filter': filter?.wireValue,
    if (limit != null) 'limit': limit,
    if (peerDeviceId != null) 'peer_device_id': peerDeviceId,
  };
}

final class DismissFeedEventRequestDto extends ManagementRequestDto {
  final String eventId;

  const DismissFeedEventRequestDto({required this.eventId});

  @override
  String get cmd => 'dismiss_feed_event';

  factory DismissFeedEventRequestDto.fromJson(Map<String, dynamic> json) {
    return DismissFeedEventRequestDto(eventId: json['event_id'].toString());
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'dismiss_feed_event',
    'event_id': eventId,
  };
}

final class ExportDatabaseBackupRequestDto extends ManagementRequestDto {
  final bool includeHistory;
  final String? outputPath;
  final String? passphrase;

  const ExportDatabaseBackupRequestDto({
    this.includeHistory = false,
    this.outputPath,
    this.passphrase,
  });

  @override
  String get cmd => 'export_database_backup';

  factory ExportDatabaseBackupRequestDto.fromJson(Map<String, dynamic> json) {
    return ExportDatabaseBackupRequestDto(
      includeHistory: json['include_history'] == null
          ? false
          : json['include_history'] as bool,
      outputPath: json['output_path']?.toString(),
      passphrase: json['passphrase']?.toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'export_database_backup',
    'include_history': includeHistory,
    if (outputPath != null) 'output_path': outputPath,
    if (passphrase != null) 'passphrase': passphrase,
  };
}

final class ImportDatabaseBackupRequestDto extends ManagementRequestDto {
  final String? backupJson;
  final String? inputPath;
  final String? passphrase;

  const ImportDatabaseBackupRequestDto({
    this.backupJson,
    this.inputPath,
    this.passphrase,
  });

  @override
  String get cmd => 'import_database_backup';

  factory ImportDatabaseBackupRequestDto.fromJson(Map<String, dynamic> json) {
    return ImportDatabaseBackupRequestDto(
      backupJson: json['backup_json']?.toString(),
      inputPath: json['input_path']?.toString(),
      passphrase: json['passphrase']?.toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'import_database_backup',
    if (backupJson != null) 'backup_json': backupJson,
    if (inputPath != null) 'input_path': inputPath,
    if (passphrase != null) 'passphrase': passphrase,
  };
}

final class SubscribeEventsRequestDto extends ManagementRequestDto {
  final int? afterSeq;

  const SubscribeEventsRequestDto({this.afterSeq});

  @override
  String get cmd => 'subscribe_events';

  factory SubscribeEventsRequestDto.fromJson(Map<String, dynamic> json) {
    return SubscribeEventsRequestDto(
      afterSeq: (json['after_seq'] as num?)?.toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'subscribe_events',
    if (afterSeq != null) 'after_seq': afterSeq,
  };
}

final class GetSchedulerStatusRequestDto extends ManagementRequestDto {
  const GetSchedulerStatusRequestDto();

  @override
  String get cmd => 'get_scheduler_status';

  factory GetSchedulerStatusRequestDto.fromJson(Map<String, dynamic> json) {
    return const GetSchedulerStatusRequestDto();
  }

  @override
  Map<String, dynamic> toJson() => {'cmd': 'get_scheduler_status'};
}

final class UpdateSchedulerConfigRequestDto extends ManagementRequestDto {
  final SchedulerConfigDto config;

  const UpdateSchedulerConfigRequestDto({required this.config});

  @override
  String get cmd => 'update_scheduler_config';

  factory UpdateSchedulerConfigRequestDto.fromJson(Map<String, dynamic> json) {
    return UpdateSchedulerConfigRequestDto(
      config: SchedulerConfigDto.fromJson(
        Map<String, dynamic>.from(json['config'] as Map),
      ),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'update_scheduler_config',
    'config': config.toJson(),
  };
}

final class TriggerSyncNowRequestDto extends ManagementRequestDto {
  final bool awaitCompletion;
  final String contractId;
  final int revision;

  const TriggerSyncNowRequestDto({
    this.awaitCompletion = false,
    required this.contractId,
    required this.revision,
  });

  @override
  String get cmd => 'trigger_sync_now';

  factory TriggerSyncNowRequestDto.fromJson(Map<String, dynamic> json) {
    return TriggerSyncNowRequestDto(
      awaitCompletion: json['await_completion'] == null
          ? false
          : json['await_completion'] as bool,
      contractId: json['contract_id'].toString(),
      revision: (json['revision'] as num).toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'trigger_sync_now',
    'await_completion': awaitCompletion,
    'contract_id': contractId,
    'revision': revision,
  };
}

final class TriggerSyncAllRequestDto extends ManagementRequestDto {
  const TriggerSyncAllRequestDto();

  @override
  String get cmd => 'trigger_sync_all';

  factory TriggerSyncAllRequestDto.fromJson(Map<String, dynamic> json) {
    return const TriggerSyncAllRequestDto();
  }

  @override
  Map<String, dynamic> toJson() => {'cmd': 'trigger_sync_all'};
}

final class NotifyNetworkStateRequestDto extends ManagementRequestDto {
  final bool online;
  final NetworkTransportKindDto transport;

  const NotifyNetworkStateRequestDto({
    required this.online,
    required this.transport,
  });

  @override
  String get cmd => 'notify_network_state';

  factory NotifyNetworkStateRequestDto.fromJson(Map<String, dynamic> json) {
    return NotifyNetworkStateRequestDto(
      online: json['online'] as bool,
      transport: NetworkTransportKindDto.fromWire(json['transport'].toString()),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'notify_network_state',
    'online': online,
    'transport': transport.wireValue,
  };
}

final class SetAppForegroundRequestDto extends ManagementRequestDto {
  final bool foreground;

  const SetAppForegroundRequestDto({required this.foreground});

  @override
  String get cmd => 'set_app_foreground';

  factory SetAppForegroundRequestDto.fromJson(Map<String, dynamic> json) {
    return SetAppForegroundRequestDto(foreground: json['foreground'] as bool);
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'set_app_foreground',
    'foreground': foreground,
  };
}

final class NotifySourceHintRequestDto extends ManagementRequestDto {
  final String? collectionId;
  final String? treeUri;

  const NotifySourceHintRequestDto({this.collectionId, this.treeUri});

  @override
  String get cmd => 'notify_source_hint';

  factory NotifySourceHintRequestDto.fromJson(Map<String, dynamic> json) {
    return NotifySourceHintRequestDto(
      collectionId: json['collection_id']?.toString(),
      treeUri: json['tree_uri']?.toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'cmd': 'notify_source_hint',
    if (collectionId != null) 'collection_id': collectionId,
    if (treeUri != null) 'tree_uri': treeUri,
  };
}

final class ShutdownDaemonRequestDto extends ManagementRequestDto {
  const ShutdownDaemonRequestDto();

  @override
  String get cmd => 'shutdown_daemon';

  factory ShutdownDaemonRequestDto.fromJson(Map<String, dynamic> json) {
    return const ShutdownDaemonRequestDto();
  }

  @override
  Map<String, dynamic> toJson() => {'cmd': 'shutdown_daemon'};
}

sealed class ManagementResponseDto {
  const ManagementResponseDto();
  String get status;
  Map<String, dynamic> toJson();

  factory ManagementResponseDto.fromJson(Map<String, dynamic> json) {
    final status = json['status']?.toString();
    switch (status) {
      case 'diagnostics':
        return DiagnosticsResponseDto.fromJson(json);
      case 'pairing_offer':
        return PairingOfferResponseDto.fromJson(json);
      case 'pairing_offer_v2':
        return PairingOfferV2ResponseDto.fromJson(json);
      case 'pairing_session_cancelled':
        return PairingSessionCancelledResponseDto.fromJson(json);
      case 'pending_pairing_requests':
        return PendingPairingRequestsResponseDto.fromJson(json);
      case 'pending_pairing_rejected':
        return PendingPairingRejectedResponseDto.fromJson(json);
      case 'outbound_pairing_initiated':
        return OutboundPairingInitiatedResponseDto.fromJson(json);
      case 'outbound_pairing_status':
        return OutboundPairingStatusResponseDto.fromJson(json);
      case 'peer_paired':
        return PeerPairedResponseDto.fromJson(json);
      case 'peer_revoked':
        return PeerRevokedResponseDto.fromJson(json);
      case 'peer_deleted':
        return PeerDeletedResponseDto.fromJson(json);
      case 'trusted_peers':
        return TrustedPeersResponseDto.fromJson(json);
      case 'credentials_rotated':
        return CredentialsRotatedResponseDto.fromJson(json);
      case 'token_revoked':
        return TokenRevokedResponseDto.fromJson(json);
      case 'source_collection_registered':
        return SourceCollectionRegisteredResponseDto.fromJson(json);
      case 'source_collections':
        return SourceCollectionsResponseDto.fromJson(json);
      case 'indexed_files':
        return IndexedFilesResponseDto.fromJson(json);
      case 'peer_capabilities':
        return PeerCapabilitiesResponseDto.fromJson(json);
      case 'contracts':
        return ContractsResponseDto.fromJson(json);
      case 'routing_preview':
        return RoutingPreviewResponseDto.fromJson(json);
      case 'file_type_mappings':
        return FileTypeMappingsResponseDto.fromJson(json);
      case 'file_type_mapping':
        return FileTypeMappingResponseDto.fromJson(json);
      case 'file_type_mapping_deleted':
        return FileTypeMappingDeletedResponseDto.fromJson(json);
      case 'organization_presets':
        return OrganizationPresetsResponseDto.fromJson(json);
      case 'organization_preset':
        return OrganizationPresetResponseDto.fromJson(json);
      case 'organization_preset_deleted':
        return OrganizationPresetDeletedResponseDto.fromJson(json);
      case 'contract_local_policy':
        return ContractLocalPolicyResponseDto.fromJson(json);
      case 'contract_revision':
        return ContractRevisionResponseDto.fromJson(json);
      case 'scan_completed':
        return ScanCompletedResponseDto.fromJson(json);
      case 'transfer_completed':
        return TransferCompletedResponseDto.fromJson(json);
      case 'contract_progress':
        return ContractProgressResponseDto.fromJson(json);
      case 'deliveries':
        return DeliveriesResponseDto.fromJson(json);
      case 'archive_catalog':
        return ArchiveCatalogResponseDto.fromJson(json);
      case 'received_destination_summaries':
        return ReceivedDestinationSummariesResponseDto.fromJson(json);
      case 'archive_entry_exported':
        return ArchiveEntryExportedResponseDto.fromJson(json);
      case 'spool_evicted':
        return SpoolEvictedResponseDto.fromJson(json);
      case 'audit_events':
        return AuditEventsResponseDto.fromJson(json);
      case 'recent_logs':
        return RecentLogsResponseDto.fromJson(json);
      case 'display_name_updated':
        return DisplayNameUpdatedResponseDto.fromJson(json);
      case 'peer_endpoint_updated':
        return PeerEndpointUpdatedResponseDto.fromJson(json);
      case 'peer_alias_updated':
        return PeerAliasUpdatedResponseDto.fromJson(json);
      case 'contract_alias_updated':
        return ContractAliasUpdatedResponseDto.fromJson(json);
      case 'peer_contract_revision':
        return PeerContractRevisionResponseDto.fromJson(json);
      case 'contract_bindings':
        return ContractBindingsResponseDto.fromJson(json);
      case 'contract_target_root_updated':
        return ContractTargetRootUpdatedResponseDto.fromJson(json);
      case 'migration_status':
        return MigrationStatusResponseDto.fromJson(json);
      case 'migration_statuses':
        return MigrationStatusesResponseDto.fromJson(json);
      case 'refresh_status':
        return RefreshStatusResponseDto.fromJson(json);
      case 'default_destination_root':
        return DefaultDestinationRootResponseDto.fromJson(json);
      case 'saf_subfolder_resolved':
        return SafSubfolderResolvedResponseDto.fromJson(json);
      case 'contract_deleted':
        return ContractDeletedResponseDto.fromJson(json);
      case 'contracts_reconciled':
        return ContractsReconciledResponseDto.fromJson(json);
      case 'lan_peers_discovered':
        return LanPeersDiscoveredResponseDto.fromJson(json);
      case 'lan_discovery_responder_state':
        return LanDiscoveryResponderStateResponseDto.fromJson(json);
      case 'discovered_peers':
        return DiscoveredPeersResponseDto.fromJson(json);
      case 'active_transfers':
        return ActiveTransfersResponseDto.fromJson(json);
      case 'active_transfers_cancelled':
        return ActiveTransfersCancelledResponseDto.fromJson(json);
      case 'ephemeral_peer_endpoint_updated':
        return EphemeralPeerEndpointUpdatedResponseDto.fromJson(json);
      case 'ephemeral_peer_endpoints_cleared':
        return EphemeralPeerEndpointsClearedResponseDto.fromJson(json);
      case 'ephemeral_peer_endpoints':
        return EphemeralPeerEndpointsResponseDto.fromJson(json);
      case 'direct_link_credentials':
        return DirectLinkCredentialsResponseDto.fromJson(json);
      case 'peer_direct_credentials_saved':
        return PeerDirectCredentialsSavedResponseDto.fromJson(json);
      case 'peer_direct_credentials':
        return PeerDirectCredentialsResponseDto.fromJson(json);
      case 'peer_direct_credential_ids':
        return PeerDirectCredentialIdsResponseDto.fromJson(json);
      case 'direct_presence_announced':
        return DirectPresenceAnnouncedResponseDto.fromJson(json);
      case 'sync_feed_page':
        return SyncFeedPageResponseDto.fromJson(json);
      case 'sync_feed_event_updated':
        return SyncFeedEventUpdatedResponseDto.fromJson(json);
      case 'database_backup_exported':
        return DatabaseBackupExportedResponseDto.fromJson(json);
      case 'database_backup_imported':
        return DatabaseBackupImportedResponseDto.fromJson(json);
      case 'event_subscription_started':
        return EventSubscriptionStartedResponseDto.fromJson(json);
      case 'scheduler_status':
        return SchedulerStatusResponseDto.fromJson(json);
      case 'sync_triggered':
        return SyncTriggeredResponseDto.fromJson(json);
      case 'sync_all_triggered':
        return SyncAllTriggeredResponseDto.fromJson(json);
      case 'scheduler_acknowledged':
        return SchedulerAcknowledgedResponseDto.fromJson(json);
      case 'daemon_shutting_down':
        return DaemonShuttingDownResponseDto.fromJson(json);
      case 'error':
        return ErrorResponseDto.fromJson(json);
      default:
        throw FormatException('Unknown ManagementResponse status: $status');
    }
  }
}

final class DiagnosticsResponseDto extends ManagementResponseDto {
  final AgentDiagnosticsReportDto value;

  const DiagnosticsResponseDto(this.value);

  @override
  String get status => 'diagnostics';

  factory DiagnosticsResponseDto.fromJson(Map<String, dynamic> json) =>
      DiagnosticsResponseDto(AgentDiagnosticsReportDto.fromJson(json));

  @override
  Map<String, dynamic> toJson() => {'status': 'diagnostics', ...value.toJson()};
}

final class PairingOfferResponseDto extends ManagementResponseDto {
  final PairingOfferDto value;

  const PairingOfferResponseDto(this.value);

  @override
  String get status => 'pairing_offer';

  factory PairingOfferResponseDto.fromJson(Map<String, dynamic> json) =>
      PairingOfferResponseDto(PairingOfferDto.fromJson(json));

  @override
  Map<String, dynamic> toJson() => {
    'status': 'pairing_offer',
    ...value.toJson(),
  };
}

final class PairingOfferV2ResponseDto extends ManagementResponseDto {
  final PairingOfferV2Dto value;

  const PairingOfferV2ResponseDto(this.value);

  @override
  String get status => 'pairing_offer_v2';

  factory PairingOfferV2ResponseDto.fromJson(Map<String, dynamic> json) =>
      PairingOfferV2ResponseDto(PairingOfferV2Dto.fromJson(json));

  @override
  Map<String, dynamic> toJson() => {
    'status': 'pairing_offer_v2',
    ...value.toJson(),
  };
}

final class PairingSessionCancelledResponseDto extends ManagementResponseDto {
  const PairingSessionCancelledResponseDto();

  @override
  String get status => 'pairing_session_cancelled';

  factory PairingSessionCancelledResponseDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return const PairingSessionCancelledResponseDto();
  }

  @override
  Map<String, dynamic> toJson() => {'status': 'pairing_session_cancelled'};
}

final class PendingPairingRequestsResponseDto extends ManagementResponseDto {
  final List<PendingPairingRequestDto> items;

  const PendingPairingRequestsResponseDto({required this.items});

  @override
  String get status => 'pending_pairing_requests';

  factory PendingPairingRequestsResponseDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return PendingPairingRequestsResponseDto(
      items: (json['items'] as List<dynamic>)
          .map(
            (e) => PendingPairingRequestDto.fromJson(
              Map<String, dynamic>.from(e as Map),
            ),
          )
          .toList(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'pending_pairing_requests',
    'items': items.map((e) => e.toJson()).toList(),
  };
}

final class PendingPairingRejectedResponseDto extends ManagementResponseDto {
  final String requestId;

  const PendingPairingRejectedResponseDto({required this.requestId});

  @override
  String get status => 'pending_pairing_rejected';

  factory PendingPairingRejectedResponseDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return PendingPairingRejectedResponseDto(
      requestId: json['request_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'pending_pairing_rejected',
    'request_id': requestId,
  };
}

final class OutboundPairingInitiatedResponseDto extends ManagementResponseDto {
  final bool alreadyTrusted;
  final String endpointAddr;
  final String peerCertFingerprintBlake3;
  final String peerCertPem;
  final String peerDeviceId;
  final String peerDisplayName;
  final String requestId;
  final String sasCode;

  const OutboundPairingInitiatedResponseDto({
    required this.alreadyTrusted,
    required this.endpointAddr,
    required this.peerCertFingerprintBlake3,
    required this.peerCertPem,
    required this.peerDeviceId,
    required this.peerDisplayName,
    required this.requestId,
    required this.sasCode,
  });

  @override
  String get status => 'outbound_pairing_initiated';

  factory OutboundPairingInitiatedResponseDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return OutboundPairingInitiatedResponseDto(
      alreadyTrusted: json['already_trusted'] as bool,
      endpointAddr: json['endpoint_addr'].toString(),
      peerCertFingerprintBlake3: json['peer_cert_fingerprint_blake3']
          .toString(),
      peerCertPem: json['peer_cert_pem'].toString(),
      peerDeviceId: json['peer_device_id'].toString(),
      peerDisplayName: json['peer_display_name'].toString(),
      requestId: json['request_id'].toString(),
      sasCode: json['sas_code'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'outbound_pairing_initiated',
    'already_trusted': alreadyTrusted,
    'endpoint_addr': endpointAddr,
    'peer_cert_fingerprint_blake3': peerCertFingerprintBlake3,
    'peer_cert_pem': peerCertPem,
    'peer_device_id': peerDeviceId,
    'peer_display_name': peerDisplayName,
    'request_id': requestId,
    'sas_code': sasCode,
  };
}

final class OutboundPairingStatusResponseDto extends ManagementResponseDto {
  final TrustedPeerRecordDto? pairedPeer;
  final PendingPairingStatusDto pairingStatus;
  final String requestId;

  const OutboundPairingStatusResponseDto({
    this.pairedPeer,
    required this.pairingStatus,
    required this.requestId,
  });

  @override
  String get status => 'outbound_pairing_status';

  factory OutboundPairingStatusResponseDto.fromJson(Map<String, dynamic> json) {
    return OutboundPairingStatusResponseDto(
      pairedPeer: json['paired_peer'] == null
          ? null
          : TrustedPeerRecordDto.fromJson(
              Map<String, dynamic>.from(json['paired_peer'] as Map),
            ),
      pairingStatus: PendingPairingStatusDto.fromWire(
        json['pairing_status'].toString(),
      ),
      requestId: json['request_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'outbound_pairing_status',
    if (pairedPeer != null) 'paired_peer': pairedPeer?.toJson(),
    'pairing_status': pairingStatus.wireValue,
    'request_id': requestId,
  };
}

final class PeerPairedResponseDto extends ManagementResponseDto {
  final TrustedPeerRecordDto value;

  const PeerPairedResponseDto(this.value);

  @override
  String get status => 'peer_paired';

  factory PeerPairedResponseDto.fromJson(Map<String, dynamic> json) =>
      PeerPairedResponseDto(TrustedPeerRecordDto.fromJson(json));

  @override
  Map<String, dynamic> toJson() => {'status': 'peer_paired', ...value.toJson()};
}

final class PeerRevokedResponseDto extends ManagementResponseDto {
  const PeerRevokedResponseDto();

  @override
  String get status => 'peer_revoked';

  factory PeerRevokedResponseDto.fromJson(Map<String, dynamic> json) {
    return const PeerRevokedResponseDto();
  }

  @override
  Map<String, dynamic> toJson() => {'status': 'peer_revoked'};
}

final class PeerDeletedResponseDto extends ManagementResponseDto {
  final String peerDeviceId;

  const PeerDeletedResponseDto({required this.peerDeviceId});

  @override
  String get status => 'peer_deleted';

  factory PeerDeletedResponseDto.fromJson(Map<String, dynamic> json) {
    return PeerDeletedResponseDto(
      peerDeviceId: json['peer_device_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'peer_deleted',
    'peer_device_id': peerDeviceId,
  };
}

final class TrustedPeersResponseDto extends ManagementResponseDto {
  final List<TrustedPeerRecordDto> items;

  const TrustedPeersResponseDto({required this.items});

  @override
  String get status => 'trusted_peers';

  factory TrustedPeersResponseDto.fromJson(Map<String, dynamic> json) {
    return TrustedPeersResponseDto(
      items: (json['items'] as List<dynamic>)
          .map(
            (e) => TrustedPeerRecordDto.fromJson(
              Map<String, dynamic>.from(e as Map),
            ),
          )
          .toList(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'trusted_peers',
    'items': items.map((e) => e.toJson()).toList(),
  };
}

final class CredentialsRotatedResponseDto extends ManagementResponseDto {
  final int keyGeneration;
  final String newFingerprintBlake3;

  const CredentialsRotatedResponseDto({
    required this.keyGeneration,
    required this.newFingerprintBlake3,
  });

  @override
  String get status => 'credentials_rotated';

  factory CredentialsRotatedResponseDto.fromJson(Map<String, dynamic> json) {
    return CredentialsRotatedResponseDto(
      keyGeneration: (json['key_generation'] as num).toInt(),
      newFingerprintBlake3: json['new_fingerprint_blake3'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'credentials_rotated',
    'key_generation': keyGeneration,
    'new_fingerprint_blake3': newFingerprintBlake3,
  };
}

final class TokenRevokedResponseDto extends ManagementResponseDto {
  const TokenRevokedResponseDto();

  @override
  String get status => 'token_revoked';

  factory TokenRevokedResponseDto.fromJson(Map<String, dynamic> json) {
    return const TokenRevokedResponseDto();
  }

  @override
  Map<String, dynamic> toJson() => {'status': 'token_revoked'};
}

final class SourceCollectionRegisteredResponseDto
    extends ManagementResponseDto {
  final SourceCollectionOverviewDto value;

  const SourceCollectionRegisteredResponseDto(this.value);

  @override
  String get status => 'source_collection_registered';

  factory SourceCollectionRegisteredResponseDto.fromJson(
    Map<String, dynamic> json,
  ) => SourceCollectionRegisteredResponseDto(
    SourceCollectionOverviewDto.fromJson(json),
  );

  @override
  Map<String, dynamic> toJson() => {
    'status': 'source_collection_registered',
    ...value.toJson(),
  };
}

final class SourceCollectionsResponseDto extends ManagementResponseDto {
  final List<SourceCollectionOverviewDto> items;

  const SourceCollectionsResponseDto({required this.items});

  @override
  String get status => 'source_collections';

  factory SourceCollectionsResponseDto.fromJson(Map<String, dynamic> json) {
    return SourceCollectionsResponseDto(
      items: (json['items'] as List<dynamic>)
          .map(
            (e) => SourceCollectionOverviewDto.fromJson(
              Map<String, dynamic>.from(e as Map),
            ),
          )
          .toList(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'source_collections',
    'items': items.map((e) => e.toJson()).toList(),
  };
}

final class IndexedFilesResponseDto extends ManagementResponseDto {
  final List<IndexedFileRecordDto> items;

  const IndexedFilesResponseDto({required this.items});

  @override
  String get status => 'indexed_files';

  factory IndexedFilesResponseDto.fromJson(Map<String, dynamic> json) {
    return IndexedFilesResponseDto(
      items: (json['items'] as List<dynamic>)
          .map(
            (e) => IndexedFileRecordDto.fromJson(
              Map<String, dynamic>.from(e as Map),
            ),
          )
          .toList(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'indexed_files',
    'items': items.map((e) => e.toJson()).toList(),
  };
}

final class PeerCapabilitiesResponseDto extends ManagementResponseDto {
  final ReceivingCapabilityManifestDto manifest;
  final TargetOperationalStatusDto operationalStatus;
  final String targetDeviceId;

  const PeerCapabilitiesResponseDto({
    required this.manifest,
    required this.operationalStatus,
    required this.targetDeviceId,
  });

  @override
  String get status => 'peer_capabilities';

  factory PeerCapabilitiesResponseDto.fromJson(Map<String, dynamic> json) {
    return PeerCapabilitiesResponseDto(
      manifest: ReceivingCapabilityManifestDto.fromJson(
        Map<String, dynamic>.from(json['manifest'] as Map),
      ),
      operationalStatus: TargetOperationalStatusDto.fromJson(
        Map<String, dynamic>.from(json['operational_status'] as Map),
      ),
      targetDeviceId: json['target_device_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'peer_capabilities',
    'manifest': manifest.toJson(),
    'operational_status': operationalStatus.toJson(),
    'target_device_id': targetDeviceId,
  };
}

final class ContractsResponseDto extends ManagementResponseDto {
  final List<StoredContractRevisionDto> items;

  const ContractsResponseDto({required this.items});

  @override
  String get status => 'contracts';

  factory ContractsResponseDto.fromJson(Map<String, dynamic> json) {
    return ContractsResponseDto(
      items: (json['items'] as List<dynamic>)
          .map(
            (e) => StoredContractRevisionDto.fromJson(
              Map<String, dynamic>.from(e as Map),
            ),
          )
          .toList(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'contracts',
    'items': items.map((e) => e.toJson()).toList(),
  };
}

final class RoutingPreviewResponseDto extends ManagementResponseDto {
  final RoutingDecisionDto value;

  const RoutingPreviewResponseDto(this.value);

  @override
  String get status => 'routing_preview';

  factory RoutingPreviewResponseDto.fromJson(Map<String, dynamic> json) =>
      RoutingPreviewResponseDto(RoutingDecisionDto.fromJson(json));

  @override
  Map<String, dynamic> toJson() => {
    'status': 'routing_preview',
    ...value.toJson(),
  };
}

final class FileTypeMappingsResponseDto extends ManagementResponseDto {
  final List<FileTypeMappingRecordDto> items;

  const FileTypeMappingsResponseDto({required this.items});

  @override
  String get status => 'file_type_mappings';

  factory FileTypeMappingsResponseDto.fromJson(Map<String, dynamic> json) {
    return FileTypeMappingsResponseDto(
      items: (json['items'] as List<dynamic>)
          .map(
            (e) => FileTypeMappingRecordDto.fromJson(
              Map<String, dynamic>.from(e as Map),
            ),
          )
          .toList(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'file_type_mappings',
    'items': items.map((e) => e.toJson()).toList(),
  };
}

final class FileTypeMappingResponseDto extends ManagementResponseDto {
  final FileTypeMappingRecordDto value;

  const FileTypeMappingResponseDto(this.value);

  @override
  String get status => 'file_type_mapping';

  factory FileTypeMappingResponseDto.fromJson(Map<String, dynamic> json) =>
      FileTypeMappingResponseDto(FileTypeMappingRecordDto.fromJson(json));

  @override
  Map<String, dynamic> toJson() => {
    'status': 'file_type_mapping',
    ...value.toJson(),
  };
}

final class FileTypeMappingDeletedResponseDto extends ManagementResponseDto {
  final String categoryName;

  const FileTypeMappingDeletedResponseDto({required this.categoryName});

  @override
  String get status => 'file_type_mapping_deleted';

  factory FileTypeMappingDeletedResponseDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return FileTypeMappingDeletedResponseDto(
      categoryName: json['category_name'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'file_type_mapping_deleted',
    'category_name': categoryName,
  };
}

final class OrganizationPresetsResponseDto extends ManagementResponseDto {
  final List<OrganizationPresetRecordDto> items;

  const OrganizationPresetsResponseDto({required this.items});

  @override
  String get status => 'organization_presets';

  factory OrganizationPresetsResponseDto.fromJson(Map<String, dynamic> json) {
    return OrganizationPresetsResponseDto(
      items: (json['items'] as List<dynamic>)
          .map(
            (e) => OrganizationPresetRecordDto.fromJson(
              Map<String, dynamic>.from(e as Map),
            ),
          )
          .toList(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'organization_presets',
    'items': items.map((e) => e.toJson()).toList(),
  };
}

final class OrganizationPresetResponseDto extends ManagementResponseDto {
  final OrganizationPresetRecordDto value;

  const OrganizationPresetResponseDto(this.value);

  @override
  String get status => 'organization_preset';

  factory OrganizationPresetResponseDto.fromJson(Map<String, dynamic> json) =>
      OrganizationPresetResponseDto(OrganizationPresetRecordDto.fromJson(json));

  @override
  Map<String, dynamic> toJson() => {
    'status': 'organization_preset',
    ...value.toJson(),
  };
}

final class OrganizationPresetDeletedResponseDto extends ManagementResponseDto {
  final String presetId;

  const OrganizationPresetDeletedResponseDto({required this.presetId});

  @override
  String get status => 'organization_preset_deleted';

  factory OrganizationPresetDeletedResponseDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return OrganizationPresetDeletedResponseDto(
      presetId: json['preset_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'organization_preset_deleted',
    'preset_id': presetId,
  };
}

final class ContractLocalPolicyResponseDto extends ManagementResponseDto {
  final String contractId;
  final String? destinationRoot;
  final ContractMigrationStatusSummaryDto? migration;
  final List<ContractLocalRoutingPolicyRecordDto> policies;

  const ContractLocalPolicyResponseDto({
    required this.contractId,
    this.destinationRoot,
    this.migration,
    required this.policies,
  });

  @override
  String get status => 'contract_local_policy';

  factory ContractLocalPolicyResponseDto.fromJson(Map<String, dynamic> json) {
    return ContractLocalPolicyResponseDto(
      contractId: json['contract_id'].toString(),
      destinationRoot: json['destination_root']?.toString(),
      migration: json['migration'] == null
          ? null
          : ContractMigrationStatusSummaryDto.fromJson(
              Map<String, dynamic>.from(json['migration'] as Map),
            ),
      policies: (json['policies'] as List<dynamic>)
          .map(
            (e) => ContractLocalRoutingPolicyRecordDto.fromJson(
              Map<String, dynamic>.from(e as Map),
            ),
          )
          .toList(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'contract_local_policy',
    'contract_id': contractId,
    if (destinationRoot != null) 'destination_root': destinationRoot,
    if (migration != null) 'migration': migration?.toJson(),
    'policies': policies.map((e) => e.toJson()).toList(),
  };
}

final class ContractRevisionResponseDto extends ManagementResponseDto {
  final StoredContractRevisionDto value;

  const ContractRevisionResponseDto(this.value);

  @override
  String get status => 'contract_revision';

  factory ContractRevisionResponseDto.fromJson(Map<String, dynamic> json) =>
      ContractRevisionResponseDto(StoredContractRevisionDto.fromJson(json));

  @override
  Map<String, dynamic> toJson() => {
    'status': 'contract_revision',
    ...value.toJson(),
  };
}

final class ScanCompletedResponseDto extends ManagementResponseDto {
  final ScanSummaryDto value;

  const ScanCompletedResponseDto(this.value);

  @override
  String get status => 'scan_completed';

  factory ScanCompletedResponseDto.fromJson(Map<String, dynamic> json) =>
      ScanCompletedResponseDto(ScanSummaryDto.fromJson(json));

  @override
  Map<String, dynamic> toJson() => {
    'status': 'scan_completed',
    ...value.toJson(),
  };
}

final class TransferCompletedResponseDto extends ManagementResponseDto {
  final TransferRunSummaryDto value;

  const TransferCompletedResponseDto(this.value);

  @override
  String get status => 'transfer_completed';

  factory TransferCompletedResponseDto.fromJson(Map<String, dynamic> json) =>
      TransferCompletedResponseDto(TransferRunSummaryDto.fromJson(json));

  @override
  Map<String, dynamic> toJson() => {
    'status': 'transfer_completed',
    ...value.toJson(),
  };
}

final class ContractProgressResponseDto extends ManagementResponseDto {
  final ContractProgressSummaryDto value;

  const ContractProgressResponseDto(this.value);

  @override
  String get status => 'contract_progress';

  factory ContractProgressResponseDto.fromJson(Map<String, dynamic> json) =>
      ContractProgressResponseDto(ContractProgressSummaryDto.fromJson(json));

  @override
  Map<String, dynamic> toJson() => {
    'status': 'contract_progress',
    ...value.toJson(),
  };
}

final class DeliveriesResponseDto extends ManagementResponseDto {
  final List<DeliveryRecordDto> items;

  const DeliveriesResponseDto({required this.items});

  @override
  String get status => 'deliveries';

  factory DeliveriesResponseDto.fromJson(Map<String, dynamic> json) {
    return DeliveriesResponseDto(
      items: (json['items'] as List<dynamic>)
          .map(
            (e) =>
                DeliveryRecordDto.fromJson(Map<String, dynamic>.from(e as Map)),
          )
          .toList(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'deliveries',
    'items': items.map((e) => e.toJson()).toList(),
  };
}

final class ArchiveCatalogResponseDto extends ManagementResponseDto {
  final List<ArchiveEntryRecordDto> items;

  const ArchiveCatalogResponseDto({required this.items});

  @override
  String get status => 'archive_catalog';

  factory ArchiveCatalogResponseDto.fromJson(Map<String, dynamic> json) {
    return ArchiveCatalogResponseDto(
      items: (json['items'] as List<dynamic>)
          .map(
            (e) => ArchiveEntryRecordDto.fromJson(
              Map<String, dynamic>.from(e as Map),
            ),
          )
          .toList(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'archive_catalog',
    'items': items.map((e) => e.toJson()).toList(),
  };
}

final class ReceivedDestinationSummariesResponseDto
    extends ManagementResponseDto {
  final List<ReceivedDestinationSummaryDto> items;

  const ReceivedDestinationSummariesResponseDto({required this.items});

  @override
  String get status => 'received_destination_summaries';

  factory ReceivedDestinationSummariesResponseDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return ReceivedDestinationSummariesResponseDto(
      items: (json['items'] as List<dynamic>)
          .map(
            (e) => ReceivedDestinationSummaryDto.fromJson(
              Map<String, dynamic>.from(e as Map),
            ),
          )
          .toList(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'received_destination_summaries',
    'items': items.map((e) => e.toJson()).toList(),
  };
}

final class ArchiveEntryExportedResponseDto extends ManagementResponseDto {
  final ArchiveEntryRecordDto value;

  const ArchiveEntryExportedResponseDto(this.value);

  @override
  String get status => 'archive_entry_exported';

  factory ArchiveEntryExportedResponseDto.fromJson(Map<String, dynamic> json) =>
      ArchiveEntryExportedResponseDto(ArchiveEntryRecordDto.fromJson(json));

  @override
  Map<String, dynamic> toJson() => {
    'status': 'archive_entry_exported',
    ...value.toJson(),
  };
}

final class SpoolEvictedResponseDto extends ManagementResponseDto {
  final String? removedRelPath;

  const SpoolEvictedResponseDto({this.removedRelPath});

  @override
  String get status => 'spool_evicted';

  factory SpoolEvictedResponseDto.fromJson(Map<String, dynamic> json) {
    return SpoolEvictedResponseDto(
      removedRelPath: json['removed_rel_path']?.toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'spool_evicted',
    if (removedRelPath != null) 'removed_rel_path': removedRelPath,
  };
}

final class AuditEventsResponseDto extends ManagementResponseDto {
  final List<AuditEventRecordDto> items;

  const AuditEventsResponseDto({required this.items});

  @override
  String get status => 'audit_events';

  factory AuditEventsResponseDto.fromJson(Map<String, dynamic> json) {
    return AuditEventsResponseDto(
      items: (json['items'] as List<dynamic>)
          .map(
            (e) => AuditEventRecordDto.fromJson(
              Map<String, dynamic>.from(e as Map),
            ),
          )
          .toList(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'audit_events',
    'items': items.map((e) => e.toJson()).toList(),
  };
}

final class RecentLogsResponseDto extends ManagementResponseDto {
  final List<RuntimeLogEntryDto> items;

  const RecentLogsResponseDto({required this.items});

  @override
  String get status => 'recent_logs';

  factory RecentLogsResponseDto.fromJson(Map<String, dynamic> json) {
    return RecentLogsResponseDto(
      items: (json['items'] as List<dynamic>)
          .map(
            (e) => RuntimeLogEntryDto.fromJson(
              Map<String, dynamic>.from(e as Map),
            ),
          )
          .toList(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'recent_logs',
    'items': items.map((e) => e.toJson()).toList(),
  };
}

final class DisplayNameUpdatedResponseDto extends ManagementResponseDto {
  final String displayName;

  const DisplayNameUpdatedResponseDto({required this.displayName});

  @override
  String get status => 'display_name_updated';

  factory DisplayNameUpdatedResponseDto.fromJson(Map<String, dynamic> json) {
    return DisplayNameUpdatedResponseDto(
      displayName: json['display_name'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'display_name_updated',
    'display_name': displayName,
  };
}

final class PeerEndpointUpdatedResponseDto extends ManagementResponseDto {
  final TrustedPeerRecordDto value;

  const PeerEndpointUpdatedResponseDto(this.value);

  @override
  String get status => 'peer_endpoint_updated';

  factory PeerEndpointUpdatedResponseDto.fromJson(Map<String, dynamic> json) =>
      PeerEndpointUpdatedResponseDto(TrustedPeerRecordDto.fromJson(json));

  @override
  Map<String, dynamic> toJson() => {
    'status': 'peer_endpoint_updated',
    ...value.toJson(),
  };
}

final class PeerAliasUpdatedResponseDto extends ManagementResponseDto {
  final List<String> affectedContractIds;
  final TrustedPeerRecordDto peer;

  const PeerAliasUpdatedResponseDto({
    required this.affectedContractIds,
    required this.peer,
  });

  @override
  String get status => 'peer_alias_updated';

  factory PeerAliasUpdatedResponseDto.fromJson(Map<String, dynamic> json) {
    return PeerAliasUpdatedResponseDto(
      affectedContractIds: (json['affected_contract_ids'] as List<dynamic>)
          .map((e) => e.toString())
          .toList(),
      peer: TrustedPeerRecordDto.fromJson(
        Map<String, dynamic>.from(json['peer'] as Map),
      ),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'peer_alias_updated',
    'affected_contract_ids': affectedContractIds.map((e) => e).toList(),
    'peer': peer.toJson(),
  };
}

final class ContractAliasUpdatedResponseDto extends ManagementResponseDto {
  final String contractId;
  final String? localAlias;

  const ContractAliasUpdatedResponseDto({
    required this.contractId,
    this.localAlias,
  });

  @override
  String get status => 'contract_alias_updated';

  factory ContractAliasUpdatedResponseDto.fromJson(Map<String, dynamic> json) {
    return ContractAliasUpdatedResponseDto(
      contractId: json['contract_id'].toString(),
      localAlias: json['local_alias']?.toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'contract_alias_updated',
    'contract_id': contractId,
    if (localAlias != null) 'local_alias': localAlias,
  };
}

final class PeerContractRevisionResponseDto extends ManagementResponseDto {
  final String contractId;
  final ContentDigestDto digest;
  final ContractDocumentDto document;
  final int revision;
  final String? sharedLayoutPreview;
  final ContractStateDto state;

  const PeerContractRevisionResponseDto({
    required this.contractId,
    required this.digest,
    required this.document,
    required this.revision,
    this.sharedLayoutPreview,
    required this.state,
  });

  @override
  String get status => 'peer_contract_revision';

  factory PeerContractRevisionResponseDto.fromJson(Map<String, dynamic> json) {
    return PeerContractRevisionResponseDto(
      contractId: json['contract_id'].toString(),
      digest: ContentDigestDto.fromJson(
        Map<String, dynamic>.from(json['digest'] as Map),
      ),
      document: ContractDocumentDto.fromJson(
        Map<String, dynamic>.from(json['document'] as Map),
      ),
      revision: (json['revision'] as num).toInt(),
      sharedLayoutPreview: json['shared_layout_preview']?.toString(),
      state: ContractStateDto.fromWire(json['state'].toString()),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'peer_contract_revision',
    'contract_id': contractId,
    'digest': digest.toJson(),
    'document': document.toJson(),
    'revision': revision,
    if (sharedLayoutPreview != null)
      'shared_layout_preview': sharedLayoutPreview,
    'state': state.wireValue,
  };
}

final class ContractBindingsResponseDto extends ManagementResponseDto {
  final String contractId;
  final Map<String, String> sourceBindings;
  final Map<String, String> targetEndpoints;

  const ContractBindingsResponseDto({
    required this.contractId,
    required this.sourceBindings,
    required this.targetEndpoints,
  });

  @override
  String get status => 'contract_bindings';

  factory ContractBindingsResponseDto.fromJson(Map<String, dynamic> json) {
    return ContractBindingsResponseDto(
      contractId: json['contract_id'].toString(),
      sourceBindings: (json['source_bindings'] as Map<String, dynamic>).map(
        (k, v) => MapEntry(k, v.toString()),
      ),
      targetEndpoints: (json['target_endpoints'] as Map<String, dynamic>).map(
        (k, v) => MapEntry(k, v.toString()),
      ),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'contract_bindings',
    'contract_id': contractId,
    'source_bindings': sourceBindings.map((k, v) => MapEntry(k, v)),
    'target_endpoints': targetEndpoints.map((k, v) => MapEntry(k, v)),
  };
}

final class ContractTargetRootUpdatedResponseDto extends ManagementResponseDto {
  final String archiveRoot;
  final String contractId;
  final ContractMigrationStatusSummaryDto? migration;

  const ContractTargetRootUpdatedResponseDto({
    required this.archiveRoot,
    required this.contractId,
    this.migration,
  });

  @override
  String get status => 'contract_target_root_updated';

  factory ContractTargetRootUpdatedResponseDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return ContractTargetRootUpdatedResponseDto(
      archiveRoot: json['archive_root'].toString(),
      contractId: json['contract_id'].toString(),
      migration: json['migration'] == null
          ? null
          : ContractMigrationStatusSummaryDto.fromJson(
              Map<String, dynamic>.from(json['migration'] as Map),
            ),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'contract_target_root_updated',
    'archive_root': archiveRoot,
    'contract_id': contractId,
    if (migration != null) 'migration': migration?.toJson(),
  };
}

final class MigrationStatusResponseDto extends ManagementResponseDto {
  final String contractId;
  final List<MigrationItemSummaryDto> items;
  final MigrationJobSummaryDto? job;
  final String syncState;

  const MigrationStatusResponseDto({
    required this.contractId,
    this.items = const [],
    this.job,
    required this.syncState,
  });

  @override
  String get status => 'migration_status';

  factory MigrationStatusResponseDto.fromJson(Map<String, dynamic> json) {
    return MigrationStatusResponseDto(
      contractId: json['contract_id'].toString(),
      items: json['items'] == null
          ? const []
          : (json['items'] as List<dynamic>)
                .map(
                  (e) => MigrationItemSummaryDto.fromJson(
                    Map<String, dynamic>.from(e as Map),
                  ),
                )
                .toList(),
      job: json['job'] == null
          ? null
          : MigrationJobSummaryDto.fromJson(
              Map<String, dynamic>.from(json['job'] as Map),
            ),
      syncState: json['sync_state'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'migration_status',
    'contract_id': contractId,
    'items': items.map((e) => e.toJson()).toList(),
    if (job != null) 'job': job?.toJson(),
    'sync_state': syncState,
  };
}

final class MigrationStatusesResponseDto extends ManagementResponseDto {
  final List<ContractMigrationStatusSummaryDto> items;

  const MigrationStatusesResponseDto({required this.items});

  @override
  String get status => 'migration_statuses';

  factory MigrationStatusesResponseDto.fromJson(Map<String, dynamic> json) {
    return MigrationStatusesResponseDto(
      items: (json['items'] as List<dynamic>)
          .map(
            (e) => ContractMigrationStatusSummaryDto.fromJson(
              Map<String, dynamic>.from(e as Map),
            ),
          )
          .toList(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'migration_statuses',
    'items': items.map((e) => e.toJson()).toList(),
  };
}

final class RefreshStatusResponseDto extends ManagementResponseDto {
  final ContractRefreshStatusSummaryDto value;

  const RefreshStatusResponseDto(this.value);

  @override
  String get status => 'refresh_status';

  factory RefreshStatusResponseDto.fromJson(Map<String, dynamic> json) =>
      RefreshStatusResponseDto(ContractRefreshStatusSummaryDto.fromJson(json));

  @override
  Map<String, dynamic> toJson() => {
    'status': 'refresh_status',
    ...value.toJson(),
  };
}

final class DefaultDestinationRootResponseDto extends ManagementResponseDto {
  final int? availableBytes;
  final String? destinationRoot;
  final String fallbackArchiveDir;
  final bool isAppPrivateFallback;
  final bool isConfigured;
  final List<String> overlappingOutboundContractIds;

  const DefaultDestinationRootResponseDto({
    this.availableBytes,
    this.destinationRoot,
    required this.fallbackArchiveDir,
    required this.isAppPrivateFallback,
    required this.isConfigured,
    this.overlappingOutboundContractIds = const [],
  });

  @override
  String get status => 'default_destination_root';

  factory DefaultDestinationRootResponseDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return DefaultDestinationRootResponseDto(
      availableBytes: (json['available_bytes'] as num?)?.toInt(),
      destinationRoot: json['destination_root']?.toString(),
      fallbackArchiveDir: json['fallback_archive_dir'].toString(),
      isAppPrivateFallback: json['is_app_private_fallback'] as bool,
      isConfigured: json['is_configured'] as bool,
      overlappingOutboundContractIds:
          json['overlapping_outbound_contract_ids'] == null
          ? const []
          : (json['overlapping_outbound_contract_ids'] as List<dynamic>)
                .map((e) => e.toString())
                .toList(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'default_destination_root',
    if (availableBytes != null) 'available_bytes': availableBytes,
    if (destinationRoot != null) 'destination_root': destinationRoot,
    'fallback_archive_dir': fallbackArchiveDir,
    'is_app_private_fallback': isAppPrivateFallback,
    'is_configured': isConfigured,
    'overlapping_outbound_contract_ids': overlappingOutboundContractIds
        .map((e) => e)
        .toList(),
  };
}

final class SafSubfolderResolvedResponseDto extends ManagementResponseDto {
  final String documentUri;

  const SafSubfolderResolvedResponseDto({required this.documentUri});

  @override
  String get status => 'saf_subfolder_resolved';

  factory SafSubfolderResolvedResponseDto.fromJson(Map<String, dynamic> json) {
    return SafSubfolderResolvedResponseDto(
      documentUri: json['document_uri'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'saf_subfolder_resolved',
    'document_uri': documentUri,
  };
}

final class ContractDeletedResponseDto extends ManagementResponseDto {
  final String contractId;
  final int revision;

  const ContractDeletedResponseDto({
    required this.contractId,
    required this.revision,
  });

  @override
  String get status => 'contract_deleted';

  factory ContractDeletedResponseDto.fromJson(Map<String, dynamic> json) {
    return ContractDeletedResponseDto(
      contractId: json['contract_id'].toString(),
      revision: (json['revision'] as num).toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'contract_deleted',
    'contract_id': contractId,
    'revision': revision,
  };
}

final class ContractsReconciledResponseDto extends ManagementResponseDto {
  final int contractsUpdated;
  final int peersContacted;

  const ContractsReconciledResponseDto({
    required this.contractsUpdated,
    required this.peersContacted,
  });

  @override
  String get status => 'contracts_reconciled';

  factory ContractsReconciledResponseDto.fromJson(Map<String, dynamic> json) {
    return ContractsReconciledResponseDto(
      contractsUpdated: (json['contracts_updated'] as num).toInt(),
      peersContacted: (json['peers_contacted'] as num).toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'contracts_reconciled',
    'contracts_updated': contractsUpdated,
    'peers_contacted': peersContacted,
  };
}

final class LanPeersDiscoveredResponseDto extends ManagementResponseDto {
  final DiscoveryRunSummaryDto value;

  const LanPeersDiscoveredResponseDto(this.value);

  @override
  String get status => 'lan_peers_discovered';

  factory LanPeersDiscoveredResponseDto.fromJson(Map<String, dynamic> json) =>
      LanPeersDiscoveredResponseDto(DiscoveryRunSummaryDto.fromJson(json));

  @override
  Map<String, dynamic> toJson() => {
    'status': 'lan_peers_discovered',
    ...value.toJson(),
  };
}

final class LanDiscoveryResponderStateResponseDto
    extends ManagementResponseDto {
  final bool enabled;

  const LanDiscoveryResponderStateResponseDto({required this.enabled});

  @override
  String get status => 'lan_discovery_responder_state';

  factory LanDiscoveryResponderStateResponseDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return LanDiscoveryResponderStateResponseDto(
      enabled: json['enabled'] as bool,
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'lan_discovery_responder_state',
    'enabled': enabled,
  };
}

final class DiscoveredPeersResponseDto extends ManagementResponseDto {
  final List<PeerDiscoveryBeaconDto> items;

  const DiscoveredPeersResponseDto({required this.items});

  @override
  String get status => 'discovered_peers';

  factory DiscoveredPeersResponseDto.fromJson(Map<String, dynamic> json) {
    return DiscoveredPeersResponseDto(
      items: (json['items'] as List<dynamic>)
          .map(
            (e) => PeerDiscoveryBeaconDto.fromJson(
              Map<String, dynamic>.from(e as Map),
            ),
          )
          .toList(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'discovered_peers',
    'items': items.map((e) => e.toJson()).toList(),
  };
}

final class ActiveTransfersResponseDto extends ManagementResponseDto {
  final List<ActiveTransferSnapshotDto> items;

  const ActiveTransfersResponseDto({required this.items});

  @override
  String get status => 'active_transfers';

  factory ActiveTransfersResponseDto.fromJson(Map<String, dynamic> json) {
    return ActiveTransfersResponseDto(
      items: (json['items'] as List<dynamic>)
          .map(
            (e) => ActiveTransferSnapshotDto.fromJson(
              Map<String, dynamic>.from(e as Map),
            ),
          )
          .toList(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'active_transfers',
    'items': items.map((e) => e.toJson()).toList(),
  };
}

final class ActiveTransfersCancelledResponseDto extends ManagementResponseDto {
  final int cancelledCount;

  const ActiveTransfersCancelledResponseDto({required this.cancelledCount});

  @override
  String get status => 'active_transfers_cancelled';

  factory ActiveTransfersCancelledResponseDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return ActiveTransfersCancelledResponseDto(
      cancelledCount: (json['cancelled_count'] as num).toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'active_transfers_cancelled',
    'cancelled_count': cancelledCount,
  };
}

final class EphemeralPeerEndpointUpdatedResponseDto
    extends ManagementResponseDto {
  final String endpointAddr;
  final String peerDeviceId;

  const EphemeralPeerEndpointUpdatedResponseDto({
    required this.endpointAddr,
    required this.peerDeviceId,
  });

  @override
  String get status => 'ephemeral_peer_endpoint_updated';

  factory EphemeralPeerEndpointUpdatedResponseDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return EphemeralPeerEndpointUpdatedResponseDto(
      endpointAddr: json['endpoint_addr'].toString(),
      peerDeviceId: json['peer_device_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'ephemeral_peer_endpoint_updated',
    'endpoint_addr': endpointAddr,
    'peer_device_id': peerDeviceId,
  };
}

final class EphemeralPeerEndpointsClearedResponseDto
    extends ManagementResponseDto {
  final int clearedCount;

  const EphemeralPeerEndpointsClearedResponseDto({required this.clearedCount});

  @override
  String get status => 'ephemeral_peer_endpoints_cleared';

  factory EphemeralPeerEndpointsClearedResponseDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return EphemeralPeerEndpointsClearedResponseDto(
      clearedCount: (json['cleared_count'] as num).toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'ephemeral_peer_endpoints_cleared',
    'cleared_count': clearedCount,
  };
}

final class EphemeralPeerEndpointsResponseDto extends ManagementResponseDto {
  final List<EphemeralPeerEndpointEntryDto> items;

  const EphemeralPeerEndpointsResponseDto({required this.items});

  @override
  String get status => 'ephemeral_peer_endpoints';

  factory EphemeralPeerEndpointsResponseDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return EphemeralPeerEndpointsResponseDto(
      items: (json['items'] as List<dynamic>)
          .map(
            (e) => EphemeralPeerEndpointEntryDto.fromJson(
              Map<String, dynamic>.from(e as Map),
            ),
          )
          .toList(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'ephemeral_peer_endpoints',
    'items': items.map((e) => e.toJson()).toList(),
  };
}

final class DirectLinkCredentialsResponseDto extends ManagementResponseDto {
  final String passphrase;
  final String ssid;

  const DirectLinkCredentialsResponseDto({
    required this.passphrase,
    required this.ssid,
  });

  @override
  String get status => 'direct_link_credentials';

  factory DirectLinkCredentialsResponseDto.fromJson(Map<String, dynamic> json) {
    return DirectLinkCredentialsResponseDto(
      passphrase: json['passphrase'].toString(),
      ssid: json['ssid'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'direct_link_credentials',
    'passphrase': passphrase,
    'ssid': ssid,
  };
}

final class PeerDirectCredentialsSavedResponseDto
    extends ManagementResponseDto {
  final String peerDeviceId;

  const PeerDirectCredentialsSavedResponseDto({required this.peerDeviceId});

  @override
  String get status => 'peer_direct_credentials_saved';

  factory PeerDirectCredentialsSavedResponseDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return PeerDirectCredentialsSavedResponseDto(
      peerDeviceId: json['peer_device_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'peer_direct_credentials_saved',
    'peer_device_id': peerDeviceId,
  };
}

final class PeerDirectCredentialsResponseDto extends ManagementResponseDto {
  final PeerDirectCredentialsSummaryDto? credentials;
  final String peerDeviceId;

  const PeerDirectCredentialsResponseDto({
    this.credentials,
    required this.peerDeviceId,
  });

  @override
  String get status => 'peer_direct_credentials';

  factory PeerDirectCredentialsResponseDto.fromJson(Map<String, dynamic> json) {
    return PeerDirectCredentialsResponseDto(
      credentials: json['credentials'] == null
          ? null
          : PeerDirectCredentialsSummaryDto.fromJson(
              Map<String, dynamic>.from(json['credentials'] as Map),
            ),
      peerDeviceId: json['peer_device_id'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'peer_direct_credentials',
    if (credentials != null) 'credentials': credentials?.toJson(),
    'peer_device_id': peerDeviceId,
  };
}

final class PeerDirectCredentialIdsResponseDto extends ManagementResponseDto {
  final List<String> items;

  const PeerDirectCredentialIdsResponseDto({required this.items});

  @override
  String get status => 'peer_direct_credential_ids';

  factory PeerDirectCredentialIdsResponseDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return PeerDirectCredentialIdsResponseDto(
      items: (json['items'] as List<dynamic>).map((e) => e.toString()).toList(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'peer_direct_credential_ids',
    'items': items.map((e) => e).toList(),
  };
}

final class DirectPresenceAnnouncedResponseDto extends ManagementResponseDto {
  final String targetAddr;

  const DirectPresenceAnnouncedResponseDto({required this.targetAddr});

  @override
  String get status => 'direct_presence_announced';

  factory DirectPresenceAnnouncedResponseDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return DirectPresenceAnnouncedResponseDto(
      targetAddr: json['target_addr'].toString(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'direct_presence_announced',
    'target_addr': targetAddr,
  };
}

final class SyncFeedPageResponseDto extends ManagementResponseDto {
  final bool hasMore;
  final List<SyncFeedEventRecordDto> items;
  final int? nextBeforeSeq;
  final int openAttentionCount;

  const SyncFeedPageResponseDto({
    required this.hasMore,
    required this.items,
    this.nextBeforeSeq,
    required this.openAttentionCount,
  });

  @override
  String get status => 'sync_feed_page';

  factory SyncFeedPageResponseDto.fromJson(Map<String, dynamic> json) {
    return SyncFeedPageResponseDto(
      hasMore: json['has_more'] as bool,
      items: (json['items'] as List<dynamic>)
          .map(
            (e) => SyncFeedEventRecordDto.fromJson(
              Map<String, dynamic>.from(e as Map),
            ),
          )
          .toList(),
      nextBeforeSeq: (json['next_before_seq'] as num?)?.toInt(),
      openAttentionCount: (json['open_attention_count'] as num).toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'sync_feed_page',
    'has_more': hasMore,
    'items': items.map((e) => e.toJson()).toList(),
    if (nextBeforeSeq != null) 'next_before_seq': nextBeforeSeq,
    'open_attention_count': openAttentionCount,
  };
}

final class SyncFeedEventUpdatedResponseDto extends ManagementResponseDto {
  final SyncFeedEventRecordDto value;

  const SyncFeedEventUpdatedResponseDto(this.value);

  @override
  String get status => 'sync_feed_event_updated';

  factory SyncFeedEventUpdatedResponseDto.fromJson(Map<String, dynamic> json) =>
      SyncFeedEventUpdatedResponseDto(SyncFeedEventRecordDto.fromJson(json));

  @override
  Map<String, dynamic> toJson() => {
    'status': 'sync_feed_event_updated',
    ...value.toJson(),
  };
}

final class DatabaseBackupExportedResponseDto extends ManagementResponseDto {
  final String backupJson;
  final int contractsCount;
  final bool encrypted;
  final int historyEntriesCount;
  final bool includeHistory;
  final String? outputPath;
  final int trustedPeersCount;

  const DatabaseBackupExportedResponseDto({
    required this.backupJson,
    required this.contractsCount,
    required this.encrypted,
    required this.historyEntriesCount,
    required this.includeHistory,
    this.outputPath,
    required this.trustedPeersCount,
  });

  @override
  String get status => 'database_backup_exported';

  factory DatabaseBackupExportedResponseDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return DatabaseBackupExportedResponseDto(
      backupJson: json['backup_json'].toString(),
      contractsCount: (json['contracts_count'] as num).toInt(),
      encrypted: json['encrypted'] as bool,
      historyEntriesCount: (json['history_entries_count'] as num).toInt(),
      includeHistory: json['include_history'] as bool,
      outputPath: json['output_path']?.toString(),
      trustedPeersCount: (json['trusted_peers_count'] as num).toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'database_backup_exported',
    'backup_json': backupJson,
    'contracts_count': contractsCount,
    'encrypted': encrypted,
    'history_entries_count': historyEntriesCount,
    'include_history': includeHistory,
    if (outputPath != null) 'output_path': outputPath,
    'trusted_peers_count': trustedPeersCount,
  };
}

final class DatabaseBackupImportedResponseDto extends ManagementResponseDto {
  final int contractsCount;
  final String deviceId;
  final String displayName;
  final int historyEntriesCount;
  final bool includeHistory;
  final int trustedPeersCount;

  const DatabaseBackupImportedResponseDto({
    required this.contractsCount,
    required this.deviceId,
    required this.displayName,
    required this.historyEntriesCount,
    required this.includeHistory,
    required this.trustedPeersCount,
  });

  @override
  String get status => 'database_backup_imported';

  factory DatabaseBackupImportedResponseDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return DatabaseBackupImportedResponseDto(
      contractsCount: (json['contracts_count'] as num).toInt(),
      deviceId: json['device_id'].toString(),
      displayName: json['display_name'].toString(),
      historyEntriesCount: (json['history_entries_count'] as num).toInt(),
      includeHistory: json['include_history'] as bool,
      trustedPeersCount: (json['trusted_peers_count'] as num).toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'database_backup_imported',
    'contracts_count': contractsCount,
    'device_id': deviceId,
    'display_name': displayName,
    'history_entries_count': historyEntriesCount,
    'include_history': includeHistory,
    'trusted_peers_count': trustedPeersCount,
  };
}

final class EventSubscriptionStartedResponseDto extends ManagementResponseDto {
  final int currentSeq;

  const EventSubscriptionStartedResponseDto({required this.currentSeq});

  @override
  String get status => 'event_subscription_started';

  factory EventSubscriptionStartedResponseDto.fromJson(
    Map<String, dynamic> json,
  ) {
    return EventSubscriptionStartedResponseDto(
      currentSeq: (json['current_seq'] as num).toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'event_subscription_started',
    'current_seq': currentSeq,
  };
}

final class SchedulerStatusResponseDto extends ManagementResponseDto {
  final SchedulerConfigDto config;
  final List<PeerReachabilitySnapshotDto> peerReachability;
  final SchedulerStatusSummaryDto summary;

  const SchedulerStatusResponseDto({
    required this.config,
    required this.peerReachability,
    required this.summary,
  });

  @override
  String get status => 'scheduler_status';

  factory SchedulerStatusResponseDto.fromJson(Map<String, dynamic> json) {
    return SchedulerStatusResponseDto(
      config: SchedulerConfigDto.fromJson(
        Map<String, dynamic>.from(json['config'] as Map),
      ),
      peerReachability: (json['peer_reachability'] as List<dynamic>)
          .map(
            (e) => PeerReachabilitySnapshotDto.fromJson(
              Map<String, dynamic>.from(e as Map),
            ),
          )
          .toList(),
      summary: SchedulerStatusSummaryDto.fromJson(
        Map<String, dynamic>.from(json['summary'] as Map),
      ),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'scheduler_status',
    'config': config.toJson(),
    'peer_reachability': peerReachability.map((e) => e.toJson()).toList(),
    'summary': summary.toJson(),
  };
}

final class SyncTriggeredResponseDto extends ManagementResponseDto {
  final bool alreadyRunning;
  final String contractId;
  final int revision;

  const SyncTriggeredResponseDto({
    required this.alreadyRunning,
    required this.contractId,
    required this.revision,
  });

  @override
  String get status => 'sync_triggered';

  factory SyncTriggeredResponseDto.fromJson(Map<String, dynamic> json) {
    return SyncTriggeredResponseDto(
      alreadyRunning: json['already_running'] as bool,
      contractId: json['contract_id'].toString(),
      revision: (json['revision'] as num).toInt(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'sync_triggered',
    'already_running': alreadyRunning,
    'contract_id': contractId,
    'revision': revision,
  };
}

final class SyncAllTriggeredResponseDto extends ManagementResponseDto {
  final List<String> contractIds;

  const SyncAllTriggeredResponseDto({required this.contractIds});

  @override
  String get status => 'sync_all_triggered';

  factory SyncAllTriggeredResponseDto.fromJson(Map<String, dynamic> json) {
    return SyncAllTriggeredResponseDto(
      contractIds: (json['contract_ids'] as List<dynamic>)
          .map((e) => e.toString())
          .toList(),
    );
  }

  @override
  Map<String, dynamic> toJson() => {
    'status': 'sync_all_triggered',
    'contract_ids': contractIds.map((e) => e).toList(),
  };
}

final class SchedulerAcknowledgedResponseDto extends ManagementResponseDto {
  const SchedulerAcknowledgedResponseDto();

  @override
  String get status => 'scheduler_acknowledged';

  factory SchedulerAcknowledgedResponseDto.fromJson(Map<String, dynamic> json) {
    return const SchedulerAcknowledgedResponseDto();
  }

  @override
  Map<String, dynamic> toJson() => {'status': 'scheduler_acknowledged'};
}

final class DaemonShuttingDownResponseDto extends ManagementResponseDto {
  const DaemonShuttingDownResponseDto();

  @override
  String get status => 'daemon_shutting_down';

  factory DaemonShuttingDownResponseDto.fromJson(Map<String, dynamic> json) {
    return const DaemonShuttingDownResponseDto();
  }

  @override
  Map<String, dynamic> toJson() => {'status': 'daemon_shutting_down'};
}

final class ErrorResponseDto extends ManagementResponseDto {
  final CoreErrorDto value;

  const ErrorResponseDto(this.value);

  @override
  String get status => 'error';

  factory ErrorResponseDto.fromJson(Map<String, dynamic> json) =>
      ErrorResponseDto(CoreErrorDto.fromJson(json));

  @override
  Map<String, dynamic> toJson() => {'status': 'error', ...value.toJson()};
}
