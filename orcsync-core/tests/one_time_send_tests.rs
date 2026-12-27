//! End-to-end tests for one-time contracts / one-time file sends (v0.5.0).

mod common;

use common::{exec_cmd, keep_folders_rule, setup_agent};
use orcsync_core::domain::{ContractState, SyncFeedFilter};
use orcsync_core::identity::PairingOffer;
use orcsync_core::management::{ManagementRequest, ManagementResponse, OrcsyncAgent};
use orcsync_core::observation::ScanAndCaptureOptions;
use orcsync_core::platform::{CancellationFlag, PinnedSourceFileInput};
use orcsync_core::transfer::PeerTargetServer;
use std::net::SocketAddr;
use std::sync::Arc;
use tempfile::tempdir;

async fn spawn_peer_server(agent: &Arc<OrcsyncAgent>, cancel: &CancellationFlag) -> SocketAddr {
    let id = agent.current_identity().await;
    let server = PeerTargetServer::new(
        id.metadata.device_id.clone(),
        agent.store().clone(),
        agent.identity_manager().clone(),
        agent.archive_manager().clone(),
        1024,
    )
    .with_active_transfers(agent.active_transfers().clone())
    .with_pairing_sessions(agent.pairing_sessions().clone())
    .with_migration_coordinator(agent.migration_coordinator().clone())
    .with_transfer_engine(agent.transfer_engine().clone())
    .with_shared_identity(agent.shared_identity())
    .with_event_hub(agent.event_hub().clone())
    .with_reachability_tracker(agent.scheduler_state().reachability().clone())
    .with_scheduler_state(agent.scheduler_state().clone());
    let bind: SocketAddr = "127.0.0.1:0".parse().unwrap();
    let (bound, _h) = server.spawn_listener(&id, bind, cancel.clone()).await.unwrap();
    bound
}

async fn pair_mutually(
    agent_a: &Arc<OrcsyncAgent>,
    tok_a: &str,
    addr_a: Option<String>,
    agent_b: &Arc<OrcsyncAgent>,
    tok_b: &str,
    addr_b: Option<String>,
) {
    let id_a = agent_a.current_identity().await;
    let id_b = agent_b.current_identity().await;
    assert!(matches!(
        exec_cmd(
            agent_a,
            tok_a,
            ManagementRequest::ApprovePeerPairing {
                offer: PairingOffer {
                    device_id: id_b.metadata.device_id.clone(),
                    display_name: id_b.metadata.display_name.clone(),
                    cert_pem: id_b.cert_pem.clone(),
                    cert_fingerprint_blake3: id_b.metadata.cert_fingerprint_blake3.clone(),
                    endpoint_addr: addr_b,
                },
                expected_fingerprint_blake3: id_b.metadata.cert_fingerprint_blake3.clone(),
            },
        )
        .await,
        ManagementResponse::PeerPaired(_)
    ));
    assert!(matches!(
        exec_cmd(
            agent_b,
            tok_b,
            ManagementRequest::ApprovePeerPairing {
                offer: PairingOffer {
                    device_id: id_a.metadata.device_id.clone(),
                    display_name: id_a.metadata.display_name.clone(),
                    cert_pem: id_a.cert_pem.clone(),
                    cert_fingerprint_blake3: id_a.metadata.cert_fingerprint_blake3.clone(),
                    endpoint_addr: addr_a,
                },
                expected_fingerprint_blake3: id_a.metadata.cert_fingerprint_blake3.clone(),
            },
        )
        .await,
        ManagementResponse::PeerPaired(_)
    ));
}

