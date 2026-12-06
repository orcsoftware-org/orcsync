//! End-to-end integration tests for ADR-0006:
//! - D1: Receiver-local `CollisionPolicy` (`add_timestamp`, `rename_and_replace`, `replace`) + unrelated/locally-modified file safety guard
//! - D2: Core-backed `AcknowledgeMissingEntries` permanently clearing `Missing Files` state
//! - D3: Custom local peer aliases (`SetPeerAlias`) + `{peer_name}` routing + ADR-0002 historical migration
//! - D4: Two-layer sync-cycle prevention (setup-time same-peer overlap guard + cross-peer relay + runtime `provenance_hops` 3-hop loop-breaker + intentional re-send)
//! - D5: Persistent, batch-coalesced, cursor-paginated Sync Feed (`QuerySyncFeed`, `DismissFeedEvent`)

mod common;

use common::setup_agent;
use orcsync_core::contracts::{
    ContractDocument, ReceivingCapabilityManifest, SourceMappingOffer, TargetMappingTerms,
    CURRENT_CONTRACT_SCHEMA_VERSION, CURRENT_PROTOCOL_VERSION,
};
use orcsync_core::domain::{
    ArchiveEntryState, CollectionId, CollisionPolicy, ContractId, DeliveryState,
    DurabilityGuarantee, ErrorCode, MappingId, MissingMetadataPolicy, RenameHandlingPolicy,
    SelectionStartMode, SyncFeedActionState, SyncFeedFilter, SyncFeedSeverity,
    TargetNamingPolicy,
};
use orcsync_core::management::{
    AuthenticatedManagementEnvelope, ManagementRequest, ManagementResponse, OrcsyncAgent,
};
use orcsync_core::observation::ScanAndCaptureOptions;
use orcsync_core::platform::CancellationFlag;
use orcsync_core::routing::RoutingRule;
use orcsync_core::transfer::PeerTargetServer;
use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::sync::Arc;
use tempfile::TempDir;

async fn exec(
    agent: &Arc<OrcsyncAgent>,
    token: &str,
    request: ManagementRequest,
) -> ManagementResponse {
    agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: token.to_string(),
                request,
            },
            &CancellationFlag::new(),
        )
        .await
}

async fn boot_node(name: &str) -> (TempDir, Arc<OrcsyncAgent>, String, SocketAddr) {
    let dir = TempDir::new().unwrap();
    let (agent, _, tok) = setup_agent(dir.path(), name).await;
    let id = agent.current_identity().await;
    let server = PeerTargetServer::new(
        id.metadata.device_id.clone(),
        agent.store().clone(),
        agent.identity_manager().clone(),
        agent.archive_manager().clone(),
        ReceivingCapabilityManifest::default(),
        1024 * 1024,
    );
    let (addr, _handle) = server
        .spawn_listener(&id, "127.0.0.1:0".parse().unwrap(), CancellationFlag::new())
        .await
        .unwrap();
    agent.set_peer_bound_addr(addr).await;
    (dir, agent, tok, addr)
}

