import 'dart:convert';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../models/orcsync_models.dart';
import '../services/platform_io_service.dart';
import '../state/app_controller.dart';
import '../theme/orcsync_theme.dart';
import '../utils/folder_display_utils.dart';
import '../widgets/common_widgets.dart';
import '../widgets/tactile/tactile_widgets.dart';
import 'file_types_screen.dart';
import 'logs_screen.dart';
import 'presets_management_screen.dart';

class SettingsScreen extends StatefulWidget {
  final AppController controller;

  const SettingsScreen({super.key, required this.controller});

  @override
  State<SettingsScreen> createState() => _SettingsScreenState();
}

class _SettingsScreenState extends State<SettingsScreen> with WidgetsBindingObserver {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    widget.controller.refreshBatteryPermissionStatus();
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.resumed) {
      widget.controller.refreshBatteryPermissionStatus();
    }
  }
  Future<void> _changeDefaultDestinationFolder() async {
    PickedFolderResult? picked;
    var pickerUnavailable = false;
    try {
      picked = await widget.controller.platformIo.pickFolder(
        writable: true,
        preferDownloadOrSync: true,
      );
    } on SafWritePermissionDeniedException catch (e) {
      if (mounted) {
        showAppSnack(context, e.message, isError: true);
      }
      return;
    } on FolderPickerUnavailableException {
      pickerUnavailable = true;
    }
    if (!mounted) return;

    String? nextRoot = picked?.pathOrUri;
    if (nextRoot == null && pickerUnavailable && !Platform.isAndroid) {
      final current = widget.controller.diagnostics?.effectiveDefaultDestinationRoot ?? '';
      final ctrl = TextEditingController(text: current);
      nextRoot = await showDialog<String>(
        context: context,
        builder: (ctx) => AlertDialog(
          title: const Text('Default Received Folder'),
          content: TextField(
            controller: ctrl,
            autofocus: true,
            decoration: InputDecoration(
              labelText: 'Destination folder path',
              hintText: Platform.isWindows
                  ? r'C:\Users\you\ORCSync'
                  : '/home/user/ORCSync',
              border: const OutlineInputBorder(),
            ),
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.of(ctx).pop(),
              child: const Text('Cancel'),
            ),
            FilledButton(
              onPressed: () => Navigator.of(ctx).pop(ctrl.text.trim()),
              child: const Text('Save'),
            ),
          ],
        ),
      );
    }
    if (nextRoot == null || nextRoot.trim().isEmpty || !mounted) return;
    try {
      await widget.controller.setDefaultDestinationRoot(nextRoot.trim());
      if (mounted) {
        showAppSnack(
          context,
          'Default received folder updated for new syncs.',
        );
      }
    } catch (e) {
      if (mounted) {
        showAppSnack(context, ErrorTranslator.translate(e).detail, isError: true);
      }
    }
  }

  Future<void> _editDeviceName() async {
    final ctrl = TextEditingController(text: widget.controller.myDisplayName);
    final saved = await showDialog<String>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Device Name'),
        content: TextField(
          controller: ctrl,
          autofocus: true,
          decoration: const InputDecoration(
            labelText: 'Display name shown to other devices',
            border: OutlineInputBorder(),
          ),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(),
            child: const Text('Cancel'),
          ),
          FilledButton(
            onPressed: () => Navigator.of(ctx).pop(ctrl.text.trim()),
            child: const Text('Save'),
          ),
        ],
      ),
    );
    if (saved != null && saved.isNotEmpty && saved != widget.controller.myDisplayName) {
      try {
        await widget.controller.updateDisplayName(saved);
        if (mounted) showAppSnack(context, 'Device name updated');
      } catch (e) {
        if (mounted) {
          showAppSnack(context, ErrorTranslator.translate(e).detail, isError: true);
        }
      }
    }
  }

  Future<void> _editFixedPort() async {
    final ctrl = TextEditingController(
      text: widget.controller.fixedPeerPort?.toString() ?? '',
    );
    final result = await showDialog<String>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('LAN Listening Port'),
        content: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const Text(
              'Leave empty to choose an automatic port, or set a fixed port (e.g. 49210) for easier firewall setup.',
            ),
            const SizedBox(height: 12),
            TextField(
              controller: ctrl,
              keyboardType: TextInputType.number,
              decoration: const InputDecoration(
                labelText: 'Port (optional)',
                hintText: 'Automatic',
                border: OutlineInputBorder(),
              ),
            ),
          ],
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(),
            child: const Text('Cancel'),
          ),
          FilledButton(
            onPressed: () => Navigator.of(ctx).pop(ctrl.text.trim()),
            child: const Text('Apply'),
          ),
        ],
      ),
    );

    if (result == null) return;
    int? parsedPort;
    if (result.isNotEmpty) {
      parsedPort = int.tryParse(result);
      if (parsedPort == null || parsedPort < 1024 || parsedPort > 65535) {
        if (mounted) {
          showAppSnack(context, 'Please enter a port between 1024 and 65535', isError: true);
        }
        return;
      }
    }
    try {
      await widget.controller.updateFixedPeerPort(parsedPort);
      if (mounted) {
        showAppSnack(
          context,
          parsedPort == null
              ? 'Switched to automatic LAN port'
              : 'Listening on LAN port $parsedPort',
        );
      }
    } catch (e) {
      if (mounted) {
        showAppSnack(context, ErrorTranslator.translate(e).detail, isError: true);
      }
    }
  }

  Future<void> _confirmRotateDirectLinkCredentials() async {
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Reset Direct Link Credentials?'),
        content: const Text(
          'This generates a brand-new Wi-Fi Direct network name and passphrase for this phone. Other phones will need to scan your Direct Link QR once to reconnect.',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(false),
            child: const Text('Cancel'),
          ),
          FilledButton(
            onPressed: () => Navigator.of(ctx).pop(true),
            child: const Text('Reset Credentials'),
          ),
        ],
      ),
    );
    if (confirmed == true && mounted) {
      try {
        await widget.controller.rotateDirectLinkCredentials();
        if (mounted) {
          showAppSnack(
            context,
            'Direct Link credentials reset. Share your new QR next time you host.',
          );
        }
      } catch (e) {
        if (mounted) {
          showAppSnack(context, ErrorTranslator.translate(e).detail, isError: true);
        }
      }
    }
  }

  Future<void> _exportBackup() async {
    var includeHistory = false;
    var passphrase = '';

    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => StatefulBuilder(
        builder: (ctx, setDialogState) => AlertDialog(
          key: const Key('export_backup_dialog'),
          title: const Text('Export Database Backup'),
          content: SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                const Text(
                  'Saves this device\'s identity, paired devices, and sync rules to a backup file so you can restore after reinstalling or migrate to another device.',
                ),
                const SizedBox(height: 12),
                SwitchListTile(
                  key: const Key('export_backup_include_history_switch'),
                  contentPadding: EdgeInsets.zero,
                  title: const Text('Include sync history'),
                  subtitle: const Text(
                    'Include records of previously synced files & activity feed (larger file)',
                  ),
                  value: includeHistory,
                  onChanged: (v) => setDialogState(() => includeHistory = v),
                ),
                const SizedBox(height: 8),
                TextField(
                  key: const Key('export_backup_passphrase_field'),
                  obscureText: true,
                  decoration: const InputDecoration(
                    labelText: 'Encryption passphrase (optional)',
                    hintText: 'Leave blank for unencrypted JSON',
                    border: OutlineInputBorder(),
                  ),
                  onChanged: (v) => passphrase = v,
                ),
              ],
            ),
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.of(ctx).pop(false),
              child: const Text('Cancel'),
            ),
            FilledButton(
              key: const Key('export_backup_confirm_button'),
              onPressed: () => Navigator.of(ctx).pop(true),
              child: const Text('Export'),
            ),
          ],
        ),
      ),
    );
    if (confirmed != true || !mounted) return;

    final now = DateTime.now();
    final dateSlug =
        '${now.year}-${now.month.toString().padLeft(2, '0')}-${now.day.toString().padLeft(2, '0')}';
    final suggestedName = 'orcsync-backup-$dateSlug.orcsync';

    try {
      final desktopPick =
          await widget.controller.platformIo.pickDesktopBackupSavePath(
        suggestedFilename: suggestedName,
      );
      if (desktopPick.cancelled || !mounted) return;

      final desktopPath = desktopPick.path;
      if (desktopPath != null) {
        final exported = await widget.controller.exportDatabaseBackup(
          includeHistory: includeHistory,
          passphrase: passphrase,
          outputPath: desktopPath,
        );
        if (!mounted) return;
        showAppSnack(
          context,
          'Backup exported to $desktopPath (${exported.trustedPeersCount} devices, ${exported.contractsCount} syncs)',
        );
      } else {
        final exported = await widget.controller.exportDatabaseBackup(
          includeHistory: includeHistory,
          passphrase: passphrase,
        );
        if (!mounted) return;
        final saved =
            await widget.controller.platformIo.saveAndroidBackupFile(
          suggestedFilename: suggestedName,
          content: exported.backupJson,
        );
        if (saved == null || !mounted) return;
        showAppSnack(
          context,
          'Backup exported (${exported.trustedPeersCount} devices, ${exported.contractsCount} syncs)',
        );
      }
    } catch (e) {
      if (mounted) {
        showAppSnack(context, ErrorTranslator.translate(e).detail, isError: true);
      }
    }
  }

  Future<void> _importBackup() async {
    ({String? path, String? content})? source;
    try {
      source = await widget.controller.platformIo.pickBackupSource();
    } catch (e) {
      if (mounted) {
        showAppSnack(context, ErrorTranslator.translate(e).detail, isError: true);
      }
      return;
    }
    if (source == null || !mounted) return;

    Map<String, dynamic> header;
    try {
      final rawHeader =
          source.content ?? await File(source.path!).readAsString();
      if (!mounted) return;
      final decoded = jsonDecode(rawHeader);
      if (decoded is! Map<String, dynamic> ||
          decoded['format_version'] != 1) {
        showAppSnack(
          context,
          'Selected file is not a valid ORCSync backup.',
          isError: true,
        );
        return;
      }
      header = decoded;
    } catch (e) {
      if (mounted) {
        showAppSnack(
          context,
          'Could not read backup file: $e',
          isError: true,
        );
      }
      return;
    }
    if (!mounted) return;

    final isEncrypted = header['encrypted'] == true;
    final includeHistory = header['include_history'] == true;
    final deviceLabel = header['device_display_name']?.toString();
    final peersCount = (header['trusted_peers_count'] as num?)?.toInt() ?? 0;
    final contractsCount = (header['contracts_count'] as num?)?.toInt() ?? 0;
    var passphrase = '';

    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        key: const Key('import_backup_dialog'),
        title: const Text('Restore from Backup?'),
        content: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                '${deviceLabel != null && deviceLabel.isNotEmpty ? 'Backup from "$deviceLabel"\n' : ''}'
                '$peersCount paired device(s), $contractsCount sync rule(s)'
                '${includeHistory ? ' (includes sync history)' : ' (without sync history)'}.',
                style: const TextStyle(fontWeight: FontWeight.w600),
              ),
              const SizedBox(height: 10),
              const Text(
                'Restoring replaces this device\'s identity, paired devices, and sync rules with the backup contents. Files already saved on disk are never deleted.',
              ),
              if (isEncrypted) ...[
                const SizedBox(height: 12),
                TextField(
                  key: const Key('import_backup_passphrase_field'),
                  obscureText: true,
                  autofocus: true,
                  decoration: const InputDecoration(
                    labelText: 'Backup passphrase',
                    border: OutlineInputBorder(),
                  ),
                  onChanged: (v) => passphrase = v,
                ),
              ],
            ],
          ),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(false),
            child: const Text('Cancel'),
          ),
          FilledButton(
            key: const Key('import_backup_confirm_button'),
            onPressed: () => Navigator.of(ctx).pop(true),
            child: const Text('Restore Backup'),
          ),
        ],
      ),
    );
    if (confirmed != true || !mounted) return;

    try {
      final res = await widget.controller.importDatabaseBackup(
        backupJson: source.content,
        inputPath: source.path,
        passphrase: passphrase,
      );
      if (!mounted) return;
      showAppSnack(
        context,
        'Restored ${res.trustedPeersCount} device(s) and ${res.contractsCount} sync(s)',
      );
    } catch (e) {
      if (mounted) {
        showAppSnack(context, ErrorTranslator.translate(e).detail, isError: true);
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: widget.controller,
      builder: (context, _) {
        final diag = widget.controller.diagnostics;
        final t = context.orc;
        final isOnline = diag?.peerListenAddr != null &&
            diag!.peerListenAddr!.trim().isNotEmpty;

        return Scaffold(
          appBar: AppBar(title: const Text('Settings')),
          body: Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 760),
              child: ListView(
                padding: EdgeInsets.fromLTRB(
                  16,
                  14,
                  16,
                  scrollBottomPadding(context),
                ),
                children: [
                  _sectionLabel(context, 'This Device'),
                  OrcCard(
                    padding: EdgeInsets.zero,
                    child: Column(
                      children: [
                        ListTile(
                          leading: const Icon(Icons.badge_outlined),
                          title: const Text('Device Name'),
                          subtitle: Text(widget.controller.myDisplayName),
                          trailing: const Icon(Icons.edit_outlined, size: 18),
                          onTap: _editDeviceName,
                        ),
                        const Divider(height: 1),
                        ListTile(
                          leading: Padding(
                            padding: const EdgeInsets.only(top: 6),
                            child: OrcStatusLed(
                              color: isOnline
                                  ? OrcLedColor.green
                                  : OrcLedColor.muted,
                              size: 10,
                            ),
                          ),
                          title: Wrap(
                            spacing: 8,
                            runSpacing: 4,
                            crossAxisAlignment: WrapCrossAlignment.center,
                            children: [
                              const Text('LAN Address'),
                              OrcPill(
                                label: isOnline ? 'mTLS Active' : 'Offline',
                                tone: isOnline
                                    ? OrcPillTone.green
                                    : OrcPillTone.muted,
                              ),
                            ],
                          ),
                          subtitle: Padding(
                            padding: const EdgeInsets.only(top: 4),
                            child: Text(
                              diag?.peerListenAddr ?? 'Offline',
                              style: OrcTypography.mono(
                                fontSize: 12,
                                color: t.textSecondary,
                              ),
                            ),
                          ),
                          trailing: IconButton(
                            tooltip: 'Copy address',
                            icon: const Icon(Icons.copy_outlined, size: 18),
                            onPressed: diag?.peerListenAddr == null
                                ? null
                                : () {
                                    Clipboard.setData(
                                      ClipboardData(
                                        text: diag!.peerListenAddr!,
                                      ),
                                    );
                                    showAppSnack(context, 'LAN address copied');
                                  },
                          ),
                        ),
                        if (diag != null && diag.deviceId.isNotEmpty) ...[
                          const Divider(height: 1),
                          Padding(
                            padding: const EdgeInsets.fromLTRB(16, 10, 16, 12),
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                Text(
                                  'Device ID',
                                  style: TextStyle(
                                    fontSize: 12,
                                    fontWeight: FontWeight.w600,
                                    color: t.textSecondary,
                                  ),
                                ),
                                const SizedBox(height: 6),
                                OrcWell(
                                  onTap: () {
                                    Clipboard.setData(
                                      ClipboardData(text: diag.deviceId),
                                    );
                                    showAppSnack(context, 'Device ID copied');
                                  },
                                  child: Row(
                                    children: [
                                      Expanded(
                                        child: Text(
                                          diag.deviceId,
                                          maxLines: 1,
                                          overflow: TextOverflow.ellipsis,
                                          style: OrcTypography.mono(
                                            fontSize: 12,
                                            color: t.textPrimary,
                                          ),
                                        ),
                                      ),
                                      const SizedBox(width: 8),
                                      Icon(
                                        Icons.copy_outlined,
                                        size: 16,
                                        color: t.textSecondary,
                                      ),
                                    ],
                                  ),
                                ),
                              ],
                            ),
                          ),
                        ],
                        const Divider(height: 1),
                        ListTile(
                          leading: const Icon(Icons.settings_ethernet),
                          title: const Text('LAN Port'),
                          subtitle: Text(
                            widget.controller.fixedPeerPort != null
                                ? 'Fixed (${widget.controller.fixedPeerPort})'
                                : 'Default (49210)',
                          ),
                          trailing: const Icon(Icons.chevron_right),
                          onTap: _editFixedPort,
                        ),
                        const Divider(height: 1),
                        const ListTile(
                          leading: Icon(Icons.radar),
                          title: Text('Wi-Fi Discovery'),
                          subtitle: Text(
                            'UDP port 42024 • Runs on startup, Wi-Fi connect & manual scan',
                          ),
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(height: 18),
                  _sectionLabel(context, 'Sync Behavior'),
                  OrcCard(
                    padding: EdgeInsets.zero,
                    child: Column(
                      children: [
                        ListTile(
                          leading: const Icon(Icons.autorenew),
                          title: const Text('Auto-Sync on LAN'),
                          subtitle: const Text(
                            'Detect Wi-Fi connection, rediscover peers & sync automatically',
                          ),
                          trailing: OrcSwitch(
                            value: widget.controller.autoSyncEnabled,
                            semanticLabel: 'Auto-Sync on LAN',
                            onChanged: (val) =>
                                widget.controller.setAutoSyncEnabled(val),
                          ),
                          onTap: () => widget.controller.setAutoSyncEnabled(
                            !widget.controller.autoSyncEnabled,
                          ),
                        ),
                        if (Platform.isAndroid) ...[
                          const Divider(height: 1),
                          ListTile(
                            leading: Icon(
                              widget.controller.isIgnoringBatteryOptimizations
                                  ? Icons.battery_charging_full_outlined
                                  : Icons.battery_alert_outlined,
                              color: widget
                                      .controller.isIgnoringBatteryOptimizations
                                  ? t.statusGreen
                                  : t.statusAmber,
                            ),
                            title: const Text('Background Run Permission'),
                            subtitle: Text(
                              widget.controller.isIgnoringBatteryOptimizations
                                  ? 'Allowed (Unrestricted) — can detect Wi-Fi and sync in background'
                                  : 'Restricted by Android battery saver — tap to allow background Wi-Fi sync',
                            ),
                            trailing: widget
                                    .controller.isIgnoringBatteryOptimizations
                                ? Icon(
                                    Icons.check_circle_outline,
                                    color: t.statusGreen,
                                  )
                                : OrcButton(
                                    label: 'Allow',
                                    variant: OrcButtonVariant.olive,
                                    size: OrcButtonSize.xs,
                                    onPressed: () async {
                                      await widget.controller
                                          .requestBackgroundPermissions();
                                    },
                                  ),
                            onTap: () async {
                              await widget.controller
                                  .requestBackgroundPermissions();
                            },
                          ),
                        ],
                        if (widget.controller.isDirectLinkSupported) ...[
                          const Divider(height: 1),
                          ListTile(
                            key: const Key(
                              'settings_reset_direct_credentials_tile',
                            ),
                            leading: const Icon(Icons.wifi_tethering),
                            title: const Text('Reset Direct Link Credentials'),
                            subtitle: const Text(
                              'Generate a new Wi-Fi Direct network name and passphrase for this phone',
                            ),
                            trailing: const Icon(Icons.refresh, size: 18),
                            onTap: _confirmRotateDirectLinkCredentials,
                          ),
                        ],
                      ],
                    ),
                  ),
                  const SizedBox(height: 18),
                  _sectionLabel(context, 'Storage & Organization'),
                  OrcCard(
                    padding: EdgeInsets.zero,
                    child: Column(
                      children: [
                        Builder(
                          builder: (context) {
                            final effectiveDefault =
                                diag?.effectiveDefaultDestinationRoot ?? '';
                            final safOnly =
                                widget.controller.requireSafTargetsOnly;
                            final isConfigured =
                                (diag?.defaultDestinationIsConfigured ??
                                        false) &&
                                    (!safOnly ||
                                        effectiveDefault
                                            .toLowerCase()
                                            .startsWith('content://'));
                            final isAppPrivate =
                                (diag?.defaultDestinationIsAppPrivate ??
                                        false) ||
                                    (safOnly && !isConfigured);
                            final readablePath = effectiveDefault.isNotEmpty
                                ? formatReadableFolderPath(effectiveDefault)
                                : '';
                            final subtitleText = diag == null
                                ? 'Not available'
                                : !isConfigured || isAppPrivate
                                    ? 'Not set — choose a shared folder on this device. Received files are never saved into app-private storage.\nUsed for new incoming syncs.'
                                    : '$readablePath'
                                        '${diag.availableArchiveBytes != null ? " • ${formatBytes(diag.availableArchiveBytes!)} free" : ""}'
                                        '\nUsed for new incoming syncs. Existing syncs stay in their current folders.';

                            return ListTile(
                              key: const Key(
                                'settings_default_destination_tile',
                              ),
                              leading: Icon(
                                !isConfigured || isAppPrivate
                                    ? Icons.create_new_folder_outlined
                                    : Icons.folder_outlined,
                              ),
                              title: const Text('Default Received Folder'),
                              subtitle: Text(subtitleText),
                              isThreeLine: true,
                              trailing: Row(
                                mainAxisSize: MainAxisSize.min,
                                children: [
                                  if (effectiveDefault.isNotEmpty &&
                                      !isAppPrivate)
                                    IconButton(
                                      tooltip: 'Open folder in file explorer',
                                      icon: const Icon(
                                        Icons.folder_open_outlined,
                                      ),
                                      onPressed: () async {
                                        final outcome = await widget.controller
                                            .openFolderInExplorerDetailed(
                                          effectiveDefault,
                                        );
                                        if (outcome !=
                                                OpenFolderOutcome.opened &&
                                            context.mounted) {
                                          showAppSnack(
                                            context,
                                            outcome ==
                                                    OpenFolderOutcome
                                                        .appPrivateInaccessible
                                                ? 'This folder is in app-private storage. Choose a shared folder instead.'
                                                : 'Could not open folder in your file manager ($readablePath)',
                                            isError: true,
                                          );
                                        }
                                      },
                                    ),
                                  OrcButton(
                                    key: const Key(
                                      'change_default_destination_button',
                                    ),
                                    label: !isConfigured || isAppPrivate
                                        ? 'Choose'
                                        : 'Change',
                                    variant: OrcButtonVariant.steel,
                                    size: OrcButtonSize.xs,
                                    onPressed: _changeDefaultDestinationFolder,
                                  ),
                                ],
                              ),
                            );
                          },
                        ),
                        const Divider(height: 1),
                        ListTile(
                          leading: const Icon(Icons.style_outlined),
                          title: const Text('Organization Presets'),
                          subtitle: Text(
                            widget.controller.organizationPresets.isEmpty
                                ? 'Manage destination layout presets'
                                : '${widget.controller.organizationPresets.length} saved presets',
                          ),
                          trailing: const Icon(Icons.chevron_right),
                          onTap: () {
                            Navigator.of(context).push(
                              MaterialPageRoute<void>(
                                builder: (_) => PresetsManagementScreen(
                                  controller: widget.controller,
                                ),
                              ),
                            );
                          },
                        ),
                        const Divider(height: 1),
                        ListTile(
                          leading: const Icon(Icons.category_outlined),
                          title: const Text('File Types (Categories)'),
                          subtitle: Text(
                            widget.controller.fileTypeMappings.isEmpty
                                ? 'Customize PHOTO, VIDEO, AUDIO, DOCUMENT & custom types'
                                : widget.controller.fileTypeMappings
                                    .where((f) => !f.isSystemFallback)
                                    .map((f) => f.categoryName)
                                    .join(', '),
                          ),
                          trailing: const Icon(Icons.chevron_right),
                          onTap: () {
                            Navigator.of(context).push(
                              MaterialPageRoute<void>(
                                builder: (_) => FileTypesScreen(
                                  controller: widget.controller,
                                ),
                              ),
                            );
                          },
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(height: 18),
                  _sectionLabel(context, 'Backup & Restore'),
                  OrcCard(
                    padding: EdgeInsets.zero,
                    child: Column(
                      children: [
                        ListTile(
                          key: const Key('settings_export_backup_tile'),
                          leading: const Icon(Icons.upload_file_outlined),
                          title: const Text('Export Database Backup'),
                          subtitle: const Text(
                            'Save paired devices, syncs, and optional sync history to a file',
                          ),
                          trailing: const Icon(Icons.chevron_right),
                          onTap: _exportBackup,
                        ),
                        const Divider(height: 1),
                        ListTile(
                          key: const Key('settings_import_backup_tile'),
                          leading: const Icon(Icons.download_outlined),
                          title: const Text('Import Database Backup'),
                          subtitle: const Text(
                            'Restore trusted devices and sync rules from a backup file',
                          ),
                          trailing: const Icon(Icons.chevron_right),
                          onTap: _importBackup,
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(height: 18),
                  _sectionLabel(context, 'Appearance'),
                  OrcCard(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          'Theme',
                          style: TextStyle(
                            fontWeight: FontWeight.w600,
                            fontSize: 14,
                            color: t.textPrimary,
                          ),
                        ),
                        const SizedBox(height: 4),
                        Text(
                          'Tactile Industrial Utility palette (Dark by default)',
                          style: TextStyle(
                            fontSize: 12.5,
                            color: t.textSecondary,
                          ),
                        ),
                        const SizedBox(height: 12),
                        OrcSegmentedControl<ThemeMode>(
                          key: const Key('theme_mode_selector'),
                          expand: true,
                          selected: widget.controller.themeMode,
                          onChanged: (mode) =>
                              widget.controller.setThemeMode(mode),
                          options: const [
                            OrcSegmentOption(
                              key: Key('theme_mode_dark'),
                              value: ThemeMode.dark,
                              label: 'Dark',
                            ),
                            OrcSegmentOption(
                              key: Key('theme_mode_light'),
                              value: ThemeMode.light,
                              label: 'Light',
                            ),
                            OrcSegmentOption(
                              key: Key('theme_mode_system'),
                              value: ThemeMode.system,
                              label: 'System',
                            ),
                          ],
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(height: 18),
                  _sectionLabel(context, 'Diagnostics'),
                  OrcCard(
                    padding: EdgeInsets.zero,
                    child: Column(
                      children: [
                        ListTile(
                          key: const Key('settings_diagnostic_logs_tile'),
                          leading: const Icon(Icons.receipt_long_outlined),
                          title: const Text('Diagnostic Logs'),
                          subtitle: const Text(
                            'View live runtime & audit logs, filter, copy, or export',
                          ),
                          trailing: const Icon(Icons.chevron_right),
                          onTap: () {
                            Navigator.of(context).push(
                              MaterialPageRoute<void>(
                                builder: (_) =>
                                    LogsScreen(controller: widget.controller),
                              ),
                            );
                          },
                        ),
                        if (Platform.isWindows ||
                            Platform.isLinux ||
                            Platform.isMacOS) ...[
                          const Divider(height: 1),
                          ListTile(
                            key: const Key('settings_quit_app_tile'),
                            leading: Icon(
                              Icons.power_settings_new,
                              color: t.statusRed,
                            ),
                            title: const Text('Quit ORCSync Completely'),
                            subtitle: const Text(
                              'Stop the background sync service and close the app (useful before upgrading)',
                            ),
                            onTap: () =>
                                widget.controller.quitDesktopApplication(),
                          ),
                        ],
                      ],
                    ),
                  ),
                  const SizedBox(height: 18),
                  _sectionLabel(context, 'About ORCSync'),
                  OrcCard(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          'ORCSync App $kOrcsyncAppVersion • Core ${diag?.coreVersion ?? kOrcsyncAppVersion}',
                          style: Theme.of(context)
                              .textTheme
                              .titleSmall
                              ?.copyWith(fontWeight: FontWeight.w600),
                        ),
                        const SizedBox(height: 4),
                        Text(
                          'Backend: ${widget.controller.backend.backendLabel}',
                          style: TextStyle(
                            fontSize: 12.5,
                            color: t.textSecondary,
                          ),
                        ),
                        const SizedBox(height: 10),
                        Text(
                          'ORCSync saves observed and successfully read file versions. Deleting a file on the sending device never deletes copies already saved on the receiving device.',
                          style: TextStyle(
                            fontSize: 12.5,
                            color: t.textSecondary,
                            height: 1.4,
                          ),
                        ),
                      ],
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

  Widget _sectionLabel(BuildContext context, String text) {
    final t = context.orc;
    return Padding(
      padding: const EdgeInsets.fromLTRB(4, 2, 4, 8),
      child: Text(
        text.toUpperCase(),
        style: TextStyle(
          fontSize: 11.5,
          letterSpacing: 0.8,
          color: t.amberText,
          fontWeight: FontWeight.w700,
        ),
      ),
    );
  }
}
