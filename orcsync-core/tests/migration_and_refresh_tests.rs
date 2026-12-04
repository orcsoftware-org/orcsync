//! ADR-0002 integration tests: Post-Sync Destination & Structure Migration (Phases 1–2)
//! and Optional Sender Refresh (Phase 4).

use chrono::Utc;
use orcsync_core::contracts::{
    ContractDocument, SourceMappingOffer, TargetMappingTerms, CURRENT_CONTRACT_SCHEMA_VERSION,
    CURRENT_PROTOCOL_VERSION,
};
use orcsync_core::domain::{
    ContractId, DurabilityGuarantee, ErrorCode, MappingId, MigrationJobStatus,
    MissingMetadataPolicy, NaiveTimestampPolicy, RenameHandlingPolicy, SelectionStartMode,
    TargetNamingPolicy,
};
use orcsync_core::management::{ManagementRequest, ManagementResponse, OrcsyncAgent};
use orcsync_core::migration::MigrationFaultPoint;
use orcsync_core::observation::ScanAndCaptureOptions;
use orcsync_core::platform::{CancellationFlag, TargetAdapter, RESERVED_INTERNAL_NAMESPACE};
use orcsync_core::routing::{RoutingRule, CURRENT_ROUTING_TEMPLATE_VERSION};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tempfile::TempDir;

mod common;

use common::{by_category_rule, exec_cmd, keep_folders_rule, setup_agent, wait_for_migration_done};

/// Helper: registers a local source folder, approves + activates a loopback contract on the same
/// node (source == target), scans, and ingests all files into `initial_root` using `initial_rule`.
async fn create_and_ingest_local_sync(
    agent: &OrcsyncAgent,
    token: &str,
    src_dir: &Path,
    initial_root: &Path,
    initial_rule: RoutingRule,
    selection_start_mode: SelectionStartMode,
) -> (ContractId, MappingId) {
    let device_id = agent.current_identity().await.metadata.device_id;
    let reg = exec_cmd(
        agent,
        token,
        ManagementRequest::RegisterLocalSourceCollection {
            label: "Test Source".to_string(),
            path: src_dir.to_string_lossy().to_string(),
        },
    )
    .await;
    let col_id = match reg {
        ManagementResponse::SourceCollectionRegistered(c) => c.collection_id,
        other => panic!("Unexpected register response: {other:?}"),
    };

    let contract_id = ContractId::generate();
    let mapping_id = MappingId::generate();
    let source_peer_id = orcsync_core::domain::DeviceId::generate();
    let proposal = ContractDocument {
        schema_version: CURRENT_CONTRACT_SCHEMA_VERSION,
        protocol_version: CURRENT_PROTOCOL_VERSION,
        contract_id: contract_id.clone(),
        revision: 1,
        source_device_id: source_peer_id,
        target_device_id: device_id.clone(),
        expires_at: Some(Utc::now() + chrono::Duration::days(7)),
        source_mappings: vec![SourceMappingOffer {
            mapping_id: mapping_id.clone(),
            label: "Screenshots".to_string(),
            selection_start_mode,
            rename_policy: RenameHandlingPolicy::CreateNewEntry,
            include_extensions: Vec::new(),
            max_file_bytes: None,
            offered_metadata_fields: vec!["fs.mtime".to_string(), "exif.capture_time".to_string()],
        }],
        target_terms: BTreeMap::new(),
    };

    let mut local_source_bindings = BTreeMap::new();
    local_source_bindings.insert(mapping_id.clone(), col_id.clone());
    let resp = exec_cmd(
        agent,
        token,
        ManagementRequest::ProposeContract {
            proposal: proposal.clone(),
            local_source_bindings,
        },
    )
    .await;
    assert!(matches!(resp, ManagementResponse::ContractRevision(_)));

    let mut guarantees = BTreeSet::new();
    guarantees.insert(DurabilityGuarantee::AtomicVisibility);
    guarantees.insert(DurabilityGuarantee::PowerLossDurable);
    guarantees.insert(DurabilityGuarantee::ReadBackVerified);

    let mut target_terms = BTreeMap::new();
    target_terms.insert(
        mapping_id.clone(),
        TargetMappingTerms {
            mapping_id: mapping_id.clone(),
            routing_rule: None,
            required_guarantees: guarantees,
            naming_policy: TargetNamingPolicy::default(),
            max_accepted_file_bytes: None,
        },
    );
    let mut local_target_endpoints = BTreeMap::new();
    local_target_endpoints.insert(
        mapping_id.clone(),
        initial_root.to_string_lossy().to_string(),
    );
    let mut local_routing_rules = BTreeMap::new();
    local_routing_rules.insert(mapping_id.clone(), initial_rule);

    let approved = exec_cmd(
        agent,
        token,
        ManagementRequest::TargetApproveContract {
            proposal,
            target_terms,
            local_target_endpoints,
            local_routing_rules,
            preset_id: None,
            share_layout_preview_with_sender: false,
            collision_policy: None,
        },
    )
    .await;
    let approved_rev = match approved {
        ManagementResponse::ContractRevision(r) => r,
        other => panic!("Unexpected approve response: {other:?}"),
    };
    let approved_doc =
        orcsync_core::contracts::ContractManager::parse_stored_document(&approved_rev).unwrap();

    let confirmed = exec_cmd(
        agent,
        token,
        ManagementRequest::SourceConfirmContract {
            completed_doc: approved_doc,
            expected_target_digest: approved_rev.document_digest,
        },
    )
    .await;
    let confirmed_rev = match confirmed {
        ManagementResponse::ContractRevision(r) => r,
        other => panic!("Unexpected confirm response: {other:?}"),
    };
    let activated = exec_cmd(
        agent,
        token,
        ManagementRequest::TargetActivateConfirmedContract {
            contract_id: contract_id.clone(),
            revision: 1,
            confirmed_digest: confirmed_rev.document_digest,
        },
    )
    .await;
    assert!(matches!(activated, ManagementResponse::ContractRevision(_)));

    let scan = exec_cmd(
        agent,
        token,
        ManagementRequest::RunScanAndCapture {
            collection_id: col_id,
            options: ScanAndCaptureOptions::default(),
        },
    )
    .await;
    assert!(matches!(scan, ManagementResponse::ScanCompleted(_)));

    let ingest = exec_cmd(
        agent,
        token,
        ManagementRequest::RunLocalIngestion {
            contract_id: contract_id.clone(),
            revision: 1,
        },
    )
    .await;
    match ingest {
        ManagementResponse::TransferCompleted(s) => {
            assert!(s.deliveries_committed > 0, "expected committed deliveries");
        }
        other => panic!("Unexpected ingest response: {other:?}"),
    }

    (contract_id, mapping_id)
}

