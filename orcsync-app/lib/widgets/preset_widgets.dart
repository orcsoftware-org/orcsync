import 'package:material_ui/material_ui.dart';

import '../l10n/l10n.dart';
import '../models/orcsync_models.dart';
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

/// Visual icon card representing an Organization Preset (Mockup A + Mockup B hybrid).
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
    final borderColor = selected ? scheme.primary : scheme.outlineVariant;
    final bgColor = selected
        ? scheme.primaryContainer.withValues(alpha: 0.45)
        : scheme.surface;
    final defaultDest = preset.defaultDestinationRoot?.trim() ?? '';

    final radius = BorderRadius.circular(14);
    return AnimatedContainer(
      duration: const Duration(milliseconds: 140),
      width: 148,
      decoration: BoxDecoration(
        color: bgColor,
        borderRadius: radius,
        border: Border.all(
          color: borderColor,
          width: selected ? 2 : 1,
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
            child: Padding(
              padding: const EdgeInsets.all(12),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisSize: MainAxisSize.min,
                children: [
                  Row(
                    children: [
                      Container(
                        width: 34,
                        height: 34,
                        decoration: BoxDecoration(
                          color: selected
                              ? scheme.primary
                              : scheme.primaryContainer.withValues(alpha: 0.7),
                          borderRadius: BorderRadius.circular(10),
                        ),
                        child: Icon(
                          iconForPresetKey(preset.iconKey),
                          size: 19,
                          color: selected
                              ? scheme.onPrimary
                              : scheme.onPrimaryContainer,
                        ),
                      ),
                      const Spacer(),
                      if (selected)
                        Icon(
                          Icons.check_circle,
                          size: 18,
                          color: scheme.primary,
                        ),
                    ],
                  ),
                  const SizedBox(height: 10),
                  Text(
                    preset.name,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: Theme.of(context).textTheme.titleSmall?.copyWith(
                          fontWeight: FontWeight.w700,
                          color: selected ? scheme.primary : null,
                        ),
                  ),
                  const SizedBox(height: 2),
                  Text(
                    preset.subtitle.isNotEmpty
                        ? preset.subtitle
                        : preset.template,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: Theme.of(context).textTheme.bodySmall?.copyWith(
                          color: scheme.onSurfaceVariant,
                          fontSize: 11.5,
                        ),
                  ),
                  if (defaultDest.isNotEmpty) ...[
                    const SizedBox(height: 6),
                    Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Icon(
                          Icons.folder_outlined,
                          size: 12,
                          color: selected
                              ? scheme.primary
                              : scheme.onSurfaceVariant,
                        ),
                        const SizedBox(width: 4),
                        Expanded(
                          child: Text(
                            _shortFolderLabel(defaultDest),
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: Theme.of(context)
                                .textTheme
                                .labelSmall
                                ?.copyWith(
                                  color: selected
                                      ? scheme.primary
                                      : scheme.onSurfaceVariant,
                                  fontSize: 10.5,
                                ),
                          ),
                        ),
                      ],
                    ),
                  ],
                ],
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
