use orcsync_core::contracts::{ContractDocument, SourceMappingOffer, TargetMappingTerms};
use orcsync_core::domain::{
    CollectionId, ContractId, ContractState, DurabilityGuarantee, MappingId,
    RenameHandlingPolicy, SelectionStartMode, TargetNamingPolicy,
};
use orcsync_core::management::{
    normalize_location_key, AuthenticatedManagementEnvelope, ManagementRequest,
    ManagementResponse, OrcsyncAgent,
};
use orcsync_core::observation::ScanAndCaptureOptions;
use orcsync_core::persistence::{PersistenceStore, StoredContractRevision};
use orcsync_core::platform::{
    CancellationFlag, FileCredentialStore, LocalFilesystemTargetAdapter,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use tempfile::TempDir;

#[test]
fn normalize_location_key_handles_paths_and_saf_uris() {
    // POSIX paths with trailing slashes, redundant separators, and dot segments
    assert_eq!(
        normalize_location_key("/home/user/Pictures/Screenshots/"),
        "/home/user/Pictures/Screenshots"
    );
    assert_eq!(
        normalize_location_key("/home/user//Pictures/./Screenshots///"),
        "/home/user/Pictures/Screenshots"
    );
    assert_eq!(normalize_location_key("/"), "/");

    // Windows paths
    assert_eq!(
        normalize_location_key(r"c:\Users\Alice\Shared\"),
        "C:/Users/Alice/Shared"
    );
    assert_eq!(
        normalize_location_key("C:/Users/Alice/Shared"),
        "C:/Users/Alice/Shared"
    );

    // Android SAF URIs with percent-encoding case differences and trailing slashes
    let saf_a = "content://com.android.externalstorage.documents/tree/primary%3ADownload%2FOrcsync%2FShared";
    let saf_b = "content://COM.ANDROID.EXTERNALSTORAGE.DOCUMENTS/tree/primary%3aDownload%2fOrcsync%2fShared%2F";
    let saf_doc = "content://com.android.externalstorage.documents/tree/primary%3ADownload%2FOrcsync%2FShared/document/primary%3ADownload%2FOrcsync%2FShared";
    assert_eq!(normalize_location_key(saf_a), normalize_location_key(saf_b));
    assert_eq!(
        normalize_location_key(saf_a),
        normalize_location_key(saf_doc)
    );
    assert_ne!(
        normalize_location_key(saf_a),
        normalize_location_key(
            "content://com.android.externalstorage.documents/tree/primary%3APictures%2FScreenshots"
        )
    );
}

#[tokio::test]
async fn register_local_source_collection_reuses_existing_path_and_preserves_counts() {
    let dir = TempDir::new().unwrap();
    let store = PersistenceStore::open(&dir.path().join("node.db"))
        .await
        .unwrap();
    let agent = OrcsyncAgent::initialize(
        store,
        Arc::new(FileCredentialStore::new(dir.path().join("creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            dir.path().join("dest"),
        )),
        dir.path().join("spool"),
        None,
        "Test Phone",
    )
    .await
    .unwrap();

    let tok = "test-token-dedup";
    agent
        .create_management_token(
            "ui",
            tok,
            &["read".to_string(), "write".to_string(), "admin".to_string()],
        )
        .await
        .unwrap();
    let cancel = CancellationFlag::new();

    let shared_dir = dir.path().join("Shared");
    tokio::fs::create_dir_all(&shared_dir).await.unwrap();
    tokio::fs::write(shared_dir.join("a.txt"), b"hello")
        .await
        .unwrap();
    tokio::fs::write(shared_dir.join("b.txt"), b"world")
        .await
        .unwrap();

    // First registration
    let col1 = match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::RegisterLocalSourceCollection {
                    label: "Shared".to_string(),
                    path: shared_dir.to_string_lossy().to_string(),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::SourceCollectionRegistered(c) => c,
        other => panic!("unexpected response: {other:?}"),
    };

    // Scan so indexed_files_count becomes 2
    let _ = agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::RunScanAndCapture {
                    collection_id: col1.collection_id.clone(),
                    options: ScanAndCaptureOptions::default(),
                },
            },
            &cancel,
        )
        .await;

    // Second registration of the EXACT same folder with a trailing slash must reuse col1!
    let col2 = match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::RegisterLocalSourceCollection {
                    label: "Shared".to_string(),
                    path: format!("{}/", shared_dir.to_string_lossy()),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::SourceCollectionRegistered(c) => c,
        other => panic!("unexpected response: {other:?}"),
    };

    assert_eq!(col2.collection_id, col1.collection_id);
    assert_eq!(col2.indexed_files_count, 2);

    let listed = match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::ListSourceCollections,
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::SourceCollections { items } => items,
        other => panic!("unexpected list response: {other:?}"),
    };
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].collection_id, col1.collection_id);
    assert_eq!(listed[0].indexed_files_count, 2);
}

