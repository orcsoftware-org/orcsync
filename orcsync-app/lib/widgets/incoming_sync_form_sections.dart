import 'package:material_ui/material_ui.dart';

import '../l10n/l10n.dart';
import '../models/orcsync_models.dart';
import '../state/app_controller.dart';
import '../theme/orcsync_theme.dart';
import '../utils/folder_display_utils.dart';
import 'collision_policy_picker.dart';
import 'common_widgets.dart';
import 'cycle_overlap_banner.dart';
import 'preset_widgets.dart';
import 'tactile/tactile_widgets.dart';

const List<OrganizationPresetRecordDto> kFallbackStarterPresets = [
  OrganizationPresetRecordDto(
    presetId: 'preset_keep_folders',
    name: 'Keep Folders',
    subtitle: 'Original folders',
    iconKey: 'folder_copy',
    sortOrder: 10,
    createdAt: '',
    updatedAt: '',
    routingRule: RoutingRuleDto(
      templateVersion: 2,
      template: '{rel_dir}/{filename}',
      primaryTimestampField: 'exif_datetime_original',
      fallbackTimestampFields: ['media_creation_time', 'filesystem_mtime'],
      naiveTimestampPolicy: NaiveTimestampPolicyAssumeUtcDto(),
      calendarTimezone: 'UTC',
      missingMetadataPolicy: MissingMetadataPolicyRouteToFallbackDirDto(
        value: 'UNSORTED/{rel_dir}/{filename}',
      ),
      categoryOverrides: {},
    ),
  ),
  OrganizationPresetRecordDto(
    presetId: 'preset_by_date',
    name: 'By Date',
    subtitle: 'Year / Month',
    iconKey: 'calendar_month',
    sortOrder: 20,
    createdAt: '',
    updatedAt: '',
    routingRule: RoutingRuleDto(
      templateVersion: 2,
      template: '{yyyy}/{yyyy}-{mm}/{filename}',
      primaryTimestampField: 'exif_datetime_original',
      fallbackTimestampFields: ['media_creation_time', 'filesystem_mtime'],
      naiveTimestampPolicy: NaiveTimestampPolicyAssumeUtcDto(),
      calendarTimezone: 'UTC',
      missingMetadataPolicy: MissingMetadataPolicyRouteToFallbackDirDto(
        value: 'UNSORTED/{filename}',
      ),
      categoryOverrides: {},
    ),
  ),
  OrganizationPresetRecordDto(
    presetId: 'preset_type_date',
    name: 'Type & Date',
    subtitle: 'PHOTO / 2026-11',
    iconKey: 'perm_media',
    sortOrder: 30,
    createdAt: '',
    updatedAt: '',
    routingRule: RoutingRuleDto(
      templateVersion: 2,
      template: '{category}/{yyyy}-{mm}/{filename}',
      primaryTimestampField: 'exif_datetime_original',
      fallbackTimestampFields: ['media_creation_time', 'filesystem_mtime'],
      naiveTimestampPolicy: NaiveTimestampPolicyAssumeUtcDto(),
      calendarTimezone: 'UTC',
      missingMetadataPolicy: MissingMetadataPolicyRouteToFallbackDirDto(
        value: '{category}/UNSORTED/{filename}',
      ),
      categoryOverrides: {},
    ),
  ),
  OrganizationPresetRecordDto(
    presetId: 'preset_sender_date',
    name: 'By Sender & Date',
    subtitle: 'Device / Month',
    iconKey: 'group',
    sortOrder: 40,
    createdAt: '',
    updatedAt: '',
    routingRule: RoutingRuleDto(
      templateVersion: 2,
      template: '{peer_name}/{yyyy}-{mm}/{filename}',
      primaryTimestampField: 'exif_datetime_original',
      fallbackTimestampFields: ['media_creation_time', 'filesystem_mtime'],
      naiveTimestampPolicy: NaiveTimestampPolicyAssumeUtcDto(),
      calendarTimezone: 'UTC',
      missingMetadataPolicy: MissingMetadataPolicyRouteToFallbackDirDto(
        value: '{peer_name}/UNSORTED/{filename}',
      ),
      categoryOverrides: {},
    ),
  ),
];

List<OrganizationPresetRecordDto> resolveIncomingPresets(AppController controller) {
  final live = controller.organizationPresets;
  return live.isNotEmpty ? live : kFallbackStarterPresets;
}

