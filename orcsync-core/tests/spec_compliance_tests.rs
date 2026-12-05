use async_trait::async_trait;
use chrono::{TimeZone, Utc};
use orcsync_core::archive::{
    ArchiveManager, DeliveryManifestOffer, ManifestAdmissionOutcome,
};
use orcsync_core::contracts::{
    ContractDocument, ContractManager, ReceivingCapabilityManifest, SourceMappingOffer,
    TargetMappingTerms, CURRENT_CONTRACT_SCHEMA_VERSION, CURRENT_PROTOCOL_VERSION,
};
use orcsync_core::domain::{
    canonical_json_digest, canonical_json_string, AvailabilityState, BackoffPolicy,
    CollectionId, ContentDigest, ContractId, ContractState, CoreError, DeliveryId, DeliveryState,
    DeviceId, DurabilityGuarantee, ErrorCode, ErrorDisposition, MappingId,
    MetadataFieldValue, MetadataProvenance,
    PreservedTimestamp, PublicationState, RenameHandlingPolicy, ScanOutcome, SelectionStartMode,
    TargetNamingPolicy, VersionId,
};
use orcsync_core::identity::IdentityManager;
use orcsync_core::management::{
    AuthenticatedManagementEnvelope, LoopbackManagementServer, ManagementRequest,
    ManagementResponse, OrcsyncAgent, OBSERVATION_LIMITATION_DISCLOSURE,
};
use orcsync_core::metadata::extract_metadata_bounded;
use orcsync_core::observation::{ObservationEngine, ScanAndCaptureOptions};
use orcsync_core::persistence::{MigrationStep, PersistenceStore, MIGRATIONS};
use orcsync_core::platform::{
    AndroidSafSourceAdapter, AndroidStorageProviderBridge, CancellationFlag, EnumerationResult,
    LocalFilesystemSourceAdapter, LocalFilesystemTargetAdapter, MemoryCredentialStore,
    ProviderEntryRef, PublicationFaultPoint, SourceEntryDescriptor,
};
use orcsync_core::protocol::{read_frame, write_frame, PeerResponse, MAX_PROTOCOL_FRAME_BYTES};
use orcsync_core::routing::RoutingRule;
use orcsync_core::transfer::{PeerTargetServer, TransferEngine, TransferFaultInjection};
use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::sync::Arc;
use tempfile::TempDir;
use tokio::io::AsyncWriteExt;

mod common;

use common::{build_test_jpeg_with_exif, build_test_mp4_with_mvhd};

fn default_contract_document(
    contract_id: ContractId,
    revision: u64,
    source_dev: DeviceId,
    target_dev: DeviceId,
    mapping_id: MappingId,
    selection_start_mode: SelectionStartMode,
    rename_policy: RenameHandlingPolicy,
) -> (ContractDocument, BTreeMap<MappingId, TargetMappingTerms>) {
    let offer = SourceMappingOffer {
        mapping_id: mapping_id.clone(),
        label: "Camera Roll".to_string(),
        selection_start_mode,
        rename_policy,
        include_extensions: Vec::new(),
        max_file_bytes: None,
        offered_metadata_fields: vec![
            "exif.capture_time".to_string(),
            "media.creation_time".to_string(),
            "fs.mtime".to_string(),
        ],
    };

    let mut guarantees = BTreeSet::new();
    guarantees.insert(DurabilityGuarantee::AtomicVisibility);
    guarantees.insert(DurabilityGuarantee::PowerLossDurable);
    guarantees.insert(DurabilityGuarantee::ReadBackVerified);

    let terms = TargetMappingTerms {
        mapping_id: mapping_id.clone(),
        routing_rule: Some(RoutingRule::default()),
        naming_policy: TargetNamingPolicy::default(),
        required_guarantees: guarantees,
        max_accepted_file_bytes: Some(1024 * 1024 * 1024),
    };

    let mut terms_map = BTreeMap::new();
    terms_map.insert(mapping_id, terms);

    let doc = ContractDocument {
        schema_version: CURRENT_CONTRACT_SCHEMA_VERSION,
        protocol_version: CURRENT_PROTOCOL_VERSION,
        contract_id,
        revision,
        source_device_id: source_dev,
        target_device_id: target_dev,
        expires_at: None,
        source_mappings: vec![offer],
        target_terms: BTreeMap::new(),
    };

    (doc, terms_map)
}

#[tokio::test]
async fn test_rfc8785_canonical_json_and_error_backoff_policies() {
    // Verify field ordering independence under RFC 8785 JCS
    let v1: serde_json::Value = serde_json::from_str(
        r#"{"z": 10, "a": {"d": true, "b": "hello\nworld"}, "m": [3, 2, 1]}"#,
    )
    .unwrap();
    let v2: serde_json::Value = serde_json::from_str(
        r#"{"m": [3, 2, 1], "a": {"b": "hello\nworld", "d": true}, "z": 10}"#,
    )
    .unwrap();

    let c1 = canonical_json_string(&v1).unwrap();
    let c2 = canonical_json_string(&v2).unwrap();
    assert_eq!(c1, c2);
    assert_eq!(
        c1,
        r#"{"a":{"b":"hello\nworld","d":true},"m":[3,2,1],"z":10}"#
    );
    assert_eq!(
        canonical_json_digest(&v1).unwrap(),
        canonical_json_digest(&v2).unwrap()
    );

    // Verify DigestAlgorithm explicit prefix validation
    let digest = ContentDigest::blake3_from_bytes(b"orcsync");
    let prefixed = digest.to_prefixed_string();
    assert!(prefixed.starts_with("blake3:"));
    assert_eq!(ContentDigest::parse_prefixed(&prefixed).unwrap(), digest);
    assert!(ContentDigest::parse_prefixed("sha256:1234").is_err());

    // Verify retryable vs user-action error dispositions and bounded backoff with jitter
    assert_eq!(
        ErrorCode::PeerUnavailable.default_disposition(),
        ErrorDisposition::Retryable
    );
    assert_eq!(
        ErrorCode::MissingPermission.default_disposition(),
        ErrorDisposition::UserActionRequired
    );
    let backoff = BackoffPolicy::default();
    assert!(backoff.delay_for_attempt(1, 42).is_some());
    assert!(backoff.delay_for_attempt(8, 99).unwrap().as_millis() <= 30_000);
    assert!(backoff.delay_for_attempt(9, 42).is_none());
}

#[tokio::test]
async fn test_metadata_extraction_exif_mp4_and_malformed_resilience() {
    let cancel = CancellationFlag::new();
    let desc = SourceEntryDescriptor {
        entry_ref: ProviderEntryRef("DCIM/IMG_0001.jpg".to_string()),
        provider_identity: Some("ino:1".to_string()),
        relative_path: "DCIM/IMG_0001.jpg".to_string(),
        file_name: "IMG_0001.jpg".to_string(),
        byte_len: 1024,
        modified_at: Some(PreservedTimestamp::from_utc(
            Utc.with_ymd_and_hms(2026, 11, 15, 12, 0, 0).unwrap(),
        )),
        created_at: None,
        change_indicator: Some("v1".to_string()),
        provider_metadata: BTreeMap::new(),
    };

    // 1. Valid JPEG with EXIF DateTimeOriginal and OffsetTimeOriginal
    let jpeg_bytes = build_test_jpeg_with_exif("2026:11:15 18:45:30", "+01:00", "Pixel 9 Pro");
    let meta = extract_metadata_bounded(&desc, &jpeg_bytes, &cancel).unwrap();
    assert_eq!(meta.container_format.as_deref(), Some("jpeg"));
    assert_eq!(
        meta.fields
            .get("exif.camera_model")
            .and_then(|f| f.text.as_deref()),
        Some("Pixel 9 Pro")
    );
    let exif_ts = meta
        .fields
        .get("exif.capture_time")
        .and_then(|f| f.timestamp.as_ref())
        .unwrap();
    assert!(matches!(exif_ts, PreservedTimestamp::WithOffset(_)));

    // 2. Valid MP4 with mvhd creation time
    let unix_ts = Utc.with_ymd_and_hms(2026, 8, 20, 10, 0, 0).unwrap().timestamp() as u32;
    let mp4_bytes = build_test_mp4_with_mvhd(unix_ts);
    let mp4_meta = extract_metadata_bounded(&desc, &mp4_bytes, &cancel).unwrap();
    assert_eq!(mp4_meta.container_format.as_deref(), Some("mp4"));
    assert!(mp4_meta.fields.contains_key("media.creation_time"));

    // 3. Corrupted / truncated JPEG and MP4 headers must NEVER crash scan; they record warnings and preserve fs.mtime
    let corrupted_jpeg = b"\xFF\xD8\xFF\xE1\x00\x20Exif\0\0II\x2A\x00\xFF\xFF\xFF\xFF";
    let bad_meta = extract_metadata_bounded(&desc, corrupted_jpeg, &cancel).unwrap();
    assert!(!bad_meta.extraction_warnings.is_empty());
    assert!(bad_meta.fields.contains_key("fs.mtime"));
}

