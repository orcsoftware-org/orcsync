import 'package:material_ui/material_ui.dart';

import '../l10n/l10n.dart';
import '../models/orcsync_models.dart';
import '../services/platform_io_service.dart';
import '../state/app_controller.dart';
import '../utils/folder_display_utils.dart';
import '../widgets/common_widgets.dart';
import 'devices_screen.dart';
import 'direct_link_screen.dart';
import 'folders_screen.dart';
import 'logs_screen.dart';
import 'new_sync_wizard.dart';
import 'settings_screen.dart';
import 'sync_screen.dart';

/// Responsive 3-tab spatial application shell (ADR-0007 D1):
/// Left (0): Devices — Center (1, default): Sync — Right (2): Folders.
/// Uses Bottom [NavigationBar] on mobile (<800dp) and [NavigationRail] + centered column on desktop.
class HomeShell extends StatefulWidget {
  final AppController controller;

  const HomeShell({super.key, required this.controller});

  @override
  State<HomeShell> createState() => _HomeShellState();
}

class _HomeShellState extends State<HomeShell> with WidgetsBindingObserver {
  int _selectedIndex = 1; // Center Sync tab is default (ADR-0007 D1)
  String? _focusedPeerId;
  int _focusPeerNonce = 0;
  bool _startupFolderDialogShown = false;

