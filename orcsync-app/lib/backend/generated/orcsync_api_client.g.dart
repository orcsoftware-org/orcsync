// GENERATED CODE - DO NOT MODIFY BY HAND.
// Source: spec/contracts/management.schema.json + management_golden.json (ADR-0004)
// Regenerate via: make gen-contracts

import '../../models/generated/wire_models.g.dart';
import '../../models/orcsync_errors.dart';
import '../orcsync_backend.dart';

/// Strongly-typed management RPC client wrapping [OrcsyncBackend].
class OrcsyncApiClient {
  final OrcsyncBackend backend;

  const OrcsyncApiClient(this.backend);

  Future<T> _execute<T extends ManagementResponseDto>(
    ManagementRequestDto request,
    String expectedStatus,
  ) async {
    final raw = await backend.sendCommand(request.toJson());
    if (raw['status'] == 'error') {
      final err = CoreErrorDto.fromJson(raw);
      throw OrcsyncBackendException(
        code: err.code.wireValue,
        disposition: err.disposition.wireValue,
        message: err.message,
      );
    }
    final parsed = ManagementResponseDto.fromJson(raw);
    if (parsed is T) {
      return parsed;
    }
    throw FormatException(
      'Command ${request.cmd} expected status $expectedStatus but got ${parsed.status}',
    );
  }

  Future<AgentDiagnosticsReportDto> getDiagnostics() async {
    final res = await _execute<DiagnosticsResponseDto>(
      const GetDiagnosticsRequestDto(),
      'diagnostics',
    );
    return res.value;
  }

  Future<PairingOfferDto> getPairingOffer({String? endpointAddr}) async {
    final res = await _execute<PairingOfferResponseDto>(
      GetPairingOfferRequestDto(endpointAddr: endpointAddr),
      'pairing_offer',
    );
    return res.value;
  }

  Future<PairingOfferV2Dto> startPairingSessionV2({
    String? endpointAddr,
    int? ttlSecs,
  }) async {
    final res = await _execute<PairingOfferV2ResponseDto>(
      StartPairingSessionV2RequestDto(
        endpointAddr: endpointAddr,
        ttlSecs: ttlSecs,
      ),
      'pairing_offer_v2',
    );
    return res.value;
  }

  Future<void> cancelPairingSessionV2() async {
    await _execute<PairingSessionCancelledResponseDto>(
      const CancelPairingSessionV2RequestDto(),
      'pairing_session_cancelled',
    );
  }

  Future<List<PendingPairingRequestDto>> listPendingPairingRequests() async {
    final res = await _execute<PendingPairingRequestsResponseDto>(
      const ListPendingPairingRequestsRequestDto(),
      'pending_pairing_requests',
    );
    return res.items;
  }

  Future<TrustedPeerRecordDto> approvePendingPairing({
    required String requestId,
  }) async {
    final res = await _execute<PeerPairedResponseDto>(
      ApprovePendingPairingRequestDto(requestId: requestId),
      'peer_paired',
    );
    return res.value;
  }

  Future<PendingPairingRejectedResponseDto> rejectPendingPairing({
    required String requestId,
  }) async {
    final res = await _execute<PendingPairingRejectedResponseDto>(
      RejectPendingPairingRequestDto(requestId: requestId),
      'pending_pairing_rejected',
    );
    return res;
  }

  Future<OutboundPairingInitiatedResponseDto> initiateQrPairingV2({
    required PairingOfferV2Dto offer,
  }) async {
    final res = await _execute<OutboundPairingInitiatedResponseDto>(
      InitiateQrPairingV2RequestDto(offer: offer),
      'outbound_pairing_initiated',
    );
    return res;
  }

  Future<OutboundPairingInitiatedResponseDto> initiateSasPairingV2({
    required String endpointAddr,
  }) async {
    final res = await _execute<OutboundPairingInitiatedResponseDto>(
      InitiateSasPairingV2RequestDto(endpointAddr: endpointAddr),
      'outbound_pairing_initiated',
    );
    return res;
  }

  Future<OutboundPairingStatusResponseDto> pollOutboundPairingV2({
    bool autoTrustOnApproved = false,
    required String endpointAddr,
    required String expectedFingerprintBlake3,
    required String peerCertPem,
    required String peerDeviceId,
    required String peerDisplayName,
    required String requestId,
  }) async {
    final res = await _execute<OutboundPairingStatusResponseDto>(
      PollOutboundPairingV2RequestDto(
        autoTrustOnApproved: autoTrustOnApproved,
        endpointAddr: endpointAddr,
        expectedFingerprintBlake3: expectedFingerprintBlake3,
        peerCertPem: peerCertPem,
        peerDeviceId: peerDeviceId,
        peerDisplayName: peerDisplayName,
        requestId: requestId,
      ),
      'outbound_pairing_status',
    );
    return res;
  }

