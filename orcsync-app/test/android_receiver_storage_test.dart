import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:orcsync_app/screens/approve_contract_screen.dart';
import 'package:orcsync_app/screens/folders_screen.dart';
import 'package:orcsync_app/screens/settings_screen.dart';
import 'package:orcsync_app/screens/sync_screen.dart';
import 'package:orcsync_app/services/platform_io_service.dart';
import 'package:orcsync_app/state/app_controller.dart';

import 'helpers/fake_orcsync_backend.dart';
import 'package:orcsync_app/utils/folder_display_utils.dart';

class _FakePlatformIoService extends PlatformIoService {
  PickedFolderResult? nextPick;
  bool? lastPickWritable;
  OpenFolderOutcome nextOpenOutcome = OpenFolderOutcome.opened;
  String? lastOpenedPath;
  bool? lastBgServiceActive;
  bool? lastBgServiceHighPower;
  String? lastBgServiceStatus;

  _FakePlatformIoService()
      : super(
          isAndroidOverride: () => true,
          getDirectoryPathOverride: ({String? confirmButtonText}) async => null,
        );

  @override
  Future<PickedFolderResult?> pickFolder({
    bool writable = false,
    bool preferDownloadOrSync = false,
  }) async {
    lastPickWritable = writable;
    return nextPick;
  }

  @override
  Future<OpenFolderOutcome> openDirectoryInFileExplorerDetailed(
    String pathOrUri,
  ) async {
    lastOpenedPath = pathOrUri;
    return nextOpenOutcome;
  }

  @override
  Future<void> setAndroidBackgroundSyncService({
    required bool active,
    bool highPower = false,
    String? statusText,
  }) async {
    lastBgServiceActive = active;
    lastBgServiceHighPower = highPower;
    lastBgServiceStatus = statusText;
  }
}

FakeOrcsyncBackend _makeAndroidReceiverBackend() => FakeOrcsyncBackend(
      archiveDir: '/data/user/0/com.orcsync.orcsync_app/files/orcsync/archive',
      backendLabel: 'fake-android-receiver',
      deviceId: 'dev_android',
      displayName: 'OnePlus DN2103',
      certFingerprint: 'aaaa1111bbbb2222cccc3333dddd4444',
      peerListenAddr: '192.168.1.50:49210',
      platform: 'android',
      observationNotice: '',
      availableArchiveBytes: 8 * 1024 * 1024 * 1024,
      archiveEntriesCount: 12,
      defaultCommittedCount: 12,
      defaultIsConfigured: false,
      defaultIsAppPrivate: true,
      requireSafTargetsOnly: true,
      currentContractTargetRoot:
          '/data/user/0/com.orcsync.orcsync_app/files/orcsync/archive',
      peers: const [
        {
          'device_id': 'dev_linux',
          'display_name': 'Ubuntu PC',
          'cert_fingerprint_blake3': 'eeee5555ffff6666',
          'endpoint_addr': '192.168.1.10:49210',
          'paired_at': '2026-11-30T00:00:00Z',
          'revoked': false,
          'capabilities_generation': 1,
        },
      ],
    );

Map<String, dynamic> _incomingContractJson({
  String id = 'ctr_1',
  String state = 'proposed',
}) {
  final doc = {
    'schema_version': 2,
    'protocol_version': 1,
    'contract_id': id,
    'revision': 1,
    'source_device_id': 'dev_linux',
    'target_device_id': 'dev_android',
    'source_mappings': [
      {
        'mapping_id': 'map_1',
        'label': 'Linux Docs',
        'selection_start_mode': 'include_existing',
        'rename_policy': 'create_new_entry',
        'include_extensions': const [],
        'max_file_bytes': null,
        'offered_metadata_fields': const ['fs.mtime'],
      }
    ],
    'target_terms': const {},
  };
  return {
    'contract_id': id,
    'revision': 1,
    'source_device_id': 'dev_linux',
    'target_device_id': 'dev_android',
    'document_json': jsonEncode(doc),
    'document_digest': {'algorithm': 'blake3', 'value': 'a' * 64},
    'state': state,
    'updated_at': '2026-11-30T10:00:00Z',
  };
}

