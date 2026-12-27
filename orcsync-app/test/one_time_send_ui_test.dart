import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:orcsync_app/models/orcsync_models.dart';
import 'package:orcsync_app/screens/approve_contract_screen.dart';
import 'package:orcsync_app/screens/contract_detail_screen.dart';
import 'package:orcsync_app/screens/devices_screen.dart';
import 'package:orcsync_app/screens/folders_screen.dart';
import 'package:orcsync_app/screens/home_shell.dart';
import 'package:orcsync_app/screens/new_sync_wizard.dart';
import 'package:orcsync_app/services/platform_io_service.dart';
import 'package:orcsync_app/state/app_controller.dart';
import 'package:orcsync_app/theme/orcsync_theme.dart';
import 'package:orcsync_app/widgets/sync_feed_cards.dart';

import 'helpers/fake_orcsync_backend.dart';

Widget _wrap(Widget child) {
  return MaterialApp(
    theme: OrcTheme.dark(),
    home: child,
  );
}

void main() {
  testWidgets(
    'NewSyncWizardScreen Send Once mode picks files, hides continuous sections, and submits propose_one_time_send',
    (tester) async {
      final backend = FakeOrcsyncBackend();
      backend.peers = [
        TrustedPeerRecordDto(
          deviceId: 'dev_peer_1',
          displayName: 'Pixel Phone',
          certPem: 'CERT',
          certFingerprintBlake3: 'a' * 64,
          endpointAddr: '192.168.1.25:49210',
          pairedAt: '2026-12-01T00:00:00Z',
          revoked: false,
          capabilitiesGeneration: 1,
        ).toJson(),
      ];
      final io = PlatformIoService(
        isAndroidOverride: () => false,
        pickFilesOverride: () async => const [
          PickedFileResult(
            pathOrUri: '/home/user/slides.pdf',
            displayName: 'slides.pdf',
            sizeBytes: 2048,
          ),
          PickedFileResult(
            pathOrUri: '/home/user/demo.mp4',
            displayName: 'demo.mp4',
            sizeBytes: 4096,
          ),
        ],
      );
      final controller = AppController(
        backend: backend,
        platformIo: io,
        enablePeriodicRefresh: false,
        enableStartupFolderPrompt: false,
      );
      await controller.initialize();
      addTearDown(controller.dispose);

      await tester.pumpWidget(
        _wrap(
          NewSyncWizardScreen(
            controller: controller,
            initialOneTime: true,
          ),
        ),
      );
      await tester.pumpAndSettle();

      // Mode switch uses "Send From | Send Once" labels and hides continuous-only sections.
      expect(find.text('Send From'), findsOneWidget);
      expect(find.text('Send Once'), findsOneWidget);
      expect(find.text('Send Files Once'), findsWidgets);
      expect(find.byKey(const Key('new_sync_pinned_files_section')), findsOneWidget);
      expect(find.byKey(const Key('new_sync_folder_section')), findsNothing);
      expect(find.byKey(const Key('new_sync_files_section')), findsNothing);
      expect(find.byKey(const Key('new_sync_start_mode_section')), findsNothing);

      // Pick files via override.
      await tester.tap(find.byKey(const Key('pick_one_time_files_button')));
      await tester.pumpAndSettle();

      expect(find.text('slides.pdf'), findsOneWidget);
      expect(find.text('demo.mp4'), findsOneWidget);
      expect(find.textContaining('2 files'), findsWidgets);

      // Remove second file and verify remaining count.
      await tester.tap(find.byKey(const Key('remove_one_time_file_1')));
      await tester.pumpAndSettle();
      expect(find.text('demo.mp4'), findsNothing);
      expect(find.text('slides.pdf'), findsWidgets);

      // Submit one-time transfer.
      final sendBtn = find.byKey(const Key('send_sync_request_button'));
      await tester.scrollUntilVisible(
        sendBtn,
        200,
        scrollable: find.byType(Scrollable).first,
      );
      await tester.tap(sendBtn);
      await tester.pumpAndSettle();

      final oneTimeCmd = backend.sentCommands.firstWhere(
        (c) => c['cmd'] == 'propose_one_time_send',
      );
      expect(oneTimeCmd['target_device_id'], 'dev_peer_1');
      expect(oneTimeCmd['label'], 'slides.pdf');
      final files = oneTimeCmd['files'] as List<dynamic>;
      expect(files.length, 1);
      expect(files.first['source_uri_or_path'], '/home/user/slides.pdf');
      expect(
        backend.sentCommands.any((c) => c['cmd'] == 'submit_proposal_to_peer'),
        isTrue,
      );
    },
  );

  testWidgets(
    'DevicesScreen offers quick Send Files button opening NewSyncWizardScreen in Send Once mode',
    (tester) async {
      final backend = FakeOrcsyncBackend();
      backend.peers = [
        TrustedPeerRecordDto(
          deviceId: 'dev_peer_1',
          displayName: 'Pixel Phone',
          certPem: 'CERT',
          certFingerprintBlake3: 'a' * 64,
          endpointAddr: '192.168.1.25:49210',
          pairedAt: '2026-12-01T00:00:00Z',
          revoked: false,
          capabilitiesGeneration: 1,
        ).toJson(),
      ];
      final controller = AppController(
        backend: backend,
        enablePeriodicRefresh: false,
        enableStartupFolderPrompt: false,
      );
      await controller.initialize();
      addTearDown(controller.dispose);

      await tester.pumpWidget(
        _wrap(Scaffold(body: DevicesScreen(controller: controller))),
      );
      await tester.pumpAndSettle();

      // Expand the peer card if collapsed so action buttons are visible.
      if (find.byKey(const Key('peer_send_files_btn_dev_peer_1')).evaluate().isEmpty) {
        await tester.tap(find.byKey(const Key('peer_accordion_header_dev_peer_1')));
        await tester.pumpAndSettle();
      }

      final quickSendBtn = find.byKey(const Key('peer_send_files_btn_dev_peer_1'));
      expect(quickSendBtn, findsOneWidget);
      await tester.ensureVisible(quickSendBtn);
      await tester.tap(quickSendBtn);
      await tester.pumpAndSettle();

      expect(find.byKey(const Key('new_sync_pinned_files_section')), findsOneWidget);
    },
  );

  testWidgets(
    'ApproveContractScreen displays One-Time pill, file summary, and Accept & Receive CTA',
    (tester) async {
      final backend = FakeOrcsyncBackend();
      backend.peers = [
        TrustedPeerRecordDto(
          deviceId: 'dev_sender',
          displayName: 'Ubuntu Laptop',
          certPem: 'CERT',
          certFingerprintBlake3: 'b' * 64,
          endpointAddr: '192.168.1.10:49210',
          pairedAt: '2026-12-01T00:00:00Z',
          revoked: false,
          capabilitiesGeneration: 1,
        ).toJson(),
      ];
      final controller = AppController(
        backend: backend,
        platformIo: PlatformIoService(isAndroidOverride: () => false),
        enablePeriodicRefresh: false,
        enableStartupFolderPrompt: false,
      );
      await controller.initialize();
      addTearDown(controller.dispose);

      final contract = ContractModel(
        contractId: 'ctr_ot_recv',
        sourceDeviceId: 'dev_sender',
        targetDeviceId: backend.deviceId,
        label: 'Demo Packet',
        state: 'proposed',
        localSourceCollectionId: null,
        updatedAt: '2026-12-25T12:00:00Z',
        oneTime: true,
        oneTimeFileCount: 3,
        oneTimeTotalBytes: 1536 * 1024,
      );

      await tester.pumpWidget(
        _wrap(ApproveContractScreen(controller: controller, contract: contract)),
      );
      await tester.pumpAndSettle();

      expect(find.text('Incoming One-Time Transfer'), findsOneWidget);
      expect(find.byKey(const Key('approve_one_time_pill')), findsOneWidget);
      expect(find.textContaining('3 files'), findsOneWidget);
      expect(find.text('Auto-completes once received'), findsOneWidget);
      expect(find.text('Accept & Receive'), findsOneWidget);

      // Organization layouts stay available for one-time transfers.
      expect(find.byKey(const Key('approve_structure_section')), findsOneWidget);

      // Same-Name File Updates and Share Layout Preview are hidden for one-time transfers.
      expect(find.byKey(const Key('approve_collision_section')), findsNothing);
      final moreOptions = find.byKey(const Key('approve_more_options_section'));
      await tester.scrollUntilVisible(
        moreOptions,
        150,
        scrollable: find.byType(Scrollable).first,
      );
      await tester.ensureVisible(find.text('More options'));
      await tester.pumpAndSettle();
      await tester.tap(find.text('More options'));
      await tester.pumpAndSettle();
      expect(find.byKey(const Key('share_layout_preview_switch')), findsNothing);
      expect(find.text('Share layout preview with sender'), findsNothing);

      await tester.tap(find.byKey(const Key('approve_contract_button')));
      await tester.pumpAndSettle();

      final approveCmd = backend.sentCommands.firstWhere(
        (c) =>
            c['cmd'] == 'target_approve_contract' &&
            c['contract_id'] == 'ctr_ot_recv',
      );
      expect(approveCmd['share_layout_preview_with_sender'], isFalse);
    },
  );

  testWidgets(
    'ContractDetailScreen for received one-time transfer keeps layouts & reorganize while hiding collision and layout-sharing options',
    (tester) async {
      tester.view.physicalSize = const Size(420, 900);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(tester.view.resetPhysicalSize);

      final backend = FakeOrcsyncBackend();
      backend.peers = [
        TrustedPeerRecordDto(
          deviceId: 'dev_sender',
          displayName: 'Ubuntu Laptop',
          certPem: 'CERT',
          certFingerprintBlake3: 'b' * 64,
          endpointAddr: '192.168.1.10:49210',
          pairedAt: '2026-12-01T00:00:00Z',
          revoked: false,
          capabilitiesGeneration: 1,
        ).toJson(),
      ];
      backend.contracts = [
        ContractRecordDto(
          contractId: 'ctr_ot_done',
          protocolVersion: 2,
          sourceDeviceId: 'dev_sender',
          targetDeviceId: backend.deviceId,
          label: 'Trip Photos',
          selectionStartMode: SelectionStartModeDto.includeExisting,
          renamePolicy: RenameHandlingPolicyDto.createNewEntry,
          state: ContractStateDto.completed,
          activatedAtSeqNo: 1,
          updatedAt: '2026-12-25T12:00:00Z',
          oneTime: true,
          oneTimeFileCount: 12,
          oneTimeTotalBytes: 24 * 1024 * 1024,
        ).toJson(),
      ];
      backend.localPolicyByContract['ctr_ot_done'] = {
        'status': 'contract_local_policy',
        'contract_id': 'ctr_ot_done',
        'destination_root': '/home/user/ORCSync',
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
            'collision_policy': 'replace',
            'share_layout_preview_with_sender': true,
          },
        ],
      };

      final controller = AppController(
        backend: backend,
        platformIo: PlatformIoService(isAndroidOverride: () => false),
        enablePeriodicRefresh: false,
        enableStartupFolderPrompt: false,
      );
      await controller.initialize();
      addTearDown(controller.dispose);

      await tester.pumpWidget(
        _wrap(
          ContractDetailScreen(
            controller: controller,
            contractKey: 'ctr_ot_done',
            onOpenLogs: () {},
          ),
        ),
      );
      await tester.pumpAndSettle();

      // Layouts remain visible and usable for post-factum reorganization.
      expect(find.byKey(const Key('approve_structure_section')), findsOneWidget);
      // Same-Name File Updates & Share layout preview are hidden.
      expect(find.byKey(const Key('approve_collision_section')), findsNothing);
      expect(find.byKey(const Key('approve_more_options_section')), findsNothing);
      expect(find.byKey(const Key('share_layout_preview_switch')), findsNothing);

      // Reorganize / Destination Migration card remains visible for completed one-time transfers.
      final migrationCard = find.byKey(
        const Key('destination_migration_card_ctr_ot_done'),
      );
      await tester.scrollUntilVisible(
        migrationCard,
        150,
        scrollable: find.byType(Scrollable).first,
      );
      expect(migrationCard, findsOneWidget);

      // Selecting a different layout and saving always sends share_layout_preview_with_sender: false.
      await tester.scrollUntilVisible(
        find.byKey(const Key('preset_card_preset_by_date')),
        -150,
        scrollable: find.byType(Scrollable).first,
      );
      await tester.tap(find.byKey(const Key('preset_card_preset_by_date')));
      await tester.pumpAndSettle();

      await tester.tap(find.byKey(const Key('save_contract_changes_button')));
      await tester.pumpAndSettle();

      final updateCmd = backend.sentCommands.firstWhere(
        (c) =>
            c['cmd'] == 'update_contract_local_policy' &&
            c['contract_id'] == 'ctr_ot_done',
      );
      expect(updateCmd['share_layout_preview_with_sender'], isFalse);
    },
  );

  testWidgets(
    'HomeShell floating action button displays Send label',
    (tester) async {
      final backend = FakeOrcsyncBackend();
      final controller = AppController(
        backend: backend,
        platformIo: PlatformIoService(isAndroidOverride: () => false),
        enablePeriodicRefresh: false,
        enableStartupFolderPrompt: false,
      );
      await controller.initialize();
      addTearDown(controller.dispose);

      await tester.pumpWidget(_wrap(HomeShell(controller: controller)));
      await tester.pumpAndSettle();

      final fab = find.byKey(const Key('new_sync_fab'));
      expect(fab, findsOneWidget);
      expect(
        find.descendant(of: fab, matching: find.text('Send')),
        findsOneWidget,
      );
    },
  );

  testWidgets(
    'FoldersScreen excludes one-time contracts while SyncFeedEventCard shows One-Time badge and Open Folder',
    (tester) async {
      final backend = FakeOrcsyncBackend();
      backend.contracts = [
        ContractRecordDto(
          contractId: 'ctr_continuous',
          protocolVersion: 2,
          sourceDeviceId: 'dev_peer_1',
          targetDeviceId: backend.deviceId,
          label: 'Camera Backup',
          selectionStartMode: SelectionStartModeDto.includeExisting,
          renamePolicy: RenameHandlingPolicyDto.renameExisting,
          state: ContractStateDto.active,
          activatedAtSeqNo: 1,
          updatedAt: '2026-12-25T10:00:00Z',
        ).toJson(),
        ContractRecordDto(
          contractId: 'ctr_one_time_active',
          protocolVersion: 2,
          sourceDeviceId: 'dev_peer_1',
          targetDeviceId: backend.deviceId,
          label: 'One-Time Deck',
          selectionStartMode: SelectionStartModeDto.includeExisting,
          renamePolicy: RenameHandlingPolicyDto.createNewEntry,
          state: ContractStateDto.active,
          activatedAtSeqNo: 2,
          updatedAt: '2026-12-25T11:00:00Z',
          oneTime: true,
          oneTimeFileCount: 2,
          oneTimeTotalBytes: 4096,
        ).toJson(),
      ];
      final controller = AppController(
        backend: backend,
        enablePeriodicRefresh: false,
        enableStartupFolderPrompt: false,
      );
      await controller.initialize();
      addTearDown(controller.dispose);

      await tester.pumpWidget(
        _wrap(Scaffold(body: FoldersScreen(controller: controller))),
      );
      await tester.pumpAndSettle();

      expect(find.textContaining('Camera Backup'), findsWidgets);
      expect(find.textContaining('One-Time Deck'), findsNothing);

      // Verify SyncFeedEventCard renders One-Time badge and Open Folder CTA.
      var openedFolder = false;
      final feedEvent = SyncFeedEventRecordDto(
        seqNo: 10,
        eventId: 'fev_ot_1',
        eventKind: 'transfer_batch_received',
        direction: SyncFeedDirectionDto.incoming,
        severity: SyncFeedSeverityDto.success,
        actionState: SyncFeedActionStateDto.none,
        contractId: 'ctr_one_time_active',
        mappingLabel: 'One-Time Deck',
        title: 'Received 2 files',
        detail: 'Saved cleanly • BLAKE3 verified',
        payloadJson:
            '{"files_count":2,"total_bytes":4096,"one_time":true,"destination_root":"/home/user/ORCSync"}',
        createdAt: '2026-12-25T11:05:00Z',
        updatedAt: '2026-12-25T11:05:00Z',
      );
      await tester.pumpWidget(
        _wrap(
          Scaffold(
            body: SyncFeedEventCard(
              event: feedEvent,
              peerName: 'Ubuntu Laptop',
              onOpenFolder: () => openedFolder = true,
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      expect(find.text('One-Time'), findsOneWidget);
      expect(find.text('Open Folder'), findsOneWidget);
      await tester.tap(find.text('Open Folder'));
      expect(openedFolder, isTrue);
    },
  );
}