#[tokio::test]
async fn e1_e12_destination_and_rule_change_migrates_updates_ledger_prunes_empty_dirs_and_preserves_user_files()
{
    let tmp = TempDir::new().unwrap();
    let (agent, _default_adapter, token) = setup_agent(&tmp.path().join("node"), "Linux PC").await;

    let src_dir = tmp.path().join("src");
    tokio::fs::create_dir_all(src_dir.join("sub")).await.unwrap();
    tokio::fs::write(src_dir.join("sub/shot1.jpg"), b"fake-jpeg-bytes-1")
        .await
        .unwrap();
    tokio::fs::write(src_dir.join("notes.txt"), b"hello-document")
        .await
        .unwrap();

    let root_a = tmp.path().join("RootA");
    let root_b = tmp.path().join("RootB");
    tokio::fs::create_dir_all(&root_a).await.unwrap();
    tokio::fs::create_dir_all(&root_b).await.unwrap();

    let (contract_id, _) = create_and_ingest_local_sync(
        &agent,
        &token,
        &src_dir,
        &root_a,
        keep_folders_rule(),
        SelectionStartMode::IncludeExisting,
    )
    .await;

    assert!(root_a.join("sub/shot1.jpg").exists());
    assert!(root_a.join("notes.txt").exists());

    // Place an unrelated user file in RootA/keep_dir so E12 verifies it is never deleted,
    // while RootA/sub becomes completely empty and IS pruned (and RootA itself stays intact).
    tokio::fs::create_dir_all(root_a.join("user_stuff"))
        .await
        .unwrap();
    tokio::fs::write(root_a.join("user_stuff/.nomedia"), b"user")
        .await
        .unwrap();

    // Update BOTH destination root (RootA -> RootB) and organization rule (keep_folders -> by_category)
    let resp = exec_cmd(
        &agent,
        &token,
        ManagementRequest::UpdateContractLocalPolicy {
            contract_id: contract_id.clone(),
            destination_root: Some(root_b.to_string_lossy().to_string()),
            preset_id: Some("custom_reorg".to_string()),
            routing_rule: Some(by_category_rule()),
            share_layout_preview_with_sender: None,
            collision_policy: None,
        },
    )
    .await;
    match resp {
        ManagementResponse::ContractLocalPolicy { migration, .. } => {
            let m = migration.expect("expected migration status on policy update");
            assert_eq!(m.sync_state, "migrating");
        }
        other => panic!("Unexpected update policy response: {other:?}"),
    }

    wait_for_migration_done(&agent, &contract_id).await;

    let status = agent
        .migration_engine()
        .get_contract_status(&contract_id)
        .await
        .unwrap();
    assert_eq!(status.sync_state, "in_sync");
    let job = status.job.unwrap();
    assert_eq!(job.status, MigrationJobStatus::Completed);
    assert_eq!(job.moved_count, 2);
    assert_eq!(job.missing_count, 0);

    // Files are now at new root + new structure, old files unlinked, empty `RootA/sub` pruned,
    // `RootA` itself and `RootA/user_stuff/.nomedia` untouched!
    assert!(root_b.join("PHOTO/reorg/shot1.jpg").exists());
    assert!(root_b.join("DOCUMENT/reorg/notes.txt").exists());
    assert!(!root_a.join("sub/shot1.jpg").exists());
    assert!(!root_a.join("notes.txt").exists());
    assert!(!root_a.join("sub").exists(), "empty generated subdir should be pruned");
    assert!(root_a.exists(), "old root itself must NEVER be deleted");
    assert!(root_a.join("user_stuff/.nomedia").exists());

    // Ledger & v2 sidecars updated; export_committed_entry works from new root!
    let entries = agent
        .store()
        .list_archive_entries_for_contract(&contract_id)
        .await
        .unwrap();
    assert_eq!(entries.len(), 2);
    for e in &entries {
        assert_eq!(e.storage_root, root_b.to_string_lossy());
        assert!(e.migrated_at.is_some());
        let sidecar = root_b
            .join(RESERVED_INTERNAL_NAMESPACE)
            .join("recovery")
            .join(format!("{}.json", e.archive_entry_id));
        assert!(sidecar.exists(), "v2 sidecar must exist at target root");
        let old_sidecar = root_a
            .join(RESERVED_INTERNAL_NAMESPACE)
            .join("recovery")
            .join(format!("{}.json", e.archive_entry_id));
        assert!(!old_sidecar.exists(), "old sidecar should be removed after cross-root move");

        let export_path = tmp.path().join("exported").join(format!("{}.bin", e.archive_entry_id));
        let exp = agent
            .archive_manager()
            .export_committed_entry(&e.archive_entry_id, &export_path)
            .await
            .unwrap();
        assert_eq!(exp.archive_entry_id, e.archive_entry_id);
        assert!(export_path.exists());
    }
}

