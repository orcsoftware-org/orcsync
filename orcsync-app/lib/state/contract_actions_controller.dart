import 'dart:async';

import '../backend/generated/orcsync_api_client.g.dart';
import '../backend/orcsync_backend.dart';
import '../models/orcsync_models.dart';
import '../services/app_log_store.dart';
import '../services/contract_suggestion_cache.dart';
import '../services/platform_io_service.dart';
import '../utils/folder_display_utils.dart';

class SyncRunResult {
  final int scannedFiles;
  final int newlyCaptured;
  final int deliveriesCommitted;
  final int bytesSent;

  const SyncRunResult({
    required this.scannedFiles,
    required this.newlyCaptured,
    required this.deliveriesCommitted,
    required this.bytesSent,
  });
}

class RoutingPreviewResult {
  final String outcome;
  final String? routedPath;
  final String explanation;
  final bool usedFallback;

  const RoutingPreviewResult({
    required this.outcome,
    this.routedPath,
    required this.explanation,
    this.usedFallback = false,
  });
}

enum FolderOverlapSeverity { none, crossPeerRelay, samePeerConflict }

class FolderOverlapCheckResult {
  final FolderOverlapSeverity severity;
  final String? conflictingSyncLabel;
  final String? otherPeerName;

  const FolderOverlapCheckResult.none()
      : severity = FolderOverlapSeverity.none,
        conflictingSyncLabel = null,
        otherPeerName = null;

  const FolderOverlapCheckResult.samePeerConflict({
    required this.conflictingSyncLabel,
    required this.otherPeerName,
  }) : severity = FolderOverlapSeverity.samePeerConflict;

  const FolderOverlapCheckResult.crossPeerRelay({
    required this.conflictingSyncLabel,
    required this.otherPeerName,
  }) : severity = FolderOverlapSeverity.crossPeerRelay;

  bool get isBlockingConflict =>
      severity == FolderOverlapSeverity.samePeerConflict;
  bool get isCrossPeerRelay => severity == FolderOverlapSeverity.crossPeerRelay;
}

/// Manages contract proposal/approval/lifecycle actions, local destination & routing
/// policies, migrations, sender refreshes, folder overlap checks, and manual sync triggers.
class ContractActionsController {
  final OrcsyncBackend backend;
  final OrcsyncApiClient api;
  final PlatformIoService platformIo;
  final AppLogStore logStore;
  final ContractSuggestionCache suggestionCache;
  final bool Function() isDisposed;
  final String Function() getMyDeviceId;
  final NodeDiagnostics? Function() getDiagnostics;
  final List<SourceCollectionOverviewDto> Function() getCollections;
  final List<ContractModel> Function() getContracts;
  final void Function(List<ContractModel>) setContracts;
  final Map<String, ActiveTransferSnapshotDto> activeTransfersByContractKey;
  final Map<String, ContractMigrationStatusModel> migrationStatusByContractId;
  final Map<String, ContractRefreshStatusSummaryDto> refreshStatusByContractId;
  final String Function(String deviceId) peerNameFor;
  final String Function(String? collectionId) collectionNameFor;
  final bool Function(String peerDeviceId) isPeerReachableForAutoSync;
  final List<ContractModel> Function() getActiveOutgoingContracts;
  final Future<void> Function({bool silent}) refreshAll;
  final Future<void> Function({bool silent}) refreshLocalState;
  final Future<void> Function({bool force}) syncPeerControlPlane;
  final Future<void> Function() pullLogsAndAudit;
  final Future<void> Function() updateAndroidBackgroundService;
  final void Function() notifyChanged;

  final Set<String> syncingContractKeys = {};
  final Map<String, String> syncStatusByContractKey = {};
  final Map<String, String> optimisticContractStates = {};
  final Map<String, Future<void>> _pendingContractToggleOps = {};
  final Map<String, String> knownContractBindings = {};
  bool isSyncingAll = false;

