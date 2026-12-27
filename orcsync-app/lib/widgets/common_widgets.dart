import 'package:material_ui/material_ui.dart';

import '../l10n/l10n.dart';
import '../models/orcsync_models.dart';
import '../models/pairing_invite_codec.dart';

class StatusPill extends StatelessWidget {
  final String label;
  final String Function(AppLocalizations)? _labelBuilder;
  final Color color;
  final IconData? icon;

  const StatusPill({
    super.key,
    required this.label,
    required this.color,
    this.icon,
  }) : _labelBuilder = null;

  const StatusPill._localized(
    this._labelBuilder, {
    required this.color,
    this.icon,
  }) : label = '';

  factory StatusPill.forPeerReachability(PeerReachabilityState state) {
    switch (state) {
      case PeerReachabilityState.directLink:
        return StatusPill._localized(
          (l10n) => l10n.commonDirectLink,
          color: const Color(0xFF4F46E5),
          icon: Icons.wifi_tethering,
        );
      case PeerReachabilityState.onlineWifi:
        return StatusPill._localized(
          (l10n) => l10n.statusOnline,
          color: const Color(0xFF0F766E),
          icon: Icons.wifi,
        );
      case PeerReachabilityState.checking:
        return StatusPill._localized(
          (l10n) => l10n.statusChecking,
          color: const Color(0xFF0284C7),
          icon: Icons.sync,
        );
      case PeerReachabilityState.offline:
        return StatusPill._localized(
          (l10n) => l10n.statusOffline,
          color: const Color(0xFF64748B),
          icon: Icons.wifi_off,
        );
      case PeerReachabilityState.revoked:
        return StatusPill._localized(
          (l10n) => l10n.statusRevoked,
          color: const Color(0xFFDC2626),
          icon: Icons.block,
        );
    }
  }

  factory StatusPill.forContractState(String state, {bool isExpired = false}) {
    if (state == 'proposed' && isExpired) {
      return StatusPill._localized(
        (l10n) => l10n.statusExpired,
        color: const Color(0xFF64748B),
        icon: Icons.timer_off_outlined,
      );
    }
    switch (state) {
      case 'active':
        return StatusPill._localized(
          (l10n) => l10n.statusActive,
          color: const Color(0xFF0F766E),
          icon: Icons.check_circle_outline,
        );
      case 'proposed':
        return StatusPill._localized(
          (l10n) => l10n.statusPendingApproval,
          color: const Color(0xFFD97706),
          icon: Icons.hourglass_top_rounded,
        );
      case 'paused':
        return StatusPill._localized(
          (l10n) => l10n.statusPaused,
          color: const Color(0xFF64748B),
          icon: Icons.pause_circle_outline,
        );
      case 'rejected':
        return StatusPill._localized(
          (l10n) => l10n.statusDeclined,
          color: const Color(0xFFDC2626),
          icon: Icons.cancel_outlined,
        );
      case 'revoked':
        return StatusPill._localized(
          (l10n) => l10n.statusStopped,
          color: const Color(0xFFDC2626),
          icon: Icons.stop_circle_outlined,
        );
      case 'completed':
        return StatusPill._localized(
          (l10n) => l10n.statusCompleted,
          color: const Color(0xFF0F766E),
          icon: Icons.task_alt,
        );
      default:
        return StatusPill._localized(
          (l10n) => l10n.statusUnknown,
          color: const Color(0xFF64748B),
        );
    }
  }