  Future<TrustedPeerRecordDto> approvePeerPairing({
    required String expectedFingerprintBlake3,
    required PairingOfferDto offer,
  }) async {
    final res = await _execute<PeerPairedResponseDto>(
      ApprovePeerPairingRequestDto(
        expectedFingerprintBlake3: expectedFingerprintBlake3,
        offer: offer,
      ),
      'peer_paired',
    );
    return res.value;
  }

  Future<void> revokePeerTrust({required String peerDeviceId}) async {
    await _execute<PeerRevokedResponseDto>(
      RevokePeerTrustRequestDto(peerDeviceId: peerDeviceId),
      'peer_revoked',
    );
  }

  Future<PeerDeletedResponseDto> deleteTrustedPeer({
    required String peerDeviceId,
  }) async {
    final res = await _execute<PeerDeletedResponseDto>(
      DeleteTrustedPeerRequestDto(peerDeviceId: peerDeviceId),
      'peer_deleted',
    );
    return res;
  }

  Future<List<TrustedPeerRecordDto>> listTrustedPeers() async {
    final res = await _execute<TrustedPeersResponseDto>(
      const ListTrustedPeersRequestDto(),
      'trusted_peers',
    );
    return res.items;
  }

  Future<CredentialsRotatedResponseDto> rotateDeviceCredentials() async {
    final res = await _execute<CredentialsRotatedResponseDto>(
      const RotateDeviceCredentialsRequestDto(),
      'credentials_rotated',
    );
    return res;
  }

  Future<void> revokeManagementToken({required String tokenId}) async {
    await _execute<TokenRevokedResponseDto>(
      RevokeManagementTokenRequestDto(tokenId: tokenId),
      'token_revoked',
    );
  }

  Future<SourceCollectionOverviewDto> registerLocalSourceCollection({
    required String label,
    required String path,
  }) async {
    final res = await _execute<SourceCollectionRegisteredResponseDto>(
      RegisterLocalSourceCollectionRequestDto(label: label, path: path),
      'source_collection_registered',
    );
    return res.value;
  }

  Future<List<SourceCollectionOverviewDto>> listSourceCollections() async {
    final res = await _execute<SourceCollectionsResponseDto>(
      const ListSourceCollectionsRequestDto(),
      'source_collections',
    );
    return res.items;
  }

  Future<List<IndexedFileRecordDto>> listIndexedFiles({
    required String collectionId,
  }) async {
    final res = await _execute<IndexedFilesResponseDto>(
      ListIndexedFilesRequestDto(collectionId: collectionId),
      'indexed_files',
    );
    return res.items;
  }

  Future<PeerCapabilitiesResponseDto> queryPeerCapabilities({
    required String peerDeviceId,
  }) async {
    final res = await _execute<PeerCapabilitiesResponseDto>(
      QueryPeerCapabilitiesRequestDto(peerDeviceId: peerDeviceId),
      'peer_capabilities',
    );
    return res;
  }

  Future<List<StoredContractRevisionDto>> listContracts() async {
    final res = await _execute<ContractsResponseDto>(
      const ListContractsRequestDto(),
      'contracts',
    );
    return res.items;
  }

  Future<StoredContractRevisionDto> submitProposalToPeer({
    required String contractId,
    required int revision,
  }) async {
    final res = await _execute<ContractRevisionResponseDto>(
      SubmitProposalToPeerRequestDto(
        contractId: contractId,
        revision: revision,
      ),
      'contract_revision',
    );
    return res.value;
  }

  Future<StoredContractRevisionDto> syncAndConfirmContractWithPeer({
    required String contractId,
    required int revision,
  }) async {
    final res = await _execute<ContractRevisionResponseDto>(
      SyncAndConfirmContractWithPeerRequestDto(
        contractId: contractId,
        revision: revision,
      ),
      'contract_revision',
    );
    return res.value;
  }

  Future<RoutingDecisionDto> previewRouting({
    required ContentDigestDto contentDigest,
    required ExtractedMetadataDto metadata,
    required TargetNamingPolicyDto namingPolicy,
    String? peerId,
    String? peerName,
    required RoutingRuleDto rule,
    required String sourceRelativePath,
    String? syncId,
    String? syncName,
  }) async {
    final res = await _execute<RoutingPreviewResponseDto>(
      PreviewRoutingRequestDto(
        contentDigest: contentDigest,
        metadata: metadata,
        namingPolicy: namingPolicy,
        peerId: peerId,
        peerName: peerName,
        rule: rule,
        sourceRelativePath: sourceRelativePath,
        syncId: syncId,
        syncName: syncName,
      ),
      'routing_preview',
    );
    return res.value;
  }

