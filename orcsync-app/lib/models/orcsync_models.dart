import 'dart:convert';

import 'dto_extensions.dart';
import 'generated/wire_models.g.dart';
import 'orcsync_errors.dart';

export 'dto_extensions.dart';
export 'generated/wire_models.g.dart';
export 'orcsync_errors.dart';

class NodeDiagnostics {
  final String deviceId;
  final String displayName;
  final String certFingerprintBlake3;
  final String? peerListenAddr;
  final String platform;
  final String observationLimitationNotice;
  final int totalSpoolBytes;
  final int maxSpoolBytes;
  final int? availableArchiveBytes;
  final int activeContractsCount;
  final int trustedPeersCount;
  final int archiveEntriesCount;
  final String archiveDir;
  final String dataDir;
  final String coreVersion;
  final String? defaultDestinationRoot;
  final bool defaultDestinationIsConfigured;
  final bool defaultDestinationIsAppPrivate;
  final bool requireSafTargetsOnly;

  const NodeDiagnostics({
    required this.deviceId,
    required this.displayName,
    required this.certFingerprintBlake3,
    required this.peerListenAddr,
    required this.platform,
    required this.observationLimitationNotice,
    required this.totalSpoolBytes,
    required this.maxSpoolBytes,
    required this.availableArchiveBytes,
    required this.activeContractsCount,
    required this.trustedPeersCount,
    required this.archiveEntriesCount,
    this.archiveDir = '',
    this.dataDir = '',
    this.coreVersion = kOrcsyncAppVersion,
    this.defaultDestinationRoot,
    this.defaultDestinationIsConfigured = true,
    this.defaultDestinationIsAppPrivate = false,
    this.requireSafTargetsOnly = false,
  });

  /// Effective configured default destination root for new incoming syncs,
  /// or empty string when Android has not configured a shared SAF folder yet.
  String get effectiveDefaultDestinationRoot {
    final explicit = defaultDestinationRoot?.trim() ?? '';
    if (explicit.isNotEmpty) {
      if (requireSafTargetsOnly &&
          !explicit.toLowerCase().startsWith('content://')) {
        return '';
      }
      return explicit;
    }
    if (!requireSafTargetsOnly &&
        defaultDestinationIsConfigured &&
        !defaultDestinationIsAppPrivate) {
      return archiveDir;
    }
    return '';
  }

  factory NodeDiagnostics.fromDto(
    AgentDiagnosticsReportDto dto, {
    String archiveDir = '',
    String dataDir = '',
  }) {
    final rawDefault = dto.defaultDestinationRoot?.trim();
    return NodeDiagnostics(
      deviceId: dto.deviceId,
      displayName: dto.displayName.isEmpty ? 'This Device' : dto.displayName,
      certFingerprintBlake3: dto.certFingerprintBlake3,
      peerListenAddr: dto.peerListenAddr,
      platform: dto.platform.wireValue,
      observationLimitationNotice: dto.observationLimitationNotice,
      totalSpoolBytes: dto.totalSpoolBytes,
      maxSpoolBytes: dto.maxSpoolBytes,
      availableArchiveBytes: dto.availableArchiveBytes,
      activeContractsCount: dto.activeContractsCount,
      trustedPeersCount: dto.trustedPeersCount,
      archiveEntriesCount: dto.archiveEntriesCount,
      archiveDir: archiveDir,
      dataDir: dataDir,
      coreVersion: dto.coreVersion.trim().isNotEmpty
          ? dto.coreVersion.trim()
          : kOrcsyncAppVersion,
      defaultDestinationRoot:
          (rawDefault != null && rawDefault.isNotEmpty) ? rawDefault : null,
      defaultDestinationIsConfigured: dto.defaultDestinationIsConfigured,
      defaultDestinationIsAppPrivate: dto.defaultDestinationIsAppPrivate,
      requireSafTargetsOnly: dto.requireSafTargetsOnly,
    );
  }
}

