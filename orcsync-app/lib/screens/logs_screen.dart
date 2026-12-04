import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../models/orcsync_models.dart';
import '../state/app_controller.dart';
import '../widgets/common_widgets.dart';

class LogsScreen extends StatefulWidget {
  final AppController controller;
  final bool showAppBar;

  const LogsScreen({
    super.key,
    required this.controller,
    this.showAppBar = true,
  });

  @override
  State<LogsScreen> createState() => _LogsScreenState();
}

class _LogsScreenState extends State<LogsScreen> {
  final TextEditingController _searchCtrl = TextEditingController();
  final ScrollController _scrollCtrl = ScrollController();

  String _levelFilter = 'all'; // 'all', 'info', 'warn_error'
  bool _autoScroll = true;
  bool _isDownloading = false;

  @override
  void dispose() {
    _searchCtrl.dispose();
    _scrollCtrl.dispose();
    super.dispose();
  }

  Future<void> _downloadLogs() async {
    setState(() => _isDownloading = true);
    try {
      final path = await widget.controller.downloadLogs(
        levelFilter: _levelFilter,
        query: _searchCtrl.text,
      );
      if (mounted) {
        if (path != null) {
          showAppSnack(context, 'Logs saved to $path');
        } else {
          showAppSnack(context, 'Log export cancelled');
        }
      }
    } catch (e) {
      if (mounted) {
        showAppSnack(context, 'Could not export logs: $e', isError: true);
      }
    } finally {
      if (mounted) setState(() => _isDownloading = false);
    }
  }