#[tokio::test]
async fn legacy_duplicate_source_collections_are_deduplicated_and_pruned_on_delete_contract() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("node.db");
    let shared_dir = dir.path().join("Shared");
    tokio::fs::create_dir_all(&shared_dir).await.unwrap();
    tokio::fs::write(shared_dir.join("photo1.jpg"), b"img1")
        .await
        .unwrap();

    // Seed a legacy DB with TWO source collections pointing to the exact same path
    let store = PersistenceStore::open(&db_path).await.unwrap();
    let col_stale = CollectionId::generate();
    let col_active = CollectionId::generate();
    store
        .register_source_collection(&col_stale, "Shared", "local_filesystem_source")
        .await
        .unwrap();
    store
        .register_source_collection(&col_active, "Shared", "local_filesystem_source")
        .await
        .unwrap();
    let mut legacy_paths: BTreeMap<CollectionId, String> = BTreeMap::new();
    legacy_paths.insert(col_stale.clone(), shared_dir.to_string_lossy().to_string());
    legacy_paths.insert(
        col_active.clone(),
        format!("{}/", shared_dir.to_string_lossy()),
    );
    store
        .set_node_setting("local_source_collection_paths", &legacy_paths)
        .await
        .unwrap();

    let agent = OrcsyncAgent::initialize(
        store.clone(),
        Arc::new(FileCredentialStore::new(dir.path().join("creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            dir.path().join("dest"),
        )),
        dir.path().join("spool"),
        None,
        "Test Phone",
    )
    .await
    .unwrap();

    let tok = "test-token-legacy";
    agent
        .create_management_token(
            "ui",
            tok,
            &["read".to_string(), "write".to_string(), "admin".to_string()],
        )
        .await
        .unwrap();
    let cancel = CancellationFlag::new();

    // Scan ONLY col_active so col_active has 1 indexed file and col_stale has 0
    let _ = agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::RunScanAndCapture {
                    collection_id: col_active.clone(),
                    options: ScanAndCaptureOptions::default(),
                },
            },
            &cancel,
        )
        .await;

    // Bind col_stale to a revoked contract and delete that contract
    let my_id = agent.current_identity().await.metadata.device_id;
    let peer_id = orcsync_core::domain::DeviceId::generate();
    let cid = ContractId::generate();
    let mid = MappingId::generate();
    let doc = ContractDocument {
        schema_version: orcsync_core::contracts::CURRENT_CONTRACT_SCHEMA_VERSION,
        protocol_version: orcsync_core::contracts::CURRENT_PROTOCOL_VERSION,
        contract_id: cid.clone(),
        revision: 1,
        source_device_id: my_id,
        target_device_id: peer_id,
        expires_at: None,
        source_mappings: vec![SourceMappingOffer {
            mapping_id: mid.clone(),
            label: "Shared".to_string(),
            selection_start_mode: SelectionStartMode::IncludeExisting,
            rename_policy: RenameHandlingPolicy::CreateNewEntry,
            include_extensions: vec![],
            max_file_bytes: None,
            offered_metadata_fields: vec!["fs.mtime".to_string()],
        }],
        target_terms: BTreeMap::new(),
    };
    store
        .bind_contract_mapping_local(&cid, &mid, Some(&col_stale), None)
        .await
        .unwrap();
    store
        .upsert_contract_revision(&StoredContractRevision {
            contract_id: cid.clone(),
            revision: 1,
            source_device_id: doc.source_device_id.clone(),
            target_device_id: doc.target_device_id.clone(),
            document_json: doc.canonical_json().unwrap(),
            document_digest: doc.canonical_digest().unwrap(),
            state: ContractState::Revoked,
            source_approved_at: Some(chrono::Utc::now()),
            target_approved_at: None,
            source_confirmed_at: None,
            activated_at_seq_no: 0,
            updated_at: chrono::Utc::now(),
            local_alias: None,
        })
        .await
        .unwrap();

    // Even before deleting, ListSourceCollections must deduplicate to 1 entry with count=1!
    let before_delete = match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::ListSourceCollections,
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::SourceCollections { items } => items,
        other => panic!("unexpected list resp: {other:?}"),
    };
    assert_eq!(before_delete.len(), 1);
    assert_eq!(before_delete[0].collection_id, col_active);
    assert_eq!(before_delete[0].indexed_files_count, 1);

    // After deleting the revoked contract, col_stale is pruned from DB and col_active (1 file) remains!
    match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::DeleteContract {
                    contract_id: cid,
                    revision: 1,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ContractDeleted { .. } => {}
        other => panic!("expected delete to succeed: {other:?}"),
    }

    // col_stale was pruned cleanly from SQLite
    let raw_db_cols = store.list_source_collections().await.unwrap();
    assert_eq!(raw_db_cols.len(), 1);
    assert_eq!(raw_db_cols[0].collection_id, col_active);

    let after_delete = match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::ListSourceCollections,
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::SourceCollections { items } => items,
        other => panic!("unexpected list resp: {other:?}"),
    };
    assert_eq!(after_delete.len(), 1);
    assert_eq!(after_delete[0].collection_id, col_active);
    assert_eq!(after_delete[0].indexed_files_count, 1);
}

