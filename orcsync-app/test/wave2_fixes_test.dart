import 'dart:async';
import 'dart:isolate';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:orcsync_app/backend/android_core_backend.dart';
import 'package:orcsync_app/models/orcsync_models.dart';
import 'package:orcsync_app/screens/approve_contract_screen.dart';
import 'package:orcsync_app/screens/home_shell.dart';
import 'package:orcsync_app/screens/preset_editor_screen.dart';
import 'package:orcsync_app/screens/sync_screen.dart';
import 'package:orcsync_app/services/platform_io_service.dart';
import 'package:orcsync_app/state/app_controller.dart';
import 'package:orcsync_app/theme/orcsync_theme.dart';
import 'package:orcsync_app/widgets/incoming_sync_form_sections.dart';
import 'package:orcsync_app/widgets/preset_widgets.dart';

import 'helpers/fake_orcsync_backend.dart';

void _mockFfiWorkerEntry(SendPort mainReplyPort) {
  final cmdPort = ReceivePort();
  mainReplyPort.send(cmdPort.sendPort);

  cmdPort.listen((message) {
    if (message is! List || message.length < 3) return;
    final id = message[0] as int;
    final op = message[1] as String;
    final payload = message[2];

    if (op == 'close') {
      mainReplyPort.send(<Object?>[id, true, '']);
      cmdPort.close();
      return;
    }
    if (op == 'shutdown') {
      mainReplyPort.send(<Object?>[id, true, 'shutdown_ok']);
      cmdPort.close();
      return;
    }
    if (op == 'exec') {
      final raw = payload as String;
      if (raw == 'slow') {
        Future<void>.delayed(const Duration(milliseconds: 120), () {
          mainReplyPort.send(<Object?>[id, true, 'slow_done']);
        });
      } else {
        mainReplyPort.send(<Object?>[id, true, 'echo:$raw']);
      }
      return;
    }
    mainReplyPort.send(<Object?>[id, true, 'ok:$op']);
  });
}

FakeOrcsyncBackend _makeWave2Backend({
  List<Map<String, dynamic>> peers = const [],
  List<Map<String, dynamic>> collections = const [],
  List<Map<String, dynamic>> contracts = const [],
  List<Map<String, dynamic>> presets = const [],
  Map<String, Map<String, dynamic>>? bindingsByContract,
  Map<String, Map<String, dynamic>>? localPolicyByContract,
  Map<String, Map<String, dynamic>>? progressByContract,
}) =>
    FakeOrcsyncBackend(
      archiveDir: '/home/user/OrcsyncArchive',
      backendLabel: 'Wave2 Stub',
      peers: peers,
      collections: collections,
      contracts: contracts,
      presets: presets,
      bindingsByContract: bindingsByContract,
      localPolicyByContract: localPolicyByContract,
      progressByContract: progressByContract,
    );

class _Wave2PlatformIo extends PlatformIoService {
  Future<PickedFolderResult?> Function()? onPickFolder;
  final StreamController<String> wifiEventsController = StreamController<String>.broadcast();
  final StreamController<String> sourceHintsController = StreamController<String>.broadcast();
  final List<({bool active, bool highPower, String statusText})> bgServiceCalls = [];
  final List<bool> multicastLockCalls = [];
  final List<List<String>> watchedSafUrisCalls = [];

  _Wave2PlatformIo({this.onPickFolder});

  @override
  Future<PickedFolderResult?> pickFolder({
    bool writable = false,
    bool preferDownloadOrSync = false,
  }) async {
    if (onPickFolder != null) return onPickFolder!();
    return null;
  }

  @override
  Stream<String> androidWifiEvents() => wifiEventsController.stream;

  @override
  Stream<String> androidSourceChangeHints() => sourceHintsController.stream;

  @override
  Future<void> setAndroidWatchedSafUris(List<String> uris) async {
    watchedSafUrisCalls.add(List<String>.of(uris));
  }

  @override
  Future<void> setAndroidBackgroundSyncService({
    required bool active,
    bool highPower = false,
    String statusText = 'Background sync active on Wi-Fi',
  }) async {
    bgServiceCalls.add((active: active, highPower: highPower, statusText: statusText));
  }

  @override
  Future<void> setAndroidMulticastLock(bool enabled) async {
    multicastLockCalls.add(enabled);
  }

  void close() {
    wifiEventsController.close();
    sourceHintsController.close();
  }
}