  ContractActionsController({
    required this.backend,
    required this.api,
    required this.platformIo,
    required this.logStore,
    required this.suggestionCache,
    required this.isDisposed,
    required this.getMyDeviceId,
    required this.getDiagnostics,
    required this.getCollections,
    required this.getContracts,
    required this.setContracts,
    required this.activeTransfersByContractKey,
    required this.migrationStatusByContractId,
    required this.refreshStatusByContractId,
    required this.peerNameFor,
    required this.collectionNameFor,
    required this.isPeerReachableForAutoSync,
    required this.getActiveOutgoingContracts,
    required this.refreshAll,
    required this.refreshLocalState,
    required this.syncPeerControlPlane,
    required this.pullLogsAndAudit,
    required this.updateAndroidBackgroundService,
    required this.notifyChanged,
  });

  static RoutingRuleDto buildRoutingRuleDto({
    required String template,
    required String calendarTimezone,
    required String fallbackTemplate,
    Map<String, String> categoryOverrides = const {},
  }) {
    return RoutingRuleDto(
      templateVersion: 2,
      template: template.trim(),
      primaryTimestampField: 'exif.capture_time',
      fallbackTimestampFields: const [
        'media.creation_time',
        'fs.mtime',
        'fs.created',
      ],
      naiveTimestampPolicy: const NaiveTimestampPolicyAssumeUtcDto(),
      calendarTimezone:
          calendarTimezone.trim().isEmpty ? 'UTC' : calendarTimezone.trim(),
      missingMetadataPolicy: MissingMetadataPolicyRouteToFallbackDirDto(
        value: fallbackTemplate.trim().isEmpty
            ? '{category}/UNSORTED/{filename}'
            : fallbackTemplate.trim(),
      ),
      categoryOverrides: categoryOverrides,
    );
  }

  static TargetNamingPolicyDto defaultNamingPolicyDto() =>
      const TargetNamingPolicyDto(
        caseSensitivity: CaseSensitivityDto.caseInsensitivePreserving,
        unicodeNormalization: UnicodeNormalizationPolicyDto.nfc,
        maxComponentBytes: 200,
        maxRelativePathBytes: 1024,
        rejectWindowsReservedNames: true,
        rejectTrailingDotsAndSpaces: true,
      );

  /// Evaluates client-side folder overlap with existing non-terminal contracts
  /// for immediate inline UX feedback (core remains authoritative per ADR-0006 D4).
  FolderOverlapCheckResult checkFolderOverlap({
    required String folderPath,
    required String peerDeviceId,
    required bool isSending,
    String? excludeContractId,
  }) {
    final candidateKey = normalizeLocationKey(folderPath);
    if (candidateKey.isEmpty) return const FolderOverlapCheckResult.none();

    final myDeviceId = getMyDeviceId();
    final collections = getCollections();
    final diagnostics = getDiagnostics();
    FolderOverlapCheckResult? relayMatch;

    for (final c in getContracts()) {
      if (excludeContractId != null && c.contractId == excludeContractId) {
        continue;
      }
      if (c.state == 'revoked' || c.state == 'rejected' || c.state == 'expired') {
        continue;
      }

      final bool otherIsReceiving = c.isTargetFor(myDeviceId);
      final bool otherIsSending = c.isSourceFor(myDeviceId);

      // Same-peer cycle exists only between opposite directions (sending <-> receiving).
      if (isSending && !otherIsReceiving) continue;
      if (!isSending && !otherIsSending) continue;

      String? otherRoot;
      if (otherIsReceiving) {
        otherRoot = c.localTargetArchiveRoot ??
            c.localPolicy?.destinationRoot ??
            diagnostics?.effectiveDefaultDestinationRoot;
      } else {
        final colId = c.localSourceCollectionId;
        if (colId != null) {
          for (final col in collections) {
            if (col.collectionId == colId) {
              otherRoot = col.localPath;
              break;
            }
          }
        }
      }

      if (otherRoot == null || otherRoot.trim().isEmpty) continue;
      final otherKey = normalizeLocationKey(otherRoot);
      if (!_locationKeysOverlap(candidateKey, otherKey)) continue;

      final otherPeerId = otherIsReceiving ? c.sourceDeviceId : c.targetDeviceId;
      if (otherPeerId == peerDeviceId) {
        return FolderOverlapCheckResult.samePeerConflict(
          conflictingSyncLabel: c.mappingLabel,
          otherPeerName: peerNameFor(otherPeerId),
        );
      } else if (isSending && otherIsReceiving) {
        relayMatch ??= FolderOverlapCheckResult.crossPeerRelay(
          conflictingSyncLabel: c.mappingLabel,
          otherPeerName: peerNameFor(otherPeerId),
        );
      }
    }

    return relayMatch ?? const FolderOverlapCheckResult.none();
  }

