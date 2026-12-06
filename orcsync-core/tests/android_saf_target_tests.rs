//! Integration tests for ADR-0003 Phase 3: `AndroidSafTargetAdapter`, `ArchiveManager::adapter_for_root`,
//! SAF default destination persistence, and POSIX <-> SAF / SAF <-> SAF ADR-0002 migrations.

use async_trait::async_trait;
use orcsync_core::contracts::{
    ContractDocument, ReceivingCapabilityManifest, SourceMappingOffer, TargetMappingTerms,
    CURRENT_CONTRACT_SCHEMA_VERSION, CURRENT_PROTOCOL_VERSION,
};
use orcsync_core::domain::{
    AvailabilityState, ContentDigest, ContractId, ContractState, CoreError, DurabilityGuarantee,
    ErrorCode, MappingId, MigrationJobStatus, RenameHandlingPolicy, SelectionStartMode,
    TargetNamingPolicy, TokenId,
};
use orcsync_core::management::{
    AgentInitOptions, ManagementRequest, ManagementResponse, OrcsyncAgent,
};
use orcsync_core::observation::ScanAndCaptureOptions;
use orcsync_core::persistence::PersistenceStore;
use orcsync_core::platform::{
    AndroidSafTargetAdapter, CancellationFlag, FileCredentialStore, LocalFilesystemTargetAdapter,
    TargetAdapter,
};
use orcsync_core::routing::RoutingRule;
use orcsync_core::saf_bridge::{
    AndroidSafTargetBridge, SafTargetCheckResult, SafTargetMoveOutcome, SafTargetStatResult,
};
use orcsync_core::transfer::PeerTargetServer;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};
use tempfile::TempDir;
use tokio::io::{AsyncRead, AsyncSeekExt};

/// Filesystem-backed mock implementation of `AndroidSafTargetBridge` for deterministic CI testing.
struct MockSafTargetBridge {
    roots: RwLock<HashMap<String, PathBuf>>,
    writable: AtomicBool,
    permission_denied: AtomicBool,
    supports_rename: AtomicBool,
    supports_move: AtomicBool,
    corrupt_next_write: AtomicBool,
    stat_calls: AtomicUsize,
    read_calls: AtomicUsize,
}

impl MockSafTargetBridge {
    fn new() -> Self {
        Self {
            roots: RwLock::new(HashMap::new()),
            writable: AtomicBool::new(true),
            permission_denied: AtomicBool::new(false),
            supports_rename: AtomicBool::new(true),
            supports_move: AtomicBool::new(true),
            corrupt_next_write: AtomicBool::new(false),
            stat_calls: AtomicUsize::new(0),
            read_calls: AtomicUsize::new(0),
        }
    }

    fn reset_io_counters(&self) {
        self.stat_calls.store(0, Ordering::SeqCst);
        self.read_calls.store(0, Ordering::SeqCst);
    }

    fn register_root(&self, uri: &str, dir: PathBuf) {
        std::fs::create_dir_all(&dir).unwrap();
        self.roots.write().unwrap().insert(uri.to_string(), dir);
    }

    fn root_dir(&self, uri: &str) -> Result<PathBuf, CoreError> {
        if self.permission_denied.load(Ordering::SeqCst) {
            return Err(CoreError::new(
                ErrorCode::MissingPermission,
                "Mock SAF permission revoked",
            ));
        }
        self.roots
            .read()
            .unwrap()
            .get(uri)
            .cloned()
            .ok_or_else(|| CoreError::new(ErrorCode::UnavailableSource, format!("Unknown SAF root {uri}")))
    }

    fn resolve_path(&self, root_uri: &str, rel_path: &str) -> Result<PathBuf, CoreError> {
        let mut p = self.root_dir(root_uri)?;
        for seg in rel_path.split('/') {
            if seg.is_empty() || seg == "." || seg == ".." {
                return Err(CoreError::new(ErrorCode::ValidationError, "Invalid rel_path"));
            }
            p.push(seg);
        }
        Ok(p)
    }
}

#[async_trait]
impl AndroidSafTargetBridge for MockSafTargetBridge {
    async fn target_check(&self, root_uri: &str) -> Result<SafTargetCheckResult, CoreError> {
        if self.permission_denied.load(Ordering::SeqCst) {
            return Ok(SafTargetCheckResult {
                state: AvailabilityState::PermissionDenied,
                writable: false,
                supports_rename: false,
                supports_move: false,
                available_bytes: None,
                detail: Some("Permission revoked".to_string()),
            });
        }
        let exists = self.roots.read().unwrap().contains_key(root_uri);
        if !exists {
            return Ok(SafTargetCheckResult {
                state: AvailabilityState::Unavailable,
                writable: false,
                supports_rename: false,
                supports_move: false,
                available_bytes: None,
                detail: Some("Root not registered".to_string()),
            });
        }
        let writable = self.writable.load(Ordering::SeqCst);
        Ok(SafTargetCheckResult {
            state: AvailabilityState::Available,
            writable,
            supports_rename: writable && self.supports_rename.load(Ordering::SeqCst),
            supports_move: writable && self.supports_move.load(Ordering::SeqCst),
            available_bytes: Some(4 * 1024 * 1024 * 1024),
            detail: None,
        })
    }

    async fn target_resolve_subfolder(
        &self,
        root_uri: &str,
        name: &str,
    ) -> Result<String, CoreError> {
        let base = self.root_dir(root_uri)?;
        let sub = base.join(name);
        tokio::fs::create_dir_all(&sub).await?;
        let child_uri = format!("{root_uri}/document/primary%3A{name}");
        self.roots
            .write()
            .unwrap()
            .insert(child_uri.clone(), sub);
        Ok(child_uri)
    }

    async fn target_stat(
        &self,
        root_uri: &str,
        rel_path: &str,
    ) -> Result<Option<SafTargetStatResult>, CoreError> {
        self.stat_calls.fetch_add(1, Ordering::SeqCst);
        let p = self.resolve_path(root_uri, rel_path)?;
        match tokio::fs::metadata(&p).await {
            Ok(m) => Ok(Some(SafTargetStatResult {
                is_dir: m.is_dir(),
                byte_len: m.len(),
                document_uri: format!("{root_uri}/doc/{rel_path}"),
                flags: 0,
            })),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(CoreError::from(e)),
        }
    }

