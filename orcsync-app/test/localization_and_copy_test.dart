import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:orcsync_app/l10n/l10n.dart';
import 'package:orcsync_app/main.dart';
import 'package:orcsync_app/models/orcsync_errors.dart';
import 'package:orcsync_app/state/app_controller.dart';

import 'helpers/fake_orcsync_backend.dart';

void main() {
  test('EN, RU, and NL ARB catalogs have 100% key parity and zero forbidden jargon', () {
    final l10nDir = Directory('lib/l10n');
    expect(l10nDir.existsSync(), isTrue);

    Map<String, String> loadStrings(String filename) {
      final raw = jsonDecode(
        File('${l10nDir.path}/$filename').readAsStringSync(),
      ) as Map<String, dynamic>;
      return {
        for (final entry in raw.entries)
          if (!entry.key.startsWith('@')) entry.key: entry.value.toString(),
      };
    }

    final en = loadStrings('app_en.arb');
    final ru = loadStrings('app_ru.arb');
    final nl = loadStrings('app_nl.arb');

    expect(en.keys.toSet(), equals(ru.keys.toSet()));
    expect(en.keys.toSet(), equals(nl.keys.toSet()));

    // ADR-0001 D1: Never use "Archive" / "архив" / "archief" in user-facing UI copy.
    final forbiddenCopy = RegExp(
      r'\b(archive|archived|archiving|архив\w*|archief\w*|blake3|mtls|udp 42024|iana|mime|tactile industrial|for this revision|_yyyymmddhhmmss)\b',
      caseSensitive: false,
      unicode: true,
    );

    for (final entry in {'en': en, 'ru': ru, 'nl': nl}.entries) {
      for (final kv in entry.value.entries) {
        expect(
          kv.value.trim(),
          isNotEmpty,
          reason: '${entry.key}:${kv.key} must not be empty',
        );
        expect(
          forbiddenCopy.hasMatch(kv.value),
          isFalse,
          reason:
              '${entry.key}:${kv.key} contains forbidden jargon/archive term: "${kv.value}"',
        );
      }
    }
  });

  test('AppController persists appLocale in app_prefs.json and reloads it', () async {
    final tmp = await Directory.systemTemp.createTemp('orcsync_locale_persist_');
    try {
      final backend1 = FakeOrcsyncBackend(dataDir: tmp.path);
      final c1 = AppController(backend: backend1, enablePeriodicRefresh: false);
      await c1.initialize();
      expect(c1.appLocale, isNull);

      await c1.setAppLocale(const Locale('ru'));
      expect(c1.appLocale, const Locale('ru'));
      c1.dispose();

      final backend2 = FakeOrcsyncBackend(dataDir: tmp.path);
      final c2 = AppController(backend: backend2, enablePeriodicRefresh: false);
      await c2.initialize();
      expect(c2.appLocale, const Locale('ru'));

      await c2.setAppLocale(const Locale('nl'));
      expect(c2.appLocale, const Locale('nl'));
      c2.dispose();

      final backend3 = FakeOrcsyncBackend(dataDir: tmp.path);
      final c3 = AppController(backend: backend3, enablePeriodicRefresh: false);
      await c3.initialize();
      expect(c3.appLocale, const Locale('nl'));

      await c3.setAppLocale(null);
      expect(c3.appLocale, isNull);
      c3.dispose();
    } finally {
      if (tmp.existsSync()) {
        tmp.deleteSync(recursive: true);
      }
    }
  });

  test('ErrorTranslator localizes messages across EN, RU, and NL', () {
    final en = resolveAppLocalizations(const Locale('en'));
    final ru = resolveAppLocalizations(const Locale('ru'));
    final nl = resolveAppLocalizations(const Locale('nl'));

    final err = const OrcsyncBackendException(
      code: 'peer_unavailable',
      disposition: 'retryable',
      message: 'Peer is unreachable at 192.168.1.9',
    );
    final tEn = ErrorTranslator.translate(err, peerName: 'Pixel', l10n: en);
    final tRu = ErrorTranslator.translate(err, peerName: 'Pixel', l10n: ru);
    final tNl = ErrorTranslator.translate(err, peerName: 'Pixel', l10n: nl);

    expect(tEn.title, en.errorPeerUnavailableTitle('Pixel'));
    expect(tRu.title, ru.errorPeerUnavailableTitle('Pixel'));
    expect(tNl.title, nl.errorPeerUnavailableTitle('Pixel'));
    expect(tRu.title, isNot(equals(tEn.title)));
    expect(tNl.title, isNot(equals(tEn.title)));
  });

  testWidgets('Settings language switcher updates OrcsyncApp live across EN, RU, and NL without overflow', (
    WidgetTester tester,
  ) async {
    tester.view.physicalSize = const Size(380, 820);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);

    final backend = FakeOrcsyncBackend(dataDir: '');
    final controller = AppController(
      backend: backend,
      enablePeriodicRefresh: false,
    );
    await controller.initialize();

    await tester.pumpWidget(OrcsyncApp(controller: controller));
    await tester.pumpAndSettle();

    // Default EN tabs
    expect(find.text('Devices'), findsWidgets);
    expect(find.text('Feed'), findsWidgets);
    expect(find.text('Folders'), findsWidgets);

    // Open Settings via top bar button
    await tester.tap(find.byKey(const Key('settings_button')));
    await tester.pumpAndSettle();

    final langSelector = find.byKey(const Key('language_selector'));
    await tester.scrollUntilVisible(
      langSelector,
      250,
      scrollable: find.byType(Scrollable).last,
    );
    await tester.pumpAndSettle();

    // Switch to Russian
    await tester.tap(find.byKey(const Key('language_ru')));
    await tester.pumpAndSettle();
    expect(controller.appLocale, const Locale('ru'));
    expect(find.text('Настройки'), findsOneWidget);
    expect(find.text('Язык'), findsOneWidget);

    // Switch to Dutch
    await tester.tap(find.byKey(const Key('language_nl')));
    await tester.pumpAndSettle();
    expect(controller.appLocale, const Locale('nl'));
    expect(find.text('Instellingen'), findsOneWidget);
    expect(find.text('Taal'), findsOneWidget);

    // Navigate back to HomeShell and verify Dutch bottom navigation labels
    await tester.tap(find.byType(BackButton));
    await tester.pumpAndSettle();
    expect(find.text('Apparaten'), findsWidgets);
    expect(find.text('Activiteit'), findsWidgets);
    expect(find.text('Mappen'), findsWidgets);

    // Switch to Russian directly via controller and verify Russian tabs
    await controller.setAppLocale(const Locale('ru'));
    await tester.pumpAndSettle();
    expect(find.text('Устройства'), findsWidgets);
    expect(find.text('Лента'), findsWidgets);
    expect(find.text('Папки'), findsWidgets);
  });
}
