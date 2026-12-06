import 'dart:convert';

import 'generated/wire_models.g.dart';
import 'orcsync_errors.dart';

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

class DefaultDestinationModel {
  final String? destinationRoot;
  final String fallbackArchiveDir;
  final bool isConfigured;
  final bool isAppPrivateFallback;
  final int? availableBytes;

  const DefaultDestinationModel({
    required this.destinationRoot,
    required this.fallbackArchiveDir,
    required this.isConfigured,
    required this.isAppPrivateFallback,
    required this.availableBytes,
  });

  factory DefaultDestinationModel.fromDto(
    DefaultDestinationRootResponseDto dto,
  ) {
    final rawDest = dto.destinationRoot?.trim();
    return DefaultDestinationModel(
      destinationRoot:
          (rawDest != null && rawDest.isNotEmpty) ? rawDest : null,
      fallbackArchiveDir: dto.fallbackArchiveDir,
      isConfigured: dto.isConfigured,
      isAppPrivateFallback: dto.isAppPrivateFallback,
      availableBytes: dto.availableBytes,
    );
  }
}

class PairingOfferModel {
  final String deviceId;
  final String displayName;
  final String certPem;
  final String certFingerprintBlake3;
  final String? endpointAddr;

  const PairingOfferModel({
    required this.deviceId,
    required this.displayName,
    required this.certPem,
    required this.certFingerprintBlake3,
    required this.endpointAddr,
  });

  factory PairingOfferModel.fromDto(PairingOfferDto dto) => PairingOfferModel(
        deviceId: dto.deviceId,
        displayName: dto.displayName,
        certPem: dto.certPem,
        certFingerprintBlake3: dto.certFingerprintBlake3,
        endpointAddr: dto.endpointAddr,
      );

  PairingOfferDto toDto() => PairingOfferDto(
        deviceId: deviceId,
        displayName: displayName,
        certPem: certPem,
        certFingerprintBlake3: certFingerprintBlake3,
        endpointAddr: endpointAddr,
      );

  factory PairingOfferModel.fromJson(Map<String, dynamic> json) =>
      PairingOfferModel.fromDto(PairingOfferDto.fromJson(json));

  Map<String, dynamic> toJson() => toDto().toJson();
}

class PairingOfferV2Model {
  final int version;
  final String deviceId;
  final String displayName;
  final String endpointAddr;
  final String certFingerprintBlake3;
  final String pairingToken;
  final String expiresAt;

  const PairingOfferV2Model({
    this.version = 2,
    required this.deviceId,
    required this.displayName,
    required this.endpointAddr,
    required this.certFingerprintBlake3,
    required this.pairingToken,
    required this.expiresAt,
  });

  factory PairingOfferV2Model.fromDto(PairingOfferV2Dto dto) =>
      PairingOfferV2Model(
        version: dto.version,
        deviceId: dto.deviceId,
        displayName: dto.displayName,
        endpointAddr: dto.endpointAddr,
        certFingerprintBlake3: dto.certFingerprintBlake3,
        pairingToken: dto.pairingToken,
        expiresAt: dto.expiresAt,
      );

  PairingOfferV2Dto toDto() => PairingOfferV2Dto(
        version: version,
        deviceId: deviceId,
        displayName: displayName,
        endpointAddr: endpointAddr,
        certFingerprintBlake3: certFingerprintBlake3,
        pairingToken: pairingToken,
        expiresAt: expiresAt,
      );

  factory PairingOfferV2Model.fromJson(Map<String, dynamic> json) =>
      PairingOfferV2Model.fromDto(PairingOfferV2Dto.fromJson(json));

  Map<String, dynamic> toJson() => toDto().toJson();
}

class PendingPairingRequestModel {
  final String requestId;
  final String mode; // 'qr_token' | 'lan_sas'
  final String peerDeviceId;
  final String peerDisplayName;
  final String peerCertFingerprintBlake3;
  final String? peerEndpointAddr;
  final String sasCode;
  final String status;

