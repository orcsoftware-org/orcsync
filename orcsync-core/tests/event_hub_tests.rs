//! ADR-0008 Phase 1 integration tests: typed `CoreEventPayload` bus, `ActiveTransferTracker`
//! throttling/lifecycle events, and `PeerTargetServer` inbound event producers.

mod common;

use common::{exec_cmd, keep_folders_rule, setup_agent};
use orcsync_core::contracts::{
    ContractDocument, ReceivingCapabilityManifest, SourceMappingOffer, TargetMappingTerms,
    CURRENT_CONTRACT_SCHEMA_VERSION, CURRENT_PROTOCOL_VERSION,
};
use orcsync_core::domain::{
    ContractId, DeviceId, DurabilityGuarantee, MappingId, PeerReachabilityState,
    RenameHandlingPolicy, SelectionStartMode, TargetNamingPolicy,
};
use orcsync_core::management::{
    CoreEventPayload, EventHub, ManagementRequest, ManagementResponse, SequencedManagementEvent,
};
use orcsync_core::observation::ScanAndCaptureOptions;
use orcsync_core::platform::CancellationFlag;
use orcsync_core::transfer::{ActiveTransferTracker, PeerTargetServer};
use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tempfile::tempdir;

#[tokio::test]
async fn active_transfer_tracker_emits_lifecycle_and_throttles_byte_updates() {
    let hub = Arc::new(EventHub::new());
    let mut rx = hub.subscribe();
    let tracker = Arc::new(ActiveTransferTracker::with_event_hub(Arc::clone(&hub)));

    let cid = ContractId::new("ctr_evt_1").unwrap();
    let peer = DeviceId::new("dev_peer_1").unwrap();
    {
        let guard = tracker.begin("uploading", cid.clone(), 1, peer, 2, 1024);
        guard.start_file("photo.jpg".to_string(), 512, 0);
        // Rapid burst of 20 byte updates within <1ms should be throttled (0 or 1 emit).
        for _ in 0..20 {
            guard.record_bytes(16);
        }
        guard.finish_file();
    } // Drop removes active transfer and emits empty snapshot immediately.

    let mut events = Vec::new();
    while let Ok(ev) = rx.try_recv() {
        events.push(ev);
    }

    assert!(
        events.len() <= 5 && events.len() >= 4,
        "expected 4-5 throttled transfer events, got {}",
        events.len()
    );
    assert!(matches!(
        events.first().and_then(|e| e.payload.as_ref()),
        Some(CoreEventPayload::TransferProgress { transfers }) if transfers.len() == 1
    ));
    assert!(matches!(
        events.last().and_then(|e| e.payload.as_ref()),
        Some(CoreEventPayload::TransferProgress { transfers }) if transfers.is_empty()
    ));
}

