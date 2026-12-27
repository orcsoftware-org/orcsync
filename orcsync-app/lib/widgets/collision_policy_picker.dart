import 'package:material_ui/material_ui.dart';

import '../l10n/l10n.dart';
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

  static String shortLabelFor(
    CollisionPolicyDto policy, {
    AppLocalizations? l10n,
  }) {
    final strings = l10n ?? resolveAppLocalizations(null);
    return switch (policy) {
      CollisionPolicyDto.addTimestamp => strings.collisionAddTitle,
      CollisionPolicyDto.renameAndReplace => strings.collisionRenameTitle,
      CollisionPolicyDto.replace => strings.collisionReplaceTitle,
    };
  }

  static String previewLineFor(
    CollisionPolicyDto policy, {
    String filename = 'photo.jpg',
    AppLocalizations? l10n,
  }) {
    final strings = l10n ?? resolveAppLocalizations(null);
    final dot = filename.lastIndexOf('.');
    final stem = dot > 0 ? filename.substring(0, dot) : filename;
    final ext = dot > 0 ? filename.substring(dot) : '';
    final stamped = '${stem}_20261201140512$ext';
    return switch (policy) {
      CollisionPolicyDto.addTimestamp =>
        strings.collisionPreviewAdd(filename, stamped),
      CollisionPolicyDto.renameAndReplace =>
        strings.collisionPreviewRename(filename, stamped),
      CollisionPolicyDto.replace =>
        strings.collisionPreviewReplace(filename),
    };
  }

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    final t = context.orc;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          l10n.collisionSectionTitle,
          style: TextStyle(
            fontWeight: FontWeight.w700,
            fontSize: compact ? 13 : 14,
            color: t.textPrimary,
          ),
        ),
        const SizedBox(height: 4),
        Text(
          l10n.collisionSectionSubtitle,
          style: TextStyle(fontSize: 12, color: t.textSecondary),
        ),
        const SizedBox(height: 10),
        _optionTile(
          context,
          key: const Key('collision_policy_replace'),
          policy: CollisionPolicyDto.replace,
          title: l10n.collisionReplaceTitle,
          subtitle: l10n.collisionReplaceSubtitle,
        ),
        const SizedBox(height: 8),
        _optionTile(
          context,
          key: const Key('collision_policy_rename_and_replace'),
          policy: CollisionPolicyDto.renameAndReplace,
          title: l10n.collisionRenameTitle,
          subtitle: l10n.collisionRenameSubtitle,
        ),
        const SizedBox(height: 8),
        _optionTile(
          context,
          key: const Key('collision_policy_add_timestamp'),
          policy: CollisionPolicyDto.addTimestamp,
          title: l10n.collisionAddTitle,
          subtitle: l10n.collisionAddSubtitle,
        ),
        const SizedBox(height: 10),
        OrcWell(
          child: Row(
            children: [
              Icon(Icons.visibility_outlined, size: 14, color: t.amberText),
              const SizedBox(width: 8),
              Expanded(
                child: Text(
                  previewLineFor(value, filename: sampleFilename, l10n: l10n),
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