  Future<List<FileTypeMappingRecordDto>> listFileTypeMappings() async {
    final res = await _execute<FileTypeMappingsResponseDto>(
      const ListFileTypeMappingsRequestDto(),
      'file_type_mappings',
    );
    return res.items;
  }

  Future<FileTypeMappingRecordDto> upsertFileTypeMapping({
    required String categoryName,
    required List<String> extensions,
    required List<String> mimeTypes,
    String? originalCategoryName,
    bool reassignConflicts = false,
    int? sortOrder,
  }) async {
    final res = await _execute<FileTypeMappingResponseDto>(
      UpsertFileTypeMappingRequestDto(
        categoryName: categoryName,
        extensions: extensions,
        mimeTypes: mimeTypes,
        originalCategoryName: originalCategoryName,
        reassignConflicts: reassignConflicts,
        sortOrder: sortOrder,
      ),
      'file_type_mapping',
    );
    return res.value;
  }

  Future<FileTypeMappingDeletedResponseDto> deleteFileTypeMapping({
    required String categoryName,
  }) async {
    final res = await _execute<FileTypeMappingDeletedResponseDto>(
      DeleteFileTypeMappingRequestDto(categoryName: categoryName),
      'file_type_mapping_deleted',
    );
    return res;
  }

  Future<List<FileTypeMappingRecordDto>>
  restoreDefaultFileTypeMappings() async {
    final res = await _execute<FileTypeMappingsResponseDto>(
      const RestoreDefaultFileTypeMappingsRequestDto(),
      'file_type_mappings',
    );
    return res.items;
  }

  Future<List<OrganizationPresetRecordDto>> listOrganizationPresets() async {
    final res = await _execute<OrganizationPresetsResponseDto>(
      const ListOrganizationPresetsRequestDto(),
      'organization_presets',
    );
    return res.items;
  }

  Future<OrganizationPresetRecordDto> upsertOrganizationPreset({
    String? defaultDestinationRoot,
    String iconKey = '',
    int? maxAcceptedFileBytes,
    required String name,
    String? presetId,
    required RoutingRuleDto routingRule,
    int? sortOrder,
    String subtitle = '',
  }) async {
    final res = await _execute<OrganizationPresetResponseDto>(
      UpsertOrganizationPresetRequestDto(
        defaultDestinationRoot: defaultDestinationRoot,
        iconKey: iconKey,
        maxAcceptedFileBytes: maxAcceptedFileBytes,
        name: name,
        presetId: presetId,
        routingRule: routingRule,
        sortOrder: sortOrder,
        subtitle: subtitle,
      ),
      'organization_preset',
    );
    return res.value;
  }

  Future<OrganizationPresetDeletedResponseDto> deleteOrganizationPreset({
    required String presetId,
  }) async {
    final res = await _execute<OrganizationPresetDeletedResponseDto>(
      DeleteOrganizationPresetRequestDto(presetId: presetId),
      'organization_preset_deleted',
    );
    return res;
  }

  Future<List<OrganizationPresetRecordDto>>
  restoreDefaultOrganizationPresets() async {
    final res = await _execute<OrganizationPresetsResponseDto>(
      const RestoreDefaultOrganizationPresetsRequestDto(),
      'organization_presets',
    );
    return res.items;
  }

  Future<ContractLocalPolicyResponseDto> getContractLocalPolicy({
    required String contractId,
  }) async {
    final res = await _execute<ContractLocalPolicyResponseDto>(
      GetContractLocalPolicyRequestDto(contractId: contractId),
      'contract_local_policy',
    );
    return res;
  }

  Future<ContractLocalPolicyResponseDto> updateContractLocalPolicy({
    CollisionPolicyDto? collisionPolicy,
    required String contractId,
    String? destinationRoot,
    String? presetId,
    RoutingRuleDto? routingRule,
    bool? shareLayoutPreviewWithSender,
  }) async {
    final res = await _execute<ContractLocalPolicyResponseDto>(
      UpdateContractLocalPolicyRequestDto(
        collisionPolicy: collisionPolicy,
        contractId: contractId,
        destinationRoot: destinationRoot,
        presetId: presetId,
        routingRule: routingRule,
        shareLayoutPreviewWithSender: shareLayoutPreviewWithSender,
      ),
      'contract_local_policy',
    );
    return res;
  }