class OutboundPairingSessionModel {
  final String requestId;
  final String sasCode;
  final String peerDeviceId;
  final String peerDisplayName;
  final String peerCertPem;
  final String peerCertFingerprintBlake3;
  final String endpointAddr;
  final bool alreadyTrusted;
  final bool isSasMode;

  const OutboundPairingSessionModel({
    required this.requestId,
    required this.sasCode,
    required this.peerDeviceId,
    required this.peerDisplayName,
    required this.peerCertPem,
    required this.peerCertFingerprintBlake3,
    required this.endpointAddr,
    this.alreadyTrusted = false,
    this.isSasMode = false,
  });

  factory OutboundPairingSessionModel.fromDto(
    OutboundPairingInitiatedResponseDto dto, {
    bool isSasMode = false,
  }) =>
      OutboundPairingSessionModel(
        requestId: dto.requestId,
        sasCode: dto.sasCode,
        peerDeviceId: dto.peerDeviceId,
        peerDisplayName: dto.peerDisplayName,
        peerCertPem: dto.peerCertPem,
        peerCertFingerprintBlake3: dto.peerCertFingerprintBlake3,
        endpointAddr: dto.endpointAddr,
        alreadyTrusted: dto.alreadyTrusted,
        isSasMode: isSasMode,
      );
}

enum PeerReachabilityState {
  directLink,
  onlineWifi,
  offline,
  checking,
  revoked,
}

class PeerReachabilityInfo {
  final PeerReachabilityState state;
  final int? availableCapacityBytes;
  final DateTime? lastCheckedAt;
  final String? activeEndpoint;
  final bool hasDirectCredentials;
  final DateTime? lastUdpBeaconAt;
  final String? lastUdpEndpoint;

  const PeerReachabilityInfo({
    required this.state,
    this.availableCapacityBytes,
    this.lastCheckedAt,
    this.activeEndpoint,
    this.hasDirectCredentials = false,
    this.lastUdpBeaconAt,
    this.lastUdpEndpoint,
  });

  bool get isReachable =>
      state == PeerReachabilityState.directLink ||
      state == PeerReachabilityState.onlineWifi;

  /// True when a UDP discovery packet arrived recently (< 2 minutes) yet mTLS TCP
  /// reachability is currently offline (typically caused by an inbound firewall on the peer).
  bool get udpHeardRecently {
    if (state != PeerReachabilityState.offline) return false;
    final seenAt = lastUdpBeaconAt;
    if (seenAt == null) return false;
    return DateTime.now().toUtc().difference(seenAt) <=
        const Duration(minutes: 2);
  }

  String get statusLabel => switch (state) {
        PeerReachabilityState.directLink => 'Direct Link',
        PeerReachabilityState.onlineWifi => 'Online',
        PeerReachabilityState.offline => 'Offline',
        PeerReachabilityState.checking => 'Checking…',
        PeerReachabilityState.revoked => 'Revoked',
      };

  String get transportLabel => switch (state) {
        PeerReachabilityState.directLink => 'Direct Link',
        PeerReachabilityState.onlineWifi => 'Wi-Fi',
        PeerReachabilityState.offline => 'Offline',
        PeerReachabilityState.checking => 'Checking…',
        PeerReachabilityState.revoked => 'Revoked',
      };

  PeerReachabilityInfo copyWith({
    PeerReachabilityState? state,
    int? availableCapacityBytes,
    bool clearAvailableCapacity = false,
    DateTime? lastCheckedAt,
    String? activeEndpoint,
    bool clearActiveEndpoint = false,
    bool? hasDirectCredentials,
    DateTime? lastUdpBeaconAt,
    String? lastUdpEndpoint,
  }) =>
      PeerReachabilityInfo(
        state: state ?? this.state,
        availableCapacityBytes: clearAvailableCapacity
            ? null
            : (availableCapacityBytes ?? this.availableCapacityBytes),
        lastCheckedAt: lastCheckedAt ?? this.lastCheckedAt,
        activeEndpoint: clearActiveEndpoint
            ? null
            : (activeEndpoint ?? this.activeEndpoint),
        hasDirectCredentials:
            hasDirectCredentials ?? this.hasDirectCredentials,
        lastUdpBeaconAt: lastUdpBeaconAt ?? this.lastUdpBeaconAt,
        lastUdpEndpoint: lastUdpEndpoint ?? this.lastUdpEndpoint,
      );
}