  factory StatusPill.forMigrationState(String syncState) {
    switch (syncState) {
      case 'in_sync':
        return StatusPill._localized(
          (l10n) => l10n.statusInSync,
          color: const Color(0xFF0F766E),
          icon: Icons.check_circle_outline,
        );
      case 'validating':
        return StatusPill._localized(
          (l10n) => l10n.statusCheckingFiles,
          color: const Color(0xFF0284C7),
          icon: Icons.manage_search_outlined,
        );
      case 'out_of_sync':
        return StatusPill._localized(
          (l10n) => l10n.statusOutOfSync,
          color: const Color(0xFFD97706),
          icon: Icons.folder_off_outlined,
        );
      case 'migrating':
        return StatusPill._localized(
          (l10n) => l10n.statusMovingFiles,
          color: const Color(0xFF0284C7),
          icon: Icons.drive_file_move_outlined,
        );
      case 'completed':
        return StatusPill._localized(
          (l10n) => l10n.statusCompleted,
          color: const Color(0xFF0F766E),
          icon: Icons.check_circle_outline,
        );
      case 'completed_with_missing':
        return StatusPill._localized(
          (l10n) => l10n.statusFilesMissing,
          color: const Color(0xFFD97706),
          icon: Icons.warning_amber_rounded,
        );
      case 'cancelled':
        return StatusPill._localized(
          (l10n) => l10n.statusMoveCancelled,
          color: const Color(0xFF64748B),
          icon: Icons.cancel_outlined,
        );
      case 'failed':
        return StatusPill._localized(
          (l10n) => l10n.statusMoveFailed,
          color: const Color(0xFFDC2626),
          icon: Icons.error_outline,
        );
      default:
        return StatusPill._localized(
          (l10n) => l10n.statusUnknown,
          color: const Color(0xFF64748B),
        );
    }
  }

  @override
  Widget build(BuildContext context) {
    final resolvedLabel =
        _labelBuilder != null ? _labelBuilder(context.l10n) : label;
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
      decoration: BoxDecoration(
        color: color.withValues(alpha: 0.12),
        borderRadius: BorderRadius.circular(999),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (icon != null) ...[
            Icon(icon, size: 14, color: color),
            const SizedBox(width: 4),
          ],
          Text(
            resolvedLabel,
            style: TextStyle(
              color: color,
              fontSize: 12,
              fontWeight: FontWeight.w600,
            ),
          ),
        ],
      ),
    );
  }
}

class EmptyStateView extends StatelessWidget {
  final IconData icon;
  final String title;
  final String subtitle;
  final String? actionLabel;
  final VoidCallback? onAction;

  const EmptyStateView({
    super.key,
    required this.icon,
    required this.title,
    required this.subtitle,
    this.actionLabel,
    this.onAction,
  });

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Center(
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 28, vertical: 48),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Container(
              width: 64,
              height: 64,
              decoration: BoxDecoration(
                color: scheme.primaryContainer.withValues(alpha: 0.5),
                shape: BoxShape.circle,
              ),
              child: Icon(icon, size: 32, color: scheme.primary),
            ),
            const SizedBox(height: 16),
            Text(
              title,
              textAlign: TextAlign.center,
              style: Theme.of(context).textTheme.titleMedium?.copyWith(
                    fontWeight: FontWeight.w600,
                  ),
            ),
            const SizedBox(height: 6),
            Text(
              subtitle,
              textAlign: TextAlign.center,
              style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                    color: scheme.onSurfaceVariant,
                  ),
            ),
            if (actionLabel != null && onAction != null) ...[
              const SizedBox(height: 20),
              FilledButton(
                onPressed: onAction,
                child: Text(actionLabel!),
              ),
            ],
          ],
        ),
      ),
    );
  }
}

class VerificationCodeBox extends StatefulWidget {
  final String fullFingerprintHex;
  final String? label;

  const VerificationCodeBox({
    super.key,
    required this.fullFingerprintHex,
    this.label,
  });

  @override
  State<VerificationCodeBox> createState() => _VerificationCodeBoxState();
}

class _VerificationCodeBoxState extends State<VerificationCodeBox> {
  bool _showFull = false;

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    final scheme = Theme.of(context).colorScheme;
    final shortCode = PairingInviteCodec.formatVerificationCode(widget.fullFingerprintHex);