#[tokio::test]
async fn test_sqlite_migrations_tamper_protection_and_constraints() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");

    // 1. Initial open applies migrations cleanly
    let store = PersistenceStore::open(&db_path).await.unwrap();
    store
        .set_node_setting("sample_key", &"preserved_value")
        .await
        .unwrap();

    // 2. Re-opening with a tampered migration SQL checksum must fail startup while preserving existing data
    let tampered_steps = &[MigrationStep {
        version: 1,
        name: "0001_initial_core_schema",
        sql: "SELECT 1;", // Tampered SQL
    }];
    let err = store.run_custom_migrations(tampered_steps).await.unwrap_err();
    assert_eq!(err.code, ErrorCode::IntegrityFailure);

    // Existing data remains intact when opened with valid migrations
    let reopened = PersistenceStore::open(&db_path).await.unwrap();
    let val: Option<String> = reopened.get_node_setting("sample_key").await.unwrap();
    assert_eq!(val.as_deref(), Some("preserved_value"));
    assert_eq!(MIGRATIONS.len(), 10);
}

#[tokio::test]
async fn test_adapter_enumeration_symlinks_permissions_and_partial_scans() {
    let src_dir = TempDir::new().unwrap();
    let spool_dir = TempDir::new().unwrap();
    let store = PersistenceStore::open_in_memory().await.unwrap();
    let col_id = CollectionId::generate();
    store
        .register_source_collection(&col_id, "Photos", "local_filesystem_source")
        .await
        .unwrap();

    let file_a = src_dir.path().join("a.txt");
    let file_b = src_dir.path().join("b.txt");
    tokio::fs::write(&file_a, b"alpha").await.unwrap();
    tokio::fs::write(&file_b, b"bravo").await.unwrap();

    // Create a symlink that MUST NOT be followed (Section 6)
    #[cfg(unix)]
    {
        let link_path = src_dir.path().join("symlink_to_a.txt");
        std::os::unix::fs::symlink(&file_a, &link_path).unwrap();
    }

    let adapter = LocalFilesystemSourceAdapter::new(src_dir.path());
    let obs = ObservationEngine::new(store.clone(), spool_dir.path());
    let cancel = CancellationFlag::new();

    let summary_1 = obs
        .run_scan_and_capture(&col_id, &adapter, &ScanAndCaptureOptions::default(), &cancel)
        .await
        .unwrap();
    assert_eq!(summary_1.outcome, ScanOutcome::Complete);
    assert_eq!(summary_1.entries_enumerated, 2);
    assert_eq!(summary_1.newly_discovered, 2);
    assert_eq!(summary_1.versions_captured, 2);
    #[cfg(unix)]
    assert_eq!(summary_1.skipped_symlinks, 1);

    // PermissionDenied scan MUST NOT mark existing files as disappeared
    adapter
        .set_availability_override(Some(AvailabilityState::PermissionDenied))
        .await;
    let summary_perm = obs
        .run_scan_and_capture(&col_id, &adapter, &ScanAndCaptureOptions::default(), &cancel)
        .await
        .unwrap();
    assert_eq!(summary_perm.outcome, ScanOutcome::PermissionDenied);
    assert_eq!(summary_perm.disappeared_detected, 0);

    let indexed = store.list_indexed_files(&col_id).await.unwrap();
    assert_eq!(indexed.len(), 2);
    assert!(indexed
        .iter()
        .all(|f| f.availability_state == AvailabilityState::Available));
}

#[tokio::test]
async fn test_local_vertical_slice_source_deletion_guarantee_and_rename_policies() {
    let src_dir = TempDir::new().unwrap();
    let spool_dir = TempDir::new().unwrap();
    let archive_dir = TempDir::new().unwrap();
    let export_dir = TempDir::new().unwrap();

    let store = PersistenceStore::open_in_memory().await.unwrap();
    let source_dev = DeviceId::generate();
    let target_dev = DeviceId::generate();
    let col_id = CollectionId::generate();
    let contract_id = ContractId::generate();
    let mapping_id = MappingId::generate();

    store
        .register_source_collection(&col_id, "Photos", "local_filesystem_source")
        .await
        .unwrap();

    // Negotiate and activate bilateral contract
    let cm = ContractManager::new(store.clone());
    let (proposal, terms) = default_contract_document(
        contract_id.clone(),
        1,
        source_dev.clone(),
        target_dev.clone(),
        mapping_id.clone(),
        SelectionStartMode::IncludeExisting,
        RenameHandlingPolicy::CreateNewEntry,
    );
    let mut src_bindings = BTreeMap::new();
    src_bindings.insert(mapping_id.clone(), col_id.clone());
    cm.propose_contract_revision(&proposal, &src_bindings, "user")
        .await
        .unwrap();

    let mut tgt_endpoints = BTreeMap::new();
    tgt_endpoints.insert(mapping_id.clone(), "default".to_string());
    let caps = ReceivingCapabilityManifest::default();
    let (completed_doc, approved_rev) = cm
        .target_approve_revision(proposal, terms, &tgt_endpoints, &caps, "user")
        .await
        .unwrap();
    cm.source_confirm_revision(&completed_doc, &approved_rev.document_digest, &caps, "user")
        .await
        .unwrap();
    cm.target_activate_confirmed_revision(
        &contract_id,
        1,
        &approved_rev.document_digest,
        "user",
    )
    .await
    .unwrap();

    // Write JPEG with EXIF into source
    let jpeg_bytes = build_test_jpeg_with_exif("2026:11:15 10:20:30", "+00:00", "Canon R5");
    let photo_path = src_dir.path().join("IMG_1234.jpg");
    tokio::fs::write(&photo_path, &jpeg_bytes).await.unwrap();

    let src_adapter = LocalFilesystemSourceAdapter::new(src_dir.path());
    let tgt_adapter = Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
        archive_dir.path(),
    ));
    let obs = Arc::new(ObservationEngine::new(store.clone(), spool_dir.path()));
    let archive = ArchiveManager::new(store.clone(), tgt_adapter.clone());
    let transfer = TransferEngine::new(store.clone(), obs.clone());
    let cancel = CancellationFlag::new();

    // Scan & capture -> local ingestion
    obs.run_scan_and_capture(
        &col_id,
        &src_adapter,
        &ScanAndCaptureOptions::default(),
        &cancel,
    )
    .await
    .unwrap();
    let run_summary = transfer
        .run_local_ingestion(&contract_id, 1, &archive, 1024, &cancel)
        .await
        .unwrap();
    assert_eq!(run_summary.deliveries_committed, 1);

    let catalog = store.list_archive_entries().await.unwrap();
    assert_eq!(catalog.len(), 1);
    assert_eq!(catalog[0].routed_relative_path, "IMG_1234.jpg");

    // Behavioral Guarantee #1: Source deletion MUST NOT delete committed archive entries!
    tokio::fs::remove_file(&photo_path).await.unwrap();
    let del_scan = obs
        .run_scan_and_capture(
            &col_id,
            &src_adapter,
            &ScanAndCaptureOptions::default(),
            &cancel,
        )
        .await
        .unwrap();
    assert_eq!(del_scan.disappeared_detected, 1);

    let catalog_after_delete = store.list_archive_entries().await.unwrap();
    assert_eq!(catalog_after_delete.len(), 1);
    let exported_path = export_dir.path().join("exported.jpg");
    let exported_rec = archive
        .export_committed_entry(&catalog_after_delete[0].archive_entry_id, &exported_path)
        .await
        .unwrap();
    assert_eq!(
        tokio::fs::read(&exported_path).await.unwrap(),
        jpeg_bytes
    );
    assert_eq!(exported_rec.routed_relative_path, "IMG_1234.jpg");
}