class ContractModel {
  final String contractId;
  final int revision;
  final String sourceDeviceId;
  final String targetDeviceId;
  final String state;
  final String documentJson;
  final Map<String, dynamic> parsedDocument;
  final String documentDigestShort;
  final String? localSourceCollectionId;
  final String? localTargetArchiveRoot;
  final String updatedAt;
  final ContractProgressSummaryDto? progress;
  final bool targetApprovedReadyToConfirm;
  final String? pendingTargetTemplate;
  final ContractLocalPolicyModel? localPolicy;
  final String? sharedLayoutPreview;
  final String? localAlias;

  const ContractModel({
    required this.contractId,
    required this.revision,
    required this.sourceDeviceId,
    required this.targetDeviceId,
    required this.state,
    required this.documentJson,
    required this.parsedDocument,
    required this.documentDigestShort,
    required this.localSourceCollectionId,
    this.localTargetArchiveRoot,
    required this.updatedAt,
    this.progress,
    this.targetApprovedReadyToConfirm = false,
    this.pendingTargetTemplate,
    this.localPolicy,
    this.sharedLayoutPreview,
    this.localAlias,
  });

  factory ContractModel.fromDto(
    StoredContractRevisionDto dto, {
    ContractProgressSummaryDto? progress,
    bool targetApprovedReadyToConfirm = false,
    String? pendingTargetTemplate,
    String? localSourceCollectionId,
    String? localTargetArchiveRoot,
    ContractLocalPolicyModel? localPolicy,
    String? sharedLayoutPreview,
  }) {
    Map<String, dynamic> doc = {};
    try {
      doc = jsonDecode(dto.documentJson) as Map<String, dynamic>;
    } catch (_) {}

    final digestVal = dto.documentDigest.value;
    final digestShort =
        digestVal.length > 12 ? digestVal.substring(0, 12) : digestVal;
    final trimmedAlias = dto.localAlias?.trim();

    return ContractModel(
      contractId: dto.contractId,
      revision: dto.revision,
      sourceDeviceId: dto.sourceDeviceId,
      targetDeviceId: dto.targetDeviceId,
      state: dto.state.wireValue,
      documentJson: dto.documentJson,
      parsedDocument: doc,
      documentDigestShort: digestShort,
      localSourceCollectionId: localSourceCollectionId,
      localTargetArchiveRoot: localTargetArchiveRoot,
      updatedAt: dto.updatedAt,
      progress: progress,
      targetApprovedReadyToConfirm: targetApprovedReadyToConfirm,
      pendingTargetTemplate: pendingTargetTemplate,
      localPolicy: localPolicy,
      sharedLayoutPreview: sharedLayoutPreview,
      localAlias:
          (trimmedAlias != null && trimmedAlias.isNotEmpty) ? trimmedAlias : null,
    );
  }

  ContractModel copyWithState(String nextState) => ContractModel(
        contractId: contractId,
        revision: revision,
        sourceDeviceId: sourceDeviceId,
        targetDeviceId: targetDeviceId,
        state: nextState,
        documentJson: documentJson,
        parsedDocument: parsedDocument,
        documentDigestShort: documentDigestShort,
        localSourceCollectionId: localSourceCollectionId,
        localTargetArchiveRoot: localTargetArchiveRoot,
        updatedAt: updatedAt,
        progress: progress,
        targetApprovedReadyToConfirm: targetApprovedReadyToConfirm,
        pendingTargetTemplate: pendingTargetTemplate,
        localPolicy: localPolicy,
        sharedLayoutPreview: sharedLayoutPreview,
        localAlias: localAlias,
      );