  static bool _locationKeysOverlap(String keyA, String keyB) {
    if (keyA.isEmpty || keyB.isEmpty) return false;
    if (keyA == keyB) return true;
    if (keyA.startsWith('saf://') || keyB.startsWith('saf://')) {
      if (!keyA.startsWith('saf://') || !keyB.startsWith('saf://')) {
        return false;
      }
      return keyA.startsWith('$keyB/') ||
          keyB.startsWith('$keyA/') ||
          (keyA.endsWith(':') && keyB.startsWith(keyA)) ||
          (keyB.endsWith(':') && keyA.startsWith(keyB));
    }
    return keyA.startsWith('$keyB/') || keyB.startsWith('$keyA/');
  }

  Future<String?> setContractAlias(String contractId, String? alias) async {
    final trimmed = alias?.trim();
    final resp = await api.setContractAlias(
      contractId: contractId,
      alias: (trimmed != null && trimmed.isNotEmpty) ? trimmed : null,
    );
    final updatedAlias = resp.localAlias?.trim();
    setContracts(
      getContracts()
          .map(
            (c) => c.contractId == contractId
                ? c.copyWithAlias(updatedAlias)
                : c,
          )
          .toList(growable: false),
    );
    logStore.addAppLog(
      LogLevel.info,
      'contract',
      (updatedAlias != null && updatedAlias.isNotEmpty)
          ? 'Renamed sync $contractId to "$updatedAlias"'
          : 'Cleared custom alias for sync $contractId',
    );
    notifyChanged();
    await refreshLocalState(silent: true);
    return (updatedAlias != null && updatedAlias.isNotEmpty)
        ? updatedAlias
        : null;
  }

  Future<ProposeSyncResult> proposeSync({
    required String targetDeviceId,
    required String collectionId,
    required String syncTitle,
    required List<String> includeExtensions,
    required String selectionStartMode,
    required String renamePolicy,
    int? maxFileBytes,
    Duration inviteExpiry = const Duration(days: 7),
  }) async {
    final ts = DateTime.now().millisecondsSinceEpoch;
    final contractId = 'ctr_$ts';
    final mappingId = 'map_$ts';
    final normalizedExts =
        ContractSuggestionCache.normalizeExtensions(includeExtensions);
    final expiresAt = DateTime.now().toUtc().add(inviteExpiry).toIso8601String();

    final proposalDoc = ContractDocumentDto(
      schemaVersion: 2,
      protocolVersion: 1,
      contractId: contractId,
      revision: 1,
      sourceDeviceId: getMyDeviceId(),
      targetDeviceId: targetDeviceId,
      expiresAt: expiresAt,
      sourceMappings: [
        SourceMappingOfferDto(
          mappingId: mappingId,
          label: syncTitle.trim().isEmpty
              ? collectionNameFor(collectionId)
              : syncTitle.trim(),
          selectionStartMode:
              SelectionStartModeDto.fromWire(selectionStartMode),
          renamePolicy: RenameHandlingPolicyDto.fromWire(renamePolicy),
          includeExtensions: normalizedExts,
          maxFileBytes: maxFileBytes,
          offeredMetadataFields: const [
            'exif.capture_time',
            'media.creation_time',
            'fs.mtime',
            'fs.created',
          ],
        ),
      ],
      targetTerms: const {},
    );

    logStore.addAppLog(
      LogLevel.info,
      'contract',
      'Proposing sync "$syncTitle" to ${peerNameFor(targetDeviceId)}',
    );
    await api.proposeContract(
      proposal: proposalDoc,
      localSourceBindings: {mappingId: collectionId},
    );
    knownContractBindings[contractId] = collectionId;

    var deliveredToPeer = false;
    Object? deliveryError;
    try {
      await api.submitProposalToPeer(
        contractId: contractId,
        revision: 1,
      );
      deliveredToPeer = true;
    } catch (e) {
      deliveryError = e;
      logStore.addAppLog(
        LogLevel.warn,
        'contract',
        'Saved sync "$syncTitle" locally, but delivery to ${peerNameFor(targetDeviceId)} failed: $e',
      );
    }

    try {
      await suggestionCache.recordSourceProposal(
        contractId: contractId,
        title: syncTitle,
        includeExtensions: normalizedExts,
        selectionStartMode: selectionStartMode,
        renamePolicy: renamePolicy,
        maxFileBytes: maxFileBytes,
      );
    } catch (_) {}

    await refreshLocalState();
    if (!isDisposed() && deliveredToPeer) {
      unawaited(syncPeerControlPlane(force: true));
    }

    return ProposeSyncResult(
      contractId: contractId,
      deliveredToPeer: deliveredToPeer,
      deliveryError: deliveryError,
    );
  }