    async fn target_read_stream(
        &self,
        root_uri: &str,
        rel_path: &str,
        offset: u64,
    ) -> Result<Box<dyn AsyncRead + Unpin + Send>, CoreError> {
        self.read_calls.fetch_add(1, Ordering::SeqCst);
        let p = self.resolve_path(root_uri, rel_path)?;
        let mut f = match tokio::fs::File::open(&p).await {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(CoreError::new(ErrorCode::NotFound, "SAF file not found"));
            }
            Err(e) => return Err(CoreError::from(e)),
        };
        if offset > 0 {
            f.seek(std::io::SeekFrom::Start(offset)).await?;
        }
        Ok(Box::new(f))
    }

    async fn target_write_from_file(
        &self,
        root_uri: &str,
        rel_path: &str,
        src_file: &Path,
        _byte_len: u64,
        _mime: &str,
        _atomic: bool,
        _fsync: bool,
    ) -> Result<String, CoreError> {
        if !self.writable.load(Ordering::SeqCst) {
            return Err(CoreError::new(ErrorCode::MissingPermission, "Read-only SAF root"));
        }
        let dst = self.resolve_path(root_uri, rel_path)?;
        if dst.exists() {
            return Err(CoreError::new(ErrorCode::Conflict, "target_exists"));
        }
        if let Some(parent) = dst.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let mut bytes = tokio::fs::read(src_file).await?;
        if self.corrupt_next_write.swap(false, Ordering::SeqCst) && !bytes.is_empty() {
            bytes[0] ^= 0xFF;
        }
        tokio::fs::write(&dst, &bytes).await?;
        Ok(format!("{root_uri}/doc/{rel_path}"))
    }

    async fn target_move(
        &self,
        root_uri: &str,
        src_rel: &str,
        dst_rel: &str,
    ) -> Result<SafTargetMoveOutcome, CoreError> {
        if !self.supports_move.load(Ordering::SeqCst) {
            return Ok(SafTargetMoveOutcome::Unsupported);
        }
        let src = self.resolve_path(root_uri, src_rel)?;
        let dst = self.resolve_path(root_uri, dst_rel)?;
        if !src.exists() {
            return Err(CoreError::new(ErrorCode::NotFound, "source missing"));
        }
        if dst.exists() {
            return Ok(SafTargetMoveOutcome::TargetExists);
        }
        if let Some(parent) = dst.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        tokio::fs::rename(&src, &dst).await?;
        Ok(SafTargetMoveOutcome::Moved)
    }

    async fn target_delete_file(
        &self,
        root_uri: &str,
        rel_path: &str,
    ) -> Result<bool, CoreError> {
        let p = self.resolve_path(root_uri, rel_path)?;
        match tokio::fs::remove_file(&p).await {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(CoreError::from(e)),
        }
    }

    async fn target_delete_empty_dir(
        &self,
        root_uri: &str,
        rel_path: &str,
    ) -> Result<bool, CoreError> {
        let p = self.resolve_path(root_uri, rel_path)?;
        match tokio::fs::remove_dir(&p).await {
            Ok(()) => Ok(true),
            Err(_) => Ok(false),
        }
    }
}

mod common;

use common::{exec_cmd as exec, wait_for_migration_status as wait_migration_done};