  Future<StoredContractRevisionDto> proposeContract({
    required Map<String, String> localSourceBindings,
    required ContractDocumentDto proposal,
  }) async {
    final res = await _execute<ContractRevisionResponseDto>(
      ProposeContractRequestDto(
        localSourceBindings: localSourceBindings,
        proposal: proposal,
      ),
      'contract_revision',
    );
    return res.value;
  }

  Future<StoredContractRevisionDto> targetApproveContract({
    CollisionPolicyDto? collisionPolicy,
    Map<String, RoutingRuleDto> localRoutingRules = const {},
    required Map<String, String> localTargetEndpoints,
    String? presetId,
    required ContractDocumentDto proposal,
    bool shareLayoutPreviewWithSender = false,
    required Map<String, TargetMappingTermsDto> targetTerms,
  }) async {
    final res = await _execute<ContractRevisionResponseDto>(
      TargetApproveContractRequestDto(
        collisionPolicy: collisionPolicy,
        localRoutingRules: localRoutingRules,
        localTargetEndpoints: localTargetEndpoints,
        presetId: presetId,
        proposal: proposal,
        shareLayoutPreviewWithSender: shareLayoutPreviewWithSender,
        targetTerms: targetTerms,
      ),
      'contract_revision',
    );
    return res.value;
  }

  Future<StoredContractRevisionDto> targetRejectContract({
    required ContractDocumentDto proposal,
    required String reason,
  }) async {
    final res = await _execute<ContractRevisionResponseDto>(
      TargetRejectContractRequestDto(proposal: proposal, reason: reason),
      'contract_revision',
    );
    return res.value;
  }

  Future<StoredContractRevisionDto> sourceConfirmContract({
    required ContractDocumentDto completedDoc,
    required ContentDigestDto expectedTargetDigest,
  }) async {
    final res = await _execute<ContractRevisionResponseDto>(
      SourceConfirmContractRequestDto(
        completedDoc: completedDoc,
        expectedTargetDigest: expectedTargetDigest,
      ),
      'contract_revision',
    );
    return res.value;
  }

  Future<StoredContractRevisionDto> targetActivateConfirmedContract({
    required ContentDigestDto confirmedDigest,
    required String contractId,
    required int revision,
  }) async {
    final res = await _execute<ContractRevisionResponseDto>(
      TargetActivateConfirmedContractRequestDto(
        confirmedDigest: confirmedDigest,
        contractId: contractId,
        revision: revision,
      ),
      'contract_revision',
    );
    return res.value;
  }

  Future<StoredContractRevisionDto> pauseContract({
    required String contractId,
    required int revision,
  }) async {
    final res = await _execute<ContractRevisionResponseDto>(
      PauseContractRequestDto(contractId: contractId, revision: revision),
      'contract_revision',
    );
    return res.value;
  }

  Future<StoredContractRevisionDto> resumeContract({
    required String contractId,
    required int revision,
  }) async {
    final res = await _execute<ContractRevisionResponseDto>(
      ResumeContractRequestDto(contractId: contractId, revision: revision),
      'contract_revision',
    );
    return res.value;
  }

  Future<StoredContractRevisionDto> revokeContract({
    required String contractId,
    required int revision,
  }) async {
    final res = await _execute<ContractRevisionResponseDto>(
      RevokeContractRequestDto(contractId: contractId, revision: revision),
      'contract_revision',
    );
    return res.value;
  }

  Future<ContractDeletedResponseDto> deleteContract({
    required String contractId,
    required int revision,
  }) async {
    final res = await _execute<ContractDeletedResponseDto>(
      DeleteContractRequestDto(contractId: contractId, revision: revision),
      'contract_deleted',
    );
    return res;
  }

  Future<ContractsReconciledResponseDto> reconcilePeerContracts({
    String? peerDeviceId,
  }) async {
    final res = await _execute<ContractsReconciledResponseDto>(
      ReconcilePeerContractsRequestDto(peerDeviceId: peerDeviceId),
      'contracts_reconciled',
    );
    return res;
  }

  Future<DiscoveryRunSummaryDto> discoverLanPeers({
    int? discoveryPort,
    int? timeoutMs,
  }) async {
    final res = await _execute<LanPeersDiscoveredResponseDto>(
      DiscoverLanPeersRequestDto(
        discoveryPort: discoveryPort,
        timeoutMs: timeoutMs,
      ),
      'lan_peers_discovered',
    );
    return res.value;
  }