OrganizationPresetRecordDto localizeBuiltInPresetForDisplay(
  OrganizationPresetRecordDto preset,
  AppLocalizations l10n,
) {
  final (
    String defaultName,
    String localizedName,
    String defaultSub,
    String localizedSub,
  )? match = switch (preset.presetId) {
    'preset_keep_folders' => (
        'Keep Folders',
        l10n.presetKeepFoldersName,
        'Original folders',
        l10n.presetKeepFoldersSub,
      ),
    'preset_by_date' => (
        'By Date',
        l10n.presetByDateName,
        'Year / Month',
        l10n.presetByDateSub,
      ),
    'preset_type_date' => (
        'Type & Date',
        l10n.presetTypeDateName,
        'PHOTO / 2026-11',
        l10n.presetTypeDateSub,
      ),
    'preset_sender_date' => (
        'By Sender & Date',
        l10n.presetSenderDateName,
        'Device / Month',
        l10n.presetSenderDateSub,
      ),
    _ => null,
  };
  if (match == null) return preset;
  final name = preset.name == match.$1 ? match.$2 : preset.name;
  final subtitle = preset.subtitle == match.$3 ? match.$4 : preset.subtitle;
  if (name == preset.name && subtitle == preset.subtitle) return preset;
  return OrganizationPresetRecordDto(
    presetId: preset.presetId,
    name: name,
    subtitle: subtitle,
    iconKey: preset.iconKey,
    defaultDestinationRoot: preset.defaultDestinationRoot,
    maxAcceptedFileBytes: preset.maxAcceptedFileBytes,
    sortOrder: preset.sortOrder,
    createdAt: preset.createdAt,
    updatedAt: preset.updatedAt,
    routingRule: preset.routingRule,
  );
}

String? resolveMatchingPresetId({
  required List<OrganizationPresetRecordDto> presets,
  String? explicitPresetId,
  required String template,
  required String fallbackTemplate,
}) {
  if (explicitPresetId != null && explicitPresetId.isNotEmpty) {
    if (presets.any((p) => p.presetId == explicitPresetId)) {
      return explicitPresetId;
    }
  }
  for (final p in presets) {
    if (p.template == template && p.fallbackTemplate == fallbackTemplate) {
      return p.presetId;
    }
  }
  return null;
}

class IncomingDestinationSection extends StatelessWidget {
  final String destinationRoot;
  final List<FolderDestinationOption> destOptions;
  final bool mustChooseSharedFolder;
  final bool needsOnboarding;
  final bool alsoSetAsDefault;
  final ValueChanged<bool>? onAlsoSetAsDefaultChanged;
  final bool isAppPrivate;
  final String displayDest;
  final FolderOverlapCheckResult overlapCheck;
  final String? submitOverlapError;
  final VoidCallback onPickDestinationFolder;
  final ValueChanged<FolderDestinationOption> onSelectDestinationOption;
  final VoidCallback? onOpenFolder;
  final VoidCallback? onMoveToSharedFolder;
  final Key changeButtonKey;

  static const String _otherFolderSentinel = '__orcsync_other_folder__';

  const IncomingDestinationSection({
    super.key,
    required this.destinationRoot,
    required this.destOptions,
    required this.mustChooseSharedFolder,
    this.needsOnboarding = false,
    this.alsoSetAsDefault = true,
    this.onAlsoSetAsDefaultChanged,
    this.isAppPrivate = false,
    required this.displayDest,
    required this.overlapCheck,
    this.submitOverlapError,
    required this.onPickDestinationFolder,
    required this.onSelectDestinationOption,
    this.onOpenFolder,
    this.onMoveToSharedFolder,
    this.changeButtonKey = const Key('change_destination_button'),
  });

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    final scheme = Theme.of(context).colorScheme;
    final selectedDestKey = normalizeLocationKey(destinationRoot);
    final hasSelectedOption = selectedDestKey.isNotEmpty &&
        destOptions.any((o) => o.canonicalKey == selectedDestKey);