    return InkWell(
      onTap: () => setState(() => _showFull = !_showFull),
      borderRadius: BorderRadius.circular(12),
      child: Container(
        width: double.infinity,
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
        decoration: BoxDecoration(
          color: scheme.surfaceContainerHighest.withValues(alpha: 0.6),
          borderRadius: BorderRadius.circular(12),
          border: Border.all(color: scheme.outlineVariant),
        ),
        child: Column(
          children: [
            Text(
              widget.label ?? l10n.securityCodeLabel,
              style: Theme.of(context).textTheme.labelMedium?.copyWith(
                    color: scheme.onSurfaceVariant,
                  ),
            ),
            const SizedBox(height: 4),
            SelectableText(
              shortCode,
              textAlign: TextAlign.center,
              style: Theme.of(context).textTheme.titleLarge?.copyWith(
                    fontFamily: 'monospace',
                    fontWeight: FontWeight.w700,
                    letterSpacing: 1.5,
                  ),
            ),
            if (_showFull) ...[
              const SizedBox(height: 8),
              SelectableText(
                widget.fullFingerprintHex,
                textAlign: TextAlign.center,
                style: Theme.of(context).textTheme.bodySmall?.copyWith(
                      fontFamily: 'monospace',
                      color: scheme.onSurfaceVariant,
                    ),
              ),
            ] else ...[
              const SizedBox(height: 2),
              Text(
                l10n.securityCodeTapFull,
                style: Theme.of(context).textTheme.labelSmall?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
              ),
            ],
          ],
        ),
      ),
    );
  }
}

void showAppSnack(
  BuildContext context,
  String message, {
  bool isError = false,
  String? actionLabel,
  VoidCallback? onAction,
}) {
  if (!context.mounted) return;
  ScaffoldMessenger.of(context)
    ..hideCurrentSnackBar()
    ..showSnackBar(
      SnackBar(
        content: Text(message),
        behavior: SnackBarBehavior.floating,
        backgroundColor: isError ? Theme.of(context).colorScheme.error : null,
        action: actionLabel != null && onAction != null
            ? SnackBarAction(
                label: actionLabel,
                onPressed: onAction,
              )
            : null,
      ),
    );
}

class FileSizeLimitOption {
  final String label;
  final int? bytes; // null = Unlimited

  const FileSizeLimitOption(this.label, this.bytes);
}

const List<FileSizeLimitOption> kStandardFileSizeLimitOptions = [
  FileSizeLimitOption('Unlimited', null),
  FileSizeLimitOption('500 MB', 500 * 1024 * 1024),
  FileSizeLimitOption('2 GB', 2 * 1024 * 1024 * 1024),
  FileSizeLimitOption('10 GB', 10 * 1024 * 1024 * 1024),
  FileSizeLimitOption('50 GB', 50 * 1024 * 1024 * 1024),
  FileSizeLimitOption('100 GB', 100 * 1024 * 1024 * 1024),
];

/// Reusable selector for file size limits supporting Unlimited, 500 MB .. 100 GB, and custom MB/GB input.
class FileSizeLimitPicker extends StatelessWidget {
  final int? valueBytes;
  final ValueChanged<int?> onChanged;

  const FileSizeLimitPicker({
    super.key,
    required this.valueBytes,
    required this.onChanged,
  });

  bool get _isStandard =>
      kStandardFileSizeLimitOptions.any((o) => o.bytes == valueBytes);