  Future<LanDiscoveryResponderStateResponseDto> setLanDiscoveryResponder({
    int? discoveryPort,
    required bool enabled,
  }) async {
    final res = await _execute<LanDiscoveryResponderStateResponseDto>(
      SetLanDiscoveryResponderRequestDto(
        discoveryPort: discoveryPort,
        enabled: enabled,
      ),
      'lan_discovery_responder_state',
    );
    return res;
  }

  Future<List<PeerDiscoveryBeaconDto>> listDiscoveredPeers() async {
    final res = await _execute<DiscoveredPeersResponseDto>(
      const ListDiscoveredPeersRequestDto(),
      'discovered_peers',
    );
    return res.items;
  }

  Future<List<ActiveTransferSnapshotDto>> getActiveTransfers() async {
    final res = await _execute<ActiveTransfersResponseDto>(
      const GetActiveTransfersRequestDto(),
      'active_transfers',
    );
    return res.items;
  }

  Future<ActiveTransfersCancelledResponseDto> cancelActiveTransfers() async {
    final res = await _execute<ActiveTransfersCancelledResponseDto>(
      const CancelActiveTransfersRequestDto(),
      'active_transfers_cancelled',
    );
    return res;
  }

  Future<ScanSummaryDto> runScanAndCapture({
    required String collectionId,
    required ScanAndCaptureOptionsDto options,
  }) async {
    final res = await _execute<ScanCompletedResponseDto>(
      RunScanAndCaptureRequestDto(collectionId: collectionId, options: options),
      'scan_completed',
    );
    return res.value;
  }

  Future<TransferRunSummaryDto> runLocalIngestion({
    required String contractId,
    required int revision,
  }) async {
    final res = await _execute<TransferCompletedResponseDto>(
      RunLocalIngestionRequestDto(contractId: contractId, revision: revision),
      'transfer_completed',
    );
    return res.value;
  }

  Future<TransferRunSummaryDto> runRemoteIngestion({
    required String contractId,
    required int revision,
    required String targetAddr,
  }) async {
    final res = await _execute<TransferCompletedResponseDto>(
      RunRemoteIngestionRequestDto(
        contractId: contractId,
        revision: revision,
        targetAddr: targetAddr,
      ),
      'transfer_completed',
    );
    return res.value;
  }

  Future<ContractProgressSummaryDto> getContractProgress({
    required String contractId,
    required int revision,
  }) async {
    final res = await _execute<ContractProgressResponseDto>(
      GetContractProgressRequestDto(contractId: contractId, revision: revision),
      'contract_progress',
    );
    return res.value;
  }

  Future<List<DeliveryRecordDto>> listDeliveries({
    required String contractId,
    required int revision,
  }) async {
    final res = await _execute<DeliveriesResponseDto>(
      ListDeliveriesRequestDto(contractId: contractId, revision: revision),
      'deliveries',
    );
    return res.items;
  }

  Future<List<ArchiveEntryRecordDto>> listArchiveCatalog() async {
    final res = await _execute<ArchiveCatalogResponseDto>(
      const ListArchiveCatalogRequestDto(),
      'archive_catalog',
    );
    return res.items;
  }

  Future<List<ReceivedDestinationSummaryDto>>
  queryReceivedDestinationSummaries() async {
    final res = await _execute<ReceivedDestinationSummariesResponseDto>(
      const QueryReceivedDestinationSummariesRequestDto(),
      'received_destination_summaries',
    );
    return res.items;
  }

  Future<ArchiveEntryRecordDto> exportArchiveEntry({
    required String archiveEntryId,
    required String destinationPath,
  }) async {
    final res = await _execute<ArchiveEntryExportedResponseDto>(
      ExportArchiveEntryRequestDto(
        archiveEntryId: archiveEntryId,
        destinationPath: destinationPath,
      ),
      'archive_entry_exported',
    );
    return res.value;
  }

  Future<SpoolEvictedResponseDto> evictSpoolObject({
    required String spoolObjectId,
  }) async {
    final res = await _execute<SpoolEvictedResponseDto>(
      EvictSpoolObjectRequestDto(spoolObjectId: spoolObjectId),
      'spool_evicted',
    );
    return res;
  }

  Future<List<AuditEventRecordDto>> queryAuditEvents({
    required int afterSeqNo,
  }) async {
    final res = await _execute<AuditEventsResponseDto>(
      QueryAuditEventsRequestDto(afterSeqNo: afterSeqNo),
      'audit_events',
    );
    return res.items;
  }

  Future<List<RuntimeLogEntryDto>> getRecentLogs({
    required int afterSeqNo,
    int? limit,
  }) async {
    final res = await _execute<RecentLogsResponseDto>(
      GetRecentLogsRequestDto(afterSeqNo: afterSeqNo, limit: limit),
      'recent_logs',
    );
    return res.items;
  }