void main() {
  test('formatReadableFolderPath & isAppPrivateAndroidPath handle SAF and app-private paths', () {
    expect(
      isAppPrivateAndroidPath(
        '/data/user/0/com.orcsync.orcsync_app/files/orcsync/archive',
      ),
      isTrue,
    );
    expect(isAppPrivateAndroidPath('/home/user/Orcsync'), isFalse);
    expect(
      isAppPrivateAndroidPath(
        'content://com.android.externalstorage.documents/tree/primary%3ADocuments%2FOrcsync',
      ),
      isFalse,
    );
    expect(
      formatReadableFolderPath(
        'content://com.android.externalstorage.documents/tree/primary%3ADocuments%2FOrcsync',
      ),
      'Documents/Orcsync',
    );
    expect(
      formatReadableFolderPath(
        'content://com.android.externalstorage.documents/tree/primary%3ADocuments%2FOrcsync/document/primary%3ADocuments%2FOrcsync%2FLinux%20Docs',
      ),
      'Documents/Orcsync/Linux Docs',
    );
  });

  testWidgets(
    'ApproveContractScreen Android onboarding requires shared folder, accepts content:// pick, and sets default',
    (tester) async {
      final backend = _makeAndroidReceiverBackend();
      backend.contracts = [_incomingContractJson(state: 'proposed')];
      final io = _FakePlatformIoService();
      const pickedSafUri =
          'content://com.android.externalstorage.documents/tree/primary%3ADocuments%2FOrcsync';
      io.nextPick = const PickedFolderResult(
        pathOrUri: pickedSafUri,
        suggestedLabel: 'Orcsync',
      );

      final ctrl = AppController(
        backend: backend,
        platformIo: io,
        enablePeriodicRefresh: false,
      );
      await ctrl.initialize();

      await tester.pumpWidget(
        MaterialApp(
          home: ApproveContractScreen(
            controller: ctrl,
            contract: ctrl.contracts.first,
          ),
        ),
      );
      await tester.pumpAndSettle();

      // Onboarding banner shown & Accept disabled while unconfigured on Android
      expect(find.byKey(const Key('android_choose_shared_folder_banner')), findsOneWidget);
      final approveBtnBefore = tester.widget<FilledButton>(
        find.byKey(const Key('approve_contract_button')),
      );
      expect(approveBtnBefore.onPressed, isNull);

      // Tap Choose Folder -> picks SAF content:// URI with writable: true
      await tester.tap(find.byKey(const Key('change_destination_button')));
      await tester.pumpAndSettle();

      expect(io.lastPickWritable, isTrue);
      expect(find.text('Documents/Orcsync'), findsWidgets);
      expect(find.byKey(const Key('set_as_default_folder_checkbox')), findsOneWidget);

      // Accept & Start is now enabled -> tap it
      await tester.tap(find.byKey(const Key('approve_contract_button')));
      await tester.pumpAndSettle();

      final setDefaultCmd = backend.sentCommands.firstWhere(
        (c) => c['cmd'] == 'set_default_destination_root',
      );
      expect(setDefaultCmd['destination_root'], pickedSafUri);

      final approveCmd = backend.sentCommands.firstWhere(
        (c) => c['cmd'] == 'target_approve_contract',
      );
      final endpoints = approveCmd['local_target_endpoints'] as Map;
      expect(endpoints['map_1'], pickedSafUri);

      ctrl.dispose();
    },
  );

  testWidgets(
    'ContractDetailScreen shows app-private notice and accepts content:// SAF change',
    (tester) async {
      final backend = _makeAndroidReceiverBackend();
      backend.contracts = [_incomingContractJson(state: 'active')];
      final io = _FakePlatformIoService();
      const newSafUri =
          'content://com.android.externalstorage.documents/tree/primary%3ADocuments%2FShared';
      io.nextPick = const PickedFolderResult(
        pathOrUri: newSafUri,
        suggestedLabel: 'Shared',
      );

      final ctrl = AppController(
        backend: backend,
        platformIo: io,
        enablePeriodicRefresh: false,
      );
      await ctrl.initialize();

      await tester.pumpWidget(
        MaterialApp(
          home: ContractDetailScreen(
            controller: ctrl,
            contractKey: 'ctr_1:1',
            onOpenLogs: () {},
          ),
        ),
      );
      await tester.pumpAndSettle();

      expect(find.byKey(const Key('app_private_storage_notice')), findsOneWidget);
      expect(find.byKey(const Key('move_to_shared_folder_button')), findsOneWidget);

      await tester.tap(find.byKey(const Key('move_to_shared_folder_button')));
      await tester.pumpAndSettle();

      expect(io.lastPickWritable, isTrue);
      final updateCmd = backend.sentCommands.firstWhere(
        (c) => c['cmd'] == 'update_contract_target_root',
      );
      expect(updateCmd['archive_root'], newSafUri);

      ctrl.dispose();
    },
  );

  testWidgets(
    'SettingsScreen lets user change Default Received Folder with writable SAF pick',
    (tester) async {
      final backend = _makeAndroidReceiverBackend();
      final io = _FakePlatformIoService();
      const chosenSafUri =
          'content://com.android.externalstorage.documents/tree/primary%3ADocuments%2FOrcsync';
      io.nextPick = const PickedFolderResult(
        pathOrUri: chosenSafUri,
        suggestedLabel: 'Orcsync',
      );

      final ctrl = AppController(
        backend: backend,
        platformIo: io,
        enablePeriodicRefresh: false,
      );
      await ctrl.initialize();

      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(body: SettingsScreen(controller: ctrl)),
        ),
      );
      await tester.pumpAndSettle();

      final btn = find.byKey(const Key('change_default_destination_button'));
      await tester.scrollUntilVisible(btn, 200);
      await tester.pumpAndSettle();

      await tester.tap(btn);
      await tester.pumpAndSettle();

      expect(io.lastPickWritable, isTrue);
      final setCmd = backend.sentCommands.firstWhere(
        (c) => c['cmd'] == 'set_default_destination_root',
      );
      expect(setCmd['destination_root'], chosenSafUri);

      ctrl.dispose();
    },
  );

  testWidgets(
    'FoldersScreen Open Folder handles appPrivateInaccessible with Move to Shared Folder dialog',
    (tester) async {
      final backend = _makeAndroidReceiverBackend();
      backend.contracts = [_incomingContractJson(state: 'active')];
      backend.receivedDestinations = [
        {
          'contract_id': 'ctr_1',
          'contract_revision': 1,
          'sync_name': 'Linux Docs',
          'source_device_id': 'dev_linux',
          'source_device_name': 'Ubuntu PC',
          'contract_state': 'active',
          'destination_root':
              '/data/user/0/com.orcsync.orcsync_app/files/orcsync/archive',
          'total_files': 12,
          'last_sync_added_files': 12,
          'last_sync_at': '2026-11-30T10:05:00Z',
        }
      ];
      final io = _FakePlatformIoService()
        ..nextOpenOutcome = OpenFolderOutcome.appPrivateInaccessible
        ..nextPick = const PickedFolderResult(
          pathOrUri:
              'content://com.android.externalstorage.documents/tree/primary%3ADocuments%2FRecovered',
          suggestedLabel: 'Recovered',
        );

      final ctrl = AppController(
        backend: backend,
        platformIo: io,
        enablePeriodicRefresh: false,
      );
      await ctrl.initialize();

      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(body: FoldersScreen(controller: ctrl)),
        ),
      );
      await tester.pumpAndSettle();

      // Switch to Receiving segment
      await tester.tap(find.byKey(const Key('folders_filter_receiving')));
      await tester.pumpAndSettle();

      expect(find.byKey(const Key('received_app_private_banner_ctr_1')), findsOneWidget);

      // Tap Open Folder -> opens honest dialog instead of silently failing/opening root
      await tester.tap(find.byKey(const Key('open_received_folder_ctr_1')));
      await tester.pumpAndSettle();

      expect(find.text('Saved in App-Private Storage'), findsOneWidget);
      await tester.tap(find.text('Move to Shared Folder'));
      await tester.pumpAndSettle();

      expect(io.lastPickWritable, isTrue);
      final updateCmd = backend.sentCommands.firstWhere(
        (c) => c['cmd'] == 'update_contract_target_root',
      );
      expect(
        updateCmd['archive_root'],
        'content://com.android.externalstorage.documents/tree/primary%3ADocuments%2FRecovered',
      );

      ctrl.dispose();
    },
  );

  testWidgets(
    'Android SAF-only mode filters app-private paths from options and disables Accept even when legacy app-private paths exist',
    (tester) async {
      final backend = _makeAndroidReceiverBackend()
        ..requireSafTargetsOnly = true
        ..defaultDestinationRoot =
            '/data/user/0/com.orcsync.orcsync_app/files/orcsync/archive'
        ..defaultIsConfigured = false
        ..defaultIsAppPrivate = true
        ..contracts = [_incomingContractJson(state: 'proposed')]
        ..receivedDestinations = [
          {
            'contract_id': 'ctr_old',
            'contract_revision': 1,
            'sync_name': 'Old Legacy',
            'source_device_id': 'dev_linux',
            'source_device_name': 'Ubuntu PC',
            'contract_state': 'active',
            'destination_root':
                '/data/user/0/com.orcsync.orcsync_app/files/orcsync/archive',
            'total_files': 10,
            'last_sync_added_files': 10,
            'last_sync_at': '2026-11-30T10:00:00Z',
          }
        ];
      final io = _FakePlatformIoService()
        ..nextPick = const PickedFolderResult(
          pathOrUri:
              'content://com.android.externalstorage.documents/tree/primary%3ADocuments%2FMySync',
          suggestedLabel: 'MySync',
        );

      final ctrl = AppController(
        backend: backend,
        platformIo: io,
        enablePeriodicRefresh: false,
      );
      await ctrl.initialize();

      // App-private POSIX paths must be completely excluded from saveDestinationOptions
      expect(ctrl.requireSafTargetsOnly, isTrue);
      expect(ctrl.diagnostics!.effectiveDefaultDestinationRoot, isEmpty);
      expect(
        ctrl.saveDestinationOptions(
          currentDestination: '/data/user/0/com.orcsync.orcsync_app/files/orcsync/archive',
        ),
        isEmpty,
      );

      await tester.pumpWidget(
        MaterialApp(
          home: ApproveContractScreen(
            controller: ctrl,
            contract: ctrl.contracts.first,
          ),
        ),
      );
      await tester.pumpAndSettle();

      // Accept & Start must be disabled until user explicitly picks a SAF folder
      final acceptBtn = tester.widget<FilledButton>(
        find.byKey(const Key('approve_contract_button')),
      );
      expect(acceptBtn.onPressed, isNull);
      expect(find.byKey(const Key('android_choose_shared_folder_banner')), findsOneWidget);

      // Pick a SAF folder -> Accept & Start becomes enabled
      await tester.tap(find.byKey(const Key('change_destination_button')));
      await tester.pumpAndSettle();

      final acceptBtnEnabled = tester.widget<FilledButton>(
        find.byKey(const Key('approve_contract_button')),
      );
      expect(acceptBtnEnabled.onPressed, isNotNull);

      ctrl.dispose();
    },
  );

  test(
    'AppController keeps Android foreground service alive during active destination migration',
    () async {
      final backend = _makeAndroidReceiverBackend()
        ..migrationStatuses = [
          {
            'contract_id': 'ctr_1',
            'sync_state': 'migrating',
            'job': {
              'job_id': 'mig_1',
              'contract_id': 'ctr_1',
              'target_policy_seq': 2,
              'target_destination_root':
                  'content://com.android.externalstorage.documents/tree/primary%3ADocuments%2FTarget',
              'status': 'migrating',
              'total_entries': 8000,
              'already_in_place_count': 0,
              'movable_count': 8000,
              'moved_count': 1234,
              'missing_count': 0,
              'conflict_count': 0,
              'unroutable_count': 0,
              'failed_count': 0,
              'bytes_total': 10000000,
              'bytes_migrated': 1500000,
              'current_file_name': 'small_1234.txt',
              'started_at': '2026-11-30T16:00:00Z',
              'updated_at': '2026-11-30T16:01:00Z',
            },
          }
        ];
      final io = _FakePlatformIoService();

      final ctrl = AppController(
        backend: backend,
        platformIo: io,
        enablePeriodicRefresh: true,
      );
      await ctrl.initialize();
      await Future<void>.delayed(const Duration(milliseconds: 50));

      expect(io.lastBgServiceActive, isTrue);
      expect(io.lastBgServiceHighPower, isTrue);
      expect(io.lastBgServiceStatus, contains('Moving saved files (1234 / 8000)'));

      // Clear active migration -> releases high-power foreground service
      backend.migrationStatuses = [
        {
          'contract_id': 'ctr_1',
          'sync_state': 'in_sync',
        }
      ];
      await ctrl.refreshLocalState(silent: true);
      await Future<void>.delayed(const Duration(milliseconds: 50));

      expect(io.lastBgServiceHighPower, isFalse);

      ctrl.dispose();
    },
  );
}