#[tokio::test]
async fn e2_e3_consecutive_reconfig_a_to_b_to_c_and_forced_cross_fs_copy() {
    let tmp = TempDir::new().unwrap();
    let (agent, _, token) = setup_agent(&tmp.path().join("node"), "Linux PC").await;
    // Force cross-FS staging copy path (E3)
    agent.migration_engine().set_force_exdev(true);

    let src_dir = tmp.path().join("src");
    tokio::fs::create_dir_all(&src_dir).await.unwrap();
    tokio::fs::write(src_dir.join("a.jpg"), b"image-bytes-a").await.unwrap();
    tokio::fs::write(src_dir.join("b.jpg"), b"image-bytes-b").await.unwrap();

    let root_a = tmp.path().join("A");
    let root_b = tmp.path().join("B");
    let root_c = tmp.path().join("C");
    tokio::fs::create_dir_all(&root_a).await.unwrap();
    tokio::fs::create_dir_all(&root_b).await.unwrap();
    tokio::fs::create_dir_all(&root_c).await.unwrap();

    let (contract_id, _) = create_and_ingest_local_sync(
        &agent,
        &token,
        &src_dir,
        &root_a,
        keep_folders_rule(),
        SelectionStartMode::IncludeExisting,
    )
    .await;

    // Trigger A -> B then immediately B -> C
    let _ = exec_cmd(
        &agent,
        &token,
        ManagementRequest::UpdateContractTargetRoot {
            contract_id: contract_id.clone(),
            archive_root: root_b.to_string_lossy().to_string(),
        },
    )
    .await;
    let _ = exec_cmd(
        &agent,
        &token,
        ManagementRequest::UpdateContractTargetRoot {
            contract_id: contract_id.clone(),
            archive_root: root_c.to_string_lossy().to_string(),
        },
    )
    .await;

    wait_for_migration_done(&agent, &contract_id).await;

    let status = agent
        .migration_engine()
        .get_contract_status(&contract_id)
        .await
        .unwrap();
    assert_eq!(status.sync_state, "in_sync");
    assert!(root_c.join("a.jpg").exists());
    assert!(root_c.join("b.jpg").exists());
    assert!(!root_a.join("a.jpg").exists());
    assert!(!root_b.join("a.jpg").exists());
}

#[tokio::test]
async fn e6_unrelated_file_at_target_is_never_overwritten_and_disambiguated() {
    let tmp = TempDir::new().unwrap();
    let (agent, _, token) = setup_agent(&tmp.path().join("node"), "Linux PC").await;

    let src_dir = tmp.path().join("src");
    tokio::fs::create_dir_all(&src_dir).await.unwrap();
    tokio::fs::write(src_dir.join("photo.jpg"), b"synced-photo-bytes")
        .await
        .unwrap();

    let root_a = tmp.path().join("RootA");
    let root_b = tmp.path().join("RootB");
    tokio::fs::create_dir_all(&root_a).await.unwrap();
    tokio::fs::create_dir_all(&root_b).await.unwrap();

    // Pre-place an unrelated file at RootB/photo.jpg!
    tokio::fs::write(root_b.join("photo.jpg"), b"precious-unrelated-user-file")
        .await
        .unwrap();

    let (contract_id, _) = create_and_ingest_local_sync(
        &agent,
        &token,
        &src_dir,
        &root_a,
        keep_folders_rule(),
        SelectionStartMode::IncludeExisting,
    )
    .await;

    let _ = exec_cmd(
        &agent,
        &token,
        ManagementRequest::UpdateContractTargetRoot {
            contract_id: contract_id.clone(),
            archive_root: root_b.to_string_lossy().to_string(),
        },
    )
    .await;
    wait_for_migration_done(&agent, &contract_id).await;

    // Unrelated user file MUST remain untouched!
    let untouched = tokio::fs::read(root_b.join("photo.jpg")).await.unwrap();
    assert_eq!(untouched, b"precious-unrelated-user-file");

    let status = agent
        .migration_engine()
        .get_contract_status(&contract_id)
        .await
        .unwrap();
    let job = status.job.unwrap();
    assert_eq!(job.status, MigrationJobStatus::Completed);
    assert_eq!(job.conflict_count, 1);
    assert_eq!(job.moved_count, 1);

    let entries = agent
        .store()
        .list_archive_entries_for_contract(&contract_id)
        .await
        .unwrap();
    assert_eq!(entries.len(), 1);
    assert!(entries[0].routed_relative_path.contains("__"));
    assert!(root_b.join(&entries[0].routed_relative_path).exists());
}

#[tokio::test]
async fn e7_shared_content_refcount_preserves_source_copy_for_other_contract() {
    let tmp = TempDir::new().unwrap();
    let (agent, _, token) = setup_agent(&tmp.path().join("node"), "Linux PC").await;

    let src_dir = tmp.path().join("src");
    tokio::fs::create_dir_all(&src_dir).await.unwrap();
    tokio::fs::write(src_dir.join("shared.jpg"), b"shared-content-bytes")
        .await
        .unwrap();

    let root_shared = tmp.path().join("SharedRoot");
    let root_new = tmp.path().join("NewRoot");
    tokio::fs::create_dir_all(&root_shared).await.unwrap();
    tokio::fs::create_dir_all(&root_new).await.unwrap();

    let (contract_1, _) = create_and_ingest_local_sync(
        &agent,
        &token,
        &src_dir,
        &root_shared,
        keep_folders_rule(),
        SelectionStartMode::IncludeExisting,
    )
    .await;
    let (_contract_2, _) = create_and_ingest_local_sync(
        &agent,
        &token,
        &src_dir,
        &root_shared,
        keep_folders_rule(),
        SelectionStartMode::IncludeExisting,
    )
    .await;

    // Migrate contract_1 away from root_shared -> root_new.
    // Because contract_2 still references root_shared/shared.jpg, the original copy MUST NOT be unlinked!
    let _ = exec_cmd(
        &agent,
        &token,
        ManagementRequest::UpdateContractTargetRoot {
            contract_id: contract_1.clone(),
            archive_root: root_new.to_string_lossy().to_string(),
        },
    )
    .await;
    wait_for_migration_done(&agent, &contract_1).await;

    assert!(root_new.join("shared.jpg").exists());
    assert!(
        root_shared.join("shared.jpg").exists(),
        "source copy must be preserved when another contract still references it"
    );
}