#[tokio::test]
async fn test_end_to_end_mtls_remote_ingestion_resumability_and_lost_ack() {
    let src_dir = TempDir::new().unwrap();
    let spool_dir = TempDir::new().unwrap();
    let archive_dir = TempDir::new().unwrap();

    let source_store = PersistenceStore::open_in_memory().await.unwrap();
    let target_store = PersistenceStore::open_in_memory().await.unwrap();

    let source_creds = Arc::new(MemoryCredentialStore::new());
    let target_creds = Arc::new(MemoryCredentialStore::new());

    let source_id_mgr = Arc::new(IdentityManager::new(source_store.clone(), source_creds));
    let target_id_mgr = Arc::new(IdentityManager::new(target_store.clone(), target_creds));

    let source_identity = source_id_mgr
        .ensure_identity(None, "ubuntu-source")
        .await
        .unwrap();
    let target_identity = target_id_mgr
        .ensure_identity(None, "ubuntu-target")
        .await
        .unwrap();

    // Mutual out-of-band pairing verification (Section 10)
    let source_offer = source_id_mgr.create_pairing_offer(&source_identity, None);
    let target_offer = target_id_mgr.create_pairing_offer(&target_identity, None);

    source_id_mgr
        .approve_and_pair_peer(
            &target_offer,
            &target_identity.metadata.cert_fingerprint_blake3,
            "admin",
        )
        .await
        .unwrap();
    target_id_mgr
        .approve_and_pair_peer(
            &source_offer,
            &source_identity.metadata.cert_fingerprint_blake3,
            "admin",
        )
        .await
        .unwrap();

    // Set up source collection with a 150 KiB file (3 chunks at 64 KiB chunk size)
    let col_id = CollectionId::generate();
    source_store
        .register_source_collection(&col_id, "Documents", "local_filesystem_source")
        .await
        .unwrap();
    let large_payload = vec![0xABu8; 150 * 1024];
    tokio::fs::write(src_dir.path().join("report.pdf"), &large_payload)
        .await
        .unwrap();

    let src_adapter = LocalFilesystemSourceAdapter::new(src_dir.path());
    let obs = Arc::new(ObservationEngine::new(source_store.clone(), spool_dir.path()));
    let cancel = CancellationFlag::new();
    obs.run_scan_and_capture(
        &col_id,
        &src_adapter,
        &ScanAndCaptureOptions::default(),
        &cancel,
    )
    .await
    .unwrap();

    // Negotiate contract on both source and target
    let contract_id = ContractId::generate();
    let mapping_id = MappingId::generate();
    let (proposal, terms) = default_contract_document(
        contract_id.clone(),
        1,
        source_identity.metadata.device_id.clone(),
        target_identity.metadata.device_id.clone(),
        mapping_id.clone(),
        SelectionStartMode::IncludeExisting,
        RenameHandlingPolicy::CreateNewEntry,
    );

    let src_cm = ContractManager::new(source_store.clone());
    let tgt_cm = ContractManager::new(target_store.clone());
    let mut src_bindings = BTreeMap::new();
    src_bindings.insert(mapping_id.clone(), col_id.clone());
    src_cm
        .propose_contract_revision(&proposal, &src_bindings, "admin")
        .await
        .unwrap();

    let mut tgt_endpoints = BTreeMap::new();
    tgt_endpoints.insert(mapping_id.clone(), "default".to_string());
    let caps = ReceivingCapabilityManifest::default();
    let (completed_doc, approved_rev) = tgt_cm
        .target_approve_revision(proposal, terms, &tgt_endpoints, &caps, "admin")
        .await
        .unwrap();
    src_cm
        .source_confirm_revision(&completed_doc, &approved_rev.document_digest, &caps, "admin")
        .await
        .unwrap();
    tgt_cm
        .target_activate_confirmed_revision(
            &contract_id,
            1,
            &approved_rev.document_digest,
            "admin",
        )
        .await
        .unwrap();

    // Start mTLS target peer server
    let tgt_adapter = Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
        archive_dir.path(),
    ));
    let tgt_archive = ArchiveManager::new(target_store.clone(), tgt_adapter);
    let peer_server = PeerTargetServer::new(
        target_identity.metadata.device_id.clone(),
        target_store.clone(),
        target_id_mgr.clone(),
        tgt_archive.clone(),
        caps,
        1024,
    );
    let (target_addr, _server_handle) = peer_server
        .spawn_listener(
            &target_identity,
            "127.0.0.1:0".parse::<SocketAddr>().unwrap(),
            cancel.clone(),
        )
        .await
        .unwrap();

    let transfer_engine = TransferEngine::new(source_store.clone(), obs.clone());

    // Fault 1: Drop connection after first 64 KiB chunk -> verify partial staging and resumability
    peer_server
        .set_fault_injection(Some(TransferFaultInjection::DropConnectionAfterFirstChunk))
        .await;
    let err1 = transfer_engine
        .run_remote_mtls_ingestion(
            &source_id_mgr,
            &source_identity,
            target_addr,
            &contract_id,
            1,
            &cancel,
        )
        .await
        .unwrap_err();
    assert_eq!(err1.code, ErrorCode::PeerUnavailable);

    // Verify target staged 65536 bytes and has 0 committed catalog entries
    let stagings = target_store.list_incomplete_target_stagings().await.unwrap();
    assert_eq!(stagings.len(), 1);
    assert_eq!(stagings[0].bytes_received, 65536);

    // Fault 2: Resume transfer, let target commit, then drop connection BEFORE sending CommitAcknowledgement!
    peer_server
        .set_fault_injection(Some(TransferFaultInjection::DropAcknowledgementAfterCommit))
        .await;
    let err2 = transfer_engine
        .run_remote_mtls_ingestion(
            &source_id_mgr,
            &source_identity,
            target_addr,
            &contract_id,
            1,
            &cancel,
        )
        .await
        .unwrap_err();
    assert_eq!(err2.code, ErrorCode::PeerUnavailable);

    // Target now has 1 committed entry, but source still sees delivery as Pending (Guarantee #6)!
    assert_eq!(target_store.list_archive_entries().await.unwrap().len(), 1);
    let src_prog_before = source_store
        .compute_contract_progress(&contract_id, 1)
        .await
        .unwrap();
    assert_eq!(src_prog_before.committed_count, 0);

    // Retry 3: No faults -> Target sees `AlreadyCommitted` on manifest offer and returns prior ack without re-uploading bytes!
    let summary_ok = transfer_engine
        .run_remote_mtls_ingestion(
            &source_id_mgr,
            &source_identity,
            target_addr,
            &contract_id,
            1,
            &cancel,
        )
        .await
        .unwrap();
    assert_eq!(summary_ok.deliveries_committed, 1);
    assert_eq!(summary_ok.bytes_sent_in_session, 0);

    // Behavioral Guarantee #3: Retries MUST NOT create duplicate logical archive entries
    let final_catalog = target_store.list_archive_entries().await.unwrap();
    assert_eq!(final_catalog.len(), 1);
    let src_prog_after = source_store
        .compute_contract_progress(&contract_id, 1)
        .await
        .unwrap();
    assert_eq!(src_prog_after.committed_count, 1);
    assert!(src_prog_after.contiguous_acknowledged_watermark_seq > 0);

    cancel.cancel();
}