async fn pair_bidirectional(
    a: &Arc<OrcsyncAgent>,
    tok_a: &str,
    addr_a: SocketAddr,
    b: &Arc<OrcsyncAgent>,
    tok_b: &str,
    addr_b: SocketAddr,
) {
    let offer_a = match exec(
        a,
        tok_a,
        ManagementRequest::GetPairingOffer {
            endpoint_addr: Some(addr_a.to_string()),
        },
    )
    .await
    {
        ManagementResponse::PairingOffer(o) => o,
        other => panic!("unexpected offer_a: {other:?}"),
    };
    let offer_b = match exec(
        b,
        tok_b,
        ManagementRequest::GetPairingOffer {
            endpoint_addr: Some(addr_b.to_string()),
        },
    )
    .await
    {
        ManagementResponse::PairingOffer(o) => o,
        other => panic!("unexpected offer_b: {other:?}"),
    };
    let fp_b = offer_b.cert_fingerprint_blake3.clone();
    assert!(matches!(
        exec(
            a,
            tok_a,
            ManagementRequest::ApprovePeerPairing {
                offer: offer_b,
                expected_fingerprint_blake3: fp_b,
            },
        )
        .await,
        ManagementResponse::PeerPaired(_)
    ));
    let fp_a = offer_a.cert_fingerprint_blake3.clone();
    assert!(matches!(
        exec(
            b,
            tok_b,
            ManagementRequest::ApprovePeerPairing {
                offer: offer_a,
                expected_fingerprint_blake3: fp_a,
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
    src_dir: &std::path::Path,
    dst_dir: &std::path::Path,
    label: &str,
    start_mode: SelectionStartMode,
    rule: RoutingRule,
    collision_policy: Option<CollisionPolicy>,
) -> (ContractId, CollectionId, MappingId) {
    let col_id = match exec(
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
        exec(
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
        exec(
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
        exec(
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

    // Ensure sender is also active (handles auto-activation or explicit sync)
    let _ = exec(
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

async fn scan_and_send(
    sender: &Arc<OrcsyncAgent>,
    tok_s: &str,
    col_id: &CollectionId,
    cid: &ContractId,
) -> orcsync_core::transfer::TransferRunSummary {
    assert!(matches!(
        exec(
            sender,
            tok_s,
            ManagementRequest::RunScanAndCapture {
                collection_id: col_id.clone(),
                options: ScanAndCaptureOptions::default(),
            },
        )
        .await,
        ManagementResponse::ScanCompleted(_)
    ));
    match exec(
        sender,
        tok_s,
        ManagementRequest::RunRemoteIngestion {
            target_addr: String::new(),
            contract_id: cid.clone(),
            revision: 1,
        },
    )
    .await
    {
        ManagementResponse::TransferCompleted(s) => s,
        other => panic!("unexpected transfer response: {other:?}"),
    }
}

fn keep_folders_rule() -> RoutingRule {
    RoutingRule {
        template: "{rel_dir}/{filename}".to_string(),
        missing_metadata_policy: MissingMetadataPolicy::RouteToFallbackDir(
            "UNSORTED/{filename}".to_string(),
        ),
        ..RoutingRule::default()
    }
}

#[tokio::test]
async fn adr0006_d1_collision_policies_and_unrelated_file_safety_guard() {
    let (_d_s, sender, tok_s, addr_s) = boot_node("SenderColl").await;
    let (_d_r, receiver, tok_r, addr_r) = boot_node("RecvColl").await;
    pair_bidirectional(&sender, &tok_s, addr_s, &receiver, &tok_r, addr_r).await;

    // 1. AddTimestamp (default): v1 at note.txt, v2 at note_YYYYMMDDHHMMSS.txt (sortable, no __digest8)
    let src1 = TempDir::new().unwrap();
    let dst1 = TempDir::new().unwrap();
    let (cid1, col1, _) = create_active_sync(
        &sender,
        &tok_s,
        &receiver,
        &tok_r,
        src1.path(),
        dst1.path(),
        "AddTs",
        SelectionStartMode::IncludeExisting,
        keep_folders_rule(),
        Some(CollisionPolicy::AddTimestamp),
    )
    .await;

    std::fs::write(src1.path().join("note.txt"), b"version-1-content").unwrap();
    assert_eq!(scan_and_send(&sender, &tok_s, &col1, &cid1).await.deliveries_committed, 1);
    std::fs::write(src1.path().join("note.txt"), b"version-2-updated-content").unwrap();
    assert_eq!(scan_and_send(&sender, &tok_s, &col1, &cid1).await.deliveries_committed, 2);

    let entries1 = receiver
        .store()
        .list_active_archive_entries_for_contract(&cid1)
        .await
        .unwrap();
    assert_eq!(entries1.len(), 2);
    assert_eq!(entries1[0].routed_relative_path, "note.txt");
    assert!(
        entries1[1].routed_relative_path.starts_with("note_")
            && entries1[1].routed_relative_path.ends_with(".txt")
            && !entries1[1].routed_relative_path.contains("__"),
        "expected sortable timestamp suffix, got {}",
        entries1[1].routed_relative_path
    );
    assert_eq!(std::fs::read(dst1.path().join("note.txt")).unwrap(), b"version-1-content");
    assert_eq!(
        std::fs::read(dst1.path().join(&entries1[1].routed_relative_path)).unwrap(),
        b"version-2-updated-content"
    );

    // 2. RenameAndReplace: v1 archived with timestamp suffix, v2 sits at clean note.txt; both active
    let src2 = TempDir::new().unwrap();
    let dst2 = TempDir::new().unwrap();
    let (cid2, col2, _) = create_active_sync(
        &sender,
        &tok_s,
        &receiver,
        &tok_r,
        src2.path(),
        dst2.path(),
        "RenameRep",
        SelectionStartMode::IncludeExisting,
        keep_folders_rule(),
        Some(CollisionPolicy::RenameAndReplace),
    )
    .await;

    std::fs::write(src2.path().join("report.txt"), b"report-v1").unwrap();
    assert_eq!(scan_and_send(&sender, &tok_s, &col2, &cid2).await.deliveries_committed, 1);
    std::fs::write(src2.path().join("report.txt"), b"report-v2-latest").unwrap();
    assert_eq!(scan_and_send(&sender, &tok_s, &col2, &cid2).await.deliveries_committed, 2);

    let entries2 = receiver
        .store()
        .list_active_archive_entries_for_contract(&cid2)
        .await
        .unwrap();
    assert_eq!(entries2.len(), 2);
    assert_eq!(std::fs::read(dst2.path().join("report.txt")).unwrap(), b"report-v2-latest");
    let archived_v1 = entries2
        .iter()
        .find(|e| e.routed_relative_path != "report.txt")
        .expect("v1 should be archived under timestamped name");
    assert!(archived_v1.routed_relative_path.starts_with("report_"));
    assert_eq!(
        std::fs::read(dst2.path().join(&archived_v1.routed_relative_path)).unwrap(),
        b"report-v1"
    );

    // 3. Replace: v2 overwrites tracked v1 in place, marks v1 Superseded
    let src3 = TempDir::new().unwrap();
    let dst3 = TempDir::new().unwrap();
    let (cid3, col3, _) = create_active_sync(
        &sender,
        &tok_s,
        &receiver,
        &tok_r,
        src3.path(),
        dst3.path(),
        "Replace",
        SelectionStartMode::IncludeExisting,
        keep_folders_rule(),
        Some(CollisionPolicy::Replace),
    )
    .await;

    // Pre-place an UNTRACKED user file to test the safety guard!
    std::fs::write(dst3.path().join("untracked.txt"), b"my-precious-local-file").unwrap();

    std::fs::write(src3.path().join("doc.txt"), b"doc-v1").unwrap();
    std::fs::write(src3.path().join("untracked.txt"), b"incoming-same-name").unwrap();
    assert_eq!(scan_and_send(&sender, &tok_s, &col3, &cid3).await.deliveries_committed, 2);

    // Safety guard: untracked user file MUST NOT be overwritten even under CollisionPolicy::Replace!
    assert_eq!(
        std::fs::read(dst3.path().join("untracked.txt")).unwrap(),
        b"my-precious-local-file"
    );

    // Now update tracked doc.txt -> MUST replace in place and mark old row Superseded!
    std::fs::write(src3.path().join("doc.txt"), b"doc-v2-replaced").unwrap();
    assert_eq!(scan_and_send(&sender, &tok_s, &col3, &cid3).await.deliveries_committed, 3);
    assert_eq!(std::fs::read(dst3.path().join("doc.txt")).unwrap(), b"doc-v2-replaced");

    let all_entries3 = receiver
        .store()
        .list_archive_entries_for_contract(&cid3)
        .await
        .unwrap();
    let superseded: Vec<_> = all_entries3
        .iter()
        .filter(|e| e.entry_state == ArchiveEntryState::Superseded)
        .collect();
    assert_eq!(superseded.len(), 1);
    assert!(superseded[0].superseded_by_entry_id.is_some());

    // Locally editing doc.txt on receiver protects it from subsequent Replace overwrites!
    std::fs::write(dst3.path().join("doc.txt"), b"user-local-edit-on-receiver").unwrap();
    std::fs::write(src3.path().join("doc.txt"), b"doc-v3-from-sender").unwrap();
    assert_eq!(scan_and_send(&sender, &tok_s, &col3, &cid3).await.deliveries_committed, 4);
    assert_eq!(
        std::fs::read(dst3.path().join("doc.txt")).unwrap(),
        b"user-local-edit-on-receiver",
        "locally edited file must not be overwritten even in Replace mode"
    );
}

#[tokio::test]
async fn adr0006_d2_acknowledge_missing_entries_clears_stuck_warning_permanently() {
    let (_d_s, sender, tok_s, addr_s) = boot_node("SenderAck").await;
    let (_d_r, receiver, tok_r, addr_r) = boot_node("RecvAck").await;
    pair_bidirectional(&sender, &tok_s, addr_s, &receiver, &tok_r, addr_r).await;

    let src = TempDir::new().unwrap();
    let dst = TempDir::new().unwrap();
    let (cid, col, _) = create_active_sync(
        &sender,
        &tok_s,
        &receiver,
        &tok_r,
        src.path(),
        dst.path(),
        "Camera",
        SelectionStartMode::FromActivation,
        keep_folders_rule(),
        None,
    )
    .await;

    // Create 2 new files after activation and sync them
    std::fs::write(src.path().join("keep.jpg"), b"keep-bytes").unwrap();
    std::fs::write(src.path().join("delete_me.jpg"), b"delete-me-bytes").unwrap();
    assert_eq!(scan_and_send(&sender, &tok_s, &col, &cid).await.deliveries_committed, 2);

    // User intentionally deletes one received file locally
    std::fs::remove_file(dst.path().join("delete_me.jpg")).unwrap();

    // Validation detects 1 missing file and opens a feed card
    let val_res = exec(
        &receiver,
        &tok_r,
        ManagementRequest::ValidateContractDestination {
            contract_id: cid.clone(),
            deep_verify: false,
            auto_migrate: false,
        },
    )
    .await;
    match val_res {
        ManagementResponse::MigrationStatus {
            sync_state,
            job: Some(job),
            ..
        } => {
            assert_eq!(sync_state, "completed_with_missing");
            assert_eq!(job.missing_count, 1);
        }
        other => panic!("unexpected validation response: {other:?}"),
    }

    // Dismissing via Sync Feed delegates atomically to AcknowledgeMissingEntries!
    let feed_page = exec(
        &receiver,
        &tok_r,
        ManagementRequest::QuerySyncFeed {
            before_seq: None,
            limit: Some(20),
            filter: Some(SyncFeedFilter::NeedsAttention),
            peer_device_id: None,
            contract_id: Some(cid.clone()),
        },
    )
    .await;
    let missing_event_id = match feed_page {
        ManagementResponse::SyncFeedPage {
            items,
            open_attention_count,
            ..
        } => {
            assert_eq!(open_attention_count, 1);
            items
                .into_iter()
                .find(|e| e.event_kind == "missing_files_detected")
                .expect("missing_files_detected feed item should exist")
                .event_id
        }
        other => panic!("unexpected feed response: {other:?}"),
    };

    match exec(
        &receiver,
        &tok_r,
        ManagementRequest::DismissFeedEvent {
            event_id: missing_event_id,
        },
    )
    .await
    {
        ManagementResponse::SyncFeedEventUpdated(ev) => {
            assert_eq!(ev.action_state, SyncFeedActionState::Resolved);
        }
        other => panic!("unexpected dismiss response: {other:?}"),
    }

    // Re-validating now reports clean `in_sync` permanently with 0 missing!
    match exec(
        &receiver,
        &tok_r,
        ManagementRequest::ValidateContractDestination {
            contract_id: cid.clone(),
            deep_verify: false,
            auto_migrate: false,
        },
    )
    .await
    {
        ManagementResponse::MigrationStatus {
            sync_state,
            job: Some(job),
            ..
        } => {
            assert_eq!(sync_state, "in_sync");
            assert_eq!(job.missing_count, 0);
            assert_eq!(job.total_entries, 1);
        }
        other => panic!("unexpected post-ack validation: {other:?}"),
    }

    // Sender re-running sync does NOT re-upload the intentionally deleted file
    let rerun = scan_and_send(&sender, &tok_s, &col, &cid).await;
    assert_eq!(rerun.bytes_sent_in_session, 0);
    assert!(!dst.path().join("delete_me.jpg").exists());
}

#[tokio::test]
async fn adr0006_d3_custom_peer_alias_and_peer_name_routing_migration() {
    let (_d_s, sender, tok_s, addr_s) = boot_node("SM-S928B").await;
    let (_d_r, receiver, tok_r, addr_r) = boot_node("HomePC").await;
    pair_bidirectional(&sender, &tok_s, addr_s, &receiver, &tok_r, addr_r).await;

    let sender_id = sender.current_identity().await.metadata.device_id;
    let src = TempDir::new().unwrap();
    let dst = TempDir::new().unwrap();
    let peer_rule = RoutingRule {
        template: "{peer_name}/{filename}".to_string(),
        missing_metadata_policy: MissingMetadataPolicy::RouteToFallbackDir(
            "{peer_name}/UNSORTED/{filename}".to_string(),
        ),
        ..RoutingRule::default()
    };

    let (cid, col, _) = create_active_sync(
        &sender,
        &tok_s,
        &receiver,
        &tok_r,
        src.path(),
        dst.path(),
        "Photos",
        SelectionStartMode::IncludeExisting,
        peer_rule,
        None,
    )
    .await;

    // First file lands under peer's self-reported display_name "SM-S928B/"
    std::fs::write(src.path().join("first.jpg"), b"first-photo").unwrap();
    assert_eq!(scan_and_send(&sender, &tok_s, &col, &cid).await.deliveries_committed, 1);
    assert!(dst.path().join("SM-S928B/first.jpg").exists());

    // Invalid alias rejected (>64 chars or control chars)
    assert!(matches!(
        exec(
            &receiver,
            &tok_r,
            ManagementRequest::SetPeerAlias {
                peer_device_id: sender_id.clone(),
                alias: Some("bad\nalias".to_string()),
            },
        )
        .await,
        ManagementResponse::Error(e) if e.code == ErrorCode::ValidationError
    ));

    // Set friendly alias "Alex Phone" -> returns affected `{peer_name}` contract ID
    match exec(
        &receiver,
        &tok_r,
        ManagementRequest::SetPeerAlias {
            peer_device_id: sender_id.clone(),
            alias: Some("Alex Phone".to_string()),
        },
    )
    .await
    {
        ManagementResponse::PeerAliasUpdated {
            peer,
            affected_contract_ids,
        } => {
            assert_eq!(peer.display_name, "SM-S928B");
            assert_eq!(peer.local_alias.as_deref(), Some("Alex Phone"));
            assert_eq!(peer.effective_display_name(), "Alex Phone");
            assert_eq!(affected_contract_ids, vec![cid.clone()]);
        }
        other => panic!("unexpected SetPeerAlias response: {other:?}"),
    }

    // Re-upserting trusted peer (as discovery/pairing does) MUST preserve local_alias!
    let mut peer_rec = receiver
        .store()
        .get_trusted_peer(&sender_id)
        .await
        .unwrap()
        .unwrap();
    peer_rec.local_alias = None;
    receiver.store().upsert_trusted_peer(&peer_rec).await.unwrap();
    let reloaded = receiver
        .store()
        .get_trusted_peer(&sender_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(reloaded.local_alias.as_deref(), Some("Alex Phone"));

    // New file routes immediately under "Alex Phone/"
    std::fs::write(src.path().join("second.jpg"), b"second-photo").unwrap();
    assert_eq!(scan_and_send(&sender, &tok_s, &col, &cid).await.deliveries_committed, 2);
    assert!(dst.path().join("Alex Phone/second.jpg").exists());

    // Explicitly invoking ADR-0002 migration moves "SM-S928B/first.jpg" -> "Alex Phone/first.jpg"
    let _ = exec(
        &receiver,
        &tok_r,
        ManagementRequest::ValidateContractDestination {
            contract_id: cid.clone(),
            deep_verify: false,
            auto_migrate: true,
        },
    )
    .await;
    // Wait briefly for background migration to finish
    for _ in 0..40 {
        if let ManagementResponse::MigrationStatus { sync_state, .. } = exec(
            &receiver,
            &tok_r,
            ManagementRequest::GetContractMigrationStatus {
                contract_id: cid.clone(),
                include_items: false,
            },
        )
        .await
        {
            if sync_state == "in_sync" {
                break;
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert!(dst.path().join("Alex Phone/first.jpg").exists());
    assert!(!dst.path().join("SM-S928B/first.jpg").exists());
}

#[tokio::test]
async fn adr0006_d4_cycle_prevention_setup_guard_and_3hop_runtime_provenance() {
    let (_da, alice, tok_a, addr_a) = boot_node("Alice").await;
    let (_db, bob, tok_b, addr_b) = boot_node("Bob").await;
    let (_dc, charlie, tok_c, addr_c) = boot_node("Charlie").await;

    pair_bidirectional(&alice, &tok_a, addr_a, &bob, &tok_b, addr_b).await;
    pair_bidirectional(&bob, &tok_b, addr_b, &charlie, &tok_c, addr_c).await;
    pair_bidirectional(&charlie, &tok_c, addr_c, &alice, &tok_a, addr_a).await;

    let alice_src = TempDir::new().unwrap();
    let bob_relay = TempDir::new().unwrap();
    let bob_sub = bob_relay.path().join("Sub");
    std::fs::create_dir_all(&bob_sub).unwrap();
    let charlie_relay = TempDir::new().unwrap();
    let alice_recv = TempDir::new().unwrap();

    // 1. Alice -> Bob into bob_relay
    let (cid_ab, col_a, _) = create_active_sync(
        &alice,
        &tok_a,
        &bob,
        &tok_b,
        alice_src.path(),
        bob_relay.path(),
        "AliceToBob",
        SelectionStartMode::IncludeExisting,
        keep_folders_rule(),
        None,
    )
    .await;

    // 2. Layer-1 Setup Guard: Bob tries to share `bob_sub` (inside `bob_relay`) back to Alice -> REJECTED!
    let col_bob_sub = match exec(
        &bob,
        &tok_b,
        ManagementRequest::RegisterLocalSourceCollection {
            label: "BobSub".to_string(),
            path: bob_sub.to_string_lossy().to_string(),
        },
    )
    .await
    {
        ManagementResponse::SourceCollectionRegistered(o) => o.collection_id,
        other => panic!("unexpected register: {other:?}"),
    };
    let mid_loop = MappingId::new("map_loop").unwrap();
    let loop_prop = ContractDocument {
        schema_version: CURRENT_CONTRACT_SCHEMA_VERSION,
        protocol_version: CURRENT_PROTOCOL_VERSION,
        contract_id: ContractId::generate(),
        revision: 1,
        source_device_id: bob.current_identity().await.metadata.device_id,
        target_device_id: alice.current_identity().await.metadata.device_id,
        expires_at: None,
        source_mappings: vec![SourceMappingOffer {
            mapping_id: mid_loop.clone(),
            label: "LoopBack".to_string(),
            selection_start_mode: SelectionStartMode::IncludeExisting,
            rename_policy: RenameHandlingPolicy::CreateNewEntry,
            include_extensions: Vec::new(),
            max_file_bytes: None,
            offered_metadata_fields: Vec::new(),
        }],
        target_terms: BTreeMap::new(),
    };
    match exec(
        &bob,
        &tok_b,
        ManagementRequest::ProposeContract {
            proposal: loop_prop,
            local_source_bindings: BTreeMap::from([(mid_loop, col_bob_sub)]),
        },
    )
    .await
    {
        ManagementResponse::Error(err) => {
            assert_eq!(err.code, ErrorCode::ValidationError);
            assert!(err.message.contains("sync loop"), "unexpected msg: {}", err.message);
        }
        other => panic!("expected same-peer cycle rejection, got: {other:?}"),
    }

    // 3. Cross-peer relay: Bob -> Charlie from `bob_relay` IS ALLOWED!
    let (cid_bc, col_b_relay, _) = create_active_sync(
        &bob,
        &tok_b,
        &charlie,
        &tok_c,
        bob_relay.path(),
        charlie_relay.path(),
        "BobToCharlie",
        SelectionStartMode::IncludeExisting,
        keep_folders_rule(),
        None,
    )
    .await;

    // 4. Complete 3-hop ring: Charlie -> Alice from `charlie_relay` into `alice_recv`
    // (No single device has a same-peer overlap, so Layer-1 allows setup; Layer-2 breaks the loop!)
    let (cid_ca, col_c_relay, _) = create_active_sync(
        &charlie,
        &tok_c,
        &alice,
        &tok_a,
        charlie_relay.path(),
        alice_recv.path(),
        "CharlieToAlice",
        SelectionStartMode::IncludeExisting,
        keep_folders_rule(),
        None,
    )
    .await;

    // Send `ring.txt` from Alice -> Bob -> Charlie
    std::fs::write(alice_src.path().join("ring.txt"), b"originated-on-alice").unwrap();
    assert_eq!(scan_and_send(&alice, &tok_a, &col_a, &cid_ab).await.deliveries_committed, 1);
    assert!(bob_relay.path().join("ring.txt").exists());

    // Bob relays `ring.txt` to Charlie (carrying Alice in provenance_hops!)
    assert_eq!(scan_and_send(&bob, &tok_b, &col_b_relay, &cid_bc).await.deliveries_committed, 1);
    assert!(charlie_relay.path().join("ring.txt").exists());

    // Also create a genuinely new file on Charlie (`from_charlie.txt`)
    std::fs::write(charlie_relay.path().join("from_charlie.txt"), b"originated-on-charlie").unwrap();

    // Charlie syncs to Alice: `from_charlie.txt` MUST send, `ring.txt` MUST be loop-suppressed!
    let ca_summary = scan_and_send(&charlie, &tok_c, &col_c_relay, &cid_ca).await;
    assert_eq!(ca_summary.deliveries_committed, 1);
    assert!(alice_recv.path().join("from_charlie.txt").exists());
    assert!(
        !alice_recv.path().join("ring.txt").exists(),
        "3-hop provenance loop-breaker must suppress echoing Alice's file back to Alice"
    );

    // 5. Intentional re-send from a SEPARATE folder (`bob_manual`) to Alice MUST still work!
    let bob_manual = TempDir::new().unwrap();
    let alice_manual_recv = TempDir::new().unwrap();
    let (cid_manual, col_bob_manual, _) = create_active_sync(
        &bob,
        &tok_b,
        &alice,
        &tok_a,
        bob_manual.path(),
        alice_manual_recv.path(),
        "ToAliceManual",
        SelectionStartMode::IncludeExisting,
        keep_folders_rule(),
        None,
    )
    .await;
    std::fs::write(bob_manual.path().join("ring.txt"), b"originated-on-alice").unwrap();
    assert_eq!(
        scan_and_send(&bob, &tok_b, &col_bob_manual, &cid_manual)
            .await
            .deliveries_committed,
        1,
        "intentionally copying a file into a separate outbound folder must still deliver"
    );
    assert!(alice_manual_recv.path().join("ring.txt").exists());
}

#[tokio::test]
async fn adr0006_d5_sync_feed_batch_coalescing_and_cursor_pagination() {
    let (_d_s, sender, tok_s, addr_s) = boot_node("FeedSender").await;
    let (_d_r, receiver, tok_r, addr_r) = boot_node("FeedReceiver").await;
    pair_bidirectional(&sender, &tok_s, addr_s, &receiver, &tok_r, addr_r).await;

    let src = TempDir::new().unwrap();
    let dst = TempDir::new().unwrap();
    let (cid, col, _) = create_active_sync(
        &sender,
        &tok_s,
        &receiver,
        &tok_r,
        src.path(),
        dst.path(),
        "BatchPhotos",
        SelectionStartMode::IncludeExisting,
        keep_folders_rule(),
        None,
    )
    .await;

    // Sync 5 files in one session -> should create 1 coalesced `transfer_batch_received` card (not 5!)
    for i in 1..=5 {
        std::fs::write(
            src.path().join(format!("img_{i}.jpg")),
            format!("photo-bytes-{i}").as_bytes(),
        )
        .unwrap();
    }
    assert_eq!(scan_and_send(&sender, &tok_s, &col, &cid).await.deliveries_committed, 5);

    // Give target server a moment to flush session close feed event
    tokio::time::sleep(std::time::Duration::from_millis(80)).await;

    let all_recv_feed = match exec(
        &receiver,
        &tok_r,
        ManagementRequest::QuerySyncFeed {
            before_seq: None,
            limit: Some(50),
            filter: Some(SyncFeedFilter::All),
            peer_device_id: None,
            contract_id: None,
        },
    )
    .await
    {
        ManagementResponse::SyncFeedPage { items, .. } => items,
        other => panic!("unexpected feed page: {other:?}"),
    };

    let batch_cards: Vec<_> = all_recv_feed
        .iter()
        .filter(|e| e.event_kind == "transfer_batch_received")
        .collect();
    assert_eq!(
        batch_cards.len(),
        1,
        "5 files in 1 session must coalesce into 1 feed card"
    );
    let payload: serde_json::Value = serde_json::from_str(&batch_cards[0].payload_json).unwrap();
    assert_eq!(payload["files_count"].as_u64(), Some(5));
    assert_eq!(payload["sample_files"].as_array().unwrap().len(), 3);
    assert!(
        payload["folder_name"].as_str().is_some_and(|s| !s.is_empty()),
        "transfer_batch_received payload should include folder_name"
    );

    // Cursor pagination with limit=1 walks all events in strictly descending seq_no without duplicates
    let mut walked_ids = Vec::new();
    let mut cursor: Option<i64> = None;
    loop {
        match exec(
            &receiver,
            &tok_r,
            ManagementRequest::QuerySyncFeed {
                before_seq: cursor,
                limit: Some(1),
                filter: Some(SyncFeedFilter::All),
                peer_device_id: None,
                contract_id: None,
            },
        )
        .await
        {
            ManagementResponse::SyncFeedPage {
                items,
                next_before_seq,
                has_more,
                ..
            } => {
                for it in items {
                    assert!(!walked_ids.contains(&it.event_id));
                    walked_ids.push(it.event_id);
                }
                if !has_more {
                    break;
                }
                cursor = next_before_seq;
            }
            other => panic!("unexpected page: {other:?}"),
        }
    }
    assert_eq!(walked_ids.len(), all_recv_feed.len());
}

#[tokio::test]
async fn pause_and_resume_preserve_contract_list_order() {
    let (_d_s, sender, tok_s, addr_s) = boot_node("OrderSender").await;
    let (_d_r, receiver, tok_r, addr_r) = boot_node("OrderRecv").await;
    pair_bidirectional(&sender, &tok_s, addr_s, &receiver, &tok_r, addr_r).await;

    let src1 = TempDir::new().unwrap();
    let dst1 = TempDir::new().unwrap();
    let (cid1, _, _) = create_active_sync(
        &sender,
        &tok_s,
        &receiver,
        &tok_r,
        src1.path(),
        dst1.path(),
        "FirstSync",
        SelectionStartMode::IncludeExisting,
        keep_folders_rule(),
        None,
    )
    .await;

    tokio::time::sleep(std::time::Duration::from_millis(20)).await;

    let src2 = TempDir::new().unwrap();
    let dst2 = TempDir::new().unwrap();
    let (cid2, _, _) = create_active_sync(
        &sender,
        &tok_s,
        &receiver,
        &tok_r,
        src2.path(),
        dst2.path(),
        "SecondSync",
        SelectionStartMode::IncludeExisting,
        keep_folders_rule(),
        None,
    )
    .await;

    let list_ids = || async {
        match exec(&sender, &tok_s, ManagementRequest::ListContracts).await {
            ManagementResponse::Contracts { items } => items
                .into_iter()
                .map(|c| c.contract_id)
                .collect::<Vec<_>>(),
            other => panic!("unexpected ListContracts: {other:?}"),
        }
    };

    let initial_order = list_ids().await;
    assert_eq!(initial_order, vec![cid2.clone(), cid1.clone()]);

    // Pause the older contract (cid1) — order MUST remain [cid2, cid1]
    exec(
        &sender,
        &tok_s,
        ManagementRequest::PauseContract {
            contract_id: cid1.clone(),
            revision: 1,
        },
    )
    .await;
    assert_eq!(list_ids().await, vec![cid2.clone(), cid1.clone()]);

    // Resume the older contract (cid1) — order MUST still remain [cid2, cid1]
    exec(
        &sender,
        &tok_s,
        ManagementRequest::ResumeContract {
            contract_id: cid1.clone(),
            revision: 1,
        },
    )
    .await;
    assert_eq!(list_ids().await, vec![cid2, cid1]);
}

#[tokio::test]
async fn unspooled_disappeared_file_retires_to_skipped_missing_with_coalesced_warning() {
    let (_d_s, sender, tok_s, addr_s) = boot_node("MissingSrcSender").await;
    let (_d_r, receiver, tok_r, addr_r) = boot_node("MissingSrcRecv").await;
    pair_bidirectional(&sender, &tok_s, addr_s, &receiver, &tok_r, addr_r).await;

    let src = TempDir::new().unwrap();
    let dst = TempDir::new().unwrap();
    let (cid, col, _) = create_active_sync(
        &sender,
        &tok_s,
        &receiver,
        &tok_r,
        src.path(),
        dst.path(),
        "Camera",
        SelectionStartMode::IncludeExisting,
        keep_folders_rule(),
        None,
    )
    .await;

    std::fs::write(src.path().join("kept.jpg"), b"kept-photo-bytes").unwrap();
    std::fs::write(src.path().join("vanished.jpg"), b"vanished-photo-bytes").unwrap();

    // Capture with direct_stream_no_spool = true (matching Android behavior)
    let scan_opts = ScanAndCaptureOptions {
        direct_stream_no_spool: true,
        ..Default::default()
    };
    exec(
        &sender,
        &tok_s,
        ManagementRequest::RunScanAndCapture {
            collection_id: col.clone(),
            options: scan_opts.clone(),
        },
    )
    .await;

    // Simulate file removed/moved between scan and remote transfer
    std::fs::remove_file(src.path().join("vanished.jpg")).unwrap();

    let summary = match exec(
        &sender,
        &tok_s,
        ManagementRequest::RunRemoteIngestion {
            target_addr: String::new(),
            contract_id: cid.clone(),
            revision: 1,
        },
    )
    .await
    {
        ManagementResponse::TransferCompleted(s) => s,
        other => panic!("expected TransferCompleted, got {other:?}"),
    };
    assert_eq!(summary.deliveries_committed, 1);
    assert!(dst.path().join("kept.jpg").exists());

    // Progress must have 0 pending and 0 failed_terminal
    let prog = match exec(
        &sender,
        &tok_s,
        ManagementRequest::GetContractProgress {
            contract_id: cid.clone(),
            revision: 1,
        },
    )
    .await
    {
        ManagementResponse::ContractProgress(p) => p,
        other => panic!("unexpected progress: {other:?}"),
    };
    assert_eq!(prog.committed_count, 1);
    assert_eq!(prog.pending_count, 0);
    assert_eq!(prog.failed_terminal_count, 0);

    // Delivery for vanished.jpg must be SkippedMissing
    let deliveries = match exec(
        &sender,
        &tok_s,
        ManagementRequest::ListDeliveries {
            contract_id: cid.clone(),
            revision: 1,
        },
    )
    .await
    {
        ManagementResponse::Deliveries { items } => items,
        other => panic!("unexpected deliveries: {other:?}"),
    };
    let vanished_del = deliveries
        .iter()
        .find(|d| d.source_relative_path == "vanished.jpg")
        .expect("vanished.jpg delivery exists");
    assert_eq!(vanished_del.state, DeliveryState::SkippedMissing);

    // Second un-spooled file captured, then disappears before next scan -> coalesces into same card
    std::fs::write(src.path().join("vanished2.jpg"), b"second-vanished").unwrap();
    exec(
        &sender,
        &tok_s,
        ManagementRequest::RunScanAndCapture {
            collection_id: col.clone(),
            options: scan_opts.clone(),
        },
    )
    .await;
    std::fs::remove_file(src.path().join("vanished2.jpg")).unwrap();
    exec(
        &sender,
        &tok_s,
        ManagementRequest::RunScanAndCapture {
            collection_id: col.clone(),
            options: scan_opts.clone(),
        },
    )
    .await;

    let (feed_items, open_cnt) = match exec(
        &sender,
        &tok_s,
        ManagementRequest::QuerySyncFeed {
            before_seq: None,
            limit: Some(50),
            filter: Some(SyncFeedFilter::All),
            peer_device_id: None,
            contract_id: Some(cid.clone()),
        },
    )
    .await
    {
        ManagementResponse::SyncFeedPage {
            items,
            open_attention_count,
            ..
        } => (items, open_attention_count),
        other => panic!("unexpected feed page: {other:?}"),
    };
    assert_eq!(open_cnt, 1);
    assert!(
        !feed_items.iter().any(|e| e.event_kind == "transfer_error"),
        "missing un-spooled source file must not emit transfer_error"
    );
    let warnings: Vec<_> = feed_items
        .iter()
        .filter(|e| e.event_kind == "source_files_missing")
        .collect();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].severity, SyncFeedSeverity::Warning);
    assert_eq!(warnings[0].action_state, SyncFeedActionState::Open);
    assert!(warnings[0].title.starts_with("2 files missing from "));
    let payload: serde_json::Value = serde_json::from_str(&warnings[0].payload_json).unwrap();
    assert_eq!(payload["file_count"].as_u64(), Some(2));

    // Acknowledge / dismiss clears open attention count and future syncs stay quiet
    exec(
        &sender,
        &tok_s,
        ManagementRequest::DismissFeedEvent {
            event_id: warnings[0].event_id.clone(),
        },
    )
    .await;

    exec(
        &sender,
        &tok_s,
        ManagementRequest::RunScanAndCapture {
            collection_id: col.clone(),
            options: scan_opts,
        },
    )
    .await;
    let rerun = match exec(
        &sender,
        &tok_s,
        ManagementRequest::RunRemoteIngestion {
            target_addr: String::new(),
            contract_id: cid.clone(),
            revision: 1,
        },
    )
    .await
    {
        ManagementResponse::TransferCompleted(s) => s,
        other => panic!("unexpected rerun: {other:?}"),
    };
    assert_eq!(rerun.deliveries_committed, 1);

    let after_open = match exec(
        &sender,
        &tok_s,
        ManagementRequest::QuerySyncFeed {
            before_seq: None,
            limit: Some(50),
            filter: Some(SyncFeedFilter::NeedsAttention),
            peer_device_id: None,
            contract_id: Some(cid),
        },
    )
    .await
    {
        ManagementResponse::SyncFeedPage {
            items,
            open_attention_count,
            ..
        } => (items, open_attention_count),
        other => panic!("unexpected feed after dismiss: {other:?}"),
    };
    assert_eq!(after_open.1, 0);
    assert!(after_open.0.is_empty());
}

#[tokio::test]
async fn already_committed_deleted_file_emits_no_source_missing_warning() {
    let (_d_s, sender, tok_s, addr_s) = boot_node("CommittedDelSender").await;
    let (_d_r, receiver, tok_r, addr_r) = boot_node("CommittedDelRecv").await;
    pair_bidirectional(&sender, &tok_s, addr_s, &receiver, &tok_r, addr_r).await;

    let src = TempDir::new().unwrap();
    let dst = TempDir::new().unwrap();
    let (cid, col, _) = create_active_sync(
        &sender,
        &tok_s,
        &receiver,
        &tok_r,
        src.path(),
        dst.path(),
        "Camera",
        SelectionStartMode::IncludeExisting,
        keep_folders_rule(),
        None,
    )
    .await;

    std::fs::write(src.path().join("already_sent.jpg"), b"saved-bytes").unwrap();
    let scan_opts = ScanAndCaptureOptions {
        direct_stream_no_spool: true,
        ..Default::default()
    };
    exec(
        &sender,
        &tok_s,
        ManagementRequest::RunScanAndCapture {
            collection_id: col.clone(),
            options: scan_opts.clone(),
        },
    )
    .await;
    let summary = match exec(
        &sender,
        &tok_s,
        ManagementRequest::RunRemoteIngestion {
            target_addr: String::new(),
            contract_id: cid.clone(),
            revision: 1,
        },
    )
    .await
    {
        ManagementResponse::TransferCompleted(s) => s,
        other => panic!("unexpected transfer: {other:?}"),
    };
    assert_eq!(summary.deliveries_committed, 1);

    // Now delete the already-committed source file and rescan
    std::fs::remove_file(src.path().join("already_sent.jpg")).unwrap();
    exec(
        &sender,
        &tok_s,
        ManagementRequest::RunScanAndCapture {
            collection_id: col,
            options: scan_opts,
        },
    )
    .await;

    let items = match exec(
        &sender,
        &tok_s,
        ManagementRequest::QuerySyncFeed {
            before_seq: None,
            limit: Some(50),
            filter: Some(SyncFeedFilter::All),
            peer_device_id: None,
            contract_id: Some(cid),
        },
    )
    .await
    {
        ManagementResponse::SyncFeedPage { items, .. } => items,
        other => panic!("unexpected feed: {other:?}"),
    };
    assert!(
        !items.iter().any(|e| e.event_kind == "source_files_missing"),
        "deleting an already-sent file must not warn"
    );
}

#[tokio::test]
async fn default_policies_replace_changed_files_and_rename_renamed_files_without_bloat() {
    let (_d_s, sender, tok_s, addr_s) = boot_node("SensibleSender").await;
    let (_d_r, receiver, tok_r, addr_r) = boot_node("SensibleRecv").await;
    pair_bidirectional(&sender, &tok_s, addr_s, &receiver, &tok_r, addr_r).await;

    let src = TempDir::new().unwrap();
    let dst = TempDir::new().unwrap();

    // Register collection and propose contract with default RenameHandlingPolicy (RenameExisting),
    // approved with RoutingRule::default() (Keep Folders) and collision_policy: None (default Replace).
    let (cid, col, _mid) = create_active_sync(
        &sender,
        &tok_s,
        &receiver,
        &tok_r,
        src.path(),
        dst.path(),
        "Photos",
        SelectionStartMode::IncludeExisting,
        RoutingRule::default(),
        None,
    )
    .await;

    // 1. Default RenameHandlingPolicy on proposal is RenameExisting, default CollisionPolicy is Replace
    let pol = receiver
        .store()
        .list_contract_local_routing_policies(&cid)
        .await
        .unwrap();
    assert_eq!(pol[0].collision_policy, CollisionPolicy::Replace);
    assert_eq!(pol[0].routing_rule.template, "{rel_dir}/{filename}");

    // 2. Initial sync of nested file keeps original folder structure
    std::fs::create_dir_all(src.path().join("Trips")).unwrap();
    std::fs::write(src.path().join("Trips/photo.jpg"), b"v1-photo-payload").unwrap();
    assert_eq!(
        scan_and_send(&sender, &tok_s, &col, &cid).await.deliveries_committed,
        1
    );
    assert_eq!(
        std::fs::read(dst.path().join("Trips/photo.jpg")).unwrap(),
        b"v1-photo-payload"
    );

    // 3. Modifying the file replaces the old copy in place under default CollisionPolicy::Replace
    std::fs::write(src.path().join("Trips/photo.jpg"), b"v2-updated-payload").unwrap();
    assert_eq!(
        scan_and_send(&sender, &tok_s, &col, &cid).await.deliveries_committed,
        2
    );
    assert_eq!(
        std::fs::read(dst.path().join("Trips/photo.jpg")).unwrap(),
        b"v2-updated-payload"
    );
    let active_after_edit = receiver
        .store()
        .list_active_archive_entries_for_contract(&cid)
        .await
        .unwrap();
    assert_eq!(active_after_edit.len(), 1);
    assert_eq!(active_after_edit[0].routed_relative_path, "Trips/photo.jpg");

    // 4. Verify RenameHandlingPolicy::RenameExisting renames on receiver with 0 bytes transferred
    let cid_ren = ContractId::generate();
    let mid_ren = MappingId::new("map_ren").unwrap();
    let src_ren = TempDir::new().unwrap();
    let dst_ren = TempDir::new().unwrap();
    let col_ren = match exec(
        &sender,
        &tok_s,
        ManagementRequest::RegisterLocalSourceCollection {
            label: "RenameFolder".to_string(),
            path: src_ren.path().to_string_lossy().to_string(),
        },
    )
    .await
    {
        ManagementResponse::SourceCollectionRegistered(o) => o.collection_id,
        other => panic!("unexpected register: {other:?}"),
    };
    let prop_ren = ContractDocument {
        schema_version: CURRENT_CONTRACT_SCHEMA_VERSION,
        protocol_version: CURRENT_PROTOCOL_VERSION,
        contract_id: cid_ren.clone(),
        revision: 1,
        source_device_id: sender.current_identity().await.metadata.device_id,
        target_device_id: receiver.current_identity().await.metadata.device_id,
        expires_at: None,
        source_mappings: vec![SourceMappingOffer {
            mapping_id: mid_ren.clone(),
            label: "RenameFolder".to_string(),
            selection_start_mode: SelectionStartMode::IncludeExisting,
            rename_policy: RenameHandlingPolicy::default(),
            include_extensions: Vec::new(),
            max_file_bytes: None,
            offered_metadata_fields: vec!["fs.mtime".to_string()],
        }],
        target_terms: BTreeMap::new(),
    };
    assert_eq!(prop_ren.source_mappings[0].rename_policy, RenameHandlingPolicy::RenameExisting);
    exec(
        &sender,
        &tok_s,
        ManagementRequest::ProposeContract {
            proposal: prop_ren.clone(),
            local_source_bindings: BTreeMap::from([(mid_ren.clone(), col_ren.clone())]),
        },
    )
    .await;
    exec(
        &sender,
        &tok_s,
        ManagementRequest::SubmitProposalToPeer {
            contract_id: cid_ren.clone(),
            revision: 1,
        },
    )
    .await;
    let terms_ren = BTreeMap::from([(
        mid_ren.clone(),
        TargetMappingTerms {
            mapping_id: mid_ren.clone(),
            routing_rule: None,
            naming_policy: TargetNamingPolicy::default(),
            required_guarantees: BTreeSet::from([DurabilityGuarantee::AtomicVisibility]),
            max_accepted_file_bytes: None,
        },
    )]);
    exec(
        &receiver,
        &tok_r,
        ManagementRequest::TargetApproveContract {
            proposal: prop_ren,
            target_terms: terms_ren,
            local_target_endpoints: BTreeMap::from([(
                mid_ren.clone(),
                dst_ren.path().to_string_lossy().to_string(),
            )]),
            local_routing_rules: BTreeMap::from([(mid_ren, RoutingRule::default())]),
            preset_id: Some("preset_keep_folders".to_string()),
            share_layout_preview_with_sender: false,
            collision_policy: None,
        },
    )
    .await;
    let _ = exec(
        &sender,
        &tok_s,
        ManagementRequest::SyncAndConfirmContractWithPeer {
            contract_id: cid_ren.clone(),
            revision: 1,
        },
    )
    .await;

    std::fs::write(src_ren.path().join("draft.txt"), b"important-rename-payload").unwrap();
    let first = scan_and_send(&sender, &tok_s, &col_ren, &cid_ren).await;
    assert_eq!(first.deliveries_committed, 1);
    assert!(dst_ren.path().join("draft.txt").exists());

    // Rename draft.txt -> final.txt on sender without modifying bytes
    std::fs::create_dir_all(src_ren.path().join("Published")).unwrap();
    std::fs::rename(
        src_ren.path().join("draft.txt"),
        src_ren.path().join("Published/final.txt"),
    )
    .unwrap();
    let rename_run = scan_and_send(&sender, &tok_s, &col_ren, &cid_ren).await;
    assert_eq!(rename_run.deliveries_committed, 2);
    assert_eq!(
        rename_run.bytes_sent_in_session, 0,
        "rename must move the existing file on receiver without re-transferring bytes"
    );
    assert!(
        !dst_ren.path().join("draft.txt").exists(),
        "old path must not remain as duplicate on receiver"
    );
    assert_eq!(
        std::fs::read(dst_ren.path().join("Published/final.txt")).unwrap(),
        b"important-rename-payload"
    );
    let active_ren = receiver
        .store()
        .list_active_archive_entries_for_contract(&cid_ren)
        .await
        .unwrap();
    assert_eq!(active_ren.len(), 1);
    assert_eq!(active_ren[0].routed_relative_path, "Published/final.txt");

    // Safety guard: if receiver's copy was modified externally, a subsequent rename MUST NOT
    // overwrite or delete the user-edited file on receiver; instead it transfers the renamed copy cleanly.
    std::fs::write(
        dst_ren.path().join("Published/final.txt"),
        b"locally-edited-by-user-do-not-lose",
    )
    .unwrap();
    std::fs::rename(
        src_ren.path().join("Published/final.txt"),
        src_ren.path().join("Published/final_v2.txt"),
    )
    .unwrap();
    let fallback_run = scan_and_send(&sender, &tok_s, &col_ren, &cid_ren).await;
    assert_eq!(fallback_run.deliveries_committed, 3);
    assert!(fallback_run.bytes_sent_in_session > 0);
    assert_eq!(
        std::fs::read(dst_ren.path().join("Published/final.txt")).unwrap(),
        b"locally-edited-by-user-do-not-lose"
    );
    assert_eq!(
        std::fs::read(dst_ren.path().join("Published/final_v2.txt")).unwrap(),
        b"important-rename-payload"
    );
}


#[tokio::test]
async fn in_place_edit_supersedes_pending_unspooled_delivery_cleanly() {
    let (_d_s, sender, tok_s, addr_s) = boot_node("EditSupersedeSender").await;
    let (_d_r, receiver, tok_r, addr_r) = boot_node("EditSupersedeRecv").await;
    pair_bidirectional(&sender, &tok_s, addr_s, &receiver, &tok_r, addr_r).await;

    let src = TempDir::new().unwrap();
    let dst = TempDir::new().unwrap();
    let (cid, col, _) = create_active_sync(
        &sender,
        &tok_s,
        &receiver,
        &tok_r,
        src.path(),
        dst.path(),
        "Camera",
        SelectionStartMode::IncludeExisting,
        keep_folders_rule(),
        None,
    )
    .await;

    let photo = src.path().join("rotated.jpg");
    std::fs::write(&photo, b"original-longer-photo-bytes-v1").unwrap();
    let scan_opts = ScanAndCaptureOptions {
        direct_stream_no_spool: true,
        ..Default::default()
    };
    exec(
        &sender,
        &tok_s,
        ManagementRequest::RunScanAndCapture {
            collection_id: col.clone(),
            options: scan_opts.clone(),
        },
    )
    .await;

    // Rotate/overwrite in-place with shorter bytes BEFORE sending V1
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(&photo, b"rotated-v2").unwrap();
    exec(
        &sender,
        &tok_s,
        ManagementRequest::RunScanAndCapture {
            collection_id: col,
            options: scan_opts,
        },
    )
    .await;

    let summary = match exec(
        &sender,
        &tok_s,
        ManagementRequest::RunRemoteIngestion {
            target_addr: String::new(),
            contract_id: cid.clone(),
            revision: 1,
        },
    )
    .await
    {
        ManagementResponse::TransferCompleted(s) => s,
        other => panic!("unexpected transfer: {other:?}"),
    };
    assert_eq!(summary.deliveries_committed, 1);
    assert_eq!(std::fs::read(dst.path().join("rotated.jpg")).unwrap(), b"rotated-v2");

    let prog = match exec(
        &sender,
        &tok_s,
        ManagementRequest::GetContractProgress {
            contract_id: cid.clone(),
            revision: 1,
        },
    )
    .await
    {
        ManagementResponse::ContractProgress(p) => p,
        other => panic!("unexpected progress: {other:?}"),
    };
    assert_eq!(prog.failed_terminal_count, 0);
    assert_eq!(prog.pending_count, 0);

    let items = match exec(
        &sender,
        &tok_s,
        ManagementRequest::QuerySyncFeed {
            before_seq: None,
            limit: Some(50),
            filter: Some(SyncFeedFilter::All),
            peer_device_id: None,
            contract_id: Some(cid),
        },
    )
    .await
    {
        ManagementResponse::SyncFeedPage { items, .. } => items,
        other => panic!("unexpected feed: {other:?}"),
    };
    assert!(!items.iter().any(|e| e.event_kind == "source_files_missing"));
    assert!(!items.iter().any(|e| e.event_kind == "transfer_error"));
}

#[tokio::test]
async fn set_contract_alias_persists_validates_and_updates_summaries() {
    let (_d_s, sender, tok_s, addr_s) = boot_node("SyncAliasSender").await;
    let (_d_r, receiver, tok_r, addr_r) = boot_node("SyncAliasRecv").await;
    pair_bidirectional(&sender, &tok_s, addr_s, &receiver, &tok_r, addr_r).await;
    let src = TempDir::new().unwrap();
    let dst = TempDir::new().unwrap();
    let (cid, _col, _) = create_active_sync(
        &sender,
        &tok_s,
        &receiver,
        &tok_r,
        src.path(),
        dst.path(),
        "Camera",
        SelectionStartMode::IncludeExisting,
        keep_folders_rule(),
        None,
    )
    .await;

    // Validation rejects overly long aliases
    let long_alias = "a".repeat(65);
    match exec(
        &receiver,
        &tok_r,
        ManagementRequest::SetContractAlias {
            contract_id: cid.clone(),
            alias: Some(long_alias),
        },
    )
    .await
    {
        ManagementResponse::Error(e) => assert_eq!(e.code, ErrorCode::ValidationError),
        other => panic!("expected validation error, got {other:?}"),
    }

    // Set custom local alias on receiver
    match exec(
        &receiver,
        &tok_r,
        ManagementRequest::SetContractAlias {
            contract_id: cid.clone(),
            alias: Some("  Phone Camera Backup  ".to_string()),
        },
    )
    .await
    {
        ManagementResponse::ContractAliasUpdated {
            contract_id,
            local_alias,
        } => {
            assert_eq!(contract_id, cid);
            assert_eq!(local_alias.as_deref(), Some("Phone Camera Backup"));
        }
        other => panic!("unexpected response: {other:?}"),
    }

    // ListContracts and QueryReceivedDestinationSummaries reflect the alias
    let contracts = match exec(&receiver, &tok_r, ManagementRequest::ListContracts).await {
        ManagementResponse::Contracts { items } => items,
        other => panic!("unexpected contracts: {other:?}"),
    };
    assert_eq!(
        contracts.iter().find(|c| c.contract_id == cid).unwrap().local_alias.as_deref(),
        Some("Phone Camera Backup")
    );

    let summaries = match exec(
        &receiver,
        &tok_r,
        ManagementRequest::QueryReceivedDestinationSummaries,
    )
    .await
    {
        ManagementResponse::ReceivedDestinationSummaries { items } => items,
        other => panic!("unexpected summaries: {other:?}"),
    };
    assert_eq!(
        summaries.iter().find(|s| s.contract_id == cid).unwrap().sync_name,
        "Phone Camera Backup"
    );

    // Clearing alias resets back to original label
    match exec(
        &receiver,
        &tok_r,
        ManagementRequest::SetContractAlias {
            contract_id: cid.clone(),
            alias: Some("   ".to_string()),
        },
    )
    .await
    {
        ManagementResponse::ContractAliasUpdated { local_alias, .. } => {
            assert!(local_alias.is_none());
        }
        other => panic!("unexpected response: {other:?}"),
    }

    let summaries_after = match exec(
        &receiver,
        &tok_r,
        ManagementRequest::QueryReceivedDestinationSummaries,
    )
    .await
    {
        ManagementResponse::ReceivedDestinationSummaries { items } => items,
        other => panic!("unexpected summaries: {other:?}"),
    };
    assert_eq!(
        summaries_after.iter().find(|s| s.contract_id == cid).unwrap().sync_name,
        "Camera"
    );
}


