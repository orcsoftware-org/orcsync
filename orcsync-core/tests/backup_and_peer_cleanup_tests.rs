mod common;

use common::{exec_cmd, keep_folders_rule, setup_agent};
use orcsync_core::contracts::{
    ContractDocument, ReceivingCapabilityManifest, SourceMappingOffer, TargetMappingTerms,
    CURRENT_CONTRACT_SCHEMA_VERSION, CURRENT_PROTOCOL_VERSION,
};
use orcsync_core::domain::{
    CollectionId, CollisionPolicy, ContractId, ContractState, DurabilityGuarantee, ErrorCode,
    MappingId, RenameHandlingPolicy, SelectionStartMode, TargetNamingPolicy,
};
use orcsync_core::management::{ManagementRequest, ManagementResponse, OrcsyncAgent};
use orcsync_core::observation::ScanAndCaptureOptions;
use orcsync_core::platform::CancellationFlag;
use orcsync_core::routing::RoutingRule;
use orcsync_core::transfer::PeerTargetServer;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;
use tempfile::TempDir;

async fn pair_agents(
    a: &Arc<OrcsyncAgent>,
    tok_a: &str,
    addr_a: std::net::SocketAddr,
    b: &Arc<OrcsyncAgent>,
    tok_b: &str,
    addr_b: std::net::SocketAddr,
) {
    let offer_a = match exec_cmd(
        a,
        tok_a,
        ManagementRequest::GetPairingOffer {
            endpoint_addr: Some(addr_a.to_string()),
        },
    )
    .await
    {
        ManagementResponse::PairingOffer(o) => o,
        other => panic!("Unexpected offer A: {other:?}"),
    };
    let offer_b = match exec_cmd(
        b,
        tok_b,
        ManagementRequest::GetPairingOffer {
            endpoint_addr: Some(addr_b.to_string()),
        },
    )
    .await
    {
        ManagementResponse::PairingOffer(o) => o,
        other => panic!("Unexpected offer B: {other:?}"),
    };
    assert!(matches!(
        exec_cmd(
            a,
            tok_a,
            ManagementRequest::ApprovePeerPairing {
                expected_fingerprint_blake3: offer_b.cert_fingerprint_blake3.clone(),
                offer: offer_b,
            },
        )
        .await,
        ManagementResponse::PeerPaired(_)
    ));
    assert!(matches!(
        exec_cmd(
            b,
            tok_b,
            ManagementRequest::ApprovePeerPairing {
                expected_fingerprint_blake3: offer_a.cert_fingerprint_blake3.clone(),
                offer: offer_a,
            },
        )
        .await,
        ManagementResponse::PeerPaired(_)
    ));
}

#[allow(clippy::too_many_arguments)]
async fn create_active_sync(
    sender: &Arc<OrcsyncAgent>,
    tok_s: &str,
    receiver: &Arc<OrcsyncAgent>,
    tok_r: &str,
    src_dir: &Path,
    dst_dir: &Path,
    label: &str,
    start_mode: SelectionStartMode,
    rule: RoutingRule,
    collision_policy: Option<CollisionPolicy>,
) -> (ContractId, CollectionId, MappingId) {
    let col_id = match exec_cmd(
        sender,
        tok_s,
        ManagementRequest::RegisterLocalSourceCollection {
            label: label.to_string(),
            path: src_dir.to_string_lossy().to_string(),
        },
    )
    .await
    {
        ManagementResponse::SourceCollectionRegistered(o) => o.collection_id,
        other => panic!("unexpected register collection: {other:?}"),
    };

    let cid = ContractId::generate();
    let mid = MappingId::new("map_main").unwrap();
    let proposal = ContractDocument {
        schema_version: CURRENT_CONTRACT_SCHEMA_VERSION,
        protocol_version: CURRENT_PROTOCOL_VERSION,
        contract_id: cid.clone(),
        revision: 1,
        source_device_id: sender.current_identity().await.metadata.device_id,
        target_device_id: receiver.current_identity().await.metadata.device_id,
        expires_at: None,
        source_mappings: vec![SourceMappingOffer {
            mapping_id: mid.clone(),
            label: label.to_string(),
            selection_start_mode: start_mode,
            rename_policy: RenameHandlingPolicy::CreateNewEntry,
            include_extensions: Vec::new(),
            max_file_bytes: None,
            offered_metadata_fields: vec!["fs.mtime".to_string()],
        }],
        target_terms: BTreeMap::new(),
    };

    assert!(matches!(
        exec_cmd(
            sender,
            tok_s,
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
            sender,
            tok_s,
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
            receiver,
            tok_r,
            ManagementRequest::TargetApproveContract {
                proposal,
                target_terms,
                local_target_endpoints: BTreeMap::from([(
                    mid.clone(),
                    dst_dir.to_string_lossy().to_string(),
                )]),
                local_routing_rules: BTreeMap::from([(mid.clone(), rule)]),
                preset_id: None,
                share_layout_preview_with_sender: false,
                collision_policy,
            },
        )
        .await,
        ManagementResponse::ContractRevision(_)
    ));

    let _ = exec_cmd(
        sender,
        tok_s,
        ManagementRequest::SyncAndConfirmContractWithPeer {
            contract_id: cid.clone(),
            revision: 1,
        },
    )
    .await;

    (cid, col_id, mid)
}