  Future<void> resendProposal(ContractModel contract) async {
    logStore.addAppLog(
      LogLevel.info,
      'contract',
      'Resending sync invite "${contract.mappingLabel}" to ${peerNameFor(contract.targetDeviceId)}',
    );
    await api.submitProposalToPeer(
      contractId: contract.contractId,
      revision: contract.revision,
    );
    await refreshAll();
  }

  Future<RoutingPreviewResult> previewRouting({
    required String template,
    required String calendarTimezone,
    required String fallbackTemplate,
    String samplePath = 'DCIM/IMG_1234.jpg',
    String? sampleTimestamp = '2026-11-15T14:30:00+01:00',
    String? sampleMime,
    String? peerName,
    String? peerId,
    String? syncName,
    String? syncId,
    Map<String, String> categoryOverrides = const {},
  }) async {
    final fields = <String, MetadataFieldValueDto>{};
    if (sampleTimestamp != null && sampleTimestamp.isNotEmpty) {
      fields['exif.capture_time'] = MetadataFieldValueDto(
        provenance: MetadataProvenanceDto.exifCaptureTime,
        extractorVersion: 1,
        timestamp: PreservedTimestampWithOffsetDto(value: sampleTimestamp),
      );
    }

    final decision = await api.previewRouting(
      rule: buildRoutingRuleDto(
        template: template,
        calendarTimezone: calendarTimezone,
        fallbackTemplate: fallbackTemplate,
        categoryOverrides: categoryOverrides,
      ),
      namingPolicy: defaultNamingPolicyDto(),
      sourceRelativePath: samplePath,
      contentDigest: ContentDigestDto(
        algorithm: DigestAlgorithmDto.blake3,
        value: 'a' * 64,
      ),
      metadata: ExtractedMetadataDto(
        extractorVersion: 1,
        detectedMime: sampleMime,
        containerFormat: null,
        fields: fields,
        extractionWarnings: const [],
      ),
      peerName: peerName,
      peerId: peerId,
      syncName: syncName,
      syncId: syncId,
    );

    return switch (decision) {
      RoutingDecisionRoutedDto(
        :final routedRelativePath,
        :final explanation,
        :final usedFallback,
      ) =>
        RoutingPreviewResult(
          outcome: decision.outcome,
          routedPath: routedRelativePath,
          explanation: explanation,
          usedFallback: usedFallback,
        ),
      RoutingDecisionDeferredDto(:final reason) => RoutingPreviewResult(
          outcome: decision.outcome,
          routedPath: null,
          explanation: reason,
        ),
      RoutingDecisionRejectedDto(:final reason) => RoutingPreviewResult(
          outcome: decision.outcome,
          routedPath: null,
          explanation: reason,
        ),
    };
  }

