import 'dart:convert';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../l10n/l10n.dart';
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
      final l10n = context.l10n;
      final current = widget.controller.diagnostics?.effectiveDefaultDestinationRoot ?? '';
      final ctrl = TextEditingController(text: current);
      nextRoot = await showDialog<String>(
        context: context,
        builder: (ctx) => AlertDialog(
          title: Text(l10n.settingsDefaultFolder),
          content: TextField(
            controller: ctrl,
            autofocus: true,
            decoration: InputDecoration(
              labelText: l10n.approveDestPathLabel,
              hintText: Platform.isWindows
                  ? r'C:\Users\you\ORCSync'
                  : '/home/user/ORCSync',
              border: const OutlineInputBorder(),
            ),
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.of(ctx).pop(),
              child: Text(l10n.commonCancel),
            ),
            FilledButton(
              onPressed: () => Navigator.of(ctx).pop(ctrl.text.trim()),
              child: Text(l10n.commonSave),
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
          context.l10n.settingsDefaultFolderUpdated,
        );
      }
    } catch (e) {
      if (mounted) {
        showAppSnack(
          context,
          ErrorTranslator.translate(e, l10n: context.l10n).detail,
          isError: true,
        );
      }
    }
  }

  Future<void> _editDeviceName() async {
    final l10n = context.l10n;
    final ctrl = TextEditingController(text: widget.controller.myDisplayName);
    final saved = await showDialog<String>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(l10n.settingsDeviceName),
        content: TextField(
          controller: ctrl,
          autofocus: true,
          decoration: InputDecoration(
            labelText: l10n.settingsDeviceNameLabel,
            border: const OutlineInputBorder(),
          ),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(),
            child: Text(l10n.commonCancel),
          ),
          FilledButton(
            onPressed: () => Navigator.of(ctx).pop(ctrl.text.trim()),
            child: Text(l10n.commonSave),
          ),
        ],
      ),
    );
    if (saved != null && saved.isNotEmpty && saved != widget.controller.myDisplayName) {
      try {
        await widget.controller.updateDisplayName(saved);
        if (mounted) showAppSnack(context, context.l10n.settingsDeviceNameUpdated);
      } catch (e) {
        if (mounted) {
          showAppSnack(
            context,
            ErrorTranslator.translate(e, l10n: context.l10n).detail,
            isError: true,
          );
        }
      }
    }
  }

  Future<void> _editFixedPort() async {
    final l10n = context.l10n;
    final ctrl = TextEditingController(
      text: widget.controller.fixedPeerPort?.toString() ?? '',
    );
    final result = await showDialog<String>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(l10n.settingsListeningPort),
        content: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(l10n.settingsPortDialogBody),
            const SizedBox(height: 12),
            TextField(
              controller: ctrl,
              keyboardType: TextInputType.number,
              decoration: InputDecoration(
                labelText: l10n.settingsPortFieldLabel,
                hintText: l10n.settingsPortHint,
                border: const OutlineInputBorder(),
              ),
            ),
          ],
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(),
            child: Text(l10n.commonCancel),
          ),
          FilledButton(
            onPressed: () => Navigator.of(ctx).pop(ctrl.text.trim()),
            child: Text(l10n.commonApply),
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
          showAppSnack(context, context.l10n.settingsPortInvalid, isError: true);
        }
        return;
      }
    }
    try {
      await widget.controller.updateFixedPeerPort(parsedPort);
      if (mounted) {
        final s = context.l10n;
        showAppSnack(
          context,
          parsedPort == null
              ? s.settingsPortAutoSnack
              : s.settingsPortFixedSnack(parsedPort),
        );
      }
    } catch (e) {
      if (mounted) {
        showAppSnack(
          context,
          ErrorTranslator.translate(e, l10n: context.l10n).detail,
          isError: true,
        );
      }
    }
  }

  Future<void> _confirmRotateDirectLinkCredentials() async {
    final l10n = context.l10n;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(l10n.settingsResetDirectDialogTitle),
        content: Text(l10n.settingsResetDirectBody),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(false),
            child: Text(l10n.commonCancel),
          ),
          FilledButton(
            onPressed: () => Navigator.of(ctx).pop(true),
            child: Text(l10n.settingsResetDirectButton),
          ),
        ],
      ),
    );
    if (confirmed == true && mounted) {
      try {
        await widget.controller.rotateDirectLinkCredentials();
        if (mounted) {
          showAppSnack(context, context.l10n.settingsResetDirectSnack);
        }
      } catch (e) {
        if (mounted) {
          showAppSnack(
            context,
            ErrorTranslator.translate(e, l10n: context.l10n).detail,
            isError: true,
          );
        }
      }
    }
  }

  Future<void> _exportBackup() async {
    final l10n = context.l10n;
    var includeHistory = false;
    var passphrase = '';

    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => StatefulBuilder(
        builder: (ctx, setDialogState) => AlertDialog(
          key: const Key('export_backup_dialog'),
          title: Text(l10n.settingsExportBackup),
          content: SingleChildScrollView(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(l10n.settingsExportDialogBody),
                const SizedBox(height: 12),
                SwitchListTile(
                  key: const Key('export_backup_include_history_switch'),
                  contentPadding: EdgeInsets.zero,
                  title: Text(l10n.settingsExportIncludeHistory),
                  subtitle: Text(l10n.settingsExportIncludeHistorySub),
                  value: includeHistory,
                  onChanged: (v) => setDialogState(() => includeHistory = v),
                ),
                const SizedBox(height: 8),
                TextField(
                  key: const Key('export_backup_passphrase_field'),
                  obscureText: true,
                  decoration: InputDecoration(
                    labelText: l10n.settingsExportPassphraseLabel,
                    hintText: l10n.settingsExportPassphraseHint,
                    border: const OutlineInputBorder(),
                  ),
                  onChanged: (v) => setDialogState(() => passphrase = v),
                ),
              ],
            ),
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.of(ctx).pop(false),
              child: Text(l10n.commonCancel),
            ),
            FilledButton(
              key: const Key('export_backup_confirm_button'),
              onPressed: passphrase.trim().length >= 8
                  ? () => Navigator.of(ctx).pop(true)
                  : null,
              child: Text(l10n.settingsExportButton),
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
        final s = context.l10n;
        showAppSnack(
          context,
          s.settingsExportedPathSnack(
            desktopPath,
            s.commonDeviceCount(exported.trustedPeersCount),
            s.settingsSyncCount(exported.contractsCount),
          ),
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
        final s = context.l10n;
        showAppSnack(
          context,
          s.settingsExportedSnack(
            s.commonDeviceCount(exported.trustedPeersCount),
            s.settingsSyncCount(exported.contractsCount),
          ),
        );
      }
    } catch (e) {
      if (mounted) {
        showAppSnack(
          context,
          ErrorTranslator.translate(e, l10n: context.l10n).detail,
          isError: true,
        );
      }
    }
  }

  Future<void> _importBackup() async {
    ({String? path, String? content})? source;
    try {
      source = await widget.controller.platformIo.pickBackupSource();
    } catch (e) {
      if (mounted) {
        showAppSnack(
          context,
          ErrorTranslator.translate(e, l10n: context.l10n).detail,
          isError: true,
        );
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
          context.l10n.settingsImportInvalid,
          isError: true,
        );
        return;
      }
      header = decoded;
    } catch (e) {
      if (mounted) {
        showAppSnack(
          context,
          context.l10n.settingsImportReadError('$e'),
          isError: true,
        );
      }
      return;
    }
    if (!mounted) return;

    final l10n = context.l10n;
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
        title: Text(l10n.settingsImportDialogTitle),
        content: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                '${deviceLabel != null && deviceLabel.isNotEmpty ? '${l10n.settingsImportFromDevice(deviceLabel)}\n' : ''}'
                '${l10n.settingsImportCounts(peersCount, contractsCount)}'
                '${includeHistory ? l10n.settingsImportWithHistory : l10n.settingsImportWithoutHistory}.',
                style: const TextStyle(fontWeight: FontWeight.w600),
              ),
              const SizedBox(height: 10),
              Text(l10n.settingsImportDialogBody),
              if (isEncrypted) ...[
                const SizedBox(height: 12),
                TextField(
                  key: const Key('import_backup_passphrase_field'),
                  obscureText: true,
                  autofocus: true,
                  decoration: InputDecoration(
                    labelText: l10n.settingsImportPassphraseLabel,
                    border: const OutlineInputBorder(),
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
            child: Text(l10n.commonCancel),
          ),
          FilledButton(
            key: const Key('import_backup_confirm_button'),
            onPressed: () => Navigator.of(ctx).pop(true),
            child: Text(l10n.settingsImportButton),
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
      final s = context.l10n;
      showAppSnack(
        context,
        s.settingsRestoredSnack(
          s.commonDeviceCount(res.trustedPeersCount),
          s.settingsSyncCount(res.contractsCount),
        ),
      );
    } catch (e) {
      if (mounted) {
        showAppSnack(
          context,
          ErrorTranslator.translate(e, l10n: context.l10n).detail,
          isError: true,
        );
      }
    }
  }

  String _languageSubtitle(AppLocalizations l10n, Locale? locale) {
    return switch (locale?.languageCode) {
      'en' => 'English',
      'ru' => 'Русский',
      'nl' => 'Nederlands',
      _ => l10n.settingsLanguageFollowSystem,
    };
  }

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    return AnimatedBuilder(
      animation: widget.controller,
      builder: (context, _) {
        final diag = widget.controller.diagnostics;
        final t = context.orc;
        final isOnline = diag?.peerListenAddr != null &&
            diag!.peerListenAddr!.trim().isNotEmpty;

        return Scaffold(
          appBar: AppBar(title: Text(l10n.settingsTitle)),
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
                  _sectionLabel(context, l10n.settingsSectionDevice),
                  OrcCard(
                    padding: EdgeInsets.zero,
                    child: Column(
                      children: [
                        ListTile(
                          leading: const Icon(Icons.badge_outlined),
                          title: Text(l10n.settingsDeviceName),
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
                              Text(l10n.settingsNetworkAddress),
                              OrcPill(
                                label: isOnline
                                    ? l10n.statusActive
                                    : l10n.statusOffline,
                                tone: isOnline
                                    ? OrcPillTone.green
                                    : OrcPillTone.muted,
                              ),
                            ],
                          ),
                          subtitle: Padding(
                            padding: const EdgeInsets.only(top: 4),
                            child: Text(
                              diag?.peerListenAddr ?? l10n.statusOffline,
                              style: OrcTypography.mono(
                                fontSize: 12,
                                color: t.textSecondary,
                              ),
                            ),
                          ),
                          trailing: IconButton(
                            tooltip: l10n.settingsAddressCopied,
                            icon: const Icon(Icons.copy_outlined, size: 18),
                            onPressed: diag?.peerListenAddr == null
                                ? null
                                : () {
                                    Clipboard.setData(
                                      ClipboardData(
                                        text: diag!.peerListenAddr!,
                                      ),
                                    );
                                    showAppSnack(
                                      context,
                                      l10n.settingsAddressCopied,
                                    );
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
                                  l10n.settingsDeviceId,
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
                                    showAppSnack(
                                      context,
                                      l10n.settingsDeviceIdCopied,
                                    );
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
                          title: Text(l10n.settingsListeningPort),
                          subtitle: Text(
                            widget.controller.fixedPeerPort != null
                                ? l10n.settingsPortFixed(
                                    widget.controller.fixedPeerPort!,
                                  )
                                : l10n.settingsPortDefault,
                          ),
                          trailing: const Icon(Icons.chevron_right),
                          onTap: _editFixedPort,
                        ),
                        const Divider(height: 1),
                        ListTile(
                          leading: const Icon(Icons.radar),
                          title: Text(l10n.settingsWifiDiscovery),
                          subtitle: Text(l10n.settingsWifiDiscoverySub),
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(height: 18),
                  _sectionLabel(context, l10n.settingsSectionSync),
                  OrcCard(
                    padding: EdgeInsets.zero,
                    child: Column(
                      children: [
                        ListTile(
                          leading: const Icon(Icons.autorenew),
                          title: Text(l10n.settingsAutoSync),
                          subtitle: Text(l10n.settingsAutoSyncSub),
                          trailing: OrcSwitch(
                            value: widget.controller.autoSyncEnabled,
                            semanticLabel: l10n.settingsAutoSync,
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
                            title: Text(l10n.settingsBackgroundPerm),
                            subtitle: Text(
                              widget.controller.isIgnoringBatteryOptimizations
                                  ? l10n.settingsBackgroundAllowed
                                  : l10n.settingsBackgroundRestricted,
                            ),
                            trailing: widget
                                    .controller.isIgnoringBatteryOptimizations
                                ? Icon(
                                    Icons.check_circle_outline,
                                    color: t.statusGreen,
                                  )
                                : OrcButton(
                                    label: l10n.commonAllow,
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
                            title: Text(l10n.settingsResetDirectTitle),
                            subtitle: Text(l10n.settingsResetDirectSub),
                            trailing: const Icon(Icons.refresh, size: 18),
                            onTap: _confirmRotateDirectLinkCredentials,
                          ),
                        ],
                      ],
                    ),
                  ),
                  const SizedBox(height: 18),
                  _sectionLabel(context, l10n.settingsSectionStorage),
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
                            final freePart = diag?.availableArchiveBytes != null
                                ? l10n.settingsFreeSpace(
                                    formatBytes(diag!.availableArchiveBytes!),
                                  )
                                : '';
                            final subtitleText = diag == null
                                ? l10n.settingsDefaultFolderNotAvailable
                                : !isConfigured || isAppPrivate
                                    ? l10n.settingsDefaultFolderNotSet
                                    : l10n.settingsDefaultFolderConfigured(
                                        readablePath,
                                        freePart,
                                      );

                            return ListTile(
                              key: const Key(
                                'settings_default_destination_tile',
                              ),
                              leading: Icon(
                                !isConfigured || isAppPrivate
                                    ? Icons.create_new_folder_outlined
                                    : Icons.folder_outlined,
                              ),
                              title: Text(l10n.settingsDefaultFolder),
                              subtitle: Text(subtitleText),
                              isThreeLine: true,
                              trailing: Row(
                                mainAxisSize: MainAxisSize.min,
                                children: [
                                  if (effectiveDefault.isNotEmpty &&
                                      !isAppPrivate)
                                    IconButton(
                                      tooltip: l10n.commonOpenFolderTooltip,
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
                                                ? l10n
                                                    .settingsAppPrivateOpenError
                                                : l10n.commonCouldNotOpenFolder(
                                                    readablePath,
                                                  ),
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
                                        ? l10n.commonChoose
                                        : l10n.commonChange,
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
                          title: Text(l10n.presetsTitle),
                          subtitle: Text(
                            widget.controller.organizationPresets.isEmpty
                                ? l10n.settingsPresetsSubEmpty
                                : l10n.settingsPresetsSubCount(
                                    widget
                                        .controller.organizationPresets.length,
                                  ),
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
                          title: Text(l10n.fileTypesTitle),
                          subtitle: Text(
                            widget.controller.fileTypeMappings.isEmpty
                                ? l10n.settingsFileTypesSubEmpty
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
                  _sectionLabel(context, l10n.settingsSectionBackup),
                  OrcCard(
                    padding: EdgeInsets.zero,
                    child: Column(
                      children: [
                        ListTile(
                          key: const Key('settings_export_backup_tile'),
                          leading: const Icon(Icons.upload_file_outlined),
                          title: Text(l10n.settingsExportBackup),
                          subtitle: Text(l10n.settingsExportBackupSub),
                          trailing: const Icon(Icons.chevron_right),
                          onTap: _exportBackup,
                        ),
                        const Divider(height: 1),
                        ListTile(
                          key: const Key('settings_import_backup_tile'),
                          leading: const Icon(Icons.download_outlined),
                          title: Text(l10n.settingsImportBackup),
                          subtitle: Text(l10n.settingsImportBackupSub),
                          trailing: const Icon(Icons.chevron_right),
                          onTap: _importBackup,
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(height: 18),
                  _sectionLabel(context, l10n.settingsSectionAppearance),
                  OrcCard(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          l10n.settingsTheme,
                          style: TextStyle(
                            fontWeight: FontWeight.w600,
                            fontSize: 14,
                            color: t.textPrimary,
                          ),
                        ),
                        const SizedBox(height: 10),
                        OrcSegmentedControl<ThemeMode>(
                          key: const Key('theme_mode_selector'),
                          expand: true,
                          selected: widget.controller.themeMode,
                          onChanged: (mode) =>
                              widget.controller.setThemeMode(mode),
                          options: [
                            OrcSegmentOption(
                              key: const Key('theme_mode_dark'),
                              value: ThemeMode.dark,
                              label: l10n.settingsThemeDark,
                            ),
                            OrcSegmentOption(
                              key: const Key('theme_mode_light'),
                              value: ThemeMode.light,
                              label: l10n.settingsThemeLight,
                            ),
                            OrcSegmentOption(
                              key: const Key('theme_mode_system'),
                              value: ThemeMode.system,
                              label: l10n.settingsThemeSystem,
                            ),
                          ],
                        ),
                        const SizedBox(height: 16),
                        const Divider(height: 1),
                        const SizedBox(height: 14),
                        Row(
                          children: [
                            Text(
                              l10n.settingsLanguage,
                              style: TextStyle(
                                fontWeight: FontWeight.w600,
                                fontSize: 14,
                                color: t.textPrimary,
                              ),
                            ),
                            const SizedBox(width: 12),
                            Expanded(
                              child: Text(
                                _languageSubtitle(
                                  l10n,
                                  widget.controller.appLocale,
                                ),
                                textAlign: TextAlign.end,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: TextStyle(
                                  fontSize: 12.5,
                                  color: t.textSecondary,
                                ),
                              ),
                            ),
                          ],
                        ),
                        const SizedBox(height: 10),
                        OrcSegmentedControl<String>(
                          key: const Key('language_selector'),
                          expand: true,
                          selected:
                              widget.controller.appLocale?.languageCode ??
                                  'auto',
                          onChanged: (code) => widget.controller.setAppLocale(
                            code == 'auto' ? null : Locale(code),
                          ),
                          options: [
                            OrcSegmentOption(
                              key: const Key('language_auto'),
                              value: 'auto',
                              label: l10n.settingsLanguageAuto,
                            ),
                            const OrcSegmentOption(
                              key: Key('language_en'),
                              value: 'en',
                              label: 'EN',
                            ),
                            const OrcSegmentOption(
                              key: Key('language_ru'),
                              value: 'ru',
                              label: 'RU',
                            ),
                            const OrcSegmentOption(
                              key: Key('language_nl'),
                              value: 'nl',
                              label: 'NL',
                            ),
                          ],
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(height: 18),
                  _sectionLabel(context, l10n.settingsSectionDiagnostics),
                  OrcCard(
                    padding: EdgeInsets.zero,
                    child: Column(
                      children: [
                        ListTile(
                          key: const Key('settings_diagnostic_logs_tile'),
                          leading: const Icon(Icons.receipt_long_outlined),
                          title: Text(l10n.logsTitle),
                          subtitle: Text(l10n.settingsDiagnosticLogsSub),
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
                            title: Text(l10n.settingsQuitApp),
                            subtitle: Text(l10n.settingsQuitAppSub),
                            onTap: () =>
                                widget.controller.quitDesktopApplication(),
                          ),
                        ],
                      ],
                    ),
                  ),
                  const SizedBox(height: 18),
                  _sectionLabel(context, l10n.settingsSectionAbout),
                  OrcCard(
                    padding: EdgeInsets.zero,
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Padding(
                          padding: const EdgeInsets.fromLTRB(16, 14, 16, 14),
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text(
                                l10n.settingsAboutVersion(
                                  kOrcsyncAppVersion,
                                  diag?.coreVersion ?? kOrcsyncAppVersion,
                                ),
                                style: Theme.of(context)
                                    .textTheme
                                    .titleSmall
                                    ?.copyWith(fontWeight: FontWeight.w600),
                              ),
                              const SizedBox(height: 8),
                              Text(
                                l10n.settingsAboutNote,
                                style: TextStyle(
                                  fontSize: 12.5,
                                  color: t.textSecondary,
                                  height: 1.4,
                                ),
                              ),
                            ],
                          ),
                        ),
                        const Divider(height: 1),
                        ListTile(
                          key: const Key('settings_privacy_policy_tile'),
                          leading: const Icon(Icons.privacy_tip_outlined),
                          title: Text(l10n.settingsAboutPrivacyPolicy),
                          subtitle: Text(l10n.settingsAboutPrivacyPolicySub),
                          trailing: const Icon(Icons.open_in_new, size: 18),
                          onTap: () => _openAboutLink(_privacyPolicyUrl),
                        ),
                        const Divider(height: 1),
                        ListTile(
                          key: const Key('settings_website_tile'),
                          leading: const Icon(Icons.public_outlined),
                          title: Text(l10n.settingsAboutWebsite),
                          subtitle: Text(l10n.settingsAboutWebsiteSub),
                          trailing: const Icon(Icons.open_in_new, size: 18),
                          onTap: () => _openAboutLink(_websiteUrl),
                        ),
                        const Divider(height: 1),
                        ListTile(
                          key: const Key('settings_oss_licenses_tile'),
                          leading: const Icon(Icons.description_outlined),
                          title: Text(l10n.settingsAboutLicenses),
                          subtitle: Text(l10n.settingsAboutLicensesSub),
                          trailing: const Icon(Icons.chevron_right),
                          onTap: () {
                            showLicensePage(
                              context: context,
                              applicationName: 'ORCSync',
                              applicationVersion: kOrcsyncAppVersion,
                              applicationLegalese: '© 2026 ORCSoftware',
                            );
                          },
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

  static const String _privacyPolicyUrl = 'https://orcsoftware.org/orcsync/privacy/';
  static const String _websiteUrl = 'https://orcsoftware.org/orcsync/';

  Future<void> _openAboutLink(String url) async {
    final opened = await widget.controller.platformIo.openExternalUrl(url);
    if (!opened && mounted) {
      await Clipboard.setData(ClipboardData(text: url));
      if (!mounted) return;
      showAppSnack(context, context.l10n.settingsAboutLinkCopied(url));
    }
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