#[tokio::test]
async fn backup_export_import_restores_identity_peers_and_syncs_with_optional_history_and_encryption() {
    let dir_a = TempDir::new().unwrap();
    let dir_b = TempDir::new().unwrap();
    let dir_restored = TempDir::new().unwrap();
    let src_a = TempDir::new().unwrap();
    let src_b = TempDir::new().unwrap();
    let dst_a = TempDir::new().unwrap();
    let dst_b = TempDir::new().unwrap();

    tokio::fs::write(src_a.path().join("photo1.jpg"), b"img-a-1")
        .await
        .unwrap();
    tokio::fs::write(src_b.path().join("preexisting.txt"), b"old-b")
        .await
        .unwrap();

    let (agent_a, _, tok_a) = setup_agent(dir_a.path(), "Phone A").await;
    let (agent_b, _, tok_b) = setup_agent(dir_b.path(), "Desktop B").await;

    let cancel_a = CancellationFlag::new();
    let cancel_b = CancellationFlag::new();
    let srv_a = PeerTargetServer::new(
        agent_a.current_identity().await.metadata.device_id,
        agent_a.store().clone(),
        agent_a.identity_manager().clone(),
        agent_a.archive_manager().clone(),
        ReceivingCapabilityManifest::default(),
        1024 * 1024,
    )
    .with_shared_identity(agent_a.shared_identity());
    let (addr_a, _) = srv_a
        .spawn_listener(
            &agent_a.current_identity().await,
            "127.0.0.1:0".parse().unwrap(),
            cancel_a.clone(),
        )
        .await
        .unwrap();

    let srv_b = PeerTargetServer::new(
        agent_b.current_identity().await.metadata.device_id,
        agent_b.store().clone(),
        agent_b.identity_manager().clone(),
        agent_b.archive_manager().clone(),
        ReceivingCapabilityManifest::default(),
        1024 * 1024,
    )
    .with_shared_identity(agent_b.shared_identity());
    let (addr_b, _) = srv_b
        .spawn_listener(
            &agent_b.current_identity().await,
            "127.0.0.1:0".parse().unwrap(),
            cancel_b.clone(),
        )
        .await
        .unwrap();

    pair_agents(&agent_a, &tok_a, addr_a, &agent_b, &tok_b, addr_b).await;

    let id_a = agent_a.current_identity().await.metadata.device_id;
    let id_b = agent_b.current_identity().await.metadata.device_id;

    // Set custom alias on peer B and custom default destination on A
    let _ = exec_cmd(
        &agent_a,
        &tok_a,
        ManagementRequest::SetPeerAlias {
            peer_device_id: id_b.clone(),
            alias: Some("My Work PC".to_string()),
        },
    )
    .await;
    let _ = exec_cmd(
        &agent_a,
        &tok_a,
        ManagementRequest::SetDefaultDestinationRoot {
            destination_root: dst_a.path().to_string_lossy().to_string(),
        },
    )
    .await;

    // Active contract A -> B (IncludeExisting) + sync 1 file
    let (cid_ab, col_a, _) = create_active_sync(
        &agent_a,
        &tok_a,
        &agent_b,
        &tok_b,
        src_a.path(),
        dst_b.path(),
        "Camera",
        SelectionStartMode::IncludeExisting,
        keep_folders_rule(),
        Some(CollisionPolicy::AddTimestamp),
    )
    .await;
    let _ = exec_cmd(
        &agent_a,
        &tok_a,
        ManagementRequest::RunScanAndCapture {
            collection_id: col_a.clone(),
            options: ScanAndCaptureOptions::default(),
        },
    )
    .await;
    let tr = exec_cmd(
        &agent_a,
        &tok_a,
        ManagementRequest::RunRemoteIngestion {
            contract_id: cid_ab.clone(),
            revision: 1,
            target_addr: addr_b.to_string(),
        },
    )
    .await;
    assert!(matches!(
        tr,
        ManagementResponse::TransferCompleted(ref s) if s.deliveries_committed == 1
    ));

    // Active incoming contract B -> A (FromActivation) + custom alias
    let (cid_ba, col_b, _) = create_active_sync(
        &agent_b,
        &tok_b,
        &agent_a,
        &tok_a,
        src_b.path(),
        dst_a.path(),
        "Notes",
        SelectionStartMode::FromActivation,
        keep_folders_rule(),
        Some(CollisionPolicy::RenameAndReplace),
    )
    .await;
    let _ = exec_cmd(
        &agent_a,
        &tok_a,
        ManagementRequest::SetContractAlias {
            contract_id: cid_ba.clone(),
            alias: Some("PC Notes".to_string()),
        },
    )
    .await;

    // 1. Export WITHOUT history, unencrypted
    let (backup_no_hist, peers_cnt, contracts_cnt, hist_cnt) = match exec_cmd(
        &agent_a,
        &tok_a,
        ManagementRequest::ExportDatabaseBackup {
            include_history: false,
            passphrase: None,
            output_path: None,
        },
    )
    .await
    {
        ManagementResponse::DatabaseBackupExported {
            backup_json,
            trusted_peers_count,
            contracts_count,
            history_entries_count,
            encrypted,
            include_history,
            ..
        } => {
            assert!(!encrypted);
            assert!(!include_history);
            (
                backup_json,
                trusted_peers_count,
                contracts_count,
                history_entries_count,
            )
        }
        other => panic!("Expected DatabaseBackupExported, got {other:?}"),
    };
    assert_eq!(peers_cnt, 1);
    assert_eq!(contracts_cnt, 2);
    assert_eq!(hist_cnt, 0);

    // 2. Export WITH history + passphrase encryption to a file on disk
    let backup_file = dir_restored.path().join("backup.orcsync");
    match exec_cmd(
        &agent_a,
        &tok_a,
        ManagementRequest::ExportDatabaseBackup {
            include_history: true,
            passphrase: Some("hunter2-backup".to_string()),
            output_path: Some(backup_file.to_string_lossy().to_string()),
        },
    )
    .await
    {
        ManagementResponse::DatabaseBackupExported {
            backup_json,
            output_path,
            include_history,
            encrypted,
            history_entries_count,
            ..
        } => {
            assert!(backup_json.is_empty());
            assert!(output_path.is_some());
            assert!(include_history);
            assert!(encrypted);
            assert!(history_entries_count >= 1);
        }
        other => panic!("Expected DatabaseBackupExported, got {other:?}"),
    };
    assert!(backup_file.exists());

    // Stop original agent A listener so restored agent A' replaces it cleanly
    cancel_a.cancel();

    // 3. Spin up fresh agent A' (simulating reinstall / new device)
    let (agent_restored, _, tok_restored) =
        setup_agent(&dir_restored.path().join("node"), "Fresh Phone").await;
    let srv_restored = PeerTargetServer::new(
        agent_restored.current_identity().await.metadata.device_id,
        agent_restored.store().clone(),
        agent_restored.identity_manager().clone(),
        agent_restored.archive_manager().clone(),
        ReceivingCapabilityManifest::default(),
        1024 * 1024,
    )
    .with_shared_identity(agent_restored.shared_identity());
    let cancel_restored = CancellationFlag::new();
    let (addr_restored, _) = srv_restored
        .spawn_listener(
            &agent_restored.current_identity().await,
            "127.0.0.1:0".parse().unwrap(),
            cancel_restored.clone(),
        )
        .await
        .unwrap();

    // Wrong passphrase on encrypted backup fails cleanly without modifying fresh node
    let err_resp = exec_cmd(
        &agent_restored,
        &tok_restored,
        ManagementRequest::ImportDatabaseBackup {
            backup_json: None,
            input_path: Some(backup_file.to_string_lossy().to_string()),
            passphrase: Some("wrong-pass".to_string()),
        },
    )
    .await;
    assert!(matches!(
        err_resp,
        ManagementResponse::Error(ref e) if e.code == ErrorCode::Unauthorized
    ));

    // Import backup WITHOUT history
    match exec_cmd(
        &agent_restored,
        &tok_restored,
        ManagementRequest::ImportDatabaseBackup {
            backup_json: Some(backup_no_hist),
            input_path: None,
            passphrase: None,
        },
    )
    .await
    {
        ManagementResponse::DatabaseBackupImported {
            device_id,
            display_name,
            include_history,
            trusted_peers_count,
            contracts_count,
            history_entries_count,
        } => {
            assert_eq!(device_id, id_a);
            assert_eq!(display_name, "Phone A");
            assert!(!include_history);
            assert_eq!(trusted_peers_count, 1);
            assert_eq!(contracts_count, 2);
            assert_eq!(history_entries_count, 0);
        }
        other => panic!("Expected DatabaseBackupImported, got {other:?}"),
    }

    assert_eq!(
        agent_restored.current_identity().await.metadata.device_id,
        id_a
    );
    let peers =
        match exec_cmd(&agent_restored, &tok_restored, ManagementRequest::ListTrustedPeers).await {
            ManagementResponse::TrustedPeers { items } => items,
            other => panic!("Unexpected peers: {other:?}"),
        };
    assert_eq!(peers.len(), 1);
    assert_eq!(peers[0].local_alias.as_deref(), Some("My Work PC"));

    let deliveries_no_hist = agent_restored
        .store()
        .list_deliveries_for_contract(&cid_ab, 1)
        .await
        .unwrap();
    assert!(deliveries_no_hist.is_empty());

    // Update B's endpoint for A to the restored listener port and verify mTLS still works without re-pairing!
    let _ = exec_cmd(
        &agent_b,
        &tok_b,
        ManagementRequest::UpdatePeerEndpoint {
            peer_device_id: id_a.clone(),
            endpoint_addr: Some(addr_restored.to_string()),
        },
    )
    .await;
    tokio::fs::write(src_b.path().join("new_after_restore.txt"), b"new-b-file")
        .await
        .unwrap();
    let _ = exec_cmd(
        &agent_b,
        &tok_b,
        ManagementRequest::RunScanAndCapture {
            collection_id: col_b.clone(),
            options: ScanAndCaptureOptions::default(),
        },
    )
    .await;
    let tr_ba = exec_cmd(
        &agent_b,
        &tok_b,
        ManagementRequest::RunRemoteIngestion {
            contract_id: cid_ba.clone(),
            revision: 1,
            target_addr: addr_restored.to_string(),
        },
    )
    .await;
    assert!(
        matches!(tr_ba, ManagementResponse::TransferCompleted(ref s) if s.deliveries_committed == 1),
        "Expected B -> restored A' mTLS transfer to succeed without re-pairing, got {tr_ba:?}"
    );
    assert!(dst_a.path().join("new_after_restore.txt").exists());
    assert!(!dst_a.path().join("preexisting.txt").exists());

    // 4. Now import the encrypted backup WITH history via input_path
    match exec_cmd(
        &agent_restored,
        &tok_restored,
        ManagementRequest::ImportDatabaseBackup {
            backup_json: None,
            input_path: Some(backup_file.to_string_lossy().to_string()),
            passphrase: Some("hunter2-backup".to_string()),
        },
    )
    .await
    {
        ManagementResponse::DatabaseBackupImported {
            include_history,
            history_entries_count,
            ..
        } => {
            assert!(include_history);
            assert!(history_entries_count >= 1);
        }
        other => panic!("Expected encrypted import with history, got {other:?}"),
    }
    let deliveries_with_hist = agent_restored
        .store()
        .list_deliveries_for_contract(&cid_ab, 1)
        .await
        .unwrap();
    assert_eq!(deliveries_with_hist.len(), 1);

    cancel_restored.cancel();
    cancel_b.cancel();
}

