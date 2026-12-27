import 'package:material_ui/material_ui.dart';

import '../l10n/l10n.dart';
import '../state/app_controller.dart';
import '../theme/orcsync_theme.dart';
import 'tactile/tactile_widgets.dart';

/// Displays inline same-peer sync-loop conflict errors (blocking) or
/// cross-peer relay informational notes (non-blocking) per ADR-0006 D4 & ADR-0007 D6.
class CycleOverlapBanner extends StatelessWidget {
  final FolderOverlapCheckResult result;
  final bool isSending;
  final String? serverErrorMessage;

  const CycleOverlapBanner({
    super.key,
    required this.result,
    required this.isSending,
    this.serverErrorMessage,
  });

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    final t = context.orc;
    if (serverErrorMessage != null && serverErrorMessage!.trim().isNotEmpty) {
      return OrcCard(
        key: const Key('cycle_overlap_error_card'),
        tone: OrcCardTone.error,
        margin: const EdgeInsets.only(top: 10),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const Padding(
              padding: EdgeInsets.only(top: 4),
              child: OrcStatusLed(color: OrcLedColor.red, size: 9),
            ),
            const SizedBox(width: 10),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    l10n.cycleLoopBlockedTitle,
                    style: TextStyle(
                      fontWeight: FontWeight.w700,
                      fontSize: 13,
                      color: t.statusRed,
                    ),
                  ),
                  const SizedBox(height: 3),
                  Text(
                    serverErrorMessage!,
                    style: TextStyle(
                      fontSize: 12.5,
                      color: t.textPrimary,
                      height: 1.35,
                    ),
                  ),
                ],
              ),
            ),
          ],
        ),
      );
    }

    if (result.isBlockingConflict) {
      final peer = result.otherPeerName ?? l10n.commonOtherDevice;
      final syncLabel = result.conflictingSyncLabel ?? l10n.cycleAnotherSync;
      final message = isSending
          ? l10n.cycleLoopSendingBody(syncLabel, peer)
          : l10n.cycleLoopReceivingBody(syncLabel, peer);
      return OrcCard(
        key: const Key('cycle_overlap_error_card'),
        tone: OrcCardTone.error,
        margin: const EdgeInsets.only(top: 10),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const Padding(
              padding: EdgeInsets.only(top: 4),
              child: OrcStatusLed(color: OrcLedColor.red, size: 9),
            ),
            const SizedBox(width: 10),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    l10n.cycleLoopBlockedTitle,
                    style: TextStyle(
                      fontWeight: FontWeight.w700,
                      fontSize: 13,
                      color: t.statusRed,
                    ),
                  ),
                  const SizedBox(height: 3),
                  Text(
                    message,
                    style: TextStyle(
                      fontSize: 12.5,
                      color: t.textPrimary,
                      height: 1.35,
                    ),
                  ),
                ],
              ),
            ),
          ],
        ),
      );
    }

    if (result.isCrossPeerRelay) {
      final peer = result.otherPeerName ?? l10n.cycleAnotherDevice;
      final syncLabel = result.conflictingSyncLabel ?? l10n.cycleAnotherSync;
      return OrcCard(
        key: const Key('cross_peer_relay_info_card'),
        tone: OrcCardTone.incoming,
        margin: const EdgeInsets.only(top: 10),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Padding(
              padding: const EdgeInsets.only(top: 2),
              child: Icon(Icons.alt_route, size: 17, color: t.amberText),
            ),
            const SizedBox(width: 10),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    l10n.cycleRelayTitle,
                    style: TextStyle(
                      fontWeight: FontWeight.w700,
                      fontSize: 13,
                      color: t.amberText,
                    ),
                  ),
                  const SizedBox(height: 2),
                  Text(
                    l10n.cycleRelayBody(syncLabel, peer),
                    style: TextStyle(
                      fontSize: 12,
                      color: t.textSecondary,
                      height: 1.35,
                    ),
                  ),
                ],
              ),
            ),
          ],
        ),
      );
    }

    return const SizedBox.shrink();
  }
}
