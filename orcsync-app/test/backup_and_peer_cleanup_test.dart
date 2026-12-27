import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:orcsync_app/screens/contract_detail_screen.dart';
import 'package:orcsync_app/screens/device_detail_screen.dart';
import 'package:orcsync_app/screens/devices_screen.dart';
import 'package:orcsync_app/screens/settings_screen.dart';
import 'package:orcsync_app/services/platform_io_service.dart';
import 'package:orcsync_app/state/app_controller.dart';
import 'package:orcsync_app/widgets/preset_widgets.dart';

import 'helpers/fake_orcsync_backend.dart';

void main() {
  testWidgets(
      'SettingsScreen exports and imports database backup with optional history and passphrase',
      (WidgetTester tester) async {
    tester.view.physicalSize = const Size(420, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    String? savedBackupJson;
    final encryptedBackupToImport = jsonEncode({
      'format_version': 1,
      'exported_at': '2026-12-06T12:00:00Z',
      'core_version': '0.4.2',
      'include_history': true,
      'encrypted': true,
      'device_display_name': 'Old Pixel',
      'trusted_peers_count': 2,
      'contracts_count': 3,
      'history_entries_count': 12,
      'payload': {
        'device_id': 'dev_old_pixel',
        'display_name': 'Old Pixel',
        'peers': [
          normalizeTestPeerJson({
            'device_id': 'dev_pc_1',
            'display_name': 'Linux PC',
            'cert_fingerprint_blake3': '1' * 64,
          }),
          normalizeTestPeerJson({
            'device_id': 'dev_pc_2',
            'display_name': 'Backup PC',
            'cert_fingerprint_blake3': '2' * 64,
          }),
        ],
        'contracts': [],
      },
    });

    final fakePlatformIo = PlatformIoService(
      isAndroidOverride: () => true,
      exportBackupOverride: ({
        required String suggestedFilename,
        required String content,
      }) async {
        savedBackupJson = content;
        return 'content://backup/$suggestedFilename';
      },
      pickBackupSourceOverride: () async => (
        path: null,
        content: encryptedBackupToImport,
      ),
    );

    final backend = FakeOrcsyncBackend(
      deviceId: 'dev_local_1',
      displayName: 'Current Phone',
      peers: [
        normalizeTestPeerJson({
          'device_id': 'dev_peer_1',
          'display_name': 'Work Laptop',
          'cert_fingerprint_blake3': 'a' * 64,
        }),
      ],
      contracts: [
        normalizeTestContractJson({
          'contract_id': 'ctr_1',
          'revision': 1,
          'source_device_id': 'dev_local_1',
          'target_device_id': 'dev_peer_1',
          'state': 'active',
          'document_json': jsonEncode({
            'contract_id': 'ctr_1',
            'source_mappings': [
              {'mapping_id': 'm1', 'label': 'Camera'}
            ],
          }),
        }),
      ],
    );

    final controller = AppController(
      backend: backend,
      platformIo: fakePlatformIo,
      enablePeriodicRefresh: false,
      enableStartupFolderPrompt: false,
    );
    await controller.initialize();
    addTearDown(controller.dispose);

    await tester.pumpWidget(
      MaterialApp(home: SettingsScreen(controller: controller)),
    );
    await tester.pumpAndSettle();

    // 1. Export backup with Include sync history enabled
    final exportTile = find.byKey(const Key('settings_export_backup_tile'));
    await tester.scrollUntilVisible(exportTile, 200);
    await tester.tap(exportTile);
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('export_backup_dialog')), findsOneWidget);
    await tester.tap(
      find.byKey(const Key('export_backup_include_history_switch')),
    );
    await tester.pump();
    // ADR-0010 D9: export button stays disabled until passphrase has >= 8 chars
    final exportConfirmBtn =
        find.byKey(const Key('export_backup_confirm_button'));
    expect(tester.widget<FilledButton>(exportConfirmBtn).onPressed, isNull);
    await tester.enterText(
      find.byKey(const Key('export_backup_passphrase_field')),
      'short',
    );
    await tester.pump();
    expect(tester.widget<FilledButton>(exportConfirmBtn).onPressed, isNull);
    await tester.enterText(
      find.byKey(const Key('export_backup_passphrase_field')),
      'strong-backup-pass',
    );
    await tester.pump();
    expect(tester.widget<FilledButton>(exportConfirmBtn).onPressed, isNotNull);
    await tester.tap(exportConfirmBtn);
    await tester.pumpAndSettle();

    expect(savedBackupJson, isNotNull);
    final exportedMap = jsonDecode(savedBackupJson!) as Map<String, dynamic>;
    expect(exportedMap['include_history'], isTrue);
    expect(exportedMap['trusted_peers_count'], 1);
    expect(exportedMap['contracts_count'], 1);

    // 2. Import encrypted backup
    final importTile = find.byKey(const Key('settings_import_backup_tile'));
    await tester.scrollUntilVisible(importTile, 200);
    await tester.tap(importTile);
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('import_backup_dialog')), findsOneWidget);
    expect(find.textContaining('2 paired devices, 3 syncs'), findsOneWidget);
    expect(
      find.byKey(const Key('import_backup_passphrase_field')),
      findsOneWidget,
    );
    await tester.enterText(
      find.byKey(const Key('import_backup_passphrase_field')),
      'secret-pass',
    );
    await tester.tap(find.byKey(const Key('import_backup_confirm_button')));
    await tester.pumpAndSettle();

    expect(controller.myDisplayName, 'Old Pixel');
    expect(controller.peers.length, 2);
  });

  testWidgets(
      'Removing a revoked device warns about incoming/sending syncs and removes them together',
      (WidgetTester tester) async {
    tester.view.physicalSize = const Size(420, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    final backend = FakeOrcsyncBackend(
      deviceId: 'dev_local_1',
      displayName: 'Phone',
      peers: [
        normalizeTestPeerJson({
          'device_id': 'dev_revoked_peer',
          'display_name': 'Old Laptop',
          'revoked': true,
          'cert_fingerprint_blake3': 'b' * 64,
        }),
        normalizeTestPeerJson({
          'device_id': 'dev_other_peer',
          'display_name': 'Other PC',
          'revoked': false,
          'cert_fingerprint_blake3': 'c' * 64,
        }),
      ],
      contracts: [
        normalizeTestContractJson({
          'contract_id': 'ctr_incoming',
          'revision': 1,
          'source_device_id': 'dev_revoked_peer',
          'target_device_id': 'dev_local_1',
          'state': 'active',
          'document_json': jsonEncode({
            'contract_id': 'ctr_incoming',
            'source_mappings': [
              {'mapping_id': 'm1', 'label': 'Incoming Docs'}
            ],
          }),
        }),
        normalizeTestContractJson({
          'contract_id': 'ctr_sending',
          'revision': 1,
          'source_device_id': 'dev_local_1',
          'target_device_id': 'dev_revoked_peer',
          'state': 'active',
          'document_json': jsonEncode({
            'contract_id': 'ctr_sending',
            'source_mappings': [
              {'mapping_id': 'm2', 'label': 'Sending Photos'}
            ],
          }),
        }),
        normalizeTestContractJson({
          'contract_id': 'ctr_keep',
          'revision': 1,
          'source_device_id': 'dev_other_peer',
          'target_device_id': 'dev_local_1',
          'state': 'active',
          'document_json': jsonEncode({
            'contract_id': 'ctr_keep',
            'source_mappings': [
              {'mapping_id': 'm3', 'label': 'Other Sync'}
            ],
          }),
        }),
      ],
    );

    final controller = AppController(
      backend: backend,
      enablePeriodicRefresh: false,
      enableStartupFolderPrompt: false,
    );
    await controller.initialize();
    addTearDown(controller.dispose);

    // 1. Test DevicesScreen Remove Device dialog & cleanup
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(body: DevicesScreen(controller: controller)),
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.text('Old Laptop'));
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(const Key('remove_peer_device_btn_dev_revoked_peer')),
    );
    await tester.pumpAndSettle();

    expect(
      find.text('Delete Old Laptop and all syncs?'),
      findsOneWidget,
    );
    expect(
      find.textContaining('1 incoming, 1 sending'),
      findsOneWidget,
    );
    await tester.tap(find.byKey(const Key('confirm_delete_peer_button')));
    await tester.pumpAndSettle();

    expect(controller.peers.map((p) => p.deviceId), ['dev_other_peer']);
    expect(controller.contracts.map((c) => c.contractId), ['ctr_keep']);
  });

  testWidgets(
      'DeviceDetailScreen Remove Device warns about incoming/sending syncs and pops after delete',
      (WidgetTester tester) async {
    tester.view.physicalSize = const Size(420, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    final backend = FakeOrcsyncBackend(
      deviceId: 'dev_local_1',
      displayName: 'Phone',
      peers: [
        normalizeTestPeerJson({
          'device_id': 'dev_revoked_peer',
          'display_name': 'Old Laptop',
          'revoked': true,
          'cert_fingerprint_blake3': 'b' * 64,
        }),
      ],
      contracts: [
        normalizeTestContractJson({
          'contract_id': 'ctr_sending',
          'revision': 1,
          'source_device_id': 'dev_local_1',
          'target_device_id': 'dev_revoked_peer',
          'state': 'paused',
          'document_json': jsonEncode({
            'contract_id': 'ctr_sending',
            'source_mappings': [
              {'mapping_id': 'm1', 'label': 'Sending Photos'}
            ],
          }),
        }),
      ],
    );

    final controller = AppController(
      backend: backend,
      enablePeriodicRefresh: false,
      enableStartupFolderPrompt: false,
    );
    await controller.initialize();
    addTearDown(controller.dispose);

    await tester.pumpWidget(
      MaterialApp(
        home: DeviceDetailScreen(
          controller: controller,
          peerDeviceId: 'dev_revoked_peer',
        ),
      ),
    );
    await tester.pumpAndSettle();

    final removeBtn = find.byKey(const Key('remove_peer_device_button'));
    await tester.scrollUntilVisible(removeBtn, 200);
    await tester.tap(removeBtn);
    await tester.pumpAndSettle();

    expect(find.text('Delete Old Laptop and all syncs?'), findsOneWidget);
    expect(find.textContaining('0 incoming, 1 sending'), findsOneWidget);

    await tester.tap(find.byKey(const Key('confirm_delete_peer_button')));
    await tester.pumpAndSettle();

    expect(controller.peers, isEmpty);
    expect(controller.contracts, isEmpty);
  });

  testWidgets(
      'Tapping incoming share request from DevicesScreen or DeviceDetailScreen opens Review Incoming Share form',
      (WidgetTester tester) async {
    tester.view.physicalSize = const Size(420, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    final backend = FakeOrcsyncBackend(
      deviceId: 'dev_local_1',
      displayName: 'Phone',
      peers: [
        normalizeTestPeerJson({
          'device_id': 'dev_sender_1',
          'display_name': 'Ubuntu PC',
          'cert_fingerprint_blake3': 'd' * 64,
        }),
      ],
      contracts: [
        normalizeTestContractJson({
          'contract_id': 'ctr_prop_1',
          'revision': 1,
          'source_device_id': 'dev_sender_1',
          'target_device_id': 'dev_local_1',
          'state': 'proposed',
          'document_json': jsonEncode({
            'contract_id': 'ctr_prop_1',
            'source_mappings': [
              {'mapping_id': 'm1', 'label': 'Camera Roll'}
            ],
          }),
        }),
      ],
    );

    final controller = AppController(
      backend: backend,
      enablePeriodicRefresh: false,
      enableStartupFolderPrompt: false,
    );
    await controller.initialize();
    addTearDown(controller.dispose);

    // 1. Tapping the incoming proposal row in DevicesScreen opens Review Incoming Share
    // (single peer starts expanded by default)
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(body: DevicesScreen(controller: controller)),
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.text('Camera Roll'));
    await tester.pumpAndSettle();

    expect(find.text('Review Incoming Share'), findsOneWidget);
    expect(find.byType(PresetIconCard), findsWidgets);
    expect(find.byKey(const Key('approve_contract_button')), findsOneWidget);

    await tester.pageBack();
    await tester.pumpAndSettle();

    // 2. Tapping the incoming proposal row in DeviceDetailScreen also opens Review Incoming Share
    await tester.pumpWidget(
      MaterialApp(
        home: DeviceDetailScreen(
          controller: controller,
          peerDeviceId: 'dev_sender_1',
        ),
      ),
    );
    await tester.pumpAndSettle();

    await tester.tap(find.text('Camera Roll'));
    await tester.pumpAndSettle();

    expect(find.text('Review Incoming Share'), findsOneWidget);
    expect(find.byType(PresetIconCard), findsWidgets);
    expect(find.byKey(const Key('approve_contract_button')), findsOneWidget);
  });

  testWidgets(
      'Existing incoming sync in ContractDetailScreen uses suggested layouts form and saves changes',
      (WidgetTester tester) async {
    tester.view.physicalSize = const Size(420, 900);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    final backend = FakeOrcsyncBackend(
      deviceId: 'dev_local_1',
      displayName: 'Phone',
      peers: [
        normalizeTestPeerJson({
          'device_id': 'dev_sender_1',
          'display_name': 'Ubuntu PC',
          'cert_fingerprint_blake3': 'd' * 64,
        }),
      ],
      contracts: [
        normalizeTestContractJson({
          'contract_id': 'ctr_active_in',
          'revision': 1,
          'source_device_id': 'dev_sender_1',
          'target_device_id': 'dev_local_1',
          'state': 'active',
          'document_json': jsonEncode({
            'contract_id': 'ctr_active_in',
            'source_mappings': [
              {'mapping_id': 'm1', 'label': 'Photos'}
            ],
          }),
        }),
      ],
      localPolicyByContract: {
        'ctr_active_in': {
          'status': 'contract_local_policy',
          'contract_id': 'ctr_active_in',
          'destination_root': '/home/user/ORCSync/Photos',
          'policies': [
            {
              'preset_id': 'preset_keep_folders',
              'routing_rule': {
                'template': '{rel_dir}/{filename}',
                'calendar_timezone': 'UTC',
                'missing_metadata_policy': {
                  'policy': 'route_to_fallback_dir',
                  'value': 'UNSORTED/{rel_dir}/{filename}',
                },
              },
              'collision_policy': 'add_timestamp',
              'share_layout_preview_with_sender': false,
            },
          ],
        },
      },
    );

    final controller = AppController(
      backend: backend,
      enablePeriodicRefresh: false,
      enableStartupFolderPrompt: false,
    );
    await controller.initialize();
    addTearDown(controller.dispose);

    await tester.pumpWidget(
      MaterialApp(
        home: ContractDetailScreen(
          controller: controller,
          contractKey: 'ctr_active_in',
          onOpenLogs: () {},
        ),
      ),
    );
    await tester.pumpAndSettle();

    // Uses the full review-style sections (suggested layouts, live preview, collision picker)
    expect(find.byKey(const Key('approve_destination_section')), findsOneWidget);
    expect(find.byKey(const Key('approve_structure_section')), findsOneWidget);
    expect(find.byKey(const Key('approve_example_preview')), findsOneWidget);
    expect(find.byType(PresetIconCard), findsWidgets);
    expect(find.text('Edit Rules'), findsNothing);
    expect(find.byKey(const Key('save_contract_changes_button')), findsNothing);

    await tester.scrollUntilVisible(
      find.byKey(const Key('approve_collision_section')),
      150,
    );
    expect(find.byKey(const Key('approve_collision_section')), findsOneWidget);

    // Selecting a suggested layout preset updates the form and reveals Save Changes
    await tester.scrollUntilVisible(find.text('By Date'), -150);
    await tester.tap(find.text('By Date'));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('save_contract_changes_button')), findsOneWidget);
    await tester.tap(find.byKey(const Key('save_contract_changes_button')));
    await tester.pumpAndSettle();

    final updateCmd = backend.sentCommands.firstWhere(
      (c) => c['cmd'] == 'update_contract_local_policy',
    );
    expect(updateCmd['preset_id'], 'preset_by_date');
    expect(
      (updateCmd['routing_rule'] as Map<String, dynamic>)['template'],
      '{yyyy}/{yyyy}-{mm}/{filename}',
    );
  });
}