#[tokio::test]
async fn e8_migration_coordinator_blocks_migrating_contract_only() {
    let tmp = TempDir::new().unwrap();
    let (agent, _, _) = setup_agent(&tmp.path().join("node"), "Linux PC").await;
    let coord = agent.migration_coordinator();

    let c1 = ContractId::generate();
    let c2 = ContractId::generate();
    let gate = coord
        .acquire_migration_gate(&c1, CancellationFlag::new(), Duration::from_secs(1))
        .await;

    // Incoming traffic for c1 is rejected with retryable UnavailableSource
    let err = coord.check_incoming_allowed(&c1).await.unwrap_err();
    assert_eq!(err.code, ErrorCode::UnavailableSource);
    assert_eq!(err.disposition, orcsync_core::domain::ErrorDisposition::Retryable);

    // Unrelated contract c2 is completely unaffected!
    assert!(coord.check_incoming_allowed(&c2).await.is_ok());

    drop(gate);
    assert!(coord.check_incoming_allowed(&c1).await.is_ok());
}

#[tokio::test]
async fn e9_crash_recovery_fault_injection_resumes_cleanly_at_every_boundary() {
    for fault in [
        MigrationFaultPoint::AfterCopyBeforePublish,
        MigrationFaultPoint::AfterPublishBeforeLedgerCommit,
        MigrationFaultPoint::AfterLedgerCommitBeforeSourceUnlink,
    ] {
        let tmp = TempDir::new().unwrap();
        let (agent, _, token) = setup_agent(&tmp.path().join("node"), "Linux PC").await;
        agent.migration_engine().set_force_exdev(true);

        let src_dir = tmp.path().join("src");
        tokio::fs::create_dir_all(&src_dir).await.unwrap();
        tokio::fs::write(src_dir.join("crash_test.jpg"), b"crash-safe-payload")
            .await
            .unwrap();

        let root_a = tmp.path().join("RootA");
        let root_b = tmp.path().join("RootB");
        tokio::fs::create_dir_all(&root_a).await.unwrap();
        tokio::fs::create_dir_all(&root_b).await.unwrap();

        let (contract_id, mapping_id) = create_and_ingest_local_sync(
            &agent,
            &token,
            &src_dir,
            &root_a,
            keep_folders_rule(),
            SelectionStartMode::IncludeExisting,
        )
        .await;

        // Switch root binding & policy history directly, then plan + execute with injected crash
        agent
            .store()
            .bind_contract_mapping_local(
                &contract_id,
                &mapping_id,
                None,
                Some(&root_b.to_string_lossy()),
            )
            .await
            .unwrap();
        let _ = agent
            .migration_engine()
            .record_policy_change(
                &contract_id,
                &mapping_id,
                Some(&root_b.to_string_lossy()),
                None,
                &keep_folders_rule(),
            )
            .await
            .unwrap();

        let planned = agent
            .migration_engine()
            .validate_contract(&contract_id, false)
            .await
            .unwrap();
        let job_id = planned.job.unwrap().job_id;

        agent.migration_engine().set_fault_point(Some(fault)).await;
        let err = agent
            .migration_engine()
            .execute_migration_job(&job_id, CancellationFlag::new())
            .await
            .unwrap_err();
        assert!(err.message.contains("Simulated migration fault"));

        // Clear fault and resume the interrupted job!
        agent.migration_engine().set_fault_point(None).await;
        let resumed = agent
            .migration_engine()
            .execute_migration_job(&job_id, CancellationFlag::new())
            .await
            .unwrap();
        assert_eq!(resumed.sync_state, "in_sync", "failed resume for {fault:?}");
        assert!(root_b.join("crash_test.jpg").exists(), "target missing after resume for {fault:?}");
        assert!(!root_a.join("crash_test.jpg").exists(), "old source still present after resume for {fault:?}");

        let entries = agent
            .store()
            .list_archive_entries_for_contract(&contract_id)
            .await
            .unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].storage_root, root_b.to_string_lossy());
    }
}

#[tokio::test]
async fn e10_e11_missing_files_and_unroutable_entries_handled_gracefully() {
    let tmp = TempDir::new().unwrap();
    let (agent, _, token) = setup_agent(&tmp.path().join("node"), "Linux PC").await;

    let src_dir = tmp.path().join("src");
    tokio::fs::create_dir_all(&src_dir).await.unwrap();
    tokio::fs::write(src_dir.join("present.jpg"), b"present-bytes")
        .await
        .unwrap();
    tokio::fs::write(src_dir.join("deleted_later.jpg"), b"deleted-later-bytes")
        .await
        .unwrap();

    let root_a = tmp.path().join("RootA");
    let root_b = tmp.path().join("RootB");
    tokio::fs::create_dir_all(&root_a).await.unwrap();
    tokio::fs::create_dir_all(&root_b).await.unwrap();

    let (contract_id, _) = create_and_ingest_local_sync(
        &agent,
        &token,
        &src_dir,
        &root_a,
        keep_folders_rule(),
        SelectionStartMode::IncludeExisting,
    )
    .await;

    // User externally deletes one file before migrating (E10)
    tokio::fs::remove_file(root_a.join("deleted_later.jpg"))
        .await
        .unwrap();

    let _ = exec_cmd(
        &agent,
        &token,
        ManagementRequest::UpdateContractTargetRoot {
            contract_id: contract_id.clone(),
            archive_root: root_b.to_string_lossy().to_string(),
        },
    )
    .await;
    wait_for_migration_done(&agent, &contract_id).await;

    let status = agent
        .migration_engine()
        .get_contract_status(&contract_id)
        .await
        .unwrap();
    assert_eq!(status.sync_state, "completed_with_missing");
    let job = status.job.unwrap();
    assert_eq!(job.moved_count, 1);
    assert_eq!(job.missing_count, 1);
    assert!(root_b.join("present.jpg").exists());

    // Now switch to a rule with DeferWithReason on missing EXIF capture_time (no fallback fields) -> E11 unroutable
    let strict_exif_rule = RoutingRule {
        template_version: CURRENT_ROUTING_TEMPLATE_VERSION,
        template: "{yyyy}/{filename}".to_string(),
        primary_timestamp_field: "exif.capture_time".to_string(),
        fallback_timestamp_fields: vec![],
        naive_timestamp_policy: NaiveTimestampPolicy::AssumeUtc,
        calendar_timezone: "UTC".to_string(),
        missing_metadata_policy: MissingMetadataPolicy::DeferWithReason(
            "Missing EXIF capture date".to_string(),
        ),
        category_overrides: BTreeMap::new(),
    };
    let _ = exec_cmd(
        &agent,
        &token,
        ManagementRequest::UpdateContractLocalPolicy {
            contract_id: contract_id.clone(),
            destination_root: None,
            preset_id: None,
            routing_rule: Some(strict_exif_rule),
            share_layout_preview_with_sender: None,
            collision_policy: None,
        },
    )
    .await;
    wait_for_migration_done(&agent, &contract_id).await;

    let status2 = agent
        .migration_engine()
        .get_contract_status(&contract_id)
        .await
        .unwrap();
    let job2 = status2.job.unwrap();
    assert_eq!(job2.unroutable_count, 2);
    // File stays safely untouched at RootB/present.jpg!
    assert!(root_b.join("present.jpg").exists());
}

