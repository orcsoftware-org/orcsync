import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/gestures.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:orcsync_app/main.dart';
import 'package:orcsync_app/models/orcsync_models.dart';
import 'package:orcsync_app/screens/approve_contract_screen.dart';
import 'package:orcsync_app/screens/device_detail_screen.dart';
import 'package:orcsync_app/screens/devices_screen.dart';
import 'package:orcsync_app/screens/folders_screen.dart';
import 'package:orcsync_app/screens/home_shell.dart';
import 'package:orcsync_app/screens/new_sync_wizard.dart';
import 'package:orcsync_app/screens/sync_screen.dart';
import 'package:orcsync_app/services/platform_io_service.dart';
import 'package:orcsync_app/state/app_controller.dart';
import 'package:orcsync_app/theme/orcsync_theme.dart';
import 'package:orcsync_app/widgets/tactile/tactile_widgets.dart';

import 'helpers/fake_orcsync_backend.dart';

class _FakeWizardPlatformIo extends PlatformIoService {
  PickedFolderResult? picked;
  bool lastPreferDownloadOrSync = false;

  _FakeWizardPlatformIo({this.picked});

  @override
  Future<PickedFolderResult?> pickFolder({
    bool writable = false,
    bool preferDownloadOrSync = false,
  }) async {
    lastPreferDownloadOrSync = preferDownloadOrSync;
    return picked;
  }
}

Map<String, dynamic> _contractJson({
  required String contractId,
  required String sourceDeviceId,
  required String targetDeviceId,
  required String label,
  String state = 'active',
}) {
  return normalizeTestContractJson({
    'contract_id': contractId,
    'revision': 1,
    'source_device_id': sourceDeviceId,
    'target_device_id': targetDeviceId,
    'state': state,
    'document_json': jsonEncode({
      'schema_version': 2,
      'protocol_version': 1,
      'contract_id': contractId,
      'revision': 1,
      'source_device_id': sourceDeviceId,
      'target_device_id': targetDeviceId,
      'source_mappings': [
        {
          'mapping_id': 'map_1',
          'label': label,
          'selection_start_mode': 'include_existing',
          'rename_policy': 'create_new_entry',
          'include_extensions': <String>[],
          'offered_metadata_fields': <String>[],
        },
      ],
      'target_terms': <String, dynamic>{},
    }),
  });
}

