import 'package:material_ui/material_ui.dart';

import '../l10n/l10n.dart';
import '../models/orcsync_models.dart';
import '../theme/orcsync_theme.dart';
import '../utils/folder_display_utils.dart';
import 'tactile/tactile_widgets.dart';

/// Spatial alignment wrapper matching ADR-0007 D1.2:
/// - Incoming: Left-aligned (92% mobile, 84% wide)
/// - Outgoing: Right-aligned (92% mobile, 84% wide)
/// - System: Full-width centered
class SpatialAlignBox extends StatelessWidget {
  final SyncFeedDirectionDto direction;
  final Widget child;

  const SpatialAlignBox({
    super.key,
    required this.direction,
    required this.child,
  });

  @override
  Widget build(BuildContext context) {
    if (direction == SyncFeedDirectionDto.system) {
      return child;
    }
    return LayoutBuilder(
      builder: (context, constraints) {
        final factor = constraints.maxWidth >= 600 ? 0.84 : 0.92;
        return Align(
          alignment: direction == SyncFeedDirectionDto.incoming
              ? Alignment.centerLeft
              : Alignment.centerRight,
          child: FractionallySizedBox(
            widthFactor: factor,
            child: child,
          ),
        );
      },
    );
  }
}

/// Live ephemeral transfer card pinned at top of [SyncScreen] (ADR-0007 D3.1).
class LiveTransferFeedCard extends StatelessWidget {
  final ActiveTransferSnapshotDto transfer;
  final String peerName;
  final String mappingLabel;
  final String? locationPath;
  final VoidCallback? onOpenFolder;
  final VoidCallback? onJumpToPeer;
  final VoidCallback? onCancel;
  final VoidCallback? onTapCard;

  const LiveTransferFeedCard({
    super.key,
    required this.transfer,
    required this.peerName,
    required this.mappingLabel,
    this.locationPath,
    this.onOpenFolder,
    this.onJumpToPeer,
    this.onCancel,
    this.onTapCard,
  });

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    final t = context.orc;
    final isIncoming = transfer.isDownloading;
    final speedLabel = transfer.bytesPerSec > 0
        ? '${formatBytes(transfer.bytesPerSec)}/s'
        : l10n.transferringEllipsis;
    final fileCounter = transfer.batchFilesTotal > 0
        ? (isIncoming
            ? l10n.transferLiveCounterReceiving(
                transfer.batchFilesDone,
                transfer.batchFilesTotal,
              )
            : l10n.transferLiveCounterSending(
                transfer.batchFilesDone,
                transfer.batchFilesTotal,
              ))
        : (isIncoming
            ? l10n.transferReceivingEllipsis
            : l10n.transferSendingEllipsis);
    final bytesSummary = transfer.batchBytesTotal > 0
        ? '${formatBytes(transfer.batchBytesTransferred)} / ${formatBytes(transfer.batchBytesTotal)}'
        : formatBytes(transfer.batchBytesTransferred);