#[tokio::test]
async fn test_publication_fault_injection_crash_recovery_and_catalog_rebuild() {
    let archive_dir = TempDir::new().unwrap();
    let store = PersistenceStore::open_in_memory().await.unwrap();
    let source_dev = DeviceId::generate();
    let target_dev = DeviceId::generate();
    let contract_id = ContractId::generate();
    let mapping_id = MappingId::generate();

    // Activate contract on target
    let cm = ContractManager::new(store.clone());
    let (proposal, terms) = default_contract_document(
        contract_id.clone(),
        1,
        source_dev.clone(),
        target_dev.clone(),
        mapping_id.clone(),
        SelectionStartMode::IncludeExisting,
        RenameHandlingPolicy::CreateNewEntry,
    );
    let mut tgt_endpoints = BTreeMap::new();
    tgt_endpoints.insert(mapping_id.clone(), "default".to_string());
    let caps = ReceivingCapabilityManifest::default();
    let (_, approved) = cm
        .target_approve_revision(proposal, terms, &tgt_endpoints, &caps, "admin")
        .await
        .unwrap();
    cm.target_activate_confirmed_revision(&contract_id, 1, &approved.document_digest, "admin")
        .await
        .unwrap();

    let tgt_adapter = Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
        archive_dir.path(),
    ));
    let archive = ArchiveManager::new(store.clone(), tgt_adapter.clone());

    let content = b"crash-consistent-archive-payload";
    let digest = ContentDigest::blake3_from_bytes(content);
    let delivery_id = DeliveryId::generate();
    let mut meta = orcsync_core::domain::ExtractedMetadata::default();
    meta.fields.insert(
        "fs.mtime".to_string(),
        MetadataFieldValue {
            provenance: MetadataProvenance::FilesystemMtime,
            extractor_version: 1,
            timestamp: Some(PreservedTimestamp::from_utc(
                Utc.with_ymd_and_hms(2026, 11, 15, 19, 0, 0).unwrap(),
            )),
            text: None,
        },
    );

    let offer = DeliveryManifestOffer {
        delivery_id: delivery_id.clone(),
        captured_version_id: VersionId::generate(),
        source_device_id: source_dev.clone(),
        contract_id: contract_id.clone(),
        contract_revision: 1,
        contract_digest: approved.document_digest.clone(),
        mapping_id: mapping_id.clone(),
        source_relative_path: "docs/spec.txt".to_string(),
        byte_len: content.len() as u64,
        content_digest: digest.clone(),
        metadata: meta,
        refresh_request_id: None,
        replaces_archive_entry_id: None,
        provenance_hops: Vec::new(),
        rename_from_delivery_id: None,
    };

    let outcome = archive.admit_delivery_offer(&offer, 1024).await.unwrap();
    assert!(matches!(
        outcome,
        ManifestAdmissionOutcome::AcceptedForTransfer { .. }
    ));

    // 1. Fault: DiskFullOnStaging
    tgt_adapter
        .set_fault_point(Some(PublicationFaultPoint::DiskFullOnStaging))
        .await;
    let err_disk = archive
        .receive_delivery_chunk(&delivery_id, 0, content)
        .await
        .unwrap_err();
    assert_eq!(err_disk.code, ErrorCode::InsufficientSpace);
    tgt_adapter.set_fault_point(None).await;

    // Write chunk normally
    archive
        .receive_delivery_chunk(&delivery_id, 0, content)
        .await
        .unwrap();

    // 2. Fault: FailAfterVerifyBeforeRecoveryRecord -> staging transitions to `Verified`
    tgt_adapter
        .set_fault_point(Some(
            PublicationFaultPoint::FailAfterVerifyBeforeRecoveryRecord,
        ))
        .await;
    assert!(archive
        .finalize_and_publish_delivery(&delivery_id)
        .await
        .is_err());
    assert_eq!(
        store
            .get_target_staging(&delivery_id)
            .await
            .unwrap()
            .unwrap()
            .publication_state,
        PublicationState::Verified
    );

    // 3. Fault: FailAfterRecoveryRecordBeforeRename -> staging transitions to `Publishing` and writes durable sidecar
    tgt_adapter
        .set_fault_point(Some(
            PublicationFaultPoint::FailAfterRecoveryRecordBeforeRename,
        ))
        .await;
    assert!(archive
        .finalize_and_publish_delivery(&delivery_id)
        .await
        .is_err());
    assert_eq!(
        store
            .get_target_staging(&delivery_id)
            .await
            .unwrap()
            .unwrap()
            .publication_state,
        PublicationState::Publishing
    );

    // 4. Fault: FailAfterRenameBeforeCatalogCommit -> file is published on disk, but SQLite catalog commit fails!
    tgt_adapter
        .set_fault_point(Some(
            PublicationFaultPoint::FailAfterRenameBeforeCatalogCommit,
        ))
        .await;
    assert!(archive
        .finalize_and_publish_delivery(&delivery_id)
        .await
        .is_err());
    assert_eq!(store.list_archive_entries().await.unwrap().len(), 0);

    // Clear fault and run startup crash recovery (`recover_on_startup`) -> idempotently completes catalog commit without overwriting file!
    tgt_adapter.set_fault_point(None).await;
    let recovered = archive.recover_on_startup().await.unwrap();
    assert!(recovered >= 1);
    let entries = store.list_archive_entries().await.unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].routed_relative_path, "docs/spec.txt");

    // 5. Test full catalog rebuild from `.orcsync_internal/recovery/*.json` into a fresh SQLite DB (Section 14 & 17)
    let fresh_store = PersistenceStore::open_in_memory().await.unwrap();
    let fresh_archive = ArchiveManager::new(fresh_store.clone(), tgt_adapter.clone());
    let rebuilt_count = fresh_archive.recover_on_startup().await.unwrap();
    assert_eq!(rebuilt_count, 1);
    let rebuilt_entries = fresh_store.list_archive_entries().await.unwrap();
    assert_eq!(rebuilt_entries.len(), 1);
    assert_eq!(rebuilt_entries[0].delivery_id, delivery_id);
    assert_eq!(rebuilt_entries[0].content_digest, digest);
}

struct MockAndroidSafBridge {
    entries: Vec<(SourceEntryDescriptor, Vec<u8>)>,
}

#[async_trait]
impl AndroidStorageProviderBridge for MockAndroidSafBridge {
    async fn check_uri_permission(&self, _tree_uri: &str) -> AvailabilityState {
        AvailabilityState::Available
    }

    async fn query_children(
        &self,
        _tree_uri: &str,
        cancel: &CancellationFlag,
    ) -> Result<EnumerationResult, CoreError> {
        cancel.check()?;
        Ok(EnumerationResult {
            outcome: ScanOutcome::Complete,
            entries: self.entries.iter().map(|(d, _)| d.clone()).collect(),
            skipped_symlinks: 0,
            skipped_special_files: 0,
            diagnostic_message: None,
        })
    }

    async fn stat_document(
        &self,
        document_uri: &str,
    ) -> Result<SourceEntryDescriptor, CoreError> {
        self.entries
            .iter()
            .find(|(d, _)| d.entry_ref.0 == document_uri)
            .map(|(d, _)| d.clone())
            .ok_or_else(|| CoreError::new(ErrorCode::NotFound, "SAF document not found"))
    }

    async fn open_document_bytes(
        &self,
        document_uri: &str,
        offset: u64,
    ) -> Result<Vec<u8>, CoreError> {
        let (_, bytes) = self
            .entries
            .iter()
            .find(|(d, _)| d.entry_ref.0 == document_uri)
            .ok_or_else(|| CoreError::new(ErrorCode::NotFound, "SAF document not found"))?;
        Ok(bytes[(offset as usize).min(bytes.len())..].to_vec())
    }

    fn supports_reliable_change_generation(&self) -> bool {
        true
    }
}