#[tokio::test]
async fn e13_insufficient_disk_space_fails_fast_without_touching_source() {
    let tmp = TempDir::new().unwrap();
    let (agent, default_adapter, token) = setup_agent(&tmp.path().join("node"), "Linux PC").await;
    agent.migration_engine().set_force_exdev(true);

    let src_dir = tmp.path().join("src");
    tokio::fs::create_dir_all(&src_dir).await.unwrap();
    tokio::fs::write(src_dir.join("big.jpg"), vec![42u8; 4096])
        .await
        .unwrap();

    let root_a = tmp.path().join("RootA");
    tokio::fs::create_dir_all(&root_a).await.unwrap();

    let (contract_id, mapping_id) = create_and_ingest_local_sync(
        &agent,
        &token,
        &src_dir,
        &root_a,
        keep_folders_rule(),
        SelectionStartMode::IncludeExisting,
    )
    .await;

    // Target default_adapter with simulated tiny free space (100 bytes < min_free_bytes)
    default_adapter.set_capacity_override(Some(100)).await;
    let default_root = default_adapter.root_path().unwrap();

    agent
        .store()
        .bind_contract_mapping_local(
            &contract_id,
            &mapping_id,
            None,
            Some(&default_root.to_string_lossy()),
        )
        .await
        .unwrap();
    let _ = agent
        .migration_engine()
        .record_policy_change(
            &contract_id,
            &mapping_id,
            Some(&default_root.to_string_lossy()),
            None,
            &keep_folders_rule(),
        )
        .await
        .unwrap();

    let planned = agent
        .migration_engine()
        .validate_contract(&contract_id, false)
        .await
        .unwrap();
    let job_id = planned.job.unwrap().job_id;
    let err = agent
        .migration_engine()
        .execute_migration_job(&job_id, CancellationFlag::new())
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::InsufficientSpace);

    // Source file and ledger remain completely intact
    assert!(root_a.join("big.jpg").exists());
    let entries = agent
        .store()
        .list_archive_entries_for_contract(&contract_id)
        .await
        .unwrap();
    assert_eq!(entries[0].storage_root, root_a.to_string_lossy());
}

// =============================================================================
// Phase 4: Optional Sender Refresh Flow (E14, E15, E16, E17)
// =============================================================================

async fn setup_paired_mtls_nodes(
    tmp: &Path,
) -> (
    Arc<OrcsyncAgent>,
    String,
    std::net::SocketAddr,
    Arc<OrcsyncAgent>,
    String,
    std::net::SocketAddr,
    CancellationFlag,
) {
    let (src_agent, _, src_tok) = setup_agent(&tmp.join("sender"), "Pixel 6").await;
    let (tgt_agent, _, tgt_tok) = setup_agent(&tmp.join("receiver"), "Linux PC").await;
    let cancel = CancellationFlag::new();

    let src_id = src_agent.current_identity().await;
    let tgt_id = tgt_agent.current_identity().await;

    let src_server = orcsync_core::transfer::PeerTargetServer::new(
        src_id.metadata.device_id.clone(),
        src_agent.store().clone(),
        src_agent.identity_manager().clone(),
        src_agent.archive_manager().clone(),
        orcsync_core::contracts::ReceivingCapabilityManifest::default(),
        64 * 1024,
    )
    .with_migration_coordinator(src_agent.migration_coordinator().clone())
    .with_transfer_engine(src_agent.transfer_engine().clone());
    let (src_addr, _) = src_server
        .spawn_listener(&src_id, "127.0.0.1:0".parse().unwrap(), cancel.clone())
        .await
        .unwrap();
    src_agent.set_peer_bound_addr(src_addr).await;

    let tgt_server = orcsync_core::transfer::PeerTargetServer::new(
        tgt_id.metadata.device_id.clone(),
        tgt_agent.store().clone(),
        tgt_agent.identity_manager().clone(),
        tgt_agent.archive_manager().clone(),
        orcsync_core::contracts::ReceivingCapabilityManifest::default(),
        64 * 1024,
    )
    .with_migration_coordinator(tgt_agent.migration_coordinator().clone())
    .with_transfer_engine(tgt_agent.transfer_engine().clone());
    let (tgt_addr, _) = tgt_server
        .spawn_listener(&tgt_id, "127.0.0.1:0".parse().unwrap(), cancel.clone())
        .await
        .unwrap();
    tgt_agent.set_peer_bound_addr(tgt_addr).await;

    // Pair both devices mutually using GetPairingOffer + ApprovePeerPairing
    let tgt_offer = match exec_cmd(
        &tgt_agent,
        &tgt_tok,
        ManagementRequest::GetPairingOffer {
            endpoint_addr: Some(tgt_addr.to_string()),
        },
    )
    .await
    {
        ManagementResponse::PairingOffer(o) => o,
        other => panic!("tgt pairing offer failed: {other:?}"),
    };
    let src_offer = match exec_cmd(
        &src_agent,
        &src_tok,
        ManagementRequest::GetPairingOffer {
            endpoint_addr: Some(src_addr.to_string()),
        },
    )
    .await
    {
        ManagementResponse::PairingOffer(o) => o,
        other => panic!("src pairing offer failed: {other:?}"),
    };
    let _ = exec_cmd(
        &src_agent,
        &src_tok,
        ManagementRequest::ApprovePeerPairing {
            expected_fingerprint_blake3: tgt_offer.cert_fingerprint_blake3.clone(),
            offer: tgt_offer,
        },
    )
    .await;
    let _ = exec_cmd(
        &tgt_agent,
        &tgt_tok,
        ManagementRequest::ApprovePeerPairing {
            expected_fingerprint_blake3: src_offer.cert_fingerprint_blake3.clone(),
            offer: src_offer,
        },
    )
    .await;

    (src_agent, src_tok, src_addr, tgt_agent, tgt_tok, tgt_addr, cancel)
}

