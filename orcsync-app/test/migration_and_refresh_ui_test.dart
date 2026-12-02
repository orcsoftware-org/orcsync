import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:orcsync_app/screens/folders_screen.dart';
import 'package:orcsync_app/screens/sync_screen.dart';
import 'package:orcsync_app/state/app_controller.dart';

import 'helpers/fake_orcsync_backend.dart';

FakeOrcsyncBackend _makeMigrationBackend() => FakeOrcsyncBackend(
      archiveDir: '/tmp/orcsync/archive',
      backendLabel: 'fake-migration',
      deviceId: 'dev_receiver',
      displayName: 'Linux PC',
      certFingerprint: 'aaaa1111bbbb2222cccc3333dddd4444',
      platform: 'ubuntu',
      observationNotice: '',
      archiveEntriesCount: 120,
      defaultCommittedCount: 120,
      currentContractTargetRoot: '/home/user/Pictures/Screenshots',
      peers: const [
        {
          'device_id': 'dev_sender',
          'display_name': 'Pixel 6',
          'cert_fingerprint_blake3': 'eeee5555ffff6666',
          'endpoint_addr': '192.168.1.25:49210',
          'paired_at': '2026-11-28T00:00:00Z',
          'revoked': false,
          'capabilities_generation': 1,
        },
      ],
    );

Map<String, dynamic> _receivingContractJson({
  required String contractId,
  required String selectionStartMode,
}) {
  final doc = {
    'schema_version': 1,
    'protocol_version': 1,
    'contract_id': contractId,
    'revision': 1,
    'source_device_id': 'dev_sender',
    'target_device_id': 'dev_receiver',
    'source_mappings': [
      {
        'mapping_id': 'map_1',
        'label': 'Screenshots',
        'selection_start_mode': selectionStartMode,
        'rename_policy': 'create_new_entry',
        'include_extensions': <String>[],
        'offered_metadata_fields': <String>['fs.mtime'],
      }
    ],
    'target_terms': {
      'map_1': {
        'mapping_id': 'map_1',
        'required_guarantees': ['atomic_visibility'],
      }
    },
  };
  return {
    'contract_id': contractId,
    'revision': 1,
    'source_device_id': 'dev_sender',
    'target_device_id': 'dev_receiver',
    'state': 'active',
    'document_json': jsonEncode(doc),
    'document_digest': {'algorithm': 'blake3', 'value': '1234567890abcdef' * 4},
  };
}

