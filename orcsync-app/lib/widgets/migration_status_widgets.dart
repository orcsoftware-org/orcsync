import 'package:material_ui/material_ui.dart';

import '../l10n/l10n.dart';
import '../models/orcsync_models.dart';
import '../widgets/common_widgets.dart';

class LiveBatchProgressView extends StatelessWidget {
  final ActiveTransferSnapshotDto transfer;

  const LiveBatchProgressView({super.key, required this.transfer});

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    final scheme = Theme.of(context).colorScheme;
    final dirLabel =
        transfer.isUploading ? l10n.transferSending : l10n.transferReceiving;
    final fileIndex = transfer.batchFilesTotal > 0
        ? (transfer.batchFilesDone + (transfer.batchFilesDone < transfer.batchFilesTotal ? 1 : 0))
            .clamp(0, transfer.batchFilesTotal)
        : 0;
    final speedLabel = transfer.bytesPerSec > 0 ? '${formatBytes(transfer.bytesPerSec)}/s' : null;
    final bytesSummary = transfer.batchBytesTotal > 0
        ? '${formatBytes(transfer.batchBytesTransferred)} / ${formatBytes(transfer.batchBytesTotal)}'
        : formatBytes(transfer.batchBytesTransferred);

    return Container(
      width: double.infinity,
      padding: const EdgeInsets.all(10),
      decoration: BoxDecoration(
        color: scheme.primaryContainer.withValues(alpha: 0.35),
        borderRadius: BorderRadius.circular(10),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Icon(
                transfer.isUploading ? Icons.cloud_upload_outlined : Icons.cloud_download_outlined,
                size: 16,
                color: scheme.primary,
              ),
              const SizedBox(width: 6),
              Expanded(
                child: Text(
                  l10n.transferHeader(
                    dirLabel,
                    fileIndex,
                    transfer.batchFilesTotal,
                    bytesSummary,
                  ),
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: Theme.of(context).textTheme.labelMedium?.copyWith(
                        color: scheme.onSurface,
                        fontWeight: FontWeight.w600,
                      ),
                ),
              ),
              if (speedLabel != null) ...[
                const SizedBox(width: 8),
                Text(
                  speedLabel,
                  style: Theme.of(context).textTheme.labelSmall?.copyWith(
                        color: scheme.primary,
                        fontWeight: FontWeight.w700,
                      ),
                ),
              ],
            ],
          ),
          const SizedBox(height: 6),
          ClipRRect(
            borderRadius: BorderRadius.circular(4),
            child: LinearProgressIndicator(
              value: transfer.progressFraction,
              minHeight: 6,
            ),
          ),
          if (transfer.currentFileName != null && transfer.currentFileName!.isNotEmpty) ...[
            const SizedBox(height: 5),
            Text(
              transfer.phase == 'finalizing'
                  ? l10n.transferVerifyingFile(transfer.currentFileName!)
                  : '${transfer.currentFileName} (${formatBytes(transfer.currentFileBytesTransferred)} / ${formatBytes(transfer.currentFileByteLen)})',
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: Theme.of(context).textTheme.bodySmall?.copyWith(
                    color: scheme.onSurfaceVariant,
                    fontSize: 11,
                  ),
            ),
          ],
        ],
      ),
    );
  }
}

class MigrationAttentionBanner extends StatelessWidget {
  final ContractModel contract;
  final ContractMigrationStatusModel status;
  final VoidCallback onOpenDetail;
  final VoidCallback onReorganize;
  final VoidCallback? onAcknowledgeMissing;

  const MigrationAttentionBanner({
    super.key,
    required this.contract,
    required this.status,
    required this.onOpenDetail,
    required this.onReorganize,
    this.onAcknowledgeMissing,
  });

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    final job = status.job;
    final isMoving = status.isActive;
    final isMissing = status.hasMissing && !isMoving;
    final isFailed = status.syncState == 'failed';