void main() {
  test('AppController persists Tactile v3 themeMode in app_prefs.json and reloads it', () async {
    final tmp = await Directory.systemTemp.createTemp('orcsync_theme_persist_');
    try {
      final backend1 = FakeOrcsyncBackend(dataDir: tmp.path);
      final ctrl1 = AppController(
        backend: backend1,
        enablePeriodicRefresh: false,
      );
      await ctrl1.initialize();
      expect(ctrl1.themeMode, ThemeMode.dark);

      await ctrl1.setThemeMode(ThemeMode.light);
      expect(ctrl1.themeMode, ThemeMode.light);
      ctrl1.dispose();

      final prefsFile = File('${tmp.path}/app_prefs.json');
      expect(await prefsFile.exists(), isTrue);
      final raw = jsonDecode(await prefsFile.readAsString()) as Map<String, dynamic>;
      expect(raw['theme_mode'], 'light');

      final backend2 = FakeOrcsyncBackend(dataDir: tmp.path);
      final ctrl2 = AppController(
        backend: backend2,
        enablePeriodicRefresh: false,
      );
      await ctrl2.initialize();
      expect(ctrl2.themeMode, ThemeMode.light);
      ctrl2.dispose();
    } finally {
      await tmp.delete(recursive: true);
    }
  });

  testWidgets(
    'Tactile v3 defaults to Dark theme and switches to Light in Settings',
    (tester) async {
      final backend = FakeOrcsyncBackend(dataDir: '');
      final controller = AppController(
        backend: backend,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      await tester.pumpWidget(OrcsyncApp(controller: controller));
      await tester.pumpAndSettle();

      // Default theme is Tactile Dark
      expect(controller.themeMode, ThemeMode.dark);
      final scaffoldCtx = tester.element(find.byType(Scaffold).first);
      expect(scaffoldCtx.orc.brightness, Brightness.dark);
      expect(scaffoldCtx.orc.scaffoldBg, OrcThemeTokens.dark.scaffoldBg);

      // Open Settings and switch to Light theme
      await tester.tap(find.byKey(const Key('settings_button')));
      await tester.pumpAndSettle();

      await tester.scrollUntilVisible(
        find.byKey(const Key('theme_mode_light')),
        250,
        scrollable: find.byType(Scrollable).last,
      );
      await tester.tap(find.byKey(const Key('theme_mode_light')));
      await tester.pumpAndSettle();

      expect(controller.themeMode, ThemeMode.light);
      final settingsCtx =
          tester.element(find.byKey(const Key('theme_mode_selector')));
      expect(settingsCtx.orc.brightness, Brightness.light);
      expect(settingsCtx.orc.scaffoldBg, OrcThemeTokens.light.scaffoldBg);
    },
  );

  testWidgets(
    '3-Tab Spatial IA opens on center Sync tab and switches contextual FABs on mobile & desktop',
    (tester) async {
      tester.view.physicalSize = const Size(390, 844);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.resetPhysicalSize);

      final backend = FakeOrcsyncBackend(dataDir: '');
      final controller = AppController(
        backend: backend,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      await tester.pumpWidget(OrcsyncApp(controller: controller));
      await tester.pumpAndSettle();

      // Default center Feed tab -> New Sync FAB, no Archive copy
      expect(find.byType(NavigationBar), findsOneWidget);
      expect(find.text('Feed'), findsOneWidget);
      expect(find.text('Sync'), findsNothing);
      expect(find.byKey(const Key('new_sync_fab')), findsOneWidget);
      expect(find.byKey(const Key('pair_device_fab')), findsNothing);
      expect(find.text('No sync activity yet'), findsOneWidget);
      expect(find.textContaining('Archive'), findsNothing);

      // Left tab: Devices -> Pair Device FAB
      await tester.tap(find.text('Devices'));
      await tester.pumpAndSettle();
      expect(find.byKey(const Key('pair_device_fab')), findsOneWidget);
      expect(find.byKey(const Key('new_sync_fab')), findsNothing);

      // Right tab: Folders -> New Sync FAB
      await tester.tap(find.text('Folders'));
      await tester.pumpAndSettle();
      expect(find.byKey(const Key('new_sync_fab')), findsOneWidget);
      expect(find.byKey(const Key('pair_device_fab')), findsNothing);

      // Resize to desktop (>=800dp) -> NavigationRail
      tester.view.physicalSize = const Size(1200, 800);
      await tester.pumpAndSettle();
      expect(find.byType(NavigationRail), findsOneWidget);
      expect(find.byType(NavigationBar), findsNothing);
    },
  );

  testWidgets(
    'Sync Feed paginates via QuerySyncFeed, filters Needs Attention, dismisses errors, and jumps to Devices tab',
    (tester) async {
      final now = DateTime.now().toUtc();
      final events = <Map<String, dynamic>>[];
      for (var seq = 1; seq <= 35; seq++) {
        final isError = seq == 35;
        events.add({
          'seq_no': seq,
          'event_id': 'ev_$seq',
          'event_kind': isError ? 'transfer_error' : 'transfer_batch_received',
          'direction': isError ? 'outgoing' : 'incoming',
          'severity': isError ? 'error' : 'success',
          'action_state': isError ? 'open' : 'none',
          'contract_id': 'ctr_1',
          'peer_device_id': 'dev_peer_1',
          'mapping_label': 'Camera Photos',
          'title': isError ? 'Failed to send Work Docs' : 'Received batch #$seq',
          'detail': isError ? 'Peer unreachable on Wi-Fi' : '2 files · 4.2 MB',
          'payload_json': jsonEncode({
            'file_count': 2,
            'sample_files': ['IMG_$seq.jpg'],
          }),
          'created_at': now.subtract(Duration(minutes: 40 - seq)).toIso8601String(),
          'updated_at': now.subtract(Duration(minutes: 40 - seq)).toIso8601String(),
        });
      }

      final backend = FakeOrcsyncBackend(
        peers: [
          normalizeTestPeerJson({
            'device_id': 'dev_peer_1',
            'display_name': 'Pixel 9',
            'local_alias': 'My Phone',
            'cert_fingerprint_blake3': 'a' * 64,
            'endpoint_addr': '192.168.1.42:49210',
          }),
        ],
        contracts: [
          _contractJson(
            contractId: 'ctr_1',
            sourceDeviceId: 'dev_peer_1',
            targetDeviceId: 'dev_me',
            label: 'Camera Photos',
          ),
        ],
        syncFeedEvents: events,
      );

      final controller = AppController(
        backend: backend,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      await tester.pumpWidget(OrcsyncApp(controller: controller));
      await tester.pumpAndSettle();

      // First page loads 30 items (seq 35..6), hasMore = true
      expect(controller.feedEvents.length, 30);
      expect(controller.feedHasMore, isTrue);
      expect(find.text('Failed to send Work Docs'), findsOneWidget);
      expect(find.byKey(const Key('feed_filter_attention')), findsOneWidget);
      // Uses custom peer alias ("My Phone") in feed cards & jump pill
      expect(find.text('My Phone'), findsWidgets);

      // Load earlier page -> pulls remaining 5 events (seq 5..1)
      await controller.loadMoreSyncFeed();
      await tester.pumpAndSettle();
      expect(controller.feedEvents.length, 35);
      expect(controller.feedHasMore, isFalse);

      // Filter to Needs Attention -> shows only open error card
      await tester.tap(find.byKey(const Key('feed_filter_attention')));
      await tester.pumpAndSettle();
      expect(find.text('Failed to send Work Docs'), findsOneWidget);
      expect(find.text('Received batch #34'), findsNothing);

      // Dismiss error event -> invokes dismiss_feed_event
      await tester.tap(find.byKey(const Key('feed_dismiss_ev_35')));
      await tester.pumpAndSettle();
      expect(
        backend.sentCommands.any(
          (c) => c['cmd'] == 'dismiss_feed_event' && c['event_id'] == 'ev_35',
        ),
        isTrue,
      );

      // Switch back to All Activity and tap Device jump pill -> switches to Devices tab & expands peer
      await tester.tap(find.byKey(const Key('feed_filter_all')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('feed_peer_jump_ev_34')));
      await tester.pumpAndSettle();

      expect(find.byKey(const Key('peer_accordion_dev_peer_1')), findsOneWidget);
      expect(find.byKey(const Key('peer_detail_btn_dev_peer_1')), findsOneWidget);
    },
  );

  testWidgets(
    'DeviceDetailScreen edits peer alias and prompts ADR-0002 reorganization when contracts use {peer_name}',
    (tester) async {
      final backend = FakeOrcsyncBackend(
        peers: [
          normalizeTestPeerJson({
            'device_id': 'dev_pixel',
            'display_name': 'Pixel 9',
            'cert_fingerprint_blake3': 'b' * 64,
            'endpoint_addr': '192.168.1.55:49210',
          }),
        ],
        contracts: [
          _contractJson(
            contractId: 'ctr_rx_1',
            sourceDeviceId: 'dev_pixel',
            targetDeviceId: 'dev_me',
            label: 'Camera Roll',
          ),
        ],
        affectedAliasContractIds: ['ctr_rx_1'],
      );

      final controller = AppController(
        backend: backend,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      await tester.pumpWidget(
        MaterialApp(
          theme: OrcTheme.dark(),
          home: DeviceDetailScreen(
            controller: controller,
            peerDeviceId: 'dev_pixel',
          ),
        ),
      );
      await tester.pumpAndSettle();

      // Open Edit Alias dialog and save new alias
      await tester.tap(find.byKey(const Key('edit_peer_alias_button')));
      await tester.pumpAndSettle();
      await tester.enterText(
        find.byKey(const Key('peer_alias_text_field')),
        'Work Phone',
      );
      await tester.tap(find.byKey(const Key('peer_alias_save_button')));
      await tester.pumpAndSettle();

      // Verify set_peer_alias sent & ADR-0002 reorganization dialog shown
      expect(
        backend.sentCommands.any(
          (c) =>
              c['cmd'] == 'set_peer_alias' &&
              c['peer_device_id'] == 'dev_pixel' &&
              c['alias'] == 'Work Phone',
        ),
        isTrue,
      );
      expect(find.byKey(const Key('alias_reorganize_dialog')), findsOneWidget);

      await tester.tap(find.byKey(const Key('alias_reorganize_now_button')));
      await tester.pumpAndSettle();

      expect(
        backend.sentCommands.any(
          (c) =>
              c['cmd'] == 'validate_contract_destination' &&
              c['contract_id'] == 'ctr_rx_1',
        ),
        isTrue,
      );
      expect(find.text('Work Phone'), findsWidgets);
      expect(find.text('Device name: Pixel 9'), findsOneWidget);

      controller.dispose();
    },
  );

  testWidgets(
    'FoldersScreen filters All, Receiving, and Sending cards cleanly',
    (tester) async {
      final backend = FakeOrcsyncBackend(
        peers: [
          normalizeTestPeerJson({
            'device_id': 'dev_peer',
            'display_name': 'Laptop',
            'cert_fingerprint_blake3': 'c' * 64,
          }),
        ],
        collections: [
          normalizeTestCollectionJson({
            'collection_id': 'col_out',
            'label': 'Work Docs',
            'local_path': '/home/user/Work',
            'indexed_files_count': 42,
          }),
        ],
        contracts: [
          _contractJson(
            contractId: 'ctr_in',
            sourceDeviceId: 'dev_peer',
            targetDeviceId: 'dev_me',
            label: 'Camera Photos',
          ),
          _contractJson(
            contractId: 'ctr_out',
            sourceDeviceId: 'dev_me',
            targetDeviceId: 'dev_peer',
            label: 'Work Docs',
          ),
        ],
        bindingsByContract: {
          'ctr_out': {
            'source_bindings': {'map_1': 'col_out'},
            'target_endpoints': <String, String>{},
          },
          'ctr_in': {
            'source_bindings': <String, String>{},
            'target_endpoints': {'map_1': '/home/user/Saved/Camera'},
          },
        },
      );

      final controller = AppController(
        backend: backend,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      await tester.pumpWidget(
        MaterialApp(
          theme: OrcTheme.dark(),
          home: Scaffold(body: FoldersScreen(controller: controller)),
        ),
      );
      await tester.pumpAndSettle();

      expect(find.byKey(const Key('receiving_folder_card_ctr_in')), findsOneWidget);
      expect(find.byKey(const Key('sending_folder_card_ctr_out')), findsOneWidget);

      await tester.tap(find.byKey(const Key('folders_filter_receiving')));
      await tester.pumpAndSettle();
      expect(find.byKey(const Key('receiving_folder_card_ctr_in')), findsOneWidget);
      expect(find.byKey(const Key('sending_folder_card_ctr_out')), findsNothing);

      await tester.tap(find.byKey(const Key('folders_filter_sending')));
      await tester.pumpAndSettle();
      expect(find.byKey(const Key('receiving_folder_card_ctr_in')), findsNothing);
      expect(find.byKey(const Key('sending_folder_card_ctr_out')), findsOneWidget);

      controller.dispose();
    },
  );

  testWidgets(
    'DevicesScreen arranges incoming rules left-aligned before outgoing rules right-aligned with Receiving/Sending pills',
    (tester) async {
      tester.view.physicalSize = const Size(400, 900);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.resetPhysicalSize);

      final backend = FakeOrcsyncBackend(
        peers: [
          normalizeTestPeerJson({
            'device_id': 'dev_desktop',
            'display_name': 'Cable Desktop',
            'cert_fingerprint_blake3': 'c' * 64,
          }),
        ],
        contracts: [
          // Intentionally list outgoing BEFORE incoming to verify DevicesScreen groups incoming first
          _contractJson(
            contractId: 'ctr_send_first',
            sourceDeviceId: 'dev_me',
            targetDeviceId: 'dev_desktop',
            label: 'Work Docs',
          ),
          _contractJson(
            contractId: 'ctr_recv_second',
            sourceDeviceId: 'dev_desktop',
            targetDeviceId: 'dev_me',
            label: 'Camera Roll',
          ),
        ],
      );

      final controller = AppController(
        backend: backend,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      await tester.pumpWidget(
        MaterialApp(
          theme: OrcTheme.dark(),
          home: Scaffold(
            body: DevicesScreen(
              controller: controller,
              focusedPeerId: 'dev_desktop',
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      final recvCard = find.byKey(const Key('peer_rule_card_ctr_recv_second'));
      final sendCard = find.byKey(const Key('peer_rule_card_ctr_send_first'));
      expect(recvCard, findsOneWidget);
      expect(sendCard, findsOneWidget);

      final recvRect = tester.getRect(recvCard);
      final sendRect = tester.getRect(sendCard);
      // Incoming appears before Sending vertically
      expect(recvRect.top, lessThan(sendRect.top));
      // Incoming is aligned left, Sending is aligned right
      expect(recvRect.left, lessThan(sendRect.left));
      expect(recvRect.right, lessThan(sendRect.right));

      // Clear directional pills and received/sent status copy
      expect(find.descendant(of: recvCard, matching: find.text('Receiving')), findsOneWidget);
      expect(find.descendant(of: recvCard, matching: find.text('0 files received')), findsOneWidget);
      expect(find.descendant(of: sendCard, matching: find.text('Sending')), findsOneWidget);
      expect(find.descendant(of: sendCard, matching: find.text('0 files sent')), findsOneWidget);

      controller.dispose();
    },
  );

  testWidgets(
    'CollisionPolicyPicker updates preview & sends collision_policy; NewSyncWizard detects same-peer loops vs cross-peer relays',
    (tester) async {
      final backend = FakeOrcsyncBackend(
        peers: [
          normalizeTestPeerJson({
            'device_id': 'dev_a',
            'display_name': 'Device A',
            'cert_fingerprint_blake3': 'd' * 64,
          }),
          normalizeTestPeerJson({
            'device_id': 'dev_b',
            'display_name': 'Device B',
            'cert_fingerprint_blake3': 'e' * 64,
          }),
          normalizeTestPeerJson({
            'device_id': 'dev_c',
            'display_name': 'Device C',
            'cert_fingerprint_blake3': 'f' * 64,
          }),
        ],
        collections: [
          normalizeTestCollectionJson({
            'collection_id': 'col_shared',
            'label': 'Shared Inbox',
            'local_path': '/home/user/Saved/FromA',
          }),
        ],
        contracts: [
          _contractJson(
            contractId: 'ctr_rx_from_a',
            sourceDeviceId: 'dev_a',
            targetDeviceId: 'dev_me',
            label: 'From A',
          ),
          _contractJson(
            contractId: 'ctr_tx_to_c',
            sourceDeviceId: 'dev_me',
            targetDeviceId: 'dev_c',
            label: 'Shared Inbox',
          ),
        ],
        bindingsByContract: {
          'ctr_rx_from_a': {
            'source_bindings': <String, String>{},
            'target_endpoints': {'map_1': '/home/user/Saved/FromA'},
          },
          'ctr_tx_to_c': {
            'source_bindings': {'map_1': 'col_shared'},
            'target_endpoints': <String, String>{},
          },
        },
        presets: FakeOrcsyncBackend.defaultPresets(),
      );

      final controller = AppController(
        backend: backend,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      // 1. NewSyncWizard: sharing /home/user/Saved/FromA back to Device A -> blocking error card
      await tester.pumpWidget(
        MaterialApp(
          theme: OrcTheme.dark(),
          home: NewSyncWizardScreen(
            controller: controller,
            initialPeerId: 'dev_a',
          ),
        ),
      );
      await tester.pumpAndSettle();

      expect(find.byKey(const Key('cycle_overlap_error_card')), findsOneWidget);
      final sendBtnBlocked = tester.widget<FilledButton>(
        find.byKey(const Key('send_sync_request_button')),
      );
      expect(sendBtnBlocked.onPressed, isNull);

      // Switching target to Device B -> non-blocking cross-peer relay info card & Submit enabled
      await tester.tap(find.text('Device B'));
      await tester.pumpAndSettle();

      expect(find.byKey(const Key('cycle_overlap_error_card')), findsNothing);
      expect(find.byKey(const Key('cross_peer_relay_info_card')), findsOneWidget);
      final sendBtnAllowed = tester.widget<FilledButton>(
        find.byKey(const Key('send_sync_request_button')),
      );
      expect(sendBtnAllowed.onPressed, isNotNull);

      // 2. ApproveContractScreen: CollisionPolicyPicker updates live preview and passes collision_policy
      final incoming = makeTestContractModel(
        contractId: 'ctr_prop_col',
        sourceDeviceId: 'dev_b',
        targetDeviceId: 'dev_me',
        state: ContractStateDto.proposed,
        documentJson: jsonEncode({
          'schema_version': 2,
          'protocol_version': 1,
          'contract_id': 'ctr_prop_col',
          'revision': 1,
          'source_device_id': 'dev_b',
          'target_device_id': 'dev_me',
          'source_mappings': [
            {
              'mapping_id': 'map_1',
              'label': 'Phone Pics',
              'selection_start_mode': 'include_existing',
              'rename_policy': 'create_new_entry',
              'include_extensions': <String>[],
              'offered_metadata_fields': <String>[],
            },
          ],
          'target_terms': <String, dynamic>{},
        }),
      );

      await tester.pumpWidget(
        MaterialApp(
          key: UniqueKey(),
          theme: OrcTheme.dark(),
          home: ApproveContractScreen(
            controller: controller,
            contract: incoming,
          ),
        ),
      );
      await tester.pumpAndSettle();

      await tester.scrollUntilVisible(
        find.byKey(const Key('collision_policy_rename_and_replace')),
        250,
        scrollable: find.byType(Scrollable).last,
      );
      await tester.tap(find.byKey(const Key('collision_policy_rename_and_replace')));
      await tester.pumpAndSettle();

      expect(
        find.textContaining('Latest: photo.jpg'),
        findsOneWidget,
      );

      await tester.tap(find.byKey(const Key('approve_contract_button')));
      await tester.pumpAndSettle();

      final approveCmd = backend.sentCommands.firstWhere(
        (c) => c['cmd'] == 'target_approve_contract',
      );
      expect(approveCmd['collision_policy'], 'rename_and_replace');

      controller.dispose();
    },
  );

  testWidgets(
    'Peer reachability refresh shows subtle top-bar loader without flashing Checking on device cards, and Sync/Folders headers stay clean without legends or arrows',
    (tester) async {
      final probeGate = Completer<Map<String, dynamic>>();
      late FakeOrcsyncBackend backend;
      backend = FakeOrcsyncBackend(
        peers: [
          normalizeTestPeerJson({
            'device_id': 'dev_peer_1',
            'display_name': 'Desktop Box',
            'cert_fingerprint_blake3': 'a' * 64,
            'endpoint_addr': '192.168.1.20:49210',
          }),
        ],
        contracts: [
          _contractJson(
            contractId: 'ctr_rx_clean',
            sourceDeviceId: 'dev_peer_1',
            targetDeviceId: 'dev_me',
            label: 'Shared',
          ),
        ],
        syncFeedEvents: [
          {
            'seq_no': 1,
            'event_id': 'ev_clean_1',
            'event_kind': 'transfer_batch_received',
            'direction': 'incoming',
            'severity': 'success',
            'action_state': 'none',
            'contract_id': 'ctr_rx_clean',
            'peer_device_id': 'dev_peer_1',
            'mapping_label': 'Shared',
            'title': 'Received 1 file',
            'detail': 'Saved cleanly • BLAKE3 verified',
            'payload_json': '{}',
            'created_at': DateTime.now().toUtc().toIso8601String(),
            'updated_at': DateTime.now().toUtc().toIso8601String(),
          },
        ],
        handler: (req) async {
          if (req['cmd'] == 'reconcile_peer_contracts') {
            return const ContractsReconciledResponseDto(
              peersContacted: 0,
              contractsUpdated: 0,
            ).toJson();
          }
          if (req['cmd'] == 'ping_peer') {
            return probeGate.future;
          }
          return backend.defaultHandle(req);
        },
      );

      final controller = AppController(
        backend: backend,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      await tester.pumpWidget(OrcsyncApp(controller: controller));
      await tester.pump();

      // Sync tab: no legend strip, no arrows in header pill
      expect(find.text('Received from Devices'), findsNothing);
      expect(find.text('Sent from Folders'), findsNothing);
      expect(find.text('Received'), findsOneWidget);
      expect(find.textContaining('←'), findsNothing);
      expect(find.textContaining('→'), findsNothing);

      // Switch to Folders tab: no legend strip, clean Receiving pill
      await tester.tap(find.text('Folders'));
      await tester.pump();
      expect(find.textContaining('Receiving Folders'), findsNothing);
      expect(find.text('Receiving'), findsOneWidget);
      expect(find.textContaining('←'), findsNothing);
      expect(find.textContaining('→'), findsNothing);

      // Switch to Devices tab: triggers reachability probe -> top-bar loader shows,
      // peer stays on Offline (last known status) instead of flashing "Checking…"
      await tester.tap(find.text('Devices'));
      await tester.pump();
      await tester.pump();

      expect(find.byKey(const Key('top_bar_activity_loader')), findsOneWidget);
      expect(find.text('Checking…'), findsNothing);
      expect(find.text('Offline'), findsOneWidget);
      expect(find.textContaining('192.168.1.20:49210'), findsNothing);
      expect(find.text('1 sync rule • 1 receiving'), findsOneWidget);

      // Complete probe -> peer turns Online and top-bar refresh button returns
      probeGate.complete(
        const PeerPongResponseDto(
          peerDeviceId: 'dev_peer_1',
          protocolVersion: 2,
          availableCapacityBytes: 10 * 1024 * 1024 * 1024,
        ).toJson(),
      );
      await tester.pumpAndSettle();

      expect(find.byKey(const Key('top_bar_refresh_button')), findsOneWidget);
      expect(find.text('Online'), findsOneWidget);
    },
  );

  test(
    'v0.3.2: Auto-sync and syncAllActive skip offline devices without emitting transfer attempts',
    () async {
      late FakeOrcsyncBackend backend;
      backend = FakeOrcsyncBackend(
        peers: [
          normalizeTestPeerJson({
            'device_id': 'dev_offline',
            'display_name': 'Offline Phone',
            'cert_fingerprint_blake3': 'a' * 64,
            'endpoint_addr': '192.168.1.99:49210',
          }),
        ],
        collections: [
          normalizeTestCollectionJson({
            'collection_id': 'col_1',
            'label': 'Photos',
            'local_path': '/home/user/Photos',
            'indexed_files_count': 3,
            'captured_versions_count': 3,
          }),
        ],
        contracts: [
          _contractJson(
            contractId: 'ctr_offline_out',
            sourceDeviceId: 'dev_me',
            targetDeviceId: 'dev_offline',
            label: 'Photos',
          ),
        ],
        bindingsByContract: {
          'ctr_offline_out': {
            'source_bindings': {'map_1': 'col_1'},
            'target_endpoints': <String, String>{},
          },
        },
        handler: (req) async {
          if (req['cmd'] == 'reconcile_peer_contracts') {
            return const ContractsReconciledResponseDto(
              peersContacted: 0,
              contractsUpdated: 0,
            ).toJson();
          }
          return backend.defaultHandle(req);
        },
      );

      final controller = AppController(
        backend: backend,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();
      await controller.syncPeerControlPlane(force: true);
      expect(controller.isPeerReachableForAutoSync('dev_offline'), isFalse);

      backend.sentCommands.clear();
      final committed = await controller.syncAllActive();

      expect(committed, equals(0));
      expect(
        backend.sentCommands.where((c) => c['cmd'] == 'trigger_sync_now'),
        isEmpty,
      );
      expect(
        backend.sentCommands.where((c) => c['cmd'] == 'run_remote_ingestion'),
        isEmpty,
      );
      expect(
        backend.sentCommands.where((c) => c['cmd'] == 'run_scan_and_capture'),
        isEmpty,
      );
      controller.dispose();
    },
  );

  testWidgets(
    'v0.3.2: Toggling sync in DevicesScreen updates OrcSwitch instantaneously without reordering list',
    (tester) async {
      final pauseGate = Completer<Map<String, dynamic>>();
      var isSecondPaused = false;
      late FakeOrcsyncBackend backend;
      backend = FakeOrcsyncBackend(
        peers: [
          normalizeTestPeerJson({
            'device_id': 'dev_peer',
            'display_name': 'Laptop',
            'cert_fingerprint_blake3': 'b' * 64,
            'endpoint_addr': '192.168.1.40:49210',
          }),
        ],
        contracts: [
          _contractJson(
            contractId: 'ctr_top',
            sourceDeviceId: 'dev_me',
            targetDeviceId: 'dev_peer',
            label: 'Alpha Top',
          ),
          _contractJson(
            contractId: 'ctr_second',
            sourceDeviceId: 'dev_me',
            targetDeviceId: 'dev_peer',
            label: 'Beta Second',
          ),
        ],
        handler: (req) async {
          if (req['cmd'] == 'pause_contract') {
            final res = await pauseGate.future;
            isSecondPaused = true;
            return res;
          }
          if (req['cmd'] == 'list_contracts') {
            return {
              'status': 'contracts',
              'items': [
                _contractJson(
                  contractId: 'ctr_top',
                  sourceDeviceId: 'dev_me',
                  targetDeviceId: 'dev_peer',
                  label: 'Alpha Top',
                ),
                _contractJson(
                  contractId: 'ctr_second',
                  sourceDeviceId: 'dev_me',
                  targetDeviceId: 'dev_peer',
                  label: 'Beta Second',
                  state: isSecondPaused ? 'paused' : 'active',
                ),
              ],
            };
          }
          return backend.defaultHandle(req);
        },
      );

      final controller = AppController(
        backend: backend,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      await tester.pumpWidget(
        MaterialApp(
          theme: OrcTheme.dark(),
          home: Scaffold(
            body: DevicesScreen(
              controller: controller,
              focusedPeerId: 'dev_peer',
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      final switchesBefore = tester.widgetList<OrcSwitch>(find.byType(OrcSwitch)).toList();
      expect(switchesBefore.length, 2);
      expect(switchesBefore[0].value, isTrue);
      expect(switchesBefore[1].value, isTrue);

      final topYBefore = tester.getTopLeft(find.text('Alpha Top')).dy;
      final secondYBefore = tester.getTopLeft(find.text('Beta Second')).dy;
      expect(topYBefore, lessThan(secondYBefore));

      // Tap the SECOND switch while backend pause_contract is still pending!
      await tester.tap(find.byType(OrcSwitch).at(1));
      await tester.pump();

      // Switch flips immediately on the next frame (zero lag) and order is preserved!
      final switchesInstant = tester.widgetList<OrcSwitch>(find.byType(OrcSwitch)).toList();
      expect(switchesInstant[0].value, isTrue);
      expect(switchesInstant[1].value, isFalse);
      expect(controller.contracts[0].contractId, 'ctr_top');
      expect(controller.contracts[1].contractId, 'ctr_second');
      expect(
        tester.getTopLeft(find.text('Alpha Top')).dy,
        lessThan(tester.getTopLeft(find.text('Beta Second')).dy),
      );

      // Complete backend RPC cleanly
      pauseGate.complete({
        ..._contractJson(
          contractId: 'ctr_second',
          sourceDeviceId: 'dev_me',
          targetDeviceId: 'dev_peer',
          label: 'Beta Second',
          state: 'paused',
        ),
        'status': 'contract',
      });
      await tester.pumpAndSettle();
      expect(controller.contracts[1].state, 'paused');
      controller.dispose();
    },
  );

  testWidgets(
    'v0.3.2: Sync feed timestamp is flush right and scrolling older events shows floating date pill',
    (tester) async {
      tester.view.physicalSize = const Size(400, 700);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.resetPhysicalSize);

      final now = DateTime.now();
      final todayTime = DateTime(now.year, now.month, now.day, 14, 25);
      final oldDay = DateTime(now.year, now.month, now.day).subtract(const Duration(days: 5));

      final events = <Map<String, dynamic>>[
        {
          'seq_no': 100,
          'event_id': 'ev_today',
          'event_kind': 'transfer_batch_received',
          'direction': 'incoming',
          'severity': 'success',
          'action_state': 'none',
          'contract_id': 'ctr_1',
          'peer_device_id': 'dev_peer_1',
          'mapping_label': 'Photos',
          'title': 'Received today item',
          'detail': '1 file',
          'payload_json': '{}',
          'created_at': todayTime.toUtc().toIso8601String(),
          'updated_at': todayTime.toUtc().toIso8601String(),
        },
        for (var i = 1; i <= 12; i++)
          {
            'seq_no': 90 - i,
            'event_id': 'ev_old_$i',
            'event_kind': 'transfer_batch_received',
            'direction': 'incoming',
            'severity': 'success',
            'action_state': 'none',
            'contract_id': 'ctr_1',
            'peer_device_id': 'dev_peer_1',
            'mapping_label': 'Photos',
            'title': 'Old batch #$i',
            'detail': '2 files',
            'payload_json': '{}',
            'created_at': oldDay
                .add(Duration(hours: 12, minutes: 30 - i))
                .toUtc()
                .toIso8601String(),
            'updated_at': oldDay
                .add(Duration(hours: 12, minutes: 30 - i))
                .toUtc()
                .toIso8601String(),
          },
      ];

      final backend = FakeOrcsyncBackend(
        peers: [
          normalizeTestPeerJson({
            'device_id': 'dev_peer_1',
            'display_name': 'Pixel 9',
            'cert_fingerprint_blake3': 'a' * 64,
          }),
        ],
        contracts: [
          _contractJson(
            contractId: 'ctr_1',
            sourceDeviceId: 'dev_peer_1',
            targetDeviceId: 'dev_me',
            label: 'Photos',
          ),
        ],
        syncFeedEvents: events,
      );

      final controller = AppController(
        backend: backend,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      await tester.pumpWidget(
        MaterialApp(
          theme: OrcTheme.dark(),
          home: Scaffold(
            body: SyncScreen(
              controller: controller,
              onOpenLogs: () {},
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      // Verify timestamp inside feed card is flush with card inner right edge (14px padding + 1px border)
      final cardRect = tester.getRect(find.byKey(const Key('feed_event_ev_today')));
      final timeText =
          '${todayTime.hour.toString().padLeft(2, '0')}:${todayTime.minute.toString().padLeft(2, '0')}';
      final timeRect = tester.getRect(find.text(timeText));
      expect((cardRect.right - 15.0 - timeRect.right).abs(), lessThanOrEqualTo(2.0));

      // Scroll down into the older-than-today section past its OrcDayDivider
      await tester.drag(find.byType(ListView), const Offset(0, -650));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 250));

      final floatingPill = find.byKey(const Key('sync_feed_floating_date_pill'));
      expect(floatingPill, findsOneWidget);
      final opacityWidget = tester.widget<AnimatedOpacity>(
        find.ancestor(of: floatingPill, matching: find.byType(AnimatedOpacity)),
      );
      expect(opacityWidget.opacity, equals(1.0));
      final pillText = tester
          .widget<Text>(find.descendant(of: floatingPill, matching: find.byType(Text)))
          .data;
      expect(pillText, isNotNull);
      expect(pillText, isNot('Today'));

      // Wait for idle timer (1.4s) -> still visible when older-than-today divider is off-screen
      await tester.pump(const Duration(milliseconds: 1600));
      final opacityAfterIdle = tester.widget<AnimatedOpacity>(
        find.ancestor(of: floatingPill, matching: find.byType(AnimatedOpacity)),
      );
      expect(opacityAfterIdle.opacity, equals(1.0));

      controller.dispose();
    },
  );

  testWidgets(
    'v0.3.2: FoldersScreen deduplicates shared folders across multiple devices with collapsible device list under buttons',
    (tester) async {
      final backend = FakeOrcsyncBackend(
        peers: [
          normalizeTestPeerJson({
            'device_id': 'dev_a',
            'display_name': 'Pixel 9',
            'cert_fingerprint_blake3': 'a' * 64,
          }),
          normalizeTestPeerJson({
            'device_id': 'dev_b',
            'display_name': 'Work Laptop',
            'cert_fingerprint_blake3': 'b' * 64,
          }),
        ],
        collections: [
          normalizeTestCollectionJson({
            'collection_id': 'col_photos',
            'label': 'Camera Roll',
            'local_path': '/home/user/Pictures/Camera',
            'indexed_files_count': 80,
          }),
        ],
        contracts: [
          _contractJson(
            contractId: 'ctr_send_a',
            sourceDeviceId: 'dev_me',
            targetDeviceId: 'dev_a',
            label: 'Camera Roll',
          ),
          _contractJson(
            contractId: 'ctr_send_b',
            sourceDeviceId: 'dev_me',
            targetDeviceId: 'dev_b',
            label: 'Camera Roll',
          ),
          _contractJson(
            contractId: 'ctr_recv_a',
            sourceDeviceId: 'dev_a',
            targetDeviceId: 'dev_me',
            label: 'Shared Inbox',
          ),
          _contractJson(
            contractId: 'ctr_recv_b',
            sourceDeviceId: 'dev_b',
            targetDeviceId: 'dev_me',
            label: 'Shared Inbox',
          ),
        ],
        bindingsByContract: {
          'ctr_send_a': {
            'source_bindings': {'map_1': 'col_photos'},
            'target_endpoints': <String, String>{},
          },
          'ctr_send_b': {
            'source_bindings': {'map_1': 'col_photos'},
            'target_endpoints': <String, String>{},
          },
          'ctr_recv_a': {
            'source_bindings': <String, String>{},
            'target_endpoints': {'map_1': '/home/user/Saved/Inbox'},
          },
          'ctr_recv_b': {
            'source_bindings': <String, String>{},
            'target_endpoints': {'map_1': '/home/user/Saved/Inbox/'},
          },
        },
      );

      final controller = AppController(
        backend: backend,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      await tester.pumpWidget(
        MaterialApp(
          theme: OrcTheme.dark(),
          home: Scaffold(body: FoldersScreen(controller: controller)),
        ),
      );
      await tester.pumpAndSettle();

      // Deduplicated counts: 1 Receiving + 1 Sending = 2 total (NOT 4!)
      expect(find.text('All (2)'), findsOneWidget);
      expect(find.text('Receiving (1)'), findsOneWidget);
      expect(find.text('Sending (1)'), findsOneWidget);

      // Only 1 card for Sending and 1 card for Receiving
      expect(find.byKey(const Key('sending_folder_card_ctr_send_a')), findsOneWidget);
      expect(find.byKey(const Key('sending_folder_card_ctr_send_b')), findsNothing);
      expect(find.byKey(const Key('receiving_folder_card_ctr_recv_a')), findsOneWidget);
      expect(find.byKey(const Key('receiving_folder_card_ctr_recv_b')), findsNothing);

      // Collapsible devices header sits UNDER folder buttons and lists "2 devices"
      expect(find.text('2 devices'), findsNWidgets(2));
      final sendCard = find.byKey(const Key('sending_folder_card_ctr_send_a'));
      final syncNowBtn = find.descendant(of: sendCard, matching: find.text('Sync Now'));
      final toggleFinder = find.descendant(of: sendCard, matching: find.text('2 devices'));
      expect(
        tester.getBottomLeft(syncNowBtn).dy,
        lessThanOrEqualTo(tester.getTopLeft(toggleFinder).dy),
      );

      // Expand the Sending folder's collapsible device list
      final syncNowTopBefore = tester.getTopLeft(syncNowBtn).dy;
      await tester.tap(toggleFinder);
      await tester.pumpAndSettle();

      // Sync Now button stays in exact same place after expanding!
      expect(tester.getTopLeft(syncNowBtn).dy, equals(syncNowTopBefore));
      expect(find.descendant(of: sendCard, matching: find.text('Pixel 9')), findsOneWidget);
      expect(find.descendant(of: sendCard, matching: find.text('Work Laptop')), findsOneWidget);

      controller.dispose();
    },
  );

  testWidgets(
    'v0.3.2: Sync feed received and sent batch cards show the folder name clearly',
    (tester) async {
      final now = DateTime.now().toUtc();
      final backend = FakeOrcsyncBackend(
        peers: [
          normalizeTestPeerJson({
            'device_id': 'dev_peer_1',
            'display_name': 'Pixel 9',
            'cert_fingerprint_blake3': 'a' * 64,
          }),
        ],
        collections: [
          normalizeTestCollectionJson({
            'collection_id': 'col_work',
            'label': 'Work Docs',
            'local_path': '/home/user/Documents/WorkFolder',
          }),
        ],
        contracts: [
          _contractJson(
            contractId: 'ctr_rx',
            sourceDeviceId: 'dev_peer_1',
            targetDeviceId: 'dev_me',
            label: 'Camera Rule',
          ),
          _contractJson(
            contractId: 'ctr_tx',
            sourceDeviceId: 'dev_me',
            targetDeviceId: 'dev_peer_1',
            label: 'Work Docs',
          ),
        ],
        bindingsByContract: {
          'ctr_rx': {
            'source_bindings': <String, String>{},
            'target_endpoints': {'map_1': '/home/user/Pictures/MyTrips'},
          },
          'ctr_tx': {
            'source_bindings': {'map_1': 'col_work'},
            'target_endpoints': <String, String>{},
          },
        },
        syncFeedEvents: [
          {
            'seq_no': 2,
            'event_id': 'ev_rx_folder',
            'event_kind': 'transfer_batch_received',
            'direction': 'incoming',
            'severity': 'success',
            'action_state': 'none',
            'contract_id': 'ctr_rx',
            'peer_device_id': 'dev_peer_1',
            'mapping_label': 'Camera Rule',
            'title': 'Received 3 files',
            'detail': 'Saved cleanly • BLAKE3 verified',
            'payload_json': '{}',
            'created_at': now.toIso8601String(),
            'updated_at': now.toIso8601String(),
          },
          {
            'seq_no': 1,
            'event_id': 'ev_tx_folder',
            'event_kind': 'transfer_batch_sent',
            'direction': 'outgoing',
            'severity': 'success',
            'action_state': 'none',
            'contract_id': 'ctr_tx',
            'peer_device_id': 'dev_peer_1',
            'mapping_label': 'Work Docs',
            'title': 'Sent 2 files',
            'detail': null,
            'payload_json': '{}',
            'created_at': now.subtract(const Duration(minutes: 1)).toIso8601String(),
            'updated_at': now.subtract(const Duration(minutes: 1)).toIso8601String(),
          },
        ],
      );

      final controller = AppController(
        backend: backend,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      await tester.pumpWidget(
        MaterialApp(
          theme: OrcTheme.dark(),
          home: Scaffold(
            body: SyncScreen(
              controller: controller,
              onOpenLogs: () {},
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      final rxCard = find.byKey(const Key('feed_event_ev_rx_folder'));
      final txCard = find.byKey(const Key('feed_event_ev_tx_folder'));
      expect(
        find.descendant(of: rxCard, matching: find.text('MyTrips • Camera Rule')),
        findsOneWidget,
      );
      expect(
        find.descendant(of: txCard, matching: find.text('WorkFolder • Work Docs')),
        findsOneWidget,
      );

      controller.dispose();
    },
  );

  testWidgets(
    'v0.3.2: Light theme uses pastel green backgrounds and lighter olive/amber button tokens',
    (tester) async {
      await tester.pumpWidget(
        MaterialApp(
          theme: OrcTheme.light(),
          home: Scaffold(
            body: Column(
              children: [
                OrcButton(
                  label: 'Olive Action',
                  variant: OrcButtonVariant.olive,
                  onPressed: () {},
                ),
                OrcButton(
                  label: 'Amber Action',
                  variant: OrcButtonVariant.primary,
                  onPressed: () {},
                ),
              ],
            ),
          ),
        ),
      );

      final ctx = tester.element(find.text('Olive Action'));
      final tokens = ctx.orc;
      expect(tokens.isDark, isFalse);
      // Pastel green surfaces (green channel strictly leads red & blue, not neutral white)
      expect(tokens.scaffoldBg.g, greaterThan(tokens.scaffoldBg.r));
      expect(tokens.scaffoldBg.g, greaterThan(tokens.scaffoldBg.b));
      expect(tokens.cardTop.g, greaterThan(tokens.cardTop.r));
      // Lighter olive and amber button gradients with high-luminance surfaces and dark ink
      expect(tokens.oliveMid.computeLuminance(), greaterThan(0.4));
      expect(tokens.amberMid.computeLuminance(), greaterThan(0.5));
      final oliveText = tester.widget<Text>(find.text('Olive Action'));
      expect(oliveText.style?.color, equals(tokens.oliveOn));
    },
  );

  testWidgets(
    'v0.3.3: source_files_missing renders amber Warning card with Acknowledge button and dismisses cleanly',
    (tester) async {
      final now = DateTime.now().toUtc();
      final backend = FakeOrcsyncBackend(
        syncFeedEvents: [
          {
            'seq_no': 10,
            'event_id': 'ev_src_missing_1',
            'event_kind': 'source_files_missing',
            'direction': 'outgoing',
            'severity': 'warning',
            'action_state': 'open',
            'dedup_key': 'source_missing:con_1',
            'peer_device_id': 'peer_1',
            'contract_id': 'con_1',
            'mapping_label': 'Camera',
            'title': '2 files missing from Camera',
            'detail':
                'Removed or moved before syncing. Acknowledge to clear this notice.',
            'payload_json': jsonEncode({
              'contract_id': 'con_1',
              'folder_name': 'Camera',
              'file_count': 2,
              'sample_files': ['PXL_1.jpg', 'PXL_2.jpg'],
            }),
            'created_at': now.toIso8601String(),
            'updated_at': now.toIso8601String(),
          },
        ],
      );
      final controller = AppController(
        backend: backend,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      await tester.pumpWidget(
        MaterialApp(
          theme: OrcTheme.dark(),
          home: Scaffold(
            body: AnimatedBuilder(
              animation: controller,
              builder: (_, _) => SyncScreen(
                controller: controller,
                onOpenLogs: () {},
              ),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      final card = find.byKey(const Key('feed_event_ev_src_missing_1'));
      expect(card, findsOneWidget);
      expect(
        find.descendant(
          of: card,
          matching: find.text('2 files missing from Camera'),
        ),
        findsOneWidget,
      );
      expect(
        find.descendant(
          of: card,
          matching: find.text('PXL_1.jpg, PXL_2.jpg'),
        ),
        findsOneWidget,
      );

      final ackBtn = find.byKey(const Key('feed_ack_source_missing_ev_src_missing_1'));
      expect(ackBtn, findsOneWidget);
      await tester.tap(ackBtn);
      await tester.pumpAndSettle();

      expect(
        backend.sentCommands.where((c) => c['cmd'] == 'dismiss_feed_event'),
        hasLength(1),
      );
      expect(ackBtn, findsNothing);

      controller.dispose();
    },
  );

  testWidgets(
    'Sensible defaults: Keep Folders, Replace collision, RenameExisting, and receiver max file size equals sender value',
    (tester) async {
      final backend = FakeOrcsyncBackend(
        peers: [
          normalizeTestPeerJson({
            'device_id': 'dev_sender',
            'display_name': 'Sender PC',
            'cert_fingerprint_blake3': 'a' * 64,
          }),
          normalizeTestPeerJson({
            'device_id': 'dev_other',
            'display_name': 'Other PC',
            'cert_fingerprint_blake3': 'b' * 64,
          }),
        ],
        collections: [
          normalizeTestCollectionJson({
            'collection_id': 'col_docs',
            'label': 'Docs',
            'local_path': '/home/user/Docs',
          }),
        ],
        contracts: [
          _contractJson(
            contractId: 'ctr_existing',
            sourceDeviceId: 'dev_me',
            targetDeviceId: 'dev_other',
            label: 'Docs',
          ),
        ],
        bindingsByContract: {
          'ctr_existing': {
            'source_bindings': {'map_1': 'col_docs'},
            'target_endpoints': <String, String>{},
          },
        },
        presets: FakeOrcsyncBackend.defaultPresets(),
      );

      final controller = AppController(
        backend: backend,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      // 1. NewSyncWizardScreen defaults to rename_existing and Unlimited max_file_bytes
      await tester.pumpWidget(
        MaterialApp(
          theme: OrcTheme.dark(),
          home: NewSyncWizardScreen(
            controller: controller,
            initialPeerId: 'dev_sender',
          ),
        ),
      );
      await tester.pumpAndSettle();

      await tester.scrollUntilVisible(
        find.byKey(const Key('send_sync_request_button')),
        250,
        scrollable: find.byType(Scrollable).last,
      );
      await tester.tap(find.byKey(const Key('send_sync_request_button')));
      await tester.pumpAndSettle();

      final proposeCmd = backend.sentCommands.firstWhere(
        (c) => c['cmd'] == 'propose_contract',
      );
      expect(proposeCmd['rename_policy'], 'rename_existing');
      expect(proposeCmd['max_file_bytes'], isNull);

      // 2. ApproveContractScreen with sender maxFileBytes = 500 MB:
      //    - Defaults to preset_keep_folders ({rel_dir}/{filename})
      //    - Defaults collision_policy to replace
      //    - Defaults max_accepted_file_bytes to sender's 500 MB (preserved across starter presets)
      const senderLimit = 500 * 1024 * 1024;
      final incomingLimited = makeTestContractModel(
        contractId: 'ctr_rx_limited',
        sourceDeviceId: 'dev_sender',
        targetDeviceId: 'dev_me',
        state: ContractStateDto.proposed,
        documentJson: jsonEncode({
          'schema_version': 2,
          'protocol_version': 1,
          'contract_id': 'ctr_rx_limited',
          'revision': 1,
          'source_device_id': 'dev_sender',
          'target_device_id': 'dev_me',
          'source_mappings': [
            {
              'mapping_id': 'map_1',
              'label': 'Docs',
              'selection_start_mode': 'include_existing',
              'rename_policy': 'rename_existing',
              'include_extensions': <String>[],
              'max_file_bytes': senderLimit,
              'offered_metadata_fields': <String>[],
            },
          ],
          'target_terms': <String, dynamic>{},
        }),
      );

      await tester.pumpWidget(
        MaterialApp(
          key: UniqueKey(),
          theme: OrcTheme.dark(),
          home: ApproveContractScreen(
            controller: controller,
            contract: incomingLimited,
          ),
        ),
      );
      await tester.pumpAndSettle();

      expect(find.text('Max 500.0 MB'), findsOneWidget);
      expect(find.textContaining('Max 500.0 MB • Layout private'), findsOneWidget);

      await tester.tap(find.byKey(const Key('approve_contract_button')));
      await tester.pumpAndSettle();

      final approveCmd = backend.sentCommands.firstWhere(
        (c) => c['cmd'] == 'target_approve_contract',
      );
      expect(approveCmd['preset_id'], 'preset_keep_folders');
      expect(approveCmd['collision_policy'], 'replace');
      expect((approveCmd['routing_rule'] as Map)['template'], '{rel_dir}/{filename}');
      expect(approveCmd['max_accepted_file_bytes'], senderLimit);

      controller.dispose();
    },
  );

  testWidgets(
    'NewSyncWizardScreen omits reuse-settings and step numbers, and updates Sync name when switching picked folder',
    (tester) async {
      final backend = FakeOrcsyncBackend(
        peers: [
          normalizeTestPeerJson({
            'device_id': 'dev_a',
            'display_name': 'Laptop A',
            'cert_fingerprint_blake3': 'a' * 64,
          }),
        ],
        collections: [
          normalizeTestCollectionJson({
            'collection_id': 'col_1',
            'label': 'Shared',
            'local_path': '/storage/emulated/0/Shared',
          }),
        ],
        contracts: [
          _contractJson(
            contractId: 'ctr_existing',
            sourceDeviceId: 'dev_me',
            targetDeviceId: 'dev_a',
            label: 'Shared',
          ),
        ],
        bindingsByContract: const {
          'ctr_existing': {
            'source_bindings': {'map_1': 'col_1'},
            'target_endpoints': <String, dynamic>{},
          },
        },
      );

      final fakeIo = _FakeWizardPlatformIo(
        picked: const PickedFolderResult(
          pathOrUri:
              'content://com.android.externalstorage.documents/tree/primary%3ADCIM%2FCamera',
          suggestedLabel: 'Camera',
        ),
      );
      final controller = AppController(
        backend: backend,
        platformIo: fakeIo,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();
      await controller.suggestionCache.recordSourceProposal(
        contractId: 'prev_raw',
        title: 'Shared',
        includeExtensions: const ['cr3', 'jpg'],
        selectionStartMode: 'from_activation',
        renamePolicy: 'rename_existing',
      );

      await tester.pumpWidget(
        MaterialApp(
          theme: OrcTheme.dark(),
          home: NewSyncWizardScreen(controller: controller),
        ),
      );
      await tester.pumpAndSettle();

      // Reuse-settings section is removed
      expect(find.byKey(const Key('new_sync_examples_section')), findsNothing);
      expect(find.text('Reuse settings from a previous sync'), findsNothing);

      // Step captions appear without numbered prefixes
      expect(find.text('Send to device'), findsOneWidget);
      expect(find.text('Send from folder'), findsOneWidget);
      expect(find.text('Sync name'), findsWidgets);
      expect(find.text('Which files'), findsOneWidget);
      expect(find.text('Starting point'), findsOneWidget);
      expect(find.text('1. Send to device'), findsNothing);
      expect(find.text('2. Send from folder'), findsNothing);

      // Picking DCIM/Camera updates Sync name from pre-filled 'Shared' to 'Camera'
      await tester.tap(find.text('Pick Folder'));
      await tester.pumpAndSettle();
      expect(
        tester
            .widget<TextField>(find.byKey(const Key('new_sync_name_field')))
            .controller
            ?.text,
        equals('Camera'),
      );

      // If user explicitly types a custom name, picking/tapping another folder keeps it
      await tester.enterText(
        find.byKey(const Key('new_sync_name_field')),
        'My Trip Photos',
      );
      await tester.pumpAndSettle();
      await tester.tap(find.widgetWithText(ChoiceChip, 'Shared'));
      await tester.pumpAndSettle();
      expect(
        tester
            .widget<TextField>(find.byKey(const Key('new_sync_name_field')))
            .controller
            ?.text,
        equals('My Trip Photos'),
      );

      controller.dispose();
    },
  );

  testWidgets(
    'FoldersScreen hides Default save folder shortcut and ContractDetailScreen edits sync alias',
    (tester) async {
      final backend = FakeOrcsyncBackend(
        peers: [
          normalizeTestPeerJson({
            'device_id': 'dev_win',
            'display_name': 'Windows PC',
            'cert_fingerprint_blake3': 'a' * 64,
          }),
        ],
        contracts: [
          _contractJson(
            contractId: 'ctr_cam_1',
            sourceDeviceId: 'dev_me',
            targetDeviceId: 'dev_win',
            label: 'Shared',
          ),
        ],
      );

      final controller = AppController(
        backend: backend,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      // FoldersScreen no longer shows Default save folder pill
      await tester.pumpWidget(
        MaterialApp(
          theme: OrcTheme.dark(),
          home: Scaffold(body: FoldersScreen(controller: controller)),
        ),
      );
      await tester.pumpAndSettle();
      expect(find.byKey(const Key('folders_default_root_pill')), findsNothing);
      expect(find.textContaining('Default save folder:'), findsNothing);

      // ContractDetailScreen allows giving the sync a local alias
      await tester.pumpWidget(
        MaterialApp(
          theme: OrcTheme.dark(),
          home: ContractDetailScreen(
            controller: controller,
            contractKey: 'ctr_cam_1',
            onOpenLogs: () {},
          ),
        ),
      );
      await tester.pumpAndSettle();

      await tester.tap(find.byKey(const Key('contract_edit_alias_button')));
      await tester.pumpAndSettle();
      await tester.enterText(
        find.byKey(const Key('contract_alias_text_field')),
        'Camera',
      );
      await tester.tap(find.byKey(const Key('contract_alias_save_button')));
      await tester.pumpAndSettle();

      expect(controller.contracts.first.mappingLabel, equals('Camera'));
      expect(find.text('Camera'), findsOneWidget);
      expect(find.text('Original name: Shared'), findsOneWidget);

      controller.dispose();
    },
  );

  testWidgets(
    'HomeShell prompts Android user for Download/ORCSync permission at startup when unconfigured',
    (tester) async {
      final backend = FakeOrcsyncBackend(
        platform: 'android',
        requireSafTargetsOnly: true,
        defaultIsConfigured: false,
        defaultIsAppPrivate: true,
      );
      const grantedUri =
          'content://com.android.externalstorage.documents/tree/primary%3ADownload%2FORCSync';
      final fakeIo = _FakeWizardPlatformIo(
        picked: const PickedFolderResult(
          pathOrUri: grantedUri,
          suggestedLabel: 'ORCSync',
        ),
      );
      final controller = AppController(
        backend: backend,
        platformIo: fakeIo,
        enablePeriodicRefresh: false,
        enableStartupFolderPrompt: true,
      );
      await controller.initialize();

      await tester.pumpWidget(
        MaterialApp(
          theme: OrcTheme.dark(),
          home: HomeShell(controller: controller),
        ),
      );
      await tester.pumpAndSettle();

      expect(find.byKey(const Key('startup_default_folder_dialog')), findsOneWidget);
      await tester.tap(find.byKey(const Key('startup_default_folder_grant')));
      await tester.pumpAndSettle();

      expect(fakeIo.lastPreferDownloadOrSync, isTrue);
      final setCmd = backend.sentCommands.firstWhere(
        (c) => c['cmd'] == 'set_default_destination_root',
      );
      expect(setCmd['destination_root'], equals(grantedUri));

      controller.dispose();
    },
  );

  testWidgets(
    'Long detail screens include bottom scroll spacer clearing system navigation insets',
    (tester) async {
      final backend = FakeOrcsyncBackend(
        peers: [
          normalizeTestPeerJson({
            'device_id': 'dev_samsung',
            'display_name': 'Galaxy S24',
            'cert_fingerprint_blake3': 'a' * 64,
          }),
        ],
        contracts: [
          _contractJson(
            contractId: 'ctr_detail_1',
            sourceDeviceId: 'dev_samsung',
            targetDeviceId: 'dev_me',
            label: 'Camera',
          ),
        ],
      );

      final controller = AppController(
        backend: backend,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      const simulatedNavBarInset = 48.0;

      // 1. DeviceDetailScreen includes bottom spacer + system nav bar inset
      await tester.pumpWidget(
        MaterialApp(
          theme: OrcTheme.dark(),
          home: MediaQuery(
            data: const MediaQueryData(
              size: Size(390, 844),
              padding: EdgeInsets.only(bottom: simulatedNavBarInset),
            ),
            child: DeviceDetailScreen(
              controller: controller,
              peerDeviceId: 'dev_samsung',
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      final deviceList = tester.widget<ListView>(find.byType(ListView).first);
      final devicePad = deviceList.padding!.resolve(TextDirection.ltr);
      expect(devicePad.bottom, greaterThanOrEqualTo(72.0 + simulatedNavBarInset));

      // 2. ContractDetailScreen includes bottom spacer + system nav bar inset
      await tester.pumpWidget(
        MaterialApp(
          key: UniqueKey(),
          theme: OrcTheme.dark(),
          home: MediaQuery(
            data: const MediaQueryData(
              size: Size(390, 844),
              padding: EdgeInsets.only(bottom: simulatedNavBarInset),
            ),
            child: ContractDetailScreen(
              controller: controller,
              contractKey: controller.contracts.first.key,
              onOpenLogs: () {},
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      final contractList = tester.widget<ListView>(find.byType(ListView).first);
      final contractPad = contractList.padding!.resolve(TextDirection.ltr);
      expect(contractPad.bottom, greaterThanOrEqualTo(72.0 + simulatedNavBarInset));

      controller.dispose();
    },
  );

  testWidgets(
    'NewSyncWizardScreen exits and shows created sync when submit_proposal_to_peer fails with peer_unavailable',
    (tester) async {
      late FakeOrcsyncBackend backend;
      backend = FakeOrcsyncBackend(
        peers: [
          normalizeTestPeerJson({
            'device_id': 'dev_win',
            'display_name': 'Windows PC',
            'cert_fingerprint_blake3': '5' * 64,
            'endpoint_addr': '192.168.1.50:49210',
          }),
        ],
        collections: [
          normalizeTestCollectionJson({
            'collection_id': 'col_cam',
            'label': 'Camera',
            'local_path': '/storage/emulated/0/DCIM/Camera',
          }),
        ],
        contracts: [
          _contractJson(
            contractId: 'ctr_existing',
            sourceDeviceId: 'dev_me',
            targetDeviceId: 'dev_win',
            label: 'Existing',
            state: 'active',
          ),
        ],
        bindingsByContract: {
          'ctr_existing': {
            'source_bindings': {'map_existing': 'col_cam'},
            'target_endpoints': <String, String>{},
          },
        },
        handler: (req) async {
          final cmd = req['cmd'] as String?;
          if (cmd == 'propose_contract') {
            backend.contracts.add(
              normalizeTestContractJson({
                'contract_id': req['contract_id'],
                'source_device_id': backend.deviceId,
                'target_device_id': req['target_device_id'],
                'label': req['label'],
                'selection_start_mode': req['selection_start_mode'],
                'rename_policy': req['rename_policy'],
                'include_extensions': req['include_extensions'] ?? const <String>[],
                'max_file_bytes': req['max_file_bytes'],
                'expires_at': req['expires_at'],
                'state': 'proposed',
              }),
            );
            return backend.defaultHandle(req);
          }
          if (cmd == 'submit_proposal_to_peer') {
            return const {
              'status': 'error',
              'code': 'peer_unavailable',
              'disposition': 'retryable',
              'message': 'Timed out connecting to 192.168.1.50:49210',
            };
          }
          if (cmd == 'reconcile_peer_contracts') {
            return const ContractsReconciledResponseDto(
              peersContacted: 0,
              contractsUpdated: 0,
            ).toJson();
          }
          return backend.defaultHandle(req);
        },
      );

      final controller = AppController(
        backend: backend,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      await tester.pumpWidget(
        MaterialApp(
          theme: OrcTheme.dark(),
          home: Builder(
            builder: (ctx) => Scaffold(
              body: Center(
                child: ElevatedButton(
                  key: const Key('open_wizard_btn'),
                  onPressed: () {
                    Navigator.of(ctx).push(
                      MaterialPageRoute<void>(
                        builder: (_) => NewSyncWizardScreen(
                          controller: controller,
                          initialPeerId: 'dev_win',
                        ),
                      ),
                    );
                  },
                  child: const Text('Open'),
                ),
              ),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      await tester.tap(find.byKey(const Key('open_wizard_btn')));
      await tester.pumpAndSettle();
      expect(find.byType(NewSyncWizardScreen), findsOneWidget);

      await tester.ensureVisible(
        find.byKey(const Key('send_sync_request_button')),
      );
      await tester.tap(find.byKey(const Key('send_sync_request_button')));
      await tester.pumpAndSettle();

      // Wizard MUST pop back to parent screen so user does not tap again and create duplicates.
      expect(find.byType(NewSyncWizardScreen), findsNothing);
      expect(
        controller.contracts.where((c) => c.state == 'proposed').length,
        equals(1),
      );
      expect(find.textContaining('Saved sync "Camera"'), findsOneWidget);

      controller.dispose();
    },
  );

  testWidgets(
    'NewSyncWizardScreen stays open when propose_contract fails with validation_error',
    (tester) async {
      late FakeOrcsyncBackend backend;
      backend = FakeOrcsyncBackend(
        peers: [
          normalizeTestPeerJson({
            'device_id': 'dev_win',
            'display_name': 'Windows PC',
            'cert_fingerprint_blake3': '5' * 64,
            'endpoint_addr': '192.168.1.50:49210',
          }),
        ],
        collections: [
          normalizeTestCollectionJson({
            'collection_id': 'col_cam',
            'label': 'Camera',
            'local_path': '/storage/emulated/0/DCIM/Camera',
          }),
        ],
        contracts: [
          _contractJson(
            contractId: 'ctr_existing',
            sourceDeviceId: 'dev_me',
            targetDeviceId: 'dev_win',
            label: 'Existing',
            state: 'active',
          ),
        ],
        bindingsByContract: {
          'ctr_existing': {
            'source_bindings': {'map_existing': 'col_cam'},
            'target_endpoints': <String, String>{},
          },
        },
        handler: (req) async {
          if (req['cmd'] == 'propose_contract') {
            return const {
              'status': 'error',
              'code': 'validation_error',
              'disposition': 'terminal',
              'message': 'Invalid sync configuration',
            };
          }
          return backend.defaultHandle(req);
        },
      );

      final controller = AppController(
        backend: backend,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      await tester.pumpWidget(
        MaterialApp(
          theme: OrcTheme.dark(),
          home: Builder(
            builder: (ctx) => Scaffold(
              body: Center(
                child: ElevatedButton(
                  key: const Key('open_wizard_btn_fail'),
                  onPressed: () {
                    Navigator.of(ctx).push(
                      MaterialPageRoute<void>(
                        builder: (_) => NewSyncWizardScreen(
                          controller: controller,
                          initialPeerId: 'dev_win',
                        ),
                      ),
                    );
                  },
                  child: const Text('Open'),
                ),
              ),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      await tester.tap(find.byKey(const Key('open_wizard_btn_fail')));
      await tester.pumpAndSettle();
      await tester.ensureVisible(
        find.byKey(const Key('send_sync_request_button')),
      );
      await tester.tap(find.byKey(const Key('send_sync_request_button')));
      await tester.pumpAndSettle();

      // Zero changes persisted: wizard MUST stay open and display the error.
      expect(find.byType(NewSyncWizardScreen), findsOneWidget);
      expect(find.textContaining('Invalid sync configuration'), findsOneWidget);

      controller.dispose();
    },
  );

  test(
    'Protocol v2: expired proposed invite is marked isExpired + isDeletable and excluded from incomingProposals',
    () async {
      final pastIso = DateTime.now()
          .toUtc()
          .subtract(const Duration(hours: 2))
          .toIso8601String();
      final backend = FakeOrcsyncBackend(
        peers: [
          normalizeTestPeerJson({
            'device_id': 'dev_win',
            'display_name': 'Windows PC',
            'cert_fingerprint_blake3': '5' * 64,
            'endpoint_addr': '192.168.1.50:49210',
          }),
        ],
        contracts: [
          normalizeTestContractJson({
            'contract_id': 'ctr_expired_v2',
            'source_device_id': 'dev_win',
            'target_device_id': 'dev_me',
            'label': 'Old Invite',
            'state': 'proposed',
            'expires_at': pastIso,
          }),
        ],
      );

      final controller = AppController(
        backend: backend,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      expect(controller.contracts, hasLength(1));
      final ctr = controller.contracts.first;
      expect(ctr.state, equals('proposed'));
      expect(ctr.isExpired, isTrue);
      expect(ctr.isDeletable, isTrue);
      expect(ctr.friendlyStateLabel, equals('Expired'));
      expect(controller.incomingProposals, isEmpty);

      controller.dispose();
    },
  );

  testWidgets(
    'DevicesScreen folder rule sub-cards provide hover highlight, click cursor, chevron affordance, and open ContractDetailScreen',
    (tester) async {
      tester.view.physicalSize = const Size(1000, 800);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.resetPhysicalSize);

      final backend = FakeOrcsyncBackend(
        peers: [
          normalizeTestPeerJson({
            'device_id': 'dev_phone',
            'display_name': 'Pixel 9',
            'cert_fingerprint_blake3': '6' * 64,
            'endpoint_addr': '192.168.1.42:49210',
          }),
        ],
        contracts: [
          _contractJson(
            contractId: 'ctr_recv_hover',
            sourceDeviceId: 'dev_phone',
            targetDeviceId: 'dev_me',
            label: 'Camera Roll',
          ),
          _contractJson(
            contractId: 'ctr_send_hover',
            sourceDeviceId: 'dev_me',
            targetDeviceId: 'dev_phone',
            label: 'Work Docs',
          ),
        ],
      );

      final controller = AppController(
        backend: backend,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      await tester.pumpWidget(
        MaterialApp(
          theme: OrcTheme.dark(),
          home: Scaffold(
            body: DevicesScreen(
              controller: controller,
              focusedPeerId: 'dev_phone',
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      final recvCard = find.byKey(const Key('peer_rule_card_ctr_recv_hover'));
      final sendCard = find.byKey(const Key('peer_rule_card_ctr_send_hover'));
      expect(recvCard, findsOneWidget);
      expect(sendCard, findsOneWidget);

      // Each rule sub-card owns a transparent Material above its opaque background
      // so InkWell hover/splash paints visibly, plus folder & chevron affordances.
      expect(
        find.descendant(of: recvCard, matching: find.byType(Material)),
        findsAtLeastNWidgets(1),
      );
      expect(
        find.descendant(
          of: recvCard,
          matching: find.byIcon(Icons.folder_outlined),
        ),
        findsOneWidget,
      );
      final recvChevronFinder = find.descendant(
        of: recvCard,
        matching: find.byIcon(Icons.chevron_right),
      );
      expect(recvChevronFinder, findsOneWidget);
      expect(
        tester.widget<Icon>(recvChevronFinder).color,
        OrcThemeTokens.dark.textMuted,
      );

      // Accordion header inside OrcCard also sits inside OrcCard's transparent Material.
      final peerAccordion = find.byKey(const Key('peer_accordion_dev_phone'));
      expect(
        find.descendant(of: peerAccordion, matching: find.byType(Material)),
        findsAtLeastNWidgets(1),
      );

      // Hover over the Receiving folder title area with a desktop mouse pointer.
      final gesture = await tester.createGesture(kind: PointerDeviceKind.mouse);
      addTearDown(gesture.removePointer);
      await gesture.addPointer(location: Offset.zero);
      await tester.pump();

      final recvTitleCenter = tester.getCenter(
        find.descendant(of: recvCard, matching: find.text('Camera Roll')),
      );
      await gesture.moveTo(recvTitleCenter);
      await tester.pumpAndSettle();

      // Active mouse cursor switches to click pointer and chevron/border highlight.
      expect(
        RendererBinding.instance.mouseTracker.debugDeviceActiveCursor(1),
        SystemMouseCursors.click,
      );
      expect(
        tester.widget<Icon>(recvChevronFinder).color,
        OrcThemeTokens.dark.amberText,
      );

      // Hovering nested OrcButton and OrcSwitch also keeps clickable pointer cursor.
      final openFolderCenter = tester.getCenter(
        find.descendant(of: recvCard, matching: find.text('Open Folder')),
      );
      await gesture.moveTo(openFolderCenter);
      await tester.pumpAndSettle();
      expect(
        RendererBinding.instance.mouseTracker.debugDeviceActiveCursor(1),
        SystemMouseCursors.click,
      );

      final switchCenter = tester.getCenter(
        find.descendant(of: recvCard, matching: find.byType(OrcSwitch)),
      );
      await gesture.moveTo(switchCenter);
      await tester.pumpAndSettle();
      expect(
        RendererBinding.instance.mouseTracker.debugDeviceActiveCursor(1),
        SystemMouseCursors.click,
      );

      // Moving away restores unhovered chevron tint.
      await gesture.moveTo(Offset.zero);
      await tester.pumpAndSettle();
      expect(
        tester.widget<Icon>(recvChevronFinder).color,
        OrcThemeTokens.dark.textMuted,
      );

      // Clicking the Receiving folder card opens ContractDetailScreen.
      await tester.tap(
        find.descendant(of: recvCard, matching: find.text('Camera Roll')),
      );
      await tester.pumpAndSettle();
      expect(find.byType(ContractDetailScreen), findsOneWidget);

      controller.dispose();
    },
  );

  testWidgets(
    'NewSyncWizardScreen option chips highlight selection with thicker contour and never render overlapping checkmarks',
    (tester) async {
      final backend = FakeOrcsyncBackend(
        peers: [
          normalizeTestPeerJson({
            'device_id': 'dev_a',
            'display_name': 'Laptop A',
            'cert_fingerprint_blake3': '7' * 64,
          }),
          normalizeTestPeerJson({
            'device_id': 'dev_b',
            'display_name': 'Desktop B',
            'cert_fingerprint_blake3': '8' * 64,
          }),
        ],
        collections: [
          normalizeTestCollectionJson({
            'collection_id': 'col_cam',
            'label': 'Camera',
            'local_path': '/storage/emulated/0/DCIM/Camera',
          }),
        ],
      );

      final controller = AppController(
        backend: backend,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      await tester.pumpWidget(
        MaterialApp(
          theme: OrcTheme.light(),
          home: NewSyncWizardScreen(controller: controller),
        ),
      );
      await tester.pumpAndSettle();

      final theme = Theme.of(
        tester.element(find.byType(NewSyncWizardScreen)),
      );
      expect(theme.chipTheme.showCheckmark, isFalse);
      expect(theme.chipTheme.selectedColor, OrcThemeTokens.light.oliveTop);

      final selectedSide = WidgetStateProperty.resolveAs<BorderSide?>(
        theme.chipTheme.side,
        {WidgetState.selected},
      );
      final unselectedSide = WidgetStateProperty.resolveAs<BorderSide?>(
        theme.chipTheme.side,
        const <WidgetState>{},
      );
      expect(selectedSide?.width, 2.0);
      expect(selectedSide?.color, OrcThemeTokens.light.oliveLip);
      expect(unselectedSide?.width, 1.0);

      // Select Laptop A and verify avatar-bearing ChoiceChips disable checkmarks
      // and style selected vs unselected icons cleanly.
      await tester.tap(find.widgetWithText(ChoiceChip, 'Laptop A'));
      await tester.pumpAndSettle();

      final deviceChip = tester.widget<ChoiceChip>(
        find.widgetWithText(ChoiceChip, 'Laptop A'),
      );
      expect(deviceChip.selected, isTrue);
      expect(deviceChip.showCheckmark, isFalse);
      expect((deviceChip.avatar as Icon).color, OrcThemeTokens.light.oliveOn);

      final unselectedDeviceChip = tester.widget<ChoiceChip>(
        find.widgetWithText(ChoiceChip, 'Desktop B'),
      );
      expect(unselectedDeviceChip.selected, isFalse);
      expect(
        (unselectedDeviceChip.avatar as Icon).color,
        OrcThemeTokens.light.textSecondary,
      );

      // Verify actual rendered chip label colors in Light Mode are dark & readable (never white).
      final selectedLabelStyle = DefaultTextStyle.of(
        tester.element(find.text('Laptop A')),
      ).style;
      final unselectedLabelStyle = DefaultTextStyle.of(
        tester.element(find.text('Desktop B')),
      ).style;
      expect(selectedLabelStyle.color, OrcThemeTokens.light.oliveOn);
      expect(unselectedLabelStyle.color, OrcThemeTokens.light.textPrimary);

      // Light theme primary/text/outlined button foreground uses high-contrast amberText.
      expect(theme.colorScheme.primary, OrcThemeTokens.light.amberText);
      expect(
        theme.textButtonTheme.style?.foregroundColor?.resolve({}),
        OrcThemeTokens.light.amberText,
      );
      expect(
        theme.outlinedButtonTheme.style?.foregroundColor?.resolve({}),
        OrcThemeTokens.light.amberText,
      );

      controller.dispose();
    },
  );
}
