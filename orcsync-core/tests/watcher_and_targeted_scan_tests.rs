//! ADR-0008 Phase 4 integration tests: desktop OS filesystem watchers (`notify`),
//! targeted dirty-path scans, `FromActivation` baseline preservation, watch handle
//! lifecycle on pause/revoke, and multi-hop watcher relay with ADR-0006 provenance.

mod common;

use common::{exec_cmd, keep_folders_rule, setup_agent};
use orcsync_core::contracts::{
    ContractDocument, ReceivingCapabilityManifest, SourceMappingOffer, TargetMappingTerms,
    CURRENT_CONTRACT_SCHEMA_VERSION, CURRENT_PROTOCOL_VERSION,
};
use orcsync_core::domain::{
    CollectionId, ContractId, DeviceId, DurabilityGuarantee, MappingId, RenameHandlingPolicy,
    SchedulerConfig, SelectionStartMode, TargetNamingPolicy,
};
use orcsync_core::management::{ManagementRequest, ManagementResponse, OrcsyncAgent};
use orcsync_core::observation::ScanAndCaptureOptions;
use orcsync_core::platform::{CancellationFlag, LocalFilesystemSourceAdapter};
use orcsync_core::transfer::PeerTargetServer;
use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tempfile::tempdir;

async fn spawn_peer_server(
    agent: &Arc<OrcsyncAgent>,
    cancel: &CancellationFlag,
) -> String {
    let id = agent.current_identity().await;
    let server = PeerTargetServer::new(
        id.metadata.device_id.clone(),
        agent.store().clone(),
        agent.identity_manager().clone(),
        agent.archive_manager().clone(),
        ReceivingCapabilityManifest::default(),
        1024,
    )
    .with_active_transfers(agent.active_transfers().clone())
    .with_pairing_sessions(agent.pairing_sessions().clone())
    .with_migration_coordinator(agent.migration_coordinator().clone())
    .with_transfer_engine(agent.transfer_engine().clone())
    .with_shared_identity(agent.shared_identity())
    .with_event_hub(agent.event_hub().clone())
    .with_reachability_tracker(agent.scheduler_state().reachability().clone());
    let bind_addr: SocketAddr = "127.0.0.1:0".parse().unwrap();
    let (bound, _handle) = server
        .spawn_listener(&id, bind_addr, cancel.clone())
        .await
        .unwrap();
    bound.to_string()
}