  const PendingPairingRequestModel({
    required this.requestId,
    required this.mode,
    required this.peerDeviceId,
    required this.peerDisplayName,
    required this.peerCertFingerprintBlake3,
    this.peerEndpointAddr,
    required this.sasCode,
    required this.status,
  });

  factory PendingPairingRequestModel.fromDto(PendingPairingRequestDto dto) =>
      PendingPairingRequestModel(
        requestId: dto.requestId,
        mode: dto.mode.wireValue,
        peerDeviceId: dto.peerDeviceId,
        peerDisplayName: dto.peerDisplayName,
        peerCertFingerprintBlake3: dto.peerCertFingerprintBlake3,
        peerEndpointAddr: dto.peerEndpointAddr,
        sasCode: dto.sasCode,
        status: dto.status.wireValue,
      );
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

class TrustedPeerModel {
  final String deviceId;
  final String displayName;
  final String? localAlias;
  final String certFingerprintBlake3;
  final String? endpointAddr;
  final String pairedAt;
  final bool revoked;
  final int capabilitiesGeneration;

  const TrustedPeerModel({
    required this.deviceId,
    required this.displayName,
    this.localAlias,
    required this.certFingerprintBlake3,
    required this.endpointAddr,
    required this.pairedAt,
    required this.revoked,
    required this.capabilitiesGeneration,
  });

  bool get hasCustomAlias =>
      localAlias != null && localAlias!.trim().isNotEmpty;

  String get effectiveDisplayName =>
      hasCustomAlias ? localAlias!.trim() : displayName;

  factory TrustedPeerModel.fromDto(TrustedPeerRecordDto dto) {
    final trimmedAlias = dto.localAlias?.trim();
    return TrustedPeerModel(
      deviceId: dto.deviceId,
      displayName:
          dto.displayName.isEmpty ? 'Unnamed Device' : dto.displayName,
      localAlias:
          (trimmedAlias != null && trimmedAlias.isNotEmpty) ? trimmedAlias : null,
      certFingerprintBlake3: dto.certFingerprintBlake3,
      endpointAddr: dto.endpointAddr,
      pairedAt: dto.pairedAt,
      revoked: dto.revoked,
      capabilitiesGeneration: dto.capabilitiesGeneration,
    );
  }
}

class PeerAliasUpdateResult {
  final TrustedPeerModel peer;
  final List<String> affectedContractIds;

  const PeerAliasUpdateResult({
    required this.peer,
    required this.affectedContractIds,
  });

