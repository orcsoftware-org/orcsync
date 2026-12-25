import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:orcsync_app/models/orcsync_models.dart';
import 'package:orcsync_app/services/platform_io_service.dart';
import 'package:orcsync_app/state/app_controller.dart';

import 'helpers/fake_orcsync_backend.dart';

class _ReactiveTestPlatformIo extends PlatformIoService {
  final StreamController<String> wifiController =
      StreamController<String>.broadcast();
  final StreamController<String> sourceHintsController =
      StreamController<String>.broadcast();
  final List<({bool active, bool highPower, String statusText})> bgServiceCalls =
      [];
  final List<List<String>> watchedSafUrisCalls = [];

  _ReactiveTestPlatformIo() : super(isAndroidOverride: () => true);

  @override
  Stream<String> androidWifiEvents() => wifiController.stream;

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
    bgServiceCalls.add(
      (active: active, highPower: highPower, statusText: statusText),
    );
  }

  void close() {
    wifiController.close();
    sourceHintsController.close();
  }
}

Map<String, dynamic> _activeOutgoingContractJson({
  required String contractId,
  required String targetDeviceId,
}) {
  return normalizeTestContractJson({
    'contract_id': contractId,
    'revision': 1,
    'source_device_id': 'dev_me',
    'target_device_id': targetDeviceId,
    'state': 'active',
    'document_json': jsonEncode({
      'schema_version': 2,
      'protocol_version': 1,
      'contract_id': contractId,
      'revision': 1,
      'source_device_id': 'dev_me',
      'target_device_id': targetDeviceId,
      'source_mappings': [
        {
          'mapping_id': 'map_1',
          'label': 'Camera',
          'selection_start_mode': 'include_existing',
          'rename_policy': 'rename_existing',
          'include_extensions': <String>[],
          'offered_metadata_fields': ['fs.mtime'],
        },
      ],
      'target_terms': <String, dynamic>{},
    }),
  });
}

