import 'dart:async';
import 'dart:convert';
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
  final List<({bool active, bool highPower, String statusText})> bgServiceCalls = [];
  final List<bool> multicastLockCalls = [];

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
  }
}

Map<String, dynamic> _makeContractJson({
  required String contractId,
  int revision = 1,
  required String sourceDeviceId,
  required String targetDeviceId,
  required String state,
  String label = 'Screenshots',
  String mappingId = 'map_1',
}) {
  return {
    'contract_id': contractId,
    'revision': revision,
    'source_device_id': sourceDeviceId,
    'target_device_id': targetDeviceId,
    'state': state,
    'document_json': jsonEncode({
      'schema_version': 2,
      'protocol_version': 1,
      'contract_id': contractId,
      'revision': revision,
      'source_device_id': sourceDeviceId,
      'target_device_id': targetDeviceId,
      'source_mappings': [
        {
          'mapping_id': mappingId,
          'label': label,
          'include_extensions': <String>[],
          'selection_start_mode': 'include_existing',
          'rename_policy': 'create_new_entry',
          'offered_metadata_fields': <String>[],
        },
      ],
      'target_terms': <String, dynamic>{},
    }),
    'document_digest': {'algorithm': 'blake3', 'value': 'b' * 64},
    'activated_at_seq_no': 0,
    'updated_at': '2026-11-29T12:00:00Z',
  };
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
        await tester.tap(find.byKey(const Key('preset_card_preset_shared_flat')));
        await tester.pumpAndSettle();

        // User-picked destination MUST remain preserved!
        expect(find.text('/home/user/Pictures/Screenshots'), findsOneWidget);

        // 3. Tap Accept & Start and verify target_approve_contract payload.
        await tester.tap(find.byKey(const Key('approve_contract_button')));
        await tester.pumpAndSettle();

        final approveCmd = backend.sentCommands.firstWhere(
          (c) => c['cmd'] == 'target_approve_contract',
        );
        final endpoints = approveCmd['local_target_endpoints'] as Map<String, dynamic>;
        final rules = approveCmd['local_routing_rules'] as Map<String, dynamic>;
        expect(endpoints['map_1'], equals('/home/user/Pictures/Screenshots'));
        expect((rules['map_1'] as Map)['template'], equals('{rel_dir}/{filename}'));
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
        expect((approveCmd['local_target_endpoints'] as Map)['map_1'], equals('default_archive'));
        expect(
          ((approveCmd['local_routing_rules'] as Map)['map_1'] as Map)['template'],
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
              contractKey: 'ctr_rx:1',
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
      const withDest = OrganizationPresetModel(
        presetId: 'p1',
        name: 'Shared Flat',
        subtitle: 'Original folders',
        iconKey: 'folder_copy',
        defaultDestinationRoot: '/home/user/Shared',
        template: '{rel_dir}/{filename}',
      );
      const withoutDest = OrganizationPresetModel(
        presetId: 'p2',
        name: 'By Date',
        subtitle: 'Year / Month',
        iconKey: 'calendar_month',
        template: '{yyyy}/{yyyy}-{mm}/{filename}',
      );

      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: Row(
              children: [
                PresetIconCard(preset: withDest, selected: false, onTap: () {}),
                PresetIconCard(preset: withoutDest, selected: true, onTap: () {}),
              ],
            ),
          ),
        ),
      );

      expect(find.text('Shared'), findsOneWidget);
      expect(find.byIcon(Icons.folder_outlined), findsOneWidget);
    });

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
                state: approved ? 'target_approved' : 'proposed',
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
            policies: [
              ContractLocalRoutingPolicyRecordDto(
                contractId: 'ctr_race',
                mappingId: 'map_1',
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
            ],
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
      expect(controller.contracts.first.state, equals('target_approved'));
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
        if (cmd == 'reconcile_peer_contracts' || cmd == 'fetch_peer_contract_revision') {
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
      'syncPeerControlPlane skips active contracts, short-circuits failed peers, and probes concurrently',
      () async {
        final deadPeerStarted = Completer<void>();
        final livePeerStarted = Completer<void>();
        final releaseReconcile = Completer<void>();
        final fetchRevisionContracts = <String>[];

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
              return {
                'status': 'contracts_reconciled',
                'peers_contacted': 1,
                'contracts_updated': 0,
              };
            }
          }
          if (cmd == 'fetch_peer_contract_revision') {
            final cid = req['contract_id']?.toString() ?? '';
            fetchRevisionContracts.add(cid);
            return PeerContractRevisionResponseDto(
              contractId: cid,
              revision: (req['revision'] as num?)?.toInt() ?? 1,
              state: ContractStateDto.targetApproved,
              document: ContractDocumentDto(
                schemaVersion: 2,
                protocolVersion: 1,
                contractId: cid,
                revision: 1,
                sourceDeviceId: 'dev_me',
                targetDeviceId: 'dev_live',
                sourceMappings: const [],
                targetTerms: const {},
              ),
              digest: ContentDigestDto(
                algorithm: DigestAlgorithmDto.blake3,
                value: 'b' * 64,
              ),
              sharedLayoutPreview: 'Photos/{yyyy}/{filename}',
            ).toJson();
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

        // Only the live peer's PROPOSED contract is fetched; dead peer is short-circuited
        // and ACTIVE contracts are never polled during routine control-plane passes.
        expect(fetchRevisionContracts, equals(['ctr_live_proposed']));
        final liveProposed = controller.contracts.firstWhere(
          (c) => c.contractId == 'ctr_live_proposed',
        );
        expect(liveProposed.targetApprovedReadyToConfirm, isTrue);
      },
    );

    testWidgets('Background lifecycle pauses _pollTimer & _liveTransferTimer and resume restarts them',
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
      expect(controller.hasActivePollTimer, isTrue);
      expect(controller.hasActiveLiveTransferTimer, isTrue);

      // App moves to background -> both UI polling timers stop immediately.
      tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.paused);
      await tester.pump();

      expect(controller.isAppForeground, isFalse);
      expect(controller.hasActivePollTimer, isFalse);
      expect(controller.hasActiveLiveTransferTimer, isFalse);

      // App returns to foreground -> both UI polling timers restart cleanly.
      tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
      await tester.pump();

      expect(controller.isAppForeground, isTrue);
      expect(controller.hasActivePollTimer, isTrue);
      expect(controller.hasActiveLiveTransferTimer, isTrue);
    });

    test('wifi_lost immediately invokes cancelActiveTransfers and releases highPower lock',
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

      controller.syncingContractKeys.add('ctr_1:1');
      controller.activeTransfersByContractKey['ctr_1:1'] = const ActiveTransferModel(
        contractId: 'ctr_1',
        contractRevision: 1,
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
      );

      platformIo.bgServiceCalls.clear();
      platformIo.wifiEventsController.add('wifi_lost');
      await Future<void>.delayed(const Duration(milliseconds: 30));

      expect(backend.cancelActiveTransfersCalls, greaterThanOrEqualTo(1));
      expect(controller.activeTransfersByContractKey, isEmpty);
      expect(controller.syncStatusByContractKey['ctr_1:1'], equals('Waiting for Wi-Fi…'));
      expect(controller.isHighPowerUploadActive, isFalse);
      expect(platformIo.bgServiceCalls.any((c) => !c.highPower), isTrue);
    });

    test(
      'syncNow defers highPower lock when idle, acquires only before upload, and background backoff escalates & resets',
      () async {
        var versionsCaptured = 0;
        var uploadShouldFail = false;
        String failureCode = 'peer_unavailable';
        String failureDisposition = 'retryable';
        String failureMessage = 'Peer timed out';
        final commandTimeline = <String>[];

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
              'local_path': '/storage/Screenshots',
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

        backend.handler = (req) async {
          final cmd = req['cmd']?.toString() ?? '';
          if (cmd == 'run_scan_and_capture') {
            commandTimeline.add('scan:highPower=${platformIo.bgServiceCalls.any((c) => c.highPower)}');
            return ScanCompletedResponseDto(
              ScanSummaryDto(
                scanRunId: 'scn_1',
                collectionId: req['collection_id']?.toString() ?? 'col_1',
                generation: 1,
                outcome: ScanOutcomeDto.complete,
                entriesEnumerated: 5,
                newlyDiscovered: versionsCaptured,
                modifiedDetected: 0,
                renamedDetected: 0,
                disappearedDetected: 0,
                versionsCaptured: versionsCaptured,
                capturesMissed: 0,
                skippedSymlinks: 0,
                skippedSpecialFiles: 0,
              ),
            ).toJson();
          }
          if (cmd == 'run_remote_ingestion') {
            commandTimeline.add('upload:highPower=${platformIo.bgServiceCalls.last.highPower}');
            if (uploadShouldFail) {
              throw OrcsyncBackendException(
                code: failureCode,
                disposition: failureDisposition,
                message: failureMessage,
              );
            }
            return TransferCompletedResponseDto(
              TransferRunSummaryDto(
                contractId: req['contract_id']?.toString() ?? 'ctr_1',
                contractRevision: (req['revision'] as num?)?.toInt() ?? 1,
                deliveriesPlanned: 1,
                deliveriesCommitted: 1,
                deliveriesDeferred: 0,
                deliveriesRejected: 0,
                bytesSentInSession: 2048,
              ),
            ).toJson();
          }
          return backend.defaultHandle(req);
        };

        final controller = AppController(
          backend: backend,
          platformIo: platformIo,
          enablePeriodicRefresh: true,
          wifiSettleDelay: Duration.zero,
        );
        await controller.initialize();
        addTearDown(controller.dispose);
        // Wait for startup discovery microtask to finish before checking lock calls.
        await Future<void>.delayed(const Duration(milliseconds: 30));

        // 1. Idle scan (0 captured, 0 pending) -> NEVER acquires highPower: true and skips mTLS upload!
        platformIo.bgServiceCalls.clear();
        commandTimeline.clear();
        await controller.runBackgroundAutoSyncTickForTest();
        expect(platformIo.bgServiceCalls.any((c) => c.highPower), isFalse);
        expect(commandTimeline, equals(['scan:highPower=false']));

        // 2. New file captured + unreachable peer in background:
        //    - highPower is FALSE during scan, TRUE right before upload, FALSE in finally
        //    - NO MulticastLock / discover_lan_peers retry storm in background
        //    - Exponential backoff escalates: 45s -> 90s -> 180s -> 300s -> 600s (capped)
        controller.setAppForeground(false);
        versionsCaptured = 1;
        uploadShouldFail = true;
        platformIo.bgServiceCalls.clear();
        platformIo.multicastLockCalls.clear();
        backend.sentCommands.clear();
        commandTimeline.clear();

        expect(controller.currentAutoSyncBackoff, equals(const Duration(seconds: 45)));

        await controller.runBackgroundAutoSyncTickForTest();
        expect(commandTimeline, equals(['scan:highPower=false', 'upload:highPower=true']));
        expect(platformIo.bgServiceCalls.last.highPower, isFalse);
        expect(controller.isHighPowerUploadActive, isFalse);
        expect(platformIo.multicastLockCalls.any((v) => v), isFalse);
        expect(
          backend.sentCommands.where((c) => c['cmd'] == 'discover_lan_peers'),
          isEmpty,
        );
        expect(controller.currentAutoSyncBackoff, equals(const Duration(seconds: 90)));

        // Once peer_unavailable marks dev_laptop offline, subsequent ticks skip it cleanly!
        commandTimeline.clear();
        await controller.runBackgroundAutoSyncTickForTest();
        expect(commandTimeline, isEmpty);

        // When peer comes back online and hits a non-network transient error, backoff escalates
        await controller.syncPeerControlPlane(force: true);
        failureCode = 'internal_failure';
        failureDisposition = 'permanent';
        failureMessage = 'Target storage busy';

        await controller.runBackgroundAutoSyncTickForTest();
        expect(controller.currentAutoSyncBackoff, equals(const Duration(seconds: 180)));

        await controller.runBackgroundAutoSyncTickForTest();
        expect(controller.currentAutoSyncBackoff, equals(const Duration(seconds: 300)));

        await controller.runBackgroundAutoSyncTickForTest();
        expect(controller.currentAutoSyncBackoff, equals(const Duration(seconds: 600)));

        await controller.runBackgroundAutoSyncTickForTest();
        expect(controller.currentAutoSyncBackoff, equals(const Duration(seconds: 600)));

        // 3. Emitting 'wifi_available' resets backoff immediately!
        uploadShouldFail = false;
        versionsCaptured = 0;
        platformIo.wifiEventsController.add('wifi_available');
        await Future<void>.delayed(const Duration(milliseconds: 40));
        expect(controller.currentAutoSyncBackoff, equals(const Duration(seconds: 45)));
        expect(controller.consecutiveBackgroundSyncFailures, equals(0));

        // 4. Escalate once again and verify manual syncNow resets backoff immediately.
        versionsCaptured = 1;
        uploadShouldFail = true;
        await controller.runBackgroundAutoSyncTickForTest();
        expect(controller.currentAutoSyncBackoff, equals(const Duration(seconds: 90)));

        uploadShouldFail = false;
        await controller.syncNow(controller.contracts.first);
        expect(controller.currentAutoSyncBackoff, equals(const Duration(seconds: 45)));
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