  Future<DisplayNameUpdatedResponseDto> updateDisplayName({
    required String displayName,
  }) async {
    final res = await _execute<DisplayNameUpdatedResponseDto>(
      UpdateDisplayNameRequestDto(displayName: displayName),
      'display_name_updated',
    );
    return res;
  }

  Future<TrustedPeerRecordDto> updatePeerEndpoint({
    String? endpointAddr,
    required String peerDeviceId,
  }) async {
    final res = await _execute<PeerEndpointUpdatedResponseDto>(
      UpdatePeerEndpointRequestDto(
        endpointAddr: endpointAddr,
        peerDeviceId: peerDeviceId,
      ),
      'peer_endpoint_updated',
    );
    return res.value;
  }

  Future<PeerAliasUpdatedResponseDto> setPeerAlias({
    String? alias,
    required String peerDeviceId,
  }) async {
    final res = await _execute<PeerAliasUpdatedResponseDto>(
      SetPeerAliasRequestDto(alias: alias, peerDeviceId: peerDeviceId),
      'peer_alias_updated',
    );
    return res;
  }

  Future<ContractAliasUpdatedResponseDto> setContractAlias({
    String? alias,
    required String contractId,
  }) async {
    final res = await _execute<ContractAliasUpdatedResponseDto>(
      SetContractAliasRequestDto(alias: alias, contractId: contractId),
      'contract_alias_updated',
    );
    return res;
  }

  Future<MigrationStatusResponseDto> acknowledgeMissingEntries({
    List<String>? archiveEntryIds,
    required String contractId,
  }) async {
    final res = await _execute<MigrationStatusResponseDto>(
      AcknowledgeMissingEntriesRequestDto(
        archiveEntryIds: archiveEntryIds,
        contractId: contractId,
      ),
      'migration_status',
    );
    return res;
  }

  Future<PeerContractRevisionResponseDto> fetchPeerContractRevision({
    required String contractId,
    required int revision,
  }) async {
    final res = await _execute<PeerContractRevisionResponseDto>(
      FetchPeerContractRevisionRequestDto(
        contractId: contractId,
        revision: revision,
      ),
      'peer_contract_revision',
    );
    return res;
  }

  Future<ContractBindingsResponseDto> getContractBindings({
    required String contractId,
  }) async {
    final res = await _execute<ContractBindingsResponseDto>(
      GetContractBindingsRequestDto(contractId: contractId),
      'contract_bindings',
    );
    return res;
  }

  Future<ContractTargetRootUpdatedResponseDto> updateContractTargetRoot({
    required String archiveRoot,
    required String contractId,
  }) async {
    final res = await _execute<ContractTargetRootUpdatedResponseDto>(
      UpdateContractTargetRootRequestDto(
        archiveRoot: archiveRoot,
        contractId: contractId,
      ),
      'contract_target_root_updated',
    );
    return res;
  }

  Future<MigrationStatusResponseDto> validateContractDestination({
    bool autoMigrate = true,
    required String contractId,
    bool deepVerify = false,
  }) async {
    final res = await _execute<MigrationStatusResponseDto>(
      ValidateContractDestinationRequestDto(
        autoMigrate: autoMigrate,
        contractId: contractId,
        deepVerify: deepVerify,
      ),
      'migration_status',
    );
    return res;
  }

  Future<MigrationStatusResponseDto> cancelContractMigration({
    required String contractId,
  }) async {
    final res = await _execute<MigrationStatusResponseDto>(
      CancelContractMigrationRequestDto(contractId: contractId),
      'migration_status',
    );
    return res;
  }

  Future<MigrationStatusResponseDto> getContractMigrationStatus({
    required String contractId,
    bool includeItems = false,
  }) async {
    final res = await _execute<MigrationStatusResponseDto>(
      GetContractMigrationStatusRequestDto(
        contractId: contractId,
        includeItems: includeItems,
      ),
      'migration_status',
    );
    return res;
  }

  Future<List<ContractMigrationStatusSummaryDto>>
  listMigrationStatuses() async {
    final res = await _execute<MigrationStatusesResponseDto>(
      const ListMigrationStatusesRequestDto(),
      'migration_statuses',
    );
    return res.items;
  }

  Future<ContractRefreshStatusSummaryDto> requestContractRefresh({
    List<String>? archiveEntryIds,
    required String contractId,
  }) async {
    final res = await _execute<RefreshStatusResponseDto>(
      RequestContractRefreshRequestDto(
        archiveEntryIds: archiveEntryIds,
        contractId: contractId,
      ),
      'refresh_status',
    );
    return res.value;
  }

