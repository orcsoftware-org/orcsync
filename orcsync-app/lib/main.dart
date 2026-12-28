import 'dart:io';

import 'package:material_ui/material_ui.dart';

import 'backend/android_core_backend.dart';
import 'backend/desktop_ipc_backend.dart';
import 'backend/orcsync_backend.dart';
import 'l10n/l10n.dart';
import 'screens/home_shell.dart';
import 'services/oss_licenses.dart';
import 'state/app_controller.dart';
import 'theme/orcsync_theme.dart';

void main(List<String> args) {
  WidgetsFlutterBinding.ensureInitialized();
  registerOrcsyncCoreLicenses();
  final backend = _createPlatformBackend(args);
  final fixedPort = _parsePeerPort(args);
  final controller = AppController(backend: backend);
  controller.fixedPeerPort = fixedPort;
  runApp(OrcsyncApp(controller: controller));
}

OrcsyncBackend _createPlatformBackend(List<String> args) {
  if (Platform.isAndroid) {
    return AndroidCoreBackend();
  }
  String? dataDir;
  String? displayName;
  for (var i = 0; i < args.length - 1; i++) {
    if (args[i] == '--data-dir') dataDir = args[i + 1];
    if (args[i] == '--display-name') displayName = args[i + 1];
  }
  return DesktopIpcBackend(
    dataDir: dataDir ?? DesktopIpcBackend.resolveDefaultDataDir(),
    defaultDisplayName: displayName ?? DesktopIpcBackend.resolveDefaultDisplayName(),
  );
}

int? _parsePeerPort(List<String> args) {
  for (var i = 0; i < args.length - 1; i++) {
    if (args[i] == '--peer-port') {
      return int.tryParse(args[i + 1]);
    }
  }
  final envPort = Platform.environment['ORCSYNC_PEER_PORT'];
  return envPort != null ? int.tryParse(envPort) : null;
}

class OrcsyncApp extends StatefulWidget {
  final AppController controller;

  const OrcsyncApp({super.key, required this.controller});

  @override
  State<OrcsyncApp> createState() => _OrcsyncAppState();
}

class _OrcsyncAppState extends State<OrcsyncApp> {
  @override
  void initState() {
    super.initState();
    if (widget.controller.diagnostics == null && widget.controller.startupError == null) {
      widget.controller.initialize();
    }
  }

  @override
  void dispose() {
    widget.controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: widget.controller,
      builder: (context, _) {
        return MaterialApp(
          title: 'ORCSync',
          debugShowCheckedModeBanner: false,
          locale: widget.controller.appLocale,
          localizationsDelegates: kOrcsyncLocalizationsDelegates,
          supportedLocales: AppLocalizations.supportedLocales,
          themeMode: widget.controller.themeMode,
          theme: OrcTheme.light(),
          darkTheme: OrcTheme.dark(),
          home: HomeShell(controller: widget.controller),
        );
      },
    );
  }
}
