//! ADR-0008 Phase 3 integration tests: core-owned `SyncScheduler`, `SyncRunner` zero-work
//! short-circuit & RAII `PowerRequirementChanged`, verified-mTLS peer reachability, and backoff.

mod common;

use common::{exec_cmd, keep_folders_rule, setup_agent};
use orcsync_core::contracts::{
    ContractDocument, ReceivingCapabilityManifest, SourceMappingOffer, TargetMappingTerms,
    CURRENT_CONTRACT_SCHEMA_VERSION, CURRENT_PROTOCOL_VERSION,
};
use orcsync_core::domain::{
    CollectionId, ContractId, DeviceId, DurabilityGuarantee, MappingId, NetworkTransportKind,
    PeerReachabilityState, RenameHandlingPolicy, SchedulerConfig, SelectionStartMode,
    SyncRunPhase, TargetNamingPolicy,
};
use orcsync_core::management::{
    CoreEventPayload, ManagementRequest, ManagementResponse, OrcsyncAgent, SequencedManagementEvent,
};
use orcsync_core::platform::CancellationFlag;
use orcsync_core::scheduler::{SyncRunRequest, PEER_BACKOFF_STEPS_SECS};
use orcsync_core::transfer::PeerTargetServer;
use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tempfile::tempdir;

async fn pair_and_activate(
    agent_a: &Arc<OrcsyncAgent>,
    tok_a: &str,
    agent_b: &Arc<OrcsyncAgent>,
    tok_b: &str,
    addr_b: &str,
    src_dir: &Path,
    dst_dir: &Path,
) -> (ContractId, CollectionId, DeviceId) {
    let offer_v2 = match exec_cmd(
        agent_b,
        tok_b,
        ManagementRequest::StartPairingSessionV2 {
            endpoint_addr: Some(addr_b.to_string()),
            ttl_secs: Some(300),
        },
    )
    .await
    {
        ManagementResponse::PairingOfferV2(o) => o,
        other => panic!("StartPairingSessionV2: {other:?}"),
    };
    let req_id = match exec_cmd(
        agent_a,
        tok_a,
        ManagementRequest::InitiateQrPairingV2 { offer: offer_v2 },
    )
    .await
    {
        ManagementResponse::OutboundPairingInitiated { request_id, .. } => request_id,
        other => panic!("InitiateQrPairingV2: {other:?}"),
    };
    assert!(matches!(
        exec_cmd(
            agent_b,
            tok_b,
            ManagementRequest::ApprovePendingPairing {
                request_id: req_id.clone(),
            },
        )
        .await,
        ManagementResponse::PeerPaired(_)
    ));
    let id_b = agent_b.current_identity().await;
    assert!(matches!(
        exec_cmd(
            agent_a,
            tok_a,
            ManagementRequest::PollOutboundPairingV2 {
                endpoint_addr: addr_b.to_string(),
                expected_fingerprint_blake3: id_b.metadata.cert_fingerprint_blake3.clone(),
                request_id: req_id,
                peer_device_id: id_b.metadata.device_id.clone(),
                peer_display_name: id_b.metadata.display_name.clone(),
                peer_cert_pem: id_b.cert_pem.clone(),
                auto_trust_on_approved: true,
            },
        )
        .await,
        ManagementResponse::OutboundPairingStatus { .. }
    ));

    let col_id = match exec_cmd(
        agent_a,
        tok_a,
        ManagementRequest::RegisterLocalSourceCollection {
            label: "AutoSyncSrc".to_string(),
            path: src_dir.to_string_lossy().to_string(),
        },
    )
    .await
    {
        ManagementResponse::SourceCollectionRegistered(o) => o.collection_id,
        other => panic!("RegisterLocalSourceCollection: {other:?}"),
    };

    let cid = ContractId::generate();
    let mid = MappingId::new("map_1").unwrap();
    let proposal = ContractDocument {
        schema_version: CURRENT_CONTRACT_SCHEMA_VERSION,
        protocol_version: CURRENT_PROTOCOL_VERSION,
        contract_id: cid.clone(),
        revision: 1,
        source_device_id: agent_a.current_identity().await.metadata.device_id,
        target_device_id: id_b.metadata.device_id.clone(),
        expires_at: None,
        source_mappings: vec![SourceMappingOffer {
            mapping_id: mid.clone(),
            label: "AutoSyncSrc".to_string(),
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
            agent_a,
            tok_a,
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
            agent_a,
            tok_a,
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
            agent_b,
            tok_b,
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
            agent_a,
            tok_a,
            ManagementRequest::SyncAndConfirmContractWithPeer {
                contract_id: cid.clone(),
                revision: 1,
            },
        )
        .await,
        ManagementResponse::ContractRevision(_)
    ));

    (cid, col_id, id_b.metadata.device_id)
}