  Future<ContractRefreshStatusSummaryDto> getContractRefreshStatus({
    required String contractId,
  }) async {
    final res = await _execute<RefreshStatusResponseDto>(
      GetContractRefreshStatusRequestDto(contractId: contractId),
      'refresh_status',
    );
    return res.value;
  }

  Future<DefaultDestinationRootResponseDto> getDefaultDestinationRoot() async {
    final res = await _execute<DefaultDestinationRootResponseDto>(
      const GetDefaultDestinationRootRequestDto(),
      'default_destination_root',
    );
    return res;
  }

  Future<DefaultDestinationRootResponseDto> setDefaultDestinationRoot({
    required String destinationRoot,
  }) async {
    final res = await _execute<DefaultDestinationRootResponseDto>(
      SetDefaultDestinationRootRequestDto(destinationRoot: destinationRoot),
      'default_destination_root',
    );
    return res;
  }

  Future<SafSubfolderResolvedResponseDto> resolveSafSubfolder({
    required String rootUri,
    required String subfolderName,
  }) async {
    final res = await _execute<SafSubfolderResolvedResponseDto>(
      ResolveSafSubfolderRequestDto(
        rootUri: rootUri,
        subfolderName: subfolderName,
      ),
      'saf_subfolder_resolved',
    );
    return res;
  }

  Future<EphemeralPeerEndpointUpdatedResponseDto> setEphemeralPeerEndpoint({
    required String endpointAddr,
    required String peerDeviceId,
  }) async {
    final res = await _execute<EphemeralPeerEndpointUpdatedResponseDto>(
      SetEphemeralPeerEndpointRequestDto(
        endpointAddr: endpointAddr,
        peerDeviceId: peerDeviceId,
      ),
      'ephemeral_peer_endpoint_updated',
    );
    return res;
  }

  Future<EphemeralPeerEndpointsClearedResponseDto> clearEphemeralPeerEndpoints({
    String? peerDeviceId,
  }) async {
    final res = await _execute<EphemeralPeerEndpointsClearedResponseDto>(
      ClearEphemeralPeerEndpointsRequestDto(peerDeviceId: peerDeviceId),
      'ephemeral_peer_endpoints_cleared',
    );
    return res;
  }

  Future<List<EphemeralPeerEndpointEntryDto>>
  listEphemeralPeerEndpoints() async {
    final res = await _execute<EphemeralPeerEndpointsResponseDto>(
      const ListEphemeralPeerEndpointsRequestDto(),
      'ephemeral_peer_endpoints',
    );
    return res.items;
  }

  Future<DirectLinkCredentialsResponseDto>
  getOrCreateDirectLinkCredentials() async {
    final res = await _execute<DirectLinkCredentialsResponseDto>(
      const GetOrCreateDirectLinkCredentialsRequestDto(),
      'direct_link_credentials',
    );
    return res;
  }

  Future<DirectLinkCredentialsResponseDto> rotateDirectLinkCredentials() async {
    final res = await _execute<DirectLinkCredentialsResponseDto>(
      const RotateDirectLinkCredentialsRequestDto(),
      'direct_link_credentials',
    );
    return res;
  }

  Future<PeerDirectCredentialsSavedResponseDto> savePeerDirectCredentials({
    required String passphrase,
    required String peerDeviceId,
    required String ssid,
  }) async {
    final res = await _execute<PeerDirectCredentialsSavedResponseDto>(
      SavePeerDirectCredentialsRequestDto(
        passphrase: passphrase,
        peerDeviceId: peerDeviceId,
        ssid: ssid,
      ),
      'peer_direct_credentials_saved',
    );
    return res;
  }

  Future<PeerDirectCredentialsResponseDto> getPeerDirectCredentials({
    required String peerDeviceId,
  }) async {
    final res = await _execute<PeerDirectCredentialsResponseDto>(
      GetPeerDirectCredentialsRequestDto(peerDeviceId: peerDeviceId),
      'peer_direct_credentials',
    );
    return res;
  }

  Future<List<String>> listPeerDirectCredentialIds() async {
    final res = await _execute<PeerDirectCredentialIdsResponseDto>(
      const ListPeerDirectCredentialIdsRequestDto(),
      'peer_direct_credential_ids',
    );
    return res.items;
  }