    return OrcCard(
      key: const Key('approve_destination_section'),
      padding: const EdgeInsets.all(14),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Expanded(
                child: Text(
                  l10n.incomingSaveDestination,
                  style: Theme.of(context).textTheme.titleSmall?.copyWith(
                        fontWeight: FontWeight.w700,
                      ),
                ),
              ),
              if (onOpenFolder != null) ...[
                IconButton(
                  tooltip: l10n.commonOpenFolderTooltip,
                  icon: const Icon(Icons.folder_open_outlined),
                  onPressed: onOpenFolder,
                ),
                const SizedBox(width: 4),
              ],
              FilledButton.tonal(
                key: changeButtonKey,
                onPressed: onPickDestinationFolder,
                child: Text(
                  mustChooseSharedFolder
                      ? l10n.incomingChooseFolder
                      : l10n.commonChange,
                ),
              ),
            ],
          ),
          if (mustChooseSharedFolder) ...[
            const SizedBox(height: 8),
            Container(
              key: const Key('android_choose_shared_folder_banner'),
              width: double.infinity,
              padding: const EdgeInsets.all(10),
              decoration: BoxDecoration(
                color: scheme.primaryContainer.withValues(alpha: 0.45),
                borderRadius: BorderRadius.circular(10),
              ),
              child: Row(
                children: [
                  Icon(
                    Icons.folder_special_outlined,
                    size: 18,
                    color: scheme.primary,
                  ),
                  const SizedBox(width: 8),
                  Expanded(
                    child: Text(
                      l10n.incomingAndroidPickHint,
                      style: Theme.of(context).textTheme.bodySmall,
                    ),
                  ),
                ],
              ),
            ),
          ],
          if (isAppPrivate && onMoveToSharedFolder != null) ...[
            const SizedBox(height: 8),
            Container(
              key: const Key('app_private_storage_notice'),
              width: double.infinity,
              padding: const EdgeInsets.all(10),
              decoration: BoxDecoration(
                color: const Color(0xFFD97706).withValues(alpha: 0.12),
                borderRadius: BorderRadius.circular(10),
              ),
              child: Row(
                children: [
                  const Icon(
                    Icons.visibility_off_outlined,
                    size: 18,
                    color: Color(0xFFD97706),
                  ),
                  const SizedBox(width: 8),
                  Expanded(
                    child: Text(
                      l10n.incomingAppPrivateNotice,
                      style: const TextStyle(fontSize: 12),
                    ),
                  ),
                  const SizedBox(width: 8),
                  FilledButton.tonal(
                    key: const Key('move_to_shared_folder_button'),
                    onPressed: onMoveToSharedFolder,
                    child: Text(l10n.incomingMoveToShared),
                  ),
                ],
              ),
            ),
          ],
          if (needsOnboarding &&
              destinationRoot.trim().isNotEmpty &&
              onAlsoSetAsDefaultChanged != null) ...[
            const SizedBox(height: 4),
            CheckboxListTile(
              key: const Key('set_as_default_folder_checkbox'),
              contentPadding: EdgeInsets.zero,
              dense: true,
              controlAffinity: ListTileControlAffinity.leading,
              title: Text(l10n.incomingSetDefault),
              value: alsoSetAsDefault,
              onChanged: (v) => onAlsoSetAsDefaultChanged!(v ?? true),
            ),
          ],
          const SizedBox(height: 8),
          if (destOptions.isNotEmpty) ...[
            InputDecorator(
              decoration: const InputDecoration(
                border: OutlineInputBorder(),
                isDense: true,
                contentPadding:
                    EdgeInsets.symmetric(horizontal: 12, vertical: 4),
              ),
              child: DropdownButtonHideUnderline(
                child: DropdownButton<String>(
                  key: const Key('save_destination_dropdown'),
                  isExpanded: true,
                  hint: Text(l10n.incomingSelectFolderHint),
                  value: hasSelectedOption
                      ? selectedDestKey
                      : (mustChooseSharedFolder
                          ? null
                          : destOptions.first.canonicalKey),
                  items: [
                    for (final opt in destOptions)
                      DropdownMenuItem<String>(
                        value: opt.canonicalKey,
                        child: Text(
                          opt.displayName,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                        ),
                      ),
                    DropdownMenuItem<String>(
                      value: _otherFolderSentinel,
                      child: Text(l10n.incomingOtherFolder),
                    ),
                  ],
                  onChanged: (val) {
                    if (val == null) return;
                    if (val == _otherFolderSentinel) {
                      onPickDestinationFolder();
                      return;
                    }
                    final pickedOpt = destOptions.firstWhere(
                      (o) => o.canonicalKey == val,
                      orElse: () => destOptions.first,
                    );
                    onSelectDestinationOption(pickedOpt);
                  },
                ),
              ),
            ),
            const SizedBox(height: 6),
          ],
          Text(
            displayDest,
            maxLines: 2,
            overflow: TextOverflow.ellipsis,
            style: Theme.of(context).textTheme.bodySmall?.copyWith(
                  fontFamily: 'monospace',
                  color: scheme.onSurfaceVariant,
                ),
          ),
          CycleOverlapBanner(
            result: overlapCheck,
            isSending: false,
            serverErrorMessage: submitOverlapError,
          ),
        ],
      ),
    );
  }
}

