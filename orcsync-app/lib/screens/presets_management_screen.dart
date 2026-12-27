import 'package:material_ui/material_ui.dart';

import '../l10n/l10n.dart';
import '../models/orcsync_models.dart';
import '../state/app_controller.dart';
import '../widgets/common_widgets.dart';
import '../widgets/preset_widgets.dart';
import 'preset_editor_screen.dart';

/// Settings -> Organization Presets management screen (spec/app.md §6.1).
class PresetsManagementScreen extends StatelessWidget {
  final AppController controller;

  const PresetsManagementScreen({super.key, required this.controller});

  Future<void> _openEditor(
    BuildContext context, {
    OrganizationPresetRecordDto? existing,
  }) async {
    final res = await Navigator.of(context).push<PresetEditorResult>(
      MaterialPageRoute<PresetEditorResult>(
        builder: (_) => PresetEditorScreen(
          controller: controller,
          mode: PresetEditorMode.managePreset,
          initialPreset: existing,
        ),
      ),
    );
    if (res != null && context.mounted) {
      final l10n = context.l10n;
      showAppSnack(
        context,
        existing == null ? l10n.presetsCreatedSnack : l10n.presetsUpdatedSnack,
      );
    }
  }

  Future<void> _confirmDelete(
    BuildContext context,
    OrganizationPresetRecordDto preset,
  ) async {
    final l10n = context.l10n;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(l10n.presetsDeleteTitle(preset.name)),
        content: Text(l10n.presetsDeleteBody),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(false),
            child: Text(l10n.commonCancel),
          ),
          FilledButton(
            style: FilledButton.styleFrom(
              backgroundColor: Theme.of(ctx).colorScheme.error,
            ),
            onPressed: () => Navigator.of(ctx).pop(true),
            child: Text(l10n.commonDelete),
          ),
        ],
      ),
    );
    if (confirmed == true && context.mounted) {
      await controller.deleteOrganizationPreset(preset.presetId);
      if (context.mounted) {
        showAppSnack(context, l10n.presetsDeletedSnack(preset.name));
      }
    }
  }

  Future<void> _confirmRestore(BuildContext context) async {
    final l10n = context.l10n;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(l10n.presetsRestoreTitle),
        content: Text(l10n.presetsRestoreBody),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(false),
            child: Text(l10n.commonCancel),
          ),
          FilledButton(
            onPressed: () => Navigator.of(ctx).pop(true),
            child: Text(l10n.commonRestoreDefaults),
          ),
        ],
      ),
    );
    if (confirmed == true && context.mounted) {
      await controller.restoreDefaultOrganizationPresets();
      if (context.mounted) showAppSnack(context, l10n.presetsRestoredSnack);
    }
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: controller,
      builder: (context, _) {
        final l10n = context.l10n;
        final presets = controller.organizationPresets;
        final scheme = Theme.of(context).colorScheme;

        return Scaffold(
          appBar: AppBar(
            title: Text(l10n.presetsTitle),
            actions: [
              TextButton.icon(
                onPressed: () => _confirmRestore(context),
                icon: const Icon(Icons.restore, size: 18),
                label: Text(l10n.commonRestoreDefaults),
              ),
            ],
          ),
          floatingActionButton: FloatingActionButton.extended(
            key: const Key('add_preset_fab'),
            onPressed: () => _openEditor(context),
            icon: const Icon(Icons.add),
            label: Text(l10n.presetsNewButton),
          ),
          body: Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 760),
              child: presets.isEmpty
                  ? EmptyStateView(
                      icon: Icons.style_outlined,
                      title: l10n.presetsEmptyTitle,
                      subtitle: l10n.presetsEmptySub,
                      actionLabel: l10n.commonRestoreDefaults,
                      onAction: () => _confirmRestore(context),
                    )
                  : ListView(
                      padding: EdgeInsets.fromLTRB(
                        16,
                        12,
                        16,
                        scrollBottomPadding(context, hasFab: true),
                      ),
                      children: [
                        Padding(
                          padding: const EdgeInsets.only(bottom: 12),
                          child: Text(
                            l10n.presetsIntro,
                            style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                  color: scheme.onSurfaceVariant,
                                ),
                          ),
                        ),
                        for (final preset in presets)
                          Card(
                            margin: const EdgeInsets.only(bottom: 10),
                            child: ListTile(
                              leading: CircleAvatar(
                                backgroundColor: scheme.primaryContainer,
                                child: Icon(
                                  iconForPresetKey(preset.iconKey),
                                  color: scheme.onPrimaryContainer,
                                ),
                              ),
                              title: Text(
                                preset.name,
                                style: const TextStyle(fontWeight: FontWeight.w600),
                              ),
                              subtitle: Column(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: [
                                  if (preset.subtitle.isNotEmpty) Text(preset.subtitle),
                                  Text(
                                    preset.template,
                                    maxLines: 1,
                                    overflow: TextOverflow.ellipsis,
                                    style: TextStyle(
                                      fontFamily: 'monospace',
                                      fontSize: 12,
                                      color: scheme.onSurfaceVariant,
                                    ),
                                  ),
                                ],
                              ),
                              isThreeLine: preset.subtitle.isNotEmpty,
                              trailing: Row(
                                mainAxisSize: MainAxisSize.min,
                                children: [
                                  IconButton(
                                    tooltip: l10n.presetsEditTooltip,
                                    icon: const Icon(Icons.edit_outlined, size: 20),
                                    onPressed: () => _openEditor(context, existing: preset),
                                  ),
                                  IconButton(
                                    tooltip: l10n.presetsDeleteTooltip,
                                    icon: Icon(
                                      Icons.delete_outline,
                                      size: 20,
                                      color: scheme.error,
                                    ),
                                    onPressed: () => _confirmDelete(context, preset),
                                  ),
                                ],
                              ),
                              onTap: () => _openEditor(context, existing: preset),
                            ),
                          ),
                      ],
                    ),
            ),
          ),
        );
      },
    );
  }
}
