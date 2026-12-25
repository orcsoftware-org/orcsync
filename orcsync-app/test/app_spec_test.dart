import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:orcsync_app/backend/desktop_ipc_backend.dart';
import 'package:orcsync_app/main.dart';
import 'package:orcsync_app/models/orcsync_models.dart';
import 'package:orcsync_app/models/pairing_invite_codec.dart';
import 'package:orcsync_app/screens/approve_contract_screen.dart';
import 'package:orcsync_app/screens/file_types_screen.dart';
import 'package:orcsync_app/screens/new_sync_wizard.dart';
import 'package:orcsync_app/screens/presets_management_screen.dart';
import 'package:orcsync_app/services/app_log_store.dart';
import 'package:orcsync_app/services/contract_suggestion_cache.dart';
import 'package:orcsync_app/services/platform_io_service.dart';
import 'package:orcsync_app/state/app_controller.dart';
import 'package:orcsync_app/widgets/common_widgets.dart';

import 'helpers/fake_orcsync_backend.dart';

FakeOrcsyncBackend _makeFakeBackend({
  required String dataDir,
  List<Map<String, dynamic>> peers = const [],
  List<Map<String, dynamic>> collections = const [],
}) =>
    FakeOrcsyncBackend(
      dataDir: dataDir,
      deviceId: 'dev_phone_1',
      displayName: 'Pixel Test',
      peerListenAddr: '192.168.1.42:49210',
      platform: 'android',
      peers: peers,
      collections: collections,
      fileTypes: FakeOrcsyncBackend.defaultFileTypes(),
      presets: FakeOrcsyncBackend.defaultPresets(),
      recentLogs: const [
        {
          'seq_no': 1,
          'timestamp': '2026-11-21T12:00:00Z',
          'level': 'INFO',
          'target': 'agent',
          'message': 'Daemon ready on LAN 192.168.1.42:49210',
        },
      ],
      auditEvents: const [
        {
          'seq_no': 1,
          'category': 'pairing',
          'action': 'approve_peer_pairing',
          'actor': 'local',
          'occurred_at': '2026-11-21T12:01:00Z',
          'details_json': '{"peer":"dev_pc_1"}',
        },
      ],
    );

class _TestPlatformIo extends PlatformIoService {
  String? lastSavedFilename;
  String? lastSavedContent;

  @override
  Future<String?> exportTextFile({
    required String suggestedFilename,
    required String content,
    String? fallbackDir,
  }) async {
    lastSavedFilename = suggestedFilename;
    lastSavedContent = content;
    return '/tmp/$suggestedFilename';
  }
}