class IncomingOrganizationSection extends StatelessWidget {
  final List<OrganizationPresetRecordDto> presets;
  final String? selectedPresetId;
  final String template;
  final RoutingPreviewResult? preview;
  final String? previewError;
  final ValueChanged<OrganizationPresetRecordDto> onSelectPreset;
  final VoidCallback onOpenCustomize;

  const IncomingOrganizationSection({
    super.key,
    required this.presets,
    required this.selectedPresetId,
    required this.template,
    required this.preview,
    required this.previewError,
    required this.onSelectPreset,
    required this.onOpenCustomize,
  });

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    final scheme = Theme.of(context).colorScheme;

    return OrcCard(
      key: const Key('approve_structure_section'),
      padding: const EdgeInsets.all(14),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            crossAxisAlignment: CrossAxisAlignment.center,
            children: [
              Expanded(
                child: Wrap(
                  spacing: 8,
                  runSpacing: 4,
                  crossAxisAlignment: WrapCrossAlignment.center,
                  children: [
                    Text(
                      l10n.incomingOrganizeFiles,
                      style: Theme.of(context).textTheme.titleSmall?.copyWith(
                            fontWeight: FontWeight.w700,
                          ),
                    ),
                    if (selectedPresetId == null)
                      Chip(
                        key: const Key('custom_layout_badge'),
                        avatar: Icon(Icons.tune, size: 14, color: scheme.primary),
                        label: Text(l10n.incomingCustomLayout),
                        visualDensity: VisualDensity.compact,
                        padding: EdgeInsets.zero,
                        backgroundColor:
                            scheme.primaryContainer.withValues(alpha: 0.55),
                        labelStyle: Theme.of(context).textTheme.labelSmall?.copyWith(
                              color: scheme.primary,
                              fontWeight: FontWeight.w700,
                            ),
                      ),
                  ],
                ),
              ),
              TextButton.icon(
                key: const Key('customize_organization_button'),
                onPressed: onOpenCustomize,
                icon: const Icon(Icons.tune, size: 17),
                label: Text(l10n.incomingCustomize),
              ),
            ],
          ),
          if (selectedPresetId == null) ...[
            const SizedBox(height: 6),
            Container(
              key: const Key('custom_layout_summary'),
              width: double.infinity,
              padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
              decoration: BoxDecoration(
                color: scheme.secondaryContainer.withValues(alpha: 0.45),
                borderRadius: BorderRadius.circular(10),
                border: Border.all(
                  color: scheme.primary.withValues(alpha: 0.35),
                ),
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    template,
                    style: const TextStyle(
                      fontFamily: 'monospace',
                      fontSize: 12,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                  const SizedBox(height: 2),
                  Text(
                    l10n.incomingCustomActiveHint,
                    style: Theme.of(context).textTheme.bodySmall?.copyWith(
                          color: scheme.onSurfaceVariant,
                          fontSize: 11,
                        ),
                  ),
                ],
              ),
            ),
          ],
          const SizedBox(height: 8),
          Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              for (var i = 0; i < presets.length; i++) ...[
                if (i > 0) const SizedBox(height: 8),
                PresetIconCard(
                  preset: localizeBuiltInPresetForDisplay(presets[i], l10n),
                  selected: selectedPresetId == presets[i].presetId,
                  onTap: () => onSelectPreset(presets[i]),
                ),
              ],
            ],
          ),
          const SizedBox(height: 12),
          Container(
            key: const Key('approve_example_preview'),
            width: double.infinity,
            padding: const EdgeInsets.all(12),
            decoration: BoxDecoration(
              color: previewError != null
                  ? scheme.errorContainer.withValues(alpha: 0.45)
                  : context.orc.wellBg,
              borderRadius: BorderRadius.circular(10),
              border: Border.all(
                color: previewError != null
                    ? scheme.error.withValues(alpha: 0.5)
                    : context.orc.borderSubtle,
              ),
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  previewError != null
                      ? l10n.incomingTemplateIssue
                      : l10n.incomingExampleFile,
                  style: Theme.of(context).textTheme.labelSmall?.copyWith(
                        fontWeight: FontWeight.w700,
                        color: previewError != null
                            ? scheme.error
                            : context.orc.amberText,
                      ),
                ),
                const SizedBox(height: 4),
                Text(
                  previewError ??
                      'IMG_1234.jpg  →  ${preview?.routedPath ?? "…"}',
                  style: TextStyle(
                    fontFamily: previewError == null ? 'monospace' : null,
                    fontSize: 12.5,
                    fontWeight: FontWeight.w500,
                  ),
                ),
              ],
            ),
          ),
          const SizedBox(height: 10),
          Row(
            children: [
              Icon(
                Icons.lock_outline,
                size: 16,
                color: scheme.onSurfaceVariant,
              ),
              const SizedBox(width: 6),
              Expanded(
                child: Text(
                  l10n.incomingPrivacyNote,
                  style: Theme.of(context).textTheme.bodySmall?.copyWith(
                        color: scheme.onSurfaceVariant,
                      ),
                ),
              ),
            ],
          ),
        ],
      ),
    );
  }
}

