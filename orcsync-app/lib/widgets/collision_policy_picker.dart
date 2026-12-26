import 'package:material_ui/material_ui.dart';

import '../models/orcsync_models.dart';
import '../theme/orcsync_theme.dart';
import 'tactile/tactile_widgets.dart';

/// 3-option ADR-0006 D1 file collision policy picker with live single-line filename preview.
class CollisionPolicyPicker extends StatelessWidget {
  final CollisionPolicyDto value;
  final ValueChanged<CollisionPolicyDto> onChanged;
  final String sampleFilename;
  final bool compact;

  const CollisionPolicyPicker({
    super.key,
    required this.value,
    required this.onChanged,
    this.sampleFilename = 'photo.jpg',
    this.compact = false,
  });

  static String shortLabelFor(CollisionPolicyDto policy) => switch (policy) {
        CollisionPolicyDto.addTimestamp => 'Keep both (timestamp new)',
        CollisionPolicyDto.renameAndReplace =>
          'Keep latest & timestamp previous',
        CollisionPolicyDto.replace => 'Replace existing file',
      };

  static String previewLineFor(
    CollisionPolicyDto policy, {
    String filename = 'photo.jpg',
  }) {
    final dot = filename.lastIndexOf('.');
    final stem = dot > 0 ? filename.substring(0, dot) : filename;
    final ext = dot > 0 ? filename.substring(dot) : '';
    final stamped = '${stem}_20261201140512$ext';
    return switch (policy) {
      CollisionPolicyDto.addTimestamp =>
        'Existing: $filename  •  New saved as: $stamped',
      CollisionPolicyDto.renameAndReplace =>
        'Latest: $filename  •  Previous moved to: $stamped',
      CollisionPolicyDto.replace =>
        'Latest overwrites synced copy at: $filename',
    };
  }

  @override
  Widget build(BuildContext context) {
    final t = context.orc;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          'Same-Name File Updates',
          style: TextStyle(
            fontWeight: FontWeight.w700,
            fontSize: compact ? 13 : 14,
            color: t.textPrimary,
          ),
        ),
        const SizedBox(height: 4),
        Text(
          'Choose how updated files with the same name are saved on this device.',
          style: TextStyle(fontSize: 12, color: t.textSecondary),
        ),
        const SizedBox(height: 10),
        _optionTile(
          context,
          key: const Key('collision_policy_replace'),
          policy: CollisionPolicyDto.replace,
          title: 'Replace existing file',
          subtitle: 'Default • Overwrites the previous synced copy (unrelated or locally edited files are never overwritten)',
        ),
        const SizedBox(height: 8),
        _optionTile(
          context,
          key: const Key('collision_policy_rename_and_replace'),
          policy: CollisionPolicyDto.renameAndReplace,
          title: 'Keep latest & timestamp previous',
          subtitle: 'Latest always uses the original name; previous copy gets timestamped',
        ),
        const SizedBox(height: 8),
        _optionTile(
          context,
          key: const Key('collision_policy_add_timestamp'),
          policy: CollisionPolicyDto.addTimestamp,
          title: 'Keep both (timestamp new)',
          subtitle: 'Keeps existing file untouched; new copy gets _YYYYMMDDHHMMSS',
        ),
        const SizedBox(height: 10),
        OrcWell(
          child: Row(
            children: [
              Icon(Icons.visibility_outlined, size: 14, color: t.amberText),
              const SizedBox(width: 8),
              Expanded(
                child: Text(
                  previewLineFor(value, filename: sampleFilename),
                  key: const Key('collision_policy_preview'),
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
    );
  }

  Widget _optionTile(
    BuildContext context, {
    required Key key,
    required CollisionPolicyDto policy,
    required String title,
    required String subtitle,
  }) {
    final t = context.orc;
    final selected = value == policy;
    final radius = BorderRadius.circular(10);
    return DecoratedBox(
      decoration: BoxDecoration(
        color: selected ? t.oliveTint : t.wellBg,
        borderRadius: radius,
        border: Border.all(
          color: selected ? t.oliveBorder : t.borderSubtle,
          width: selected ? 1.5 : 1,
        ),
      ),
      child: ClipRRect(
        borderRadius: radius,
        child: Material(
          type: MaterialType.transparency,
          child: InkWell(
            key: key,
            onTap: () => onChanged(policy),
            borderRadius: radius,
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Padding(
                    padding: const EdgeInsets.only(top: 2),
                    child: Icon(
                      selected
                          ? Icons.radio_button_checked
                          : Icons.radio_button_unchecked,
                      size: 18,
                      color: selected ? t.oliveText : t.textMuted,
                    ),
                  ),
                  const SizedBox(width: 10),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          title,
                          style: TextStyle(
                            fontWeight: FontWeight.w600,
                            fontSize: 13,
                            color: t.textPrimary,
                          ),
                        ),
                        const SizedBox(height: 2),
                        Text(
                          subtitle,
                          style: TextStyle(
                            fontSize: 11.5,
                            color: t.textSecondary,
                            height: 1.3,
                          ),
                        ),
                      ],
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