  ContractModel copyWithAlias(String? nextAlias) {
    final trimmed = nextAlias?.trim();
    return ContractModel(
      contractId: contractId,
      revision: revision,
      sourceDeviceId: sourceDeviceId,
      targetDeviceId: targetDeviceId,
      state: state,
      documentJson: documentJson,
      parsedDocument: parsedDocument,
      documentDigestShort: documentDigestShort,
      localSourceCollectionId: localSourceCollectionId,
      localTargetArchiveRoot: localTargetArchiveRoot,
      updatedAt: updatedAt,
      progress: progress,
      targetApprovedReadyToConfirm: targetApprovedReadyToConfirm,
      pendingTargetTemplate: pendingTargetTemplate,
      localPolicy: localPolicy,
      sharedLayoutPreview: sharedLayoutPreview,
      localAlias: (trimmed != null && trimmed.isNotEmpty) ? trimmed : null,
    );
  }

  String get key => '$contractId:$revision';

  bool get isDeletable =>
      state == 'revoked' || state == 'rejected' || state == 'expired';

  String? get expiresAt => parsedDocument['expires_at']?.toString();

  bool isSourceFor(String myDeviceId) => sourceDeviceId == myDeviceId;
  bool isTargetFor(String myDeviceId) => targetDeviceId == myDeviceId;

  Map<String, dynamic>? get primaryMapping {
    final list = parsedDocument['source_mappings'];
    if (list is List && list.isNotEmpty && list.first is Map) {
      return Map<String, dynamic>.from(list.first as Map);
    }
    return null;
  }

  bool get hasCustomAlias =>
      localAlias != null && localAlias!.trim().isNotEmpty;

  String get rawMappingLabel => primaryMapping?['label']?.toString() ?? 'Sync';

  String get mappingLabel => hasCustomAlias ? localAlias!.trim() : rawMappingLabel;

  String get selectionStartMode =>
      primaryMapping?['selection_start_mode']?.toString() ?? 'include_existing';

  String get renamePolicy =>
      primaryMapping?['rename_policy']?.toString() ?? 'rename_existing';

  List<String> get includeExtensions {
    final raw = primaryMapping?['include_extensions'];
    if (raw is List) {
      return raw
          .map((e) => e.toString().toLowerCase())
          .where((e) => e.isNotEmpty)
          .toList();
    }
    return const [];
  }

  int? get maxFileBytes =>
      (primaryMapping?['max_file_bytes'] as num?)?.toInt();

  Map<String, dynamic>? get primaryTargetTerms {
    final terms = parsedDocument['target_terms'];
    if (terms is Map && terms.isNotEmpty) {
      final val = terms.values.first;
      if (val is Map) return Map<String, dynamic>.from(val);
    }
    return null;
  }

  Map<String, dynamic>? get routingRule {
    final rr = primaryTargetTerms?['routing_rule'];
    if (rr is Map) return Map<String, dynamic>.from(rr);
    return null;
  }

  String? get routingTemplate =>
      localPolicy?.template ??
      sharedLayoutPreview ??
      pendingTargetTemplate ??
      routingRule?['template']?.toString();

  String? get calendarTimezone =>
      localPolicy?.calendarTimezone ??
      routingRule?['calendar_timezone']?.toString();

  String? get fallbackTemplate {
    if (localPolicy != null) return localPolicy!.fallbackTemplate;
    final mmp = routingRule?['missing_metadata_policy'];
    if (mmp is Map && mmp['policy'] == 'route_to_fallback_dir') {
      return mmp['value']?.toString();
    }
    return null;
  }

  Map<String, String> get categoryOverrides {
    if (localPolicy != null) return localPolicy!.categoryOverrides;
    final raw = routingRule?['category_overrides'];
    if (raw is Map) {
      return raw.map((k, v) => MapEntry(k.toString(), v.toString()));
    }
    return const {};
  }