#[tokio::test]
async fn headless_scheduler_auto_syncs_and_short_circuits_when_clean() {
    let dir_a = tempdir().unwrap();
    let dir_b = tempdir().unwrap();
    let src_dir = dir_a.path().join("src");
    let dst_dir = dir_b.path().join("dst");
    tokio::fs::create_dir_all(&src_dir).await.unwrap();
    tokio::fs::create_dir_all(&dst_dir).await.unwrap();

    let (agent_a, _tgt_a, tok_a) = setup_agent(dir_a.path(), "Headless Sender").await;
    let (agent_b, _tgt_b, tok_b) = setup_agent(dir_b.path(), "Headless Receiver").await;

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
    .with_event_hub(agent_b.event_hub().clone())
    .with_reachability_tracker(agent_b.scheduler_state().reachability().clone());

    let bind_addr: SocketAddr = "127.0.0.1:0".parse().unwrap();
    let (bound_b, _handle_b) = server_b
        .spawn_listener(&id_b, bind_addr, cancel_b.clone())
        .await
        .unwrap();
    let addr_b = bound_b.to_string();

    let (cid, _col_id, peer_b_id) =
        pair_and_activate(&agent_a, &tok_a, &agent_b, &tok_b, &addr_b, &src_dir, &dst_dir).await;

    // Configure fast 1-second interval so autonomous headless scheduler picks up new files promptly.
    assert!(matches!(
        exec_cmd(
            &agent_a,
            &tok_a,
            ManagementRequest::UpdateSchedulerConfig {
                config: SchedulerConfig {
                    auto_sync_enabled: true,
                    full_reconcile_interval_secs: 1,
                    watcher_debounce_ms: 500,
                    allow_background_lan_discovery: false,
                },
            },
        )
        .await,
        ManagementResponse::SchedulerStatus { .. }
    ));

    let mut rx_a = agent_a.subscribe_events();
    let cancel_sched = CancellationFlag::new();
    let _sched_handle = agent_a.start_scheduler(cancel_sched.clone());

    // Drop a file in source folder WITHOUT invoking run_scan_and_capture or run_remote_ingestion!
    tokio::fs::write(src_dir.join("headless_note.txt"), b"synced-by-core-scheduler")
        .await
        .unwrap();

    // Wait up to 6 seconds for autonomous delivery to Node B.
    let expected_dst = dst_dir.join("headless_note.txt");
    let deadline = tokio::time::Instant::now() + Duration::from_secs(6);
    while tokio::time::Instant::now() < deadline {
        if tokio::fs::try_exists(&expected_dst).await.unwrap_or(false) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(
        tokio::fs::try_exists(&expected_dst).await.unwrap_or(false),
        "expected autonomous scheduler to deliver headless_note.txt to Node B"
    );
    assert_eq!(
        tokio::fs::read(&expected_dst).await.unwrap(),
        b"synced-by-core-scheduler"
    );

    // Give RAII drop guards a brief moment to emit final idle power & completed events.
    tokio::time::sleep(Duration::from_millis(100)).await;
    let mut events: Vec<SequencedManagementEvent> = Vec::new();
    while let Ok(ev) = rx_a.try_recv() {
        events.push(ev);
    }

    assert!(
        events.iter().any(|e| matches!(
            e.payload,
            Some(CoreEventPayload::PowerRequirementChanged {
                high_power: true,
                ..
            })
        )),
        "expected high_power=true during active mTLS upload"
    );
    assert!(
        events.iter().rev().any(|e| matches!(
            e.payload,
            Some(CoreEventPayload::PowerRequirementChanged {
                high_power: false,
                ..
            })
        )),
        "expected RAII guard to emit high_power=false after upload"
    );
    assert!(
        events.iter().any(|e| matches!(
            e.payload,
            Some(CoreEventPayload::ContractSyncStateChanged {
                phase: SyncRunPhase::Completed,
                ..
            })
        )),
        "expected ContractSyncStateChanged(Completed)"
    );

    // Verify GetSchedulerStatus reports Node B as OnlineWifi via verified mTLS.
    let status = exec_cmd(&agent_a, &tok_a, ManagementRequest::GetSchedulerStatus).await;
    match status {
        ManagementResponse::SchedulerStatus {
            peer_reachability, ..
        } => {
            let b_snap = peer_reachability
                .iter()
                .find(|p| p.peer_device_id == peer_b_id)
                .expect("Node B should be tracked in peer_reachability");
            assert_eq!(b_snap.reachability, PeerReachabilityState::OnlineWifi);
            assert_eq!(b_snap.consecutive_failures, 0);
        }
        other => panic!("unexpected GetSchedulerStatus: {other:?}"),
    }

    // Stop scheduler & shut down Node B's TCP server to prove zero-work short-circuit
    // does NOT open a TCP/mTLS connection or request high_power=true when clean.
    cancel_sched.cancel();
    cancel_b.cancel();
    tokio::time::sleep(Duration::from_millis(100)).await;

    let mut rx_clean = agent_a.subscribe_events();
    let run_cancel = CancellationFlag::new();
    let clean_res = agent_a
        .scheduler_state()
        .runner()
        .run_contract_sync(
            &agent_a,
            SyncRunRequest {
                contract_id: cid,
                revision: 1,
                is_background_auto_sync: true,
                dirty_paths: None,
            },
            &run_cancel,
        )
        .await
        .expect("zero-work sync must succeed without touching stopped peer")
        .expect("contract should not be in-flight");
    assert!(
        !clean_res.performed_remote_transfer,
        "zero-work sync must short-circuit before mTLS transfer"
    );

    let mut clean_events = Vec::new();
    while let Ok(ev) = rx_clean.try_recv() {
        clean_events.push(ev);
    }
    assert!(
        !clean_events.iter().any(|e| matches!(
            e.payload,
            Some(CoreEventPayload::PowerRequirementChanged {
                high_power: true,
                ..
            })
        )),
        "zero-work sync must NEVER request high_power=true"
    );
}

#[tokio::test]
async fn reachability_backoff_network_loss_and_trigger_sync_now() {
    let dir_a = tempdir().unwrap();
    let dir_b = tempdir().unwrap();
    let src_dir = dir_a.path().join("src");
    let dst_dir = dir_b.path().join("dst");
    tokio::fs::create_dir_all(&src_dir).await.unwrap();
    tokio::fs::create_dir_all(&dst_dir).await.unwrap();

    let (agent_a, _tgt_a, tok_a) = setup_agent(dir_a.path(), "Sender").await;
    let (agent_b, _tgt_b, tok_b) = setup_agent(dir_b.path(), "Receiver").await;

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
    .with_event_hub(agent_b.event_hub().clone())
    .with_reachability_tracker(agent_b.scheduler_state().reachability().clone());

    let bind_addr: SocketAddr = "127.0.0.1:0".parse().unwrap();
    let (bound_b, _handle_b) = server_b
        .spawn_listener(&id_b, bind_addr, cancel_b.clone())
        .await
        .unwrap();
    let addr_b = bound_b.to_string();

    let (cid, _col_id, peer_b_id) =
        pair_and_activate(&agent_a, &tok_a, &agent_b, &tok_b, &addr_b, &src_dir, &dst_dir).await;

    // 1. Exponential backoff ladder on consecutive failures.
    let tracker = agent_a.scheduler_state().reachability();
    for (idx, expected_secs) in PEER_BACKOFF_STEPS_SECS.iter().enumerate() {
        let delay = tracker.record_failure(&peer_b_id, false);
        assert_eq!(delay.as_secs(), *expected_secs, "step {idx}");
    }
    let snap = tracker.get_snapshot(&peer_b_id).unwrap();
    assert_eq!(snap.reachability, PeerReachabilityState::Offline);
    assert_eq!(snap.consecutive_failures, PEER_BACKOFF_STEPS_SECS.len() as u32);
    assert!(snap.next_retry_at.is_some());

    // 2. NotifyNetworkState { online: true } resets backoff immediately.
    assert!(matches!(
        exec_cmd(
            &agent_a,
            &tok_a,
            ManagementRequest::NotifyNetworkState {
                online: true,
                transport: NetworkTransportKind::Wifi,
            },
        )
        .await,
        ManagementResponse::SchedulerAcknowledged
    ));
    let reset_snap = tracker.get_snapshot(&peer_b_id).unwrap();
    assert_eq!(reset_snap.consecutive_failures, 0);
    assert!(reset_snap.next_retry_at.is_none());

    // 3. TriggerSyncNow with await_completion transfers file immediately and marks peer OnlineWifi.
    tokio::fs::write(src_dir.join("manual_trigger.txt"), b"manual-trigger-payload")
        .await
        .unwrap();
    assert!(matches!(
        exec_cmd(
            &agent_a,
            &tok_a,
            ManagementRequest::TriggerSyncNow {
                contract_id: cid,
                revision: 1,
                await_completion: true,
            },
        )
        .await,
        ManagementResponse::SyncTriggered {
            already_running: false,
            ..
        }
    ));
    assert_eq!(
        tokio::fs::read(dst_dir.join("manual_trigger.txt"))
            .await
            .unwrap(),
        b"manual-trigger-payload"
    );
    assert_eq!(
        tracker.get_snapshot(&peer_b_id).unwrap().reachability,
        PeerReachabilityState::OnlineWifi
    );

    // 4. NotifyNetworkState { online: false } marks online peer offline & emits high_power=false.
    let mut rx = agent_a.subscribe_events();
    assert!(matches!(
        exec_cmd(
            &agent_a,
            &tok_a,
            ManagementRequest::NotifyNetworkState {
                online: false,
                transport: NetworkTransportKind::None,
            },
        )
        .await,
        ManagementResponse::SchedulerAcknowledged
    ));
    assert_eq!(
        tracker.get_snapshot(&peer_b_id).unwrap().reachability,
        PeerReachabilityState::Offline
    );
    let mut net_events = Vec::new();
    while let Ok(ev) = rx.try_recv() {
        net_events.push(ev);
    }
    assert!(net_events.iter().any(|e| matches!(
        e.payload,
        Some(CoreEventPayload::PeerReachabilityChanged {
            reachability: PeerReachabilityState::Offline,
            ..
        })
    )));
    assert!(net_events.iter().any(|e| matches!(
        e.payload,
        Some(CoreEventPayload::PowerRequirementChanged {
            high_power: false,
            ..
        })
    )));

    cancel_b.cancel();
}

#[tokio::test]
async fn notify_source_hint_wakes_scheduler_for_media_store_and_path() {
    let dir_a = tempdir().unwrap();
    let dir_b = tempdir().unwrap();
    let src_dir = dir_a.path().join("src");
    let dst_dir = dir_b.path().join("dst");
    tokio::fs::create_dir_all(&src_dir).await.unwrap();
    tokio::fs::create_dir_all(&dst_dir).await.unwrap();

    let (agent_a, _tgt_a, tok_a) = setup_agent(dir_a.path(), "Android-like Sender").await;
    let (agent_b, _tgt_b, tok_b) = setup_agent(dir_b.path(), "Desktop Receiver").await;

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
    .with_event_hub(agent_b.event_hub().clone())
    .with_reachability_tracker(agent_b.scheduler_state().reachability().clone());
    let (bound_b, _hb) = server_b
        .spawn_listener(&id_b, "127.0.0.1:0".parse().unwrap(), cancel_b.clone())
        .await
        .unwrap();

    let (_cid, _col_id, _peer_b) = pair_and_activate(
        &agent_a,
        &tok_a,
        &agent_b,
        &tok_b,
        &bound_b.to_string(),
        &src_dir,
        &dst_dir,
    )
    .await;

    // Set a very long periodic reconcile interval so only NotifySourceHint can drive the sync.
    assert!(matches!(
        exec_cmd(
            &agent_a,
            &tok_a,
            ManagementRequest::UpdateSchedulerConfig {
                config: SchedulerConfig {
                    auto_sync_enabled: true,
                    full_reconcile_interval_secs: 3600,
                    watcher_debounce_ms: 200,
                    allow_background_lan_discovery: false,
                },
            },
        )
        .await,
        ManagementResponse::SchedulerStatus { .. }
    ));

    let cancel_sched = CancellationFlag::new();
    let _sched_handle = agent_a.start_scheduler(cancel_sched.clone());
    // Detach desktop watcher so we isolate the Android-style NotifySourceHint path.
    agent_a.watcher_manager().shutdown();

    tokio::fs::write(src_dir.join("camera_shot.jpg"), b"synthetic-photo-bytes")
        .await
        .unwrap();

    assert!(matches!(
        exec_cmd(
            &agent_a,
            &tok_a,
            ManagementRequest::NotifySourceHint {
                collection_id: None,
                tree_uri: Some("media_store".to_string()),
            },
        )
        .await,
        ManagementResponse::SchedulerAcknowledged
    ));

    let deadline = tokio::time::Instant::now() + Duration::from_secs(6);
    let mut synced = false;
    while tokio::time::Instant::now() < deadline {
        let entries = agent_b.store().list_archive_entries().await.unwrap();
        if entries
            .iter()
            .any(|e| e.source_relative_path == "camera_shot.jpg")
        {
            synced = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(
        synced,
        "NotifySourceHint('media_store') must wake scheduler and sync camera_shot.jpg promptly"
    );

    cancel_sched.cancel();
    cancel_b.cancel();
}