#[tokio::test]
async fn received_destinations_exclude_expired_and_empty_revoked_and_collapse_duplicates() {
    let dir = TempDir::new().unwrap();
    let store = PersistenceStore::open(&dir.path().join("tgt.db"))
        .await
        .unwrap();
    let dest_root = dir.path().join("Shared");
    tokio::fs::create_dir_all(&dest_root).await.unwrap();

    let agent = OrcsyncAgent::initialize(
        store.clone(),
        Arc::new(FileCredentialStore::new(dir.path().join("creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            &dest_root,
        )),
        dir.path().join("spool"),
        None,
        "Laptop",
    )
    .await
    .unwrap();

    let tok = "test-token-recv";
    agent
        .create_management_token(
            "ui",
            tok,
            &["read".to_string(), "write".to_string(), "admin".to_string()],
        )
        .await
        .unwrap();
    let cancel = CancellationFlag::new();

    let my_id = agent.current_identity().await.metadata.device_id;
    let src_peer = orcsync_core::domain::DeviceId::generate();

    // Helper to insert a target contract revision bound to dest_root
    let insert_contract = |state: ContractState, label: &str, root: &str| {
        let store = store.clone();
        let my_id = my_id.clone();
        let src_peer = src_peer.clone();
        let label = label.to_string();
        let root = root.to_string();
        async move {
            let cid = ContractId::generate();
            let mid = MappingId::generate();
            let mut terms = BTreeMap::new();
            terms.insert(
                mid.clone(),
                TargetMappingTerms {
                    mapping_id: mid.clone(),
                    routing_rule: None,
                    naming_policy: TargetNamingPolicy::default(),
                    required_guarantees: BTreeSet::from([DurabilityGuarantee::AtomicVisibility]),
                    max_accepted_file_bytes: None,
                },
            );
            let doc = ContractDocument {
                schema_version: orcsync_core::contracts::CURRENT_CONTRACT_SCHEMA_VERSION,
                protocol_version: orcsync_core::contracts::CURRENT_PROTOCOL_VERSION,
                contract_id: cid.clone(),
                revision: 1,
                source_device_id: src_peer,
                target_device_id: my_id,
                expires_at: None,
                source_mappings: vec![SourceMappingOffer {
                    mapping_id: mid.clone(),
                    label,
                    selection_start_mode: SelectionStartMode::IncludeExisting,
                    rename_policy: RenameHandlingPolicy::CreateNewEntry,
                    include_extensions: vec![],
                    max_file_bytes: None,
                    offered_metadata_fields: vec!["fs.mtime".to_string()],
                }],
                target_terms: terms,
            };
            store
                .bind_contract_mapping_local(&cid, &mid, None, Some(&root))
                .await
                .unwrap();
            store
                .upsert_contract_revision(&StoredContractRevision {
                    contract_id: cid.clone(),
                    revision: 1,
                    source_device_id: doc.source_device_id.clone(),
                    target_device_id: doc.target_device_id.clone(),
                    document_json: doc.canonical_json().unwrap(),
                    document_digest: doc.canonical_digest().unwrap(),
                    state,
                    source_approved_at: Some(chrono::Utc::now()),
                    target_approved_at: Some(chrono::Utc::now()),
                    source_confirmed_at: Some(chrono::Utc::now()),
                    activated_at_seq_no: 0,
                    updated_at: chrono::Utc::now(),
                    local_alias: None,
                })
                .await
                .unwrap();
            cid
        }
    };

    let root_str = dest_root.to_string_lossy().to_string();
    // 1. Expired contract -> must NEVER show up
    let _ = insert_contract(ContractState::Expired, "Expired Sync", &root_str).await;
    // 2. Revoked contract with 0 files -> must NEVER show up
    let _ = insert_contract(ContractState::Revoked, "Old Shared", &root_str).await;
    // 3. Active contract for the same folder (with trailing slash!)
    let active_cid =
        insert_contract(ContractState::Active, "Shared", &format!("{root_str}/")).await;
    // 4. Another active contract pointing to the same canonical root
    let _ = insert_contract(ContractState::Paused, "Shared Old", &root_str).await;

    let items = match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::QueryReceivedDestinationSummaries,
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ReceivedDestinationSummaries { items } => items,
        other => panic!("unexpected summaries resp: {other:?}"),
    };

    // Only ONE collapsed entry for dest_root, preferring the Active contract!
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].contract_id, active_cid);
    assert_eq!(items[0].contract_state, ContractState::Active);
    assert_eq!(items[0].sync_name, "Shared");
}
