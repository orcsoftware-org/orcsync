import 'package:material_ui/material_ui.dart';

import '../l10n/l10n.dart';
import '../models/orcsync_models.dart';
import '../theme/orcsync_theme.dart';
import '../utils/folder_display_utils.dart';

class PresetIconOption {
  final String key;
  final String label;
  final IconData icon;

  const PresetIconOption(this.key, this.label, this.icon);

  String localizedLabel(AppLocalizations l10n) =>
      labelForPresetIconKey(key, l10n, fallback: label);
}

String labelForPresetIconKey(
  String key,
  AppLocalizations l10n, {
  String? fallback,
}) {
  return switch (key) {
    'folder_copy' => l10n.iconLabelFolders,
    'calendar_month' => l10n.iconLabelCalendar,
    'perm_media' => l10n.iconLabelMedia,
    'group' => l10n.iconLabelPeople,
    'photo_camera' => l10n.iconLabelCamera,
    'movie' => l10n.iconLabelVideo,
    'audiotrack' => l10n.iconLabelAudio,
    'description' => l10n.iconLabelDocuments,
    'inventory_2' => l10n.iconLabelStorage,
    'star' => l10n.iconLabelFavorite,
    'home' => l10n.iconLabelHome,
    'work' => l10n.iconLabelWork,
    'favorite' => l10n.iconLabelFamily,
    'sd_storage' => l10n.iconLabelDrive,
    _ => fallback ?? l10n.iconLabelFolders,
  };
}

const List<PresetIconOption> kPresetIconOptions = [
  PresetIconOption('folder_copy', 'Folders', Icons.folder_copy_outlined),
  PresetIconOption('calendar_month', 'Calendar', Icons.calendar_month_outlined),
  PresetIconOption('perm_media', 'Media', Icons.perm_media_outlined),
  PresetIconOption('group', 'People', Icons.group_outlined),
  PresetIconOption('photo_camera', 'Camera', Icons.photo_camera_outlined),
  PresetIconOption('movie', 'Video', Icons.movie_outlined),
  PresetIconOption('audiotrack', 'Audio', Icons.audiotrack_outlined),
  PresetIconOption('description', 'Documents', Icons.description_outlined),
  PresetIconOption('inventory_2', 'Storage', Icons.inventory_2_outlined),
  PresetIconOption('star', 'Favorite', Icons.star_outline),
  PresetIconOption('home', 'Home', Icons.home_outlined),
  PresetIconOption('work', 'Work', Icons.work_outline),
  PresetIconOption('favorite', 'Family', Icons.favorite_outline),
  PresetIconOption('sd_storage', 'Drive', Icons.sd_storage_outlined),
];

IconData iconForPresetKey(String key) {
  for (final opt in kPresetIconOptions) {
    if (opt.key == key) return opt.icon;
  }
  return Icons.folder_copy_outlined;
}

/// Selectable full-width list row representing an Organization Preset.
///
/// Mirrors the readable list layout in Settings → Organization Layouts
/// (`PresetsManagementScreen`) with Tactile v3 selection styling matching
/// `CollisionPolicyPicker`.
class PresetIconCard extends StatelessWidget {
  final OrganizationPresetRecordDto preset;
  final bool selected;
  final VoidCallback onTap;

  const PresetIconCard({
    super.key,
    required this.preset,
    required this.selected,
    required this.onTap,
  });

