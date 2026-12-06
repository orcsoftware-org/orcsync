import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:orcsync_app/models/orcsync_models.dart';
import 'package:orcsync_app/screens/approve_contract_screen.dart';
import 'package:orcsync_app/screens/folders_screen.dart';
import 'package:orcsync_app/screens/new_sync_wizard.dart';
import 'package:orcsync_app/services/contract_suggestion_cache.dart';
import 'package:orcsync_app/services/platform_io_service.dart';
import 'package:orcsync_app/state/app_controller.dart';
import 'package:orcsync_app/utils/folder_display_utils.dart';

import 'helpers/fake_orcsync_backend.dart';

FakeOrcsyncBackend _makeStubBackend({
  List<Map<String, dynamic>> sourceCollections = const [],
  List<Map<String, dynamic>> receivedSummaries = const [],
  List<Map<String, dynamic>> contractsList = const [],
  List<Map<String, dynamic>> peersList = const [],
  Map<String, Map<String, dynamic>> bindingsByContract = const {},
}) =>
    FakeOrcsyncBackend(
      archiveDir: '/home/user/Shared',
      backendLabel: 'Stub Backend',
      deviceId: 'dev_me',
      displayName: 'Pixel 6',
      platform: 'android',
      activeContractsCountOverride: 1,
      collections: sourceCollections,
      receivedDestinations: receivedSummaries,
      contracts: contractsList,
      peers: peersList,
      bindingsByContract: bindingsByContract,
    );

class _RecordingPlatformIo extends PlatformIoService {
  final List<String> openedPaths = [];
  bool openResult;

  _RecordingPlatformIo({this.openResult = true});

  @override
  Future<bool> openDirectoryInFileExplorer(String pathOrUri) async {
    openedPaths.add(pathOrUri);
    return openResult;
  }