  Future<void> _openCustomDialog(BuildContext context) async {
    final initialGb = valueBytes != null && valueBytes! >= 1024 * 1024 * 1024
        ? (valueBytes! / (1024 * 1024 * 1024)).toStringAsFixed(0)
        : '';
    final initialMb = valueBytes != null && valueBytes! < 1024 * 1024 * 1024
        ? (valueBytes! / (1024 * 1024)).toStringAsFixed(0)
        : '';
    var unit = valueBytes != null && valueBytes! < 1024 * 1024 * 1024 ? 'MB' : 'GB';
    final ctrl = TextEditingController(text: unit == 'GB' ? initialGb : initialMb);

    final result = await showDialog<int?>(
      context: context,
      builder: (ctx) => StatefulBuilder(
        builder: (ctx, setDialogState) {
          final l10n = ctx.l10n;
          return AlertDialog(
            title: Text(l10n.sizeLimitCustomTitle),
            content: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Row(
                  children: [
                    Expanded(
                      child: TextField(
                        controller: ctrl,
                        autofocus: true,
                        keyboardType: const TextInputType.numberWithOptions(decimal: true),
                        decoration: InputDecoration(
                          labelText: l10n.sizeLimitInputLabel(unit),
                          hintText: unit == 'GB' ? l10n.sizeLimitHintGb : l10n.sizeLimitHintMb,
                          border: const OutlineInputBorder(),
                        ),
                      ),
                    ),
                    const SizedBox(width: 10),
                    SegmentedButton<String>(
                      segments: const [
                        ButtonSegment(value: 'MB', label: Text('MB')),
                        ButtonSegment(value: 'GB', label: Text('GB')),
                      ],
                      selected: {unit},
                      onSelectionChanged: (s) => setDialogState(() => unit = s.first),
                    ),
                  ],
                ),
              ],
            ),
            actions: [
              TextButton(
                onPressed: () => Navigator.of(ctx).pop(),
                child: Text(l10n.commonCancel),
              ),
              FilledButton(
                onPressed: () {
                  final parsed = double.tryParse(ctrl.text.trim());
                  if (parsed == null || parsed <= 0) return;
                  final multiplier = unit == 'GB' ? 1024 * 1024 * 1024 : 1024 * 1024;
                  final bytes = (parsed * multiplier).round();
                  if (bytes > 0) Navigator.of(ctx).pop(bytes);
                },
                child: Text(l10n.commonApply),
              ),
            ],
          );
        },
      ),
    );
    if (result != null) {
      onChanged(result);
    }
  }

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    return Wrap(
      spacing: 8,
      runSpacing: 8,
      children: [
        for (final opt in kStandardFileSizeLimitOptions)
          ChoiceChip(
            label: Text(opt.bytes == null ? l10n.commonUnlimited : opt.label),
            selected: valueBytes == opt.bytes,
            onSelected: (_) => onChanged(opt.bytes),
          ),
        ChoiceChip(
          label: Text(
            !_isStandard && valueBytes != null
                ? l10n.sizeLimitCustomSelected(_formatSizeShort(valueBytes!))
                : l10n.commonCustomEllipsis,
          ),
          selected: !_isStandard && valueBytes != null,
          onSelected: (_) => _openCustomDialog(context),
        ),
      ],
    );
  }

  static String _formatSizeShort(int bytes) {
    if (bytes >= 1024 * 1024 * 1024) {
      final gb = bytes / (1024 * 1024 * 1024);
      return gb == gb.roundToDouble() ? '${gb.toInt()} GB' : '${gb.toStringAsFixed(1)} GB';
    }
    final mb = bytes / (1024 * 1024);
    return mb == mb.roundToDouble() ? '${mb.toInt()} MB' : '${mb.toStringAsFixed(1)} MB';
  }
}

String formatRelativeTimestamp(String? iso, {AppLocalizations? l10n}) {
  final strings = l10n ?? resolveAppLocalizations(null);
  if (iso == null || iso.trim().isEmpty) return strings.timeNeverSynced;
  final parsed = DateTime.tryParse(iso)?.toLocal();
  if (parsed == null) return iso;
  final diff = DateTime.now().difference(parsed);
  if (diff.inSeconds < 60) return strings.timeJustNow;
  if (diff.inMinutes < 60) return strings.timeMinutesAgo(diff.inMinutes);
  if (diff.inHours < 24) return strings.timeHoursAgo(diff.inHours);
  if (diff.inDays < 7) return strings.timeDaysAgo(diff.inDays);
  final y = parsed.year.toString().padLeft(4, '0');
  final m = parsed.month.toString().padLeft(2, '0');
  final d = parsed.day.toString().padLeft(2, '0');
  return '$y-$m-$d';
}

/// Returns bottom scroll padding that clears system navigation bars/gestures
/// (e.g. Android/Samsung lower panels) and optional floating action buttons.
double scrollBottomPadding(
  BuildContext context, {
  bool hasFab = false,
  double? minExtra,
}) {
  final base = minExtra ?? (hasFab ? 112.0 : 72.0);
  return base + MediaQuery.paddingOf(context).bottom;
}