class IncomingCollisionSection extends StatelessWidget {
  final CollisionPolicyDto value;
  final ValueChanged<CollisionPolicyDto> onChanged;

  const IncomingCollisionSection({
    super.key,
    required this.value,
    required this.onChanged,
  });

  @override
  Widget build(BuildContext context) {
    return OrcCard(
      key: const Key('approve_collision_section'),
      padding: const EdgeInsets.all(14),
      child: CollisionPolicyPicker(
        value: value,
        onChanged: onChanged,
      ),
    );
  }
}

class IncomingMoreOptionsSection extends StatelessWidget {
  final bool initiallyExpanded;
  final ValueChanged<bool> onExpansionChanged;
  final bool showMaxFileSizePicker;
  final int? maxAcceptedBytes;
  final ValueChanged<int?>? onMaxAcceptedBytesChanged;
  final bool showShareLayoutPreview;
  final bool shareLayoutPreview;
  final ValueChanged<bool>? onShareLayoutPreviewChanged;

  const IncomingMoreOptionsSection({
    super.key,
    required this.initiallyExpanded,
    required this.onExpansionChanged,
    this.showMaxFileSizePicker = true,
    this.maxAcceptedBytes,
    this.onMaxAcceptedBytesChanged,
    this.showShareLayoutPreview = true,
    this.shareLayoutPreview = false,
    this.onShareLayoutPreviewChanged,
  });

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    final subtitleParts = <String>[
      if (showMaxFileSizePicker)
        maxAcceptedBytes == null
            ? l10n.incomingUnlimitedSize
            : l10n.sizeLimitMax(formatBytes(maxAcceptedBytes!)),
      if (showShareLayoutPreview)
        shareLayoutPreview
            ? l10n.incomingSharingPreview
            : l10n.incomingLayoutPrivate,
    ];

    return OrcCard(
      key: const Key('approve_more_options_section'),
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 4),
      child: ExpansionTile(
        tilePadding: EdgeInsets.zero,
        shape: const Border(),
        collapsedShape: const Border(),
        initiallyExpanded: initiallyExpanded,
        onExpansionChanged: onExpansionChanged,
        title: Text(l10n.commonMoreOptions),
        subtitle: Text(
          subtitleParts.join(' • '),
          style: Theme.of(context).textTheme.bodySmall,
        ),
        children: [
          if (showMaxFileSizePicker && onMaxAcceptedBytesChanged != null) ...[
            const SizedBox(height: 4),
            Align(
              alignment: Alignment.centerLeft,
              child: Text(
                l10n.incomingMaxAcceptedSize,
                style: Theme.of(context).textTheme.labelLarge,
              ),
            ),
            const SizedBox(height: 8),
            Align(
              alignment: Alignment.centerLeft,
              child: FileSizeLimitPicker(
                valueBytes: maxAcceptedBytes,
                onChanged: onMaxAcceptedBytesChanged!,
              ),
            ),
            const SizedBox(height: 10),
          ],
          if (showShareLayoutPreview && onShareLayoutPreviewChanged != null)
            SwitchListTile(
              key: const Key('share_layout_preview_switch'),
              contentPadding: EdgeInsets.zero,
              title: Text(l10n.incomingSharePreviewTitle),
              subtitle: Text(l10n.incomingSharePreviewSubtitle),
              value: shareLayoutPreview,
              onChanged: onShareLayoutPreviewChanged,
            ),
        ],
      ),
    );
  }
}