#[tokio::test]
async fn test_android_saf_source_bounded_session_and_out_of_order_watermarks() {
    let spool_dir = TempDir::new().unwrap();
    let archive_dir = TempDir::new().unwrap();
    let store = PersistenceStore::open_in_memory().await.unwrap();
    let creds = Arc::new(MemoryCredentialStore::new());
    let tgt_adapter = Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
        archive_dir.path(),
    ));

    let agent = OrcsyncAgent::initialize(
        store.clone(),
        creds,
        tgt_adapter,
        spool_dir.path().to_path_buf(),
        None,
        "android-pixel-agent",
    )
    .await
    .unwrap();

    let jpeg_1 = build_test_jpeg_with_exif("2026:11:10 08:00:00", "+00:00", "Pixel");
    let jpeg_2 = build_test_jpeg_with_exif("2026:11:11 09:00:00", "+00:00", "Pixel");
    let bridge = Arc::new(MockAndroidSafBridge {
        entries: vec![
            (
                SourceEntryDescriptor {
                    entry_ref: ProviderEntryRef(
                        "content://media/external/images/media/101".to_string(),
                    ),
                    provider_identity: Some("media:101".to_string()),
                    relative_path: "DCIM/Camera/PXL_101.jpg".to_string(),
                    file_name: "PXL_101.jpg".to_string(),
                    byte_len: jpeg_1.len() as u64,
                    modified_at: None,
                    created_at: None,
                    change_indicator: Some("gen:1".to_string()),
                    provider_metadata: BTreeMap::new(),
                },
                jpeg_1,
            ),
            (
                SourceEntryDescriptor {
                    entry_ref: ProviderEntryRef(
                        "content://media/external/images/media/102".to_string(),
                    ),
                    provider_identity: Some("media:102".to_string()),
                    relative_path: "DCIM/Camera/PXL_102.jpg".to_string(),
                    file_name: "PXL_102.jpg".to_string(),
                    byte_len: jpeg_2.len() as u64,
                    modified_at: None,
                    created_at: None,
                    change_indicator: Some("gen:1".to_string()),
                    provider_metadata: BTreeMap::new(),
                },
                jpeg_2,
            ),
        ],
    });

    let col_id = CollectionId::generate();
    let saf_adapter = Arc::new(AndroidSafSourceAdapter::new(
        "content://media/external/images/media",
        bridge,
    ));
    agent
        .register_source_collection(col_id.clone(), "Android MediaStore", saf_adapter)
        .await
        .unwrap();

    // Run bounded background session (Section 4 Android lifecycle)
    let cancel = CancellationFlag::new();
    let summaries = agent.run_bounded_background_session(&cancel).await.unwrap();
    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].versions_captured, 2);

    // Create active contract and plan deliveries
    let contract_id = ContractId::generate();
    let mapping_id = MappingId::generate();
    let src_dev = agent.current_identity().await.metadata.device_id;
    let tgt_dev = DeviceId::generate();
    let (proposal, terms) = default_contract_document(
        contract_id.clone(),
        1,
        src_dev,
        tgt_dev,
        mapping_id.clone(),
        SelectionStartMode::IncludeExisting,
        RenameHandlingPolicy::CreateNewEntry,
    );
    let cm = ContractManager::new(store.clone());
    let mut src_bindings = BTreeMap::new();
    src_bindings.insert(mapping_id.clone(), col_id.clone());
    cm.propose_contract_revision(&proposal, &src_bindings, "user")
        .await
        .unwrap();
    let mut tgt_ep = BTreeMap::new();
    tgt_ep.insert(mapping_id, "default".to_string());
    let caps = ReceivingCapabilityManifest::default();
    let (completed, approved) = cm
        .target_approve_revision(proposal, terms, &tgt_ep, &caps, "user")
        .await
        .unwrap();
    cm.source_confirm_revision(&completed, &approved.document_digest, &caps, "user")
        .await
        .unwrap();

    let planned = agent
        .transfer_engine()
        .plan_deliveries_for_contract(&contract_id, 1)
        .await
        .unwrap();
    assert_eq!(planned.len(), 2);

    // Complete the SECOND delivery out of order before the first delivery!
    let d1 = &planned[0];
    let d2 = &planned[1];
    assert!(d1.journal_seq_no < d2.journal_seq_no);

    let fake_arc_2 = orcsync_core::domain::ArchiveEntryId::generate();
    store
        .update_delivery_progress(
            &d2.delivery_id,
            DeliveryState::Committed,
            d2.byte_len,
            1,
            None,
            None,
            Some(&fake_arc_2),
        )
        .await
        .unwrap();

    // Contiguous watermark must still be 0 because d1 is still Pending (Section 8)!
    let prog_partial = store
        .compute_contract_progress(&contract_id, 1)
        .await
        .unwrap();
    assert_eq!(prog_partial.committed_count, 1);
    assert_eq!(prog_partial.pending_count, 1);
    assert_eq!(prog_partial.contiguous_acknowledged_watermark_seq, 0);

    // Now commit d1 -> contiguous watermark advances to d2.journal_seq_no!
    let fake_arc_1 = orcsync_core::domain::ArchiveEntryId::generate();
    store
        .update_delivery_progress(
            &d1.delivery_id,
            DeliveryState::Committed,
            d1.byte_len,
            1,
            None,
            None,
            Some(&fake_arc_1),
        )
        .await
        .unwrap();

    let prog_complete = store
        .compute_contract_progress(&contract_id, 1)
        .await
        .unwrap();
    assert_eq!(prog_complete.committed_count, 2);
    assert_eq!(
        prog_complete.contiguous_acknowledged_watermark_seq,
        d2.journal_seq_no
    );
}

#[tokio::test]
async fn test_management_ipc_auth_scopes_revocation_and_malformed_frames() {
    let spool_dir = TempDir::new().unwrap();
    let archive_dir = TempDir::new().unwrap();
    let store = PersistenceStore::open_in_memory().await.unwrap();
    let creds = Arc::new(MemoryCredentialStore::new());
    let tgt_adapter = Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
        archive_dir.path(),
    ));

    let agent = OrcsyncAgent::initialize(
        store.clone(),
        creds,
        tgt_adapter,
        spool_dir.path().to_path_buf(),
        None,
        "mgmt-test-node",
    )
    .await
    .unwrap();

    let read_token_secret = "secret-read-only-token";
    let admin_token_secret = "secret-admin-token";
    let read_tok_id = agent
        .create_management_token("gui-reader", read_token_secret, &["read".to_string()])
        .await
        .unwrap();
    let _admin_tok_id = agent
        .create_management_token("gui-admin", admin_token_secret, &["*".to_string()])
        .await
        .unwrap();

    let cancel = CancellationFlag::new();
    let server = LoopbackManagementServer::new(agent.clone());

    // Non-loopback bind must be rejected (Section 10)
    assert!(server
        .spawn_loopback("0.0.0.0:0".parse().unwrap(), cancel.clone())
        .await
        .is_err());

    let (ipc_addr, _ipc_handle) = server
        .spawn_loopback("127.0.0.1:0".parse().unwrap(), cancel.clone())
        .await
        .unwrap();

    let mut client = tokio::net::TcpStream::connect(ipc_addr).await.unwrap();

    // 1. Read-only token can fetch diagnostics (including observation limitation notice - Section 3)
    write_frame(
        &mut client,
        &AuthenticatedManagementEnvelope {
            auth_token: read_token_secret.to_string(),
            request: ManagementRequest::GetDiagnostics,
        },
    )
    .await
    .unwrap();
    let resp1: ManagementResponse = read_frame(&mut client).await.unwrap().unwrap();
    match resp1 {
        ManagementResponse::Diagnostics(diag) => {
            assert_eq!(
                diag.observation_limitation_notice,
                OBSERVATION_LIMITATION_DISCLOSURE
            );
        }
        other => panic!("Expected Diagnostics, got {other:?}"),
    }

    // 2. Read-only token is rejected when attempting an admin operation (RotateDeviceCredentials)
    write_frame(
        &mut client,
        &AuthenticatedManagementEnvelope {
            auth_token: read_token_secret.to_string(),
            request: ManagementRequest::RotateDeviceCredentials,
        },
    )
    .await
    .unwrap();
    let resp2: ManagementResponse = read_frame(&mut client).await.unwrap().unwrap();
    assert!(matches!(
        resp2,
        ManagementResponse::Error(CoreError {
            code: ErrorCode::Unauthorized,
            ..
        })
    ));

    // 3. Admin token revokes the read-only token, after which the read-only token is rejected
    write_frame(
        &mut client,
        &AuthenticatedManagementEnvelope {
            auth_token: admin_token_secret.to_string(),
            request: ManagementRequest::RevokeManagementToken {
                token_id: read_tok_id,
            },
        },
    )
    .await
    .unwrap();
    let resp3: ManagementResponse = read_frame(&mut client).await.unwrap().unwrap();
    assert!(matches!(resp3, ManagementResponse::TokenRevoked));

    write_frame(
        &mut client,
        &AuthenticatedManagementEnvelope {
            auth_token: read_token_secret.to_string(),
            request: ManagementRequest::GetDiagnostics,
        },
    )
    .await
    .unwrap();
    let resp4: ManagementResponse = read_frame(&mut client).await.unwrap().unwrap();
    assert!(matches!(
        resp4,
        ManagementResponse::Error(CoreError {
            code: ErrorCode::Unauthorized,
            ..
        })
    ));

    // 4. Bounded malformed protocol frame test: oversized length prefix (> 4 MiB) is immediately rejected
    let (mut r_half, mut w_half) = tokio::io::split(
        tokio::net::TcpStream::connect(ipc_addr).await.unwrap(),
    );
    let oversized_len = (MAX_PROTOCOL_FRAME_BYTES as u32) + 100;
    w_half.write_all(&oversized_len.to_be_bytes()).await.unwrap();
    w_half.flush().await.unwrap();
    let frame_res: Result<Option<PeerResponse>, CoreError> = read_frame(&mut r_half).await;
    assert!(frame_res.is_err() || frame_res.unwrap().is_none());

    cancel.cancel();
}