  Future<ContractMigrationStatusModel?> updateContractLocalPolicy({
    required ContractModel contract,
    String? destinationRoot,
    String? presetId,
    String? routingTemplate,
    String? calendarTimezone,
    String? fallbackTemplate,
    Map<String, String>? categoryOverrides,
    bool? shareLayoutPreviewWithSender,
    CollisionPolicyDto? collisionPolicy,
  }) async {
    final resp = await api.updateContractLocalPolicy(
      contractId: contract.contractId,
      destinationRoot: destinationRoot,
      presetId: presetId,
      routingRule: routingTemplate != null
          ? buildRoutingRuleDto(
              template: routingTemplate,
              calendarTimezone:
                  calendarTimezone ?? contract.calendarTimezone ?? 'UTC',
              fallbackTemplate: fallbackTemplate ??
                  contract.fallbackTemplate ??
                  '{category}/UNSORTED/{filename}',
              categoryOverrides:
                  categoryOverrides ?? contract.categoryOverrides,
            )
          : null,
      shareLayoutPreviewWithSender: shareLayoutPreviewWithSender,
      collisionPolicy: collisionPolicy,
    );
    ContractMigrationStatusModel? migration;
    if (resp.migration != null) {
      migration = ContractMigrationStatusModel.fromSummaryDto(resp.migration!);
      migrationStatusByContractId[contract.contractId] = migration;
      unawaited(updateAndroidBackgroundService());
    }
    logStore.addAppLog(
      LogLevel.info,
      'contract',
      'Updated private destination/organization rules for "${contract.mappingLabel}"',
    );
    await refreshAll();
    return migration ?? migrationStatusByContractId[contract.contractId];
  }

  Future<void> approveIncomingSync({
    required ContractModel contract,
    String? archiveRoot,
    required String routingTemplate,
    required String calendarTimezone,
    required String fallbackTemplate,
    int? maxAcceptedFileBytes,
    String? presetId,
    bool shareLayoutPreviewWithSender = false,
    Map<String, String> categoryOverrides = const {},
    CollisionPolicyDto? collisionPolicy,
  }) async {
    final proposalDto = ContractDocumentDto.fromJson(contract.parsedDocument);
    final targetTerms = <String, TargetMappingTermsDto>{};
    final localEndpoints = <String, String>{};
    final localRoutingRules = <String, RoutingRuleDto>{};
    final cleanedRoot = archiveRoot?.trim();
    final endpointValue = (cleanedRoot != null && cleanedRoot.isNotEmpty)
        ? cleanedRoot
        : 'default_archive';

    final ruleDto = buildRoutingRuleDto(
      template: routingTemplate,
      calendarTimezone: calendarTimezone,
      fallbackTemplate: fallbackTemplate,
      categoryOverrides: categoryOverrides,
    );

    for (final m in proposalDto.sourceMappings) {
      final mapId = m.mappingId;
      localEndpoints[mapId] = endpointValue;
      localRoutingRules[mapId] = ruleDto;
      targetTerms[mapId] = TargetMappingTermsDto(
        mappingId: mapId,
        namingPolicy: defaultNamingPolicyDto(),
        requiredGuarantees: const [
          DurabilityGuaranteeDto.atomicVisibility,
          DurabilityGuaranteeDto.powerLossDurable,
          DurabilityGuaranteeDto.readBackVerified,
        ],
        maxAcceptedFileBytes: maxAcceptedFileBytes,
      );
    }

    logStore.addAppLog(
      LogLevel.info,
      'contract',
      'Approving incoming sync "${contract.mappingLabel}" (destination="$endpointValue", private_layout=${!shareLayoutPreviewWithSender})',
    );
    await api.targetApproveContract(
      proposal: proposalDto,
      targetTerms: targetTerms,
      localTargetEndpoints: localEndpoints,
      localRoutingRules: localRoutingRules,
      presetId: presetId,
      shareLayoutPreviewWithSender: shareLayoutPreviewWithSender,
      collisionPolicy: collisionPolicy,
    );
    if (cleanedRoot != null &&
        cleanedRoot.isNotEmpty &&
        cleanedRoot != 'default_archive') {
      try {
        await suggestionCache.recordTargetApproval(
          contractId: contract.contractId,
          title: contract.mappingLabel,
          archiveRoot: cleanedRoot,
          routingTemplate: routingTemplate,
          calendarTimezone: calendarTimezone,
          fallbackTemplate: fallbackTemplate,
          categoryOverrides: categoryOverrides,
          maxAcceptedFileBytes: maxAcceptedFileBytes,
        );
      } catch (_) {}
    }
    await refreshAll();
  }