async fn pair_and_activate_with_mode(
    agent_a: &Arc<OrcsyncAgent>,
    tok_a: &str,
    agent_b: &Arc<OrcsyncAgent>,
    tok_b: &str,
    addr_b: &str,
    src_dir: &Path,
    dst_dir: &Path,
    start_mode: SelectionStartMode,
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
            label: "WatchedFolder".to_string(),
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
            label: "WatchedFolder".to_string(),
            selection_start_mode: start_mode,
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
async fn os_watcher_syncs_burst_promptly_ignores_internal_and_detaches_on_pause() {
    let dir_a = tempdir().unwrap();
    let dir_b = tempdir().unwrap();
    let src_dir = dir_a.path().join("src");
    let dst_dir = dir_b.path().join("dst");
    tokio::fs::create_dir_all(&src_dir).await.unwrap();
    tokio::fs::create_dir_all(&dst_dir).await.unwrap();

    let (agent_a, _tgt_a, tok_a) = setup_agent(dir_a.path(), "Watcher Sender").await;
    let (agent_b, _tgt_b, tok_b) = setup_agent(dir_b.path(), "Watcher Receiver").await;

    let cancel_b = CancellationFlag::new();
    let addr_b = spawn_peer_server(&agent_b, &cancel_b).await;

    let (cid, col_id, _) = pair_and_activate_with_mode(
        &agent_a,
        &tok_a,
        &agent_b,
        &tok_b,
        &addr_b,
        &src_dir,
        &dst_dir,
        SelectionStartMode::IncludeExisting,
    )
    .await;

    // Set a 10-minute periodic interval so ONLY the OS watcher can deliver files within a few seconds.
    assert!(matches!(
        exec_cmd(
            &agent_a,
            &tok_a,
            ManagementRequest::UpdateSchedulerConfig {
                config: SchedulerConfig {
                    auto_sync_enabled: true,
                    full_reconcile_interval_secs: 600,
                    watcher_debounce_ms: 250,
                    allow_background_lan_discovery: false,
                },
            },
        )
        .await,
        ManagementResponse::SchedulerStatus { .. }
    ));

    let cancel_a = CancellationFlag::new();
    let _sched_a = agent_a.start_scheduler(cancel_a.clone());

    // Wait for watcher to attach.
    let attach_deadline = tokio::time::Instant::now() + Duration::from_secs(4);
    while tokio::time::Instant::now() < attach_deadline {
        if agent_a.watcher_manager().is_watching(&col_id) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(
        agent_a.watcher_manager().is_watching(&col_id),
        "OS watcher should attach to active outgoing collection"
    );

    // Diagnostics should report watcher_active_collections == 1.
    match exec_cmd(&agent_a, &tok_a, ManagementRequest::GetDiagnostics).await {
        ManagementResponse::Diagnostics(diag) => {
            assert_eq!(diag.watcher_active_collections, 1);
        }
        other => panic!("unexpected diagnostics: {other:?}"),
    }

    // Write internal staging/temp files that MUST be ignored by the watcher.
    let internal_dir = src_dir.join(".orcsync_internal");
    tokio::fs::create_dir_all(&internal_dir).await.unwrap();
    tokio::fs::write(internal_dir.join("recovery.json"), b"{}")
        .await
        .unwrap();
    tokio::fs::write(src_dir.join(".orcsync_tmp_partial"), b"tmp")
        .await
        .unwrap();

    // Write a burst of 20 real files; debounced watcher + targeted scan should sync all 20 promptly.
    for i in 0..20 {
        tokio::fs::write(
            src_dir.join(format!("burst_{i:02}.txt")),
            format!("payload-{i}"),
        )
        .await
        .unwrap();
    }

    let deadline = tokio::time::Instant::now() + Duration::from_secs(8);
    loop {
        let mut arrived = 0usize;
        for i in 0..20 {
            if tokio::fs::try_exists(dst_dir.join(format!("burst_{i:02}.txt")))
                .await
                .unwrap_or(false)
            {
                arrived += 1;
            }
        }
        if arrived == 20 {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "expected all 20 watcher-triggered files to arrive, only {arrived}/20 arrived"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    // Internal files must NEVER appear in receiver destination.
    assert!(
        !tokio::fs::try_exists(dst_dir.join(".orcsync_internal").join("recovery.json"))
            .await
            .unwrap_or(false)
    );
    assert!(
        !tokio::fs::try_exists(dst_dir.join(".orcsync_tmp_partial"))
            .await
            .unwrap_or(false)
    );

    // Pausing the contract must detach the OS watch handle.
    assert!(matches!(
        exec_cmd(
            &agent_a,
            &tok_a,
            ManagementRequest::PauseContract {
                contract_id: cid,
                revision: 1,
            },
        )
        .await,
        ManagementResponse::ContractRevision(_)
    ));

    let detach_deadline = tokio::time::Instant::now() + Duration::from_secs(4);
    while tokio::time::Instant::now() < detach_deadline {
        if !agent_a.watcher_manager().is_watching(&col_id) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(
        !agent_a.watcher_manager().is_watching(&col_id),
        "pausing contract must detach OS watcher handle"
    );
    assert_eq!(agent_a.watcher_manager().active_watch_count(), 0);

    cancel_a.cancel();
    cancel_b.cancel();
}

#[tokio::test]
async fn targeted_scan_respects_from_activation_baseline_and_captures_post_edits() {
    let dir_a = tempdir().unwrap();
    let dir_b = tempdir().unwrap();
    let src_dir = dir_a.path().join("src");
    let dst_dir = dir_b.path().join("dst");
    tokio::fs::create_dir_all(&src_dir).await.unwrap();
    tokio::fs::create_dir_all(&dst_dir).await.unwrap();

    // Create pre-existing file BEFORE activating a FromActivation contract.
    tokio::fs::write(src_dir.join("pre_existing.txt"), b"old-content-v1")
        .await
        .unwrap();

    let (agent_a, _tgt_a, tok_a) = setup_agent(dir_a.path(), "Baseline Sender").await;
    let (agent_b, _tgt_b, tok_b) = setup_agent(dir_b.path(), "Baseline Receiver").await;
    let cancel_b = CancellationFlag::new();
    let addr_b = spawn_peer_server(&agent_b, &cancel_b).await;

    let (cid, col_id, _) = pair_and_activate_with_mode(
        &agent_a,
        &tok_a,
        &agent_b,
        &tok_b,
        &addr_b,
        &src_dir,
        &dst_dir,
        SelectionStartMode::FromActivation,
    )
    .await;

    let adapter = LocalFilesystemSourceAdapter::new(&src_dir);
    let scan_cancel = CancellationFlag::new();
    let opts = ScanAndCaptureOptions {
        direct_stream_no_spool: true,
        ..Default::default()
    };

    // 1. Activation eagerly captured the FromActivation baseline for `pre_existing.txt`, so
    //    targeted scan stays targeted AND suppresses `pre_existing.txt` without capturing it.
    let first = agent_a
        .observation_engine()
        .run_targeted_scan_and_capture(
            &col_id,
            &adapter,
            &["pre_existing.txt".to_string()],
            &opts,
            &scan_cancel,
        )
        .await
        .unwrap();
    assert!(
        !first.escalated_to_full_scan,
        "already-captured FromActivation baseline should remain targeted"
    );
    assert_eq!(
        first.summary.versions_captured, 0,
        "pre_existing.txt must be suppressed by FromActivation baseline"
    );

    // 2. Writing a brand-new file triggers targeted scan WITHOUT full escalation.
    tokio::fs::write(src_dir.join("new_file.txt"), b"brand-new")
        .await
        .unwrap();
    let second = agent_a
        .observation_engine()
        .run_targeted_scan_and_capture(
            &col_id,
            &adapter,
            &["new_file.txt".to_string()],
            &opts,
            &scan_cancel,
        )
        .await
        .unwrap();
    assert!(!second.escalated_to_full_scan);
    assert_eq!(second.summary.newly_discovered, 1);
    assert_eq!(second.summary.versions_captured, 1);

    // 3. Modifying `pre_existing.txt` AFTER activation IS captured by targeted scan!
    tokio::fs::write(
        src_dir.join("pre_existing.txt"),
        b"modified-after-activation-v2",
    )
    .await
    .unwrap();
    let third = agent_a
        .observation_engine()
        .run_targeted_scan_and_capture(
            &col_id,
            &adapter,
            &["pre_existing.txt".to_string()],
            &opts,
            &scan_cancel,
        )
        .await
        .unwrap();
    assert!(!third.escalated_to_full_scan);
    assert_eq!(
        third.summary.newly_discovered + third.summary.modified_detected,
        1
    );
    assert_eq!(third.summary.versions_captured, 1);

    // 4. If a FromActivation baseline is still `pending` (e.g. folder temporarily offline at
    //    activation), targeted scan MUST escalate to a complete scan to capture it atomically.
    sqlx::query(
        "UPDATE contract_activation_baseline_state SET status = 'pending' WHERE contract_id = ?",
    )
    .bind(cid.as_str())
    .execute(agent_a.store().pool())
    .await
    .unwrap();
    let fourth = agent_a
        .observation_engine()
        .run_targeted_scan_and_capture(
            &col_id,
            &adapter,
            &["new_file.txt".to_string()],
            &opts,
            &scan_cancel,
        )
        .await
        .unwrap();
    assert!(
        fourth.escalated_to_full_scan,
        "pending FromActivation baseline must escalate targeted scan to complete scan"
    );

    cancel_b.cancel();
}

#[tokio::test]
async fn watcher_relays_a_to_b_to_c_promptly_with_provenance_hops() {
    let dir_a = tempdir().unwrap();
    let dir_b = tempdir().unwrap();
    let dir_c = tempdir().unwrap();
    let src_a = dir_a.path().join("src_a");
    let relay_b = dir_b.path().join("relay_b");
    let dst_c = dir_c.path().join("dst_c");
    tokio::fs::create_dir_all(&src_a).await.unwrap();
    tokio::fs::create_dir_all(&relay_b).await.unwrap();
    tokio::fs::create_dir_all(&dst_c).await.unwrap();

    let (agent_a, _ta, tok_a) = setup_agent(dir_a.path(), "Node A").await;
    let (agent_b, _tb, tok_b) = setup_agent(dir_b.path(), "Node B").await;
    let (agent_c, _tc, tok_c) = setup_agent(dir_c.path(), "Node C").await;

    let cancel_b_srv = CancellationFlag::new();
    let cancel_c_srv = CancellationFlag::new();
    let addr_b = spawn_peer_server(&agent_b, &cancel_b_srv).await;
    let addr_c = spawn_peer_server(&agent_c, &cancel_c_srv).await;

    // Pair A -> B (dest = relay_b) and B -> C (src = relay_b, dest = dst_c).
    let (_cid_ab, _col_a, _) = pair_and_activate_with_mode(
        &agent_a,
        &tok_a,
        &agent_b,
        &tok_b,
        &addr_b,
        &src_a,
        &relay_b,
        SelectionStartMode::IncludeExisting,
    )
    .await;
    let (_cid_bc, col_b, _) = pair_and_activate_with_mode(
        &agent_b,
        &tok_b,
        &agent_c,
        &tok_c,
        &addr_c,
        &relay_b,
        &dst_c,
        SelectionStartMode::IncludeExisting,
    )
    .await;

    // Configure long periodic interval + fast watcher debounce on both A and B.
    for (ag, tok) in [(&agent_a, &tok_a), (&agent_b, &tok_b)] {
        assert!(matches!(
            exec_cmd(
                ag,
                tok,
                ManagementRequest::UpdateSchedulerConfig {
                    config: SchedulerConfig {
                        auto_sync_enabled: true,
                        full_reconcile_interval_secs: 600,
                        watcher_debounce_ms: 250,
                        allow_background_lan_discovery: false,
                    },
                },
            )
            .await,
            ManagementResponse::SchedulerStatus { .. }
        ));
    }

    let cancel_sched_a = CancellationFlag::new();
    let cancel_sched_b = CancellationFlag::new();
    let _ha = agent_a.start_scheduler(cancel_sched_a.clone());
    let _hb = agent_b.start_scheduler(cancel_sched_b.clone());

    // Wait for B's watcher to attach to relay_b.
    let attach_deadline = tokio::time::Instant::now() + Duration::from_secs(4);
    while tokio::time::Instant::now() < attach_deadline {
        if agent_b.watcher_manager().is_watching(&col_b) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(agent_b.watcher_manager().is_watching(&col_b));

    // Drop a file on Node A -> watcher pushes to B -> B's watcher pushes to C!
    tokio::fs::write(src_a.join("relayed.txt"), b"a-to-b-to-c-via-watcher")
        .await
        .unwrap();

    let expected_c = dst_c.join("relayed.txt");
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while tokio::time::Instant::now() < deadline {
        if tokio::fs::try_exists(&expected_c).await.unwrap_or(false) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(
        tokio::fs::try_exists(&expected_c).await.unwrap_or(false),
        "expected relayed.txt to reach Node C via A->B->C OS watchers"
    );
    assert_eq!(
        tokio::fs::read(&expected_c).await.unwrap(),
        b"a-to-b-to-c-via-watcher"
    );

    // Verify provenance_hops recorded both A and B on Node C (ADR-0006 cycle prevention).
    let entries_c = agent_c.store().list_archive_entries().await.unwrap();
    let entry = entries_c
        .iter()
        .find(|e| e.routed_relative_path == "relayed.txt")
        .expect("relayed.txt entry on Node C");
    let id_a = agent_a.current_identity().await.metadata.device_id;
    let id_b = agent_b.current_identity().await.metadata.device_id;
    assert!(
        entry.provenance_hops.contains(&id_a) && entry.provenance_hops.contains(&id_b),
        "expected provenance_hops on Node C to include A and B, got {:?}",
        entry.provenance_hops
    );

    cancel_sched_a.cancel();
    cancel_sched_b.cancel();
    cancel_b_srv.cancel();
    cancel_c_srv.cancel();
}