async fn establish_remote_contract_and_sync(
    src_agent: &OrcsyncAgent,
    src_tok: &str,
    tgt_agent: &OrcsyncAgent,
    tgt_tok: &str,
    src_dir: &Path,
    dest_dir: &Path,
    selection_start_mode: SelectionStartMode,
) -> (ContractId, MappingId) {
    let src_dev = src_agent.current_identity().await.metadata.device_id;
    let tgt_dev = tgt_agent.current_identity().await.metadata.device_id;

    let col_id = match exec_cmd(
        src_agent,
        src_tok,
        ManagementRequest::RegisterLocalSourceCollection {
            label: "Camera".to_string(),
            path: src_dir.to_string_lossy().to_string(),
        },
    )
    .await
    {
        ManagementResponse::SourceCollectionRegistered(c) => c.collection_id,
        other => panic!("register failed: {other:?}"),
    };

    let cid = ContractId::generate();
    let mid = MappingId::generate();
    let proposal = ContractDocument {
        schema_version: CURRENT_CONTRACT_SCHEMA_VERSION,
        protocol_version: CURRENT_PROTOCOL_VERSION,
        contract_id: cid.clone(),
        revision: 1,
        source_device_id: src_dev,
        target_device_id: tgt_dev,
        expires_at: Some(Utc::now() + chrono::Duration::days(7)),
        source_mappings: vec![SourceMappingOffer {
            mapping_id: mid.clone(),
            label: "Camera".to_string(),
            selection_start_mode,
            rename_policy: RenameHandlingPolicy::CreateNewEntry,
            include_extensions: Vec::new(),
            max_file_bytes: None,
            offered_metadata_fields: vec!["fs.mtime".to_string()],
        }],
        target_terms: BTreeMap::new(),
    };
    let mut src_binds = BTreeMap::new();
    src_binds.insert(mid.clone(), col_id.clone());
    assert!(matches!(
        exec_cmd(
            src_agent,
            src_tok,
            ManagementRequest::ProposeContract {
                proposal: proposal.clone(),
                local_source_bindings: src_binds,
            },
        )
        .await,
        ManagementResponse::ContractRevision(_)
    ));

    let mut guarantees = BTreeSet::new();
    guarantees.insert(DurabilityGuarantee::AtomicVisibility);
    guarantees.insert(DurabilityGuarantee::PowerLossDurable);
    guarantees.insert(DurabilityGuarantee::ReadBackVerified);
    let mut terms = BTreeMap::new();
    terms.insert(
        mid.clone(),
        TargetMappingTerms {
            mapping_id: mid.clone(),
            routing_rule: None,
            required_guarantees: guarantees,
            naming_policy: TargetNamingPolicy::default(),
            max_accepted_file_bytes: None,
        },
    );
    let mut tgt_eps = BTreeMap::new();
    tgt_eps.insert(mid.clone(), dest_dir.to_string_lossy().to_string());
    let mut rules = BTreeMap::new();
    rules.insert(mid.clone(), keep_folders_rule());

    // Target approves (auto-activates with sender over mTLS)
    let appr = exec_cmd(
        tgt_agent,
        tgt_tok,
        ManagementRequest::TargetApproveContract {
            proposal,
            target_terms: terms,
            local_target_endpoints: tgt_eps,
            local_routing_rules: rules,
            preset_id: None,
            share_layout_preview_with_sender: false,
            collision_policy: None,
        },
    )
    .await;
    assert!(matches!(appr, ManagementResponse::ContractRevision(_)));

    // Scan & ingest
    let _ = exec_cmd(
        src_agent,
        src_tok,
        ManagementRequest::RunScanAndCapture {
            collection_id: col_id,
            options: ScanAndCaptureOptions::default(),
        },
    )
    .await;
    let ingest = exec_cmd(
        src_agent,
        src_tok,
        ManagementRequest::RunRemoteIngestion {
            target_addr: "".to_string(),
            contract_id: cid.clone(),
            revision: 1,
        },
    )
    .await;
    assert!(matches!(ingest, ManagementResponse::TransferCompleted(_)));

    (cid, mid)
}

