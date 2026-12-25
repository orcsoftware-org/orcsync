import 'package:material_ui/material_ui.dart';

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
      showAppSnack(
        context,
        existing == null ? 'Preset created' : 'Preset updated',
      );
    }
  }

  Future<void> _confirmDelete(
    BuildContext context,
    OrganizationPresetRecordDto preset,
  ) async {
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text('Delete "${preset.name}"?'),
        content: const Text(
          'This removes the preset from your library. Existing syncs and already saved files are not affected.',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(false),
            child: const Text('Cancel'),
          ),
          FilledButton(
            style: FilledButton.styleFrom(
              backgroundColor: Theme.of(ctx).colorScheme.error,
            ),
            onPressed: () => Navigator.of(ctx).pop(true),
            child: const Text('Delete'),
          ),
        ],
      ),
    );
    if (confirmed == true && context.mounted) {
      await controller.deleteOrganizationPreset(preset.presetId);
      if (context.mounted) showAppSnack(context, 'Deleted "${preset.name}"');
    }
  }

  Future<void> _confirmRestore(BuildContext context) async {
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Restore default presets?'),
        content: const Text(
          'This resets your presets back to the 4 starter presets (Keep Folders, By Date, Type & Date, By Sender & Date).',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(false),
            child: const Text('Cancel'),
          ),
          FilledButton(
            onPressed: () => Navigator.of(ctx).pop(true),
            child: const Text('Restore Defaults'),
          ),
        ],
      ),
    );
    if (confirmed == true && context.mounted) {
      await controller.restoreDefaultOrganizationPresets();
      if (context.mounted) showAppSnack(context, 'Default presets restored');
    }
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: controller,
      builder: (context, _) {
        final presets = controller.organizationPresets;
        final scheme = Theme.of(context).colorScheme;

        return Scaffold(
          appBar: AppBar(
            title: const Text('Organization Presets'),
            actions: [
              TextButton.icon(
                onPressed: () => _confirmRestore(context),
                icon: const Icon(Icons.restore, size: 18),
                label: const Text('Restore Defaults'),
              ),
            ],
          ),
          floatingActionButton: FloatingActionButton.extended(
            key: const Key('add_preset_fab'),
            onPressed: () => _openEditor(context),
            icon: const Icon(Icons.add),
            label: const Text('New Preset'),
          ),
          body: Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 760),
              child: presets.isEmpty
                  ? EmptyStateView(
                      icon: Icons.style_outlined,
                      title: 'No presets yet',
                      subtitle:
                          'Create a preset or restore the starter presets to quickly organize incoming shares.',
                      actionLabel: 'Restore Defaults',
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
                            'Your saved presets appear as one-tap cards whenever you review an incoming sync. Presets stay strictly private on this device.',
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
                                    tooltip: 'Edit preset',
                                    icon: const Icon(Icons.edit_outlined, size: 20),
                                    onPressed: () => _openEditor(context, existing: preset),
                                  ),
                                  IconButton(
                                    tooltip: 'Delete preset',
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