#[tokio::test]
async fn delete_trusted_peer_removes_all_incoming_and_sending_syncs_and_preserves_saved_files() {
    let dir_a = TempDir::new().unwrap();
    let dir_b = TempDir::new().unwrap();
    let dir_c = TempDir::new().unwrap();
    let src_a = TempDir::new().unwrap();
    let src_b = TempDir::new().unwrap();
    let src_c = TempDir::new().unwrap();
    let dst_a = TempDir::new().unwrap();
    let dst_b = TempDir::new().unwrap();

    tokio::fs::write(src_b.path().join("from_b.txt"), b"hello-from-b")
        .await
        .unwrap();

    let (agent_a, _, tok_a) = setup_agent(dir_a.path(), "Device A").await;
    let (agent_b, _, tok_b) = setup_agent(dir_b.path(), "Device B").await;
    let (agent_c, _, tok_c) = setup_agent(dir_c.path(), "Device C").await;

    let cancel_a = CancellationFlag::new();
    let cancel_b = CancellationFlag::new();
    let cancel_c = CancellationFlag::new();

    let srv_a = PeerTargetServer::new(
        agent_a.current_identity().await.metadata.device_id,
        agent_a.store().clone(),
        agent_a.identity_manager().clone(),
        agent_a.archive_manager().clone(),
        ReceivingCapabilityManifest::default(),
        1024 * 1024,
    )
    .with_shared_identity(agent_a.shared_identity());
    let (addr_a, _) = srv_a
        .spawn_listener(
            &agent_a.current_identity().await,
            "127.0.0.1:0".parse().unwrap(),
            cancel_a.clone(),
        )
        .await
        .unwrap();

    let srv_b = PeerTargetServer::new(
        agent_b.current_identity().await.metadata.device_id,
        agent_b.store().clone(),
        agent_b.identity_manager().clone(),
        agent_b.archive_manager().clone(),
        ReceivingCapabilityManifest::default(),
        1024 * 1024,
    )
    .with_shared_identity(agent_b.shared_identity());
    let (addr_b, _) = srv_b
        .spawn_listener(
            &agent_b.current_identity().await,
            "127.0.0.1:0".parse().unwrap(),
            cancel_b.clone(),
        )
        .await
        .unwrap();

    let srv_c = PeerTargetServer::new(
        agent_c.current_identity().await.metadata.device_id,
        agent_c.store().clone(),
        agent_c.identity_manager().clone(),
        agent_c.archive_manager().clone(),
        ReceivingCapabilityManifest::default(),
        1024 * 1024,
    )
    .with_shared_identity(agent_c.shared_identity());
    let (addr_c, _) = srv_c
        .spawn_listener(
            &agent_c.current_identity().await,
            "127.0.0.1:0".parse().unwrap(),
            cancel_c.clone(),
        )
        .await
        .unwrap();

    pair_agents(&agent_a, &tok_a, addr_a, &agent_b, &tok_b, addr_b).await;
    pair_agents(&agent_a, &tok_a, addr_a, &agent_c, &tok_c, addr_c).await;

    let id_a = agent_a.current_identity().await.metadata.device_id;
    let id_b = agent_b.current_identity().await.metadata.device_id;
    let id_c = agent_c.current_identity().await.metadata.device_id;

    // 1. Incoming active sync B -> A (with a committed file saved on disk)
    let (cid_ba, col_b, _) = create_active_sync(
        &agent_b,
        &tok_b,
        &agent_a,
        &tok_a,
        src_b.path(),
        dst_a.path(),
        "B Docs",
        SelectionStartMode::IncludeExisting,
        keep_folders_rule(),
        None,
    )
    .await;
    let _ = exec_cmd(
        &agent_b,
        &tok_b,
        ManagementRequest::RunScanAndCapture {
            collection_id: col_b,
            options: ScanAndCaptureOptions::default(),
        },
    )
    .await;
    let tr = exec_cmd(
        &agent_b,
        &tok_b,
        ManagementRequest::RunRemoteIngestion {
            contract_id: cid_ba.clone(),
            revision: 1,
            target_addr: addr_a.to_string(),
        },
    )
    .await;
    assert!(matches!(
        tr,
        ManagementResponse::TransferCompleted(ref s) if s.deliveries_committed == 1
    ));
    assert!(dst_a.path().join("from_b.txt").exists());

    // 2. Sending active sync A -> B
    let (cid_ab, _, _) = create_active_sync(
        &agent_a,
        &tok_a,
        &agent_b,
        &tok_b,
        src_a.path(),
        dst_b.path(),
        "A Out",
        SelectionStartMode::IncludeExisting,
        keep_folders_rule(),
        None,
    )
    .await;

    // 3. Incoming proposal from C -> A (must remain untouched)
    let col_c = match exec_cmd(
        &agent_c,
        &tok_c,
        ManagementRequest::RegisterLocalSourceCollection {
            label: "C Keep".to_string(),
            path: src_c.path().to_string_lossy().to_string(),
        },
    )
    .await
    {
        ManagementResponse::SourceCollectionRegistered(c) => c.collection_id,
        other => panic!("{other:?}"),
    };
    let cid_ca = ContractId::generate();
    let mid_ca = MappingId::new("map_ca").unwrap();
    let doc_ca = ContractDocument {
        schema_version: CURRENT_CONTRACT_SCHEMA_VERSION,
        protocol_version: CURRENT_PROTOCOL_VERSION,
        contract_id: cid_ca.clone(),
        revision: 1,
        source_device_id: id_c,
        target_device_id: id_a,
        expires_at: None,
        source_mappings: vec![SourceMappingOffer {
            mapping_id: mid_ca.clone(),
            label: "C Keep".to_string(),
            selection_start_mode: SelectionStartMode::IncludeExisting,
            rename_policy: RenameHandlingPolicy::CreateNewEntry,
            include_extensions: Vec::new(),
            max_file_bytes: None,
            offered_metadata_fields: vec!["fs.mtime".to_string()],
        }],
        target_terms: BTreeMap::new(),
    };
    let _ = exec_cmd(
        &agent_c,
        &tok_c,
        ManagementRequest::ProposeContract {
            proposal: doc_ca,
            local_source_bindings: BTreeMap::from([(mid_ca, col_c)]),
        },
    )
    .await;
    let _ = exec_cmd(
        &agent_c,
        &tok_c,
        ManagementRequest::SubmitProposalToPeer {
            contract_id: cid_ca.clone(),
            revision: 1,
        },
    )
    .await;

    // Revoke B and delete B
    assert!(matches!(
        exec_cmd(
            &agent_a,
            &tok_a,
            ManagementRequest::RevokePeerTrust {
                peer_device_id: id_b.clone(),
            },
        )
        .await,
        ManagementResponse::PeerRevoked
    ));
    assert!(matches!(
        exec_cmd(
            &agent_a,
            &tok_a,
            ManagementRequest::DeleteTrustedPeer {
                peer_device_id: id_b.clone(),
            },
        )
        .await,
        ManagementResponse::PeerDeleted { .. }
    ));

    // Only C's contract remains on A; both B->A and A->B were deleted!
    let contracts_a = match exec_cmd(&agent_a, &tok_a, ManagementRequest::ListContracts).await {
        ManagementResponse::Contracts { items } => items,
        other => panic!("{other:?}"),
    };
    assert_eq!(contracts_a.len(), 1);
    assert_eq!(contracts_a[0].contract_id, cid_ca);

    let dest_summaries = match exec_cmd(
        &agent_a,
        &tok_a,
        ManagementRequest::QueryReceivedDestinationSummaries,
    )
    .await
    {
        ManagementResponse::ReceivedDestinationSummaries { items } => items,
        other => panic!("{other:?}"),
    };
    assert!(
        !dest_summaries.iter().any(|d| d.contract_id == cid_ba),
        "Deleted peer's incoming sync should not remain in Folders"
    );

    // Tombstones exist for both deleted contracts so reconciliation won't resurrect them
    let tombstones_b = agent_a
        .store()
        .list_contract_tombstones_for_peer(&id_b)
        .await
        .unwrap();
    let tomb_ids: Vec<ContractId> = tombstones_b.iter().map(|t| t.contract_id.clone()).collect();
    assert!(tomb_ids.contains(&cid_ba));
    assert!(tomb_ids.contains(&cid_ab));
    assert!(tombstones_b
        .iter()
        .all(|t| t.terminal_state == ContractState::Revoked));

    // Saved file on disk from B->A is NEVER deleted
    assert!(dst_a.path().join("from_b.txt").exists());
    assert_eq!(
        tokio::fs::read(dst_a.path().join("from_b.txt")).await.unwrap(),
        b"hello-from-b"
    );

    cancel_a.cancel();
    cancel_b.cancel();
    cancel_c.cancel();
}
