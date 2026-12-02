import 'package:material_ui/material_ui.dart';

import '../state/app_controller.dart';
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

  static const _titles = ['Devices', 'ORCSync', 'Folders'];

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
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

  Widget? _buildFab() {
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
        label: const Text('Pair Device'),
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
      icon: const Icon(Icons.add),
      label: const Text('New Sync'),
    );
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: widget.controller,
      builder: (context, _) {
        final c = widget.controller;

        if (c.isInitializing) {
          return const Scaffold(
            body: Center(
              child: Column(
                mainAxisSize: MainAxisSize.min,
                children: [
                  CircularProgressIndicator(),
                  SizedBox(height: 16),
                  Text('Starting ORCSync…'),
                ],
              ),
            ),
          );
        }

        if (c.startupError != null) {
          return Scaffold(
            appBar: AppBar(title: const Text('ORCSync')),
            body: EmptyStateView(
              icon: Icons.error_outline,
              title: c.startupError!.title,
              subtitle: c.startupError!.detail,
              actionLabel: 'Retry',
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
                                'Direct Link active • ${c.directLinkBannerSubtitle}',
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
                              child: const Text('End'),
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
                    _titles[_selectedIndex],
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
                    tooltip: 'Refresh',
                    icon: const Icon(Icons.refresh),
                    onPressed: () {
                      c.refreshAll();
                      c.refreshPeerReachability(discoverIfNeeded: true);
                    },
                  ),
                IconButton(
                  key: const Key('settings_button'),
                  tooltip: 'Settings',
                  icon: const Icon(Icons.settings_outlined),
                  onPressed: _openSettings,
                ),
                const SizedBox(width: 4),
              ],
            );

            if (isWide) {
              return Scaffold(
                appBar: appBar,
                floatingActionButton: _buildFab(),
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
                              tooltip: 'Settings',
                              icon: const Icon(Icons.settings_outlined),
                              onPressed: _openSettings,
                            ),
                          ),
                        ),
                      ),
                      destinations: [
                        const NavigationRailDestination(
                          icon: Icon(Icons.devices_outlined),
                          selectedIcon: Icon(Icons.devices),
                          label: Text('Devices'),
                        ),
                        NavigationRailDestination(
                          icon: Badge(
                            isLabelVisible: attentionCount > 0,
                            label: Text('$attentionCount'),
                            child: const Icon(Icons.sync_outlined),
                          ),
                          selectedIcon: Badge(
                            isLabelVisible: attentionCount > 0,
                            label: Text('$attentionCount'),
                            child: const Icon(Icons.sync),
                          ),
                          label: const Text('Sync'),
                        ),
                        const NavigationRailDestination(
                          icon: Icon(Icons.folder_outlined),
                          selectedIcon: Icon(Icons.folder),
                          label: Text('Folders'),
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
              floatingActionButton: _buildFab(),
              bottomNavigationBar: NavigationBar(
                selectedIndex: _selectedIndex,
                onDestinationSelected: (i) =>
                    setState(() => _selectedIndex = i),
                destinations: [
                  const NavigationDestination(
                    icon: Icon(Icons.devices_outlined),
                    selectedIcon: Icon(Icons.devices),
                    label: 'Devices',
                  ),
                  NavigationDestination(
                    icon: Badge(
                      isLabelVisible: attentionCount > 0,
                      label: Text('$attentionCount'),
                      child: const Icon(Icons.sync_outlined),
                    ),
                    selectedIcon: Badge(
                      isLabelVisible: attentionCount > 0,
                      label: Text('$attentionCount'),
                      child: const Icon(Icons.sync),
                    ),
                    label: 'Sync',
                  ),
                  const NavigationDestination(
                    icon: Icon(Icons.folder_outlined),
                    selectedIcon: Icon(Icons.folder),
                    label: 'Folders',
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