  Future<DirectPresenceAnnouncedResponseDto> announceDirectPresence({
    int? discoveryPort,
    required String targetHostIp,
  }) async {
    final res = await _execute<DirectPresenceAnnouncedResponseDto>(
      AnnounceDirectPresenceRequestDto(
        discoveryPort: discoveryPort,
        targetHostIp: targetHostIp,
      ),
      'direct_presence_announced',
    );
    return res;
  }

  Future<SyncFeedPageResponseDto> querySyncFeed({
    int? beforeSeq,
    String? contractId,
    SyncFeedFilterDto? filter,
    int? limit,
    String? peerDeviceId,
  }) async {
    final res = await _execute<SyncFeedPageResponseDto>(
      QuerySyncFeedRequestDto(
        beforeSeq: beforeSeq,
        contractId: contractId,
        filter: filter,
        limit: limit,
        peerDeviceId: peerDeviceId,
      ),
      'sync_feed_page',
    );
    return res;
  }

  Future<SyncFeedEventRecordDto> dismissFeedEvent({
    required String eventId,
  }) async {
    final res = await _execute<SyncFeedEventUpdatedResponseDto>(
      DismissFeedEventRequestDto(eventId: eventId),
      'sync_feed_event_updated',
    );
    return res.value;
  }

  Future<DatabaseBackupExportedResponseDto> exportDatabaseBackup({
    bool includeHistory = false,
    String? outputPath,
    String? passphrase,
  }) async {
    final res = await _execute<DatabaseBackupExportedResponseDto>(
      ExportDatabaseBackupRequestDto(
        includeHistory: includeHistory,
        outputPath: outputPath,
        passphrase: passphrase,
      ),
      'database_backup_exported',
    );
    return res;
  }

  Future<DatabaseBackupImportedResponseDto> importDatabaseBackup({
    String? backupJson,
    String? inputPath,
    String? passphrase,
  }) async {
    final res = await _execute<DatabaseBackupImportedResponseDto>(
      ImportDatabaseBackupRequestDto(
        backupJson: backupJson,
        inputPath: inputPath,
        passphrase: passphrase,
      ),
      'database_backup_imported',
    );
    return res;
  }

  Future<EventSubscriptionStartedResponseDto> subscribeEvents({
    int? afterSeq,
  }) async {
    final res = await _execute<EventSubscriptionStartedResponseDto>(
      SubscribeEventsRequestDto(afterSeq: afterSeq),
      'event_subscription_started',
    );
    return res;
  }

  Future<SchedulerStatusResponseDto> getSchedulerStatus() async {
    final res = await _execute<SchedulerStatusResponseDto>(
      const GetSchedulerStatusRequestDto(),
      'scheduler_status',
    );
    return res;
  }

  Future<SchedulerStatusResponseDto> updateSchedulerConfig({
    required SchedulerConfigDto config,
  }) async {
    final res = await _execute<SchedulerStatusResponseDto>(
      UpdateSchedulerConfigRequestDto(config: config),
      'scheduler_status',
    );
    return res;
  }

  Future<SyncTriggeredResponseDto> triggerSyncNow({
    bool awaitCompletion = false,
    required String contractId,
    required int revision,
  }) async {
    final res = await _execute<SyncTriggeredResponseDto>(
      TriggerSyncNowRequestDto(
        awaitCompletion: awaitCompletion,
        contractId: contractId,
        revision: revision,
      ),
      'sync_triggered',
    );
    return res;
  }

  Future<SyncAllTriggeredResponseDto> triggerSyncAll() async {
    final res = await _execute<SyncAllTriggeredResponseDto>(
      const TriggerSyncAllRequestDto(),
      'sync_all_triggered',
    );
    return res;
  }

  Future<void> notifyNetworkState({
    required bool online,
    required NetworkTransportKindDto transport,
  }) async {
    await _execute<SchedulerAcknowledgedResponseDto>(
      NotifyNetworkStateRequestDto(online: online, transport: transport),
      'scheduler_acknowledged',
    );
  }

  Future<void> setAppForeground({required bool foreground}) async {
    await _execute<SchedulerAcknowledgedResponseDto>(
      SetAppForegroundRequestDto(foreground: foreground),
      'scheduler_acknowledged',
    );
  }

  Future<void> notifySourceHint({String? collectionId, String? treeUri}) async {
    await _execute<SchedulerAcknowledgedResponseDto>(
      NotifySourceHintRequestDto(collectionId: collectionId, treeUri: treeUri),
      'scheduler_acknowledged',
    );
  }

  Future<void> shutdownDaemon() async {
    await _execute<DaemonShuttingDownResponseDto>(
      const ShutdownDaemonRequestDto(),
      'daemon_shutting_down',
    );
  }
}
