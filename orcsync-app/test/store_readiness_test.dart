import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:orcsync_app/backend/desktop_ipc_backend.dart';
import 'package:orcsync_app/main.dart';
import 'package:orcsync_app/services/oss_licenses.dart';
import 'package:orcsync_app/services/platform_io_service.dart';
import 'package:orcsync_app/state/app_controller.dart';

import 'helpers/fake_orcsync_backend.dart';

void main() {
  group('Store readiness & Wave 1 guardrails', () {
    test('PlatformIoService.openExternalUrl enforces HTTPS-only URLs', () async {
      final opened = <Uri>[];
      final io = PlatformIoService(
        openExternalUrlOverride: (uri) async {
          opened.add(uri);
          return true;
        },
      );

      expect(
        await io.openExternalUrl('https://orcsoftware.org/orcsync/privacy/'),
        isTrue,
      );
      expect(opened, [Uri.parse('https://orcsoftware.org/orcsync/privacy/')]);

      for (final rejected in [
        'http://orcsoftware.org/orcsync/privacy/',
        'file:///etc/passwd',
        'javascript:alert(1)',
        'https://',
        '',
      ]) {
        expect(
          await io.openExternalUrl(rejected),
          isFalse,
          reason: 'Should reject non-HTTPS/invalid URL: $rejected',
        );
      }
      expect(opened.length, 1);
    });

    test('registerOrcsyncCoreLicenses registers Rust core attributions idempotently', () async {
      registerOrcsyncCoreLicenses();
      registerOrcsyncCoreLicenses();

      final entries = await LicenseRegistry.licenses.toList();
      final rustPackages = entries.expand((e) => e.packages).where(
            (pkg) => pkg.contains('(Rust core)'),
          );
      expect(
        rustPackages.any((pkg) => pkg.contains('rustls')),
        isTrue,
      );
      expect(
        rustPackages.any((pkg) => pkg.contains('sqlx')),
        isTrue,
      );
    });

    test('Platform configs align on org.orcsoftware.orcsync and exclude restricted Play permissions', () {
      final gradle = File('android/app/build.gradle.kts').readAsStringSync();
      expect(gradle, contains('applicationId = "org.orcsoftware.orcsync"'));
      expect(gradle, contains('abiFilters += configuredAbis'));

      final manifest =
          File('android/app/src/main/AndroidManifest.xml').readAsStringSync();
      expect(
        manifest,
        isNot(contains('REQUEST_IGNORE_BATTERY_OPTIMIZATIONS')),
      );

      final macConfig =
          File('macos/Runner/Configs/AppInfo.xcconfig').readAsStringSync();
      expect(
        macConfig,
        contains('PRODUCT_BUNDLE_IDENTIFIER = org.orcsoftware.orcsync'),
      );

      final linuxCmake = File('linux/CMakeLists.txt').readAsStringSync();
      expect(
        linuxCmake,
        contains('set(APPLICATION_ID "org.orcsoftware.orcsync")'),
      );
    });

    test('DesktopIpcBackend keeps default received folder outside MSIX-virtualized LOCALAPPDATA', () {
      expect(
        DesktopIpcBackend.resolveDefaultArchiveDirForPlatform(
          environment: const {
            'LOCALAPPDATA': r'C:\Users\Alice\AppData\Local',
            'USERPROFILE': r'C:\Users\Alice',
          },
          isWindows: true,
          fallbackDataDir: r'C:\Users\Alice\AppData\Local\orcsync',
        ),
        r'C:\Users\Alice\ORCSync',
      );
      expect(
        DesktopIpcBackend.resolveDefaultArchiveDirForPlatform(
          environment: const {
            'HOMEDRIVE': 'D:',
            'HOMEPATH': r'\Users\Bob',
          },
          isWindows: true,
          fallbackDataDir: r'D:\AppData\orcsync',
        ),
        r'D:\Users\Bob\ORCSync',
      );
      expect(
        DesktopIpcBackend.resolveDefaultArchiveDirForPlatform(
          environment: const {'HOME': '/home/alice'},
          isWindows: false,
          fallbackDataDir: '/home/alice/.local/share/orcsync',
        ),
        '/home/alice/ORCSync',
      );
    });

    testWidgets('Settings About section exposes Privacy Policy, Website, and OSS Licenses', (
      WidgetTester tester,
    ) async {
      final openedUris = <Uri>[];
      final io = PlatformIoService(
        openExternalUrlOverride: (uri) async {
          openedUris.add(uri);
          return true;
        },
      );
      final controller = AppController(
        backend: FakeOrcsyncBackend(dataDir: ''),
        platformIo: io,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      await tester.pumpWidget(OrcsyncApp(controller: controller));
      await tester.pumpAndSettle();

      await tester.tap(find.byKey(const Key('settings_button')));
      await tester.pumpAndSettle();

      final privacyTile = find.byKey(const Key('settings_privacy_policy_tile'));
      await tester.scrollUntilVisible(
        privacyTile,
        300,
        scrollable: find.byType(Scrollable).last,
      );
      await tester.pumpAndSettle();

      await tester.tap(privacyTile);
      await tester.pumpAndSettle();
      expect(
        openedUris,
        contains(Uri.parse('https://orcsoftware.org/orcsync/privacy/')),
      );

      final websiteTile = find.byKey(const Key('settings_website_tile'));
      await tester.scrollUntilVisible(
        websiteTile,
        200,
        scrollable: find.byType(Scrollable).last,
      );
      await tester.pumpAndSettle();
      await tester.tap(websiteTile);
      await tester.pumpAndSettle();
      expect(
        openedUris,
        contains(Uri.parse('https://orcsoftware.org/orcsync/')),
      );

      final licensesTile = find.byKey(const Key('settings_oss_licenses_tile'));
      await tester.scrollUntilVisible(
        licensesTile,
        200,
        scrollable: find.byType(Scrollable).last,
      );
      await tester.pumpAndSettle();
      await tester.tap(licensesTile);
      await tester.pumpAndSettle();
      expect(find.text('Licenses'), findsOneWidget);
    });
  });
}