#[tokio::test]
async fn e14_refresh_strictly_rejected_for_from_activation_on_receiver_and_sender() {
    let tmp = TempDir::new().unwrap();
    let (src_agent, src_tok, src_addr, tgt_agent, tgt_tok, _tgt_addr, cancel) =
        setup_paired_mtls_nodes(tmp.path()).await;

    let src_dir = tmp.path().join("src");
    let dest_a = tmp.path().join("dest_a");
    tokio::fs::create_dir_all(&src_dir).await.unwrap();
    tokio::fs::create_dir_all(&dest_a).await.unwrap();

    let (cid, mid) = establish_remote_contract_and_sync(
        &src_agent,
        &src_tok,
        &tgt_agent,
        &tgt_tok,
        &src_dir,
        &dest_a,
        SelectionStartMode::FromActivation,
    )
    .await;

    // 1. Receiver management API MUST reject RequestContractRefresh with UnsupportedCapability
    let resp = exec_cmd(
        &tgt_agent,
        &tgt_tok,
        ManagementRequest::RequestContractRefresh {
            contract_id: cid.clone(),
            archive_entry_ids: None,
        },
    )
    .await;
    match resp {
        ManagementResponse::Error(err) => {
            assert_eq!(err.code, ErrorCode::UnsupportedCapability);
        }
        other => panic!("Expected UnsupportedCapability for FromActivation, got {other:?}"),
    }

    // 2. Sender PeerTargetServer MUST ALSO authoritatively reject raw PeerRequest::RequestContractRefresh!
    let tgt_id = tgt_agent.current_identity().await;
    let src_dev = src_agent.current_identity().await.metadata.device_id;
    let stored = tgt_agent
        .store()
        .get_latest_contract_revision(&cid)
        .await
        .unwrap()
        .unwrap();
    let wire_err = tgt_agent
        .transfer_engine()
        .send_peer_request(
            tgt_agent.identity_manager(),
            &tgt_id,
            &src_dev,
            src_addr,
            &orcsync_core::protocol::PeerRequest::RequestContractRefresh {
                refresh_request_id: orcsync_core::domain::RefreshRequestId::generate(),
                contract_id: cid,
                contract_revision: stored.revision,
                contract_digest: stored.document_digest,
                missing_items: vec![orcsync_core::protocol::RefreshItemDescriptor {
                    original_delivery_id: orcsync_core::domain::DeliveryId::generate(),
                    mapping_id: mid,
                    archive_entry_id: orcsync_core::domain::ArchiveEntryId::generate(),
                    expected_content_digest: orcsync_core::domain::ContentDigest::blake3_from_bytes(
                        b"x",
                    ),
                    expected_byte_len: 1,
                }],
            },
        )
        .await
        .unwrap_err();
    assert_eq!(wire_err.code, ErrorCode::UnsupportedCapability);

    cancel.cancel();
}