#[tokio::test]
async fn one_time_send_end_to_end_completes_on_both_peers_and_hides_from_folders() {
    let dir_a = tempdir().unwrap();
    let dir_b = tempdir().unwrap();
    let (agent_a, _, tok_a) = setup_agent(dir_a.path(), "Sender Laptop").await;
    let (agent_b, _, tok_b) = setup_agent(dir_b.path(), "Receiver Phone").await;

    let cancel = CancellationFlag::new();
    let addr_a = spawn_peer_server(&agent_a, &cancel).await;
    let addr_b = spawn_peer_server(&agent_b, &cancel).await;
    pair_mutually(
        &agent_a,
        &tok_a,
        Some(addr_a.to_string()),
        &agent_b,
        &tok_b,
        Some(addr_b.to_string()),
    )
    .await;

    // Prepare 3 source files, including duplicate basenames in two different dirs.
    let src_dir_1 = dir_a.path().join("src1");
    let src_dir_2 = dir_a.path().join("src2");
    tokio::fs::create_dir_all(&src_dir_1).await.unwrap();
    tokio::fs::create_dir_all(&src_dir_2).await.unwrap();
    let f1 = src_dir_1.join("report.pdf");
    let f2 = src_dir_2.join("report.pdf");
    let f3 = src_dir_1.join("slides.txt");
    let bytes_1 = b"first report pdf payload";
    let bytes_2 = b"second report pdf payload with different length";
    let bytes_3 = b"demo slides content";
    tokio::fs::write(&f1, bytes_1).await.unwrap();
    tokio::fs::write(&f2, bytes_2).await.unwrap();
    tokio::fs::write(&f3, bytes_3).await.unwrap();
    let expected_total_bytes = (bytes_1.len() + bytes_2.len() + bytes_3.len()) as u64;

    let id_b = agent_b.current_identity().await;
    let proposed = match exec_cmd(
        &agent_a,
        &tok_a,
        ManagementRequest::ProposeOneTimeSend {
            contract_id: None,
            target_device_id: id_b.metadata.device_id.clone(),
            label: "Demo Packet".to_string(),
            files: vec![
                PinnedSourceFileInput {
                    source_uri_or_path: f1.to_string_lossy().to_string(),
                    display_name: Some("report.pdf".to_string()),
                },
                PinnedSourceFileInput {
                    source_uri_or_path: f2.to_string_lossy().to_string(),
                    display_name: Some("report.pdf".to_string()),
                },
                PinnedSourceFileInput {
                    source_uri_or_path: f3.to_string_lossy().to_string(),
                    display_name: Some("slides.txt".to_string()),
                },
            ],
            expires_at: None,
        },
    )
    .await
    {
        ManagementResponse::Contract(c) => c,
        other => panic!("expected Contract response, got {other:?}"),
    };
    assert!(proposed.one_time);
    assert_eq!(proposed.one_time_file_count, Some(3));
    assert_eq!(proposed.one_time_total_bytes, Some(expected_total_bytes));
    assert_eq!(proposed.state, ContractState::Proposed);

    // Submit proposal over pinned mTLS to receiver.
    assert!(matches!(
        exec_cmd(
            &agent_a,
            &tok_a,
            ManagementRequest::SubmitProposalToPeer {
                contract_id: proposed.contract_id.clone(),
            },
        )
        .await,
        ManagementResponse::Contract(_)
    ));

    // Receiver has the one-time proposal & incoming Sync Feed event marked one_time=true.
    let recv_contract = agent_b
        .store()
        .get_contract(&proposed.contract_id)
        .await
        .unwrap()
        .expect("receiver must store one-time proposal");
    assert!(recv_contract.one_time);
    assert_eq!(recv_contract.one_time_file_count, Some(3));
    assert_eq!(recv_contract.one_time_total_bytes, Some(expected_total_bytes));

    let recv_feed_before = match exec_cmd(
        &agent_b,
        &tok_b,
        ManagementRequest::QuerySyncFeed {
            before_seq: None,
            limit: Some(20),
            filter: Some(SyncFeedFilter::All),
            peer_device_id: None,
            contract_id: Some(proposed.contract_id.clone()),
        },
    )
    .await
    {
        ManagementResponse::SyncFeedPage { items, .. } => items,
        other => panic!("expected SyncFeedPage, got {other:?}"),
    };
    let prop_event = recv_feed_before
        .iter()
        .find(|e| e.event_kind == "proposal_incoming")
        .expect("incoming one-time proposal event must be recorded");
    let prop_payload: serde_json::Value = serde_json::from_str(&prop_event.payload_json).unwrap();
    assert_eq!(prop_payload["one_time"], serde_json::json!(true));

    // Receiver 1-tap accepts into a dedicated destination folder.
    let dest_dir = dir_b.path().join("OneTimeDest");
    tokio::fs::create_dir_all(&dest_dir).await.unwrap();
    let approved = match exec_cmd(
        &agent_b,
        &tok_b,
        ManagementRequest::TargetApproveContract {
            contract_id: proposed.contract_id.clone(),
            destination_root: Some(dest_dir.to_string_lossy().to_string()),
            routing_rule: Some(keep_folders_rule()),
            preset_id: Some("preset_keep_folders".to_string()),
            // Even if a caller passes true, core forces layout preview sharing OFF for one-time contracts.
            share_layout_preview_with_sender: true,
            collision_policy: None,
            max_accepted_file_bytes: None,
        },
    )
    .await
    {
        ManagementResponse::Contract(c) => c,
        other => panic!("expected approved Contract, got {other:?}"),
    };
    assert_eq!(approved.state, ContractState::Active);
    let local_policy = agent_b
        .store()
        .get_contract_local_routing_policy(&proposed.contract_id)
        .await
        .unwrap()
        .expect("receiver local policy must exist");
    assert!(
        !local_policy.share_layout_preview_with_sender,
        "one-time contracts must force share_layout_preview_with_sender = false"
    );

    // Sender was notified immediately and is now Active, without any layout preview leaked.
    let sender_active = agent_a
        .store()
        .get_contract(&proposed.contract_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(sender_active.state, ContractState::Active);
    assert_eq!(sender_active.shared_layout_preview, None);

    // Scan & capture pinned collection on sender, then run remote ingestion.
    let (src_col_id, _) = agent_a
        .store()
        .get_contract_binding(&proposed.contract_id)
        .await
        .unwrap()
        .unwrap();
    let src_col_id = src_col_id.expect("pinned source collection must be bound");

    assert!(matches!(
        exec_cmd(
            &agent_a,
            &tok_a,
            ManagementRequest::RunScanAndCapture {
                collection_id: src_col_id.clone(),
                options: ScanAndCaptureOptions::default(),
            },
        )
        .await,
        ManagementResponse::ScanCompleted(_)
    ));

    let xfer = match exec_cmd(
        &agent_a,
        &tok_a,
        ManagementRequest::RunRemoteIngestion {
            target_addr: addr_b.to_string(),
            contract_id: proposed.contract_id.clone(),
        },
    )
    .await
    {
        ManagementResponse::TransferCompleted(summary) => summary,
        other => panic!("expected TransferCompleted, got {other:?}"),
    };
    assert_eq!(xfer.deliveries_committed, 3);

    // Both sender and receiver must auto-transition to Completed!
    let final_sender = agent_a
        .store()
        .get_contract(&proposed.contract_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(final_sender.state, ContractState::Completed);

    let final_receiver = agent_b
        .store()
        .get_contract(&proposed.contract_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(final_receiver.state, ContractState::Completed);

    // Verify all 3 files landed with deduplicated filenames and exact bytes.
    assert_eq!(
        tokio::fs::read(dest_dir.join("report.pdf")).await.unwrap(),
        bytes_1
    );
    assert_eq!(
        tokio::fs::read(dest_dir.join("report (2).pdf")).await.unwrap(),
        bytes_2
    );
    assert_eq!(
        tokio::fs::read(dest_dir.join("slides.txt")).await.unwrap(),
        bytes_3
    );

    // QueryReceivedDestinationSummaries must exclude one-time transfers (Folders stays clean).
    let dest_summaries = match exec_cmd(
        &agent_b,
        &tok_b,
        ManagementRequest::QueryReceivedDestinationSummaries,
    )
    .await
    {
        ManagementResponse::ReceivedDestinationSummaries { items } => items,
        other => panic!("expected ReceivedDestinationSummaries, got {other:?}"),
    };
    assert!(
        dest_summaries.is_empty(),
        "one-time transfer must not appear in ReceivedDestinationSummaries: {dest_summaries:?}"
    );

    // Receiver Sync Feed must include transfer_batch_received with one_time=true & destination_root.
    let recv_feed_after = match exec_cmd(
        &agent_b,
        &tok_b,
        ManagementRequest::QuerySyncFeed {
            before_seq: None,
            limit: Some(20),
            filter: Some(SyncFeedFilter::All),
            peer_device_id: None,
            contract_id: Some(proposed.contract_id.clone()),
        },
    )
    .await
    {
        ManagementResponse::SyncFeedPage { items, .. } => items,
        other => panic!("expected SyncFeedPage, got {other:?}"),
    };
    let batch_recv = recv_feed_after
        .iter()
        .find(|e| e.event_kind == "transfer_batch_received")
        .expect("transfer_batch_received feed item must exist");
    let recv_payload: serde_json::Value = serde_json::from_str(&batch_recv.payload_json).unwrap();
    assert_eq!(recv_payload["one_time"], serde_json::json!(true));
    assert_eq!(
        recv_payload["destination_root"].as_str(),
        Some(dest_dir.to_string_lossy().as_ref())
    );

    // Sender Sync Feed must include transfer_batch_sent with one_time=true.
    let send_feed = match exec_cmd(
        &agent_a,
        &tok_a,
        ManagementRequest::QuerySyncFeed {
            before_seq: None,
            limit: Some(20),
            filter: Some(SyncFeedFilter::All),
            peer_device_id: None,
            contract_id: Some(proposed.contract_id.clone()),
        },
    )
    .await
    {
        ManagementResponse::SyncFeedPage { items, .. } => items,
        other => panic!("expected SyncFeedPage, got {other:?}"),
    };
    let batch_sent = send_feed
        .iter()
        .find(|e| e.event_kind == "transfer_batch_sent")
        .expect("transfer_batch_sent feed item must exist");
    let sent_payload: serde_json::Value = serde_json::from_str(&batch_sent.payload_json).unwrap();
    assert_eq!(sent_payload["one_time"], serde_json::json!(true));

    // Completed contracts can be deleted cleanly without touching saved files on disk.
    assert!(matches!(
        exec_cmd(
            &agent_a,
            &tok_a,
            ManagementRequest::DeleteContract {
                contract_id: proposed.contract_id.clone(),
            },
        )
        .await,
        ManagementResponse::ContractDeleted { .. }
    ));
    assert!(matches!(
        exec_cmd(
            &agent_b,
            &tok_b,
            ManagementRequest::DeleteContract {
                contract_id: proposed.contract_id.clone(),
            },
        )
        .await,
        ManagementResponse::ContractDeleted { .. }
    ));
    assert!(dest_dir.join("report.pdf").exists());
    assert!(dest_dir.join("report (2).pdf").exists());
    assert!(dest_dir.join("slides.txt").exists());
    cancel.cancel();
}

#[tokio::test]
async fn one_time_pinned_collection_reloads_across_agent_restart() {
    let dir = tempdir().unwrap();
    let sample_file = dir.path().join("notes.md");
    tokio::fs::write(&sample_file, b"# Hello one-time restart")
        .await
        .unwrap();

    let (agent1, _, tok1) = setup_agent(dir.path(), "Restart Node").await;
    let fake_peer = orcsync_core::domain::DeviceId::generate();
    let proposed = match exec_cmd(
        &agent1,
        &tok1,
        ManagementRequest::ProposeOneTimeSend {
            contract_id: None,
            target_device_id: fake_peer,
            label: "Notes".to_string(),
            files: vec![PinnedSourceFileInput {
                source_uri_or_path: sample_file.to_string_lossy().to_string(),
                display_name: Some("notes.md".to_string()),
            }],
            expires_at: None,
        },
    )
    .await
    {
        ManagementResponse::Contract(c) => c,
        other => panic!("expected Contract, got {other:?}"),
    };
    let (col_id, _) = agent1
        .store()
        .get_contract_binding(&proposed.contract_id)
        .await
        .unwrap()
        .unwrap();
    let col_id = col_id.unwrap();
    drop(agent1);

    // Re-initialize agent on the same data_dir and verify pinned adapter reloads cleanly.
    let store2 = orcsync_core::persistence::PersistenceStore::open(&dir.path().join("orcsync.db"))
        .await
        .unwrap();
    let creds2 = Arc::new(orcsync_core::platform::MemoryCredentialStore::default());
    let target2 = Arc::new(
        orcsync_core::platform::LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            dir.path().join("archive"),
        ),
    );
    let agent2 = OrcsyncAgent::initialize(
        store2,
        creds2,
        target2,
        dir.path().join("spool"),
        None,
        "Restart Node",
    )
    .await
    .unwrap();
    let scan = match exec_cmd(
        &agent2,
        &tok1,
        ManagementRequest::RunScanAndCapture {
            collection_id: col_id,
            options: ScanAndCaptureOptions::default(),
        },
    )
    .await
    {
        ManagementResponse::ScanCompleted(s) => s,
        other => panic!("expected ScanCompleted after restart, got {other:?}"),
    };
    assert_eq!(scan.entries_enumerated, 1);
    assert_eq!(scan.versions_captured, 1);
}