#[tokio::test]
async fn test_contract_from_activation_capability_revalidation_revocation_and_spool_protection() {
    let src_dir = TempDir::new().unwrap();
    let spool_dir = TempDir::new().unwrap();
    let archive_dir = TempDir::new().unwrap();

    let store = PersistenceStore::open_in_memory().await.unwrap();
    let col_id = CollectionId::generate();
    store
        .register_source_collection(&col_id, "Work", "local_filesystem_source")
        .await
        .unwrap();

    // Capture a pre-existing file BEFORE contract activation
    tokio::fs::write(src_dir.path().join("pre_existing.txt"), b"old-data")
        .await
        .unwrap();
    let src_adapter = LocalFilesystemSourceAdapter::new(src_dir.path());
    let obs = Arc::new(ObservationEngine::new(store.clone(), spool_dir.path()));
    let cancel = CancellationFlag::new();
    obs.run_scan_and_capture(
        &col_id,
        &src_adapter,
        &ScanAndCaptureOptions::default(),
        &cancel,
    )
    .await
    .unwrap();

    // Create a contract configured with `SelectionStartMode::FromActivation` and `RenameHandlingPolicy::ProvenanceEventOnly`
    let contract_id = ContractId::generate();
    let mapping_id = MappingId::generate();
    let src_dev = DeviceId::generate();
    let tgt_dev = DeviceId::generate();
    let (proposal, terms) = default_contract_document(
        contract_id.clone(),
        1,
        src_dev,
        tgt_dev,
        mapping_id.clone(),
        SelectionStartMode::FromActivation,
        RenameHandlingPolicy::ProvenanceEventOnly,
    );

    let cm = ContractManager::new(store.clone());
    let mut src_bindings = BTreeMap::new();
    src_bindings.insert(mapping_id.clone(), col_id.clone());
    cm.propose_contract_revision(&proposal, &src_bindings, "user")
        .await
        .unwrap();
    let mut tgt_ep = BTreeMap::new();
    tgt_ep.insert(mapping_id.clone(), "default".to_string());
    let caps = ReceivingCapabilityManifest::default();
    let (completed, approved) = cm
        .target_approve_revision(proposal, terms, &tgt_ep, &caps, "user")
        .await
        .unwrap();
    cm.source_confirm_revision(&completed, &approved.document_digest, &caps, "user")
        .await
        .unwrap();

    let transfer = TransferEngine::new(store.clone(), obs.clone());
    // Pre-existing file captured before activation must NOT be planned when `FromActivation` is set!
    let planned_initial = transfer
        .plan_deliveries_for_contract(&contract_id, 1)
        .await
        .unwrap();
    assert_eq!(planned_initial.len(), 0);

    // Now create a post-activation file -> it MUST be planned!
    tokio::fs::write(src_dir.path().join("post_activation.txt"), b"new-data")
        .await
        .unwrap();
    obs.run_scan_and_capture(
        &col_id,
        &src_adapter,
        &ScanAndCaptureOptions::default(),
        &cancel,
    )
    .await
    .unwrap();

    let planned_post = transfer
        .plan_deliveries_for_contract(&contract_id, 1)
        .await
        .unwrap();
    assert_eq!(planned_post.len(), 1);
    assert_eq!(planned_post[0].source_relative_path, "post_activation.txt");

    // Spool eviction protection: cannot evict spool object referenced by uncommitted delivery (Section 8)
    let ver = store
        .get_captured_version(&planned_post[0].version_id)
        .await
        .unwrap()
        .unwrap();
    let spool_id = ver.spool_object_id.unwrap();
    let evict_err = store.try_evict_spool_object(&spool_id).await.unwrap_err();
    assert_eq!(evict_err.code, ErrorCode::Conflict);

    // Rename file without changing content under `RenameHandlingPolicy::ProvenanceEventOnly` -> no new captured version!
    tokio::fs::rename(
        src_dir.path().join("post_activation.txt"),
        src_dir.path().join("renamed_post.txt"),
    )
    .await
    .unwrap();
    let mut opts_prov = ScanAndCaptureOptions::default();
    opts_prov.rename_policy = RenameHandlingPolicy::ProvenanceEventOnly;
    let rename_summary = obs
        .run_scan_and_capture(&col_id, &src_adapter, &opts_prov, &cancel)
        .await
        .unwrap();
    assert_eq!(rename_summary.renamed_detected, 1);
    assert_eq!(rename_summary.versions_captured, 0);

    // Capability loss suspends contract without silent downgrade (Section 11)
    let mut degraded_caps = ReceivingCapabilityManifest::default();
    degraded_caps
        .available_guarantees
        .remove(&DurabilityGuarantee::PowerLossDurable);
    let suspended = cm
        .revalidate_contracts_against_capabilities(&degraded_caps)
        .await
        .unwrap();
    assert_eq!(suspended, vec![contract_id.clone()]);
    assert_eq!(
        store
            .get_contract_revision(&contract_id, 1)
            .await
            .unwrap()
            .unwrap()
            .state,
        ContractState::SuspendedCapabilityLoss
    );

    // Restoring capability allows resuming contract; terminal revocation prevents resuming (Section 12)
    let _ = ArchiveManager::new(
        store.clone(),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            archive_dir.path(),
        )),
    );
    cm.resume_contract(&contract_id, 1, &caps, "user")
        .await
        .unwrap();
    cm.revoke_contract(&contract_id, 1, "user").await.unwrap();
    let resume_err = cm
        .resume_contract(&contract_id, 1, &caps, "user")
        .await
        .unwrap_err();
    assert_eq!(resume_err.code, ErrorCode::Revoked);
}