  static String _shortFolderLabel(String rawPath) {
    final segments = extractDisplaySegments(rawPath);
    if (segments.isNotEmpty) return segments.last;
    return rawPath.trim();
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final t = context.orc;
    final borderColor = selected
        ? (t.isDark ? t.oliveBorder : t.oliveLip)
        : t.borderSubtle;
    final bgColor = selected ? t.oliveTint : t.wellBg;
    final defaultDest = preset.defaultDestinationRoot?.trim() ?? '';

    final radius = BorderRadius.circular(10);
    return Semantics(
      selected: selected,
      child: AnimatedContainer(
        duration: const Duration(milliseconds: 140),
        decoration: BoxDecoration(
          color: bgColor,
          borderRadius: radius,
          border: Border.all(
            color: borderColor,
            width: selected ? 2.0 : 1.0,
          ),
        ),
        child: ClipRRect(
          borderRadius: radius,
          child: Material(
            type: MaterialType.transparency,
            child: InkWell(
              key: Key('preset_card_${preset.presetId}'),
              onTap: onTap,
              borderRadius: radius,
              child: ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 48),
                child: Padding(
                  padding: EdgeInsets.symmetric(
                    horizontal: selected ? 11 : 12,
                    vertical: selected ? 9 : 10,
                  ),
                  child: Row(
                    crossAxisAlignment: CrossAxisAlignment.center,
                    children: [
                      CircleAvatar(
                        radius: 19,
                        backgroundColor: selected
                            ? (t.isDark ? t.oliveMid : t.oliveTop)
                            : scheme.primaryContainer,
                        child: Icon(
                          iconForPresetKey(preset.iconKey),
                          size: 19,
                          color: selected
                              ? t.oliveOn
                              : scheme.onPrimaryContainer,
                        ),
                      ),
                      const SizedBox(width: 12),
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            Text(
                              preset.name,
                              style: TextStyle(
                                fontWeight: selected
                                    ? FontWeight.w700
                                    : FontWeight.w600,
                                fontSize: 13.5,
                                color: t.textPrimary,
                              ),
                            ),
                            if (preset.subtitle.isNotEmpty) ...[
                              const SizedBox(height: 2),
                              Text(
                                preset.subtitle,
                                style: TextStyle(
                                  fontSize: 12,
                                  color: t.textSecondary,
                                  height: 1.3,
                                ),
                              ),
                            ],
                            const SizedBox(height: 2),
                            Text(
                              preset.template,
                              maxLines: 2,
                              overflow: TextOverflow.ellipsis,
                              style: OrcTypography.mono(
                                fontSize: 11.5,
                                color: selected
                                    ? t.oliveText
                                    : t.textSecondary,
                              ),
                            ),
                            if (defaultDest.isNotEmpty) ...[
                              const SizedBox(height: 4),
                              Row(
                                children: [
                                  Icon(
                                    Icons.folder_outlined,
                                    size: 13,
                                    color: selected
                                        ? t.oliveText
                                        : t.textSecondary,
                                  ),
                                  const SizedBox(width: 4),
                                  Expanded(
                                    child: Text(
                                      _shortFolderLabel(defaultDest),
                                      maxLines: 1,
                                      overflow: TextOverflow.ellipsis,
                                      style: TextStyle(
                                        fontSize: 11.5,
                                        color: selected
                                            ? t.oliveText
                                            : t.textSecondary,
                                      ),
                                    ),
                                  ),
                                ],
                              ),
                            ],
                          ],
                        ),
                      ),
                      const SizedBox(width: 8),
                      Icon(
                        selected
                            ? Icons.radio_button_checked
                            : Icons.radio_button_unchecked,
                        size: 18,
                        color: selected ? t.oliveText : t.textMuted,
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Quick-insert token pills for routing v2 templates (including peer & sync variables).
class TemplateTokenPills extends StatelessWidget {
  final ValueChanged<String> onInsertToken;

  const TemplateTokenPills({
    super.key,
    required this.onInsertToken,
  });

  static List<(String, String)> _groupsFor(AppLocalizations l10n) => [
        ('{category}', l10n.tokenTipCategory),
        ('{yyyy}', l10n.tokenTipYear),
        ('{mm}', l10n.tokenTipMonth),
        ('{dd}', l10n.tokenTipDay),
        ('{yyyy_mm}', l10n.tokenTipYearMonth),
        ('{rel_dir}', l10n.tokenTipRelDir),
        ('{filename}', l10n.tokenTipFilename),
        ('{stem}', l10n.tokenTipStem),
        ('{ext}', l10n.tokenTipExt),
        ('{peer_name}', l10n.tokenTipPeerName),
        ('{peer_id}', l10n.tokenTipPeerId),
        ('{sync_name}', l10n.tokenTipSyncName),
        ('{sync_id}', l10n.tokenTipSyncId),
        ('{digest8}', l10n.tokenTipDigest),
      ];

  @override
  Widget build(BuildContext context) {
    final groups = _groupsFor(context.l10n);
    return Wrap(
      spacing: 6,
      runSpacing: 6,
      children: [
        for (final item in groups)
          ActionChip(
            tooltip: item.$2,
            label: Text(
              item.$1,
              style: const TextStyle(fontFamily: 'monospace', fontSize: 12),
            ),
            visualDensity: VisualDensity.compact,
            onPressed: () => onInsertToken(item.$1),
          ),
      ],
    );
  }
}