#[tokio::test]
async fn peer_target_server_emits_typed_events_for_pairing_proposals_and_transfers() {
    let dir_a = tempdir().unwrap();
    let dir_b = tempdir().unwrap();
    let src_dir = dir_a.path().join("src_photos");
    let dst_dir = dir_b.path().join("dst_photos");
    tokio::fs::create_dir_all(&src_dir).await.unwrap();
    tokio::fs::create_dir_all(&dst_dir).await.unwrap();
    tokio::fs::write(src_dir.join("hello.txt"), b"hello-orcsync-events")
        .await
        .unwrap();

    let (agent_a, _tgt_a, tok_a) = setup_agent(dir_a.path(), "Node A").await;
    let (agent_b, _tgt_b, tok_b) = setup_agent(dir_b.path(), "Node B").await;

    let mut rx_b = agent_b.subscribe_events();
    let cancel_b = CancellationFlag::new();
    let id_b = agent_b.current_identity().await;
    let server_b = PeerTargetServer::new(
        id_b.metadata.device_id.clone(),
        agent_b.store().clone(),
        agent_b.identity_manager().clone(),
        agent_b.archive_manager().clone(),
        ReceivingCapabilityManifest::default(),
        1024,
    )
    .with_active_transfers(agent_b.active_transfers().clone())
    .with_pairing_sessions(agent_b.pairing_sessions().clone())
    .with_migration_coordinator(agent_b.migration_coordinator().clone())
    .with_transfer_engine(agent_b.transfer_engine().clone())
    .with_shared_identity(agent_b.shared_identity())
    .with_event_hub(agent_b.event_hub().clone());

    let bind_addr: SocketAddr = "127.0.0.1:0".parse().unwrap();
    let (bound_b, _handle_b) = server_b
        .spawn_listener(&id_b, bind_addr, cancel_b.clone())
        .await
        .unwrap();
    let addr_b = bound_b.to_string();

    // 1. Pairing v2 QR flow triggers `PairingRequestsChanged` on Node B without polling.
    let offer_v2 = match exec_cmd(
        &agent_b,
        &tok_b,
        ManagementRequest::StartPairingSessionV2 {
            endpoint_addr: Some(addr_b.clone()),
            ttl_secs: Some(300),
        },
    )
    .await
    {
        ManagementResponse::PairingOfferV2(offer) => offer,
        other => panic!("unexpected StartPairingSessionV2: {other:?}"),
    };
    let req_id = match exec_cmd(
        &agent_a,
        &tok_a,
        ManagementRequest::InitiateQrPairingV2 { offer: offer_v2 },
    )
    .await
    {
        ManagementResponse::OutboundPairingInitiated { request_id, .. } => request_id,
        other => panic!("unexpected InitiateQrPairingV2: {other:?}"),
    };

    // Approve on B and trust B on A.
    let _ = exec_cmd(
        &agent_b,
        &tok_b,
        ManagementRequest::ApprovePendingPairing {
            request_id: req_id.clone(),
        },
    )
    .await;
    let id_b_meta = agent_b.current_identity().await;
    let _ = exec_cmd(
        &agent_a,
        &tok_a,
        ManagementRequest::PollOutboundPairingV2 {
            endpoint_addr: addr_b.clone(),
            expected_fingerprint_blake3: id_b_meta.metadata.cert_fingerprint_blake3.clone(),
            request_id: req_id,
            peer_device_id: id_b_meta.metadata.device_id.clone(),
            peer_display_name: id_b_meta.metadata.display_name.clone(),
            peer_cert_pem: id_b_meta.cert_pem.clone(),
            auto_trust_on_approved: true,
        },
    )
    .await;

    // 2. Register source collection on A, propose contract to B, approve on B, confirm on A, transfer.
    let col_id = match exec_cmd(
        &agent_a,
        &tok_a,
        ManagementRequest::RegisterLocalSourceCollection {
            label: "Photos".to_string(),
            path: src_dir.to_string_lossy().to_string(),
        },
    )
    .await
    {
        ManagementResponse::SourceCollectionRegistered(o) => o.collection_id,
        other => panic!("unexpected RegisterLocalSourceCollection: {other:?}"),
    };

    let cid = ContractId::generate();
    let mid = MappingId::new("map_1").unwrap();
    let proposal = ContractDocument {
        schema_version: CURRENT_CONTRACT_SCHEMA_VERSION,
        protocol_version: CURRENT_PROTOCOL_VERSION,
        contract_id: cid.clone(),
        revision: 1,
        source_device_id: agent_a.current_identity().await.metadata.device_id,
        target_device_id: id_b_meta.metadata.device_id.clone(),
        expires_at: None,
        source_mappings: vec![SourceMappingOffer {
            mapping_id: mid.clone(),
            label: "Photos".to_string(),
            selection_start_mode: SelectionStartMode::IncludeExisting,
            rename_policy: RenameHandlingPolicy::RenameExisting,
            include_extensions: Vec::new(),
            max_file_bytes: None,
            offered_metadata_fields: vec!["fs.mtime".to_string()],
        }],
        target_terms: BTreeMap::new(),
    };

    assert!(matches!(
        exec_cmd(
            &agent_a,
            &tok_a,
            ManagementRequest::ProposeContract {
                proposal: proposal.clone(),
                local_source_bindings: BTreeMap::from([(mid.clone(), col_id.clone())]),
            },
        )
        .await,
        ManagementResponse::ContractRevision(_)
    ));

    assert!(matches!(
        exec_cmd(
            &agent_a,
            &tok_a,
            ManagementRequest::SubmitProposalToPeer {
                contract_id: cid.clone(),
                revision: 1,
            },
        )
        .await,
        ManagementResponse::ContractRevision(_)
    ));

    let target_terms = BTreeMap::from([(
        mid.clone(),
        TargetMappingTerms {
            mapping_id: mid.clone(),
            routing_rule: None,
            naming_policy: TargetNamingPolicy::default(),
            required_guarantees: BTreeSet::from([DurabilityGuarantee::AtomicVisibility]),
            max_accepted_file_bytes: None,
        },
    )]);
    assert!(matches!(
        exec_cmd(
            &agent_b,
            &tok_b,
            ManagementRequest::TargetApproveContract {
                proposal,
                target_terms,
                local_target_endpoints: BTreeMap::from([(
                    mid.clone(),
                    dst_dir.to_string_lossy().to_string(),
                )]),
                local_routing_rules: BTreeMap::from([(mid.clone(), keep_folders_rule())]),
                preset_id: None,
                share_layout_preview_with_sender: false,
                collision_policy: None,
            },
        )
        .await,
        ManagementResponse::ContractRevision(_)
    ));

    assert!(matches!(
        exec_cmd(
            &agent_a,
            &tok_a,
            ManagementRequest::SyncAndConfirmContractWithPeer {
                contract_id: cid.clone(),
                revision: 1,
            },
        )
        .await,
        ManagementResponse::ContractRevision(_)
    ));

    assert!(matches!(
        exec_cmd(
            &agent_a,
            &tok_a,
            ManagementRequest::RunScanAndCapture {
                collection_id: col_id,
                options: ScanAndCaptureOptions::default(),
            },
        )
        .await,
        ManagementResponse::ScanCompleted(_)
    ));

    assert!(matches!(
        exec_cmd(
            &agent_a,
            &tok_a,
            ManagementRequest::RunRemoteIngestion {
                target_addr: addr_b,
                contract_id: cid.clone(),
                revision: 1,
            },
        )
        .await,
        ManagementResponse::TransferCompleted(_)
    ));

    // Drain events received on Node B (give peer task a brief moment to close & emit batch summary).
    tokio::time::sleep(Duration::from_millis(50)).await;
    let mut received: Vec<SequencedManagementEvent> = Vec::new();
    while let Ok(ev) = rx_b.try_recv() {
        received.push(ev);
    }

    let has_pairing = received.iter().any(|e| {
        matches!(
            e.payload,
            Some(CoreEventPayload::PairingRequestsChanged { pending_count: 1 })
        )
    });
    let has_reachability = received.iter().any(|e| {
        matches!(
            e.payload,
            Some(CoreEventPayload::PeerReachabilityChanged {
                reachability: PeerReachabilityState::OnlineWifi,
                ..
            })
        )
    });
    let has_proposal = received.iter().any(|e| {
        matches!(
            &e.payload,
            Some(CoreEventPayload::ContractsChanged { reason, .. }) if reason == "proposal_received"
        )
    });
    let has_received_files = received.iter().any(|e| {
        matches!(
            &e.payload,
            Some(CoreEventPayload::CollectionsChanged { reason, .. }) if reason == "received_files_updated"
        )
    });
    let has_feed_update = received
        .iter()
        .any(|e| matches!(e.payload, Some(CoreEventPayload::SyncFeedUpdated { .. })));

    assert!(has_pairing, "expected PairingRequestsChanged on Node B");
    assert!(
        has_reachability,
        "expected PeerReachabilityChanged(OnlineWifi) on Node B"
    );
    assert!(
        has_proposal,
        "expected ContractsChanged(proposal_received) on Node B"
    );
    assert!(
        has_received_files,
        "expected CollectionsChanged(received_files_updated) on Node B"
    );
    assert!(has_feed_update, "expected SyncFeedUpdated on Node B");

    cancel_b.cancel();
}