#[tokio::test]
async fn test_from_activation_never_scanned_folder_skips_existing_and_syncs_new_and_modified() {
    let tmp = TempDir::new().unwrap();
    let src_dir = tmp.path().join("src_folder");
    let src_nested = src_dir.join("nested");
    tokio::fs::create_dir_all(&src_nested).await.unwrap();
    tokio::fs::write(src_dir.join("old_a.txt"), b"original-a")
        .await
        .unwrap();
    tokio::fs::write(src_dir.join("old_b.txt"), b"original-b")
        .await
        .unwrap();
    tokio::fs::write(src_nested.join("old_c.txt"), b"original-c")
        .await
        .unwrap();

    let src_store = PersistenceStore::open(&tmp.path().join("src.db"))
        .await
        .unwrap();
    let tgt_store = PersistenceStore::open(&tmp.path().join("tgt.db"))
        .await
        .unwrap();
    let src_archive = tmp.path().join("src_archive");
    let tgt_archive = tmp.path().join("tgt_archive");
    tokio::fs::create_dir_all(&src_archive).await.unwrap();
    tokio::fs::create_dir_all(&tgt_archive).await.unwrap();

    let src_agent = OrcsyncAgent::initialize(
        src_store.clone(),
        Arc::new(MemoryCredentialStore::default()),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(&src_archive)),
        tmp.path().join("src_spool"),
        None,
        "Linux Source",
    )
    .await
    .unwrap();
    let tgt_agent = OrcsyncAgent::initialize(
        tgt_store.clone(),
        Arc::new(MemoryCredentialStore::default()),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(&tgt_archive)),
        tmp.path().join("tgt_spool"),
        None,
        "Android Receiver",
    )
    .await
    .unwrap();

    let cancel = CancellationFlag::new();
    let src_id = src_agent.current_identity().await;
    let tgt_id = tgt_agent.current_identity().await;

    // Spin up both mTLS PeerTargetServers with transfer engines attached (same as daemon/FFI)
    let src_server = PeerTargetServer::new(
        src_id.metadata.device_id.clone(),
        src_store.clone(),
        src_agent.identity_manager().clone(),
        src_agent.archive_manager().clone(),
        ReceivingCapabilityManifest::default(),
        0,
    )
    .with_transfer_engine(src_agent.transfer_engine().clone());
    let (src_addr, _src_handle) = src_server
        .spawn_listener(&src_id, "127.0.0.1:0".parse().unwrap(), cancel.clone())
        .await
        .unwrap();
    src_agent.set_peer_bound_addr(src_addr).await;

    let tgt_server = PeerTargetServer::new(
        tgt_id.metadata.device_id.clone(),
        tgt_store.clone(),
        tgt_agent.identity_manager().clone(),
        tgt_agent.archive_manager().clone(),
        ReceivingCapabilityManifest::default(),
        0,
    )
    .with_transfer_engine(tgt_agent.transfer_engine().clone());
    let (tgt_addr, _tgt_handle) = tgt_server
        .spawn_listener(&tgt_id, "127.0.0.1:0".parse().unwrap(), cancel.clone())
        .await
        .unwrap();
    tgt_agent.set_peer_bound_addr(tgt_addr).await;

    let src_tok = "src-test-token".to_string();
    let tgt_tok = "tgt-test-token".to_string();
    src_store
        .insert_management_token(
            &orcsync_core::domain::TokenId::generate(),
            "src",
            &src_tok,
            &["*".to_string()],
        )
        .await
        .unwrap();
    tgt_store
        .insert_management_token(
            &orcsync_core::domain::TokenId::generate(),
            "tgt",
            &tgt_tok,
            &["*".to_string()],
        )
        .await
        .unwrap();

    // Pair peers
    let src_offer = src_agent
        .identity_manager()
        .create_pairing_offer(&src_id, Some(src_addr.to_string()));
    let tgt_offer = tgt_agent
        .identity_manager()
        .create_pairing_offer(&tgt_id, Some(tgt_addr.to_string()));
    let _ = src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.clone(),
                request: ManagementRequest::ApprovePeerPairing {
                    expected_fingerprint_blake3: tgt_offer.cert_fingerprint_blake3.clone(),
                    offer: tgt_offer,
                },
            },
            &cancel,
        )
        .await;
    let _ = tgt_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tgt_tok.clone(),
                request: ManagementRequest::ApprovePeerPairing {
                    expected_fingerprint_blake3: src_offer.cert_fingerprint_blake3.clone(),
                    offer: src_offer,
                },
            },
            &cancel,
        )
        .await;

    // Register source collection WITHOUT scanning it first (real-world UX)
    let col_id = match src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.clone(),
                request: ManagementRequest::RegisterLocalSourceCollection {
                    label: "Docs".to_string(),
                    path: src_dir.to_string_lossy().to_string(),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::SourceCollectionRegistered(c) => c.collection_id,
        other => panic!("Unexpected register response: {other:?}"),
    };

    // Propose a "New files only" (`FromActivation`) contract and submit to receiver
    let contract_id = ContractId::generate();
    let mapping_id = MappingId::generate();
    let (proposal, mut terms) = default_contract_document(
        contract_id.clone(),
        1,
        src_id.metadata.device_id.clone(),
        tgt_id.metadata.device_id.clone(),
        mapping_id.clone(),
        SelectionStartMode::FromActivation,
        RenameHandlingPolicy::CreateNewEntry,
    );
    // Match source Unlimited size offer so single-step auto-activation runs via PushTargetApproval
    terms.get_mut(&mapping_id).unwrap().max_accepted_file_bytes = None;
    let mut src_bindings = BTreeMap::new();
    src_bindings.insert(mapping_id.clone(), col_id.clone());

    assert!(matches!(
        src_agent
            .execute_authenticated(
                AuthenticatedManagementEnvelope {
                    auth_token: src_tok.clone(),
                    request: ManagementRequest::ProposeContract {
                        proposal: proposal.clone(),
                        local_source_bindings: src_bindings,
                    },
                },
                &cancel,
            )
            .await,
        ManagementResponse::ContractRevision(_)
    ));
    assert!(matches!(
        src_agent
            .execute_authenticated(
                AuthenticatedManagementEnvelope {
                    auth_token: src_tok.clone(),
                    request: ManagementRequest::SubmitProposalToPeer {
                        contract_id: contract_id.clone(),
                        revision: 1,
                    },
                },
                &cancel,
            )
            .await,
        ManagementResponse::ContractRevision(_)
    ));

    // Receiver approves -> pushes PushTargetApproval -> source auto-activates & snapshots baseline
    let mut tgt_endpoints = BTreeMap::new();
    tgt_endpoints.insert(mapping_id.clone(), "default_archive".to_string());
    let mut local_rules = BTreeMap::new();
    local_rules.insert(mapping_id.clone(), RoutingRule::default());
    let approve_resp = tgt_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tgt_tok.clone(),
                request: ManagementRequest::TargetApproveContract {
                    proposal,
                    target_terms: terms,
                    local_target_endpoints: tgt_endpoints,
                    local_routing_rules: local_rules,
                    preset_id: None,
                    share_layout_preview_with_sender: false,
                    collision_policy: None,
                },
            },
            &cancel,
        )
        .await;
    assert!(
        matches!(approve_resp, ManagementResponse::ContractRevision(ref r) if r.state == ContractState::Active),
        "Expected auto-activated contract, got {approve_resp:?}"
    );

    // First scan & sync right after activation: MUST NOT capture or send any pre-existing files!
    let scan_opts = ScanAndCaptureOptions {
        capture_enabled: true,
        direct_stream_no_spool: true,
        ..ScanAndCaptureOptions::default()
    };
    let scan1 = match src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.clone(),
                request: ManagementRequest::RunScanAndCapture {
                    collection_id: col_id.clone(),
                    options: scan_opts.clone(),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ScanCompleted(s) => s,
        other => panic!("Unexpected scan1 response: {other:?}"),
    };
    assert_eq!(scan1.entries_enumerated, 3);
    assert_eq!(
        scan1.versions_captured, 0,
        "Pre-existing files must not be hashed/captured for FromActivation-only collection"
    );

    let xfer1 = match src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.clone(),
                request: ManagementRequest::RunRemoteIngestion {
                    target_addr: String::new(),
                    contract_id: contract_id.clone(),
                    revision: 1,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::TransferCompleted(t) => t,
        other => panic!("Unexpected xfer1 response: {other:?}"),
    };
    assert_eq!(xfer1.deliveries_committed, 0);
    assert!(tgt_store.list_archive_entries().await.unwrap().is_empty());

    // Now add a brand-new file AND modify one pre-existing file after activation
    tokio::fs::write(src_dir.join("new_after.txt"), b"brand-new-file-content")
        .await
        .unwrap();
    tokio::fs::write(src_dir.join("old_a.txt"), b"modified-after-activation-longer")
        .await
        .unwrap();

    let scan2 = match src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.clone(),
                request: ManagementRequest::RunScanAndCapture {
                    collection_id: col_id.clone(),
                    options: scan_opts.clone(),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ScanCompleted(s) => s,
        other => panic!("Unexpected scan2 response: {other:?}"),
    };
    assert_eq!(scan2.versions_captured, 2);

    let xfer2 = match src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.clone(),
                request: ManagementRequest::RunRemoteIngestion {
                    target_addr: String::new(),
                    contract_id: contract_id.clone(),
                    revision: 1,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::TransferCompleted(t) => t,
        other => panic!("Unexpected xfer2 response: {other:?}"),
    };
    assert_eq!(xfer2.deliveries_committed, 2);

    let received = tgt_store.list_archive_entries().await.unwrap();
    let received_src_paths: BTreeSet<String> = received
        .into_iter()
        .map(|e| e.source_relative_path)
        .collect();
    assert_eq!(received_src_paths.len(), 2);
    assert!(received_src_paths.contains("new_after.txt"));
    assert!(received_src_paths.contains("old_a.txt"));
    assert!(!received_src_paths.contains("old_b.txt"));
    assert!(!received_src_paths.contains("nested/old_c.txt"));

    // Subsequent sync with no new changes must remain a clean no-op
    let scan3 = match src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.clone(),
                request: ManagementRequest::RunScanAndCapture {
                    collection_id: col_id,
                    options: scan_opts,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ScanCompleted(s) => s,
        other => panic!("Unexpected scan3 response: {other:?}"),
    };
    assert_eq!(scan3.versions_captured, 0);

    cancel.cancel();
}