Map<String, dynamic> _makeContractJson({
  required String contractId,
  required String sourceDeviceId,
  required String targetDeviceId,
  required String state,
  String label = 'Screenshots',
}) {
  return normalizeTestContractJson({
    'contract_id': contractId,
    'source_device_id': sourceDeviceId,
    'target_device_id': targetDeviceId,
    'label': label,
    'state': state,
    'selection_start_mode': 'include_existing',
    'rename_policy': 'create_new_entry',
    'include_extensions': const <String>[],
    'updated_at': '2026-11-29T12:00:00Z',
  });
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  group('Linux dropped initial-sync settings fixes (B1–B5)', () {
    testWidgets(
      'ApproveContractScreen preserves user-picked destination when tapping a preset with defaultDestinationRoot',
      (tester) async {
        final backend = _makeWave2Backend(
          peers: [
            {
              'device_id': 'dev_phone',
              'display_name': 'Pixel 6',
              'cert_fingerprint_blake3': 'c' * 64,
              'endpoint_addr': '192.168.1.20:49210',
              'paired_at': '2026-11-29T10:00:00Z',
              'revoked': false,
              'capabilities_generation': 1,
            },
          ],
          presets: [
            {
              'preset_id': 'preset_type_date',
              'name': 'Type & Date',
              'subtitle': 'PHOTO / 2026-11',
              'icon_key': 'perm_media',
              'default_destination_root': null,
              'routing_rule': {
                'template': '{category}/{yyyy}-{mm}/{filename}',
                'calendar_timezone': 'UTC',
                'missing_metadata_policy': {
                  'policy': 'route_to_fallback_dir',
                  'value': '{category}/UNSORTED/{filename}',
                },
              },
            },
            {
              'preset_id': 'preset_shared_flat',
              'name': 'Keep Folders',
              'subtitle': 'Original folders',
              'icon_key': 'folder_copy',
              'default_destination_root': '/home/user/Shared',
              'routing_rule': {
                'template': '{rel_dir}/{filename}',
                'calendar_timezone': 'UTC',
                'missing_metadata_policy': {
                  'policy': 'route_to_fallback_dir',
                  'value': 'UNSORTED/{rel_dir}/{filename}',
                },
              },
            },
          ],
          contracts: [
            _makeContractJson(
              contractId: 'ctr_scr',
              sourceDeviceId: 'dev_phone',
              targetDeviceId: 'dev_me',
              state: 'proposed',
              label: 'Screenshots',
            ),
          ],
        );

        final platformIo = _Wave2PlatformIo(
          onPickFolder: () async => const PickedFolderResult(
            pathOrUri: '/home/user/Pictures/Screenshots',
            suggestedLabel: 'Screenshots',
          ),
        );
        addTearDown(platformIo.close);

        final controller = AppController(
          backend: backend,
          platformIo: platformIo,
          enablePeriodicRefresh: false,
        );
        await controller.initialize();
        addTearDown(controller.dispose);

        await tester.pumpWidget(
          MaterialApp(
            home: ApproveContractScreen(
              controller: controller,
              contract: controller.contracts.first,
            ),
          ),
        );
        await tester.pumpAndSettle();

        // PresetIconCard displays defaultDestinationRoot basename ("Shared") clearly.
        expect(find.text('Shared'), findsWidgets);

        // 1. User clicks Change and picks /home/user/Pictures/Screenshots.
        await tester.tap(find.byKey(const Key('change_destination_button')));
        await tester.pumpAndSettle();
        expect(find.text('/home/user/Pictures/Screenshots'), findsOneWidget);

        // 2. User taps the Keep Folders preset card which carries defaultDestinationRoot='/home/user/Shared'.
        final sharedPresetFinder =
            find.byKey(const Key('preset_card_preset_shared_flat'));
        await tester.ensureVisible(sharedPresetFinder);
        await tester.pumpAndSettle();
        await tester.tap(sharedPresetFinder);
        await tester.pumpAndSettle();

        // Scroll back to the destination section — user-picked destination MUST remain preserved!
        await tester.scrollUntilVisible(
          find.byKey(const Key('change_destination_button')),
          -150,
        );
        await tester.pumpAndSettle();
        expect(find.text('/home/user/Pictures/Screenshots'), findsOneWidget);

        // 3. Tap Accept & Start and verify target_approve_contract payload.
        await tester.tap(find.byKey(const Key('approve_contract_button')));
        await tester.pumpAndSettle();

        final approveCmd = backend.sentCommands.firstWhere(
          (c) => c['cmd'] == 'target_approve_contract',
        );
        expect(approveCmd['destination_root'], equals('/home/user/Pictures/Screenshots'));
        expect((approveCmd['routing_rule'] as Map)['template'], equals('{rel_dir}/{filename}'));
      },
    );

    testWidgets(
      'ApproveContractScreen shows Custom layout badge after Customize and propagates cleared destination',
      (tester) async {
        final backend = _makeWave2Backend(
          contracts: [
            _makeContractJson(
              contractId: 'ctr_custom',
              sourceDeviceId: 'dev_phone',
              targetDeviceId: 'dev_me',
              state: 'proposed',
              label: 'Photos',
            ),
          ],
        );
        final controller = AppController(
          backend: backend,
          platformIo: _Wave2PlatformIo(),
          enablePeriodicRefresh: false,
        );
        await controller.initialize();
        addTearDown(controller.dispose);

        await tester.pumpWidget(
          MaterialApp(
            home: ApproveContractScreen(
              controller: controller,
              contract: controller.contracts.first,
            ),
          ),
        );
        await tester.pumpAndSettle();

        expect(find.byKey(const Key('custom_layout_badge')), findsNothing);

        // Open Customize…
        await tester.tap(find.byKey(const Key('customize_organization_button')));
        await tester.pumpAndSettle();

        // Clear destination and enter a custom template.
        await tester.enterText(find.byKey(const Key('preset_destination_field')), '');
        await tester.enterText(
          find.byKey(const Key('preset_template_field')),
          'Custom/{yyyy}/{filename}',
        );
        await tester.pumpAndSettle();

        // Tap sticky Apply Rules button without scrolling.
        await tester.tap(find.byKey(const Key('save_preset_editor_button')));
        await tester.pumpAndSettle();

        // Custom layout badge and active template preview are visible on ApproveContractScreen.
        expect(find.byKey(const Key('custom_layout_badge')), findsOneWidget);
        expect(find.text('Custom layout'), findsOneWidget);
        expect(find.text('Custom/{yyyy}/{filename}'), findsOneWidget);

        // Approve -> cleared destination sends 'default_archive' and custom template.
        await tester.tap(find.byKey(const Key('approve_contract_button')));
        await tester.pumpAndSettle();

        final approveCmd = backend.sentCommands.firstWhere(
          (c) => c['cmd'] == 'target_approve_contract',
        );
        expect(approveCmd['destination_root'], equals('default_archive'));
        expect(
          (approveCmd['routing_rule'] as Map)['template'],
          equals('Custom/{yyyy}/{filename}'),
        );
      },
    );

    testWidgets(
      'PresetEditorScreen has sticky bottomNavigationBar and PopScope prompts on unsaved edits',
      (tester) async {
        // Use a short viewport where an inline bottom button would be scrolled off-screen.
        tester.view.physicalSize = const Size(800, 420);
        tester.view.devicePixelRatio = 1.0;
        addTearDown(() {
          tester.view.resetPhysicalSize();
          tester.view.resetDevicePixelRatio();
        });

        final backend = _makeWave2Backend();
        final controller = AppController(
          backend: backend,
          platformIo: _Wave2PlatformIo(),
          enablePeriodicRefresh: false,
        );
        await controller.initialize();
        addTearDown(controller.dispose);

        PresetEditorResult? returnedResult;

        await tester.pumpWidget(
          MaterialApp(
            home: Builder(
              builder: (context) => Scaffold(
                body: Center(
                  child: FilledButton(
                    key: const Key('open_editor_btn'),
                    onPressed: () async {
                      returnedResult = await Navigator.of(context).push<PresetEditorResult>(
                        MaterialPageRoute<PresetEditorResult>(
                          builder: (_) => PresetEditorScreen(
                            controller: controller,
                            mode: PresetEditorMode.customizeApproval,
                            initialDestinationRoot: '/home/user/Shared',
                            initialTemplate: '{category}/{yyyy}-{mm}/{filename}',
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

        await tester.tap(find.byKey(const Key('open_editor_btn')));
        await tester.pumpAndSettle();

        // Sticky Apply Rules button is inside bottomNavigationBar and visible without scrolling!
        final scaffold = tester.widget<Scaffold>(find.byType(Scaffold).last);
        expect(scaffold.bottomNavigationBar, isNotNull);
        final saveBtn = find.byKey(const Key('save_preset_editor_button'));
        expect(saveBtn, findsOneWidget);
        expect(tester.getRect(saveBtn).bottom, lessThanOrEqualTo(420));

        // Edit destination & template to mark form dirty.
        await tester.enterText(
          find.byKey(const Key('preset_destination_field')),
          '/home/user/Pictures/MyTrips',
        );
        await tester.scrollUntilVisible(
          find.byKey(const Key('preset_template_field')),
          120,
          scrollable: find.byType(Scrollable).first,
        );
        await tester.enterText(
          find.byKey(const Key('preset_template_field')),
          'Trips/{yyyy}/{filename}',
        );
        await tester.pumpAndSettle();

        // Press Back (via AppBar BackButton) -> triggers PopScope unsaved-changes dialog.
        await tester.tap(find.byType(BackButton));
        await tester.pumpAndSettle();

        expect(find.text('Discard unsaved changes?'), findsOneWidget);
        expect(find.byKey(const Key('unsaved_keep_editing_button')), findsOneWidget);
        expect(find.byKey(const Key('unsaved_discard_button')), findsOneWidget);
        expect(find.byKey(const Key('unsaved_apply_button')), findsOneWidget);

        // 1. Keep Editing stays on editor.
        await tester.tap(find.byKey(const Key('unsaved_keep_editing_button')));
        await tester.pumpAndSettle();
        expect(find.byKey(const Key('preset_template_field')), findsOneWidget);

        // 2. Press Back again and choose Apply & Return -> pops with updated PresetEditorResult!
        await tester.tap(find.byType(BackButton));
        await tester.pumpAndSettle();
        await tester.tap(find.byKey(const Key('unsaved_apply_button')));
        await tester.pumpAndSettle();

        expect(returnedResult, isNotNull);
        expect(returnedResult!.destinationRoot, equals('/home/user/Pictures/MyTrips'));
        expect(returnedResult!.template, equals('Trips/{yyyy}/{filename}'));
        expect(returnedResult!.destinationCleared, isFalse);

        // 3. Re-open, edit, press Cancel -> Discard pops with null!
        returnedResult = null;
        await tester.tap(find.byKey(const Key('open_editor_btn')));
        await tester.pumpAndSettle();
        await tester.enterText(
          find.byKey(const Key('preset_destination_field')),
          '/home/user/WillDiscard',
        );
        await tester.pumpAndSettle();
        await tester.tap(find.byKey(const Key('cancel_preset_editor_button')));
        await tester.pumpAndSettle();
        expect(find.text('Discard unsaved changes?'), findsOneWidget);
        await tester.tap(find.byKey(const Key('unsaved_discard_button')));
        await tester.pumpAndSettle();
        expect(returnedResult, isNull);
        expect(find.byKey(const Key('open_editor_btn')), findsOneWidget);
      },
    );

    testWidgets(
      'ContractDetailScreen Edit Rules sends destination_root: "" when destination is cleared',
      (tester) async {
        final backend = _makeWave2Backend(
          contracts: [
            _makeContractJson(
              contractId: 'ctr_rx',
              sourceDeviceId: 'dev_phone',
              targetDeviceId: 'dev_me',
              state: 'active',
              label: 'Camera',
            ),
          ],
          bindingsByContract: {
            'ctr_rx': {
              'status': 'contract_bindings',
              'source_bindings': <String, dynamic>{},
              'target_endpoints': {'map_1': '/home/user/CustomCam'},
            },
          },
          localPolicyByContract: {
            'ctr_rx': {
              'status': 'contract_local_policy',
              'contract_id': 'ctr_rx',
              'destination_root': '/home/user/CustomCam',
              'policies': [
                {
                  'routing_rule': {
                    'template': '{yyyy}/{filename}',
                    'calendar_timezone': 'UTC',
                    'missing_metadata_policy': {
                      'policy': 'route_to_fallback_dir',
                      'value': 'UNSORTED/{filename}',
                    },
                  },
                },
              ],
            },
          },
        );
        final controller = AppController(
          backend: backend,
          platformIo: _Wave2PlatformIo(),
          enablePeriodicRefresh: false,
        );
        await controller.initialize();
        addTearDown(controller.dispose);

        await tester.pumpWidget(
          MaterialApp(
            home: ContractDetailScreen(
              controller: controller,
              contractKey: 'ctr_rx',
              onOpenLogs: () {},
            ),
          ),
        );
        await tester.pumpAndSettle();

        await tester.tap(find.byKey(const Key('customize_organization_button')));
        await tester.pumpAndSettle();

        // Clear the destination field and tap Apply Rules.
        await tester.enterText(find.byKey(const Key('preset_destination_field')), '');
        await tester.pumpAndSettle();
        await tester.tap(find.byKey(const Key('save_preset_editor_button')));
        await tester.pumpAndSettle();

        // Tap Save Changes in the unified sync settings screen.
        await tester.tap(find.byKey(const Key('save_contract_changes_button')));
        await tester.pumpAndSettle();

        final updateCmd = backend.sentCommands.firstWhere(
          (c) => c['cmd'] == 'update_contract_local_policy',
        );
        expect(updateCmd.containsKey('destination_root'), isTrue);
        expect(updateCmd['destination_root'], equals(''));
      },
    );

    test('PlatformIoService.pickFolder returns null on cancel and throws only on OS picker error',
        () async {
      final cancelIo = PlatformIoService(
        isAndroidOverride: () => false,
        getDirectoryPathOverride: ({confirmButtonText}) async => null,
      );
      expect(await cancelIo.pickFolder(), isNull);

      final throwingIo = PlatformIoService(
        isAndroidOverride: () => false,
        getDirectoryPathOverride: ({confirmButtonText}) async =>
            throw PlatformException(code: 'NO_PORTAL'),
      );
      await expectLater(
        () => throwingIo.pickFolder(),
        throwsA(isA<FolderPickerUnavailableException>()),
      );
    });

    testWidgets(
      'ApproveContractScreen does not open manual dialog on cancel, but does on FolderPickerUnavailableException',
      (tester) async {
        final backend = _makeWave2Backend(
          contracts: [
            _makeContractJson(
              contractId: 'ctr_pick',
              sourceDeviceId: 'dev_phone',
              targetDeviceId: 'dev_me',
              state: 'proposed',
            ),
          ],
        );
        var shouldThrow = false;
        final platformIo = _Wave2PlatformIo(
          onPickFolder: () async {
            if (shouldThrow) {
              throw const FolderPickerUnavailableException('zenity missing');
            }
            return null; // user cancelled
          },
        );
        addTearDown(platformIo.close);

        final controller = AppController(
          backend: backend,
          platformIo: platformIo,
          enablePeriodicRefresh: false,
        );
        await controller.initialize();
        addTearDown(controller.dispose);

        await tester.pumpWidget(
          MaterialApp(
            home: ApproveContractScreen(
              controller: controller,
              contract: controller.contracts.first,
            ),
          ),
        );
        await tester.pumpAndSettle();

        // Cancel -> no manual AlertDialog pops up.
        await tester.tap(find.byKey(const Key('change_destination_button')));
        await tester.pumpAndSettle();
        expect(find.text('Destination Folder Path'), findsNothing);

        // OS picker exception -> manual fallback dialog DOES open.
        shouldThrow = true;
        await tester.tap(find.byKey(const Key('change_destination_button')));
        await tester.pumpAndSettle();
        expect(find.text('Destination Folder Path'), findsOneWidget);
      },
    );

    testWidgets('PresetIconCard renders defaultDestinationRoot label when non-empty',
        (tester) async {
      const withDest = OrganizationPresetRecordDto(
        presetId: 'p1',
        name: 'Shared Flat',
        subtitle: 'Original folders',
        iconKey: 'folder_copy',
        defaultDestinationRoot: '/home/user/Shared',
        sortOrder: 10,
        createdAt: '',
        updatedAt: '',
        routingRule: RoutingRuleDto(
          templateVersion: 2,
          template: '{rel_dir}/{filename}',
          primaryTimestampField: 'exif_datetime_original',
          fallbackTimestampFields: ['media_creation_time', 'filesystem_mtime'],
          naiveTimestampPolicy: NaiveTimestampPolicyAssumeUtcDto(),
          calendarTimezone: 'UTC',
          missingMetadataPolicy: MissingMetadataPolicyRouteToFallbackDirDto(
            value: 'UNSORTED/{rel_dir}/{filename}',
          ),
          categoryOverrides: {},
        ),
      );
      const withoutDest = OrganizationPresetRecordDto(
        presetId: 'p2',
        name: 'By Date',
        subtitle: 'Year / Month',
        iconKey: 'calendar_month',
        sortOrder: 20,
        createdAt: '',
        updatedAt: '',
        routingRule: RoutingRuleDto(
          templateVersion: 2,
          template: '{yyyy}/{yyyy}-{mm}/{filename}',
          primaryTimestampField: 'exif_datetime_original',
          fallbackTimestampFields: ['media_creation_time', 'filesystem_mtime'],
          naiveTimestampPolicy: NaiveTimestampPolicyAssumeUtcDto(),
          calendarTimezone: 'UTC',
          missingMetadataPolicy: MissingMetadataPolicyRouteToFallbackDirDto(
            value: 'UNSORTED/{filename}',
          ),
          categoryOverrides: {},
        ),
      );

      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                PresetIconCard(preset: withDest, selected: false, onTap: () {}),
                const SizedBox(height: 8),
                PresetIconCard(preset: withoutDest, selected: true, onTap: () {}),
              ],
            ),
          ),
        ),
      );

      expect(find.text('Shared Flat'), findsOneWidget);
      expect(find.text('Original folders'), findsOneWidget);
      expect(find.text('{rel_dir}/{filename}'), findsOneWidget);
      expect(find.text('Shared'), findsOneWidget);
      expect(find.byIcon(Icons.folder_outlined), findsOneWidget);
      expect(find.text('By Date'), findsOneWidget);
      expect(find.text('Year / Month'), findsOneWidget);
      expect(find.text('{yyyy}/{yyyy}-{mm}/{filename}'), findsOneWidget);
    });

    testWidgets(
      'IncomingOrganizationSection renders full-width stacked preset list rows with templates',
      (tester) async {
        tester.view.physicalSize = const Size(360, 800);
        tester.view.devicePixelRatio = 1.0;
        addTearDown(tester.view.resetPhysicalSize);

        const longPreset = OrganizationPresetRecordDto(
          presetId: 'preset_long_family',
          name: 'Family Vacation & Holiday Saved Photos',
          subtitle: 'Grouped by sender device and capture month',
          iconKey: 'group',
          defaultDestinationRoot: '/home/user/Pictures/Family',
          sortOrder: 50,
          createdAt: '',
          updatedAt: '',
          routingRule: RoutingRuleDto(
            templateVersion: 2,
            template: '{peer_name}/{yyyy}/{yyyy}-{mm}/{filename}',
            primaryTimestampField: 'exif_datetime_original',
            fallbackTimestampFields: [
              'media_creation_time',
              'filesystem_mtime',
            ],
            naiveTimestampPolicy: NaiveTimestampPolicyAssumeUtcDto(),
            calendarTimezone: 'UTC',
            missingMetadataPolicy: MissingMetadataPolicyRouteToFallbackDirDto(
              value: '{peer_name}/UNSORTED/{filename}',
            ),
            categoryOverrides: {},
          ),
        );
        final presets = [...kFallbackStarterPresets.take(2), longPreset];
        String? selectedId = presets.first.presetId;

        await tester.pumpWidget(
          MaterialApp(
            theme: OrcTheme.dark(),
            home: Scaffold(
              body: StatefulBuilder(
                builder: (context, setState) {
                  return SingleChildScrollView(
                    padding: const EdgeInsets.all(16),
                    child: IncomingOrganizationSection(
                      presets: presets,
                      selectedPresetId: selectedId,
                      template: presets
                          .firstWhere((p) => p.presetId == selectedId)
                          .template,
                      preview: null,
                      previewError: null,
                      onSelectPreset: (p) =>
                          setState(() => selectedId = p.presetId),
                      onOpenCustomize: () {},
                    ),
                  );
                },
              ),
            ),
          ),
        );
        await tester.pumpAndSettle();

        final firstRect = tester.getRect(
          find.byType(PresetIconCard).at(0),
        );
        final secondRect = tester.getRect(
          find.byType(PresetIconCard).at(1),
        );
        final thirdRect = tester.getRect(
          find.byType(PresetIconCard).at(2),
        );

        // Stacked vertically in a full-width list (no cramped 148px wrap tiles).
        expect(firstRect.width, greaterThan(260));
        expect(secondRect.width, closeTo(firstRect.width, 0.5));
        expect(secondRect.top, greaterThan(firstRect.bottom));
        expect(thirdRect.top, greaterThan(secondRect.bottom));

        // Full preset details (name, subtitle, monospace template, default folder) are readable.
        expect(
          find.text('Family Vacation & Holiday Saved Photos'),
          findsOneWidget,
        );
        expect(
          find.text('Grouped by sender device and capture month'),
          findsOneWidget,
        );
        expect(
          find.text('{peer_name}/{yyyy}/{yyyy}-{mm}/{filename}'),
          findsOneWidget,
        );
        expect(find.text('Family'), findsOneWidget);

        // Selecting a row updates the radio indicator state.
        await tester.ensureVisible(
          find.byKey(const Key('preset_card_preset_long_family')),
        );
        await tester.pumpAndSettle();
        await tester.tap(
          find.byKey(const Key('preset_card_preset_long_family')),
        );
        await tester.pumpAndSettle();
        expect(selectedId, equals('preset_long_family'));
      },
    );

    test('AppController coalesces non-silent refreshAll() during an in-flight silent poll (B5)',
        () async {
      final silentPollGate = Completer<void>();
      var listContractsCalls = 0;
      var approved = false;

      final backend = _makeWave2Backend();
      backend.handler = (req) async {
        final cmd = req['cmd']?.toString() ?? '';
        if (cmd == 'list_contracts') {
          listContractsCalls++;
          if (listContractsCalls == 2) {
            // Pause the silent poll mid-flight while still returning 'proposed'.
            await silentPollGate.future;
          }
          return {
            'status': 'contracts',
            'items': [
              _makeContractJson(
                contractId: 'ctr_race',
                sourceDeviceId: 'dev_phone',
                targetDeviceId: 'dev_me',
                state: approved ? 'active' : 'proposed',
                label: 'Screenshots',
              ),
            ],
          };
        }
        if (cmd == 'target_approve_contract') {
          approved = true;
          // Intentionally omit binding endpoint to also verify localPolicy fallback!
          backend.localPolicyByContract['ctr_race'] =
              ContractLocalPolicyResponseDto(
            contractId: 'ctr_race',
            destinationRoot: '/home/user/Pictures/Screenshots',
            policy: ContractLocalRoutingPolicyRecordDto(
              contractId: 'ctr_race',
              routingRule: const RoutingRuleDto(
                templateVersion: 2,
                template: '{yyyy}/{yyyy}-{mm}/{filename}',
                primaryTimestampField: 'exif.capture_time',
                fallbackTimestampFields: ['fs.mtime'],
                naiveTimestampPolicy: NaiveTimestampPolicyAssumeUtcDto(),
                calendarTimezone: 'UTC',
                missingMetadataPolicy:
                    MissingMetadataPolicyRouteToFallbackDirDto(
                  value: 'UNSORTED/{filename}',
                ),
                categoryOverrides: {},
              ),
              shareLayoutPreviewWithSender: false,
              updatedAt: '2026-11-29T12:00:00Z',
            ),
          ).toJson();
          return backend.defaultHandle(req);
        }
        return backend.defaultHandle(req);
      };

      final controller = AppController(
        backend: backend,
        platformIo: _Wave2PlatformIo(),
        enablePeriodicRefresh: false,
      );
      await controller.initialize();
      addTearDown(controller.dispose);
      expect(controller.contracts.first.state, equals('proposed'));

      // Start a silent refresh that blocks inside list_contracts (seeing pre-approval state).
      final silentFuture = controller.refreshLocalState(silent: true);
      await Future<void>.delayed(const Duration(milliseconds: 20));
      expect(controller.isRefreshing, isTrue);

      // While silent poll is in flight, approveIncomingSync commits and awaits refreshAll().
      final approveFuture = controller.approveIncomingSync(
        contract: controller.contracts.first,
        archiveRoot: '/home/user/Pictures/Screenshots',
        routingTemplate: '{yyyy}/{yyyy}-{mm}/{filename}',
        calendarTimezone: 'UTC',
        fallbackTemplate: 'UNSORTED/{filename}',
      );

      // Release the blocked silent poll.
      await Future<void>.delayed(const Duration(milliseconds: 20));
      silentPollGate.complete();

      await Future.wait([silentFuture, approveFuture]);

      // Post-approval state MUST be loaded (not stale 'proposed'!).
      expect(controller.contracts.first.state, equals('active'));
      expect(
        controller.contracts.first.localTargetArchiveRoot,
        equals('/home/user/Pictures/Screenshots'),
      );
      expect(
        controller.contracts.first.routingTemplate,
        equals('{yyyy}/{yyyy}-{mm}/{filename}'),
      );
      // Suggestion cache also recorded the approval destination.
      expect(
        controller.suggestionCache.archiveRootSuggestions().map((e) => e.value),
        contains('/home/user/Pictures/Screenshots'),
      );
    });
  });

  group('Android Wi-Fi AP switch hang & battery fixes', () {
    test('Local-first initialize() completes immediately without blocking on unreachable peers',
        () async {
      final stuckPeerProbe = Completer<Map<String, dynamic>>();
      final backend = _makeWave2Backend(
        peers: [
          {
            'device_id': 'dev_laptop',
            'display_name': 'Linux Laptop',
            'cert_fingerprint_blake3': 'd' * 64,
            'endpoint_addr': '192.168.1.99:49210',
            'paired_at': '2026-11-29T10:00:00Z',
            'revoked': false,
            'capabilities_generation': 1,
          },
        ],
        contracts: [
          _makeContractJson(
            contractId: 'ctr_out',
            sourceDeviceId: 'dev_me',
            targetDeviceId: 'dev_laptop',
            state: 'active',
            label: 'Screenshots',
          ),
        ],
      );
      backend.handler = (req) async {
        final cmd = req['cmd']?.toString() ?? '';
        if (cmd == 'reconcile_peer_contracts') {
          return stuckPeerProbe.future;
        }
        return backend.defaultHandle(req);
      };

      final controller = AppController(
        backend: backend,
        platformIo: _Wave2PlatformIo(),
        enablePeriodicRefresh: false,
      );
      addTearDown(controller.dispose);

      final sw = Stopwatch()..start();
      await controller.initialize();
      sw.stop();

      expect(controller.isInitializing, isFalse);
      expect(sw.elapsedMilliseconds, lessThan(500));
      expect(controller.contracts.length, equals(1));
      expect(controller.peers.length, equals(1));

      // Unblock background future cleanly before teardown.
      stuckPeerProbe.complete({'status': 'contracts_reconciled', 'peers_contacted': 0});
    });

    test(
      'syncPeerControlPlane reconciles all reachable peers concurrently and updates reachability',
      () async {
        final deadPeerStarted = Completer<void>();
        final livePeerStarted = Completer<void>();
        final releaseReconcile = Completer<void>();

        final backend = _makeWave2Backend(
          peers: [
            {
              'device_id': 'dev_dead',
              'display_name': 'Offline PC',
              'cert_fingerprint_blake3': 'e' * 64,
              'endpoint_addr': '192.168.1.50:49210',
              'paired_at': '2026-11-29T10:00:00Z',
              'revoked': false,
              'capabilities_generation': 1,
            },
            {
              'device_id': 'dev_live',
              'display_name': 'Online PC',
              'cert_fingerprint_blake3': 'f' * 64,
              'endpoint_addr': '192.168.1.60:49210',
              'paired_at': '2026-11-29T10:00:00Z',
              'revoked': false,
              'capabilities_generation': 1,
            },
          ],
          contracts: [
            _makeContractJson(
              contractId: 'ctr_dead_proposed',
              sourceDeviceId: 'dev_me',
              targetDeviceId: 'dev_dead',
              state: 'proposed',
            ),
            _makeContractJson(
              contractId: 'ctr_live_proposed',
              sourceDeviceId: 'dev_me',
              targetDeviceId: 'dev_live',
              state: 'proposed',
            ),
            _makeContractJson(
              contractId: 'ctr_live_active',
              sourceDeviceId: 'dev_me',
              targetDeviceId: 'dev_live',
              state: 'active',
            ),
          ],
        );

        backend.handler = (req) async {
          final cmd = req['cmd']?.toString() ?? '';
          if (cmd == 'reconcile_peer_contracts') {
            final pid = req['peer_device_id']?.toString() ?? '';
            if (pid == 'dev_dead') {
              if (!deadPeerStarted.isCompleted) deadPeerStarted.complete();
              await releaseReconcile.future;
              return {
                'status': 'contracts_reconciled',
                'peers_contacted': 0,
                'contracts_updated': 0,
              };
            }
            if (pid == 'dev_live') {
              if (!livePeerStarted.isCompleted) livePeerStarted.complete();
              await releaseReconcile.future;
              backend.contracts[1]['state'] = 'active';
              backend.contracts[1]['shared_layout_preview'] =
                  'Photos/{yyyy}/{filename}';
              return {
                'status': 'contracts_reconciled',
                'peers_contacted': 1,
                'contracts_updated': 1,
              };
            }
          }
          return backend.defaultHandle(req);
        };

        final controller = AppController(
          backend: backend,
          platformIo: _Wave2PlatformIo(),
          enablePeriodicRefresh: false,
        );
        addTearDown(controller.dispose);
        await controller.refreshLocalState();

        final syncFuture = controller.syncPeerControlPlane();

        // Both peer reconciliations start concurrently via Future.wait!
        await Future.wait([deadPeerStarted.future, livePeerStarted.future])
            .timeout(const Duration(seconds: 2));
        releaseReconcile.complete();
        await syncFuture;

        // Reconcile activates live peer's proposed contract and surfaces shared layout preview in 1-RT.
        final liveContract = controller.contracts.firstWhere(
          (c) => c.contractId == 'ctr_live_proposed',
        );
        expect(liveContract.state, equals('active'));
        expect(
          liveContract.sharedLayoutPreview,
          equals('Photos/{yyyy}/{filename}'),
        );
        expect(
          controller.peerReachabilityByDeviceId('dev_dead')?.state,
          equals(PeerReachabilityState.offline),
        );
        expect(
          controller.peerReachabilityByDeviceId('dev_live')?.state,
          equals(PeerReachabilityState.onlineWifi),
        );
      },
    );

    testWidgets('Background lifecycle forwards setAppForeground to core without polling timers',
        (tester) async {
      final backend = _makeWave2Backend();
      final platformIo = _Wave2PlatformIo();
      addTearDown(platformIo.close);

      final controller = AppController(
        backend: backend,
        platformIo: platformIo,
        enablePeriodicRefresh: true,
        wifiSettleDelay: Duration.zero,
      );
      await controller.initialize();
      addTearDown(controller.dispose);

      await tester.pumpWidget(MaterialApp(home: HomeShell(controller: controller)));
      await tester.pump();

      expect(controller.isAppForeground, isTrue);

      backend.sentCommands.clear();
      // App moves to background -> notifies core via set_app_foreground(false).
      tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.paused);
      await tester.pump();

      expect(controller.isAppForeground, isFalse);
      expect(
        backend.sentCommands.any(
          (c) => c['cmd'] == 'set_app_foreground' && c['foreground'] == false,
        ),
        isTrue,
      );

      // App returns to foreground -> notifies core via set_app_foreground(true).
      tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
      await tester.pump();

      expect(controller.isAppForeground, isTrue);
      expect(
        backend.sentCommands.any(
          (c) => c['cmd'] == 'set_app_foreground' && c['foreground'] == true,
        ),
        isTrue,
      );
    });

    test('wifi_lost immediately invokes cancelActiveTransfers, notify_network_state(false), and releases highPower lock',
        () async {
      final backend = _makeWave2Backend();
      final platformIo = _Wave2PlatformIo();
      addTearDown(platformIo.close);

      final controller = AppController(
        backend: backend,
        platformIo: platformIo,
        enablePeriodicRefresh: true,
        wifiSettleDelay: Duration.zero,
      );
      await controller.initialize();
      addTearDown(controller.dispose);

      controller.syncingContractKeys.add('ctr_1');
      controller.activeTransfersByContractKey['ctr_1'] = const ActiveTransferSnapshotDto(
        contractId: 'ctr_1',
        peerDeviceId: 'dev_laptop',
        direction: 'uploading',
        phase: 'transferring',
        batchFilesTotal: 10,
        batchFilesDone: 2,
        batchBytesTotal: 1000,
        batchBytesTransferred: 200,
        currentFileName: 'IMG_1.jpg',
        currentFileBytesTransferred: 100,
        currentFileByteLen: 500,
        bytesPerSec: 100,
        startedAt: '2026-11-28T09:00:00Z',
        updatedAt: '2026-11-28T09:00:05Z',
      );

      platformIo.bgServiceCalls.clear();
      backend.sentCommands.clear();
      platformIo.wifiEventsController.add('wifi_lost');
      await Future<void>.delayed(const Duration(milliseconds: 30));

      expect(backend.cancelActiveTransfersCalls, greaterThanOrEqualTo(1));
      expect(
        backend.sentCommands.any(
          (c) => c['cmd'] == 'notify_network_state' && c['online'] == false,
        ),
        isTrue,
      );
      expect(controller.activeTransfersByContractKey, isEmpty);
      expect(controller.syncStatusByContractKey['ctr_1'], equals('Waiting for Wi-Fi…'));
      expect(controller.isHighPowerUploadActive, isFalse);
      expect(platformIo.bgServiceCalls.any((c) => !c.highPower), isTrue);
    });

    test(
      'PowerRequirementChanged mirrors highPower lock and syncNow delegates to trigger_sync_now',
      () async {
        final backend = _makeWave2Backend(
          peers: [
            {
              'device_id': 'dev_laptop',
              'display_name': 'Laptop',
              'cert_fingerprint_blake3': 'd' * 64,
              'endpoint_addr': '192.168.1.99:49210',
              'paired_at': '2026-11-29T10:00:00Z',
              'revoked': false,
              'capabilities_generation': 1,
            },
          ],
          collections: [
            {
              'collection_id': 'col_1',
              'label': 'Screenshots',
              'adapter_kind': 'local_filesystem',
              'local_path': 'content://com.android.externalstorage.documents/tree/primary%3AScreenshots',
              'latest_generation': 1,
              'indexed_files_count': 5,
              'captured_versions_count': 5,
            },
          ],
          contracts: [
            _makeContractJson(
              contractId: 'ctr_bg',
              sourceDeviceId: 'dev_me',
              targetDeviceId: 'dev_laptop',
              state: 'active',
              label: 'Screenshots',
            ),
          ],
          bindingsByContract: {
            'ctr_bg': {
              'status': 'contract_bindings',
              'source_bindings': {'map_1': 'col_1'},
              'target_endpoints': <String, dynamic>{},
            },
          },
          progressByContract: {
            'ctr_bg': {
              'status': 'contract_progress',
              'committed_count': 5,
              'pending_count': 0,
              'in_flight_count': 0,
              'failed_count': 0,
            },
          },
        );

        final platformIo = _Wave2PlatformIo();
        addTearDown(platformIo.close);

        final controller = AppController(
          backend: backend,
          platformIo: platformIo,
          enablePeriodicRefresh: true,
          wifiSettleDelay: Duration.zero,
        );
        await controller.initialize();
        addTearDown(controller.dispose);
        await Future<void>.delayed(const Duration(milliseconds: 30));

        // Core PowerRequirementChanged controls Android highPower WakeLock/WifiLock.
        platformIo.bgServiceCalls.clear();
        backend.emitEvent(
          const CoreEventPayloadPowerRequirementChangedDto(
            keepAlive: true,
            highPower: true,
            statusText: 'Syncing files over Wi-Fi…',
          ),
        );
        await Future<void>.delayed(const Duration(milliseconds: 20));
        expect(controller.isHighPowerUploadActive, isTrue);
        expect(platformIo.bgServiceCalls.last.active, isTrue);
        expect(platformIo.bgServiceCalls.last.highPower, isTrue);

        backend.emitEvent(
          const CoreEventPayloadPowerRequirementChangedDto(
            keepAlive: true,
            highPower: false,
            statusText: 'Waiting for Wi-Fi (low power)',
          ),
        );
        await Future<void>.delayed(const Duration(milliseconds: 20));
        expect(controller.isHighPowerUploadActive, isFalse);
        expect(platformIo.bgServiceCalls.last.highPower, isFalse);

        // Manual syncNow delegates to core trigger_sync_now(await_completion: true).
        backend.sentCommands.clear();
        final res = await controller.syncNow(controller.contracts.first);
        expect(res.deliveriesCommitted, equals(5));
        expect(
          backend.sentCommands.any(
            (c) =>
                c['cmd'] == 'trigger_sync_now' &&
                c['contract_id'] == 'ctr_bg' &&
                c['await_completion'] == true,
          ),
          isTrue,
        );

        // Emitting 'wifi_available' forwards notify_network_state(online: true, wifi) to core.
        backend.sentCommands.clear();
        platformIo.wifiEventsController.add('wifi_available');
        await Future<void>.delayed(const Duration(milliseconds: 40));
        expect(
          backend.sentCommands.any(
            (c) =>
                c['cmd'] == 'notify_network_state' &&
                c['online'] == true &&
                c['transport'] == 'wifi',
          ),
          isTrue,
        );
      },
    );

    test('PersistentFfiWorkerPool reuses single isolate for sequential calls and runs concurrent calls without blocking',
        () async {
      final pool = PersistentFfiWorkerPool(
        maxWorkers: 3,
        workerEntryPoint: _mockFfiWorkerEntry,
      );

      // 10 sequential calls should reuse the exact same single worker isolate!
      for (var i = 0; i < 10; i++) {
        final res = await pool.execute('exec', 'msg_$i');
        expect(res, equals('echo:msg_$i'));
      }
      expect(pool.totalSpawnedWorkers, equals(1));
      expect(pool.activeWorkerCount, equals(1));

      // Concurrent slow call + fast priority call must NOT block the fast call behind the slow one!
      final order = <String>[];
      final slowFuture = pool.execute('exec', 'slow').then((v) {
        order.add(v);
        return v;
      });
      // Give slowFuture a microtask to occupy worker #1.
      await Future<void>.delayed(const Duration(milliseconds: 10));
      final fastFuture = pool.execute('exec', 'cancel', highPriority: true).then((v) {
        order.add(v);
        return v;
      });

      await Future.wait([slowFuture, fastFuture]);
      expect(order.first, equals('echo:cancel'));
      expect(order.last, equals('slow_done'));
      expect(pool.totalSpawnedWorkers, equals(2));

      // Graceful shutdown runs off the main isolate and cleans up all workers.
      await pool.shutdownAndClose(invokeCoreShutdown: true);
      expect(pool.activeWorkerCount, equals(0));
    });
  });
}