void main() {
  testWidgets('SyncScreen shows live migrating banner with progress and zero Archive copy',
      (tester) async {
    final backend = _makeMigrationBackend();
    backend.contracts = [
      _receivingContractJson(
        contractId: 'ctr_mig_1',
        selectionStartMode: 'include_existing',
      ),
    ];
    backend.migrationStatuses = [
      {
        'contract_id': 'ctr_mig_1',
        'sync_state': 'migrating',
        'job': {
          'job_id': 'mig_1',
          'contract_id': 'ctr_mig_1',
          'target_policy_seq': 2,
          'target_destination_root': '/home/user/Pictures/Screenshots',
          'status': 'migrating',
          'total_entries': 120,
          'already_in_place_count': 0,
          'movable_count': 120,
          'moved_count': 42,
          'missing_count': 0,
          'conflict_count': 0,
          'unroutable_count': 0,
          'failed_count': 0,
          'bytes_total': 1024000,
          'bytes_migrated': 400000,
          'current_file_name': 'shot_43.png',
          'started_at': '2026-11-29T18:00:00Z',
          'updated_at': '2026-11-29T18:00:05Z',
        },
      }
    ];

    final controller = AppController(
      backend: backend,
      enablePeriodicRefresh: false,
    );
    await controller.refreshLocalState(silent: true);

    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: SyncScreen(controller: controller, onOpenLogs: () {}),
        ),
      ),
    );
    await tester.pump();

    expect(find.byKey(const Key('migration_banner_ctr_mig_1')), findsOneWidget);
    expect(
      find.textContaining('Moving saved files for "Screenshots" • 42 / 120 moved'),
      findsOneWidget,
    );
    expect(find.byType(LinearProgressIndicator), findsWidgets);
    // Strict ADR-0001 terminology: zero "Archive" strings in UI
    expect(find.textContaining('Archive'), findsNothing);
    expect(find.textContaining('archive'), findsNothing);

    controller.dispose();
  });

  testWidgets(
      'ContractDetailScreen shows Request Refresh for IncludeExisting and hides it for FromActivation',
      (tester) async {
    final backend = _makeMigrationBackend();
    backend.contracts = [
      _receivingContractJson(
        contractId: 'ctr_inc',
        selectionStartMode: 'include_existing',
      ),
      _receivingContractJson(
        contractId: 'ctr_new_only',
        selectionStartMode: 'from_activation',
      ),
    ];
    backend.migrationStatuses = [
      {
        'contract_id': 'ctr_inc',
        'sync_state': 'completed_with_missing',
        'job': {
          'job_id': 'mig_inc',
          'contract_id': 'ctr_inc',
          'target_policy_seq': 2,
          'target_destination_root': '/home/user/Pictures/Screenshots',
          'status': 'completed_with_missing',
          'total_entries': 120,
          'already_in_place_count': 0,
          'movable_count': 118,
          'moved_count': 118,
          'missing_count': 2,
          'conflict_count': 3,
          'unroutable_count': 0,
          'failed_count': 0,
          'bytes_total': 1024000,
          'bytes_migrated': 1024000,
          'started_at': '2026-11-29T18:00:00Z',
          'updated_at': '2026-11-29T18:01:00Z',
        },
      },
      {
        'contract_id': 'ctr_new_only',
        'sync_state': 'completed_with_missing',
        'job': {
          'job_id': 'mig_new',
          'contract_id': 'ctr_new_only',
          'target_policy_seq': 2,
          'target_destination_root': '/home/user/Pictures/Screenshots',
          'status': 'completed_with_missing',
          'total_entries': 10,
          'already_in_place_count': 0,
          'movable_count': 8,
          'moved_count': 8,
          'missing_count': 2,
          'conflict_count': 0,
          'unroutable_count': 0,
          'failed_count': 0,
          'bytes_total': 10000,
          'bytes_migrated': 10000,
          'started_at': '2026-11-29T18:00:00Z',
          'updated_at': '2026-11-29T18:01:00Z',
        },
      },
    ];

    final controller = AppController(
      backend: backend,
      enablePeriodicRefresh: false,
    );
    await controller.refreshLocalState(silent: true);

    // 1. IncludeExisting sync: shows Request Refresh button + conflict notice
    await tester.pumpWidget(
      MaterialApp(
        home: ContractDetailScreen(
          controller: controller,
          contractKey: 'ctr_inc:1',
          onOpenLogs: () {},
        ),
      ),
    );
    await tester.pump();
    await tester.scrollUntilVisible(
      find.byKey(const Key('request_refresh_ctr_inc')),
      200,
    );
    expect(find.byKey(const Key('request_refresh_ctr_inc')), findsOneWidget);
    expect(
      find.textContaining('3 files were renamed with a unique suffix'),
      findsOneWidget,
    );
    expect(find.textContaining('Archive'), findsNothing);

    // Tap Request Refresh -> confirmation dialog -> confirm -> sends request_contract_refresh
    await tester.ensureVisible(find.byKey(const Key('request_refresh_ctr_inc')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('request_refresh_ctr_inc')));
    await tester.pumpAndSettle();
    expect(find.text('Request Refresh from Pixel 6?'), findsOneWidget);
    await tester.tap(find.text('Request Refresh'));
    await tester.pumpAndSettle();
    expect(
      backend.sentCommands.any(
        (m) => m['cmd'] == 'request_contract_refresh' && m['contract_id'] == 'ctr_inc',
      ),
      isTrue,
    );

    // 2. FromActivation sync: MUST hide Request Refresh button and display explanation note
    await tester.pumpWidget(
      MaterialApp(
        home: ContractDetailScreen(
          controller: controller,
          contractKey: 'ctr_new_only:1',
          onOpenLogs: () {},
        ),
      ),
    );
    await tester.pump();
    await tester.scrollUntilVisible(
      find.byKey(const Key('refresh_unavailable_note_ctr_new_only')),
      200,
    );
    expect(find.byKey(const Key('request_refresh_ctr_new_only')), findsNothing);
    expect(
      find.text("Refresh isn't available for 'New files only' syncs."),
      findsOneWidget,
    );

    controller.dispose();
  });

  testWidgets('FoldersScreen Receiving view shows inline missing-files pill',
      (tester) async {
    final backend = _makeMigrationBackend();
    backend.receivedDestinations = [
      {
        'contract_id': 'ctr_rec_1',
        'contract_revision': 1,
        'sync_name': 'Screenshots',
        'source_device_id': 'dev_sender',
        'source_device_name': 'Pixel 6',
        'contract_state': 'active',
        'destination_root': '/home/user/Pictures/Screenshots',
        'total_files': 120,
        'last_sync_added_files': 5,
        'last_sync_at': '2026-11-29T18:00:00Z',
        'migration_status': {
          'contract_id': 'ctr_rec_1',
          'sync_state': 'completed_with_missing',
          'job': {
            'job_id': 'mig_r1',
            'contract_id': 'ctr_rec_1',
            'target_policy_seq': 2,
            'target_destination_root': '/home/user/Pictures/Screenshots',
            'status': 'completed_with_missing',
            'total_entries': 120,
            'already_in_place_count': 0,
            'movable_count': 118,
            'moved_count': 118,
            'missing_count': 2,
            'conflict_count': 0,
            'unroutable_count': 0,
            'failed_count': 0,
            'bytes_total': 1024000,
            'bytes_migrated': 1024000,
            'started_at': '2026-11-29T18:00:00Z',
            'updated_at': '2026-11-29T18:01:00Z',
          },
        },
      },
    ];

    final controller = AppController(
      backend: backend,
      enablePeriodicRefresh: false,
    );
    await controller.refreshLocalState(silent: true);

    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(body: FoldersScreen(controller: controller)),
      ),
    );
    await tester.pump();

    // Switch to Receiving segment
    await tester.tap(find.byKey(const Key('folders_filter_receiving')));
    await tester.pumpAndSettle();

    expect(find.byKey(const Key('received_migration_strip_ctr_rec_1')), findsOneWidget);
    expect(find.text('2 files not found locally'), findsOneWidget);
    expect(find.textContaining('Archive'), findsNothing);

    controller.dispose();
  });

  testWidgets('Dismissing missing files clears stuck FromActivation warning banner',
      (tester) async {
    final backend = _makeMigrationBackend();
    backend.contracts = [
      _receivingContractJson(
        contractId: 'ctr_mig_1',
        selectionStartMode: 'from_activation',
      ),
    ];
    backend.migrationStatuses = [
      {
        'contract_id': 'ctr_mig_1',
        'sync_state': 'completed_with_missing',
        'job': {
          'job_id': 'mig_missing_ack',
          'contract_id': 'ctr_mig_1',
          'target_policy_seq': 2,
          'target_destination_root': '/home/user/Pictures',
          'status': 'completed_with_missing',
          'total_entries': 4,
          'already_in_place_count': 3,
          'movable_count': 0,
          'moved_count': 0,
          'missing_count': 1,
          'conflict_count': 0,
          'unroutable_count': 0,
          'failed_count': 0,
          'acknowledged_count': 0,
          'bytes_total': 4096,
          'bytes_migrated': 0,
          'started_at': '2026-12-01T10:00:00Z',
          'updated_at': '2026-12-01T10:01:00Z',
        },
      },
    ];

    final controller = AppController(
      backend: backend,
      enablePeriodicRefresh: false,
    );
    await controller.refreshLocalState(silent: true);

    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: ListenableBuilder(
            listenable: controller,
            builder: (_, _) => SyncScreen(controller: controller, onOpenLogs: () {}),
          ),
        ),
      ),
    );
    await tester.pump();

    expect(find.byKey(const Key('migration_banner_ctr_mig_1')), findsOneWidget);
    expect(find.byKey(const Key('dismiss_missing_banner_ctr_mig_1')), findsOneWidget);

    await tester.tap(find.byKey(const Key('dismiss_missing_banner_ctr_mig_1')));
    await tester.pumpAndSettle();

    expect(
      backend.sentCommands.any((c) => c['cmd'] == 'acknowledge_missing_entries'),
      isTrue,
    );
    expect(find.byKey(const Key('migration_banner_ctr_mig_1')), findsNothing);
    expect(controller.migrationStatusByContractId['ctr_mig_1']?.syncState, 'in_sync');

    controller.dispose();
  });
}