#[tokio::test]
async fn test_from_activation_and_include_existing_coexisting_on_same_folder() {
    let tmp = TempDir::new().unwrap();
    let src_dir = tmp.path().join("shared_src");
    tokio::fs::create_dir_all(&src_dir).await.unwrap();
    tokio::fs::write(src_dir.join("existing_1.txt"), b"pre-1")
        .await
        .unwrap();
    tokio::fs::write(src_dir.join("existing_2.txt"), b"pre-2")
        .await
        .unwrap();

    let store = PersistenceStore::open(&tmp.path().join("node.db"))
        .await
        .unwrap();
    let archive_dir = tmp.path().join("archive");
    tokio::fs::create_dir_all(&archive_dir).await.unwrap();
    let agent = OrcsyncAgent::initialize(
        store.clone(),
        Arc::new(MemoryCredentialStore::default()),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(&archive_dir)),
        tmp.path().join("spool"),
        None,
        "Dual Contract Source",
    )
    .await
    .unwrap();
    let cancel = CancellationFlag::new();
    let tok = "dual-test-token".to_string();
    store
        .insert_management_token(
            &orcsync_core::domain::TokenId::generate(),
            "local",
            &tok,
            &["*".to_string()],
        )
        .await
        .unwrap();

    let col_id = match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.clone(),
                request: ManagementRequest::RegisterLocalSourceCollection {
                    label: "Shared".to_string(),
                    path: src_dir.to_string_lossy().to_string(),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::SourceCollectionRegistered(c) => c.collection_id,
        other => panic!("Unexpected register response: {other:?}"),
    };

    let src_dev = agent.current_identity().await.metadata.device_id;
    let tgt_dev_a = DeviceId::generate();
    let tgt_dev_b = DeviceId::generate();
    let caps = ReceivingCapabilityManifest::default();
    let cm = ContractManager::new(store.clone());

    // Contract A: FromActivation (activated BEFORE any scan)
    let cid_from = ContractId::generate();
    let mid_from = MappingId::generate();
    let (prop_from, terms_from) = default_contract_document(
        cid_from.clone(),
        1,
        src_dev.clone(),
        tgt_dev_a,
        mid_from.clone(),
        SelectionStartMode::FromActivation,
        RenameHandlingPolicy::CreateNewEntry,
    );
    let mut bind_from = BTreeMap::new();
    bind_from.insert(mid_from.clone(), col_id.clone());
    cm.propose_contract_revision(&prop_from, &bind_from, "user")
        .await
        .unwrap();
    let mut tgt_ep_from = BTreeMap::new();
    tgt_ep_from.insert(mid_from.clone(), "default_archive".to_string());
    let (comp_from, appr_from) = cm
        .target_approve_revision(prop_from, terms_from, &tgt_ep_from, &caps, "user")
        .await
        .unwrap();
    assert!(matches!(
        agent
            .execute_authenticated(
                AuthenticatedManagementEnvelope {
                    auth_token: tok.clone(),
                    request: ManagementRequest::SourceConfirmContract {
                        completed_doc: comp_from,
                        expected_target_digest: appr_from.document_digest,
                    },
                },
                &cancel,
            )
            .await,
        ManagementResponse::ContractRevision(_)
    ));

    // Contract B: IncludeExisting on the EXACT same source collection
    let cid_inc = ContractId::generate();
    let mid_inc = MappingId::generate();
    let (prop_inc, terms_inc) = default_contract_document(
        cid_inc.clone(),
        1,
        src_dev,
        tgt_dev_b,
        mid_inc.clone(),
        SelectionStartMode::IncludeExisting,
        RenameHandlingPolicy::CreateNewEntry,
    );
    let mut bind_inc = BTreeMap::new();
    bind_inc.insert(mid_inc.clone(), col_id.clone());
    cm.propose_contract_revision(&prop_inc, &bind_inc, "user")
        .await
        .unwrap();
    let mut tgt_ep_inc = BTreeMap::new();
    tgt_ep_inc.insert(mid_inc.clone(), "default_archive".to_string());
    let (comp_inc, appr_inc) = cm
        .target_approve_revision(prop_inc, terms_inc, &tgt_ep_inc, &caps, "user")
        .await
        .unwrap();
    assert!(matches!(
        agent
            .execute_authenticated(
                AuthenticatedManagementEnvelope {
                    auth_token: tok.clone(),
                    request: ManagementRequest::SourceConfirmContract {
                        completed_doc: comp_inc,
                        expected_target_digest: appr_inc.document_digest,
                    },
                },
                &cancel,
            )
            .await,
        ManagementResponse::ContractRevision(_)
    ));

    // Scan captures pre-existing files because Contract B is IncludeExisting
    let scan_opts = ScanAndCaptureOptions {
        capture_enabled: true,
        direct_stream_no_spool: true,
        ..ScanAndCaptureOptions::default()
    };
    let scan = match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.clone(),
                request: ManagementRequest::RunScanAndCapture {
                    collection_id: col_id.clone(),
                    options: scan_opts.clone(),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ScanCompleted(s) => s,
        other => panic!("Unexpected scan response: {other:?}"),
    };
    assert_eq!(scan.versions_captured, 2);

    // Contract B (IncludeExisting) MUST plan both existing files
    let planned_inc = agent
        .transfer_engine()
        .plan_deliveries_for_contract(&cid_inc, 1)
        .await
        .unwrap();
    assert_eq!(planned_inc.len(), 2);

    // Contract A (FromActivation) MUST plan ZERO existing files despite their later journal_seq_no!
    let planned_from = agent
        .transfer_engine()
        .plan_deliveries_for_contract(&cid_from, 1)
        .await
        .unwrap();
    assert_eq!(
        planned_from.len(),
        0,
        "FromActivation contract must ignore baseline-matching existing files even when captured for another contract"
    );

    // Adding a post-activation file must be planned by BOTH contracts
    tokio::fs::write(src_dir.join("post_both.txt"), b"after-both")
        .await
        .unwrap();
    let _ = agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok,
                request: ManagementRequest::RunScanAndCapture {
                    collection_id: col_id,
                    options: scan_opts,
                },
            },
            &cancel,
        )
        .await;

    let planned_from_2 = agent
        .transfer_engine()
        .plan_deliveries_for_contract(&cid_from, 1)
        .await
        .unwrap();
    assert_eq!(planned_from_2.len(), 1);
    assert_eq!(planned_from_2[0].source_relative_path, "post_both.txt");

    let planned_inc_2 = agent
        .transfer_engine()
        .plan_deliveries_for_contract(&cid_inc, 1)
        .await
        .unwrap();
    assert_eq!(planned_inc_2.len(), 3);
}

#[tokio::test]
async fn test_local_target_durable_verify_staging_and_publish_cross_platform() {
    use orcsync_core::platform::TargetAdapter;

    let archive_dir = TempDir::new().unwrap();
    let adapter = LocalFilesystemTargetAdapter::with_default_desktop_capabilities(archive_dir.path());
    let payload = b"durable-windows-flush-test-payload";
    let digest = ContentDigest::blake3_from_bytes(payload);

    let offset = adapter.prepare_staging("stg_win_durable").await.unwrap();
    assert_eq!(offset, 0);
    let written = adapter
        .append_staging_chunk("stg_win_durable", 0, payload)
        .await
        .unwrap();
    assert_eq!(written, payload.len() as u64);

    // Must open with write access when durable=true so Windows FlushFileBuffers succeeds.
    adapter
        .verify_staging("stg_win_durable", payload.len() as u64, &digest, true)
        .await
        .expect("durable verify_staging must succeed across Linux/macOS/Windows");

    let mut guarantees = BTreeSet::new();
    guarantees.insert(DurabilityGuarantee::AtomicVisibility);
    guarantees.insert(DurabilityGuarantee::PowerLossDurable);
    guarantees.insert(DurabilityGuarantee::ReadBackVerified);
    adapter
        .publish_staged(
            "stg_win_durable",
            "Shared/(invalid).txt",
            payload.len() as u64,
            &digest,
            &guarantees,
        )
        .await
        .unwrap();

    assert_eq!(
        adapter
            .read_published_bytes("Shared/(invalid).txt")
            .await
            .unwrap(),
        payload
    );
}