    final color = isMoving
        ? const Color(0xFF0284C7)
        : isFailed
            ? Theme.of(context).colorScheme.error
            : const Color(0xFFD97706);

    final icon = isMoving
        ? Icons.drive_file_move_outlined
        : isFailed
            ? Icons.error_outline
            : Icons.warning_amber_rounded;

    String title;
    if (isMoving) {
      if (job != null && job.movableCount > 0) {
        final missingSuffix = job.missingCount > 0
            ? l10n.migrationMissingSuffix(job.missingCount)
            : '';
        title = l10n.migrationMovingBanner(
          contract.mappingLabel,
          job.movedCount,
          job.movableCount,
          missingSuffix,
        );
      } else {
        title = l10n.migrationCheckingBanner(contract.mappingLabel);
      }
    } else if (isMissing && job != null) {
      title = l10n.migrationPartialMissingBanner(
        contract.mappingLabel,
        job.movedCount,
        job.missingCount,
      );
    } else if (isFailed) {
      title = l10n.migrationFailedBanner(contract.mappingLabel);
    } else {
      title = l10n.migrationOutOfSyncBanner(contract.mappingLabel);
    }

    final actionLabel = isMoving
        ? l10n.commonDetails
        : status.isOutOfSync
            ? l10n.migrationReorganize
            : l10n.commonReview;

    return Card(
      key: Key('migration_banner_${contract.contractId}'),
      margin: const EdgeInsets.only(bottom: 10),
      color: color.withValues(alpha: 0.10),
      elevation: 0,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                Icon(icon, color: color, size: 22),
                const SizedBox(width: 10),
                Expanded(
                  child: Text(
                    title,
                    style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                          fontWeight: FontWeight.w500,
                        ),
                  ),
                ),
                const SizedBox(width: 8),
                if (isMissing && onAcknowledgeMissing != null) ...[
                  TextButton(
                    key: Key('dismiss_missing_banner_${contract.contractId}'),
                    onPressed: onAcknowledgeMissing,
                    child: Text(l10n.commonDismiss),
                  ),
                  const SizedBox(width: 4),
                ],
                FilledButton.tonal(
                  onPressed: status.isOutOfSync ? onReorganize : onOpenDetail,
                  child: Text(actionLabel),
                ),
              ],
            ),
            if (isMoving) ...[
              const SizedBox(height: 8),
              ClipRRect(
                borderRadius: BorderRadius.circular(4),
                child: LinearProgressIndicator(
                  value: job?.progressFraction,
                  minHeight: 5,
                ),
              ),
            ],
          ],
        ),
      ),
    );
  }
}

class DestinationMigrationStatusCard extends StatelessWidget {
  final ContractModel contract;
  final String peerName;
  final ContractMigrationStatusModel? migrationStatus;
  final ContractRefreshStatusSummaryDto? refreshStatus;
  final VoidCallback onCheckAndReorganize;
  final VoidCallback onCancelMove;
  final void Function(int missingCount) onRequestRefresh;
  final VoidCallback? onAcknowledgeMissing;

  const DestinationMigrationStatusCard({
    super.key,
    required this.contract,
    required this.peerName,
    required this.migrationStatus,
    required this.refreshStatus,
    required this.onCheckAndReorganize,
    required this.onCancelMove,
    required this.onRequestRefresh,
    this.onAcknowledgeMissing,
  });

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    final scheme = Theme.of(context).colorScheme;
    final syncState = migrationStatus?.syncState ?? 'in_sync';
    final job = migrationStatus?.job;
    final isMoving = migrationStatus?.isActive ?? false;
    final missingCount = job?.missingCount ?? 0;
    final hasMissing = missingCount > 0;
    final includeExisting = contract.selectionStartMode == 'include_existing';
    final refreshReq = refreshStatus?.request;