  factory PeerAliasUpdateResult.fromDto(PeerAliasUpdatedResponseDto dto) =>
      PeerAliasUpdateResult(
        peer: TrustedPeerModel.fromDto(dto.peer),
        affectedContractIds: List<String>.unmodifiable(dto.affectedContractIds),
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

class DiscoveredPeerModel {
  final String deviceId;
  final String displayName;
  final String endpointAddr;
  final String certFingerprintBlake3;
  final int protocolVersion;
  final String? observedAt;

  const DiscoveredPeerModel({
    required this.deviceId,
    required this.displayName,
    required this.endpointAddr,
    required this.certFingerprintBlake3,
    required this.protocolVersion,
    this.observedAt,
  });

  factory DiscoveredPeerModel.fromDto(PeerDiscoveryBeaconDto dto) =>
      DiscoveredPeerModel(
        deviceId: dto.deviceId,
        displayName:
            dto.displayName.isEmpty ? 'ORCSync Device' : dto.displayName,
        endpointAddr: dto.endpointAddr,
        certFingerprintBlake3: dto.certFingerprintBlake3,
        protocolVersion: dto.protocolVersion,
        observedAt: dto.observedAt,
      );
}

class SourceCollectionModel {
  final String collectionId;
  final String label;
  final String adapterKind;
  final String? localPath;
  final int latestGeneration;
  final int indexedFilesCount;
  final int capturedVersionsCount;

  const SourceCollectionModel({
    required this.collectionId,
    required this.label,
    required this.adapterKind,
    required this.localPath,
    required this.latestGeneration,
    required this.indexedFilesCount,
    required this.capturedVersionsCount,
  });

  factory SourceCollectionModel.fromDto(SourceCollectionOverviewDto dto) =>
      SourceCollectionModel(
        collectionId: dto.collectionId,
        label: dto.label.isEmpty ? 'Folder' : dto.label,
        adapterKind: dto.adapterKind,
        localPath: dto.localPath,
        latestGeneration: dto.latestGeneration,
        indexedFilesCount: dto.indexedFilesCount,
        capturedVersionsCount: dto.capturedVersionsCount,
      );

  String get shortLocation {
    final p = localPath ?? '';
    if (p.isEmpty) return adapterKind;
    if (p.startsWith('content://')) {
      final decoded = Uri.decodeFull(p);
      final idx = decoded.lastIndexOf(':');
      if (idx >= 0 && idx + 1 < decoded.length) {
        return decoded.substring(idx + 1);
      }
      return 'Android Folder';
    }
    final parts = p.split('/').where((s) => s.isNotEmpty).toList();
    if (parts.length <= 2) return p;
    return '…/${parts[parts.length - 2]}/${parts.last}';
  }
}

class IndexedFileModel {
  final String fileId;
  final String relativePath;
  final String filename;
  final int sizeBytes;
  final String availabilityState;
  final bool hasDigest;

  const IndexedFileModel({
    required this.fileId,
    required this.relativePath,
    required this.filename,
    required this.sizeBytes,
    required this.availabilityState,
    required this.hasDigest,
  });

  factory IndexedFileModel.fromDto(IndexedFileRecordDto dto) =>
      IndexedFileModel(
        fileId: dto.fileId,
        relativePath: dto.relativePath,
        filename: dto.fileName,
        sizeBytes: dto.byteLen,
        availabilityState: dto.availabilityState.wireValue,
        hasDigest: dto.contentDigest != null,
      );
}

class ContractProgressModel {
  final int committedCount;
  final int pendingCount;
  final int inFlightCount;
  final int failedCount;

  const ContractProgressModel({
    required this.committedCount,
    required this.pendingCount,
    required this.inFlightCount,
    required this.failedCount,
  });

  factory ContractProgressModel.fromDto(ContractProgressSummaryDto dto) =>
      ContractProgressModel(
        committedCount: dto.committedCount,
        pendingCount: dto.pendingCount,
        inFlightCount: dto.inFlightCount,
        failedCount: dto.failedTerminalCount,
      );
}

class ActiveTransferModel {
  final String contractId;
  final int contractRevision;
  final String peerDeviceId;
  final String direction; // 'uploading' | 'downloading'
  final String phase; // 'offering' | 'transferring' | 'finalizing'
  final int batchFilesTotal;
  final int batchFilesDone;
  final int batchBytesTotal;
  final int batchBytesTransferred;
  final String? currentFileName;
  final int currentFileBytesTransferred;
  final int currentFileByteLen;
  final int bytesPerSec;

  const ActiveTransferModel({
    required this.contractId,
    required this.contractRevision,
    required this.peerDeviceId,
    required this.direction,
    required this.phase,
    required this.batchFilesTotal,
    required this.batchFilesDone,
    required this.batchBytesTotal,
    required this.batchBytesTransferred,
    required this.currentFileName,
    required this.currentFileBytesTransferred,
    required this.currentFileByteLen,
    required this.bytesPerSec,
  });

  String get contractKey => '$contractId:$contractRevision';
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

  factory ActiveTransferModel.fromDto(ActiveTransferSnapshotDto dto) =>
      ActiveTransferModel(
        contractId: dto.contractId,
        contractRevision: dto.contractRevision,
        peerDeviceId: dto.peerDeviceId,
        direction: dto.direction,
        phase: dto.phase,
        batchFilesTotal: dto.batchFilesTotal,
        batchFilesDone: dto.batchFilesDone,
        batchBytesTotal: dto.batchBytesTotal,
        batchBytesTransferred: dto.batchBytesTransferred,
        currentFileName: dto.currentFileName,
        currentFileBytesTransferred: dto.currentFileBytesTransferred,
        currentFileByteLen: dto.currentFileByteLen,
        bytesPerSec: dto.bytesPerSec,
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
  final ContractProgressModel? progress;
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
    ContractProgressModel? progress,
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

class ArchiveEntryModel {
  final String archiveEntryId;
  final String sourceDeviceId;
  final String sourceRelativePath;
  final String routedRelativePath;
  final int byteLen;
  final String contractId;
  final int contractRevision;
  final String committedAt;

  const ArchiveEntryModel({
    required this.archiveEntryId,
    required this.sourceDeviceId,
    required this.sourceRelativePath,
    required this.routedRelativePath,
    required this.byteLen,
    required this.contractId,
    required this.contractRevision,
    required this.committedAt,
  });

  factory ArchiveEntryModel.fromDto(ArchiveEntryRecordDto dto) =>
      ArchiveEntryModel(
        archiveEntryId: dto.archiveEntryId,
        sourceDeviceId: dto.sourceDeviceId,
        sourceRelativePath: dto.sourceRelativePath,
        routedRelativePath: dto.routedRelativePath,
        byteLen: dto.byteLen,
        contractId: dto.contractId,
        contractRevision: dto.contractRevision,
        committedAt: dto.committedAt,
      );

  String get filename {
    final parts = routedRelativePath.split('/');
    return parts.isNotEmpty ? parts.last : routedRelativePath;
  }

  String get folderPath {
    final idx = routedRelativePath.lastIndexOf('/');
    return idx > 0 ? routedRelativePath.substring(0, idx) : '';
  }
}

class MigrationJobModel {
  final String jobId;
  final String contractId;
  final int targetPolicySeq;
  final String targetDestinationRoot;
  final String status;
  final int totalEntries;
  final int alreadyInPlaceCount;
  final int movableCount;
  final int movedCount;
  final int missingCount;
  final int conflictCount;
  final int unroutableCount;
  final int failedCount;
  final int bytesTotal;
  final int bytesMigrated;
  final String? currentFileName;
  final String? lastError;
  final String startedAt;
  final String updatedAt;
  final String? completedAt;

  const MigrationJobModel({
    required this.jobId,
    required this.contractId,
    required this.targetPolicySeq,
    required this.targetDestinationRoot,
    required this.status,
    required this.totalEntries,
    required this.alreadyInPlaceCount,
    required this.movableCount,
    required this.movedCount,
    required this.missingCount,
    required this.conflictCount,
    required this.unroutableCount,
    required this.failedCount,
    required this.bytesTotal,
    required this.bytesMigrated,
    this.currentFileName,
    this.lastError,
    required this.startedAt,
    required this.updatedAt,
    this.completedAt,
  });

  factory MigrationJobModel.fromDto(MigrationJobSummaryDto dto) =>
      MigrationJobModel(
        jobId: dto.jobId,
        contractId: dto.contractId,
        targetPolicySeq: dto.targetPolicySeq,
        targetDestinationRoot: dto.targetDestinationRoot,
        status: dto.status.wireValue,
        totalEntries: dto.totalEntries,
        alreadyInPlaceCount: dto.alreadyInPlaceCount,
        movableCount: dto.movableCount,
        movedCount: dto.movedCount,
        missingCount: dto.missingCount,
        conflictCount: dto.conflictCount,
        unroutableCount: dto.unroutableCount,
        failedCount: dto.failedCount,
        bytesTotal: dto.bytesTotal,
        bytesMigrated: dto.bytesMigrated,
        currentFileName: dto.currentFileName,
        lastError: dto.lastError,
        startedAt: dto.startedAt,
        updatedAt: dto.updatedAt,
        completedAt: dto.completedAt,
      );

  bool get isActive => status == 'validating' || status == 'migrating';

  double? get progressFraction {
    if (movableCount <= 0) return null;
    return (movedCount / movableCount).clamp(0.0, 1.0);
  }
}

class MigrationItemModel {
  final String archiveEntryId;
  final String classification;
  final String state;
  final String? sourceRoot;
  final String? sourceRelPath;
  final String targetRoot;
  final String targetRelPath;
  final String? resolvedTargetRelPath;
  final int byteLen;
  final bool keepSourceCopy;
  final String? errorMessage;

  const MigrationItemModel({
    required this.archiveEntryId,
    required this.classification,
    required this.state,
    this.sourceRoot,
    this.sourceRelPath,
    required this.targetRoot,
    required this.targetRelPath,
    this.resolvedTargetRelPath,
    required this.byteLen,
    this.keepSourceCopy = false,
    this.errorMessage,
  });

  factory MigrationItemModel.fromDto(MigrationItemSummaryDto dto) =>
      MigrationItemModel(
        archiveEntryId: dto.archiveEntryId,
        classification: dto.classification.wireValue,
        state: dto.state.wireValue,
        sourceRoot: dto.sourceRoot,
        sourceRelPath: dto.sourceRelPath,
        targetRoot: dto.targetRoot,
        targetRelPath: dto.targetRelPath,
        resolvedTargetRelPath: dto.resolvedTargetRelPath,
        byteLen: dto.byteLen,
        keepSourceCopy: dto.keepSourceCopy,
        errorMessage: dto.errorMessage,
      );
}

class ContractMigrationStatusModel {
  final String contractId;
  final String syncState;
  final MigrationJobModel? job;
  final List<MigrationItemModel> items;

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
        job: dto.job != null ? MigrationJobModel.fromDto(dto.job!) : null,
      );

  factory ContractMigrationStatusModel.fromResponseDto(
    MigrationStatusResponseDto dto,
  ) =>
      ContractMigrationStatusModel(
        contractId: dto.contractId,
        syncState: dto.syncState,
        job: dto.job != null ? MigrationJobModel.fromDto(dto.job!) : null,
        items: dto.items.map(MigrationItemModel.fromDto).toList(growable: false),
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

class ContractRefreshRequestModel {
  final String refreshRequestId;
  final String contractId;
  final int contractRevision;
  final String peerDeviceId;
  final String direction;
  final String status;
  final int totalRequested;
  final int availableOnSender;
  final int refreshedCount;
  final int unavailableOnSender;
  final int modifiedOnSender;
  final String? lastError;
  final String createdAt;
  final String updatedAt;
  final String? completedAt;

  const ContractRefreshRequestModel({
    required this.refreshRequestId,
    required this.contractId,
    required this.contractRevision,
    required this.peerDeviceId,
    required this.direction,
    required this.status,
    required this.totalRequested,
    required this.availableOnSender,
    required this.refreshedCount,
    required this.unavailableOnSender,
    required this.modifiedOnSender,
    this.lastError,
    required this.createdAt,
    required this.updatedAt,
    this.completedAt,
  });

  factory ContractRefreshRequestModel.fromDto(
    ContractRefreshRequestRecordDto dto,
  ) =>
      ContractRefreshRequestModel(
        refreshRequestId: dto.refreshRequestId,
        contractId: dto.contractId,
        contractRevision: dto.contractRevision,
        peerDeviceId: dto.peerDeviceId,
        direction: dto.direction,
        status: dto.status.wireValue,
        totalRequested: dto.totalRequested,
        availableOnSender: dto.availableOnSender,
        refreshedCount: dto.refreshedCount,
        unavailableOnSender: dto.unavailableOnSender,
        modifiedOnSender: dto.modifiedOnSender,
        lastError: dto.lastError,
        createdAt: dto.createdAt,
        updatedAt: dto.updatedAt,
        completedAt: dto.completedAt,
      );

  bool get isActive =>
      status == 'queued_for_peer' ||
      status == 'requested' ||
      status == 'in_progress';
}

class ContractRefreshItemModel {
  final String archiveEntryId;
  final String originalDeliveryId;
  final String mappingId;
  final int expectedByteLen;
  final String state;
  final String? errorMessage;

  const ContractRefreshItemModel({
    required this.archiveEntryId,
    required this.originalDeliveryId,
    required this.mappingId,
    required this.expectedByteLen,
    required this.state,
    this.errorMessage,
  });

  factory ContractRefreshItemModel.fromDto(ContractRefreshItemRecordDto dto) =>
      ContractRefreshItemModel(
        archiveEntryId: dto.archiveEntryId,
        originalDeliveryId: dto.originalDeliveryId,
        mappingId: dto.mappingId,
        expectedByteLen: dto.expectedByteLen,
        state: dto.state.wireValue,
        errorMessage: dto.errorMessage,
      );
}

class ContractRefreshStatusModel {
  final String contractId;
  final bool refreshEligible;
  final ContractRefreshRequestModel? request;
  final List<ContractRefreshItemModel> items;

  const ContractRefreshStatusModel({
    required this.contractId,
    required this.refreshEligible,
    this.request,
    this.items = const [],
  });

  factory ContractRefreshStatusModel.fromDto(
    ContractRefreshStatusSummaryDto dto,
  ) =>
      ContractRefreshStatusModel(
        contractId: dto.contractId,
        refreshEligible: dto.refreshEligible,
        request: dto.request != null
            ? ContractRefreshRequestModel.fromDto(dto.request!)
            : null,
        items: dto.items
            .map(ContractRefreshItemModel.fromDto)
            .toList(growable: false),
      );
}

class ReceivedDestinationSummaryModel {
  final String contractId;
  final int contractRevision;
  final String syncName;
  final String sourceDeviceId;
  final String sourceDeviceName;
  final String contractState;
  final String destinationRoot;
  final int totalFiles;
  final int lastSyncAddedFiles;
  final String? lastSyncAt;
  final ContractMigrationStatusModel? migrationStatus;

  const ReceivedDestinationSummaryModel({
    required this.contractId,
    required this.contractRevision,
    required this.syncName,
    required this.sourceDeviceId,
    required this.sourceDeviceName,
    required this.contractState,
    required this.destinationRoot,
    required this.totalFiles,
    required this.lastSyncAddedFiles,
    this.lastSyncAt,
    this.migrationStatus,
  });

  factory ReceivedDestinationSummaryModel.fromDto(
    ReceivedDestinationSummaryDto dto,
  ) =>
      ReceivedDestinationSummaryModel(
        contractId: dto.contractId,
        contractRevision: dto.contractRevision,
        syncName: dto.syncName,
        sourceDeviceId: dto.sourceDeviceId,
        sourceDeviceName: dto.sourceDeviceName,
        contractState: dto.contractState.wireValue,
        destinationRoot: dto.destinationRoot,
        totalFiles: dto.totalFiles,
        lastSyncAddedFiles: dto.lastSyncAddedFiles,
        lastSyncAt: dto.lastSyncAt,
        migrationStatus: dto.migrationStatus != null
            ? ContractMigrationStatusModel.fromSummaryDto(dto.migrationStatus!)
            : null,
      );
}

class FileTypeMappingModel {
  final String categoryName;
  final List<String> extensions;
  final List<String> mimeTypes;
  final bool isSystemFallback;
  final int sortOrder;

  const FileTypeMappingModel({
    required this.categoryName,
    required this.extensions,
    required this.mimeTypes,
    this.isSystemFallback = false,
    this.sortOrder = 50,
  });

  factory FileTypeMappingModel.fromDto(FileTypeMappingRecordDto dto) =>
      FileTypeMappingModel(
        categoryName: dto.categoryName,
        extensions: dto.extensions.where((e) => e.isNotEmpty).toList(),
        mimeTypes: dto.mimeTypes.where((e) => e.isNotEmpty).toList(),
        isSystemFallback: dto.isSystemFallback,
        sortOrder: dto.sortOrder,
      );
}

String _fallbackTemplateOf(RoutingRuleDto rule) {
  return switch (rule.missingMetadataPolicy) {
    MissingMetadataPolicyRouteToFallbackDirDto(:final value) => value,
    MissingMetadataPolicyUseFallbackFieldDto(:final value) => value,
    MissingMetadataPolicyDeferWithReasonDto(:final value) => value,
    MissingMetadataPolicyRejectWithReasonDto(:final value) => value,
  };
}

class OrganizationPresetModel {
  final String presetId;
  final String name;
  final String subtitle;
  final String iconKey;
  final String? defaultDestinationRoot;
  final String template;
  final String calendarTimezone;
  final String fallbackTemplate;
  final int? maxAcceptedFileBytes;
  final int sortOrder;
  final Map<String, String> categoryOverrides;

  const OrganizationPresetModel({
    required this.presetId,
    required this.name,
    required this.subtitle,
    required this.iconKey,
    this.defaultDestinationRoot,
    required this.template,
    this.calendarTimezone = 'UTC',
    this.fallbackTemplate = '{category}/UNSORTED/{filename}',
    this.maxAcceptedFileBytes,
    this.sortOrder = 50,
    this.categoryOverrides = const {},
  });

  factory OrganizationPresetModel.fromDto(OrganizationPresetRecordDto dto) =>
      OrganizationPresetModel(
        presetId: dto.presetId,
        name: dto.name,
        subtitle: dto.subtitle,
        iconKey: dto.iconKey,
        defaultDestinationRoot: dto.defaultDestinationRoot,
        template: dto.routingRule.template,
        calendarTimezone: dto.routingRule.calendarTimezone,
        fallbackTemplate: _fallbackTemplateOf(dto.routingRule),
        maxAcceptedFileBytes: dto.maxAcceptedFileBytes,
        sortOrder: dto.sortOrder,
        categoryOverrides: dto.routingRule.categoryOverrides,
      );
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
          ? _fallbackTemplateOf(first.routingRule)
          : 'UNSORTED/{rel_dir}/{filename}',
      shareLayoutPreviewWithSender: first?.shareLayoutPreviewWithSender ?? false,
      collisionPolicy:
          first?.collisionPolicy ?? CollisionPolicyDto.replace,
      categoryOverrides: first?.routingRule.categoryOverrides ?? const {},
    );
  }
}

class SyncFeedEventModel {
  final int seqNo;
  final String eventId;
  final String eventKind;
  final SyncFeedDirectionDto direction;
  final SyncFeedSeverityDto severity;
  final SyncFeedActionStateDto actionState;
  final String? contractId;
  final String? peerDeviceId;
  final String? mappingLabel;
  final String title;
  final String? detail;
  final String payloadJson;
  final Map<String, dynamic> payload;
  final String createdAt;
  final String updatedAt;

  const SyncFeedEventModel({
    required this.seqNo,
    required this.eventId,
    required this.eventKind,
    required this.direction,
    required this.severity,
    required this.actionState,
    this.contractId,
    this.peerDeviceId,
    this.mappingLabel,
    required this.title,
    this.detail,
    required this.payloadJson,
    required this.payload,
    required this.createdAt,
    required this.updatedAt,
  });

  bool get isOpen => actionState == SyncFeedActionStateDto.open;
  bool get isIncoming => direction == SyncFeedDirectionDto.incoming;
  bool get isOutgoing => direction == SyncFeedDirectionDto.outgoing;
  bool get isSystem => direction == SyncFeedDirectionDto.system;

  DateTime? get createdAtDateTime => DateTime.tryParse(createdAt)?.toLocal();

  factory SyncFeedEventModel.fromDto(SyncFeedEventRecordDto dto) {
    Map<String, dynamic> decoded = const {};
    try {
      final raw = jsonDecode(dto.payloadJson);
      if (raw is Map) {
        decoded = Map<String, dynamic>.from(raw);
      }
    } catch (_) {}
    return SyncFeedEventModel(
      seqNo: dto.seqNo,
      eventId: dto.eventId,
      eventKind: dto.eventKind,
      direction: dto.direction,
      severity: dto.severity,
      actionState: dto.actionState,
      contractId: dto.contractId,
      peerDeviceId: dto.peerDeviceId,
      mappingLabel: dto.mappingLabel,
      title: dto.title,
      detail: dto.detail,
      payloadJson: dto.payloadJson,
      payload: decoded,
      createdAt: dto.createdAt,
      updatedAt: dto.updatedAt,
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