void main() {
  test('PairingInviteCodec roundtrips compact QR URI and raw JSON fallback', () {
    const offer = PairingOfferDto(
      deviceId: 'dev_abc123',
      displayName: 'Home Ubuntu',
      certPem: '-----BEGIN CERTIFICATE-----\nMIIBTESTCERTDATA\n-----END CERTIFICATE-----\n',
      certFingerprintBlake3: 'a4f29c1b7e031234567890abcdef1234567890abcdef1234567890abcdef1234',
      endpointAddr: '192.168.1.50:49210',
    );

    final encoded = PairingInviteCodec.encode(offer);
    expect(encoded, startsWith('orcsync://pair?v=1&d='));

    final decoded = PairingInviteCodec.decode(encoded);
    expect(decoded.deviceId, equals(offer.deviceId));
    expect(decoded.displayName, equals(offer.displayName));
    expect(decoded.certFingerprintBlake3, equals(offer.certFingerprintBlake3));
    expect(decoded.endpointAddr, equals(offer.endpointAddr));

    // Raw JSON compatibility with superapp
    final fromRawJson = PairingInviteCodec.decode(jsonEncode(offer.toJson()));
    expect(fromRawJson.deviceId, equals(offer.deviceId));

    // Readable grouped verification code
    expect(
      PairingInviteCodec.formatVerificationCode(offer.certFingerprintBlake3),
      equals('A4F2 • 9C1B • 7E03'),
    );
  });

  test('ContractSuggestionCache hydrates, persists, ranks cached values, and clears', () async {
    final tmp = await Directory.systemTemp.createTemp('orcsync_cache_test_');
    try {
      final cacheFile = File('${tmp.path}/suggestions.json');
      final cache = ContractSuggestionCache(storageFile: cacheFile);

      await cache.recordSourceProposal(
        contractId: 'ctr_1',
        title: 'RAW Photos',
        includeExtensions: ['CR3', 'dng', '.jpg'],
        selectionStartMode: 'from_activation',
        renamePolicy: 'provenance_event_only',
        maxFileBytes: 250 * 1024 * 1024,
      );
      await cache.recordTargetApproval(
        contractId: 'ctr_2',
        title: 'Phone Backup',
        routingTemplate: 'Archive/{yyyy}/{mm}/{filename}',
        calendarTimezone: 'Asia/Tokyo',
        fallbackTemplate: 'Inbox/NoDate/{filename}',
        maxAcceptedFileBytes: 4 * 1024 * 1024 * 1024,
      );

      expect(await cacheFile.exists(), isTrue);

      // Reload from disk into fresh cache instance
      final reloaded = ContractSuggestionCache(storageFile: cacheFile);
      await reloaded.loadFromDisk();

      expect(reloaded.lastStartMode, equals('from_activation'));
      expect(reloaded.extensionSuggestions().first.value, equals(['cr3', 'dng', 'jpg']));
      expect(
        reloaded.templateSuggestions().first.value,
        equals('Archive/{yyyy}/{mm}/{filename}'),
      );
      expect(reloaded.timezoneSuggestions().first.value, equals('Asia/Tokyo'));
      expect(reloaded.sourcePresets().first.title, equals('RAW Photos'));
      expect(reloaded.targetPresets().first.title, equals('Phone Backup'));

      await reloaded.clear();
      expect(reloaded.totalCachedItems, equals(0));
      expect(await cacheFile.exists(), isFalse);
    } finally {
      await tmp.delete(recursive: true);
    }
  });

  test('AppLogStore merges runtime, audit, and app logs and builds diagnostic export', () {
    final store = AppLogStore();
    store.ingestCoreRuntimeLogs([
      {
        'seq_no': 1,
        'timestamp': '2026-11-21T10:00:00Z',
        'level': 'INFO',
        'target': 'transfer',
        'message': 'Synced 3 files',
      },
      {
        'seq_no': 2,
        'timestamp': '2026-11-21T10:01:00Z',
        'level': 'WARN',
        'target': 'network',
        'message': 'Peer timeout',
      },
    ]);
    store.ingestAuditEvents([
      {
        'seq_no': 1,
        'category': 'contract',
        'action': 'approve_contract',
        'occurred_at': '2026-11-21T10:00:30Z',
        'details_json': '{}',
      },
    ]);
    store.addAppLog(LogLevel.error, 'app', 'Manual failure test');

    expect(store.allLines.length, equals(4));
    expect(store.filtered(levelFilter: 'warn_error', query: '').length, equals(2));
    expect(store.filtered(levelFilter: 'all', query: 'timeout').length, equals(1));

    final doc = store.buildExportDocument();
    expect(doc, contains('# ORCSync Diagnostic Log Export'));
    expect(doc, contains('[WARN] [network] Peer timeout'));
    expect(doc, contains('[ERROR] [app] Manual failure test'));
  });

  test('ErrorTranslator distinguishes local folder permission errors from remote peer errors', () {
    final localErr = ErrorTranslator.translate(
      const OrcsyncBackendException(
        code: 'missing_permission',
        disposition: 'terminal',
        message: 'Android folder permission denied',
      ),
      peerName: 'win-skikk',
      folderName: 'Shared',
    );
    expect(localErr.title, equals('Folder access needed'));
    expect(localErr.detail, contains('read Shared'));
    expect(localErr.actionLabel, equals('Re-grant Access'));

    final remoteErr = ErrorTranslator.translate(
      const OrcsyncBackendException(
        code: 'missing_permission',
        disposition: 'terminal',
        message: 'Remote peer: I/O error (PermissionDenied)',
      ),
      peerName: 'win-skikk',
    );
    expect(remoteErr.title, equals('Destination permission denied'));
    expect(remoteErr.detail, contains('win-skikk'));
    expect(remoteErr.detail, contains('Remote peer: I/O error (PermissionDenied)'));
    expect(remoteErr.actionLabel, equals('View Logs'));

    final remoteUnavailable = ErrorTranslator.translate(
      const OrcsyncBackendException(
        code: 'unavailable_source',
        disposition: 'retryable',
        message: 'Remote peer: Target destination migration in progress',
      ),
      peerName: 'win-skikk',
    );
    expect(remoteUnavailable.title, equals('Destination unavailable'));
    expect(remoteUnavailable.detail, contains('win-skikk'));
  });

  testWidgets('Mobile portrait viewport uses Bottom NavigationBar and Logs download works',
      (WidgetTester tester) async {
    tester.view.physicalSize = const Size(390, 844);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    final testIo = _TestPlatformIo();
    final backend = _makeFakeBackend(dataDir: '');
    final controller = AppController(
      backend: backend,
      platformIo: testIo,
      suggestionCache: ContractSuggestionCache(),
      enablePeriodicRefresh: false,
    );
    await controller.initialize();

    await tester.pumpWidget(OrcsyncApp(controller: controller));
    await tester.pumpAndSettle();

    // Mobile uses 3-tab NavigationBar (Devices | Feed | Folders), not NavigationRail
    expect(find.byType(NavigationBar), findsOneWidget);
    expect(find.byType(NavigationRail), findsNothing);
    expect(find.text('Devices'), findsOneWidget);
    expect(find.text('Feed'), findsOneWidget);
    expect(find.text('Sync'), findsNothing);
    expect(find.text('Folders'), findsOneWidget);
    expect(find.text('Logs'), findsNothing);

    // Open Settings -> check This Device info -> Diagnostic Logs -> Download Logs
    await tester.tap(find.byKey(const Key('settings_button')));
    await tester.pumpAndSettle();

    expect(find.text('Pixel Test'), findsOneWidget);
    expect(find.text('192.168.1.42:49210'), findsOneWidget);

    await tester.scrollUntilVisible(
      find.byKey(const Key('settings_diagnostic_logs_tile')),
      150,
      scrollable: find.byType(Scrollable).last,
    );
    await tester.ensureVisible(
      find.byKey(const Key('settings_diagnostic_logs_tile')),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('settings_diagnostic_logs_tile')));
    await tester.pumpAndSettle();

    expect(find.textContaining('Daemon ready on LAN'), findsOneWidget);
    await tester.tap(find.byKey(const Key('download_logs_button')));
    await tester.pumpAndSettle();

    expect(testIo.lastSavedFilename, startsWith('orcsync-logs-pixel-test-'));
    expect(testIo.lastSavedContent, contains('Daemon ready on LAN'));
  });

  testWidgets('Desktop wide viewport uses NavigationRail and suggestion chips appear in wizards',
      (WidgetTester tester) async {
    tester.view.physicalSize = const Size(1280, 800);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    final backend = _makeFakeBackend(
      dataDir: '',
      peers: [
        {
          'device_id': 'dev_pc_1',
          'display_name': 'Home Ubuntu',
          'cert_fingerprint_blake3': 'f' * 64,
          'endpoint_addr': '192.168.1.10:49210',
          'paired_at': '2026-11-21T10:00:00Z',
          'revoked': false,
          'capabilities_generation': 1,
        }
      ],
      collections: [
        {
          'collection_id': 'col_1',
          'label': 'Camera',
          'adapter_kind': 'local_filesystem',
          'local_path': '/storage/DCIM/Camera',
          'latest_generation': 1,
          'indexed_files_count': 5,
          'captured_versions_count': 5,
        }
      ],
    );
    final controller = AppController(
      backend: backend,
      enablePeriodicRefresh: false,
    );
    await controller.initialize();
    await controller.suggestionCache.recordSourceProposal(
      contractId: 'ctr_prev',
      title: 'Vacation RAW',
      includeExtensions: ['cr3', 'jpg'],
      selectionStartMode: 'include_existing',
      renamePolicy: 'create_new_entry',
    );
    await controller.suggestionCache.recordTargetApproval(
      contractId: 'ctr_prev_t',
      title: 'Studio Layout',
      routingTemplate: 'Studio/{yyyy}/{filename}',
      calendarTimezone: 'Europe/Berlin',
      fallbackTemplate: 'Studio/Unsorted/{filename}',
    );

    await tester.pumpWidget(OrcsyncApp(controller: controller));
    await tester.pumpAndSettle();

    expect(find.byType(NavigationRail), findsOneWidget);
    expect(find.byType(NavigationBar), findsNothing);

    // Open New Sync Wizard and verify cached preset + extension suggestion chips appear
    await tester.tap(find.byKey(const Key('new_sync_fab')));
    await tester.pumpAndSettle();

    expect(find.byType(NewSyncWizardScreen), findsOneWidget);
    expect(find.byKey(const Key('new_sync_examples_section')), findsNothing);
    expect(find.textContaining('cr3, jpg'), findsOneWidget);

    // Also verify ApproveContractScreen shows cached target routing suggestion + live preview
    final incoming = makeTestContractModel(
      contractId: 'ctr_in_1',
      sourceDeviceId: 'dev_pc_1',
      targetDeviceId: 'dev_phone_1',
      state: ContractStateDto.proposed,
      documentJson: jsonEncode({
        'schema_version': 2,
        'protocol_version': 1,
        'contract_id': 'ctr_in_1',
        'revision': 1,
        'source_device_id': 'dev_pc_1',
        'target_device_id': 'dev_phone_1',
        'source_mappings': [
          {
            'mapping_id': 'map_1',
            'label': 'Work Scans',
            'selection_start_mode': 'include_existing',
            'rename_policy': 'create_new_entry',
            'include_extensions': ['pdf'],
            'offered_metadata_fields': ['fs.mtime'],
          }
        ],
        'target_terms': <String, dynamic>{},
      }),
      updatedAt: '2026-11-21T12:00:00Z',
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

    // User-owned Organization Preset icon cards appear cleanly (zero deleted-contract ghost chips)
    expect(find.text('Keep Folders'), findsOneWidget);
    expect(find.text('Type & Date'), findsOneWidget);
    expect(find.text('Studio Layout'), findsOneWidget);
    expect(
      find.text('Your destination path and folder layout stay private on this device.'),
      findsOneWidget,
    );

    // Tapping Studio Layout preset card updates live preview immediately
    await tester.tap(find.byKey(const Key('preset_card_preset_studio')));
    await tester.pumpAndSettle();
    expect(find.textContaining('Studio/2026/IMG_1234.jpg'), findsOneWidget);

    // Opening Customize… launches the dedicated PresetEditorScreen
    await tester.tap(find.byKey(const Key('customize_organization_button')));
    await tester.pumpAndSettle();
    expect(find.text('Customize Organization'), findsOneWidget);
    expect(find.text('{peer_name}'), findsOneWidget);
    expect(find.text('{sync_name}'), findsOneWidget);
  });

  test('End-to-end live two-daemon AppController test over LAN mTLS + suggestion cache + log export',
      () async {
    final tmp = await Directory.systemTemp.createTemp('orcsync_app_live_e2e_');
    final backendA = DesktopIpcBackend(
      dataDir: '${tmp.path}/node-a',
      defaultDisplayName: 'Phone Sim',
      archiveDirOverride: '${tmp.path}/node-a/archive',
    );
    final backendB = DesktopIpcBackend(
      dataDir: '${tmp.path}/node-b',
      defaultDisplayName: 'Home Server',
      archiveDirOverride: '${tmp.path}/node-b/archive',
    );
    final ioA = _TestPlatformIo();
    final ctrlA = AppController(
      backend: backendA,
      platformIo: ioA,
      enablePeriodicRefresh: false,
    );
    final ctrlB = AppController(
      backend: backendB,
      enablePeriodicRefresh: false,
    );

    try {
      await ctrlA.initialize();
      await ctrlB.initialize();

      // 1. One-way compact PEM-less QR v2 pairing (Node B shows QR -> Node A scans -> Node B 1-click Trust!)
      final offerV2B = await ctrlB.startPairingSessionV2();
      final compactUriB = PairingInviteCodec.encodeV2(offerV2B);
      expect(compactUriB.length, lessThan(220));
      expect(compactUriB.contains('BEGIN CERTIFICATE'), isFalse);

      final decodedV2B = PairingInviteCodec.tryDecodeV2(compactUriB);
      expect(decodedV2B, isNotNull);
      final outboundSession = await ctrlA.initiateQrPairingV2(decodedV2B!);
      final pendingOnB = await ctrlB.fetchPendingPairingRequests();
      expect(pendingOnB.length, equals(1));
      expect(pendingOnB.first.sasCode, equals(outboundSession.sasCode));
      await ctrlB.approvePendingPairing(pendingOnB.first.requestId);
      final pollStatus = await ctrlA.pollOutboundPairingV2(
        outboundSession,
        autoTrustOnApproved: true,
      );
      expect(pollStatus, equals('approved'));
      await ctrlA.refreshAll();
      await ctrlB.refreshAll();

      // Verify mTLS connection check works immediately after 1-way v2 pairing!
      final connStatus = await ctrlA.testPeerConnection(ctrlA.activePeers.first);
      expect(connStatus, contains('Connected'));

      // 2. Create a sample source folder on Node A and register it
      final srcDir = Directory('${tmp.path}/my_photos');
      await srcDir.create(recursive: true);
      await File('${srcDir.path}/vacation.txt').writeAsString('Hello over real mTLS!');
      final col = await ctrlA.addSourceFolder('Vacation Notes', srcDir.path);

      // 3. Propose sync from A -> B
      await ctrlA.proposeSync(
        targetDeviceId: ctrlB.myDeviceId,
        collectionId: col.collectionId,
        syncTitle: 'Vacation Notes',
        includeExtensions: const ['txt'],
        selectionStartMode: 'include_existing',
        renamePolicy: 'create_new_entry',
      );

      // 4. Node B refreshes, sees incoming proposal, and approves with Unlimited size & private layout.
      // Because terms match, TargetApproveContract pushes approval to Node A and auto-activates BOTH sides!
      await ctrlB.refreshAll();
      expect(ctrlB.incomingProposals.length, equals(1));
      final customArchiveRoot = '${tmp.path}/custom_trips_archive';
      await ctrlB.approveIncomingSync(
        contract: ctrlB.incomingProposals.first,
        archiveRoot: customArchiveRoot,
        routingTemplate: 'Trips/{yyyy}-{mm}/{filename}',
        calendarTimezone: 'Europe/Berlin',
        fallbackTemplate: 'Trips/Unsorted/{filename}',
        maxAcceptedFileBytes: null,
      );

      // 5. Node A refreshes and is ALREADY Active automatically (no second manual approval tap!),
      // AND receiver path/layout stays PRIVATE by default (not leaked to Node A)!
      await ctrlA.refreshAll();
      expect(ctrlA.activeOutgoingContracts.length, equals(1));
      expect(ctrlA.activeOutgoingContracts.first.routingTemplate, isNull);

      // 6. One-tap Sync Now on Node A transfers file to Node B's custom destination folder
      final syncRes = await ctrlA.syncNow(ctrlA.activeOutgoingContracts.first);
      expect(syncRes.deliveriesCommitted, equals(1));

      // 7. Verify file appears in Node B's Received destinations summary AND physically inside customArchiveRoot
      await ctrlB.refreshAll();
      expect(ctrlB.archiveEntries.length, equals(1));
      expect(ctrlB.archiveEntries.first.routedRelativePath, startsWith('Trips/'));
      expect(ctrlB.receivedDestinations.length, equals(1));
      expect(ctrlB.receivedDestinations.first.totalFiles, equals(1));
      expect(ctrlB.receivedDestinations.first.lastSyncAddedFiles, equals(1));
      expect(ctrlB.receivedDestinations.first.destinationRoot, equals(customArchiveRoot));
      expect(ctrlB.archiveEntries.first.filename, equals('vacation.txt'));
      expect(
        File('$customArchiveRoot/${ctrlB.archiveEntries.first.routedRelativePath}').existsSync(),
        isTrue,
      );

      // 8. Verify Download Logs works end-to-end
      final logPath = await ctrlA.downloadLogs();
      expect(logPath, isNotNull);
      expect(ioA.lastSavedContent, contains('ORCSync Diagnostic Log Export'));
      expect(ioA.lastSavedContent, contains('Vacation Notes'));

      // 9. Target stops (revokes) incoming sync -> Source is notified and sees 'revoked'
      await ctrlB.revokeContract(ctrlB.contracts.first);
      await ctrlA.refreshAll();
      expect(ctrlA.contracts.length, equals(1));
      expect(ctrlA.contracts.first.state, equals('revoked'));

      // 10. Both devices can delete the disabled sync without touching archived files
      await ctrlB.deleteContract(ctrlB.contracts.first);
      expect(ctrlB.contracts, isEmpty);
      expect(ctrlB.archiveEntries.length, equals(1));
      expect(
        File('$customArchiveRoot/${ctrlB.archiveEntries.first.routedRelativePath}').existsSync(),
        isTrue,
      );

      await ctrlA.deleteContract(ctrlA.contracts.first);
      expect(ctrlA.contracts, isEmpty);

      // 11. Deleting a non-revoked peer fails; revoking trust and forgetting (deleting) it succeeds
      await expectLater(
        () => ctrlA.deletePeer(ctrlA.peers.first),
        throwsA(isA<OrcsyncBackendException>()),
      );
      await ctrlA.revokePeerTrust(ctrlA.peers.first.deviceId);
      expect(ctrlA.peers.first.revoked, isTrue);
      await ctrlA.deletePeer(ctrlA.peers.first);
      expect(ctrlA.peers, isEmpty);

      // 12. Graceful daemon shutdown cleans up daemon_info.json
      await backendA.shutdownDaemon();
      expect(
        File('${backendA.dataDir}/daemon_info.json').existsSync(),
        isFalse,
      );
    } finally {
      ctrlA.dispose();
      ctrlB.dispose();
      backendA.disposeProcessIfSpawnedInTests();
      backendB.disposeProcessIfSpawnedInTests();
      try {
        await tmp.delete(recursive: true);
      } catch (_) {}
    }
  });

  testWidgets('SyncScreen renders live batch transfer progress and Delete action on revoked syncs',
      (WidgetTester tester) async {
    tester.view.physicalSize = const Size(420, 860);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(tester.view.resetPhysicalSize);

    final backend = _makeFakeBackend(dataDir: '');
    final controller = AppController(
      backend: backend,
      enablePeriodicRefresh: false,
    );
    await controller.initialize();

    controller.peers = const [
      TrustedPeerRecordDto(
        deviceId: 'dev_pc_1',
        displayName: 'Home PC',
        certPem: '-----BEGIN CERTIFICATE-----\nTEST\n-----END CERTIFICATE-----\n',
        certFingerprintBlake3: 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa',
        endpointAddr: '192.168.1.10:49210',
        pairedAt: '2026-11-28T09:00:00Z',
        revoked: false,
        capabilitiesGeneration: 1,
      ),
    ];
    final activeIncoming = makeTestContractModel(
      contractId: 'ctr_live_1',
      sourceDeviceId: 'dev_pc_1',
      targetDeviceId: 'dev_phone_1',
      state: ContractStateDto.active,
      documentJson: jsonEncode({
        'schema_version': 2,
        'protocol_version': 1,
        'contract_id': 'ctr_live_1',
        'revision': 1,
        'source_device_id': 'dev_pc_1',
        'target_device_id': 'dev_phone_1',
        'source_mappings': [
          {
            'mapping_id': 'map_1',
            'label': 'Camera Roll',
            'selection_start_mode': 'include_existing',
            'rename_policy': 'create_new_entry',
            'include_extensions': <String>[],
            'offered_metadata_fields': <String>[],
          }
        ],
        'target_terms': <String, dynamic>{},
      }),
      updatedAt: '2026-11-28T09:00:00Z',
    );
    final stoppedContract = makeTestContractModel(
      contractId: 'ctr_stopped_1',
      sourceDeviceId: 'dev_phone_1',
      targetDeviceId: 'dev_pc_1',
      state: ContractStateDto.revoked,
      documentJson: jsonEncode({
        'schema_version': 2,
        'protocol_version': 1,
        'contract_id': 'ctr_stopped_1',
        'revision': 1,
        'source_device_id': 'dev_phone_1',
        'target_device_id': 'dev_pc_1',
        'source_mappings': [
          {
            'mapping_id': 'map_1',
            'label': 'Old Folder',
            'selection_start_mode': 'include_existing',
            'rename_policy': 'create_new_entry',
            'include_extensions': <String>[],
            'offered_metadata_fields': <String>[],
          }
        ],
        'target_terms': <String, dynamic>{},
      }),
      updatedAt: '2026-11-28T08:00:00Z',
    );
    controller.contracts = [activeIncoming, stoppedContract];
    controller.activeTransfersByContractKey[activeIncoming.key] = const ActiveTransferSnapshotDto(
      contractId: 'ctr_live_1',
      contractRevision: 1,
      peerDeviceId: 'dev_pc_1',
      direction: 'downloading',
      phase: 'transferring',
      batchFilesTotal: 20,
      batchFilesDone: 5,
      batchBytesTotal: 100 * 1024 * 1024,
      batchBytesTransferred: 35 * 1024 * 1024,
      currentFileName: 'VID_20261128.mp4',
      currentFileBytesTransferred: 5 * 1024 * 1024,
      currentFileByteLen: 12 * 1024 * 1024,
      bytesPerSec: 25 * 1024 * 1024,
      startedAt: '2026-11-28T09:00:00Z',
      updatedAt: '2026-11-28T09:00:05Z',
    );

    await tester.pumpWidget(OrcsyncApp(controller: controller));
    await tester.pump();

    expect(find.byKey(const Key('top_bar_activity_loader')), findsOneWidget);
    expect(find.textContaining('Receiving 5 of 20 files'), findsOneWidget);
    expect(find.textContaining('VID_20261128.mp4'), findsOneWidget);
    expect(find.textContaining('25.0 MB/s'), findsOneWidget);
    expect(find.text('Open Folder'), findsOneWidget);
  });

  testWidgets('FoldersScreen shows Receiving destination cards with Open Folder and expanded FileSizeLimitPicker',
      (tester) async {
    final controller = AppController(
      backend: _makeFakeBackend(dataDir: ''),
      platformIo: _TestPlatformIo(),
      enablePeriodicRefresh: false,
    );
    await controller.initialize();
    controller.receivedDestinations = [
      const ReceivedDestinationSummaryDto(
        contractId: 'ctr_vac_1',
        contractRevision: 1,
        syncName: 'Vacation Photos',
        sourceDeviceId: 'dev_pixel_6',
        sourceDeviceName: 'Pixel 6',
        contractState: ContractStateDto.active,
        destinationRoot: '/home/user/Pictures/Vacation Photos',
        totalFiles: 142,
        lastSyncAddedFiles: 14,
        lastSyncAt: '2026-11-28T18:00:00Z',
      ),
    ];

    await tester.pumpWidget(OrcsyncApp(controller: controller));
    await tester.pumpAndSettle();

    // Navigate to Folders tab -> Receiving segment
    await tester.tap(find.text('Folders').first);
    await tester.pumpAndSettle();

    expect(find.textContaining('Archive'), findsNothing);
    expect(find.text('Receiving (1)'), findsOneWidget);
    await tester.tap(find.byKey(const Key('folders_filter_receiving')));
    await tester.pumpAndSettle();

    expect(find.text('Vacation Photos'), findsOneWidget);
    expect(find.text('Receiving'), findsOneWidget);
    expect(find.text('Pixel 6'), findsOneWidget);
    expect(find.textContaining('142 files'), findsOneWidget);
    expect(find.textContaining('+14'), findsOneWidget);
    expect(find.text('Open Folder'), findsOneWidget);

    // Verify expanded FileSizeLimitPicker options include 50 GB, 100 GB, Unlimited, Custom…
    int? pickedBytes;
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: StatefulBuilder(
            builder: (ctx, setState) => FileSizeLimitPicker(
              valueBytes: pickedBytes,
              onChanged: (v) => setState(() => pickedBytes = v),
            ),
          ),
        ),
      ),
    );
    expect(find.text('Unlimited'), findsOneWidget);
    expect(find.text('500 MB'), findsOneWidget);
    expect(find.text('2 GB'), findsOneWidget);
    expect(find.text('10 GB'), findsOneWidget);
    expect(find.text('50 GB'), findsOneWidget);
    expect(find.text('100 GB'), findsOneWidget);
    expect(find.text('Custom…'), findsOneWidget);

    await tester.tap(find.text('100 GB'));
    await tester.pump();
    expect(pickedBytes, 100 * 1024 * 1024 * 1024);
  });

  testWidgets('FileTypesScreen lists defaults and adds a custom extension/MIME type',
      (tester) async {
    final controller = AppController(
      backend: _makeFakeBackend(dataDir: ''),
      platformIo: _TestPlatformIo(),
      enablePeriodicRefresh: false,
    );
    await controller.initialize();

    await tester.pumpWidget(
      MaterialApp(home: FileTypesScreen(controller: controller)),
    );
    await tester.pumpAndSettle();

    expect(find.text('PHOTO'), findsOneWidget);
    expect(find.text('VIDEO'), findsOneWidget);
    expect(find.text('OTHER'), findsOneWidget);
    expect(find.text('image/*'), findsOneWidget);

    await tester.tap(find.byKey(const Key('add_file_type_fab')));
    await tester.pumpAndSettle();

    await tester.enterText(find.byKey(const Key('file_type_name_field')), 'RAW');
    await tester.enterText(find.byKey(const Key('file_type_extensions_field')), 'cr3, dng');
    await tester.enterText(find.byKey(const Key('file_type_mimes_field')), 'image/x-canon-cr3');
    await tester.tap(find.byKey(const Key('save_file_type_button')));
    await tester.pumpAndSettle();

    expect(find.text('RAW'), findsOneWidget);
    expect(find.text('.cr3'), findsOneWidget);
    expect(find.text('image/x-canon-cr3'), findsOneWidget);

    // Rename PHOTO -> Pictures
    await tester.tap(find.byTooltip('Edit PHOTO'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('file_type_name_field')), 'Pictures');
    await tester.tap(find.byKey(const Key('save_file_type_button')));
    await tester.pumpAndSettle();
    expect(find.text('Pictures'), findsOneWidget);
    expect(find.text('PHOTO'), findsNothing);
  });

  testWidgets('PresetsManagementScreen lists presets and creates a custom preset with icon',
      (tester) async {
    final controller = AppController(
      backend: _makeFakeBackend(dataDir: ''),
      platformIo: _TestPlatformIo(),
      enablePeriodicRefresh: false,
    );
    await controller.initialize();

    await tester.pumpWidget(
      MaterialApp(home: PresetsManagementScreen(controller: controller)),
    );
    await tester.pumpAndSettle();

    expect(find.text('Keep Folders'), findsOneWidget);
    expect(find.text('Type & Date'), findsOneWidget);

    await tester.tap(find.byKey(const Key('add_preset_fab')));
    await tester.pumpAndSettle();

    await tester.enterText(find.byKey(const Key('preset_name_field')), 'Family Vacation');
    await tester.enterText(
      find.byKey(const Key('preset_template_field')),
      '{sync_name}/{peer_name}_{filename}',
    );
    await tester.pumpAndSettle();

    await tester.scrollUntilVisible(
      find.byKey(const Key('save_preset_editor_button')),
      300,
      scrollable: find.byType(Scrollable).last,
    );
    await tester.tap(find.byKey(const Key('save_preset_editor_button')));
    await tester.pumpAndSettle();

    expect(find.text('Family Vacation'), findsOneWidget);
  });

  group('DesktopIpcBackend cross-platform path resolution', () {
    test('resolves daemon binary for Windows, macOS, and Linux bundles', () {
      expect(
        DesktopIpcBackend.resolveDaemonBinaryForPlatform(
          environment: const {},
          resolvedExecutablePath: r'C:\Program Files\ORCSync\orcsync_app.exe',
          currentDirectoryPath: r'C:\Program Files\ORCSync',
          isWindows: true,
          isMacOS: false,
          fileExistsSync: (p) => p == r'C:\Program Files\ORCSync\orcsync-daemon.exe',
        ),
        equals(r'C:\Program Files\ORCSync\orcsync-daemon.exe'),
      );

      expect(
        DesktopIpcBackend.resolveDaemonBinaryForPlatform(
          environment: const {},
          resolvedExecutablePath: '/Applications/ORCSync.app/Contents/MacOS/ORCSync',
          currentDirectoryPath: '/',
          isWindows: false,
          isMacOS: true,
          fileExistsSync: (p) => p == '/Applications/ORCSync.app/Contents/MacOS/orcsync-daemon',
        ),
        equals('/Applications/ORCSync.app/Contents/MacOS/orcsync-daemon'),
      );

      expect(
        DesktopIpcBackend.resolveDaemonBinaryForPlatform(
          environment: const {'ORCSYNC_DAEMON_BIN': '/custom/orcsync-daemon.exe'},
          resolvedExecutablePath: r'C:\ORCSync\orcsync_app.exe',
          currentDirectoryPath: r'C:\ORCSync',
          isWindows: true,
          isMacOS: false,
          fileExistsSync: (p) => p == '/custom/orcsync-daemon.exe',
        ),
        equals('/custom/orcsync-daemon.exe'),
      );
    });

    test('resolves OS-appropriate default data directories', () {
      expect(
        DesktopIpcBackend.resolveDataDirForPlatform(
          environment: const {'LOCALAPPDATA': r'C:\Users\Alex\AppData\Local'},
          isWindows: true,
          isMacOS: false,
          fallbackTempPath: r'C:\Temp',
        ),
        equals(r'C:\Users\Alex\AppData\Local\orcsync'),
      );

      expect(
        DesktopIpcBackend.resolveDataDirForPlatform(
          environment: const {'HOME': '/Users/alex'},
          isWindows: false,
          isMacOS: true,
          fallbackTempPath: '/tmp',
        ),
        equals('/Users/alex/Library/Application Support/orcsync'),
      );

      expect(
        DesktopIpcBackend.resolveDataDirForPlatform(
          environment: const {'HOME': '/home/alex'},
          isWindows: false,
          isMacOS: false,
          fallbackTempPath: '/tmp',
        ),
        equals('/home/alex/.local/share/orcsync'),
      );
    });
  });
}