  List<String> _titles(AppLocalizations l10n) => [
        l10n.homeTitleDevices,
        l10n.homeTitleSync,
        l10n.homeTitleFolders,
      ];

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    widget.controller.addListener(_maybePromptStartupSaveFolder);
    WidgetsBinding.instance.addPostFrameCallback((_) => _maybePromptStartupSaveFolder());
  }

  @override
  void dispose() {
    widget.controller.removeListener(_maybePromptStartupSaveFolder);
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  void _maybePromptStartupSaveFolder() {
    if (!mounted || _startupFolderDialogShown) return;
    if (!widget.controller.shouldPromptStartupSaveFolder) return;
    _startupFolderDialogShown = true;
    WidgetsBinding.instance.addPostFrameCallback((_) async {
      if (!mounted || !widget.controller.shouldPromptStartupSaveFolder) return;
      final l10n = context.l10n;
      final grant = await showDialog<bool>(
        context: context,
        builder: (ctx) => AlertDialog(
          key: const Key('startup_default_folder_dialog'),
          title: Text(l10n.homeStartupFolderTitle),
          content: Text(l10n.homeStartupFolderBody),
          actions: [
            TextButton(
              key: const Key('startup_default_folder_later'),
              onPressed: () => Navigator.of(ctx).pop(false),
              child: Text(l10n.commonNotNow),
            ),
            FilledButton(
              key: const Key('startup_default_folder_grant'),
              onPressed: () => Navigator.of(ctx).pop(true),
              child: Text(l10n.homeStartupFolderGrant),
            ),
          ],
        ),
      );
      if (!mounted) return;
      if (grant != true) {
        widget.controller.dismissStartupFolderPrompt();
        return;
      }
      try {
        final picked = await widget.controller.platformIo.pickFolder(
          writable: true,
          preferDownloadOrSync: true,
        );
        if (!mounted) return;
        if (picked == null || picked.pathOrUri.trim().isEmpty) {
          widget.controller.dismissStartupFolderPrompt();
          return;
        }
        await widget.controller.setDefaultDestinationRoot(picked.pathOrUri.trim());
        if (mounted) {
          showAppSnack(
            context,
            context.l10n.homeStartupFolderSaved(
              formatReadableFolderPath(picked.pathOrUri),
            ),
          );
        }
      } on SafWritePermissionDeniedException catch (e) {
        widget.controller.dismissStartupFolderPrompt();
        if (mounted) {
          showAppSnack(context, e.message, isError: true);
        }
      } catch (e) {
        widget.controller.dismissStartupFolderPrompt();
        if (mounted) {
          showAppSnack(
            context,
            ErrorTranslator.translate(e, l10n: context.l10n).detail,
            isError: true,
          );
        }
      }
    });
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    widget.controller.setAppForeground(state == AppLifecycleState.resumed);
  }

  void _openSettings() {
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (_) => SettingsScreen(controller: widget.controller),
      ),
    );
  }

  void _openLogs() {
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (_) => LogsScreen(controller: widget.controller),
      ),
    );
  }

  void _focusDeviceOnDevicesTab(String peerDeviceId) {
    setState(() {
      _focusedPeerId = peerDeviceId;
      _focusPeerNonce++;
      _selectedIndex = 0;
    });
  }

  Widget? _buildFab(AppLocalizations l10n) {
    if (_selectedIndex == 0) {
      return FloatingActionButton.extended(
        key: const Key('pair_device_fab'),
        onPressed: () {
          Navigator.of(context).push(
            MaterialPageRoute<void>(
              builder: (_) => PairDeviceScreen(controller: widget.controller),
            ),
          );
        },
        icon: const Icon(Icons.qr_code_2),
        label: Text(l10n.homePairDevice),
      );
    }
    return FloatingActionButton.extended(
      key: const Key('new_sync_fab'),
      onPressed: () {
        Navigator.of(context).push(
          MaterialPageRoute<void>(
            builder: (_) => NewSyncWizardScreen(controller: widget.controller),
          ),
        );
      },
      icon: const Icon(Icons.send_outlined),
      label: Text(l10n.homeNewSync),
    );
  }

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    return AnimatedBuilder(
      animation: widget.controller,
      builder: (context, _) {
        final c = widget.controller;

        if (c.isInitializing) {
          return Scaffold(
            body: Center(
              child: Column(
                mainAxisSize: MainAxisSize.min,
                children: [
                  const CircularProgressIndicator(),
                  const SizedBox(height: 16),
                  Text(l10n.homeStarting),
                ],
              ),
            ),
          );
        }

        if (c.startupError != null) {
          return Scaffold(
            appBar: AppBar(title: Text(l10n.appTitle)),
            body: EmptyStateView(
              icon: Icons.error_outline,
              title: c.startupError!.title,
              subtitle: c.startupError!.detail,
              actionLabel: l10n.commonRetry,
              onAction: c.initialize,
            ),
          );
        }

        final attentionCount = c.syncAttentionCount;

        final pages = [
          DevicesScreen(
            controller: c,
            focusedPeerId: _focusedPeerId,
            focusNonce: _focusPeerNonce,
          ),
          SyncScreen(
            controller: c,
            onOpenLogs: _openLogs,
            onFocusDevice: _focusDeviceOnDevicesTab,
          ),
          FoldersScreen(
            controller: c,
            onFocusDevice: _focusDeviceOnDevicesTab,
            onOpenSettings: _openSettings,
            onOpenLogs: _openLogs,
          ),
        ];

        return LayoutBuilder(
          builder: (context, constraints) {
            final isWide = constraints.maxWidth >= 800;

            final pageArea = Center(
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 760),
                child: pages[_selectedIndex],
              ),
            );

            final bodyContent = Column(
              children: [
                if (c.isDirectLinkSupported && c.isDirectLinkActive)
                  Material(
                    key: const Key('direct_link_active_banner'),
                    color: const Color(0xFF4F46E5),
                    child: InkWell(
                      onTap: () {
                        Navigator.of(context).push(
                          MaterialPageRoute<void>(
                            builder: (_) => DirectLinkScreen(controller: c),
                          ),
                        );
                      },
                      child: Padding(
                        padding: const EdgeInsets.symmetric(
                          horizontal: 16,
                          vertical: 8,
                        ),
                        child: Row(
                          children: [
                            const Icon(
                              Icons.wifi_tethering,
                              color: Colors.white,
                              size: 18,
                            ),
                            const SizedBox(width: 10),
                            Expanded(
                              child: Text(
                                l10n.homeDirectLinkBanner(
                                  c.directLinkBannerSubtitle,
                                ),
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: const TextStyle(
                                  color: Colors.white,
                                  fontWeight: FontWeight.w600,
                                ),
                              ),
                            ),
                            const SizedBox(width: 8),
                            FilledButton.tonal(
                              key: const Key('direct_link_banner_end_button'),
                              style: FilledButton.styleFrom(
                                backgroundColor:
                                    Colors.white.withValues(alpha: 0.2),
                                foregroundColor: Colors.white,
                                visualDensity: VisualDensity.compact,
                              ),
                              onPressed: () => c.stopDirectLink(),
                              child: Text(l10n.commonEnd),
                            ),
                          ],
                        ),
                      ),
                    ),
                  ),
                Expanded(child: pageArea),
              ],
            );

            final appBar = AppBar(
              title: Row(
                children: [
                  Image.asset(
                    'assets/images/orcsync_icon.png',
                    width: 24,
                    height: 24,
                    filterQuality: FilterQuality.medium,
                    errorBuilder: (_, _, _) =>
                        const Icon(Icons.sync_lock, size: 22),
                  ),
                  const SizedBox(width: 8),
                  Text(
                    _titles(l10n)[_selectedIndex],
                    style: const TextStyle(fontWeight: FontWeight.w700),
                  ),
                ],
              ),
              actions: [
                if (c.hasTopBarActivity)
                  SizedBox(
                    key: const Key('top_bar_activity_loader'),
                    width: 48,
                    height: 48,
                    child: Center(
                      child: SizedBox(
                        width: 18,
                        height: 18,
                        child: CircularProgressIndicator(
                          strokeWidth: 2,
                          color: Theme.of(context).colorScheme.primary,
                        ),
                      ),
                    ),
                  )
                else
                  IconButton(
                    key: const Key('top_bar_refresh_button'),
                    tooltip: l10n.commonRefresh,
                    icon: const Icon(Icons.refresh),
                    onPressed: () {
                      c.refreshAll();
                      c.refreshPeerReachability(discoverIfNeeded: true);
                    },
                  ),
                IconButton(
                  key: const Key('settings_button'),
                  tooltip: l10n.commonSettings,
                  icon: const Icon(Icons.settings_outlined),
                  onPressed: _openSettings,
                ),
                const SizedBox(width: 4),
              ],
            );

            if (isWide) {
              return Scaffold(
                appBar: appBar,
                floatingActionButton: _buildFab(l10n),
                body: Row(
                  children: [
                    NavigationRail(
                      selectedIndex: _selectedIndex,
                      onDestinationSelected: (i) =>
                          setState(() => _selectedIndex = i),
                      labelType: NavigationRailLabelType.all,
                      trailing: Expanded(
                        child: Align(
                          alignment: Alignment.bottomCenter,
                          child: Padding(
                            padding: const EdgeInsets.only(bottom: 16),
                            child: IconButton(
                              tooltip: l10n.commonSettings,
                              icon: const Icon(Icons.settings_outlined),
                              onPressed: _openSettings,
                            ),
                          ),
                        ),
                      ),
                      destinations: [
                        NavigationRailDestination(
                          icon: const Icon(Icons.devices_outlined),
                          selectedIcon: const Icon(Icons.devices),
                          label: Text(l10n.homeTabDevices),
                        ),
                        NavigationRailDestination(
                          icon: Badge(
                            isLabelVisible: attentionCount > 0,
                            label: Text('$attentionCount'),
                            child: const Icon(Icons.dynamic_feed_outlined),
                          ),
                          selectedIcon: Badge(
                            isLabelVisible: attentionCount > 0,
                            label: Text('$attentionCount'),
                            child: const Icon(Icons.dynamic_feed),
                          ),
                          label: Text(l10n.homeTabFeed),
                        ),
                        NavigationRailDestination(
                          icon: const Icon(Icons.folder_outlined),
                          selectedIcon: const Icon(Icons.folder),
                          label: Text(l10n.homeTabFolders),
                        ),
                      ],
                    ),
                    const VerticalDivider(width: 1),
                    Expanded(child: bodyContent),
                  ],
                ),
              );
            }

            return Scaffold(
              appBar: appBar,
              body: bodyContent,
              floatingActionButton: _buildFab(l10n),
              bottomNavigationBar: NavigationBar(
                selectedIndex: _selectedIndex,
                onDestinationSelected: (i) =>
                    setState(() => _selectedIndex = i),
                destinations: [
                  NavigationDestination(
                    icon: const Icon(Icons.devices_outlined),
                    selectedIcon: const Icon(Icons.devices),
                    label: l10n.homeTabDevices,
                  ),
                  NavigationDestination(
                    icon: Badge(
                      isLabelVisible: attentionCount > 0,
                      label: Text('$attentionCount'),
                      child: const Icon(Icons.dynamic_feed_outlined),
                    ),
                    selectedIcon: Badge(
                      isLabelVisible: attentionCount > 0,
                      label: Text('$attentionCount'),
                      child: const Icon(Icons.dynamic_feed),
                    ),
                    label: l10n.homeTabFeed,
                  ),
                  NavigationDestination(
                    icon: const Icon(Icons.folder_outlined),
                    selectedIcon: const Icon(Icons.folder),
                    label: l10n.homeTabFolders,
                  ),
                ],
              ),
            );
          },
        );
      },
    );
  }
}
