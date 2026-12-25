import 'package:material_ui/material_ui.dart';

import '../models/orcsync_models.dart';
import '../state/app_controller.dart';
import '../widgets/common_widgets.dart';

/// Device-local File Types (Category Mappings) management screen (spec/app.md §6.2).
class FileTypesScreen extends StatelessWidget {
  final AppController controller;

  const FileTypesScreen({super.key, required this.controller});

  Future<void> _openEditor(
    BuildContext context, {
    FileTypeMappingRecordDto? existing,
  }) async {
    final isEdit = existing != null;
    final isFallback = existing?.isSystemFallback == true;
    final nameCtrl = TextEditingController(text: existing?.categoryName ?? '');
    final extCtrl = TextEditingController(text: existing?.extensions.join(', ') ?? '');
    final mimeCtrl = TextEditingController(text: existing?.mimeTypes.join(', ') ?? '');

    Future<void> submit(BuildContext dialogCtx, {bool reassign = false}) async {
      final name = nameCtrl.text.trim();
      if (name.isEmpty) {
        showAppSnack(context, 'Enter a file type name (e.g. Photos, RAW, Docs)', isError: true);
        return;
      }
      final exts = isFallback
          ? const <String>[]
          : extCtrl.text
              .split(RegExp(r'[\s,;]+'))
              .map((e) => e.trim().replaceFirst(RegExp(r'^\.+'), '').toLowerCase())
              .where((e) => e.isNotEmpty)
              .toList();
      final mimes = isFallback
          ? const <String>[]
          : mimeCtrl.text
              .split(RegExp(r'[\s,;]+'))
              .map((m) => m.trim().toLowerCase())
              .where((m) => m.isNotEmpty)
              .toList();

      try {
        await controller.saveFileTypeMapping(
          originalCategoryName: existing?.categoryName,
          categoryName: name,
          extensions: exts,
          mimeTypes: mimes,
          reassignConflicts: reassign,
        );
        if (dialogCtx.mounted) Navigator.of(dialogCtx).pop();
        if (context.mounted) {
          showAppSnack(context, 'Saved file type "$name"');
        }
      } on OrcsyncBackendException catch (e) {
        if (e.code == 'conflict' &&
            !reassign &&
            !e.message.contains('already exists') &&
            dialogCtx.mounted) {
          final confirmReassign = await showDialog<bool>(
            context: dialogCtx,
            builder: (c2) => AlertDialog(
              title: const Text('Reassign existing mapping?'),
              content: Text(
                '${e.message}.\n\nMove it to "$name"?',
              ),
              actions: [
                TextButton(
                  onPressed: () => Navigator.of(c2).pop(false),
                  child: const Text('Cancel'),
                ),
                FilledButton(
                  onPressed: () => Navigator.of(c2).pop(true),
                  child: const Text('Reassign'),
                ),
              ],
            ),
          );
          if (confirmReassign == true && dialogCtx.mounted) {
            await submit(dialogCtx, reassign: true);
          }
        } else if (context.mounted) {
          showAppSnack(context, e.message, isError: true);
        }
      } catch (e) {
        if (context.mounted) {
          showAppSnack(context, ErrorTranslator.translate(e).detail, isError: true);
        }
      }
    }

    await showDialog<void>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(
          isFallback
              ? 'Rename Fallback "${existing?.categoryName}"'
              : (isEdit ? 'Edit "${existing.categoryName}"' : 'Add File Type'),
        ),
        content: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              TextField(
                key: const Key('file_type_name_field'),
                controller: nameCtrl,
                decoration: const InputDecoration(
                  labelText: 'Category name (used for {category})',
                  hintText: 'e.g. Pictures, Movies, RAW, Docs',
                  border: OutlineInputBorder(),
                ),
              ),
              if (!isFallback) ...[
                const SizedBox(height: 12),
                TextField(
                  key: const Key('file_type_extensions_field'),
                  controller: extCtrl,
                  maxLines: 2,
                  decoration: const InputDecoration(
                    labelText: 'File extensions',
                    hintText: 'e.g. cr3, dng, nef, arw',
                    border: OutlineInputBorder(),
                  ),
                ),
                const SizedBox(height: 12),
                TextField(
                  key: const Key('file_type_mimes_field'),
                  controller: mimeCtrl,
                  maxLines: 2,
                  decoration: const InputDecoration(
                    labelText: 'MIME types or wildcards (optional)',
                    hintText: 'e.g. image/x-canon-cr3, image/*',
                    border: OutlineInputBorder(),
                  ),
                ),
              ] else ...[
                const SizedBox(height: 10),
                const Text(
                  'This fallback catches any file that does not match another file type. You can rename its folder label (e.g. OTHER → Misc).',
                ),
              ],
            ],
          ),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(),
            child: const Text('Cancel'),
          ),
          FilledButton(
            key: const Key('save_file_type_button'),
            onPressed: () => submit(ctx),
            child: const Text('Save'),
          ),
        ],
      ),
    );
  }

  Future<void> _confirmDelete(BuildContext context, FileTypeMappingRecordDto item) async {
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text('Delete "${item.categoryName}"?'),
        content: const Text(
          'Files matching this type will fall back to OTHER for future syncs. Already saved files are never moved.',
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
      try {
        await controller.deleteFileTypeMapping(item.categoryName);
        if (context.mounted) {
          showAppSnack(context, 'Deleted "${item.categoryName}"');
        }
      } catch (e) {
        if (context.mounted) {
          showAppSnack(context, ErrorTranslator.translate(e).detail, isError: true);
        }
      }
    }
  }

  Future<void> _confirmRestoreDefaults(BuildContext context) async {
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Restore default file types?'),
        content: const Text(
          'This resets PHOTO, VIDEO, AUDIO, DOCUMENT, and OTHER to defaults and removes custom file types. Already saved files are not affected.',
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
      await controller.restoreDefaultFileTypeMappings();
      if (context.mounted) {
        showAppSnack(context, 'Default file types restored');
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: controller,
      builder: (context, _) {
        final items = controller.fileTypeMappings;
        final scheme = Theme.of(context).colorScheme;

        return Scaffold(
          appBar: AppBar(
            title: const Text('File Types'),
            actions: [
              TextButton.icon(
                onPressed: () => _confirmRestoreDefaults(context),
                icon: const Icon(Icons.restore, size: 18),
                label: const Text('Restore Defaults'),
              ),
            ],
          ),
          floatingActionButton: FloatingActionButton.extended(
            key: const Key('add_file_type_fab'),
            onPressed: () => _openEditor(context),
            icon: const Icon(Icons.add),
            label: const Text('Add Type'),
          ),
          body: Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 760),
              child: ListView(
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
                      'Assign file extensions and MIME types to category labels used by {category} in organization templates. Changes apply only to newly received files.',
                      style: Theme.of(context).textTheme.bodySmall?.copyWith(
                            color: scheme.onSurfaceVariant,
                          ),
                    ),
                  ),
                  for (final item in items)
                    Card(
                      margin: const EdgeInsets.only(bottom: 10),
                      child: Padding(
                        padding: const EdgeInsets.all(14),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Row(
                              children: [
                                Container(
                                  padding: const EdgeInsets.symmetric(
                                    horizontal: 10,
                                    vertical: 4,
                                  ),
                                  decoration: BoxDecoration(
                                    color: item.isSystemFallback
                                        ? scheme.surfaceContainerHighest
                                        : scheme.primaryContainer,
                                    borderRadius: BorderRadius.circular(8),
                                  ),
                                  child: Text(
                                    item.categoryName,
                                    style: TextStyle(
                                      fontFamily: 'monospace',
                                      fontWeight: FontWeight.w700,
                                      color: item.isSystemFallback
                                          ? scheme.onSurfaceVariant
                                          : scheme.onPrimaryContainer,
                                    ),
                                  ),
                                ),
                                const SizedBox(width: 8),
                                if (item.isSystemFallback)
                                  Text(
                                    'Fallback for unmatched files',
                                    style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                          color: scheme.onSurfaceVariant,
                                        ),
                                  ),
                                const Spacer(),
                                IconButton(
                                  tooltip: item.isSystemFallback
                                      ? 'Rename fallback ${item.categoryName}'
                                      : 'Edit ${item.categoryName}',
                                  icon: const Icon(Icons.edit_outlined, size: 20),
                                  onPressed: () => _openEditor(context, existing: item),
                                ),
                                if (!item.isSystemFallback)
                                  IconButton(
                                    tooltip: 'Delete ${item.categoryName}',
                                    icon: Icon(
                                      Icons.delete_outline,
                                      size: 20,
                                      color: scheme.error,
                                    ),
                                    onPressed: () => _confirmDelete(context, item),
                                  ),
                              ],
                            ),
                            if (item.extensions.isNotEmpty) ...[
                              const SizedBox(height: 8),
                              Wrap(
                                spacing: 6,
                                runSpacing: 6,
                                children: [
                                  for (final ext in item.extensions)
                                    Chip(
                                      label: Text('.$ext'),
                                      visualDensity: VisualDensity.compact,
                                      materialTapTargetSize: MaterialTapTargetSize.shrinkWrap,
                                    ),
                                ],
                              ),
                            ],
                            if (item.mimeTypes.isNotEmpty) ...[
                              const SizedBox(height: 6),
                              Wrap(
                                spacing: 6,
                                runSpacing: 6,
                                children: [
                                  for (final mime in item.mimeTypes)
                                    Chip(
                                      avatar: const Icon(Icons.code, size: 14),
                                      label: Text(
                                        mime,
                                        style: const TextStyle(
                                          fontFamily: 'monospace',
                                          fontSize: 12,
                                        ),
                                      ),
                                      visualDensity: VisualDensity.compact,
                                      materialTapTargetSize: MaterialTapTargetSize.shrinkWrap,
                                    ),
                                ],
                              ),
                            ],
                          ],
                        ),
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