void main() {
  test(
    'AppController reacts in-place to TransferProgress, ContractSyncStateChanged, PeerReachabilityChanged, MigrationProgress, SyncFeedUpdated, PowerRequirementChanged, and ResyncRequired',
    () async {
      final platformIo = _ReactiveTestPlatformIo();
      addTearDown(platformIo.close);

      const safUri =
          'content://com.android.externalstorage.documents/tree/primary%3ADCIM';
      final backend = FakeOrcsyncBackend(
        peers: [
          normalizeTestPeerJson({
            'device_id': 'dev_desktop',
            'display_name': 'Linux Workstation',
            'cert_fingerprint_blake3': 'b' * 64,
            'endpoint_addr': '192.168.1.40:49210',
            'revoked': false,
          }),
        ],
        collections: [
          normalizeTestCollectionJson({
            'collection_id': 'col_cam',
            'label': 'Camera',
            'adapter_kind': 'android_saf',
            'local_path': safUri,
          }),
        ],
        contracts: [
          _activeOutgoingContractJson(
            contractId: 'ctr_cam',
            targetDeviceId: 'dev_desktop',
          ),
        ],
        bindingsByContract: {
          'ctr_cam': {
            'status': 'contract_bindings',
            'source_bindings': {'map_1': 'col_cam'},
            'target_endpoints': <String, dynamic>{},
          },
        },
      );

      final controller = AppController(
        backend: backend,
        platformIo: platformIo,
        enablePeriodicRefresh: true,
        wifiSettleDelay: Duration.zero,
      );
      await controller.initialize();
      addTearDown(controller.dispose);
      await Future<void>.delayed(const Duration(milliseconds: 30));

      // Active outgoing SAF URI is registered automatically with SourceChangeObserver.
      expect(platformIo.watchedSafUrisCalls, isNotEmpty);
      expect(platformIo.watchedSafUrisCalls.last, equals([safUri]));

      // 1. TransferProgress updates activeTransfersByContractKey in-place.
      backend.emitEvent(
        const CoreEventPayloadTransferProgressDto(
          transfers: [
            ActiveTransferSnapshotDto(
              contractId: 'ctr_cam',
              contractRevision: 1,
              peerDeviceId: 'dev_desktop',
              direction: 'uploading',
              phase: 'transferring',
              batchFilesTotal: 10,
              batchFilesDone: 3,
              batchBytesTotal: 10000,
              batchBytesTransferred: 3000,
              currentFileName: 'IMG_0003.jpg',
              currentFileBytesTransferred: 500,
              currentFileByteLen: 1000,
              bytesPerSec: 1200,
              startedAt: '2026-12-25T10:00:00Z',
              updatedAt: '2026-12-25T10:00:05Z',
            ),
          ],
        ),
      );
      await Future<void>.delayed(const Duration(milliseconds: 20));
      expect(controller.activeTransfersByContractKey['ctr_cam:1']?.batchFilesDone, 3);
      expect(
        controller.activeTransfersByContractKey['ctr_cam:1']?.currentFileName,
        'IMG_0003.jpg',
      );

      // 2. ContractSyncStateChanged updates syncingContractKeys & status text, then clears on Completed.
      backend.emitEvent(
        const CoreEventPayloadContractSyncStateChangedDto(
          contractId: 'ctr_cam',
          revision: 1,
          phase: SyncRunPhaseDto.uploading,
          statusText: 'Uploading batch 1…',
        ),
      );
      await Future<void>.delayed(const Duration(milliseconds: 20));
      expect(controller.syncingContractKeys, contains('ctr_cam:1'));
      expect(controller.syncStatusByContractKey['ctr_cam:1'], 'Uploading batch 1…');

      backend.emitEvent(
        const CoreEventPayloadContractSyncStateChangedDto(
          contractId: 'ctr_cam',
          revision: 1,
          phase: SyncRunPhaseDto.completed,
          statusText: 'Up to date',
        ),
      );
      await Future<void>.delayed(const Duration(milliseconds: 20));
      expect(controller.syncingContractKeys, isNot(contains('ctr_cam:1')));

      // 3. PeerReachabilityChanged transitions OnlineWifi -> DirectLink -> Offline without flickering on Unknown.
      backend.emitEvent(
        const CoreEventPayloadPeerReachabilityChangedDto(
          peerDeviceId: 'dev_desktop',
          reachability: PeerReachabilityStateDto.onlineWifi,
          endpointAddr: '192.168.1.40:49210',
        ),
      );
      await Future<void>.delayed(const Duration(milliseconds: 20));
      expect(
        controller.peerReachabilityByDeviceId('dev_desktop')?.state,
        PeerReachabilityState.onlineWifi,
      );

      backend.emitEvent(
        const CoreEventPayloadPeerReachabilityChangedDto(
          peerDeviceId: 'dev_desktop',
          reachability: PeerReachabilityStateDto.unknown,
        ),
      );
      await Future<void>.delayed(const Duration(milliseconds: 20));
      expect(
        controller.peerReachabilityByDeviceId('dev_desktop')?.state,
        PeerReachabilityState.onlineWifi,
      );

      backend.emitEvent(
        const CoreEventPayloadPeerReachabilityChangedDto(
          peerDeviceId: 'dev_desktop',
          reachability: PeerReachabilityStateDto.offline,
        ),
      );
      await Future<void>.delayed(const Duration(milliseconds: 20));
      expect(
        controller.peerReachabilityByDeviceId('dev_desktop')?.state,
        PeerReachabilityState.offline,
      );

      // 4. MigrationProgress updates migrationStatusByContractId & raises highPower.
      platformIo.bgServiceCalls.clear();
      backend.emitEvent(
        const CoreEventPayloadMigrationProgressDto(
          contractId: 'ctr_cam',
          summary: ContractMigrationStatusSummaryDto(
            contractId: 'ctr_cam',
            syncState: 'migrating',
            job: MigrationJobSummaryDto(
              jobId: 'mig_1',
              contractId: 'ctr_cam',
              targetPolicySeq: 2,
              targetDestinationRoot: safUri,
              status: MigrationJobStatusDto.migrating,
              totalEntries: 20,
              alreadyInPlaceCount: 0,
              movableCount: 20,
              movedCount: 7,
              missingCount: 0,
              conflictCount: 0,
              unroutableCount: 0,
              failedCount: 0,
              acknowledgedCount: 0,
              bytesTotal: 2000,
              bytesMigrated: 700,
              startedAt: '2026-12-25T10:00:00Z',
              updatedAt: '2026-12-25T10:00:05Z',
            ),
          ),
        ),
      );
      await Future<void>.delayed(const Duration(milliseconds: 20));
      expect(controller.migrationStatusByContractId['ctr_cam']?.job?.movedCount, 7);
      expect(platformIo.bgServiceCalls.last.highPower, isTrue);

      // 5. SyncFeedUpdated updates attention badge immediately.
      backend.emitEvent(
        const CoreEventPayloadSyncFeedUpdatedDto(
          latestSeq: 99,
          openAttentionCount: 3,
        ),
      );
      await Future<void>.delayed(const Duration(milliseconds: 20));
      expect(controller.openFeedAttentionCount, 3);

      // 6. ResyncRequired triggers a fresh local state reload.
      backend.sentCommands.clear();
      backend.emitEvent(
        const CoreEventPayloadResyncRequiredDto(reason: 'ipc_reconnected'),
      );
      await Future<void>.delayed(const Duration(milliseconds: 30));
      expect(
        backend.sentCommands.any((c) => c['cmd'] == 'get_diagnostics'),
        isTrue,
      );

      // 7. Android SourceChangeObserver hint forwards notify_source_hint to core.
      backend.sentCommands.clear();
      platformIo.sourceHintsController.add(safUri);
      await Future<void>.delayed(const Duration(milliseconds: 30));
      expect(
        backend.sentCommands.any(
          (c) => c['cmd'] == 'notify_source_hint' && c['tree_uri'] == safUri,
        ),
        isTrue,
      );

      // 8. Disabling auto-sync delegates to update_scheduler_config and unregisters
      //    background ContentObservers when app is backgrounded.
      backend.sentCommands.clear();
      await controller.setAutoSyncEnabled(false);
      expect(
        backend.sentCommands.any(
          (c) =>
              c['cmd'] == 'update_scheduler_config' &&
              (c['config'] as Map)['auto_sync_enabled'] == false,
        ),
        isTrue,
      );
      controller.setAppForeground(false);
      await Future<void>.delayed(const Duration(milliseconds: 20));
      expect(platformIo.watchedSafUrisCalls.last, isEmpty);
    },
  );
}