    return Card(
      key: Key('destination_migration_card_${contract.contractId}'),
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                Text(
                  l10n.migrationCardTitle,
                  style: Theme.of(context).textTheme.titleSmall?.copyWith(
                        fontWeight: FontWeight.w600,
                      ),
                ),
                StatusPill.forMigrationState(syncState),
              ],
            ),
            const SizedBox(height: 10),
            if (isMoving) ...[
              Text(
                job != null && job.movableCount > 0
                    ? l10n.migrationMovingProgress(job.movedCount, job.movableCount)
                    : l10n.migrationChecking,
                style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                      fontWeight: FontWeight.w500,
                    ),
              ),
              const SizedBox(height: 8),
              ClipRRect(
                borderRadius: BorderRadius.circular(4),
                child: LinearProgressIndicator(
                  value: job?.progressFraction,
                  minHeight: 6,
                ),
              ),
              if (job?.currentFileName != null && job!.currentFileName!.isNotEmpty) ...[
                const SizedBox(height: 6),
                Text(
                  l10n.migrationMovingFile(job.currentFileName!),
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: Theme.of(context).textTheme.bodySmall?.copyWith(
                        color: scheme.onSurfaceVariant,
                      ),
                ),
              ],
            ] else if (job != null && job.totalEntries > 0) ...[
              if (syncState == 'in_sync' && !hasMissing)
                Text(
                  l10n.migrationAllInPlace(job.totalEntries),
                  style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                        color: scheme.onSurfaceVariant,
                      ),
                )
              else if (hasMissing)
                Text(
                  l10n.migrationMissingSummary(job.movedCount, missingCount),
                  style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                        color: const Color(0xFFD97706),
                        fontWeight: FontWeight.w500,
                      ),
                )
              else if (syncState == 'failed' && job.lastError != null)
                Text(
                  job.lastError!,
                  style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                        color: scheme.error,
                      ),
                ),
              const SizedBox(height: 8),
              Wrap(
                spacing: 8,
                runSpacing: 6,
                children: [
                  if (job.alreadyInPlaceCount > 0)
                    MetricChip(
                      label: l10n.migrationMetricInPlace(job.alreadyInPlaceCount),
                    ),
                  if (job.movedCount > 0)
                    MetricChip(label: l10n.migrationMetricMoved(job.movedCount)),
                  if (job.conflictCount > 0)
                    MetricChip(
                      label: l10n.migrationMetricRenamed(job.conflictCount),
                      color: const Color(0xFF0284C7),
                    ),
                  if (job.missingCount > 0)
                    MetricChip(
                      label: l10n.migrationMetricMissing(job.missingCount),
                      color: const Color(0xFFD97706),
                    ),
                  if (job.unroutableCount > 0)
                    MetricChip(
                      label: l10n.migrationMetricSkipped(job.unroutableCount),
                      color: const Color(0xFF64748B),
                    ),
                ],
              ),
              if (job.conflictCount > 0) ...[
                const SizedBox(height: 8),
                Text(
                  l10n.migrationConflictNote(job.conflictCount),
                  style: Theme.of(context).textTheme.bodySmall?.copyWith(
                        color: scheme.onSurfaceVariant,
                      ),
                ),
              ],
            ] else ...[
              Text(
                l10n.migrationIdleHint,
                style: Theme.of(context).textTheme.bodySmall?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
              ),
            ],
            if (refreshReq != null) ...[
              const SizedBox(height: 10),
              Container(
                width: double.infinity,
                padding: const EdgeInsets.all(10),
                decoration: BoxDecoration(
                  color: scheme.surfaceContainerHighest.withValues(alpha: 0.6),
                  borderRadius: BorderRadius.circular(8),
                ),
                child: Text(
                  _refreshSummaryText(refreshReq, peerName, l10n),
                  style: Theme.of(context).textTheme.bodySmall,
                ),
              ),
            ],
            const SizedBox(height: 12),
            Wrap(
              spacing: 10,
              runSpacing: 8,
              children: [
                if (isMoving)
                  OutlinedButton.icon(
                    key: Key('cancel_move_${contract.contractId}'),
                    onPressed: onCancelMove,
                    icon: const Icon(Icons.close, size: 18),
                    label: Text(l10n.migrationCancelMove),
                  )
                else
                  FilledButton.tonalIcon(
                    key: Key('check_reorganize_${contract.contractId}'),
                    onPressed: onCheckAndReorganize,
                    icon: const Icon(Icons.fact_check_outlined, size: 18),
                    label: Text(l10n.migrationCheckReorganize),
                  ),
                // Optional Sender Refresh — strictly gated on IncludeExisting (ADR-0002 D5.1)
                if (!isMoving &&
                    hasMissing &&
                    contract.state == 'active' &&
                    includeExisting)
                  FilledButton.icon(
                    key: Key('request_refresh_${contract.contractId}'),
                    onPressed: (refreshReq?.isActive ?? false)
                        ? null
                        : () => onRequestRefresh(missingCount),
                    icon: const Icon(Icons.cloud_download_outlined, size: 18),
                    label: Text(
                      (refreshReq?.isActive ?? false)
                          ? l10n.migrationRefreshingFrom(peerName)
                          : l10n.migrationRequestRefreshFrom(peerName),
                    ),
                  ),
                // Core-backed missing-file acknowledgement (ADR-0006 D2)
                if (!isMoving && hasMissing && onAcknowledgeMissing != null)
                  OutlinedButton.icon(
                    key: Key('acknowledge_missing_${contract.contractId}'),
                    onPressed: onAcknowledgeMissing,
                    icon: const Icon(Icons.check_circle_outline, size: 18),
                    label: Text(l10n.migrationAcknowledgeDismiss),
                  ),
              ],
            ),
            if (!isMoving &&
                hasMissing &&
                contract.state == 'active' &&
                !includeExisting) ...[
              const SizedBox(height: 8),
              Text(
                l10n.migrationRefreshUnavailable,
                key: Key('refresh_unavailable_note_${contract.contractId}'),
                style: Theme.of(context).textTheme.bodySmall?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
              ),
            ],
          ],
        ),
      ),
    );
  }

  String _refreshSummaryText(
    ContractRefreshRequestRecordDto req,
    String peerName,
    AppLocalizations l10n,
  ) {
    switch (req.status) {
      case RefreshRequestStatusDto.queuedForPeer:
        return l10n.migrationRefreshQueued(peerName, req.totalRequested);
      case RefreshRequestStatusDto.requested:
      case RefreshRequestStatusDto.inProgress:
        final total =
            req.availableOnSender > 0 ? req.availableOnSender : req.totalRequested;
        return l10n.migrationRefreshInProgress(peerName, req.refreshedCount, total);
      case RefreshRequestStatusDto.completed:
        return l10n.migrationRefreshDone(req.refreshedCount, peerName);
      case RefreshRequestStatusDto.completedPartial:
        final notOnSender = req.unavailableOnSender + req.modifiedOnSender;
        if (notOnSender > 0) {
          return l10n.migrationRefreshPartial(
            req.refreshedCount,
            req.totalRequested,
            notOnSender,
            peerName,
          );
        }
        return l10n.migrationRefreshDone(req.refreshedCount, peerName);
      case RefreshRequestStatusDto.rejected:
        return l10n.migrationRefreshCancelled;
      case RefreshRequestStatusDto.failed:
        return l10n.migrationRefreshFailed;
    }
  }
}

class MetricChip extends StatelessWidget {
  final String label;
  final Color? color;

  const MetricChip({super.key, required this.label, this.color});

  @override
  Widget build(BuildContext context) {
    final c = color ?? Theme.of(context).colorScheme.onSurfaceVariant;
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
      decoration: BoxDecoration(
        color: c.withValues(alpha: 0.10),
        borderRadius: BorderRadius.circular(8),
      ),
      child: Text(
        label,
        style: TextStyle(fontSize: 12, color: c, fontWeight: FontWeight.w500),
      ),
    );
  }
}


