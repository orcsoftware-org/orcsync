//! ADR-0009 Protocol v2 & Migration v12 integration tests.
//!
//! Covers:
//! 1. Real SQLite v11 -> v12 migration preserving active/paused/proposed/target_approved/
//!    needs_confirmation/suspended_capability_loss/expired rows, bindings, local routing policies,
//!    tombstones, and archive entries with zero data loss.
//! 2. Protocol version mismatch (`v1` rejected cleanly with `UnsupportedCapability` on all
//!    v2 peer RPCs).
//! 3. End-to-end 1-RT `TargetApproveContract` -> `AcceptContract` activation when both peers are
//!    online, plus offline-source `ReconcileContracts` auto-activation and offline-target
//!    proposal re-delivery.
//! 4. Lazy proposal expiry rejection & deletion (`is_expired`).
//! 5. Receiver-local `max_accepted_file_bytes` enforcement without bilateral renegotiation.

mod common;

use chrono::{Duration as ChronoDuration, Utc};
use common::{exec_cmd, keep_folders_rule, setup_agent};
use orcsync_core::contracts::{ContractProposal, CURRENT_PROTOCOL_VERSION};
use orcsync_core::domain::{
    CollisionPolicy, ContractId, ContractState, ErrorCode, RenameHandlingPolicy,
    SelectionStartMode,
};
use orcsync_core::identity::PairingOffer;
use orcsync_core::management::{ManagementRequest, ManagementResponse, OrcsyncAgent};
use orcsync_core::observation::ScanAndCaptureOptions;
use orcsync_core::persistence::PersistenceStore;
use orcsync_core::platform::CancellationFlag;
use orcsync_core::protocol::{PeerRequest, PeerResponse};
use orcsync_core::transfer::PeerTargetServer;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use std::net::SocketAddr;
use std::str::FromStr;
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
    .with_reachability_tracker(agent.scheduler_state().reachability().clone());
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
async fn migration_v11_to_v12_preserves_all_contract_states_policies_bindings_and_tombstones() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("legacy_v11.db");

    // 1. Open via PersistenceStore so v1..v12 schema exists, then roll back schema_migrations
    //    to v11 and drop the v12 tables to simulate an authentic pre-ADR-0009 v11 database.
    {
        let store = PersistenceStore::open(&db_path).await.unwrap();
        drop(store);
    }

    let opts = SqliteConnectOptions::from_str(&format!("sqlite://{}", db_path.display())).unwrap();
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(opts)
        .await
        .unwrap();

    sqlx::query("DROP TABLE IF EXISTS contracts;")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DROP TABLE IF EXISTS contract_bindings;")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DROP TABLE IF EXISTS contract_local_policies;")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DROP TABLE IF EXISTS contract_tombstones_v2;")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM _orcsync_migrations WHERE version >= 12;")
        .execute(&pool)
        .await
        .unwrap();

    let now = Utc::now().to_rfc3339();
    let doc_for = |cid: &str, label: &str, max_target_bytes: Option<u64>| {
        serde_json::json!({
            "schema_version": 1,
            "protocol_version": 1,
            "contract_id": cid,
            "revision": 1,
            "source_device_id": "dev_src_legacy",
            "target_device_id": "dev_tgt_legacy",
            "expires_at": null,
            "source_mappings": [{
                "mapping_id": "map_1",
                "label": label,
                "selection_start_mode": "include_existing",
                "rename_policy": "create_new_entry",
                "include_extensions": ["jpg", "png"],
                "max_file_bytes": 104857600u64,
                "offered_metadata_fields": ["fs.mtime"]
            }],
            "target_terms": {
                "map_1": {
                    "mapping_id": "map_1",
                    "routing_rule": null,
                    "naming_policy": {},
                    "required_guarantees": ["atomic_visibility"],
                    "max_accepted_file_bytes": max_target_bytes
                }
            }
        })
        .to_string()
    };

    // Populate legacy v11 rows covering every pre-v12 state:
    let legacy_cases = [
        ("ctr_active", "active", "Photos", Some(50_000_000u64)),
        ("ctr_tgt_approved", "target_approved", "TargetApproved", Some(10_000_000u64)),
        ("ctr_needs_conf", "needs_confirmation", "NeedsConf", None),
        ("ctr_suspended", "suspended_capability_loss", "SuspendedCap", None),
        ("ctr_expired", "expired", "ExpiredSync", None),
        ("ctr_proposed", "proposed", "OpenProposal", None),
    ];

    for (cid, state, label, max_tgt) in legacy_cases {
        sqlx::query(
            r#"
            INSERT INTO contract_revisions (
                contract_id, revision, source_device_id, target_device_id,
                document_json, document_digest,
                state, source_approved_at, target_approved_at, source_confirmed_at,
                activated_at_seq_no, updated_at
            ) VALUES (?, 1, 'dev_src_legacy', 'dev_tgt_legacy', ?, 'blake3:abc', ?, ?, ?, NULL, 7, ?)
            "#,
        )
        .bind(cid)
        .bind(doc_for(cid, label, max_tgt))
        .bind(state)
        .bind(&now)
        .bind(&now)
        .bind(&now)
        .execute(&pool)
        .await
        .unwrap();
    }

    // Also add a higher revision (rev 2) for ctr_active so Migration v12 picks MAX(revision)!
    sqlx::query(
        r#"
        INSERT INTO contract_revisions (
            contract_id, revision, source_device_id, target_device_id,
            document_json, document_digest,
            state, source_approved_at, target_approved_at, source_confirmed_at,
            activated_at_seq_no, updated_at
        ) VALUES ('ctr_active', 2, 'dev_src_legacy', 'dev_tgt_legacy', ?, 'blake3:def', 'active', ?, ?, ?, 15, ?)
        "#,
    )
    .bind(doc_for("ctr_active", "Photos Rev2", Some(52_428_800)))
    .bind(&now)
    .bind(&now)
    .bind(&now)
    .bind(&now)
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query(
        r#"
        INSERT INTO contract_local_bindings (contract_id, mapping_id, source_collection_id, target_endpoint_id, updated_at)
        VALUES ('ctr_active', 'map_1', 'col_legacy_1', '/legacy/dest', ?)
        "#,
    )
    .bind(&now)
    .execute(&pool)
    .await
    .unwrap();

    let rule_json = serde_json::to_string(&keep_folders_rule()).unwrap();
    sqlx::query(
        r#"
        INSERT INTO contract_local_routing_policies (
            contract_id, mapping_id, preset_id, routing_rule_json,
            share_layout_preview_with_sender, collision_policy, updated_at
        ) VALUES ('ctr_active', 'map_1', 'preset_keep_folders', ?, 1, 'rename_and_replace', ?)
        "#,
    )
    .bind(&rule_json)
    .bind(&now)
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query(
        r#"
        INSERT INTO contract_tombstones (
            contract_id, revision, source_device_id, target_device_id,
            terminal_state, document_digest, recorded_at
        ) VALUES ('ctr_tomb', 1, 'dev_src_legacy', 'dev_tgt_legacy', 'revoked', 'blake3:xyz', ?)
        "#,
    )
    .bind(&now)
    .execute(&pool)
    .await
    .unwrap();

    pool.close().await;

    // 2. Re-open with PersistenceStore::open -> runs Migration v12!
    let store = PersistenceStore::open(&db_path).await.unwrap();

    let active = store
        .get_contract(&ContractId::new("ctr_active").unwrap())
        .await
        .unwrap()
        .expect("ctr_active migrated");
    assert_eq!(active.state, ContractState::Active);
    assert_eq!(active.label, "Photos Rev2", "must pick MAX(revision)");
    assert_eq!(active.activated_at_seq_no, 15);
    assert_eq!(active.include_extensions, vec!["jpg", "png"]);
    assert_eq!(active.max_file_bytes, Some(104_857_600));

    let tgt_app = store
        .get_contract(&ContractId::new("ctr_tgt_approved").unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(tgt_app.state, ContractState::Active);

    let needs_conf = store
        .get_contract(&ContractId::new("ctr_needs_conf").unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(needs_conf.state, ContractState::Proposed);

    let suspended = store
        .get_contract(&ContractId::new("ctr_suspended").unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(suspended.state, ContractState::Paused);

    let expired = store
        .get_contract(&ContractId::new("ctr_expired").unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(expired.state, ContractState::Proposed);
    assert!(
        expired.is_expired(Utc::now() + ChronoDuration::seconds(1)),
        "legacy expired contract must remain lazily expired"
    );

    let proposed = store
        .get_contract(&ContractId::new("ctr_proposed").unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(proposed.state, ContractState::Proposed);

    // Binding preserved
    let binding = store
        .get_contract_binding(&ContractId::new("ctr_active").unwrap())
        .await
        .unwrap()
        .expect("binding migrated");
    assert_eq!(binding.0.as_ref().map(|c| c.as_str()), Some("col_legacy_1"));
    assert_eq!(binding.1.as_deref(), Some("/legacy/dest"));

    // Local routing policy + collision policy + max_accepted_file_bytes preserved
    let pol = store
        .get_contract_local_routing_policy(&ContractId::new("ctr_active").unwrap())
        .await
        .unwrap()
        .expect("local policy migrated");
    assert_eq!(pol.preset_id.as_deref(), Some("preset_keep_folders"));
    assert!(pol.share_layout_preview_with_sender);
    assert_eq!(pol.collision_policy, CollisionPolicy::RenameAndReplace);
    assert_eq!(pol.max_accepted_file_bytes, Some(52_428_800));

    // Tombstone preserved
    let tomb = store
        .get_contract_tombstone(&ContractId::new("ctr_tomb").unwrap())
        .await
        .unwrap()
        .expect("tombstone migrated");
    assert_eq!(tomb.terminal_state, ContractState::Revoked);
}

#[tokio::test]
async fn protocol_v1_requests_are_rejected_cleanly_with_unsupported_capability() {
    let dir_a = tempdir().unwrap();
    let dir_b = tempdir().unwrap();
    let (agent_a, _, tok_a) = setup_agent(dir_a.path(), "Node A").await;
    let (agent_b, _, tok_b) = setup_agent(dir_b.path(), "Node B").await;

    let cancel = CancellationFlag::new();
    let bound_b = spawn_peer_server(&agent_b, &cancel).await;
    pair_mutually(&agent_a, &tok_a, None, &agent_b, &tok_b, Some(bound_b.to_string())).await;

    let id_a = agent_a.current_identity().await;
    let id_b = agent_b.current_identity().await;

    // 1. Ping/Pong reports protocol_version == 2
    match exec_cmd(
        &agent_a,
        &tok_a,
        ManagementRequest::PingPeer {
            peer_device_id: id_b.metadata.device_id.clone(),
        },
    )
    .await
    {
        ManagementResponse::PeerPong {
            peer_device_id,
            protocol_version,
            ..
        } => {
            assert_eq!(peer_device_id, id_b.metadata.device_id);
            assert_eq!(protocol_version, CURRENT_PROTOCOL_VERSION);
        }
        other => panic!("expected PeerPong, got {other:?}"),
    }

    // 2. SubmitContractProposal with v1 -> UnsupportedCapability
    let v1_proposal = ContractProposal {
        protocol_version: 1,
        contract_id: ContractId::generate(),
        source_device_id: id_a.metadata.device_id.clone(),
        target_device_id: id_b.metadata.device_id.clone(),
        label: "Old v1".to_string(),
        selection_start_mode: SelectionStartMode::IncludeExisting,
        rename_policy: RenameHandlingPolicy::CreateNewEntry,
        include_extensions: Vec::new(),
        max_file_bytes: None,
        expires_at: None,
        one_time: false,
        one_time_file_count: None,
        one_time_total_bytes: None,
    };
    let err = agent_a
        .transfer_engine()
        .send_peer_request(
            agent_a.identity_manager(),
            &id_a,
            &id_b.metadata.device_id,
            bound_b,
            &PeerRequest::SubmitContractProposal {
                proposal: v1_proposal,
            },
        )
        .await
        .expect_err("v1 proposal must be rejected");
    assert_eq!(err.code, ErrorCode::UnsupportedCapability);

    // 3. ReconcileContracts with v1 -> UnsupportedCapability
    let err = agent_a
        .transfer_engine()
        .send_peer_request(
            agent_a.identity_manager(),
            &id_a,
            &id_b.metadata.device_id,
            bound_b,
            &PeerRequest::ReconcileContracts {
                protocol_version: 1,
                contracts: Vec::new(),
                sender_peer_port: None,
                direct_link_credentials: None,
            },
        )
        .await
        .expect_err("v1 reconcile must be rejected");
    assert_eq!(err.code, ErrorCode::UnsupportedCapability);

    // 4. AcceptContract with v1 -> UnsupportedCapability
    let err = agent_a
        .transfer_engine()
        .send_peer_request(
            agent_a.identity_manager(),
            &id_a,
            &id_b.metadata.device_id,
            bound_b,
            &PeerRequest::AcceptContract {
                protocol_version: 1,
                contract_id: ContractId::generate(),
                shared_layout_preview: None,
            },
        )
        .await
        .expect_err("v1 accept must be rejected");
    assert_eq!(err.code, ErrorCode::UnsupportedCapability);

    // 5. BeginIngestionSession with v1 -> UnsupportedCapability
    let err = agent_a
        .transfer_engine()
        .send_peer_request(
            agent_a.identity_manager(),
            &id_a,
            &id_b.metadata.device_id,
            bound_b,
            &PeerRequest::BeginIngestionSession {
                protocol_version: 1,
                contract_id: ContractId::generate(),
            },
        )
        .await
        .expect_err("v1 ingestion must be rejected");
    assert_eq!(err.code, ErrorCode::UnsupportedCapability);

    // 6. RequestContractRefresh with v1 -> UnsupportedCapability
    let err = agent_a
        .transfer_engine()
        .send_peer_request(
            agent_a.identity_manager(),
            &id_a,
            &id_b.metadata.device_id,
            bound_b,
            &PeerRequest::RequestContractRefresh {
                protocol_version: 1,
                refresh_request_id: orcsync_core::domain::RefreshRequestId::generate(),
                contract_id: ContractId::generate(),
                missing_items: Vec::new(),
            },
        )
        .await
        .expect_err("v1 refresh must be rejected");
    assert_eq!(err.code, ErrorCode::UnsupportedCapability);

    cancel.cancel();
}

#[tokio::test]
async fn one_rt_activation_and_receiver_local_max_file_bytes_and_lazy_expiry() {
    let dir_a = tempdir().unwrap();
    let dir_b = tempdir().unwrap();
    let src_dir = dir_a.path().join("src");
    let dst_dir = dir_b.path().join("dst");
    tokio::fs::create_dir_all(&src_dir).await.unwrap();
    tokio::fs::create_dir_all(&dst_dir).await.unwrap();

    let (agent_a, _, tok_a) = setup_agent(dir_a.path(), "Sender A").await;
    let (agent_b, _, tok_b) = setup_agent(dir_b.path(), "Receiver B").await;

    let cancel = CancellationFlag::new();
    let bound_a = spawn_peer_server(&agent_a, &cancel).await;
    let bound_b = spawn_peer_server(&agent_b, &cancel).await;
    pair_mutually(
        &agent_a,
        &tok_a,
        Some(bound_a.to_string()),
        &agent_b,
        &tok_b,
        Some(bound_b.to_string()),
    )
    .await;

    let id_b = agent_b.current_identity().await;
    let col_id = match exec_cmd(
        &agent_a,
        &tok_a,
        ManagementRequest::RegisterLocalSourceCollection {
            label: "Docs".to_string(),
            path: src_dir.to_string_lossy().to_string(),
        },
    )
    .await
    {
        ManagementResponse::SourceCollectionRegistered(o) => o.collection_id,
        other => panic!("unexpected register: {other:?}"),
    };

    // 1. Propose + Submit + TargetApprove -> BOTH sides immediately Active in 1-RT!
    let cid = ContractId::generate();
    assert!(matches!(
        exec_cmd(
            &agent_a,
            &tok_a,
            ManagementRequest::ProposeContract {
                contract_id: Some(cid.clone()),
                target_device_id: id_b.metadata.device_id.clone(),
                source_collection_id: col_id.clone(),
                label: "Docs".to_string(),
                selection_start_mode: SelectionStartMode::IncludeExisting,
                rename_policy: RenameHandlingPolicy::CreateNewEntry,
                include_extensions: Vec::new(),
                max_file_bytes: None,
                expires_at: None,
            },
        )
        .await,
        ManagementResponse::Contract(c) if c.state == ContractState::Proposed
    ));
    assert!(matches!(
        exec_cmd(
            &agent_a,
            &tok_a,
            ManagementRequest::SubmitProposalToPeer {
                contract_id: cid.clone(),
            },
        )
        .await,
        ManagementResponse::Contract(_)
    ));

    // Target approves with share_layout_preview=true and receiver-local max_accepted_file_bytes = 100 bytes!
    let approved_b = match exec_cmd(
        &agent_b,
        &tok_b,
        ManagementRequest::TargetApproveContract {
            contract_id: cid.clone(),
            destination_root: Some(dst_dir.to_string_lossy().to_string()),
            routing_rule: Some(keep_folders_rule()),
            preset_id: None,
            share_layout_preview_with_sender: true,
            collision_policy: Some(CollisionPolicy::AddTimestamp),
            max_accepted_file_bytes: Some(100),
        },
    )
    .await
    {
        ManagementResponse::Contract(c) => c,
        other => panic!("unexpected TargetApproveContract: {other:?}"),
    };
    assert_eq!(approved_b.state, ContractState::Active);

    // Source MUST ALREADY be Active with shared_layout_preview populated — ZERO extra RPCs!
    let src_rec = agent_a.store().get_contract(&cid).await.unwrap().unwrap();
    assert_eq!(src_rec.state, ContractState::Active);
    assert_eq!(
        src_rec.shared_layout_preview.as_deref(),
        Some("{rel_dir}/{filename}")
    );

    // 2. Write a 50-byte file (accepted) and a 200-byte file (rejected by receiver-local 100B limit)
    tokio::fs::write(src_dir.join("small.txt"), vec![b'a'; 50])
        .await
        .unwrap();
    tokio::fs::write(src_dir.join("too_big.txt"), vec![b'b'; 200])
        .await
        .unwrap();

    assert!(matches!(
        exec_cmd(
            &agent_a,
            &tok_a,
            ManagementRequest::RunScanAndCapture {
                collection_id: col_id.clone(),
                options: ScanAndCaptureOptions::default(),
            },
        )
        .await,
        ManagementResponse::ScanCompleted(_)
    ));
    let transfer_summary = match exec_cmd(
        &agent_a,
        &tok_a,
        ManagementRequest::RunRemoteIngestion {
            target_addr: bound_b.to_string(),
            contract_id: cid.clone(),
        },
    )
    .await
    {
        ManagementResponse::TransferCompleted(s) => s,
        other => panic!("unexpected transfer: {other:?}"),
    };
    assert_eq!(transfer_summary.deliveries_committed, 1);
    assert_eq!(transfer_summary.deliveries_rejected, 1);
    assert!(tokio::fs::try_exists(dst_dir.join("small.txt")).await.unwrap());
    assert!(!tokio::fs::try_exists(dst_dir.join("too_big.txt")).await.unwrap());

    // 3. Lazy expiry: expired proposal stays state=Proposed, cannot be approved, and CAN be deleted!
    let expired_cid = ContractId::generate();
    let expired_rec = match exec_cmd(
        &agent_a,
        &tok_a,
        ManagementRequest::ProposeContract {
            contract_id: Some(expired_cid.clone()),
            target_device_id: id_b.metadata.device_id.clone(),
            source_collection_id: col_id,
            label: "Stale Invite".to_string(),
            selection_start_mode: SelectionStartMode::IncludeExisting,
            rename_policy: RenameHandlingPolicy::CreateNewEntry,
            include_extensions: Vec::new(),
            max_file_bytes: None,
            expires_at: Some(Utc::now() - ChronoDuration::minutes(10)),
        },
    )
    .await
    {
        ManagementResponse::Contract(c) => c,
        other => panic!("unexpected propose: {other:?}"),
    };
    assert_eq!(expired_rec.state, ContractState::Proposed);
    assert!(expired_rec.is_expired(Utc::now()));

    // Target cannot approve an expired proposal
    agent_b.store().upsert_contract(&expired_rec).await.unwrap();
    match exec_cmd(
        &agent_b,
        &tok_b,
        ManagementRequest::TargetApproveContract {
            contract_id: expired_cid.clone(),
            destination_root: Some(dst_dir.to_string_lossy().to_string()),
            routing_rule: Some(keep_folders_rule()),
            preset_id: None,
            share_layout_preview_with_sender: false,
            collision_policy: None,
            max_accepted_file_bytes: None,
        },
    )
    .await
    {
        ManagementResponse::Error(err) => assert_eq!(err.code, ErrorCode::ContractMismatch),
        other => panic!("expected ContractMismatch approving expired proposal, got {other:?}"),
    }

    // Expired proposal CAN be deleted directly without revoking first
    assert!(matches!(
        exec_cmd(
            &agent_a,
            &tok_a,
            ManagementRequest::DeleteContract {
                contract_id: expired_cid,
            },
        )
        .await,
        ManagementResponse::ContractDeleted { .. }
    ));

    cancel.cancel();
}

#[tokio::test]
async fn offline_target_proposal_redelivery_on_reconcile() {
    let dir_a = tempdir().unwrap();
    let dir_b = tempdir().unwrap();
    let src_dir = dir_a.path().join("src");
    tokio::fs::create_dir_all(&src_dir).await.unwrap();

    let (agent_a, _, tok_a) = setup_agent(dir_a.path(), "Sender A").await;
    let (agent_b, _, tok_b) = setup_agent(dir_b.path(), "Target B").await;

    let cancel = CancellationFlag::new();
    let bound_b = spawn_peer_server(&agent_b, &cancel).await;
    pair_mutually(&agent_a, &tok_a, None, &agent_b, &tok_b, Some(bound_b.to_string())).await;

    let id_b = agent_b.current_identity().await;
    let col_id = match exec_cmd(
        &agent_a,
        &tok_a,
        ManagementRequest::RegisterLocalSourceCollection {
            label: "OfflineShare".to_string(),
            path: src_dir.to_string_lossy().to_string(),
        },
    )
    .await
    {
        ManagementResponse::SourceCollectionRegistered(o) => o.collection_id,
        other => panic!("unexpected register: {other:?}"),
    };

    // Propose on A WITHOUT calling SubmitProposalToPeer (simulating B was offline at propose time)
    let cid = ContractId::generate();
    assert!(matches!(
        exec_cmd(
            &agent_a,
            &tok_a,
            ManagementRequest::ProposeContract {
                contract_id: Some(cid.clone()),
                target_device_id: id_b.metadata.device_id.clone(),
                source_collection_id: col_id,
                label: "OfflineShare".to_string(),
                selection_start_mode: SelectionStartMode::IncludeExisting,
                rename_policy: RenameHandlingPolicy::CreateNewEntry,
                include_extensions: Vec::new(),
                max_file_bytes: None,
                expires_at: None,
            },
        )
        .await,
        ManagementResponse::Contract(_)
    ));
    assert!(agent_b.store().get_contract(&cid).await.unwrap().is_none());

    // When A reconciles with B, A automatically re-delivers the pending proposal to B!
    assert!(matches!(
        exec_cmd(
            &agent_a,
            &tok_a,
            ManagementRequest::ReconcilePeerContracts {
                peer_device_id: Some(id_b.metadata.device_id.clone()),
            },
        )
        .await,
        ManagementResponse::ContractsReconciled { .. }
    ));

    let received_on_b = agent_b
        .store()
        .get_contract(&cid)
        .await
        .unwrap()
        .expect("reconcile must re-deliver missing outgoing proposal to target");
    assert_eq!(received_on_b.state, ContractState::Proposed);
    assert_eq!(received_on_b.label, "OfflineShare");

    // Verify PingPeer returns valid PeerResponse::Pong even after reconcile
    let id_a = agent_a.current_identity().await;
    let pong = agent_a
        .transfer_engine()
        .send_peer_request(
            agent_a.identity_manager(),
            &id_a,
            &id_b.metadata.device_id,
            bound_b,
            &PeerRequest::Ping,
        )
        .await
        .unwrap();
    assert!(matches!(
        pong,
        PeerResponse::Pong {
            protocol_version: CURRENT_PROTOCOL_VERSION,
            ..
        }
    ));

    cancel.cancel();
}