#[tokio::test]
async fn adr0003_end_to_end_mtls_receive_into_saf_and_migrations() {
    let tmp = TempDir::new().unwrap();
    let src_folder = tmp.path().join("linux_photos");
    tokio::fs::create_dir_all(&src_folder).await.unwrap();
    tokio::fs::write(src_folder.join("holiday.jpg"), b"fake-jpeg-payload-12345")
        .await
        .unwrap();
    tokio::fs::write(src_folder.join("notes.txt"), b"hello-android-saf")
        .await
        .unwrap();

    // Source (Linux)
    let src_store = PersistenceStore::open(&tmp.path().join("src.db"))
        .await
        .unwrap();
    let src_tok = "src-tok";
    src_store
        .insert_management_token(&TokenId::generate(), "src", src_tok, &["*".to_string()])
        .await
        .unwrap();
    let src_agent = OrcsyncAgent::initialize(
        src_store.clone(),
        Arc::new(FileCredentialStore::new(tmp.path().join("src_creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            tmp.path().join("src_archive"),
        )),
        tmp.path().join("src_spool"),
        None,
        "Ubuntu PC",
    )
    .await
    .unwrap();

    // Receiver (Android with app-private archive + SAF bridge)
    let tgt_store = PersistenceStore::open(&tmp.path().join("tgt.db"))
        .await
        .unwrap();
    let tgt_tok = "tgt-tok";
    tgt_store
        .insert_management_token(&TokenId::generate(), "tgt", tgt_tok, &["*".to_string()])
        .await
        .unwrap();
    let app_private_archive = tmp.path().join("app_private_archive");
    tokio::fs::create_dir_all(&app_private_archive)
        .await
        .unwrap();
    let tgt_agent = OrcsyncAgent::initialize(
        tgt_store.clone(),
        Arc::new(FileCredentialStore::new(tmp.path().join("tgt_creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            &app_private_archive,
        )),
        tmp.path().join("tgt_spool"),
        None,
        "OnePlus Android",
    )
    .await
    .unwrap();

    let saf_root_a_uri = "content://com.android.externalstorage.documents/tree/primary%3ADocuments%2FOrcsyncA";
    let saf_root_b_uri = "content://com.android.externalstorage.documents/tree/primary%3ADocuments%2FOrcsyncB";
    let saf_dir_a = tmp.path().join("saf_A");
    let saf_dir_b = tmp.path().join("saf_B");

    let mock_bridge = Arc::new(MockSafTargetBridge::new());
    mock_bridge.register_root(saf_root_a_uri, saf_dir_a.clone());
    mock_bridge.register_root(saf_root_b_uri, saf_dir_b.clone());

    tgt_agent
        .set_android_saf_target_bridge(
            mock_bridge.clone(),
            tmp.path().join("tgt_staging_saf"),
            tmp.path().join("tgt_recovery_saf"),
        )
        .await;

    // Spin up mTLS servers & pair peers
    let cancel = CancellationFlag::new();
    let src_id = src_agent.current_identity().await;
    let tgt_id = tgt_agent.current_identity().await;

    let src_server = PeerTargetServer::new(
        src_id.metadata.device_id.clone(),
        src_store.clone(),
        src_agent.identity_manager().clone(),
        src_agent.archive_manager().clone(),
        ReceivingCapabilityManifest::default(),
        0,
    )
    .with_transfer_engine(src_agent.transfer_engine().clone());
    let (src_addr, _) = src_server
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
    .with_migration_coordinator(tgt_agent.migration_coordinator().clone())
    .with_transfer_engine(tgt_agent.transfer_engine().clone());
    let (tgt_addr, _) = tgt_server
        .spawn_listener(&tgt_id, "127.0.0.1:0".parse().unwrap(), cancel.clone())
        .await
        .unwrap();
    tgt_agent.set_peer_bound_addr(tgt_addr).await;

    let src_offer = src_agent
        .identity_manager()
        .create_pairing_offer(&src_id, Some(src_addr.to_string()));
    let tgt_offer = tgt_agent
        .identity_manager()
        .create_pairing_offer(&tgt_id, Some(tgt_addr.to_string()));
    let _ = exec(
        &src_agent,
        src_tok,
        ManagementRequest::ApprovePeerPairing {
            expected_fingerprint_blake3: tgt_offer.cert_fingerprint_blake3.clone(),
            offer: tgt_offer,
        },
    )
    .await;
    let _ = exec(
        &tgt_agent,
        tgt_tok,
        ManagementRequest::ApprovePeerPairing {
            expected_fingerprint_blake3: src_offer.cert_fingerprint_blake3.clone(),
            offer: src_offer,
        },
    )
    .await;

    // 1. Set SAF default destination root & verify ResolveSafSubfolder
    match exec(
        &tgt_agent,
        tgt_tok,
        ManagementRequest::SetDefaultDestinationRoot {
            destination_root: saf_root_a_uri.to_string(),
        },
    )
    .await
    {
        ManagementResponse::DefaultDestinationRoot {
            destination_root,
            is_configured,
            ..
        } => {
            assert_eq!(destination_root.as_deref(), Some(saf_root_a_uri));
            assert!(is_configured);
        }
        other => panic!("unexpected SetDefaultDestinationRoot resp: {other:?}"),
    }

    let resolved_sub = match exec(
        &tgt_agent,
        tgt_tok,
        ManagementRequest::ResolveSafSubfolder {
            root_uri: saf_root_a_uri.to_string(),
            subfolder_name: "Linux Photos".to_string(),
        },
    )
    .await
    {
        ManagementResponse::SafSubfolderResolved { document_uri } => document_uri,
        other => panic!("unexpected ResolveSafSubfolder resp: {other:?}"),
    };
    assert!(resolved_sub.starts_with("content://"));

    // 2. Register Linux folder, propose sync, approve into `resolved_sub` (SAF subfolder!)
    let col_id = match exec(
        &src_agent,
        src_tok,
        ManagementRequest::RegisterLocalSourceCollection {
            label: "Linux Photos".to_string(),
            path: src_folder.to_string_lossy().to_string(),
        },
    )
    .await
    {
        ManagementResponse::SourceCollectionRegistered(c) => c.collection_id,
        other => panic!("unexpected register resp: {other:?}"),
    };

    let cid = ContractId::generate();
    let mid = MappingId::generate();
    let proposal = ContractDocument {
        schema_version: CURRENT_CONTRACT_SCHEMA_VERSION,
        protocol_version: CURRENT_PROTOCOL_VERSION,
        contract_id: cid.clone(),
        revision: 1,
        source_device_id: src_id.metadata.device_id.clone(),
        target_device_id: tgt_id.metadata.device_id.clone(),
        expires_at: None,
        source_mappings: vec![SourceMappingOffer {
            mapping_id: mid.clone(),
            label: "Linux Photos".to_string(),
            selection_start_mode: SelectionStartMode::IncludeExisting,
            rename_policy: RenameHandlingPolicy::CreateNewEntry,
            include_extensions: vec![],
            max_file_bytes: None,
            offered_metadata_fields: vec!["fs.mtime".to_string()],
        }],
        target_terms: BTreeMap::new(),
    };
    let mut src_bind = BTreeMap::new();
    src_bind.insert(mid.clone(), col_id.clone());
    assert!(matches!(
        exec(
            &src_agent,
            src_tok,
            ManagementRequest::ProposeContract {
                proposal: proposal.clone(),
                local_source_bindings: src_bind,
            },
        )
        .await,
        ManagementResponse::ContractRevision(_)
    ));
    assert!(matches!(
        exec(
            &src_agent,
            src_tok,
            ManagementRequest::SubmitProposalToPeer {
                contract_id: cid.clone(),
                revision: 1,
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
            naming_policy: TargetNamingPolicy::default(),
            max_accepted_file_bytes: None,
            required_guarantees: guarantees,
        },
    );
    let mut tgt_ep = BTreeMap::new();
    tgt_ep.insert(mid.clone(), resolved_sub.clone());
    let mut rules = BTreeMap::new();
    rules.insert(
        mid.clone(),
        RoutingRule {
            template: "flat/{filename}".to_string(),
            ..RoutingRule::default()
        },
    );

    let approve_resp = exec(
        &tgt_agent,
        tgt_tok,
        ManagementRequest::TargetApproveContract {
            proposal,
            target_terms: terms,
            local_target_endpoints: tgt_ep,
            local_routing_rules: rules,
            preset_id: None,
            share_layout_preview_with_sender: false,
            collision_policy: None,
        },
    )
    .await;
    assert!(
        matches!(approve_resp, ManagementResponse::ContractRevision(ref r) if r.state == ContractState::Active),
        "Expected auto-activated SAF contract, got {approve_resp:?}"
    );

    // 3. Scan & transfer over mTLS directly into Android SAF subfolder!
    let _ = exec(
        &src_agent,
        src_tok,
        ManagementRequest::RunScanAndCapture {
            collection_id: col_id,
            options: ScanAndCaptureOptions {
                capture_enabled: true,
                direct_stream_no_spool: true,
                ..ScanAndCaptureOptions::default()
            },
        },
    )
    .await;
    match exec(
        &src_agent,
        src_tok,
        ManagementRequest::RunRemoteIngestion {
            target_addr: String::new(),
            contract_id: cid.clone(),
            revision: 1,
        },
    )
    .await
    {
        ManagementResponse::TransferCompleted(s) => assert_eq!(s.deliveries_committed, 2),
        other => panic!("unexpected transfer resp: {other:?}"),
    }

    // Verify files physically landed in SAF dir A / "Linux Photos" / flat / ...
    assert_eq!(
        tokio::fs::read(saf_dir_a.join("Linux Photos/flat/holiday.jpg"))
            .await
            .unwrap(),
        b"fake-jpeg-payload-12345"
    );
    assert_eq!(
        tokio::fs::read(saf_dir_a.join("Linux Photos/flat/notes.txt"))
            .await
            .unwrap(),
        b"hello-android-saf"
    );
    let entries = tgt_store.list_archive_entries().await.unwrap();
    assert_eq!(entries.len(), 2);
    assert!(entries.iter().all(|e| e.storage_root == resolved_sub));

    // Verify export works from SAF storage_root
    let export_out = tmp.path().join("exported.txt");
    let notes_entry = entries
        .iter()
        .find(|e| e.source_relative_path == "notes.txt")
        .unwrap();
    assert!(matches!(
        exec(
            &tgt_agent,
            tgt_tok,
            ManagementRequest::ExportArchiveEntry {
                archive_entry_id: notes_entry.archive_entry_id.clone(),
                destination_path: export_out.to_string_lossy().to_string(),
            },
        )
        .await,
        ManagementResponse::ArchiveEntryExported(_)
    ));
    assert_eq!(tokio::fs::read(&export_out).await.unwrap(), b"hello-android-saf");

    // 4. SAF -> SAF same-tree rule change (uses `target_move` fast path + empty dir pruning)
    let _ = exec(
        &tgt_agent,
        tgt_tok,
        ManagementRequest::UpdateContractLocalPolicy {
            contract_id: cid.clone(),
            destination_root: None,
            preset_id: None,
            routing_rule: Some(RoutingRule {
                template: "organized/{filename}".to_string(),
                ..RoutingRule::default()
            }),
            share_layout_preview_with_sender: None,
            collision_policy: None,
        },
    )
    .await;
    assert_eq!(
        wait_migration_done(&tgt_agent, tgt_tok, &cid).await,
        MigrationJobStatus::Completed
    );
    assert!(saf_dir_a.join("Linux Photos/organized/holiday.jpg").exists());
    assert!(saf_dir_a.join("Linux Photos/organized/notes.txt").exists());
    assert!(!saf_dir_a.join("Linux Photos/flat").exists(), "old empty SAF subdir should be pruned");

    // 5. SAF A -> SAF B cross-tree migration (with unrelated conflicting user file in SAF B!)
    tokio::fs::create_dir_all(saf_dir_b.join("organized"))
        .await
        .unwrap();
    tokio::fs::write(
        saf_dir_b.join("organized/notes.txt"),
        b"UNRELATED-USER-FILE-MUST-NEVER-BE-OVERWRITTEN",
    )
    .await
    .unwrap();
    mock_bridge.supports_move.store(false, Ordering::SeqCst);

    let _ = exec(
        &tgt_agent,
        tgt_tok,
        ManagementRequest::UpdateContractTargetRoot {
            contract_id: cid.clone(),
            archive_root: saf_root_b_uri.to_string(),
        },
    )
    .await;
    assert_eq!(
        wait_migration_done(&tgt_agent, tgt_tok, &cid).await,
        MigrationJobStatus::Completed
    );
    // Unrelated user file untouched!
    assert_eq!(
        tokio::fs::read(saf_dir_b.join("organized/notes.txt"))
            .await
            .unwrap(),
        b"UNRELATED-USER-FILE-MUST-NEVER-BE-OVERWRITTEN"
    );
    assert!(saf_dir_b.join("organized/holiday.jpg").exists());
    assert!(!saf_dir_a.join("Linux Photos/organized/holiday.jpg").exists());
    let migrated_entries = tgt_store.list_archive_entries().await.unwrap();
    assert!(migrated_entries.iter().all(|e| e.storage_root == saf_root_b_uri));
    let migrated_notes = migrated_entries
        .iter()
        .find(|e| e.source_relative_path == "notes.txt")
        .unwrap();
    assert_ne!(
        migrated_notes.routed_relative_path, "organized/notes.txt",
        "Conflicting SAF file must be disambiguated without overwriting user file"
    );
    assert_eq!(
        tokio::fs::read(saf_dir_b.join(&migrated_notes.routed_relative_path))
            .await
            .unwrap(),
        b"hello-android-saf"
    );

    // 6. POSIX app-private -> SAF migration (legacy user moving out of /data/user/0/...)
    // First move to app_private_archive (SAF -> POSIX), then back to SAF A (POSIX -> SAF)!
    let _ = exec(
        &tgt_agent,
        tgt_tok,
        ManagementRequest::UpdateContractTargetRoot {
            contract_id: cid.clone(),
            archive_root: app_private_archive.to_string_lossy().to_string(),
        },
    )
    .await;
    assert_eq!(
        wait_migration_done(&tgt_agent, tgt_tok, &cid).await,
        MigrationJobStatus::Completed
    );
    assert!(app_private_archive.join("organized/holiday.jpg").exists());

    let _ = exec(
        &tgt_agent,
        tgt_tok,
        ManagementRequest::UpdateContractTargetRoot {
            contract_id: cid.clone(),
            archive_root: saf_root_a_uri.to_string(),
        },
    )
    .await;
    assert_eq!(
        wait_migration_done(&tgt_agent, tgt_tok, &cid).await,
        MigrationJobStatus::Completed
    );
    assert!(saf_dir_a.join("organized/holiday.jpg").exists());
    assert!(
        !app_private_archive.join("organized/holiday.jpg").exists(),
        "Old app-private file must be removed after verified SAF migration commit"
    );

    // 7. Restart receiver agent -> persisted `content://` default destination is restored when SAF bridge attaches
    drop(tgt_agent);
    let restarted_tgt = OrcsyncAgent::initialize(
        tgt_store,
        Arc::new(FileCredentialStore::new(tmp.path().join("tgt_creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            &app_private_archive,
        )),
        tmp.path().join("tgt_spool"),
        None,
        "OnePlus Android",
    )
    .await
    .unwrap();
    restarted_tgt
        .set_android_saf_target_bridge(
            mock_bridge,
            tmp.path().join("tgt_staging_saf"),
            tmp.path().join("tgt_recovery_saf"),
        )
        .await;
    assert_eq!(
        restarted_tgt.archive_manager().default_root_identifier(),
        saf_root_a_uri
    );

    cancel.cancel();
}

#[tokio::test]
async fn adr0003_saf_readback_corruption_conflict_and_capability_honesty() {
    let tmp = TempDir::new().unwrap();
    let saf_uri = "content://com.android.externalstorage.documents/tree/primary%3ATestSaf";
    let saf_dir = tmp.path().join("saf_root");
    let bridge = Arc::new(MockSafTargetBridge::new());
    bridge.register_root(saf_uri, saf_dir.clone());

    let check = bridge.target_check(saf_uri).await.unwrap();
    let adapter = AndroidSafTargetAdapter::new(
        saf_uri,
        bridge.clone(),
        tmp.path().join("staging"),
        tmp.path().join("recovery"),
        &check,
    );
    assert!(!adapter.capabilities().migration.supports_same_fs_hardlink_move);
    assert!(adapter
        .capabilities()
        .guarantees
        .contains(&DurabilityGuarantee::AtomicVisibility));
    assert!(adapter
        .capabilities()
        .guarantees
        .contains(&DurabilityGuarantee::ReadBackVerified));

    let payload = b"important-photo-bytes-999999";
    let digest = ContentDigest::blake3_from_bytes(payload);
    let mut req_g = BTreeSet::new();
    req_g.insert(DurabilityGuarantee::ReadBackVerified);
    req_g.insert(DurabilityGuarantee::PowerLossDurable);

    // 1. Read-back corruption detection aborts publish and deletes corrupt SAF document
    bridge.corrupt_next_write.store(true, Ordering::SeqCst);
    adapter.prepare_staging("stg_corrupt").await.unwrap();
    adapter
        .append_staging_chunk("stg_corrupt", 0, payload)
        .await
        .unwrap();
    adapter
        .verify_staging("stg_corrupt", payload.len() as u64, &digest, true)
        .await
        .unwrap();
    let err = adapter
        .publish_staged("stg_corrupt", "dir/pic.jpg", payload.len() as u64, &digest, &req_g)
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::IntegrityFailure);
    assert!(
        !saf_dir.join("dir/pic.jpg").exists(),
        "Corrupt SAF document must be deleted on read-back failure"
    );

    // 2. Normal publish succeeds & idempotent republish succeeds
    adapter
        .publish_staged("stg_corrupt", "dir/pic.jpg", payload.len() as u64, &digest, &req_g)
        .await
        .unwrap();
    assert_eq!(tokio::fs::read(saf_dir.join("dir/pic.jpg")).await.unwrap(), payload);
    adapter
        .publish_staged("stg_corrupt", "dir/pic.jpg", payload.len() as u64, &digest, &req_g)
        .await
        .unwrap();

    // 3. Different content at same path returns Conflict and NEVER overwrites
    let other_payload = b"different-content";
    let other_digest = ContentDigest::blake3_from_bytes(other_payload);
    adapter.prepare_staging("stg_conflict").await.unwrap();
    adapter
        .append_staging_chunk("stg_conflict", 0, other_payload)
        .await
        .unwrap();
    let conflict_err = adapter
        .publish_staged(
            "stg_conflict",
            "dir/pic.jpg",
            other_payload.len() as u64,
            &other_digest,
            &req_g,
        )
        .await
        .unwrap_err();
    assert_eq!(conflict_err.code, ErrorCode::Conflict);
    assert_eq!(tokio::fs::read(saf_dir.join("dir/pic.jpg")).await.unwrap(), payload);

    // 4. Honest capability reporting when SAF provider lacks rename support
    bridge.supports_rename.store(false, Ordering::SeqCst);
    let no_rename_check = bridge.target_check(saf_uri).await.unwrap();
    let no_rename_adapter = AndroidSafTargetAdapter::new(
        saf_uri,
        bridge.clone(),
        tmp.path().join("staging"),
        tmp.path().join("recovery"),
        &no_rename_check,
    );
    assert!(
        !no_rename_adapter
            .capabilities()
            .guarantees
            .contains(&DurabilityGuarantee::AtomicVisibility),
        "Must not advertise AtomicVisibility when SAF provider does not support rename"
    );

    // 5. Revoked SAF permission returns MissingPermission on adapter_for_root
    let store = PersistenceStore::open_in_memory().await.unwrap();
    let archive = orcsync_core::archive::ArchiveManager::new(
        store,
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            tmp.path().join("default_arch"),
        )),
    );
    archive.configure_saf_target(
        bridge.clone(),
        tmp.path().join("staging"),
        tmp.path().join("recovery"),
    );
    bridge.permission_denied.store(true, Ordering::SeqCst);
    let perm_err = archive.adapter_for_root(saf_uri).await.err().unwrap();
    assert_eq!(perm_err.code, ErrorCode::MissingPermission);
}

#[tokio::test]
async fn recover_on_startup_skips_already_committed_saf_entries_and_rebuilds_only_missing() {
    let tmp = TempDir::new().unwrap();
    let saf_uri = "content://com.android.externalstorage.documents/tree/primary%3AFastStartup";
    let saf_dir = tmp.path().join("saf_root");
    let bridge = Arc::new(MockSafTargetBridge::new());
    bridge.register_root(saf_uri, saf_dir.clone());

    let db_path = tmp.path().join("orcsync.db");
    let store = PersistenceStore::open(&db_path).await.unwrap();
    let archive = orcsync_core::archive::ArchiveManager::new(
        store.clone(),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            tmp.path().join("fallback_archive"),
        )),
    );
    archive.configure_saf_target(
        bridge.clone(),
        tmp.path().join("staging_saf"),
        tmp.path().join("recovery_saf"),
    );

    let saf_adapter = archive.adapter_for_root(saf_uri).await.unwrap();
    archive.set_default_target_adapter(saf_adapter.clone());

    let mut req_g = BTreeSet::new();
    req_g.insert(DurabilityGuarantee::ReadBackVerified);

    // Publish 20 files with recovery sidecars AND committed SQLite rows.
    let mut records = Vec::new();
    for i in 0..20 {
        let payload = format!("small-file-payload-{i}").into_bytes();
        let digest = ContentDigest::blake3_from_bytes(&payload);
        let rel = format!("folder/file_{i}.txt");
        let stg_id = format!("stg_{i}");
        saf_adapter.prepare_staging(&stg_id).await.unwrap();
        saf_adapter
            .append_staging_chunk(&stg_id, 0, &payload)
            .await
            .unwrap();
        saf_adapter
            .publish_staged(&stg_id, &rel, payload.len() as u64, &digest, &req_g)
            .await
            .unwrap();
        let rec = orcsync_core::platform::DurableRecoveryRecord {
            schema_version: 2,
            archive_entry_id: format!("arc_fast_{i:04}"),
            delivery_id: format!("del_fast_{i:04}"),
            source_device_id: "dev_src".to_string(),
            contract_id: "ctr_fast".to_string(),
            contract_revision: 1,
            contract_digest: digest.clone(),
            mapping_id: "map_1".to_string(),
            source_relative_path: format!("file_{i}.txt"),
            captured_version_id: format!("cap_fast_{i:04}"),
            routed_relative_path: rel,
            byte_len: payload.len() as u64,
            content_digest: digest,
            metadata_json: serde_json::to_string(&orcsync_core::domain::ExtractedMetadata::default())
                .unwrap(),
            committed_at: chrono::Utc::now(),
            storage_root: Some(saf_uri.to_string()),
            migrated_at: None,
            refreshed_at: None,
            supersedes_archive_entry_id: None,
            provenance_hops: Vec::new(),
        };
        saf_adapter.write_recovery_record(&rec, true).await.unwrap();
        records.push(rec);
    }
    let inserted = store
        .rebuild_catalog_from_recovery_records(&records)
        .await
        .unwrap();
    assert_eq!(inserted, 20);

    // Normal startup with all 20 entries already in SQLite MUST perform ZERO SAF stat/read I/O!
    bridge.reset_io_counters();
    let recovered = archive.recover_on_startup().await.unwrap();
    assert_eq!(recovered, 0);
    assert_eq!(
        bridge.stat_calls.load(Ordering::SeqCst),
        0,
        "recover_on_startup must not stat already-committed SAF entries"
    );
    assert_eq!(
        bridge.read_calls.load(Ordering::SeqCst),
        0,
        "recover_on_startup must not read/hash already-committed SAF entries"
    );

    // Simulate a crash before SQLite commit for ONE entry (leaving 19 committed + 1 missing):
    // open a fresh store containing only 19 rows, verify ONLY the 1 missing entry is verified and rebuilt.
    let store2 = PersistenceStore::open_in_memory().await.unwrap();
    store2
        .rebuild_catalog_from_recovery_records(&records[..19])
        .await
        .unwrap();
    let archive2 = orcsync_core::archive::ArchiveManager::new(
        store2.clone(),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            tmp.path().join("fallback_archive"),
        )),
    );
    archive2.configure_saf_target(
        bridge.clone(),
        tmp.path().join("staging_saf"),
        tmp.path().join("recovery_saf"),
    );
    archive2.set_default_target_adapter(archive2.adapter_for_root(saf_uri).await.unwrap());

    bridge.reset_io_counters();
    let rebuilt = archive2.recover_on_startup().await.unwrap();
    assert_eq!(rebuilt, 1);
    assert_eq!(
        bridge.stat_calls.load(Ordering::SeqCst),
        1,
        "Only the 1 missing sidecar should trigger SAF stat"
    );
    assert_eq!(
        bridge.read_calls.load(Ordering::SeqCst),
        1,
        "Only the 1 missing sidecar should trigger SAF read-back verify"
    );
    assert_eq!(store2.list_archive_entries().await.unwrap().len(), 20);
}