  int? get maxAcceptedFileBytes =>
      (primaryTargetTerms?['max_accepted_file_bytes'] as num?)?.toInt();

  String get friendlyStateLabel {
    if (state == 'proposed' && targetApprovedReadyToConfirm) {
      return 'Ready to Activate';
    }
    switch (state) {
      case 'active':
        return 'Active';
      case 'proposed':
        return 'Pending Approval';
      case 'needs_confirmation':
        return 'Needs Confirmation';
      case 'expired':
        return 'Expired';
      case 'target_approved':
        return 'Approved (Awaiting Source)';
      case 'paused':
        return 'Paused';
      case 'rejected':
        return 'Declined';
      case 'revoked':
        return 'Stopped';
      default:
        return state;
    }
  }
}

class ContractMigrationStatusModel {
  final String contractId;
  final String syncState;
  final MigrationJobSummaryDto? job;
  final List<MigrationItemSummaryDto> items;

  const ContractMigrationStatusModel({
    required this.contractId,
    required this.syncState,
    this.job,
    this.items = const [],
  });

  factory ContractMigrationStatusModel.fromSummaryDto(
    ContractMigrationStatusSummaryDto dto,
  ) =>
      ContractMigrationStatusModel(
        contractId: dto.contractId,
        syncState: dto.syncState,
        job: dto.job,
      );

  factory ContractMigrationStatusModel.fromResponseDto(
    MigrationStatusResponseDto dto,
  ) =>
      ContractMigrationStatusModel(
        contractId: dto.contractId,
        syncState: dto.syncState,
        job: dto.job,
        items: List<MigrationItemSummaryDto>.unmodifiable(dto.items),
      );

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

class ContractLocalPolicyModel {
  final String contractId;
  final String? destinationRoot;
  final String? presetId;
  final String template;
  final String calendarTimezone;
  final String fallbackTemplate;
  final bool shareLayoutPreviewWithSender;
  final CollisionPolicyDto collisionPolicy;
  final Map<String, String> categoryOverrides;

  const ContractLocalPolicyModel({
    required this.contractId,
    this.destinationRoot,
    this.presetId,
    required this.template,
    required this.calendarTimezone,
    required this.fallbackTemplate,
    required this.shareLayoutPreviewWithSender,
    this.collisionPolicy = CollisionPolicyDto.replace,
    this.categoryOverrides = const {},
  });

  factory ContractLocalPolicyModel.fromDto(
    ContractLocalPolicyResponseDto dto,
  ) {
    final first = dto.policies.isNotEmpty ? dto.policies.first : null;
    return ContractLocalPolicyModel(
      contractId: dto.contractId,
      destinationRoot: dto.destinationRoot,
      presetId: first?.presetId,
      template:
          first?.routingRule.template ?? '{rel_dir}/{filename}',
      calendarTimezone: first?.routingRule.calendarTimezone ?? 'UTC',
      fallbackTemplate: first != null
          ? fallbackTemplateOf(first.routingRule)
          : 'UNSORTED/{rel_dir}/{filename}',
      shareLayoutPreviewWithSender: first?.shareLayoutPreviewWithSender ?? false,
      collisionPolicy:
          first?.collisionPolicy ?? CollisionPolicyDto.replace,
      categoryOverrides: first?.routingRule.categoryOverrides ?? const {},
    );
  }
}

class ProposeSyncResult {
  final String contractId;
  final bool deliveredToPeer;
  final Object? deliveryError;

  const ProposeSyncResult({
    required this.contractId,
    required this.deliveredToPeer,
    this.deliveryError,
  });
}

class ConfirmSyncResult {
  final bool activatedLocally;
  final bool confirmedOnPeer;
  final Object? peerError;

  const ConfirmSyncResult({
    required this.activatedLocally,
    required this.confirmedOnPeer,
    this.peerError,
  });
}