  @override
  Future<OpenFolderOutcome> openDirectoryInFileExplorerDetailed(String pathOrUri) async {
    final ok = await openDirectoryInFileExplorer(pathOrUri);
    return ok ? OpenFolderOutcome.opened : OpenFolderOutcome.noHandler;
  }
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  group('normalizeLocationKey', () {
    test('normalizes POSIX, Windows, file://, and dot segments', () {
      expect(
        normalizeLocationKey('/home/user/Pictures/Screenshots/'),
        equals('/home/user/Pictures/Screenshots'),
      );
      expect(
        normalizeLocationKey('/home/user//Pictures/./sub/../Screenshots///'),
        equals('/home/user/Pictures/Screenshots'),
      );
      expect(normalizeLocationKey('/'), equals('/'));
      expect(normalizeLocationKey('   '), equals(''));

      expect(
        normalizeLocationKey(r'c:\Users\Alice\Shared\'),
        equals('C:/Users/Alice/Shared'),
      );
      expect(
        normalizeLocationKey('C:/Users/Alice/Shared'),
        equals('C:/Users/Alice/Shared'),
      );
      expect(
        normalizeLocationKey('file:///home/user/Shared/'),
        equals('/home/user/Shared'),
      );
    });

    test('normalizes Android SAF URIs including /tree/X/document/X and encoding case', () {
      const safA =
          'content://com.android.externalstorage.documents/tree/primary%3ADownload%2FOrcsync%2FShared';
      const safB =
          'content://COM.ANDROID.EXTERNALSTORAGE.DOCUMENTS/tree/primary%3aDownload%2fOrcsync%2fShared%2F';
      const safTreeDoc =
          'content://com.android.externalstorage.documents/tree/primary%3ADownload%2FOrcsync%2FShared/document/primary%3ADownload%2FOrcsync%2FShared';
      const safOther =
          'content://com.android.externalstorage.documents/tree/primary%3APictures%2FScreenshots';

      expect(normalizeLocationKey(safA), equals(normalizeLocationKey(safB)));
      expect(normalizeLocationKey(safA), equals(normalizeLocationKey(safTreeDoc)));
      expect(normalizeLocationKey(safA), isNot(equals(normalizeLocationKey(safOther))));
    });

    test('decodes UTF-8 percent-encoded SAF segments cleanly', () {
      const safUtf8 =
          'content://com.android.externalstorage.documents/tree/primary%3ACaf%C3%A9%2FPhotos';
      expect(
        extractDisplaySegments(safUtf8),
        equals(['primary', 'Café', 'Photos']),
      );
    });

    test('joinLocalFolder and formatReadableFolderPath use OS-specific separators', () {
      expect(
        joinLocalFolder(r'C:\Users\alice\ORCSync', 'Camera'),
        equals(r'C:\Users\alice\ORCSync\Camera'),
      );
      expect(
        joinLocalFolder(r'C:\Users\alice\ORCSync\', r'\Camera'),
        equals(r'C:\Users\alice\ORCSync\Camera'),
      );
      expect(
        joinLocalFolder('/home/alice/ORCSync/', 'Camera'),
        equals('/home/alice/ORCSync/Camera'),
      );
      expect(
        formatReadableFolderPath(r'C:\Users\alice\ORCSync/foobar'),
        equals(r'C:\Users\alice\ORCSync\foobar'),
      );
      expect(
        formatReadableFolderPath(
          'content://com.android.externalstorage.documents/tree/primary%3ADownload%2FORCSync',
        ),
        equals('Download/ORCSync'),
      );
    });
  });

  group('disambiguateFolderLabels & deduplication', () {
    test('uses basename only when all folder names are unique', () {
      final paths = [
        '/home/user/Pictures/Screenshots',
        '/home/user/Download/Shared',
        '/home/user/Documents/Notes',
      ];
      expect(
        disambiguateFolderLabels(paths, pathOf: (p) => p),
        equals(['Screenshots', 'Shared', 'Notes']),
      );
    });

    test('includes immediate parent when basenames collide but parents differ', () {
      final paths = [
        '/home/user/Pictures/Screenshots',
        '/home/user/DCIM/Screenshots',
        '/home/user/Download/Shared',
      ];
      expect(
        disambiguateFolderLabels(paths, pathOf: (p) => p),
        equals(['Pictures/Screenshots', 'DCIM/Screenshots', 'Shared']),
      );
    });

    test('uses first non-matching ancestor with ellipsis when parents also match', () {
      final paths = [
        '/mnt/foo/Media/Screenshots',
        '/mnt/bar/Media/Screenshots',
      ];
      expect(
        disambiguateFolderLabels(paths, pathOf: (p) => p),
        equals(['foo/.../Screenshots', 'bar/.../Screenshots']),
      );
    });

    test('walks multiple matching ancestors to find first non-matching ancestor', () {
      final paths = [
        '/storage/foo/a/b/Screenshots',
        '/storage/bar/a/b/Screenshots',
      ];
      expect(
        disambiguateFolderLabels(paths, pathOf: (p) => p),
        equals(['foo/.../Screenshots', 'bar/.../Screenshots']),
      );
    });

    test('handles mixed group of distinct parent and matching parent cleanly', () {
      final paths = [
        '/foo/Pictures/Screenshots',
        '/bar/Pictures/Screenshots',
        '/baz/DCIM/Screenshots',
      ];
      expect(
        disambiguateFolderLabels(paths, pathOf: (p) => p),
        equals([
          'foo/.../Screenshots',
          'bar/.../Screenshots',
          'DCIM/Screenshots',
        ]),
      );
    });

    test('handles different path depths and root paths without collisions', () {
      final rootVsNested = [
        '/Screenshots',
        '/Pictures/Screenshots',
      ];
      expect(
        disambiguateFolderLabels(rootVsNested, pathOf: (p) => p),
        equals(['/Screenshots', 'Pictures/Screenshots']),
      );

      final shallowVsDeep = [
        '/Pictures/Screenshots',
        '/foo/Pictures/Screenshots',
      ];
      expect(
        disambiguateFolderLabels(shallowVsDeep, pathOf: (p) => p),
        equals(['Pictures/Screenshots', 'foo/.../Screenshots']),
      );
    });

    test('prevents cross-branch ellipsis collisions cleanly', () {
      final paths = [
        '/x/foo/a/Screenshots',
        '/x/bar/a/Screenshots',
        '/y/foo/b/Screenshots',
        '/y/baz/b/Screenshots',
      ];
      final labels = disambiguateFolderLabels(paths, pathOf: (p) => p);
      expect(labels.toSet().length, equals(4));
      expect(labels[1], equals('bar/.../Screenshots'));
      expect(labels[3], equals('baz/.../Screenshots'));
      expect(labels[0], equals('foo/a/Screenshots'));
      expect(labels[2], equals('foo/b/Screenshots'));
    });

    test('disambiguates Android SAF URIs across parents, grandparents, and volumes', () {
      final safDifferentParents = [
        'content://com.android.externalstorage.documents/tree/primary%3APictures%2FScreenshots',
        'content://com.android.externalstorage.documents/tree/primary%3ADCIM%2FScreenshots',
      ];
      expect(
        disambiguateFolderLabels(safDifferentParents, pathOf: (p) => p),
        equals(['Pictures/Screenshots', 'DCIM/Screenshots']),
      );

      final safSameParents = [
        'content://com.android.externalstorage.documents/tree/primary%3Afoo%2FMedia%2FScreenshots',
        'content://com.android.externalstorage.documents/tree/primary%3Abar%2FMedia%2FScreenshots',
      ];
      expect(
        disambiguateFolderLabels(safSameParents, pathOf: (p) => p),
        equals(['foo/.../Screenshots', 'bar/.../Screenshots']),
      );

      final safMultiVolume = [
        'content://com.android.externalstorage.documents/tree/primary%3APictures%2FScreenshots',
        'content://com.android.externalstorage.documents/tree/1A2B-3C4D%3APictures%2FScreenshots',
      ];
      expect(
        disambiguateFolderLabels(safMultiVolume, pathOf: (p) => p),
        equals(['primary/.../Screenshots', '1A2B-3C4D/.../Screenshots']),
      );
    });

    test('buildDestinationOptions deduplicates canonical paths and disambiguates remaining', () {
      final opts = buildDestinationOptions(
        candidatePaths: const [
          '/home/user/Shared',
          '/home/user/Shared/',
          '/home/user/./Shared',
          '/mnt/foo/Media/Screenshots',
          '/mnt/bar/Media/Screenshots/',
        ],
        defaultArchiveDir: '/home/user/Shared/',
      );
      expect(opts.length, equals(3));
      expect(opts.map((o) => o.displayName).toList(), equals([
        'Shared',
        'foo/.../Screenshots',
        'bar/.../Screenshots',
      ]));
      expect(opts.first.isDefault, isTrue);
    });

    test('ContractSuggestionCache deduplicates trailing-slash archive roots and disambiguates', () async {
      final cache = ContractSuggestionCache();
      await cache.recordTargetApproval(
        contractId: 'c1',
        title: 'Sync 1',
        archiveRoot: '/home/user/Shared',
        routingTemplate: '{filename}',
        calendarTimezone: 'UTC',
        fallbackTemplate: 'UNSORTED/{filename}',
      );
      await cache.recordTargetApproval(
        contractId: 'c2',
        title: 'Sync 2',
        archiveRoot: '/home/user/Shared/',
        routingTemplate: '{filename}',
        calendarTimezone: 'UTC',
        fallbackTemplate: 'UNSORTED/{filename}',
      );
      await cache.recordTargetApproval(
        contractId: 'c3',
        title: 'Sync 3',
        archiveRoot: '/foo/Media/Screenshots',
        routingTemplate: '{filename}',
        calendarTimezone: 'UTC',
        fallbackTemplate: 'UNSORTED/{filename}',
      );
      await cache.recordTargetApproval(
        contractId: 'c4',
        title: 'Sync 4',
        archiveRoot: '/bar/Media/Screenshots',
        routingTemplate: '{filename}',
        calendarTimezone: 'UTC',
        fallbackTemplate: 'UNSORTED/{filename}',
      );

      final roots = cache.archiveRootSuggestions(limit: 10);
      expect(roots.length, equals(3));
      expect(
        roots.map((e) => e.label).toSet(),
        equals({'Shared', 'foo/.../Screenshots', 'bar/.../Screenshots'}),
      );
    });
  });

  group('PlatformIoService Android openFolder', () {
    const channel = MethodChannel('com.orcsync.app/platform');

    tearDown(() {
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
          .setMockMethodCallHandler(channel, null);
    });

    test('invokes native openFolder with SAF URI and local path on Android', () async {
      final recorded = <String>[];
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
          .setMockMethodCallHandler(channel, (call) async {
        if (call.method == 'openFolder') {
          final arg = (call.arguments as Map)['path']?.toString() ?? '';
          recorded.add(arg);
          return !arg.contains('unopenable');
        }
        return null;
      });

      final io = PlatformIoService(isAndroidOverride: () => true);

      expect(await io.openDirectoryInFileExplorer('   '), isFalse);
      expect(recorded, isEmpty);

      const safUri =
          'content://com.android.externalstorage.documents/tree/primary%3ADownload%2FShared';
      expect(await io.openDirectoryInFileExplorer('  $safUri  '), isTrue);
      expect(await io.openDirectoryInFileExplorer('/storage/emulated/0/Download/Shared'), isTrue);
      expect(await io.openDirectoryInFileExplorer('/unopenable/path'), isFalse);

      expect(recorded, equals([
        safUri,
        '/storage/emulated/0/Download/Shared',
        '/unopenable/path',
      ]));
    });
  });

  group('AppController & UI deduplication + disambiguation + open folder', () {
    testWidgets('FoldersScreen deduplicates stale duplicate folders, shows accurate counts, and opens folder',
        (WidgetTester tester) async {
      const safShared1 =
          'content://com.android.externalstorage.documents/tree/primary%3ADownload%2FShared';
      const safShared2 =
          'content://com.android.externalstorage.documents/tree/primary%3ADownload%2FShared%2F';
      const safShotsA =
          'content://com.android.externalstorage.documents/tree/primary%3Afoo%2FMedia%2FScreenshots';
      const safShotsB =
          'content://com.android.externalstorage.documents/tree/primary%3Abar%2FMedia%2FScreenshots';

      final backend = _makeStubBackend(
        peersList: [
          {
            'device_id': 'dev_pc',
            'display_name': 'Laptop',
            'cert_fingerprint_blake3': 'b' * 64,
            'endpoint_addr': '192.168.1.20:49210',
            'paired_at': '2026-11-29T10:00:00Z',
            'revoked': false,
            'capabilities_generation': 1,
          },
        ],
        sourceCollections: [
          {
            'collection_id': 'col_stale',
            'label': 'Shared',
            'adapter_kind': 'android_saf_source',
            'local_path': safShared1,
            'latest_generation': 0,
            'indexed_files_count': 0,
            'captured_versions_count': 0,
          },
          {
            'collection_id': 'col_active',
            'label': 'Shared',
            'adapter_kind': 'android_saf_source',
            'local_path': safShared2,
            'latest_generation': 2,
            'indexed_files_count': 7,
            'captured_versions_count': 7,
          },
          {
            'collection_id': 'col_shots_a',
            'label': 'Screenshots',
            'adapter_kind': 'android_saf_source',
            'local_path': safShotsA,
            'latest_generation': 1,
            'indexed_files_count': 3,
            'captured_versions_count': 3,
          },
          {
            'collection_id': 'col_shots_b',
            'label': 'Screenshots',
            'adapter_kind': 'android_saf_source',
            'local_path': safShotsB,
            'latest_generation': 1,
            'indexed_files_count': 5,
            'captured_versions_count': 5,
          },
        ],
        contractsList: [
          {
            'contract_id': 'ctr_send_shared',
            'revision': 1,
            'source_device_id': 'dev_me',
            'target_device_id': 'dev_pc',
            'state': 'active',
            'document_json': jsonEncode({
              'contract_id': 'ctr_send_shared',
              'revision': 1,
              'source_device_id': 'dev_me',
              'target_device_id': 'dev_pc',
              'source_mappings': [
                {
                  'mapping_id': 'm1',
                  'label': 'Shared',
                  'selection_start_mode': 'include_existing',
                  'rename_policy': 'create_new_entry',
                  'include_extensions': <String>[],
                },
              ],
              'target_terms': <String, dynamic>{},
            }),
            'updated_at': '2026-11-29T12:00:00Z',
          },
        ],
        bindingsByContract: {
          'ctr_send_shared': {
            'status': 'contract_bindings',
            'source_bindings': {'m1': 'col_active'},
            'target_endpoints': <String, dynamic>{},
          },
        },
        receivedSummaries: [
          {
            'contract_id': 'ctr_expired',
            'contract_revision': 1,
            'sync_name': 'Old Expired',
            'source_device_id': 'dev_pc',
            'source_device_name': 'Laptop',
            'contract_state': 'expired',
            'destination_root': '/storage/emulated/0/Download/Shared',
            'total_files': 4,
            'last_sync_added_files': 4,
          },
          {
            'contract_id': 'ctr_revoked_empty',
            'contract_revision': 1,
            'sync_name': 'Deleted Sync',
            'source_device_id': 'dev_pc',
            'source_device_name': 'Laptop',
            'contract_state': 'revoked',
            'destination_root': '/storage/emulated/0/Download/Shared',
            'total_files': 0,
            'last_sync_added_files': 0,
          },
          {
            'contract_id': 'ctr_active',
            'contract_revision': 1,
            'sync_name': 'Shared',
            'source_device_id': 'dev_pc',
            'source_device_name': 'Laptop',
            'contract_state': 'active',
            'destination_root': '/storage/emulated/0/Download/Shared/',
            'total_files': 7,
            'last_sync_added_files': 2,
            'last_sync_at': '2026-11-29T12:00:00Z',
          },
        ],
      );
      final io = _RecordingPlatformIo(openResult: true);
      final controller = AppController(
        backend: backend,
        platformIo: io,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      // Deduplicated from 4 raw collections -> 3 unique locations, keeping 7-file Shared!
      expect(controller.collections.length, equals(3));
      expect(
        controller.collections.firstWhere((c) => c.label == 'Shared').indexedFilesCount,
        equals(7),
      );
      expect(controller.receivedDestinations.length, equals(1));

      await tester.pumpWidget(
        MaterialApp(home: Scaffold(body: FoldersScreen(controller: controller))),
      );
      await tester.pumpAndSettle();

      // Segment counts match deduplicated active folders; Ready to Share section is retired
      expect(find.text('Receiving (1)'), findsOneWidget);
      expect(find.text('Sending (1)'), findsOneWidget);
      expect(find.byKey(const Key('ready_to_share_section')), findsNothing);
      expect(find.textContaining('Ready to Share'), findsNothing);

      // Shared appears with 7 files; tapping Open Folder invokes platformIo with the SAF URI
      expect(find.text('Shared'), findsWidgets);
      expect(find.textContaining('7 files'), findsWidgets);
      final sendCard = find.byKey(const Key('sending_folder_card_ctr_send_shared'));
      await tester.tap(find.descendant(of: sendCard, matching: find.text('Open Folder')));
      await tester.pumpAndSettle();
      expect(io.openedPaths, equals([safShared2]));
    });

    test('AppController prefers live-bound collection over unreferenced stale duplicate', () async {
      final backend = _makeStubBackend(
        sourceCollections: [
          {
            'collection_id': 'col_old_stale',
            'label': 'Shared',
            'adapter_kind': 'local_filesystem',
            'local_path': '/storage/emulated/0/Shared',
            'latest_generation': 5,
            'indexed_files_count': 42,
            'captured_versions_count': 42,
          },
          {
            'collection_id': 'col_live_bound',
            'label': 'Shared',
            'adapter_kind': 'local_filesystem',
            'local_path': '/storage/emulated/0/Shared/',
            'latest_generation': 1,
            'indexed_files_count': 7,
            'captured_versions_count': 7,
          },
        ],
        contractsList: [
          {
            'contract_id': 'ctr_live_1',
            'revision': 1,
            'source_device_id': 'dev_me',
            'target_device_id': 'dev_pc',
            'state': 'active',
            'document_json': jsonEncode({
              'contract_id': 'ctr_live_1',
              'revision': 1,
              'source_device_id': 'dev_me',
              'target_device_id': 'dev_pc',
              'source_mappings': [
                {
                  'mapping_id': 'm1',
                  'label': 'Shared',
                  'selection_start_mode': 'include_existing',
                  'rename_policy': 'create_new_entry',
                  'include_extensions': <String>[],
                },
              ],
              'target_terms': <String, dynamic>{},
            }),
            'updated_at': '2026-11-29T12:00:00Z',
          },
        ],
        bindingsByContract: {
          'ctr_live_1': {
            'status': 'contract_bindings',
            'source_bindings': {'m1': 'col_live_bound'},
            'target_endpoints': <String, dynamic>{},
          },
        },
      );
      final controller = AppController(
        backend: backend,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      expect(controller.collections.length, equals(1));
      expect(controller.collections.first.collectionId, equals('col_live_bound'));
      expect(controller.collections.first.indexedFilesCount, equals(7));
    });

    testWidgets('NewSyncWizardScreen deduplicates folders and shows disambiguated chips',
        (WidgetTester tester) async {
      final backend = _makeStubBackend(
        peersList: [
          {
            'device_id': 'dev_pc',
            'display_name': 'Laptop',
            'cert_fingerprint_blake3': 'b' * 64,
            'endpoint_addr': '192.168.1.20:49210',
            'paired_at': '2026-11-29T10:00:00Z',
            'revoked': false,
            'capabilities_generation': 1,
          },
        ],
        sourceCollections: [
          {
            'collection_id': 'c_shared_1',
            'label': 'Shared',
            'adapter_kind': 'local_filesystem',
            'local_path': '/storage/emulated/0/Shared',
            'latest_generation': 0,
            'indexed_files_count': 0,
            'captured_versions_count': 0,
          },
          {
            'collection_id': 'c_shared_2',
            'label': 'Shared',
            'adapter_kind': 'local_filesystem',
            'local_path': '/storage/emulated/0/Shared/',
            'latest_generation': 1,
            'indexed_files_count': 7,
            'captured_versions_count': 7,
          },
          {
            'collection_id': 'c_shots_1',
            'label': 'Screenshots',
            'adapter_kind': 'local_filesystem',
            'local_path': '/storage/emulated/0/Pictures/Screenshots',
            'latest_generation': 1,
            'indexed_files_count': 4,
            'captured_versions_count': 4,
          },
          {
            'collection_id': 'c_shots_2',
            'label': 'Screenshots',
            'adapter_kind': 'local_filesystem',
            'local_path': '/storage/emulated/0/DCIM/Screenshots',
            'latest_generation': 1,
            'indexed_files_count': 9,
            'captured_versions_count': 9,
          },
          {
            'collection_id': 'c_unused_old',
            'label': 'OldUnused',
            'adapter_kind': 'local_filesystem',
            'local_path': '/storage/emulated/0/OldUnused',
            'latest_generation': 1,
            'indexed_files_count': 2,
            'captured_versions_count': 2,
          },
        ],
        contractsList: [
          for (final entry in [
            ('ctr_sh', 'Shared', 'active'),
            ('ctr_s1', 'Screenshots', 'active'),
            ('ctr_s2', 'Screenshots', 'active'),
            ('ctr_old', 'OldUnused', 'revoked'),
          ])
            {
              'contract_id': entry.$1,
              'revision': 1,
              'source_device_id': 'dev_me',
              'target_device_id': 'dev_pc',
              'state': entry.$3,
              'document_json': jsonEncode({
                'contract_id': entry.$1,
                'revision': 1,
                'source_device_id': 'dev_me',
                'target_device_id': 'dev_pc',
                'source_mappings': [
                  {
                    'mapping_id': 'm1',
                    'label': entry.$2,
                    'selection_start_mode': 'include_existing',
                    'rename_policy': 'create_new_entry',
                    'include_extensions': <String>[],
                  },
                ],
                'target_terms': <String, dynamic>{},
              }),
              'updated_at': '2026-11-29T12:00:00Z',
            },
        ],
        bindingsByContract: {
          'ctr_sh': {
            'status': 'contract_bindings',
            'source_bindings': {'m1': 'c_shared_2'},
            'target_endpoints': <String, dynamic>{},
          },
          'ctr_s1': {
            'status': 'contract_bindings',
            'source_bindings': {'m1': 'c_shots_1'},
            'target_endpoints': <String, dynamic>{},
          },
          'ctr_s2': {
            'status': 'contract_bindings',
            'source_bindings': {'m1': 'c_shots_2'},
            'target_endpoints': <String, dynamic>{},
          },
          'ctr_old': {
            'status': 'contract_bindings',
            'source_bindings': {'m1': 'c_unused_old'},
            'target_endpoints': <String, dynamic>{},
          },
        },
      );
      final controller = AppController(
        backend: backend,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      await tester.pumpWidget(
        MaterialApp(home: NewSyncWizardScreen(controller: controller)),
      );
      await tester.pumpAndSettle();

      // Shared shown ONCE (deduplicated); distinct Screenshots disambiguated; unused/revoked omitted
      expect(find.widgetWithText(ChoiceChip, 'Shared'), findsOneWidget);
      expect(find.widgetWithText(ChoiceChip, 'Pictures/Screenshots'), findsOneWidget);
      expect(find.widgetWithText(ChoiceChip, 'DCIM/Screenshots'), findsOneWidget);
      expect(find.widgetWithText(ChoiceChip, 'OldUnused'), findsNothing);
    });

    testWidgets('ApproveContractScreen Save destination dropdown deduplicates paths and disambiguates names',
        (WidgetTester tester) async {
      final cache = ContractSuggestionCache();
      await cache.recordTargetApproval(
        contractId: 'old_1',
        title: 'Old Shared',
        archiveRoot: '/home/user/Shared/',
        routingTemplate: '{filename}',
        calendarTimezone: 'UTC',
        fallbackTemplate: 'UNSORTED/{filename}',
      );
      await cache.recordTargetApproval(
        contractId: 'old_2',
        title: 'Foo Shots',
        archiveRoot: '/mnt/foo/Media/Screenshots',
        routingTemplate: '{filename}',
        calendarTimezone: 'UTC',
        fallbackTemplate: 'UNSORTED/{filename}',
      );
      await cache.recordTargetApproval(
        contractId: 'old_3',
        title: 'Bar Shots',
        archiveRoot: '/mnt/bar/Media/Screenshots/',
        routingTemplate: '{filename}',
        calendarTimezone: 'UTC',
        fallbackTemplate: 'UNSORTED/{filename}',
      );

      final backend = _makeStubBackend(
        receivedSummaries: [
          {
            'contract_id': 'ctr_r1',
            'contract_revision': 1,
            'sync_name': 'Shared',
            'source_device_id': 'dev_pc',
            'source_device_name': 'Laptop',
            'contract_state': 'active',
            'destination_root': '/home/user/Shared',
            'total_files': 7,
            'last_sync_added_files': 7,
          },
        ],
      );
      final controller = AppController(
        backend: backend,
        suggestionCache: cache,
        enablePeriodicRefresh: false,
      );
      await controller.initialize();

      final incoming = makeTestContractModel(
        contractId: 'ctr_new',
        sourceDeviceId: 'dev_pc',
        targetDeviceId: 'dev_me',
        state: ContractStateDto.proposed,
        documentJson: jsonEncode({
          'schema_version': 2,
          'protocol_version': 1,
          'contract_id': 'ctr_new',
          'revision': 1,
          'source_device_id': 'dev_pc',
          'target_device_id': 'dev_me',
          'source_mappings': [
            {
              'mapping_id': 'm1',
              'label': 'Photos',
              'selection_start_mode': 'include_existing',
              'rename_policy': 'create_new_entry',
              'include_extensions': <String>[],
              'offered_metadata_fields': <String>[],
            },
          ],
          'target_terms': <String, dynamic>{},
        }),
        updatedAt: '2026-11-29T12:00:00Z',
      );

      await tester.pumpWidget(
        MaterialApp(
          home: ApproveContractScreen(
            controller: controller,
            contract: incoming,
          ),
        ),
      );
      await tester.pumpAndSettle();

      // Open Save destination dropdown
      final dropdown = find.byKey(const Key('save_destination_dropdown'));
      expect(dropdown, findsOneWidget);
      await tester.tap(dropdown);
      await tester.pumpAndSettle();

      // Shared appears ONLY ONCE despite appearing in archiveDir, receivedSummaries, AND cache (with trailing slash)
      expect(find.text('Shared'), findsOneWidget);
      // Distinct Screenshots with same parent disambiguated using first non-matching ancestor
      expect(find.text('foo/.../Screenshots'), findsOneWidget);
      expect(find.text('bar/.../Screenshots'), findsOneWidget);
      expect(find.text('Other folder…'), findsOneWidget);
    });
  });
}