    return SpatialAlignBox(
      direction: isIncoming
          ? SyncFeedDirectionDto.incoming
          : SyncFeedDirectionDto.outgoing,
      child: OrcCard(
        key: Key('live_transfer_card_${transfer.contractKey}'),
        tone: OrcCardTone.attention,
        margin: const EdgeInsets.only(bottom: 10),
        onTap: onTapCard,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                const OrcStatusLed(color: OrcLedColor.amber, size: 9),
                const SizedBox(width: 8),
                Expanded(
                  child: Align(
                    alignment: Alignment.centerLeft,
                    child: OrcPill(
                      label: isIncoming
                          ? l10n.commonReceiving
                          : l10n.commonSending,
                      tone: isIncoming ? OrcPillTone.amber : OrcPillTone.olive,
                    ),
                  ),
                ),
                const SizedBox(width: 8),
                OrcPill(
                  label: speedLabel,
                  tone: OrcPillTone.amber,
                  mono: true,
                ),
              ],
            ),
            const SizedBox(height: 8),
            Text(
              mappingLabel,
              style: TextStyle(
                fontWeight: FontWeight.w700,
                fontSize: 15,
                color: t.textPrimary,
              ),
            ),
            const SizedBox(height: 6),
            OrcProgressBar(value: transfer.progressFraction),
            const SizedBox(height: 6),
            Row(
              children: [
                Expanded(
                  child: Text(
                    fileCounter,
                    style: TextStyle(
                      fontSize: 12,
                      fontWeight: FontWeight.w500,
                      color: t.textSecondary,
                    ),
                  ),
                ),
                Text(
                  bytesSummary,
                  style: OrcTypography.mono(
                    fontSize: 11.5,
                    color: t.textSecondary,
                  ),
                ),
              ],
            ),
            if ((transfer.currentFileName?.isNotEmpty ?? false) ||
                (locationPath?.isNotEmpty ?? false)) ...[
              const SizedBox(height: 8),
              OrcWell(
                child: Row(
                  children: [
                    Icon(
                      Icons.insert_drive_file_outlined,
                      size: 14,
                      color: t.textMuted,
                    ),
                    const SizedBox(width: 6),
                    Expanded(
                      child: Text(
                        transfer.currentFileName?.isNotEmpty == true
                            ? transfer.currentFileName!
                            : formatReadableFolderPath(locationPath!),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: OrcTypography.mono(
                          fontSize: 11.5,
                          color: t.textPrimary,
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ],
            const SizedBox(height: 10),
            Wrap(
              spacing: 8,
              runSpacing: 6,
              children: [
                if (isIncoming && onOpenFolder != null)
                  OrcButton(
                    label: l10n.commonOpenFolder,
                    icon: Icons.folder_open_outlined,
                    variant: OrcButtonVariant.olive,
                    size: OrcButtonSize.xs,
                    onPressed: onOpenFolder,
                  ),
                if (onJumpToPeer != null)
                  OrcButton(
                    label: peerName,
                    icon: Icons.devices_outlined,
                    variant: OrcButtonVariant.steel,
                    size: OrcButtonSize.xs,
                    onPressed: onJumpToPeer,
                  ),
                if (onCancel != null)
                  OrcButton(
                    label: l10n.commonCancel,
                    icon: Icons.stop_circle_outlined,
                    variant: OrcButtonVariant.outline,
                    size: OrcButtonSize.xs,
                    onPressed: onCancel,
                  ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

/// Persistent Sync Feed event card covering all ADR-0006/0007 card archetypes.
class SyncFeedEventCard extends StatelessWidget {
  final SyncFeedEventRecordDto event;
  final String? peerName;
  final String? folderName;
  final ContractModel? contract;
  final bool canRefreshFromSender;
  final VoidCallback? onTapCard;
  final VoidCallback? onJumpToPeer;
  final VoidCallback? onOpenFolder;
  final VoidCallback? onReviewProposal;
  final VoidCallback? onDeclineProposal;
  final VoidCallback? onRetryError;
  final VoidCallback? onDismiss;
  final VoidCallback? onAcknowledgeMissing;
  final VoidCallback? onRefreshFromSender;

  const SyncFeedEventCard({
    super.key,
    required this.event,
    this.peerName,
    this.folderName,
    this.contract,
    this.canRefreshFromSender = false,
    this.onTapCard,
    this.onJumpToPeer,
    this.onOpenFolder,
    this.onReviewProposal,
    this.onDeclineProposal,
    this.onRetryError,
    this.onDismiss,
    this.onAcknowledgeMissing,
    this.onRefreshFromSender,
  });

  String? _resolvedFolderLabel() {
    if (event.eventKind != 'transfer_batch_received' &&
        event.eventKind != 'transfer_batch_sent') {
      return null;
    }
    final payloadFolder = event.payload['folder_name']?.toString().trim() ?? '';
    final mapping = event.mappingLabel?.trim() ?? contract?.mappingLabel.trim() ?? '';
    final explicit = folderName?.trim() ?? '';
    final primary = explicit.isNotEmpty
        ? explicit
        : (payloadFolder.isNotEmpty ? payloadFolder : mapping);
    if (primary.isEmpty) return null;
    if (mapping.isNotEmpty && mapping != primary) {
      return '$primary • $mapping';
    }
    return primary;
  }

  String _formatClock(DateTime? dt) {
    if (dt == null) return '';
    final hh = dt.hour.toString().padLeft(2, '0');
    final mm = dt.minute.toString().padLeft(2, '0');
    return '$hh:$mm';
  }

  List<String> _sampleFiles() {
    final raw = event.payload['sample_files'];
    if (raw is List) {
      return raw.map((e) => e.toString()).where((s) => s.isNotEmpty).toList();
    }
    return const [];
  }

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    final t = context.orc;
    final kind = event.eventKind;
    final isIncoming = event.isIncoming;
    final isOutgoing = event.isOutgoing;
    final isSystem = event.isSystem;
    final timeStr = _formatClock(event.createdAtDateTime);

    final OrcCardTone cardTone;
    if (event.severity == SyncFeedSeverityDto.error ||
        kind == 'transfer_error') {
      cardTone = OrcCardTone.error;
    } else if (event.isOpen &&
        (kind == 'proposal_incoming' ||
            kind == 'missing_files_detected' ||
            kind == 'source_files_missing')) {
      cardTone = OrcCardTone.attention;
    } else if (isIncoming) {
      cardTone = OrcCardTone.incoming;
    } else if (isOutgoing) {
      cardTone = OrcCardTone.outgoing;
    } else {
      cardTone = OrcCardTone.neutral;
    }

    final OrcLedColor ledColor = switch (event.severity) {
      SyncFeedSeverityDto.success => OrcLedColor.green,
      SyncFeedSeverityDto.warning => OrcLedColor.amber,
      SyncFeedSeverityDto.error => OrcLedColor.red,
      SyncFeedSeverityDto.info =>
        isIncoming ? OrcLedColor.amber : OrcLedColor.muted,
    };

    final isOneTime =
        event.payload['one_time'] == true || (contract?.oneTime ?? false);
    final String directionLabel = switch (kind) {
      'proposal_incoming' =>
        isOneTime ? l10n.feedPillOneTime : l10n.feedPillShareRequest,
      'missing_files_detected' || 'source_files_missing' =>
        l10n.feedPillMissingFiles,
      'transfer_error' =>
        isIncoming ? l10n.feedPillReceiveError : l10n.feedPillSendError,
      'transfer_batch_received' => l10n.commonReceived,
      'transfer_batch_sent' => l10n.commonSent,
      _ => isIncoming
          ? l10n.commonIncoming
          : isOutgoing
              ? l10n.commonOutgoing
              : l10n.commonSystem,
    };

    final OrcPillTone pillTone = switch (event.severity) {
      SyncFeedSeverityDto.error => OrcPillTone.red,
      SyncFeedSeverityDto.warning => OrcPillTone.amber,
      SyncFeedSeverityDto.success =>
        isIncoming ? OrcPillTone.amber : OrcPillTone.olive,
      SyncFeedSeverityDto.info => isSystem
          ? OrcPillTone.muted
          : (isIncoming ? OrcPillTone.amber : OrcPillTone.olive),
    };

    final sampleFiles = _sampleFiles();
    final totalFiles = (event.payload['file_count'] as num?)?.toInt();
    final extraCount = (totalFiles != null && totalFiles > sampleFiles.length)
        ? totalFiles - sampleFiles.length
        : 0;

    final actions = _buildActions(l10n);
    final folderLabel = _resolvedFolderLabel();

    return SpatialAlignBox(
      direction: event.direction,
      child: OrcCard(
        key: Key('feed_event_${event.eventId}'),
        tone: cardTone,
        margin: const EdgeInsets.only(bottom: 10),
        onTap: onTapCard,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                OrcStatusLed(color: ledColor, size: 8.5),
                const SizedBox(width: 8),
                Expanded(
                  child: Align(
                    alignment: Alignment.centerLeft,
                    child: Wrap(
                      spacing: 6,
                      runSpacing: 4,
                      crossAxisAlignment: WrapCrossAlignment.center,
                      children: [
                        OrcPill(
                          label: directionLabel,
                          tone: pillTone,
                        ),
                        if (isOneTime && kind != 'proposal_incoming')
                          OrcPill(
                            label: l10n.commonOneTime,
                            tone: OrcPillTone.muted,
                          ),
                      ],
                    ),
                  ),
                ),
                if (timeStr.isNotEmpty) ...[
                  const SizedBox(width: 8),
                  Text(
                    timeStr,
                    style: OrcTypography.mono(
                      fontSize: 11,
                      color: t.textMuted,
                    ),
                  ),
                ],
              ],
            ),
            const SizedBox(height: 8),
            Text(
              event.title,
              style: TextStyle(
                fontWeight: FontWeight.w700,
                fontSize: isSystem ? 13.5 : 14.5,
                color: t.textPrimary,
              ),
            ),
            if (folderLabel != null) ...[
              const SizedBox(height: 5),
              Row(
                children: [
                  Icon(
                    Icons.folder_outlined,
                    size: 14,
                    color: isIncoming ? t.amberText : t.oliveText,
                  ),
                  const SizedBox(width: 6),
                  Expanded(
                    child: Text(
                      folderLabel,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: TextStyle(
                        fontSize: 12.5,
                        fontWeight: FontWeight.w600,
                        color: t.textPrimary,
                      ),
                    ),
                  ),
                ],
              ),
            ],
            if (event.detail != null && event.detail!.trim().isNotEmpty) ...[
              const SizedBox(height: 4),
              Text(
                event.detail!,
                style: TextStyle(
                  fontSize: 12.5,
                  color: t.textSecondary,
                  height: 1.35,
                ),
              ),
            ],
            if (sampleFiles.isNotEmpty) ...[
              const SizedBox(height: 8),
              OrcWell(
                child: Text(
                  extraCount > 0
                      ? l10n.feedMoreFiles(sampleFiles.take(3).join(', '), extraCount)
                      : sampleFiles.take(3).join(', '),
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                  style: OrcTypography.mono(
                    fontSize: 11.5,
                    color: t.textSecondary,
                  ),
                ),
              ),
            ],
            if (actions.isNotEmpty) ...[
              const SizedBox(height: 10),
              Wrap(
                spacing: 8,
                runSpacing: 6,
                children: actions,
              ),
            ],
          ],
        ),
      ),
    );
  }

  List<Widget> _buildActions(AppLocalizations l10n) {
    final list = <Widget>[];
    final kind = event.eventKind;

    if (kind == 'proposal_incoming' && event.isOpen) {
      if (onReviewProposal != null) {
        list.add(
          OrcButton(
            key: Key('feed_review_proposal_${event.eventId}'),
            label: l10n.feedReviewAccept,
            variant: OrcButtonVariant.primary,
            size: OrcButtonSize.xs,
            onPressed: onReviewProposal,
          ),
        );
      }
      if (onDeclineProposal != null) {
        list.add(
          OrcButton(
            key: Key('feed_decline_proposal_${event.eventId}'),
            label: l10n.commonDecline,
            variant: OrcButtonVariant.steel,
            size: OrcButtonSize.xs,
            onPressed: onDeclineProposal,
          ),
        );
      }
    } else if (kind == 'transfer_error' && event.isOpen) {
      if (onRetryError != null) {
        list.add(
          OrcButton(
            key: Key('feed_retry_error_${event.eventId}'),
            label: l10n.feedRetryNow,
            icon: Icons.refresh,
            variant: OrcButtonVariant.danger,
            size: OrcButtonSize.xs,
            onPressed: onRetryError,
          ),
        );
      }
      if (onDismiss != null) {
        list.add(
          OrcButton(
            key: Key('feed_dismiss_${event.eventId}'),
            label: l10n.commonDismiss,
            variant: OrcButtonVariant.steel,
            size: OrcButtonSize.xs,
            onPressed: onDismiss,
          ),
        );
      }
    } else if (kind == 'source_files_missing' && event.isOpen) {
      if (onDismiss != null) {
        list.add(
          OrcButton(
            key: Key('feed_ack_source_missing_${event.eventId}'),
            label: l10n.feedAcknowledge,
            icon: Icons.check,
            variant: OrcButtonVariant.steel,
            size: OrcButtonSize.xs,
            onPressed: onDismiss,
          ),
        );
      }
    } else if (kind == 'missing_files_detected' && event.isOpen) {
      if (canRefreshFromSender && onRefreshFromSender != null) {
        list.add(
          OrcButton(
            key: Key('feed_refresh_missing_${event.eventId}'),
            label: l10n.feedRefreshFromSender,
            icon: Icons.cloud_download_outlined,
            variant: OrcButtonVariant.primary,
            size: OrcButtonSize.xs,
            onPressed: onRefreshFromSender,
          ),
        );
      }
      if (onAcknowledgeMissing != null) {
        list.add(
          OrcButton(
            key: Key('feed_ack_missing_${event.eventId}'),
            label: l10n.migrationAcknowledgeDismiss,
            icon: Icons.check,
            variant: OrcButtonVariant.steel,
            size: OrcButtonSize.xs,
            onPressed: onAcknowledgeMissing,
          ),
        );
      }
      if (onTapCard != null) {
        list.add(
          OrcButton(
            label: l10n.commonDetails,
            variant: OrcButtonVariant.outline,
            size: OrcButtonSize.xs,
            onPressed: onTapCard,
          ),
        );
      }
    } else if (kind == 'transfer_batch_received' ||
        kind == 'transfer_batch_sent') {
      if (onOpenFolder != null) {
        list.add(
          OrcButton(
            label: l10n.commonOpenFolder,
            icon: Icons.folder_open_outlined,
            variant: OrcButtonVariant.olive,
            size: OrcButtonSize.xs,
            onPressed: onOpenFolder,
          ),
        );
      }
    }

    if (onJumpToPeer != null && peerName != null && !event.isSystem) {
      list.add(
        OrcButton(
          key: Key('feed_peer_jump_${event.eventId}'),
          label: peerName!,
          icon: Icons.devices_outlined,
          variant: OrcButtonVariant.steel,
          size: OrcButtonSize.xs,
          onPressed: onJumpToPeer,
        ),
      );
    }

    return list;
  }
}