  Future<void> _copyLogs() async {
    final text = widget.controller.logStore.buildExportDocument(
      diagnostics: widget.controller.diagnostics,
      levelFilter: _levelFilter,
      query: _searchCtrl.text,
    );
    await Clipboard.setData(ClipboardData(text: text));
    if (mounted) {
      showAppSnack(context, 'Copied logs to clipboard');
    }
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final lines = widget.controller.logStore.filtered(
      levelFilter: _levelFilter,
      query: _searchCtrl.text,
    );

    if (_autoScroll && lines.isNotEmpty) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (_scrollCtrl.hasClients) {
          _scrollCtrl.jumpTo(_scrollCtrl.position.maxScrollExtent);
        }
      });
    }

    final content = Column(
      children: [
        // Sticky compact controls bar
        Padding(
          padding: const EdgeInsets.fromLTRB(16, 12, 16, 8),
          child: Column(
            children: [
              Row(
                children: [
                  Expanded(
                    child: FilledButton.icon(
                      key: const Key('download_logs_button'),
                      onPressed: _isDownloading ? null : _downloadLogs,
                      icon: _isDownloading
                          ? const SizedBox(
                              width: 16,
                              height: 16,
                              child: CircularProgressIndicator(strokeWidth: 2),
                            )
                          : const Icon(Icons.download_outlined, size: 18),
                      label: const Text('Download Logs'),
                    ),
                  ),
                  const SizedBox(width: 8),
                  IconButton.outlined(
                    tooltip: 'Copy all visible logs',
                    onPressed: _copyLogs,
                    icon: const Icon(Icons.copy_outlined, size: 18),
                  ),
                  const SizedBox(width: 4),
                  IconButton.outlined(
                    tooltip: 'Clear current view',
                    onPressed: () {
                      setState(() {
                        widget.controller.logStore.clearView();
                      });
                    },
                    icon: const Icon(Icons.delete_sweep_outlined, size: 18),
                  ),
                ],
              ),
              const SizedBox(height: 10),
              Row(
                children: [
                  Expanded(
                    child: SingleChildScrollView(
                      scrollDirection: Axis.horizontal,
                      child: Row(
                        children: [
                          ChoiceChip(
                            label: const Text('All'),
                            selected: _levelFilter == 'all',
                            onSelected: (_) => setState(() => _levelFilter = 'all'),
                          ),
                          const SizedBox(width: 6),
                          ChoiceChip(
                            label: const Text('Info'),
                            selected: _levelFilter == 'info',
                            onSelected: (_) => setState(() => _levelFilter = 'info'),
                          ),
                          const SizedBox(width: 6),
                          ChoiceChip(
                            label: const Text('Warn / Error'),
                            selected: _levelFilter == 'warn_error',
                            onSelected: (_) => setState(() => _levelFilter = 'warn_error'),
                          ),
                        ],
                      ),
                    ),
                  ),
                  const SizedBox(width: 8),
                  FilterChip(
                    label: const Text('Follow'),
                    selected: _autoScroll,
                    onSelected: (v) => setState(() => _autoScroll = v),
                  ),
                ],
              ),
              const SizedBox(height: 8),
              TextField(
                controller: _searchCtrl,
                decoration: InputDecoration(
                  hintText: 'Filter logs (e.g. mTLS, sync, error)…',
                  prefixIcon: const Icon(Icons.search, size: 20),
                  suffixIcon: _searchCtrl.text.isNotEmpty
                      ? IconButton(
                          icon: const Icon(Icons.clear, size: 18),
                          onPressed: () {
                            _searchCtrl.clear();
                            setState(() {});
                          },
                        )
                      : null,
                  isDense: true,
                  border: OutlineInputBorder(
                    borderRadius: BorderRadius.circular(12),
                  ),
                ),
                onChanged: (_) => setState(() {}),
              ),
            ],
          ),
        ),
        const Divider(height: 1),
        Expanded(
          child: lines.isEmpty
              ? const EmptyStateView(
                  icon: Icons.receipt_long_outlined,
                  title: 'No matching logs',
                  subtitle: 'Activity, transfers, and errors will appear here.',
                )
              : Container(
                  color: scheme.surfaceContainerLowest,
                  child: SelectionArea(
                    child: ListView.builder(
                      controller: _scrollCtrl,
                      padding: EdgeInsets.fromLTRB(
                        12,
                        10,
                        12,
                        scrollBottomPadding(context, minExtra: 48),
                      ),
                      itemCount: lines.length,
                      itemBuilder: (context, idx) {
                        final line = lines[idx];
                        final levelColor = switch (line.level) {
                          LogLevel.error => scheme.error,
                          LogLevel.warn => const Color(0xFFD97706),
                          LogLevel.info => scheme.primary,
                        };
                        return Padding(
                          padding: const EdgeInsets.symmetric(vertical: 2.5),
                          child: Text.rich(
                            TextSpan(
                              style: TextStyle(
                                fontFamily: 'monospace',
                                fontSize: 12,
                                height: 1.35,
                                color: scheme.onSurface,
                              ),
                              children: [
                                TextSpan(
                                  text: '${_shortTime(line.timestamp)} ',
                                  style: TextStyle(color: scheme.onSurfaceVariant),
                                ),
                                TextSpan(
                                  text: '[${line.levelLabel}] ',
                                  style: TextStyle(
                                    color: levelColor,
                                    fontWeight: FontWeight.w700,
                                  ),
                                ),
                                TextSpan(
                                  text: '[${line.sourceTag}] ',
                                  style: TextStyle(
                                    color: scheme.secondary,
                                    fontWeight: FontWeight.w600,
                                  ),
                                ),
                                TextSpan(text: line.message),
                              ],
                            ),
                          ),
                        );
                      },
                    ),
                  ),
                ),
        ),
      ],
    );

    if (!widget.showAppBar) return content;
    return Scaffold(
      appBar: AppBar(title: const Text('Diagnostic Logs')),
      body: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 760),
          child: content,
        ),
      ),
    );
  }

  String _shortTime(DateTime dt) {
    final l = dt.toLocal();
    String two(int n) => n.toString().padLeft(2, '0');
    return '${two(l.hour)}:${two(l.minute)}:${two(l.second)}';
  }
}