#[tokio::test]
async fn e15_refresh_restores_available_reports_modified_and_missing_without_duplicating_entries() {
    let tmp = TempDir::new().unwrap();
    let (src_agent, src_tok, _src_addr, tgt_agent, tgt_tok, _tgt_addr, cancel) =
        setup_paired_mtls_nodes(tmp.path()).await;

    let src_dir = tmp.path().join("src");
    let dest_a = tmp.path().join("dest_a");
    let dest_b = tmp.path().join("dest_b");
    tokio::fs::create_dir_all(&src_dir).await.unwrap();
    tokio::fs::create_dir_all(&dest_a).await.unwrap();
    tokio::fs::create_dir_all(&dest_b).await.unwrap();

    tokio::fs::write(src_dir.join("ok.jpg"), b"unchanged-original-bytes")
        .await
        .unwrap();
    tokio::fs::write(src_dir.join("edited.jpg"), b"original-before-edit")
        .await
        .unwrap();
    tokio::fs::write(src_dir.join("gone.jpg"), b"deleted-on-sender-later")
        .await
        .unwrap();

    let (cid, _) = establish_remote_contract_and_sync(
        &src_agent,
        &src_tok,
        &tgt_agent,
        &tgt_tok,
        &src_dir,
        &dest_a,
        SelectionStartMode::IncludeExisting,
    )
    .await;

    // Delete all 3 locally on receiver, then change destination to dest_b -> migration ends completed_with_missing (3 missing)
    tokio::fs::remove_file(dest_a.join("ok.jpg")).await.unwrap();
    tokio::fs::remove_file(dest_a.join("edited.jpg")).await.unwrap();
    tokio::fs::remove_file(dest_a.join("gone.jpg")).await.unwrap();

    let _ = exec_cmd(
        &tgt_agent,
        &tgt_tok,
        ManagementRequest::UpdateContractTargetRoot {
            contract_id: cid.clone(),
            archive_root: dest_b.to_string_lossy().to_string(),
        },
    )
    .await;
    wait_for_migration_done(&tgt_agent, &cid).await;

    // On sender: modify edited.jpg and delete gone.jpg (and ensure spool is cleared if any)
    tokio::fs::write(src_dir.join("edited.jpg"), b"MODIFIED-DIFFERENT-CONTENT")
        .await
        .unwrap();
    tokio::fs::remove_file(src_dir.join("gone.jpg")).await.unwrap();

    // Receiver requests Refresh!
    let resp = exec_cmd(
        &tgt_agent,
        &tgt_tok,
        ManagementRequest::RequestContractRefresh {
            contract_id: cid.clone(),
            archive_entry_ids: None,
        },
    )
    .await;
    match resp {
        ManagementResponse::RefreshStatus(s) => {
            assert!(s.refresh_eligible);
            let req = s.request.unwrap();
            assert_eq!(req.total_requested, 3);
            assert_eq!(req.available_on_sender, 1);
            assert_eq!(req.modified_on_sender, 1);
            assert_eq!(req.unavailable_on_sender, 1);
        }
        other => panic!("Unexpected RequestContractRefresh response: {other:?}"),
    }

    // Wait for sender's background mTLS delivery of `ok.jpg` into `dest_b/ok.jpg`
    for _ in 0..100 {
        if dest_b.join("ok.jpg").exists() {
            let st = tgt_agent
                .store()
                .get_latest_refresh_request_for_contract(&cid)
                .await
                .unwrap()
                .unwrap();
            if st.refreshed_count == 1 {
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }

    assert!(dest_b.join("ok.jpg").exists());
    assert_eq!(
        tokio::fs::read(dest_b.join("ok.jpg")).await.unwrap(),
        b"unchanged-original-bytes"
    );
    assert!(!dest_b.join("edited.jpg").exists(), "modified file must not silently replace immutable entry");
    assert!(!dest_b.join("gone.jpg").exists());

    // Zero duplicate archive_entries rows!
    let entries = tgt_agent
        .store()
        .list_archive_entries_for_contract(&cid)
        .await
        .unwrap();
    assert_eq!(entries.len(), 3);
    let ok_entry = entries
        .iter()
        .find(|e| e.source_relative_path == "ok.jpg")
        .unwrap();
    assert_eq!(ok_entry.storage_root, dest_b.to_string_lossy());
    assert!(ok_entry.refreshed_at.is_some());

    // Migration job missing_count decremented from 3 -> 2 automatically
    let mig = tgt_agent
        .migration_engine()
        .get_contract_status(&cid)
        .await
        .unwrap();
    assert_eq!(mig.job.unwrap().missing_count, 2);

    cancel.cancel();
}

#[tokio::test]
async fn e16_offline_sender_picks_up_queued_refresh_on_reconcile_contracts() {
    let tmp = TempDir::new().unwrap();
    let (src_agent, src_tok, _src_addr, tgt_agent, tgt_tok, _tgt_addr, cancel) =
        setup_paired_mtls_nodes(tmp.path()).await;

    let src_dir = tmp.path().join("src");
    let dest_a = tmp.path().join("dest_a");
    let dest_b = tmp.path().join("dest_b");
    tokio::fs::create_dir_all(&src_dir).await.unwrap();
    tokio::fs::create_dir_all(&dest_a).await.unwrap();
    tokio::fs::create_dir_all(&dest_b).await.unwrap();
    tokio::fs::write(src_dir.join("offline_recovery.jpg"), b"android-wifi-pickup")
        .await
        .unwrap();

    let (cid, _) = establish_remote_contract_and_sync(
        &src_agent,
        &src_tok,
        &tgt_agent,
        &tgt_tok,
        &src_dir,
        &dest_a,
        SelectionStartMode::IncludeExisting,
    )
    .await;

    // Delete file locally on receiver & switch to dest_b -> 1 missing
    tokio::fs::remove_file(dest_a.join("offline_recovery.jpg"))
        .await
        .unwrap();
    let _ = exec_cmd(
        &tgt_agent,
        &tgt_tok,
        ManagementRequest::UpdateContractTargetRoot {
            contract_id: cid.clone(),
            archive_root: dest_b.to_string_lossy().to_string(),
        },
    )
    .await;
    wait_for_migration_done(&tgt_agent, &cid).await;

    // Simulate sleeping Android sender by pointing receiver's stored sender endpoint to an unreachable port
    let src_dev = src_agent.current_identity().await.metadata.device_id;
    let _ = exec_cmd(
        &tgt_agent,
        &tgt_tok,
        ManagementRequest::UpdatePeerEndpoint {
            peer_device_id: src_dev,
            endpoint_addr: Some("127.0.0.1:1".to_string()),
        },
    )
    .await;

    // Receiver clicks Request Refresh while sender is offline -> queued_for_peer!
    let resp = exec_cmd(
        &tgt_agent,
        &tgt_tok,
        ManagementRequest::RequestContractRefresh {
            contract_id: cid.clone(),
            archive_entry_ids: None,
        },
    )
    .await;
    match resp {
        ManagementResponse::RefreshStatus(s) => {
            assert_eq!(
                s.request.unwrap().status,
                orcsync_core::domain::RefreshRequestStatus::QueuedForPeer
            );
        }
        other => panic!("Expected QueuedForPeer refresh status, got {other:?}"),
    }

    // Android sender wakes up on Wi-Fi and calls ReconcilePeerContracts!
    let rec = exec_cmd(
        &src_agent,
        &src_tok,
        ManagementRequest::ReconcilePeerContracts {
            peer_device_id: None,
        },
    )
    .await;
    assert!(matches!(rec, ManagementResponse::ContractsReconciled { .. }));

    // Wait for sender to push the missing file back into dest_b/offline_recovery.jpg!
    for _ in 0..100 {
        if dest_b.join("offline_recovery.jpg").exists() {
            let st = tgt_agent
                .migration_engine()
                .get_contract_status(&cid)
                .await
                .unwrap();
            if st.sync_state == "in_sync" {
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }

    assert!(dest_b.join("offline_recovery.jpg").exists());
    let mig = tgt_agent
        .migration_engine()
        .get_contract_status(&cid)
        .await
        .unwrap();
    assert_eq!(mig.sync_state, "in_sync");
    assert_eq!(mig.job.unwrap().missing_count, 0);

    cancel.cancel();
}

#[tokio::test]
async fn e17_forged_or_unsolicited_refresh_offer_is_rejected_unauthorized() {
    let tmp = TempDir::new().unwrap();
    let (agent, _, token) = setup_agent(&tmp.path().join("node"), "Linux PC").await;
    let src_dir = tmp.path().join("src");
    let root_a = tmp.path().join("RootA");
    tokio::fs::create_dir_all(&src_dir).await.unwrap();
    tokio::fs::create_dir_all(&root_a).await.unwrap();
    tokio::fs::write(src_dir.join("x.jpg"), b"payload").await.unwrap();

    let (cid, mid) = create_and_ingest_local_sync(
        &agent,
        &token,
        &src_dir,
        &root_a,
        keep_folders_rule(),
        SelectionStartMode::IncludeExisting,
    )
    .await;
    let entry = agent
        .store()
        .list_archive_entries_for_contract(&cid)
        .await
        .unwrap()
        .pop()
        .unwrap();

    let forged_offer = orcsync_core::archive::DeliveryManifestOffer {
        delivery_id: orcsync_core::domain::DeliveryId::generate(),
        captured_version_id: entry.captured_version_id.clone(),
        source_device_id: entry.source_device_id.clone(),
        contract_id: cid,
        contract_revision: entry.contract_revision,
        contract_digest: entry.contract_digest.clone(),
        mapping_id: mid,
        source_relative_path: entry.source_relative_path.clone(),
        byte_len: entry.byte_len,
        content_digest: entry.content_digest.clone(),
        metadata: entry.metadata.clone(),
        refresh_request_id: Some(orcsync_core::domain::RefreshRequestId::generate()),
        replaces_archive_entry_id: Some(entry.archive_entry_id.clone()),
        provenance_hops: Vec::new(),
        rename_from_delivery_id: None,
    };

    let err = agent
        .archive_manager()
        .admit_delivery_offer(&forged_offer, 1024)
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::Unauthorized);
}
