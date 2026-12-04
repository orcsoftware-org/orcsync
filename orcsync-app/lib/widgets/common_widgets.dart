import 'package:material_ui/material_ui.dart';

import '../models/orcsync_models.dart';
import '../models/pairing_invite_codec.dart';

class StatusPill extends StatelessWidget {
  final String label;
  final Color color;
  final IconData? icon;

  const StatusPill({
    super.key,
    required this.label,
    required this.color,
    this.icon,
  });

  factory StatusPill.forPeerReachability(PeerReachabilityState state) {
    switch (state) {
      case PeerReachabilityState.directLink:
        return const StatusPill(
          label: 'Direct Link',
          color: Color(0xFF4F46E5),
          icon: Icons.wifi_tethering,
        );
      case PeerReachabilityState.onlineWifi:
        return const StatusPill(
          label: 'Online',
          color: Color(0xFF0F766E),
          icon: Icons.wifi,
        );
      case PeerReachabilityState.checking:
        return const StatusPill(
          label: 'Checking…',
          color: Color(0xFF0284C7),
          icon: Icons.sync,
        );
      case PeerReachabilityState.offline:
        return const StatusPill(
          label: 'Offline',
          color: Color(0xFF64748B),
          icon: Icons.wifi_off,
        );
      case PeerReachabilityState.revoked:
        return const StatusPill(
          label: 'Revoked',
          color: Color(0xFFDC2626),
          icon: Icons.block,
        );
    }
  }

  factory StatusPill.forContractState(String state, {bool readyToActivate = false}) {
    if (state == 'proposed' && readyToActivate) {
      return const StatusPill(
        label: 'Ready to Activate',
        color: Color(0xFF0284C7),
        icon: Icons.verified_outlined,
      );
    }
    switch (state) {
      case 'active':
        return const StatusPill(
          label: 'Active',
          color: Color(0xFF0F766E),
          icon: Icons.check_circle_outline,
        );
      case 'proposed':
        return const StatusPill(
          label: 'Pending Approval',
          color: Color(0xFFD97706),
          icon: Icons.hourglass_top_rounded,
        );
      case 'needs_confirmation':
        return const StatusPill(
          label: 'Needs Confirmation',
          color: Color(0xFF0284C7),
          icon: Icons.rule_outlined,
        );
      case 'expired':
        return const StatusPill(
          label: 'Expired',
          color: Color(0xFF64748B),
          icon: Icons.timer_off_outlined,
        );
      case 'target_approved':
        return const StatusPill(
          label: 'Approved',
          color: Color(0xFF0284C7),
          icon: Icons.check,
        );
      case 'paused':
        return const StatusPill(
          label: 'Paused',
          color: Color(0xFF64748B),
          icon: Icons.pause_circle_outline,
        );
      case 'rejected':
        return const StatusPill(
          label: 'Declined',
          color: Color(0xFFDC2626),
          icon: Icons.cancel_outlined,
        );
      case 'revoked':
        return const StatusPill(
          label: 'Stopped',
          color: Color(0xFFDC2626),
          icon: Icons.stop_circle_outlined,
        );
      default:
        return StatusPill(label: state, color: const Color(0xFF64748B));
    }
  }

  factory StatusPill.forMigrationState(String syncState) {
    switch (syncState) {
      case 'in_sync':
        return const StatusPill(
          label: 'In Sync',
          color: Color(0xFF0F766E),
          icon: Icons.check_circle_outline,
        );
      case 'validating':
        return const StatusPill(
          label: 'Checking Files',
          color: Color(0xFF0284C7),
          icon: Icons.manage_search_outlined,
        );
      case 'out_of_sync':
        return const StatusPill(
          label: 'Out of Sync',
          color: Color(0xFFD97706),
          icon: Icons.folder_off_outlined,
        );
      case 'migrating':
        return const StatusPill(
          label: 'Moving Files',
          color: Color(0xFF0284C7),
          icon: Icons.drive_file_move_outlined,
        );
      case 'completed_with_missing':
        return const StatusPill(
          label: 'Some Files Missing',
          color: Color(0xFFD97706),
          icon: Icons.warning_amber_rounded,
        );
      case 'cancelled':
        return const StatusPill(
          label: 'Move Cancelled',
          color: Color(0xFF64748B),
          icon: Icons.cancel_outlined,
        );
      case 'failed':
        return const StatusPill(
          label: 'Move Failed',
          color: Color(0xFFDC2626),
          icon: Icons.error_outline,
        );
      default:
        return StatusPill(label: syncState, color: const Color(0xFF64748B));
    }
  }

  @override
  Widget build(BuildContext context) {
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
            label,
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
  final String label;

  const VerificationCodeBox({
    super.key,
    required this.fullFingerprintHex,
    this.label = 'Verification Code',
  });

  @override
  State<VerificationCodeBox> createState() => _VerificationCodeBoxState();
}

class _VerificationCodeBoxState extends State<VerificationCodeBox> {
  bool _showFull = false;

  @override
  Widget build(BuildContext context) {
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
              widget.label,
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
                'Tap to show full fingerprint',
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
        builder: (ctx, setDialogState) => AlertDialog(
          title: const Text('Custom Max File Size'),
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
                        labelText: 'Size ($unit)',
                        hintText: unit == 'GB' ? 'e.g. 25' : 'e.g. 750',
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
              child: const Text('Cancel'),
            ),
            FilledButton(
              onPressed: () {
                final parsed = double.tryParse(ctrl.text.trim());
                if (parsed == null || parsed <= 0) return;
                final multiplier = unit == 'GB' ? 1024 * 1024 * 1024 : 1024 * 1024;
                final bytes = (parsed * multiplier).round();
                if (bytes > 0) Navigator.of(ctx).pop(bytes);
              },
              child: const Text('Apply'),
            ),
          ],
        ),
      ),
    );
    if (result != null) {
      onChanged(result);
    }
  }

  @override
  Widget build(BuildContext context) {
    return Wrap(
      spacing: 8,
      runSpacing: 8,
      children: [
        for (final opt in kStandardFileSizeLimitOptions)
          ChoiceChip(
            label: Text(opt.label),
            selected: valueBytes == opt.bytes,
            onSelected: (_) => onChanged(opt.bytes),
          ),
        ChoiceChip(
          label: Text(
            !_isStandard && valueBytes != null
                ? 'Custom (${_formatSizeShort(valueBytes!)})'
                : 'Custom…',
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

String formatRelativeTimestamp(String? iso) {
  if (iso == null || iso.trim().isEmpty) return 'Never synced yet';
  final parsed = DateTime.tryParse(iso)?.toLocal();
  if (parsed == null) return iso;
  final diff = DateTime.now().difference(parsed);
  if (diff.inSeconds < 60) return 'Just now';
  if (diff.inMinutes < 60) return '${diff.inMinutes}m ago';
  if (diff.inHours < 24) return '${diff.inHours}h ago';
  if (diff.inDays < 7) return '${diff.inDays}d ago';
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