#[tokio::test]
async fn android_saf_only_policy_rejects_app_private_and_allows_saf_and_legacy_migration_out() {
    let tmp = TempDir::new().unwrap();
    let saf_dir = tmp.path().join("saf_shared");
    let saf_uri = "content://com.android.externalstorage.documents/tree/primary%3ADocuments%2FOrcsync";
    let app_private_archive = tmp.path().join("app_private/files/orcsync/archive");
    tokio::fs::create_dir_all(&app_private_archive)
        .await
        .unwrap();

    let mock_bridge = Arc::new(MockSafTargetBridge::new());
    mock_bridge.register_root(saf_uri, saf_dir.clone());

    let store = PersistenceStore::open(&tmp.path().join("android.db"))
        .await
        .unwrap();
    let agent = OrcsyncAgent::initialize_with_options(
        store.clone(),
        Arc::new(FileCredentialStore::new(tmp.path().join("creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            &app_private_archive,
        )),
        tmp.path().join("spool"),
        None,
        "Android Phone",
        AgentInitOptions {
            auto_resume_migrations: false,
            require_saf_targets_only: true,
        },
    )
    .await
    .unwrap();
    agent
        .set_android_saf_target_bridge(
            mock_bridge.clone(),
            tmp.path().join("staging_saf"),
            tmp.path().join("recovery_saf"),
        )
        .await;
    let tok = "android_saf_only_tok";
    agent
        .create_management_token("test", tok, &["*".to_string()])
        .await
        .unwrap();

    // 1. Fresh Android diagnostics report SAF-only enforcement and NO default configured.
    match exec(&agent, tok, ManagementRequest::GetDiagnostics).await {
        ManagementResponse::Diagnostics(diag) => {
            assert!(diag.require_saf_targets_only);
            assert_eq!(diag.default_destination_root, None);
            assert!(!diag.default_destination_is_configured);
            assert!(diag.default_destination_is_app_private);
        }
        other => panic!("unexpected diagnostics: {other:?}"),
    }

    // 2. Setting a POSIX / app-private default destination is rejected.
    let set_posix_resp = exec(
        &agent,
        tok,
        ManagementRequest::SetDefaultDestinationRoot {
            destination_root: app_private_archive.to_string_lossy().to_string(),
        },
    )
    .await;
    assert!(
        matches!(set_posix_resp, ManagementResponse::Error(ref e) if e.code == ErrorCode::ValidationError),
        "Expected ValidationError for POSIX default on Android SAF-only mode, got {set_posix_resp:?}"
    );

    // 3. Presets with POSIX destination roots are rejected on Android.
    let preset_posix_resp = exec(
        &agent,
        tok,
        ManagementRequest::UpsertOrganizationPreset {
            preset_id: None,
            name: "Bad Preset".to_string(),
            subtitle: "Should fail".to_string(),
            icon_key: "folder".to_string(),
            default_destination_root: Some(app_private_archive.to_string_lossy().to_string()),
            routing_rule: RoutingRule::default(),
            max_accepted_file_bytes: None,
            sort_order: Some(10),
        },
    )
    .await;
    assert!(
        matches!(preset_posix_resp, ManagementResponse::Error(ref e) if e.code == ErrorCode::ValidationError),
        "Expected ValidationError for POSIX preset destination on Android, got {preset_posix_resp:?}"
    );

    // 4. Approving an incoming contract without choosing a SAF folder (empty or POSIX) is rejected!
    let my_id = agent.current_identity().await.metadata.device_id;
    let cid = ContractId::generate();
    let mid = MappingId::new("map_1").unwrap();
    let proposal = ContractDocument {
        schema_version: CURRENT_CONTRACT_SCHEMA_VERSION,
        protocol_version: CURRENT_PROTOCOL_VERSION,
        contract_id: cid.clone(),
        revision: 1,
        source_device_id: orcsync_core::domain::DeviceId::generate(),
        target_device_id: my_id,
        expires_at: None,
        source_mappings: vec![SourceMappingOffer {
            mapping_id: mid.clone(),
            label: "Laptop Notes".to_string(),
            selection_start_mode: SelectionStartMode::IncludeExisting,
            rename_policy: RenameHandlingPolicy::CreateNewEntry,
            include_extensions: vec![],
            max_file_bytes: None,
            offered_metadata_fields: vec!["fs.mtime".to_string()],
        }],
        target_terms: BTreeMap::new(),
    };
    let mut terms = BTreeMap::new();
    terms.insert(
        mid.clone(),
        TargetMappingTerms {
            mapping_id: mid.clone(),
            routing_rule: None,
            naming_policy: TargetNamingPolicy::default(),
            max_accepted_file_bytes: None,
            required_guarantees: BTreeSet::new(),
        },
    );

    let approve_empty = exec(
        &agent,
        tok,
        ManagementRequest::TargetApproveContract {
            proposal: proposal.clone(),
            target_terms: terms.clone(),
            local_target_endpoints: BTreeMap::new(),
            local_routing_rules: BTreeMap::new(),
            preset_id: None,
            share_layout_preview_with_sender: false,
            collision_policy: None,
        },
    )
    .await;
    assert!(
        matches!(approve_empty, ManagementResponse::Error(ref e) if e.code == ErrorCode::ValidationError),
        "Expected ValidationError approving without SAF folder, got {approve_empty:?}"
    );

    let mut posix_ep = BTreeMap::new();
    posix_ep.insert(mid.clone(), app_private_archive.to_string_lossy().to_string());
    let approve_posix = exec(
        &agent,
        tok,
        ManagementRequest::TargetApproveContract {
            proposal: proposal.clone(),
            target_terms: terms.clone(),
            local_target_endpoints: posix_ep,
            local_routing_rules: BTreeMap::new(),
            preset_id: None,
            share_layout_preview_with_sender: false,
            collision_policy: None,
        },
    )
    .await;
    assert!(
        matches!(approve_posix, ManagementResponse::Error(ref e) if e.code == ErrorCode::ValidationError),
        "Expected ValidationError approving into app-private POSIX path, got {approve_posix:?}"
    );

    // 5. Explicitly choosing a SAF URI succeeds, and attempting to change target back to POSIX fails.
    let mut saf_ep = BTreeMap::new();
    saf_ep.insert(mid.clone(), saf_uri.to_string());
    let approve_saf = exec(
        &agent,
        tok,
        ManagementRequest::TargetApproveContract {
            proposal,
            target_terms: terms,
            local_target_endpoints: saf_ep,
            local_routing_rules: BTreeMap::new(),
            preset_id: None,
            share_layout_preview_with_sender: false,
            collision_policy: None,
        },
    )
    .await;
    assert!(
        matches!(approve_saf, ManagementResponse::ContractRevision(_)),
        "Expected approval into SAF URI to succeed, got {approve_saf:?}"
    );

    let switch_back_posix = exec(
        &agent,
        tok,
        ManagementRequest::UpdateContractTargetRoot {
            contract_id: cid.clone(),
            archive_root: app_private_archive.to_string_lossy().to_string(),
        },
    )
    .await;
    assert!(
        matches!(switch_back_posix, ManagementResponse::Error(ref e) if e.code == ErrorCode::ValidationError),
        "Expected switching target root to POSIX path to be rejected on Android, got {switch_back_posix:?}"
    );
}

#[tokio::test]
async fn parallel_batched_posix_to_saf_migration_handles_150_files_and_conflicts_cleanly() {
    let tmp = TempDir::new().unwrap();
    let app_private_archive = tmp.path().join("legacy_app_private_archive");
    let saf_dir = tmp.path().join("saf_bulk_target");
    let saf_uri = "content://com.android.externalstorage.documents/tree/primary%3ADocuments%2FBulkMig";
    tokio::fs::create_dir_all(&app_private_archive)
        .await
        .unwrap();

    let mock_bridge = Arc::new(MockSafTargetBridge::new());
    mock_bridge.register_root(saf_uri, saf_dir.clone());

    let store = PersistenceStore::open(&tmp.path().join("bulk.db"))
        .await
        .unwrap();
    let agent = OrcsyncAgent::initialize_with_options(
        store.clone(),
        Arc::new(FileCredentialStore::new(tmp.path().join("creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            &app_private_archive,
        )),
        tmp.path().join("spool"),
        None,
        "Android Phone",
        AgentInitOptions {
            auto_resume_migrations: false,
            require_saf_targets_only: true,
        },
    )
    .await
    .unwrap();
    agent
        .set_android_saf_target_bridge(
            mock_bridge.clone(),
            tmp.path().join("staging_saf"),
            tmp.path().join("recovery_saf"),
        )
        .await;
    let tok = "bulk_mig_tok";
    agent
        .create_management_token("test", tok, &["*".to_string()])
        .await
        .unwrap();

    // Seed a legacy contract bound to the old app-private archive with 150 committed small files.
    let my_id = agent.current_identity().await.metadata.device_id;
    let src_id = orcsync_core::domain::DeviceId::generate();
    let cid = ContractId::generate();
    let mid = MappingId::new("map_1").unwrap();
    let doc = ContractDocument {
        schema_version: CURRENT_CONTRACT_SCHEMA_VERSION,
        protocol_version: CURRENT_PROTOCOL_VERSION,
        contract_id: cid.clone(),
        revision: 1,
        source_device_id: src_id.clone(),
        target_device_id: my_id,
        expires_at: None,
        source_mappings: vec![SourceMappingOffer {
            mapping_id: mid.clone(),
            label: "SmallFiles".to_string(),
            selection_start_mode: SelectionStartMode::IncludeExisting,
            rename_policy: RenameHandlingPolicy::CreateNewEntry,
            include_extensions: vec![],
            max_file_bytes: None,
            offered_metadata_fields: vec!["fs.mtime".to_string()],
        }],
        target_terms: BTreeMap::new(),
    };
    let doc_json = doc.canonical_json().unwrap();
    let doc_digest = doc.canonical_digest().unwrap();
    let now = chrono::Utc::now();
    store
        .upsert_contract_revision(&orcsync_core::persistence::StoredContractRevision {
            contract_id: cid.clone(),
            revision: 1,
            source_device_id: src_id.clone(),
            target_device_id: agent.current_identity().await.metadata.device_id,
            state: ContractState::Active,
            document_json: doc_json,
            document_digest: doc_digest.clone(),
            source_approved_at: Some(now),
            target_approved_at: Some(now),
            source_confirmed_at: Some(now),
            activated_at_seq_no: 1,
            updated_at: now,
            local_alias: None,
        })
        .await
        .unwrap();
    let legacy_root = app_private_archive.to_string_lossy().to_string();
    store
        .bind_contract_mapping_local(&cid, &mid, None, Some(&legacy_root))
        .await
        .unwrap();
    let rule = RoutingRule {
        template: "batch/{filename}".to_string(),
        ..RoutingRule::default()
    };
    store
        .upsert_contract_local_routing_policy(&cid, &mid, None, &rule, false)
        .await
        .unwrap();
    store
        .record_storage_policy_history_if_changed(&cid, &mid, &legacy_root, None, &rule)
        .await
        .unwrap();

    let legacy_adapter =
        LocalFilesystemTargetAdapter::with_default_desktop_capabilities(&app_private_archive);
    let mut records = Vec::with_capacity(150);
    for i in 0..150usize {
        let payload = format!("bulk-small-file-content-{i:04}").into_bytes();
        let digest = ContentDigest::blake3_from_bytes(&payload);
        let rel = format!("batch/file_{i:04}.txt");
        let full = app_private_archive.join(&rel);
        tokio::fs::create_dir_all(full.parent().unwrap())
            .await
            .unwrap();
        tokio::fs::write(&full, &payload).await.unwrap();
        let rec = orcsync_core::platform::DurableRecoveryRecord {
            schema_version: 2,
            archive_entry_id: format!("arc_bulk_{i:04}"),
            delivery_id: format!("del_bulk_{i:04}"),
            source_device_id: src_id.as_str().to_string(),
            contract_id: cid.as_str().to_string(),
            contract_revision: 1,
            contract_digest: doc_digest.clone(),
            mapping_id: mid.as_str().to_string(),
            source_relative_path: format!("file_{i:04}.txt"),
            captured_version_id: format!("cap_bulk_{i:04}"),
            routed_relative_path: rel,
            byte_len: payload.len() as u64,
            content_digest: digest,
            metadata_json: serde_json::to_string(&orcsync_core::domain::ExtractedMetadata::default())
                .unwrap(),
            committed_at: now,
            storage_root: Some(legacy_root.clone()),
            migrated_at: None,
            refreshed_at: None,
            supersedes_archive_entry_id: None,
            provenance_hops: Vec::new(),
        };
        legacy_adapter.write_recovery_record(&rec, false).await.unwrap();
        records.push(rec);
    }
    store
        .rebuild_catalog_from_recovery_records(&records)
        .await
        .unwrap();

    // Place an unrelated user file at one target path to verify conflict-safe non-overwriting in parallel batches.
    tokio::fs::create_dir_all(saf_dir.join("batch"))
        .await
        .unwrap();
    tokio::fs::write(
        saf_dir.join("batch/file_0042.txt"),
        b"DO-NOT-OVERWRITE-USER-DATA",
    )
    .await
    .unwrap();

    // Trigger POSIX -> SAF migration (spans 5 batches of 32 across 6 concurrent workers).
    let update_resp = exec(
        &agent,
        tok,
        ManagementRequest::UpdateContractTargetRoot {
            contract_id: cid.clone(),
            archive_root: saf_uri.to_string(),
        },
    )
    .await;
    assert!(
        matches!(update_resp, ManagementResponse::ContractTargetRootUpdated { .. }),
        "Expected ContractTargetRootUpdated, got {update_resp:?}"
    );

    assert_eq!(
        wait_migration_done(&agent, tok, &cid).await,
        MigrationJobStatus::Completed
    );

    // Unrelated user file untouched!
    assert_eq!(
        tokio::fs::read(saf_dir.join("batch/file_0042.txt"))
            .await
            .unwrap(),
        b"DO-NOT-OVERWRITE-USER-DATA"
    );

    // All 150 entries committed in SAF with exact content, and old app-private files removed.
    let migrated = store.list_archive_entries_for_contract(&cid).await.unwrap();
    assert_eq!(migrated.len(), 150);
    for (i, entry) in migrated.iter().enumerate() {
        assert_eq!(entry.storage_root, saf_uri);
        let expected_bytes = format!("bulk-small-file-content-{i:04}").into_bytes();
        let on_disk = tokio::fs::read(saf_dir.join(&entry.routed_relative_path))
            .await
            .unwrap();
        assert_eq!(on_disk, expected_bytes);
        assert!(
            !app_private_archive.join(format!("batch/file_{i:04}.txt")).exists(),
            "Legacy app-private file {i} should be removed after batch commit"
        );
    }
    assert!(
        !app_private_archive.join("batch").exists(),
        "Empty legacy app-private subdirectory should be pruned"
    );
}
