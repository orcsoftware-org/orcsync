import '../models/orcsync_models.dart';
import '../services/contract_suggestion_cache.dart';
import 'folder_display_utils.dart';

/// Builds a deduplicated, disambiguated list of selectable save destinations
/// for dropdowns and folder pickers across the app.
List<FolderDestinationOption> buildSaveDestinationOptions({
  required bool requireSafTargetsOnly,
  required String myDeviceId,
  required List<ReceivedDestinationSummaryModel> receivedDestinations,
  required ContractSuggestionCache suggestionCache,
  required List<OrganizationPresetModel> organizationPresets,
  required List<ContractModel> contracts,
  required String? effectiveDefaultDestinationRoot,
  String? currentDestination,
  String? suggestedDefault,
}) {
  final candidates = <String>[];
  void addIfValid(String? raw) {
    final trimmed = raw?.trim() ?? '';
    if (trimmed.isEmpty || trimmed == 'default_archive') return;
    if (requireSafTargetsOnly && !trimmed.toLowerCase().startsWith('content://')) {
      return;
    }
    candidates.add(trimmed);
  }

  addIfValid(currentDestination);
  addIfValid(suggestedDefault);
  for (final dest in receivedDestinations) {
    addIfValid(dest.destinationRoot);
  }
  for (final entry in suggestionCache.archiveRootSuggestions(limit: 20)) {
    addIfValid(entry.value);
  }
  for (final preset in organizationPresets) {
    addIfValid(preset.defaultDestinationRoot);
  }
  for (final contract in contracts) {
    if (contract.isTargetFor(myDeviceId) &&
        contract.state != 'rejected' &&
        contract.state != 'expired') {
      addIfValid(contract.localTargetArchiveRoot);
    }
  }
  addIfValid(effectiveDefaultDestinationRoot);

  return buildDestinationOptions(
    candidatePaths: candidates,
    defaultArchiveDir: effectiveDefaultDestinationRoot?.isNotEmpty == true
        ? effectiveDefaultDestinationRoot
        : null,
  );
}

List<SourceCollectionModel> deduplicateSourceCollectionsHelper(
  List<SourceCollectionModel> rawCollections, {
  Set<String> liveBoundCollectionIds = const {},
}) {
  int compareTuple(SourceCollectionModel a, SourceCollectionModel b) {
    final aBound = liveBoundCollectionIds.contains(a.collectionId) ? 1 : 0;
    final bBound = liveBoundCollectionIds.contains(b.collectionId) ? 1 : 0;
    if (aBound != bBound) return aBound.compareTo(bBound);
    if (a.indexedFilesCount != b.indexedFilesCount) {
      return a.indexedFilesCount.compareTo(b.indexedFilesCount);
    }
    if (a.latestGeneration != b.latestGeneration) {
      return a.latestGeneration.compareTo(b.latestGeneration);
    }
    return a.capturedVersionsCount.compareTo(b.capturedVersionsCount);
  }

  return deduplicateByLocation<SourceCollectionModel>(
    rawCollections,
    (c) => c.localPath ?? '',
    prefer: compareTuple,
  );
}

int _receivedStateRank(String state) {
  switch (state) {
    case 'active':
      return 4;
    case 'paused':
      return 3;
    case 'target_approved':
      return 2;
    case 'needs_confirmation':
      return 1;
    default:
      return 0;
  }
}

List<ReceivedDestinationSummaryModel> deduplicateReceivedDestinationsHelper(
  List<ReceivedDestinationSummaryModel> rawItems,
) {
  final result = <ReceivedDestinationSummaryModel>[];
  final idxByKey = <String, int>{};

  for (final item in rawItems) {
    if (item.contractState == 'proposed' ||
        item.contractState == 'rejected' ||
        item.contractState == 'expired') {
      continue;
    }
    if (item.contractState == 'revoked' && item.totalFiles == 0) {
      continue;
    }

    final normKey = normalizeLocationKey(item.destinationRoot);
    if (normKey.isEmpty) {
      result.add(item);
      continue;
    }

    final existingIdx = idxByKey[normKey];
    if (existingIdx == null) {
      idxByKey[normKey] = result.length;
      result.add(item);
    } else {
      final existing = result[existingIdx];
      final combinedTotal = existing.totalFiles + item.totalFiles;

      final existingDt = existing.lastSyncAt != null
          ? DateTime.tryParse(existing.lastSyncAt!)
          : null;
      final candidateDt = item.lastSyncAt != null
          ? DateTime.tryParse(item.lastSyncAt!)
          : null;

      final candidateIsNewer = candidateDt != null &&
          (existingDt == null || candidateDt.isAfter(existingDt));
      final latestAt = candidateIsNewer ? item.lastSyncAt : existing.lastSyncAt;
      final latestAdded = candidateIsNewer
          ? item.lastSyncAddedFiles
          : existing.lastSyncAddedFiles;

      final existingRank = _receivedStateRank(existing.contractState);
      final candidateRank = _receivedStateRank(item.contractState);
      final winner = (candidateRank > existingRank ||
              (candidateRank == existingRank && candidateIsNewer))
          ? item
          : existing;

      final bestMigration = winner.migrationStatus ??
          (existing.migrationStatus?.needsAttention == true
              ? existing.migrationStatus
              : item.migrationStatus);

      result[existingIdx] = ReceivedDestinationSummaryModel(
        contractId: winner.contractId,
        contractRevision: winner.contractRevision,
        syncName: winner.syncName,
        sourceDeviceId: winner.sourceDeviceId,
        sourceDeviceName: winner.sourceDeviceName,
        contractState: winner.contractState,
        destinationRoot: winner.destinationRoot,
        totalFiles: combinedTotal,
        lastSyncAddedFiles: latestAdded,
        lastSyncAt: latestAt,
        migrationStatus: bestMigration,
      );
    }
  }
  return result;
}