  Future<ContractMigrationStatusModel?> updateContractArchiveRoot(
    ContractModel contract,
    String archiveRoot,
  ) async {
    final cleaned = archiveRoot.trim();
    try {
      final resp = await api.updateContractTargetRoot(
        contractId: contract.contractId,
        archiveRoot: cleaned.isEmpty ? 'default_archive' : cleaned,
      );
      ContractMigrationStatusModel? migration;
      if (resp.migration != null) {
        migration =
            ContractMigrationStatusModel.fromSummaryDto(resp.migration!);
        migrationStatusByContractId[contract.contractId] = migration;
        unawaited(updateAndroidBackgroundService());
      }
      logStore.addAppLog(
        LogLevel.info,
        'contract',
        'Updated destination folder for "${contract.mappingLabel}" to ${cleaned.isEmpty ? "default_archive" : cleaned}',
      );
      if (cleaned.isNotEmpty && cleaned != 'default_archive') {
        await suggestionCache.recordTargetApproval(
          contractId: contract.contractId,
          title: contract.mappingLabel,
          archiveRoot: cleaned,
          routingTemplate: contract.routingTemplate ?? '{rel_dir}/{filename}',
          calendarTimezone: contract.calendarTimezone ?? 'UTC',
          fallbackTemplate:
              contract.fallbackTemplate ?? 'UNSORTED/{rel_dir}/{filename}',
          categoryOverrides: contract.categoryOverrides,
          maxAcceptedFileBytes: contract.maxAcceptedFileBytes,
        );
      }
      await refreshAll();
      return migration ?? migrationStatusByContractId[contract.contractId];
    } catch (e) {
      logStore.addAppLog(
        LogLevel.error,
        'contract',
        'Failed updating destination folder for "${contract.mappingLabel}": $e',
      );
      await pullLogsAndAudit();
      notifyChanged();
      rethrow;
    }
  }

  Future<ContractMigrationStatusModel> validateContractDestination(
    ContractModel contract, {
    bool deepVerify = false,
    bool autoMigrate = true,
  }) async {
    final resp = await api.validateContractDestination(
      contractId: contract.contractId,
      deepVerify: deepVerify,
      autoMigrate: autoMigrate,
    );
    final status = ContractMigrationStatusModel.fromResponseDto(resp);
    migrationStatusByContractId[contract.contractId] = status;
    unawaited(updateAndroidBackgroundService());
    notifyChanged();
    return status;
  }

  Future<ContractMigrationStatusModel> cancelContractMigration(
    ContractModel contract,
  ) async {
    final resp = await api.cancelContractMigration(
      contractId: contract.contractId,
    );
    final status = ContractMigrationStatusModel.fromResponseDto(resp);
    migrationStatusByContractId[contract.contractId] = status;
    unawaited(updateAndroidBackgroundService());
    notifyChanged();
    return status;
  }

  /// Permanently acknowledges locally missing saved files for [contract] (ADR-0006 D2).
  Future<ContractMigrationStatusModel> acknowledgeMissingEntries(
    ContractModel contract, {
    List<String>? archiveEntryIds,
  }) async {
    final resp = await api.acknowledgeMissingEntries(
      contractId: contract.contractId,
      archiveEntryIds: archiveEntryIds,
    );
    final status = ContractMigrationStatusModel.fromResponseDto(resp);
    migrationStatusByContractId[contract.contractId] = status;
    unawaited(updateAndroidBackgroundService());
    notifyChanged();
    unawaited(refreshLocalState(silent: true));
    return status;
  }

  Future<ContractMigrationStatusModel> fetchMigrationDetails(
    String contractId, {
    bool includeItems = true,
  }) async {
    final resp = await api.getContractMigrationStatus(
      contractId: contractId,
      includeItems: includeItems,
    );
    final status = ContractMigrationStatusModel.fromResponseDto(resp);
    migrationStatusByContractId[contractId] = status;
    unawaited(updateAndroidBackgroundService());
    notifyChanged();
    return status;
  }

  Future<ContractRefreshStatusSummaryDto> requestContractRefresh(
    ContractModel contract, {
    List<String>? archiveEntryIds,
  }) async {
    final status = await api.requestContractRefresh(
      contractId: contract.contractId,
      archiveEntryIds: archiveEntryIds,
    );
    refreshStatusByContractId[contract.contractId] = status;
    unawaited(updateAndroidBackgroundService());
    logStore.addAppLog(
      LogLevel.info,
      'refresh',
      'Requested refresh of missing saved files for "${contract.mappingLabel}"',
    );
    notifyChanged();
    return status;
  }

  Future<ContractRefreshStatusSummaryDto> fetchRefreshStatus(
    String contractId,
  ) async {
    final status = await api.getContractRefreshStatus(contractId: contractId);
    refreshStatusByContractId[contractId] = status;
    unawaited(updateAndroidBackgroundService());
    notifyChanged();
    return status;
  }

  Future<void> declineIncomingSync(
    ContractModel contract, {
    String reason = 'Declined by user',
  }) async {
    await api.targetRejectContract(
      proposal: ContractDocumentDto.fromJson(contract.parsedDocument),
      reason: reason,
    );
    logStore.addAppLog(
      LogLevel.info,
      'contract',
      'Declined incoming sync "${contract.mappingLabel}"',
    );
    await refreshAll();
  }

  Future<ConfirmSyncResult> confirmAndActivateSync(ContractModel contract) async {
    logStore.addAppLog(
      LogLevel.info,
      'contract',
      'Confirming & activating sync "${contract.mappingLabel}" over mTLS…',
    );
    try {
      await api.syncAndConfirmContractWithPeer(
        contractId: contract.contractId,
        revision: contract.revision,
      );
      await refreshAll();
      return const ConfirmSyncResult(
        activatedLocally: true,
        confirmedOnPeer: true,
      );
    } catch (e) {
      await refreshLocalState(silent: true);
      final activatedLocally = getContracts().any(
        (c) => c.key == contract.key && c.state == 'active',
      );
      if (activatedLocally) {
        logStore.addAppLog(
          LogLevel.warn,
          'contract',
          'Activated "${contract.mappingLabel}" locally, but peer confirmation failed: $e',
        );
        return ConfirmSyncResult(
          activatedLocally: true,
          confirmedOnPeer: false,
          peerError: e,
        );
      }
      rethrow;
    }
  }

  /// Delegates manual sync execution to `orcsync-core`'s [SyncRunner] via `TriggerSyncNow`
  /// (ADR-0008 Phase 5).
  Future<SyncRunResult> syncNow(
    ContractModel contract, {
    bool isBackgroundAutoSync = false,
  }) async {
    syncingContractKeys.add(contract.key);
    syncStatusByContractKey[contract.key] = 'Syncing "${contract.mappingLabel}"…';
    notifyChanged();

    try {
      logStore.addAppLog(
        LogLevel.info,
        'sync',
        'Triggering core sync for "${contract.mappingLabel}"…',
      );
      await api.triggerSyncNow(
        contractId: contract.contractId,
        revision: contract.revision,
        awaitCompletion: true,
      );

      var latestCommitted = 0;
      try {
        final pDto = await api.getContractProgress(
          contractId: contract.contractId,
          revision: contract.revision,
        );
        latestCommitted = pDto.committedCount;
      } catch (_) {}

      await refreshLocalState(silent: true);

      return SyncRunResult(
        scannedFiles: 0,
        newlyCaptured: 0,
        deliveriesCommitted: latestCommitted,
        bytesSent: 0,
      );
    } catch (e) {
      logStore.addAppLog(
        LogLevel.error,
        'sync',
        'Sync "${contract.mappingLabel}" failed: $e',
      );
      if (e is OrcsyncBackendException && e.code == 'revoked') {
        await refreshLocalState(silent: true);
      } else {
        await pullLogsAndAudit();
      }
      rethrow;
    } finally {
      syncingContractKeys.remove(contract.key);
      syncStatusByContractKey.remove(contract.key);
      activeTransfersByContractKey.remove(contract.key);
      if (!isDisposed()) notifyChanged();
    }
  }

  Future<int> syncAllActive() async {
    if (isSyncingAll) return 0;
    isSyncingAll = true;
    notifyChanged();
    var totalCommitted = 0;
    try {
      for (final c in getActiveOutgoingContracts()) {
        if (!isPeerReachableForAutoSync(c.targetDeviceId)) continue;
        final res = await syncNow(c);
        totalCommitted += res.deliveriesCommitted;
      }
      return totalCommitted;
    } finally {
      isSyncingAll = false;
      notifyChanged();
    }
  }

  void _replaceContractStateInMemory(String contractKey, String nextState) {
    setContracts(
      getContracts()
          .map((c) => c.key == contractKey ? c.copyWithState(nextState) : c)
          .toList(growable: false),
    );
  }

  Future<void> _setContractPausedOptimistic(
    ContractModel contract, {
    required bool pause,
  }) async {
    final targetState = pause ? 'paused' : 'active';
    var previousState = contract.state;
    for (final c in getContracts()) {
      if (c.key == contract.key) {
        previousState = c.state;
        break;
      }
    }

    optimisticContractStates[contract.key] = targetState;
    _replaceContractStateInMemory(contract.key, targetState);
    if (!isDisposed()) notifyChanged();

    final prevOp = _pendingContractToggleOps[contract.key] ?? Future<void>.value();
    final completer = Completer<void>();
    _pendingContractToggleOps[contract.key] = completer.future;

    try {
      await prevOp.catchError((_) {});
      if (pause) {
        await api.pauseContract(
          contractId: contract.contractId,
          revision: contract.revision,
        );
        logStore.addAppLog(
          LogLevel.info,
          'contract',
          'Paused "${contract.mappingLabel}"',
        );
      } else {
        await api.resumeContract(
          contractId: contract.contractId,
          revision: contract.revision,
        );
        logStore.addAppLog(
          LogLevel.info,
          'contract',
          'Resumed "${contract.mappingLabel}"',
        );
      }
      if (optimisticContractStates[contract.key] == targetState) {
        optimisticContractStates.remove(contract.key);
      }
      if (!isDisposed()) {
        unawaited(refreshAll(silent: true));
      }
    } catch (e) {
      if (optimisticContractStates[contract.key] == targetState) {
        optimisticContractStates.remove(contract.key);
        _replaceContractStateInMemory(contract.key, previousState);
        if (!isDisposed()) notifyChanged();
      }
      rethrow;
    } finally {
      if (identical(_pendingContractToggleOps[contract.key], completer.future)) {
        _pendingContractToggleOps.remove(contract.key);
      }
      if (!completer.isCompleted) completer.complete();
    }
  }

  Future<void> pauseContract(ContractModel contract) =>
      _setContractPausedOptimistic(contract, pause: true);

  Future<void> resumeContract(ContractModel contract) =>
      _setContractPausedOptimistic(contract, pause: false);

  Future<void> revokeContract(ContractModel contract) async {
    await api.revokeContract(
      contractId: contract.contractId,
      revision: contract.revision,
    );
    logStore.addAppLog(
      LogLevel.warn,
      'contract',
      'Permanently stopped "${contract.mappingLabel}" and notified peer',
    );
    await refreshAll();
  }

  Future<void> deleteContract(ContractModel contract) async {
    await api.deleteContract(
      contractId: contract.contractId,
      revision: contract.revision,
    );
    logStore.addAppLog(
      LogLevel.info,
      'contract',
      'Deleted disabled sync "${contract.mappingLabel}" from this device',
    );
    await refreshAll();
  }

  Future<String?> exportArchiveEntry(ArchiveEntryRecordDto entry) async {
    final dest = await platformIo.pickExportFilePath(
      suggestedFilename: entry.filename,
      fallbackDir: joinLocalFolder(backend.dataDir, 'exports'),
    );
    if (dest == null) return null;
    await api.exportArchiveEntry(
      archiveEntryId: entry.archiveEntryId,
      destinationPath: dest,
    );
    logStore.addAppLog(
      LogLevel.info,
      'archive',
      'Exported ${entry.filename} to $dest',
    );
    await platformIo.shareExportedFileIfMobile(dest, '*/*');
    return dest;
  }

  void clearRuntimeForKeys(List<String> keys) {
    for (final k in keys) {
      optimisticContractStates.remove(k);
      syncStatusByContractKey.remove(k);
      activeTransfersByContractKey.remove(k);
    }
  }

  void clearAllRuntime() {
    optimisticContractStates.clear();
    syncStatusByContractKey.clear();
    activeTransfersByContractKey.clear();
    knownContractBindings.clear();
  }
}
