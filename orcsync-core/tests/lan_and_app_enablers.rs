use orcsync_core::contracts::{
    ContractDocument, ReceivingCapabilityManifest, SourceMappingOffer, TargetMappingTerms,
};
use orcsync_core::discovery::{
    process_incoming_discovery_datagram, spawn_lan_discovery_responder, DiscoveryPacket,
    DiscoveryPacketKind, DISCOVERY_PACKET_MAGIC, ORCSYNC_DISCOVERY_PORT,
};
use orcsync_core::domain::{
    ContractId, ContractState, DurabilityGuarantee, ErrorCode, MappingId, RenameHandlingPolicy,
    SelectionStartMode, TargetNamingPolicy,
};
use orcsync_core::transfer::PeerTargetServer;
use orcsync_core::ffi::{
    orcsync_core_execute_json, orcsync_core_free_string, orcsync_core_init,
    orcsync_core_init_android, orcsync_core_shutdown,
};
use orcsync_core::logging::RuntimeLogBuffer;
use orcsync_core::management::{
    AuthenticatedManagementEnvelope, LoopbackManagementServer, ManagementRequest,
    ManagementResponse, OrcsyncAgent,
};
use orcsync_core::observation::ScanAndCaptureOptions;
use orcsync_core::persistence::PersistenceStore;
use orcsync_core::platform::{
    resolve_advertised_peer_addr, CancellationFlag, CredentialStore, FileCredentialStore,
    LocalFilesystemTargetAdapter,
};
use orcsync_core::routing::RoutingRule;
use orcsync_core::saf_bridge::LoopbackSafBridge;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{CStr, CString};
use std::net::SocketAddr;
use std::sync::Arc;
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[tokio::test]
async fn file_credential_store_persists_device_identity_across_restarts() {
    let dir = TempDir::new().unwrap();
    let cred_dir = dir.path().join("credentials");
    let db_path = dir.path().join("orcsync.db");
    let archive_dir = dir.path().join("archive");
    let spool_dir = dir.path().join("spool");
    tokio::fs::create_dir_all(&archive_dir).await.unwrap();

    // First startup
    let fp1;
    let id1;
    {
        let store = PersistenceStore::open(&db_path).await.unwrap();
        let creds = Arc::new(FileCredentialStore::new(&cred_dir));
        let target = Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(&archive_dir));
        let agent = OrcsyncAgent::initialize(
            store,
            creds,
            target,
            spool_dir.clone(),
            None,
            "Living Room PC",
        )
        .await
        .unwrap();
        let ident = agent.current_identity().await;
        id1 = ident.metadata.device_id;
        fp1 = ident.metadata.cert_fingerprint_blake3;
    }

    // Second startup (simulated restart)
    {
        let store = PersistenceStore::open(&db_path).await.unwrap();
        let creds = Arc::new(FileCredentialStore::new(&cred_dir));
        let target = Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(&archive_dir));
        let agent = OrcsyncAgent::initialize(
            store,
            creds,
            target,
            spool_dir,
            None,
            "Different Default Name",
        )
        .await
        .unwrap();
        let ident = agent.current_identity().await;
        assert_eq!(ident.metadata.device_id, id1);
        assert_eq!(ident.metadata.cert_fingerprint_blake3, fp1);
        assert_eq!(ident.metadata.display_name, "Living Room PC");
    }
}

#[tokio::test]
async fn credential_store_delete_and_reload() {
    let dir = TempDir::new().unwrap();
    let creds = FileCredentialStore::new(dir.path().join("creds"));
    creds.put_secret("k1", b"secret-bytes").await.unwrap();
    assert_eq!(
        creds.get_secret("k1").await.unwrap().as_deref(),
        Some(b"secret-bytes".as_slice())
    );
    creds.delete_secret("k1").await.unwrap();
    assert!(creds.get_secret("k1").await.unwrap().is_none());
}

#[tokio::test]
async fn runtime_log_buffer_redacts_tokens_and_supports_management_queries() {
    let dir = TempDir::new().unwrap();
    let log_file = dir.path().join("logs").join("orcsync.log");
    let buf = RuntimeLogBuffer::new(100, Some(log_file.clone()));
    let entry = buf.push("INFO", "auth", "token=orc_mgmt_abcdef123456 connected");
    assert!(!entry.message.contains("orc_mgmt_abcdef123456"));
    assert!(entry.message.contains("[REDACTED_TOKEN]"));

    let persisted = tokio::fs::read_to_string(&log_file).await.unwrap();
    assert!(persisted.contains("[REDACTED_TOKEN]"));

    let db_path = dir.path().join("orcsync.db");
    let archive_dir = dir.path().join("archive");
    tokio::fs::create_dir_all(&archive_dir).await.unwrap();
    let store = PersistenceStore::open(&db_path).await.unwrap();
    let creds = Arc::new(FileCredentialStore::new(dir.path().join("creds")));
    let target = Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(&archive_dir));
    let agent = OrcsyncAgent::initialize(
        store,
        creds,
        target,
        dir.path().join("spool"),
        None,
        "Original Name",
    )
    .await
    .unwrap();
    let token = "orc_mgmt_test_token";
    agent
        .create_management_token("test", token, &["*".to_string()])
        .await
        .unwrap();

    let cancel = CancellationFlag::new();
    let rename_resp = agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: token.to_string(),
                request: ManagementRequest::UpdateDisplayName {
                    display_name: "Pixel 9".to_string(),
                },
            },
            &cancel,
        )
        .await;
    match rename_resp {
        ManagementResponse::DisplayNameUpdated { display_name } => {
            assert_eq!(display_name, "Pixel 9");
        }
        other => panic!("unexpected response: {other:?}"),
    }

    let logs_resp = agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: token.to_string(),
                request: ManagementRequest::GetRecentLogs {
                    after_seq_no: 0,
                    limit: Some(50),
                },
            },
            &cancel,
        )
        .await;
    match logs_resp {
        ManagementResponse::RecentLogs { items } => {
            assert!(!items.is_empty());
            assert!(items.iter().any(|l| l.message.contains("display_name_updated")));
        }
        other => panic!("unexpected response: {other:?}"),
    }
}

#[test]
fn resolve_advertised_peer_addr_handles_unspecified_and_explicit() {
    let explicit: SocketAddr = "127.0.0.1:49210".parse().unwrap();
    assert_eq!(resolve_advertised_peer_addr(explicit), "127.0.0.1:49210");

    let unspec: SocketAddr = "0.0.0.0:49210".parse().unwrap();
    let advertised = resolve_advertised_peer_addr(unspec);
    assert!(advertised.ends_with(":49210"));
    assert!(!advertised.starts_with("0.0.0.0:"));
}

static FFI_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn ffi_embedded_lifecycle_and_command_execution() {
    let _guard = FFI_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = TempDir::new().unwrap();
    let c_dir = CString::new(dir.path().to_str().unwrap()).unwrap();
    let c_name = CString::new("Android Test Phone").unwrap();
    let c_bind = CString::new("127.0.0.1:0").unwrap();

    unsafe {
        let init_ptr = orcsync_core_init(c_dir.as_ptr(), c_name.as_ptr(), c_bind.as_ptr());
        let init_str = CStr::from_ptr(init_ptr).to_str().unwrap().to_string();
        orcsync_core_free_string(init_ptr);

        let init_json: serde_json::Value = serde_json::from_str(&init_str).unwrap();
        assert_eq!(init_json["ok"], true, "init failed: {init_str}");
        let token = init_json["auth_token"].as_str().unwrap();

        let env = serde_json::json!({
            "auth_token": token,
            "request": { "cmd": "get_diagnostics" }
        })
        .to_string();
        let c_env = CString::new(env).unwrap();
        let resp_ptr = orcsync_core_execute_json(c_env.as_ptr());
        let resp_str = CStr::from_ptr(resp_ptr).to_str().unwrap().to_string();
        orcsync_core_free_string(resp_ptr);

        let resp_json: serde_json::Value = serde_json::from_str(&resp_str).unwrap();
        assert_eq!(resp_json["status"], "diagnostics");
        assert_eq!(resp_json["display_name"], "Android Test Phone");

        orcsync_core_shutdown();
    }
}

#[tokio::test]
async fn android_saf_content_uri_registers_scans_and_persists_across_restarts() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let bridge_addr = listener.local_addr().unwrap().to_string();
    let token = "test_saf_secret_123".to_string();
    let expected_token = token.clone();
    let sample_bytes = b"Simulated Android Camera JPEG payload 2026".to_vec();
    let sample_len = sample_bytes.len();

    let server_task = tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let tok = expected_token.clone();
            let bytes = sample_bytes.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                if !req.contains(&format!("X-Orcsync-Saf-Token: {tok}")) {
                    let _ = sock
                        .write_all(b"HTTP/1.1 403 Forbidden\r\nConnection: close\r\n\r\nforbidden")
                        .await;
                    return;
                }
                let first_line = req.lines().next().unwrap_or("");
                let target = first_line.split_whitespace().nth(1).unwrap_or("");
                if target.starts_with("/check") {
                    let body = r#"{"state":"available"}"#;
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{body}"
                    );
                    let _ = sock.write_all(resp.as_bytes()).await;
                } else if target.starts_with("/list") {
                    let body = serde_json::json!({
                        "outcome": "complete",
                        "entries": [
                            {
                                "document_uri": "content://com.android.externalstorage.documents/tree/primary%3ADCIM%2FCamera/document/primary%3ADCIM%2FCamera%2FIMG_001.jpg",
                                "relative_path": "IMG_001.jpg",
                                "filename": "IMG_001.jpg",
                                "size_bytes": sample_len,
                                "modified_ms": 1763720000000_i64
                            }
                        ]
                    })
                    .to_string();
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{body}"
                    );
                    let _ = sock.write_all(resp.as_bytes()).await;
                } else if target.starts_with("/stat") {
                    let body = serde_json::json!({
                        "document_uri": "content://com.android.externalstorage.documents/tree/primary%3ADCIM%2FCamera/document/primary%3ADCIM%2FCamera%2FIMG_001.jpg",
                        "relative_path": "IMG_001.jpg",
                        "filename": "IMG_001.jpg",
                        "size_bytes": sample_len,
                        "modified_ms": 1763720000000_i64
                    })
                    .to_string();
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{body}"
                    );
                    let _ = sock.write_all(resp.as_bytes()).await;
                } else if target.starts_with("/read") {
                    let header = "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n";
                    let _ = sock.write_all(header.as_bytes()).await;
                    let _ = sock.write_all(&bytes).await;
                }
            });
        }
    });

    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("orcsync.db");
    let archive_dir = dir.path().join("archive");
    let spool_dir = dir.path().join("spool");
    tokio::fs::create_dir_all(&archive_dir).await.unwrap();
    let mgmt_token = "orc_mgmt_saf_test";
    let cancel = CancellationFlag::new();

    // 1. Register Android SAF content:// URI and scan & capture
    let col_id;
    {
        let store = PersistenceStore::open(&db_path).await.unwrap();
        let creds = Arc::new(FileCredentialStore::new(dir.path().join("creds")));
        let target = Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(&archive_dir));
        let agent = OrcsyncAgent::initialize(
            store,
            creds,
            target,
            spool_dir.clone(),
            None,
            "Pixel Phone",
        )
        .await
        .unwrap();
        agent
            .set_android_saf_bridge(Arc::new(LoopbackSafBridge::new(&bridge_addr, &token)))
            .await;
        agent
            .create_management_token("test", mgmt_token, &["*".to_string()])
            .await
            .unwrap();

        let reg_resp = agent
            .execute_authenticated(
                AuthenticatedManagementEnvelope {
                    auth_token: mgmt_token.to_string(),
                    request: ManagementRequest::RegisterLocalSourceCollection {
                        label: "Camera".to_string(),
                        path: "content://com.android.externalstorage.documents/tree/primary%3ADCIM%2FCamera".to_string(),
                    },
                },
                &cancel,
            )
            .await;
        match reg_resp {
            ManagementResponse::SourceCollectionRegistered(overview) => {
                assert_eq!(overview.adapter_kind, "android_saf_source");
                col_id = overview.collection_id;
            }
            other => panic!("expected SourceCollectionRegistered, got {other:?}"),
        }

        let scan_resp = agent
            .execute_authenticated(
                AuthenticatedManagementEnvelope {
                    auth_token: mgmt_token.to_string(),
                    request: ManagementRequest::RunScanAndCapture {
                        collection_id: col_id.clone(),
                        options: ScanAndCaptureOptions {
                            direct_stream_no_spool: true,
                            ..ScanAndCaptureOptions::default()
                        },
                    },
                },
                &cancel,
            )
            .await;
        match scan_resp {
            ManagementResponse::ScanCompleted(summary) => {
                assert_eq!(summary.entries_enumerated, 1);
                assert_eq!(summary.versions_captured, 1);
                assert_eq!(agent.store().total_spool_bytes().await.unwrap(), 0);
            }
            other => panic!("expected ScanCompleted, got {other:?}"),
        }
    }

    // 2. Restart agent, re-attach SAF bridge, and verify persisted content:// collection still scans
    {
        let store = PersistenceStore::open(&db_path).await.unwrap();
        let creds = Arc::new(FileCredentialStore::new(dir.path().join("creds")));
        let target = Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(&archive_dir));
        let agent = OrcsyncAgent::initialize(
            store,
            creds,
            target,
            spool_dir,
            None,
            "Pixel Phone",
        )
        .await
        .unwrap();
        agent
            .set_android_saf_bridge(Arc::new(LoopbackSafBridge::new(&bridge_addr, &token)))
            .await;

        let scan_resp = agent
            .execute_authenticated(
                AuthenticatedManagementEnvelope {
                    auth_token: mgmt_token.to_string(),
                    request: ManagementRequest::RunScanAndCapture {
                        collection_id: col_id,
                        options: ScanAndCaptureOptions::default(),
                    },
                },
                &cancel,
            )
            .await;
        match scan_resp {
            ManagementResponse::ScanCompleted(summary) => {
                assert_eq!(summary.entries_enumerated, 1);
            }
            other => panic!("expected ScanCompleted after restart, got {other:?}"),
        }
    }

    server_task.abort();
}

#[tokio::test]
async fn per_contract_custom_archive_root_publishes_and_exports_from_custom_folder() {
    let dir = TempDir::new().unwrap();
    let default_archive = dir.path().join("default_archive");
    let custom_archive = dir.path().join("my_custom_photos_archive");
    let source_dir = dir.path().join("source_files");
    tokio::fs::create_dir_all(&default_archive).await.unwrap();
    tokio::fs::create_dir_all(&source_dir).await.unwrap();
    tokio::fs::write(source_dir.join("hello.txt"), b"custom root payload")
        .await
        .unwrap();

    let store = PersistenceStore::open(&dir.path().join("orcsync.db"))
        .await
        .unwrap();
    let creds = Arc::new(FileCredentialStore::new(dir.path().join("creds")));
    let target = Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
        &default_archive,
    ));
    let agent = OrcsyncAgent::initialize(
        store,
        creds,
        target,
        dir.path().join("spool"),
        None,
        "Desktop Target",
    )
    .await
    .unwrap();

    let tok = "orc_mgmt_custom_root";
    agent
        .create_management_token("test", tok, &["*".to_string()])
        .await
        .unwrap();
    let cancel = CancellationFlag::new();

    // Register source collection & scan
    let reg = agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::RegisterLocalSourceCollection {
                    label: "Src".to_string(),
                    path: source_dir.to_string_lossy().to_string(),
                },
            },
            &cancel,
        )
        .await;
    let col_id = match reg {
        ManagementResponse::SourceCollectionRegistered(o) => o.collection_id,
        other => panic!("unexpected {other:?}"),
    };
    let _ = agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::RunScanAndCapture {
                    collection_id: col_id.clone(),
                    options: ScanAndCaptureOptions {
                        direct_stream_no_spool: true,
                        ..ScanAndCaptureOptions::default()
                    },
                },
            },
            &cancel,
        )
        .await;

    let my_dev = agent.current_identity().await.metadata.device_id;
    let other_dev = orcsync_core::domain::DeviceId::generate();
    let contract_id = ContractId::new("ctr_custom_root_1").unwrap();
    let mapping_id = MappingId::new("map_custom_root_1").unwrap();

    let proposal = ContractDocument {
        schema_version: 1,
        protocol_version: 1,
        contract_id: contract_id.clone(),
        revision: 1,
        source_device_id: my_dev.clone(),
        target_device_id: other_dev,
        expires_at: None,
        source_mappings: vec![SourceMappingOffer {
            mapping_id: mapping_id.clone(),
            label: "Custom Root Sync".to_string(),
            selection_start_mode: SelectionStartMode::IncludeExisting,
            rename_policy: RenameHandlingPolicy::CreateNewEntry,
            include_extensions: vec![],
            max_file_bytes: None,
            offered_metadata_fields: vec!["fs.mtime".to_string()],
        }],
        target_terms: BTreeMap::new(),
    };

    let mut src_bind = BTreeMap::new();
    src_bind.insert(mapping_id.clone(), col_id);
    let _ = agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::ProposeContract {
                    proposal: proposal.clone(),
                    local_source_bindings: src_bind,
                },
            },
            &cancel,
        )
        .await;

    let mut guarantees = BTreeSet::new();
    guarantees.insert(DurabilityGuarantee::AtomicVisibility);
    guarantees.insert(DurabilityGuarantee::PowerLossDurable);
    guarantees.insert(DurabilityGuarantee::ReadBackVerified);
    let mut terms = BTreeMap::new();
    terms.insert(
        mapping_id.clone(),
        TargetMappingTerms {
            mapping_id: mapping_id.clone(),
            routing_rule: Some(RoutingRule {
                template: "Inbox/{filename}".to_string(),
                ..RoutingRule::default()
            }),
            naming_policy: TargetNamingPolicy::default(),
            required_guarantees: guarantees,
            max_accepted_file_bytes: Some(10 * 1024 * 1024),
        },
    );
    let mut tgt_endpoints = BTreeMap::new();
    tgt_endpoints.insert(
        mapping_id.clone(),
        custom_archive.to_string_lossy().to_string(),
    );

    let approved = agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::TargetApproveContract {
                    proposal,
                    target_terms: terms,
                    local_target_endpoints: tgt_endpoints,
                    local_routing_rules: BTreeMap::new(),
                    preset_id: None,
                    share_layout_preview_with_sender: false,
                    collision_policy: None,
                },
            },
            &cancel,
        )
        .await;
    let stored = match approved {
        ManagementResponse::ContractRevision(s) => s,
        other => panic!("approve failed: {other:?}"),
    };
    let completed_doc: ContractDocument = serde_json::from_str(&stored.document_json).unwrap();
    let _ = agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::SourceConfirmContract {
                    completed_doc,
                    expected_target_digest: stored.document_digest.clone(),
                },
            },
            &cancel,
        )
        .await;
    let _ = agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::TargetActivateConfirmedContract {
                    contract_id: contract_id.clone(),
                    revision: 1,
                    confirmed_digest: stored.document_digest,
                },
            },
            &cancel,
        )
        .await;

    // Run local ingestion and verify file lands in `custom_archive`, NOT `default_archive`
    let xfer = agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::RunLocalIngestion {
                    contract_id: contract_id.clone(),
                    revision: 1,
                },
            },
            &cancel,
        )
        .await;
    match xfer {
        ManagementResponse::TransferCompleted(s) => assert_eq!(s.deliveries_committed, 1),
        other => panic!("local ingestion failed: {other:?}"),
    }

    assert!(custom_archive.join("Inbox/hello.txt").exists());
    assert!(!default_archive.join("Inbox/hello.txt").exists());

    // Verify GetContractBindings reports custom archive root
    let bindings = agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::GetContractBindings { contract_id },
            },
            &cancel,
        )
        .await;
    match bindings {
        ManagementResponse::ContractBindings {
            target_endpoints, ..
        } => {
            assert_eq!(
                target_endpoints.get(&mapping_id).map(String::as_str),
                Some(custom_archive.to_string_lossy().as_ref())
            );
        }
        other => panic!("unexpected bindings response: {other:?}"),
    }
}

#[tokio::test]
async fn revocation_notifies_peer_immediately_and_reconciles_deleted_tombstones() {
    let src_root = TempDir::new().unwrap();
    let tgt_root = TempDir::new().unwrap();
    let src_folder = src_root.path().join("photos");
    tokio::fs::create_dir_all(&src_folder).await.unwrap();
    tokio::fs::write(src_folder.join("pic.bin"), vec![42u8; 256 * 1024])
        .await
        .unwrap();

    let src_archive = src_root.path().join("archive");
    let tgt_archive = tgt_root.path().join("archive");
    tokio::fs::create_dir_all(&src_archive).await.unwrap();
    tokio::fs::create_dir_all(&tgt_archive).await.unwrap();

    let src_store = PersistenceStore::open(&src_root.path().join("orcsync.db"))
        .await
        .unwrap();
    let tgt_store = PersistenceStore::open(&tgt_root.path().join("orcsync.db"))
        .await
        .unwrap();

    let src_agent = OrcsyncAgent::initialize(
        src_store.clone(),
        Arc::new(FileCredentialStore::new(src_root.path().join("creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(&src_archive)),
        src_root.path().join("spool"),
        None,
        "Phone",
    )
    .await
    .unwrap();
    let tgt_agent = OrcsyncAgent::initialize(
        tgt_store.clone(),
        Arc::new(FileCredentialStore::new(tgt_root.path().join("creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(&tgt_archive)),
        tgt_root.path().join("spool"),
        None,
        "Desktop",
    )
    .await
    .unwrap();

    let src_tok = "orc_mgmt_src_reconcile";
    let tgt_tok = "orc_mgmt_tgt_reconcile";
    src_agent
        .create_management_token("src", src_tok, &["*".to_string()])
        .await
        .unwrap();
    tgt_agent
        .create_management_token("tgt", tgt_tok, &["*".to_string()])
        .await
        .unwrap();

    let cancel = CancellationFlag::new();
    let src_id = src_agent.current_identity().await;
    let tgt_id = tgt_agent.current_identity().await;

    let src_server = PeerTargetServer::new(
        src_id.metadata.device_id.clone(),
        src_store.clone(),
        src_agent.identity_manager().clone(),
        src_agent.archive_manager().clone(),
        ReceivingCapabilityManifest::default(),
        1024 * 1024,
    )
    .with_active_transfers(src_agent.active_transfers().clone());
    let (src_addr, _h1) = src_server
        .spawn_listener(&src_id, "127.0.0.1:0".parse().unwrap(), cancel.clone())
        .await
        .unwrap();

    let tgt_server = PeerTargetServer::new(
        tgt_id.metadata.device_id.clone(),
        tgt_store.clone(),
        tgt_agent.identity_manager().clone(),
        tgt_agent.archive_manager().clone(),
        ReceivingCapabilityManifest::default(),
        1024 * 1024,
    )
    .with_active_transfers(tgt_agent.active_transfers().clone());
    let (tgt_addr, _h2) = tgt_server
        .spawn_listener(&tgt_id, "127.0.0.1:0".parse().unwrap(), cancel.clone())
        .await
        .unwrap();

    // Mutually pair both devices
    let src_offer = match src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::GetPairingOffer {
                    endpoint_addr: Some(src_addr.to_string()),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::PairingOffer(o) => o,
        other => panic!("offer failed: {other:?}"),
    };
    let tgt_offer = match tgt_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tgt_tok.to_string(),
                request: ManagementRequest::GetPairingOffer {
                    endpoint_addr: Some(tgt_addr.to_string()),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::PairingOffer(o) => o,
        other => panic!("offer failed: {other:?}"),
    };

    let _ = src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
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
                auth_token: tgt_tok.to_string(),
                request: ManagementRequest::ApprovePeerPairing {
                    expected_fingerprint_blake3: src_offer.cert_fingerprint_blake3.clone(),
                    offer: src_offer,
                },
            },
            &cancel,
        )
        .await;

    let col_id = match src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::RegisterLocalSourceCollection {
                    label: "Photos".to_string(),
                    path: src_folder.to_string_lossy().to_string(),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::SourceCollectionRegistered(c) => c.collection_id,
        other => panic!("register failed: {other:?}"),
    };

    // Helper to create & activate a contract between src and tgt
    async fn setup_active_contract(
        src_agent: &OrcsyncAgent,
        src_tok: &str,
        tgt_agent: &OrcsyncAgent,
        tgt_tok: &str,
        src_dev: &orcsync_core::domain::DeviceId,
        tgt_dev: &orcsync_core::domain::DeviceId,
        col_id: &orcsync_core::domain::CollectionId,
        cancel: &CancellationFlag,
    ) -> ContractId {
        let cid = ContractId::generate();
        let mid = MappingId::new("map_1").unwrap();
        let proposal = ContractDocument {
            schema_version: 1,
            protocol_version: 1,
            contract_id: cid.clone(),
            revision: 1,
            source_device_id: src_dev.clone(),
            target_device_id: tgt_dev.clone(),
            expires_at: None,
            source_mappings: vec![SourceMappingOffer {
                mapping_id: mid.clone(),
                label: "Photos".to_string(),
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
        let _ = src_agent
            .execute_authenticated(
                AuthenticatedManagementEnvelope {
                    auth_token: src_tok.to_string(),
                    request: ManagementRequest::ProposeContract {
                        proposal: proposal.clone(),
                        local_source_bindings: src_bind,
                    },
                },
                cancel,
            )
            .await;
        let _ = src_agent
            .execute_authenticated(
                AuthenticatedManagementEnvelope {
                    auth_token: src_tok.to_string(),
                    request: ManagementRequest::SubmitProposalToPeer {
                        contract_id: cid.clone(),
                        revision: 1,
                    },
                },
                cancel,
            )
            .await;

        let mut guarantees = BTreeSet::new();
        guarantees.insert(DurabilityGuarantee::AtomicVisibility);
        guarantees.insert(DurabilityGuarantee::PowerLossDurable);
        guarantees.insert(DurabilityGuarantee::ReadBackVerified);
        let mut terms = BTreeMap::new();
        terms.insert(
            mid.clone(),
            TargetMappingTerms {
                mapping_id: mid.clone(),
                routing_rule: Some(RoutingRule {
                    template: "Synced/{filename}".to_string(),
                    ..RoutingRule::default()
                }),
                naming_policy: TargetNamingPolicy::default(),
                required_guarantees: guarantees,
                max_accepted_file_bytes: Some(50 * 1024 * 1024),
            },
        );
        let mut eps = BTreeMap::new();
        eps.insert(mid, "default_archive".to_string());
        let _ = tgt_agent
            .execute_authenticated(
                AuthenticatedManagementEnvelope {
                    auth_token: tgt_tok.to_string(),
                    request: ManagementRequest::TargetApproveContract {
                        proposal,
                        target_terms: terms,
                        local_target_endpoints: eps,
                        local_routing_rules: BTreeMap::new(),
                        preset_id: None,
                        share_layout_preview_with_sender: false,
                        collision_policy: None,
                    },
                },
                cancel,
            )
            .await;
        let _ = src_agent
            .execute_authenticated(
                AuthenticatedManagementEnvelope {
                    auth_token: src_tok.to_string(),
                    request: ManagementRequest::SyncAndConfirmContractWithPeer {
                        contract_id: cid.clone(),
                        revision: 1,
                    },
                },
                cancel,
            )
            .await;
        cid
    }

    // Scenario A: Target revokes incoming sync -> Source is IMMEDIATELY informed over mTLS!
    let cid1 = setup_active_contract(
        &src_agent,
        src_tok,
        &tgt_agent,
        tgt_tok,
        &src_id.metadata.device_id,
        &tgt_id.metadata.device_id,
        &col_id,
        &cancel,
    )
    .await;

    // Transfer 1 file via raw binary StreamDelivery first so we also prove archive preservation on delete
    let _ = src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::RunScanAndCapture {
                    collection_id: col_id.clone(),
                    options: ScanAndCaptureOptions {
                        direct_stream_no_spool: true,
                        ..Default::default()
                    },
                },
            },
            &cancel,
        )
        .await;
    match src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::RunRemoteIngestion {
                    target_addr: "".to_string(),
                    contract_id: cid1.clone(),
                    revision: 1,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::TransferCompleted(s) => {
            assert_eq!(s.deliveries_committed, 1);
            assert_eq!(s.bytes_sent_in_session, 256 * 1024);
        }
        other => panic!("remote ingestion failed: {other:?}"),
    }

    // Deleting an active contract MUST be rejected
    match tgt_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tgt_tok.to_string(),
                request: ManagementRequest::DeleteContract {
                    contract_id: cid1.clone(),
                    revision: 1,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::Error(e) => assert_eq!(e.code, ErrorCode::ValidationError),
        other => panic!("expected ValidationError deleting active contract, got {other:?}"),
    }

    // Target revokes cid1 -> should push NotifyContractState to src_agent immediately
    let _ = tgt_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tgt_tok.to_string(),
                request: ManagementRequest::RevokeContract {
                    contract_id: cid1.clone(),
                    revision: 1,
                },
            },
            &cancel,
        )
        .await;

    let src_rev = src_store.get_contract_revision(&cid1, 1).await.unwrap().unwrap();
    assert_eq!(src_rev.state, ContractState::Revoked);

    // Target deletes disabled cid1 -> removed from contract_revisions, archive preserved
    match tgt_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tgt_tok.to_string(),
                request: ManagementRequest::DeleteContract {
                    contract_id: cid1.clone(),
                    revision: 1,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ContractDeleted { .. } => {}
        other => panic!("delete failed: {other:?}"),
    }
    assert!(tgt_store.get_contract_revision(&cid1, 1).await.unwrap().is_none());
    assert_eq!(tgt_store.list_archive_entries().await.unwrap().len(), 1);
    assert!(tgt_archive.join("Synced/pic.bin").exists());

    // Scenario B: Offline peer revocation + deletion -> reconciled via tombstone!
    let cid2 = setup_active_contract(
        &src_agent,
        src_tok,
        &tgt_agent,
        tgt_tok,
        &src_id.metadata.device_id,
        &tgt_id.metadata.device_id,
        &col_id,
        &cancel,
    )
    .await;

    // Simulate source being unreachable when target stops & deletes cid2
    let _ = tgt_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tgt_tok.to_string(),
                request: ManagementRequest::UpdatePeerEndpoint {
                    peer_device_id: src_id.metadata.device_id.clone(),
                    endpoint_addr: None,
                },
            },
            &cancel,
        )
        .await;

    let _ = tgt_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tgt_tok.to_string(),
                request: ManagementRequest::RevokeContract {
                    contract_id: cid2.clone(),
                    revision: 1,
                },
            },
            &cancel,
        )
        .await;
    let _ = tgt_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tgt_tok.to_string(),
                request: ManagementRequest::DeleteContract {
                    contract_id: cid2.clone(),
                    revision: 1,
                },
            },
            &cancel,
        )
        .await;

    // Source still thinks cid2 is Active before reconciliation
    assert_eq!(
        src_store.get_contract_revision(&cid2, 1).await.unwrap().unwrap().state,
        ContractState::Active
    );

    // Source runs ReconcilePeerContracts -> learns from target's tombstone that cid2 is Revoked!
    match src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::ReconcilePeerContracts {
                    peer_device_id: None,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ContractsReconciled {
            peers_contacted,
            contracts_updated,
        } => {
            assert_eq!(peers_contacted, 1);
            assert_eq!(contracts_updated, 1);
        }
        other => panic!("reconcile failed: {other:?}"),
    }

    assert_eq!(
        src_store.get_contract_revision(&cid2, 1).await.unwrap().unwrap().state,
        ContractState::Revoked
    );

    // Active transfers tracker is empty once transfers finish
    match src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::GetActiveTransfers,
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ActiveTransfers { items } => assert!(items.is_empty()),
        other => panic!("unexpected active transfers response: {other:?}"),
    }

    cancel.cancel();
}

#[tokio::test]
async fn lan_udp_discovery_updates_changed_port_and_rejects_spoofed_fingerprint() {
    assert_eq!(ORCSYNC_DISCOVERY_PORT, 42024);

    let dir_a = TempDir::new().unwrap();
    let dir_b = TempDir::new().unwrap();
    tokio::fs::create_dir_all(dir_a.path().join("archive")).await.unwrap();
    tokio::fs::create_dir_all(dir_b.path().join("archive")).await.unwrap();

    let store_a = PersistenceStore::open(&dir_a.path().join("orcsync.db"))
        .await
        .unwrap();
    let store_b = PersistenceStore::open(&dir_b.path().join("orcsync.db"))
        .await
        .unwrap();

    let agent_a = OrcsyncAgent::initialize(
        store_a.clone(),
        Arc::new(FileCredentialStore::new(dir_a.path().join("creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            dir_a.path().join("archive"),
        )),
        dir_a.path().join("spool"),
        None,
        "Desktop PC",
    )
    .await
    .unwrap();
    let agent_b = OrcsyncAgent::initialize(
        store_b.clone(),
        Arc::new(FileCredentialStore::new(dir_b.path().join("creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            dir_b.path().join("archive"),
        )),
        dir_b.path().join("spool"),
        None,
        "Pixel Phone",
    )
    .await
    .unwrap();

    let tok_a = "orc_mgmt_disc_a";
    let tok_b = "orc_mgmt_disc_b";
    agent_a
        .create_management_token("a", tok_a, &["*".to_string()])
        .await
        .unwrap();
    agent_b
        .create_management_token("b", tok_b, &["*".to_string()])
        .await
        .unwrap();

    let cancel = CancellationFlag::new();
    let id_a = agent_a.current_identity().await;
    let id_b = agent_b.current_identity().await;

    // Start mTLS listener for A on an ephemeral port
    let srv_a = PeerTargetServer::new(
        id_a.metadata.device_id.clone(),
        store_a.clone(),
        agent_a.identity_manager().clone(),
        agent_a.archive_manager().clone(),
        ReceivingCapabilityManifest::default(),
        1024 * 1024,
    );
    let (addr_a, _h_a) = srv_a
        .spawn_listener(&id_a, "0.0.0.0:0".parse().unwrap(), cancel.clone())
        .await
        .unwrap();
    agent_a.set_peer_bound_addr(addr_a).await;

    // Start mTLS listener for B on an ephemeral port
    let srv_b = PeerTargetServer::new(
        id_b.metadata.device_id.clone(),
        store_b.clone(),
        agent_b.identity_manager().clone(),
        agent_b.archive_manager().clone(),
        ReceivingCapabilityManifest::default(),
        1024 * 1024,
    );
    let (addr_b, _h_b) = srv_b
        .spawn_listener(&id_b, "0.0.0.0:0".parse().unwrap(), cancel.clone())
        .await
        .unwrap();
    agent_b.set_peer_bound_addr(addr_b).await;

    // Pair A and B, but give B a STALE/WRONG port for A (127.0.0.1:19999) and A a stale port for B
    let offer_a = agent_a
        .identity_manager()
        .create_pairing_offer(&id_a, Some("127.0.0.1:19999".to_string()));
    let offer_b = agent_b
        .identity_manager()
        .create_pairing_offer(&id_b, Some("127.0.0.1:19998".to_string()));

    let _ = agent_b
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok_b.to_string(),
                request: ManagementRequest::ApprovePeerPairing {
                    expected_fingerprint_blake3: offer_a.cert_fingerprint_blake3.clone(),
                    offer: offer_a,
                },
            },
            &cancel,
        )
        .await;
    let _ = agent_a
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok_a.to_string(),
                request: ManagementRequest::ApprovePeerPairing {
                    expected_fingerprint_blake3: offer_b.cert_fingerprint_blake3.clone(),
                    offer: offer_b,
                },
            },
            &cancel,
        )
        .await;

    // 1. Spoofed discovery datagram with mismatched fingerprint MUST NOT alter trusted peer endpoint
    let spoof = DiscoveryPacket {
        magic: DISCOVERY_PACKET_MAGIC.to_string(),
        kind: DiscoveryPacketKind::Announce,
        device_id: id_a.metadata.device_id.clone(),
        display_name: "Evil Spoofer".to_string(),
        protocol_version: 1,
        peer_port: 65000,
        cert_fingerprint_blake3: "0".repeat(64),
        direct_link: false,
    };
    let spoof_bytes = serde_json::to_vec(&spoof).unwrap();
    let _ = process_incoming_discovery_datagram(
        &spoof_bytes,
        "127.0.0.1:42024".parse().unwrap(),
        &id_b.metadata.device_id,
        &store_b,
        agent_b.discovery(),
        agent_b.log_buffer(),
    )
    .await;
    let peer_a_after_spoof = store_b
        .get_trusted_peer(&id_a.metadata.device_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        peer_a_after_spoof.endpoint_addr.as_deref(),
        Some("127.0.0.1:19999")
    );

    // 2. Start passive UDP discovery responder on A (using dedicated test port 42025 to avoid collision)
    let test_disc_port = 42025;
    let ag_a_clone = agent_a.clone();
    let _disc_handle = spawn_lan_discovery_responder(
        test_disc_port,
        store_a.clone(),
        agent_a.discovery().clone(),
        agent_a.log_buffer().clone(),
        move || {
            let ag = ag_a_clone.clone();
            async move { ag.local_discovery_info().await }
        },
        cancel.clone(),
    )
    .await
    .unwrap();

    // 3. B runs bounded on-demand discovery burst -> discovers A's real port & updates SQLite!
    match agent_b
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok_b.to_string(),
                request: ManagementRequest::DiscoverLanPeers {
                    timeout_ms: Some(900),
                    discovery_port: Some(test_disc_port),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::LanPeersDiscovered(summary) => {
            assert_eq!(summary.discovery_port, test_disc_port);
            assert!(summary.trusted_endpoints_updated >= 1);
            assert!(summary
                .peers_discovered
                .iter()
                .any(|p| p.device_id == id_a.metadata.device_id));
        }
        other => panic!("unexpected discovery response: {other:?}"),
    }

    // Verify B now connects to A over mTLS seamlessly with the auto-discovered port!
    match agent_b
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok_b.to_string(),
                request: ManagementRequest::QueryPeerCapabilities {
                    peer_device_id: id_a.metadata.device_id.clone(),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::PeerCapabilities {
            target_device_id, ..
        } => {
            assert_eq!(target_device_id, id_a.metadata.device_id);
        }
        other => panic!("expected mTLS QueryPeerCapabilities to succeed after discovery, got {other:?}"),
    }

    // Verify A also learned B's real port via UDP probe or passive mTLS ReconcileContracts!
    let peer_b_on_a = store_a
        .get_trusted_peer(&id_b.metadata.device_id)
        .await
        .unwrap()
        .unwrap();
    assert!(
        peer_b_on_a
            .endpoint_addr
            .as_deref()
            .unwrap_or("")
            .ends_with(&format!(":{}", addr_b.port())),
        "expected A to learn B's real port {}, got {:?}",
        addr_b.port(),
        peer_b_on_a.endpoint_addr
    );

    cancel.cancel();
}

#[test]
fn discovery_builds_broadcast_targets_for_multiple_interfaces_and_real_netmasks() {
    use orcsync_core::discovery::{
        build_probe_targets_for_interfaces, ORCSYNC_DISCOVERY_MULTICAST_V4,
    };
    use orcsync_core::platform::{
        compute_directed_broadcast, enumerate_local_ipv4_interfaces, LocalIpv4Interface,
    };
    use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};

    // Real subnet mask math (not hardcoded /24)
    assert_eq!(
        compute_directed_broadcast(
            Ipv4Addr::new(192, 168, 1, 42),
            Ipv4Addr::new(255, 255, 255, 0),
        ),
        Some(Ipv4Addr::new(192, 168, 1, 255))
    );
    assert_eq!(
        compute_directed_broadcast(
            Ipv4Addr::new(10, 20, 3, 15),
            Ipv4Addr::new(255, 255, 0, 0),
        ),
        Some(Ipv4Addr::new(10, 20, 255, 255))
    );
    assert_eq!(
        compute_directed_broadcast(
            Ipv4Addr::new(192, 168, 0, 10),
            Ipv4Addr::new(255, 255, 254, 0),
        ),
        Some(Ipv4Addr::new(192, 168, 1, 255))
    );
    assert_eq!(
        compute_directed_broadcast(
            Ipv4Addr::new(192, 168, 1, 10),
            Ipv4Addr::new(255, 255, 255, 255),
        ),
        None
    );

    let ifaces = vec![
        LocalIpv4Interface {
            ip: Ipv4Addr::new(192, 168, 1, 10),
            netmask: Ipv4Addr::new(255, 255, 255, 0),
            broadcast: Some(Ipv4Addr::new(192, 168, 1, 255)),
        },
        LocalIpv4Interface {
            ip: Ipv4Addr::new(10, 20, 3, 15),
            netmask: Ipv4Addr::new(255, 255, 0, 0),
            broadcast: Some(Ipv4Addr::new(10, 20, 255, 255)),
        },
    ];
    let known: Vec<SocketAddr> = vec!["192.168.1.99:49210".parse().unwrap()];
    let targets = build_probe_targets_for_interfaces(ORCSYNC_DISCOVERY_PORT, &known, &ifaces);

    assert!(targets.contains(&SocketAddr::V4(SocketAddrV4::new(
        Ipv4Addr::BROADCAST,
        ORCSYNC_DISCOVERY_PORT,
    ))));
    assert!(targets.contains(&SocketAddr::V4(SocketAddrV4::new(
        ORCSYNC_DISCOVERY_MULTICAST_V4,
        ORCSYNC_DISCOVERY_PORT,
    ))));
    assert!(targets.contains(&SocketAddr::V4(SocketAddrV4::new(
        Ipv4Addr::new(192, 168, 1, 255),
        ORCSYNC_DISCOVERY_PORT,
    ))));
    assert!(targets.contains(&SocketAddr::V4(SocketAddrV4::new(
        Ipv4Addr::new(10, 20, 255, 255),
        ORCSYNC_DISCOVERY_PORT,
    ))));
    assert!(targets.contains(&SocketAddr::V4(SocketAddrV4::new(
        Ipv4Addr::new(192, 168, 1, 99),
        ORCSYNC_DISCOVERY_PORT,
    ))));

    // Live host enumeration must never return loopback or unspecified IPv4
    for iface in enumerate_local_ipv4_interfaces() {
        assert!(!iface.ip.is_loopback());
        assert!(!iface.ip.is_unspecified());
    }
}

#[tokio::test]
async fn phase1_large_file_limits_and_received_destination_summaries() {
    // 1. Default max_transfer_bytes capability is >= 100 GiB
    let caps = ReceivingCapabilityManifest::default();
    assert_eq!(caps.max_transfer_bytes, 100 * 1024 * 1024 * 1024);

    let dir = TempDir::new().unwrap();
    let src_dir = dir.path().join("src");
    let custom_dest = dir.path().join("custom_received");
    let default_dest = dir.path().join("default_received");
    tokio::fs::create_dir_all(&src_dir).await.unwrap();
    tokio::fs::create_dir_all(&default_dest).await.unwrap();
    tokio::fs::write(src_dir.join("a.txt"), b"hello a").await.unwrap();
    tokio::fs::write(src_dir.join("b.txt"), b"hello b").await.unwrap();

    let src_store = PersistenceStore::open(&dir.path().join("src.db")).await.unwrap();
    let tgt_store = PersistenceStore::open(&dir.path().join("tgt.db")).await.unwrap();

    let src_agent = OrcsyncAgent::initialize(
        src_store.clone(),
        Arc::new(FileCredentialStore::new(dir.path().join("src_creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            dir.path().join("src_unused"),
        )),
        dir.path().join("src_spool"),
        None,
        "Pixel 6",
    )
    .await
    .unwrap();
    let tgt_agent = OrcsyncAgent::initialize(
        tgt_store.clone(),
        Arc::new(FileCredentialStore::new(dir.path().join("tgt_creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(&default_dest)),
        dir.path().join("tgt_spool"),
        None,
        "Ubuntu Desktop",
    )
    .await
    .unwrap();

    let src_tok = "orc_p1_src";
    let tgt_tok = "orc_p1_tgt";
    src_agent
        .create_management_token("src", src_tok, &["*".to_string()])
        .await
        .unwrap();
    tgt_agent
        .create_management_token("tgt", tgt_tok, &["*".to_string()])
        .await
        .unwrap();

    let cancel = CancellationFlag::new();
    let src_id = src_agent.current_identity().await;
    let tgt_id = tgt_agent.current_identity().await;

    let tgt_server = PeerTargetServer::new(
        tgt_id.metadata.device_id.clone(),
        tgt_store.clone(),
        tgt_agent.identity_manager().clone(),
        tgt_agent.archive_manager().clone(),
        ReceivingCapabilityManifest::default(),
        1024 * 1024,
    );
    let (tgt_addr, _h) = tgt_server
        .spawn_listener(&tgt_id, "127.0.0.1:0".parse().unwrap(), cancel.clone())
        .await
        .unwrap();

    // Mutually pair
    let src_offer = src_agent.identity_manager().create_pairing_offer(&src_id, None);
    let tgt_offer = tgt_agent
        .identity_manager()
        .create_pairing_offer(&tgt_id, Some(tgt_addr.to_string()));
    let _ = src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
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
                auth_token: tgt_tok.to_string(),
                request: ManagementRequest::ApprovePeerPairing {
                    expected_fingerprint_blake3: src_offer.cert_fingerprint_blake3.clone(),
                    offer: src_offer,
                },
            },
            &cancel,
        )
        .await;

    // Register source folder and scan
    let col_id = match src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::RegisterLocalSourceCollection {
                    label: "Vacation".to_string(),
                    path: src_dir.to_string_lossy().to_string(),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::SourceCollectionRegistered(o) => o.collection_id,
        other => panic!("register failed: {other:?}"),
    };
    let _ = src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::RunScanAndCapture {
                    collection_id: col_id.clone(),
                    options: ScanAndCaptureOptions::default(),
                },
            },
            &cancel,
        )
        .await;

    // Create contract with UNLIMITED (None) max_accepted_file_bytes and custom destination folder
    let cid = ContractId::generate();
    let mid = MappingId::new("map_vac").unwrap();
    let proposal = ContractDocument {
        schema_version: orcsync_core::contracts::CURRENT_CONTRACT_SCHEMA_VERSION,
        protocol_version: orcsync_core::contracts::CURRENT_PROTOCOL_VERSION,
        contract_id: cid.clone(),
        revision: 1,
        source_device_id: src_id.metadata.device_id.clone(),
        target_device_id: tgt_id.metadata.device_id.clone(),
        expires_at: None,
        source_mappings: vec![SourceMappingOffer {
            mapping_id: mid.clone(),
            label: "Vacation".to_string(),
            selection_start_mode: SelectionStartMode::IncludeExisting,
            rename_policy: RenameHandlingPolicy::CreateNewEntry,
            include_extensions: vec![],
            max_file_bytes: None,
            offered_metadata_fields: vec!["fs.mtime".to_string()],
        }],
        target_terms: BTreeMap::new(),
    };
    let mut bindings = BTreeMap::new();
    bindings.insert(mid.clone(), col_id.clone());
    let _ = src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::ProposeContract {
                    proposal: proposal.clone(),
                    local_source_bindings: bindings,
                },
            },
            &cancel,
        )
        .await;
    let _ = src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::SubmitProposalToPeer {
                    contract_id: cid.clone(),
                    revision: 1,
                },
            },
            &cancel,
        )
        .await;

    let mut terms = BTreeMap::new();
    terms.insert(
        mid.clone(),
        TargetMappingTerms {
            mapping_id: mid.clone(),
            routing_rule: Some(RoutingRule {
                template: "{filename}".to_string(),
                ..RoutingRule::default()
            }),
            naming_policy: TargetNamingPolicy::default(),
            required_guarantees: BTreeSet::from([
                DurabilityGuarantee::AtomicVisibility,
                DurabilityGuarantee::PowerLossDurable,
            ]),
            max_accepted_file_bytes: None, // Unlimited!
        },
    );
    let mut target_eps = BTreeMap::new();
    target_eps.insert(mid.clone(), custom_dest.to_string_lossy().to_string());
    match tgt_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tgt_tok.to_string(),
                request: ManagementRequest::TargetApproveContract {
                    proposal,
                    target_terms: terms,
                    local_target_endpoints: target_eps,
                    local_routing_rules: BTreeMap::new(),
                    preset_id: None,
                    share_layout_preview_with_sender: false,
                    collision_policy: None,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ContractRevision(_) => {}
        other => panic!("target approve failed: {other:?}"),
    }
    match src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::SyncAndConfirmContractWithPeer {
                    contract_id: cid.clone(),
                    revision: 1,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ContractRevision(_) => {}
        other => panic!("confirm failed: {other:?}"),
    }

    // Sync 1: transfers 2 files
    let _ = src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::RunRemoteIngestion {
                    target_addr: "".to_string(),
                    contract_id: cid.clone(),
                    revision: 1,
                },
            },
            &cancel,
        )
        .await;

    let summaries_1 = match tgt_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tgt_tok.to_string(),
                request: ManagementRequest::QueryReceivedDestinationSummaries,
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ReceivedDestinationSummaries { items } => items,
        other => panic!("unexpected summary resp: {other:?}"),
    };
    assert_eq!(summaries_1.len(), 1);
    assert_eq!(summaries_1[0].sync_name, "Vacation");
    assert_eq!(summaries_1[0].source_device_name, "Pixel 6");
    assert_eq!(
        summaries_1[0].destination_root,
        custom_dest.to_string_lossy().to_string()
    );
    assert_eq!(summaries_1[0].total_files, 2);
    assert_eq!(summaries_1[0].last_sync_added_files, 2);
    assert!(summaries_1[0].last_sync_at.is_some());

    // Sync 2: no new files -> skips TCP/mTLS connect entirely so total stays 2
    // and last_sync_added_files preserves the last non-empty transfer count (2).
    let sync2_resp = src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::RunRemoteIngestion {
                    target_addr: "".to_string(),
                    contract_id: cid.clone(),
                    revision: 1,
                },
            },
            &cancel,
        )
        .await;
    match sync2_resp {
        ManagementResponse::TransferCompleted(summary) => {
            assert_eq!(summary.bytes_sent_in_session, 0);
            assert_eq!(summary.deliveries_committed, 2);
        }
        other => panic!("unexpected empty sync resp: {other:?}"),
    }

    let summaries_2 = match tgt_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tgt_tok.to_string(),
                request: ManagementRequest::QueryReceivedDestinationSummaries,
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ReceivedDestinationSummaries { items } => items,
        other => panic!("unexpected summary resp: {other:?}"),
    };
    assert_eq!(summaries_2[0].total_files, 2);
    assert_eq!(summaries_2[0].last_sync_added_files, 2);

    // Sync 3: add 1 new file -> total becomes 3, last_sync_added_files becomes 1
    tokio::fs::write(src_dir.join("c.txt"), b"hello c").await.unwrap();
    let _ = src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::RunScanAndCapture {
                    collection_id: col_id,
                    options: ScanAndCaptureOptions::default(),
                },
            },
            &cancel,
        )
        .await;
    let _ = src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::RunRemoteIngestion {
                    target_addr: "".to_string(),
                    contract_id: cid,
                    revision: 1,
                },
            },
            &cancel,
        )
        .await;

    let summaries_3 = match tgt_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tgt_tok.to_string(),
                request: ManagementRequest::QueryReceivedDestinationSummaries,
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ReceivedDestinationSummaries { items } => items,
        other => panic!("unexpected summary resp: {other:?}"),
    };
    assert_eq!(summaries_3[0].total_files, 3);
    assert_eq!(summaries_3[0].last_sync_added_files, 1);

    cancel.cancel();
}

#[tokio::test]
async fn phase2_file_type_registry_crud_and_peer_sync_routing_v2() {
    let dir = TempDir::new().unwrap();
    let dest = dir.path().join("dest");
    tokio::fs::create_dir_all(&dest).await.unwrap();
    let store = PersistenceStore::open(&dir.path().join("node.db")).await.unwrap();
    let agent = OrcsyncAgent::initialize(
        store,
        Arc::new(FileCredentialStore::new(dir.path().join("creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(&dest)),
        dir.path().join("spool"),
        None,
        "Desktop",
    )
    .await
    .unwrap();
    let tok = "orc_p2_tok";
    agent
        .create_management_token("p2", tok, &["*".to_string()])
        .await
        .unwrap();
    let cancel = CancellationFlag::new();

    // 1. Default seeded file types exist
    let initial = match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::ListFileTypeMappings,
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::FileTypeMappings { items } => items,
        other => panic!("unexpected list resp: {other:?}"),
    };
    assert!(initial.iter().any(|f| f.category_name == "PHOTO"));
    assert!(initial.iter().any(|f| f.category_name == "VIDEO"));
    assert!(initial.iter().any(|f| f.category_name == "DOCUMENT"));
    assert!(initial
        .iter()
        .any(|f| f.category_name == "OTHER" && f.is_system_fallback));

    // 2. Conflict check when adding RAW with 'cr3' already in PHOTO without reassign_conflicts
    match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::UpsertFileTypeMapping {
                    original_category_name: None,
                    category_name: "RAW".to_string(),
                    extensions: vec!["cr3".to_string(), "dng".to_string()],
                    mime_types: vec!["image/x-canon-cr3".to_string()],
                    sort_order: Some(5),
                    reassign_conflicts: false,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::Error(e) => assert_eq!(e.code, ErrorCode::Conflict),
        other => panic!("expected Conflict error, got {other:?}"),
    }

    // 3. Upsert with reassign_conflicts = true succeeds and moves cr3/dng from PHOTO -> RAW
    match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::UpsertFileTypeMapping {
                    original_category_name: None,
                    category_name: "RAW".to_string(),
                    extensions: vec![".CR3".to_string(), "dng".to_string()],
                    mime_types: vec!["image/x-canon-cr3".to_string()],
                    sort_order: Some(5),
                    reassign_conflicts: true,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::FileTypeMapping(m) => {
            assert_eq!(m.category_name, "RAW");
            assert_eq!(m.extensions, vec!["cr3".to_string(), "dng".to_string()]);
        }
        other => panic!("upsert failed: {other:?}"),
    }

    // 4. PreviewRouting uses custom RAW category + {peer_name} & {sync_name} in filename!
    let digest = orcsync_core::domain::ContentDigest::blake3_from_bytes(b"preview");
    let preview = match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::PreviewRouting {
                    rule: RoutingRule {
                        template: "{sync_name}/{category}/{peer_name}_{filename}".to_string(),
                        ..RoutingRule::default()
                    },
                    naming_policy: TargetNamingPolicy::default(),
                    source_relative_path: "DCIM/IMG_0042.CR3".to_string(),
                    content_digest: digest,
                    metadata: orcsync_core::domain::ExtractedMetadata::default(),
                    peer_name: Some("Pixel 6".to_string()),
                    peer_id: Some("dev_abcd1234".to_string()),
                    sync_name: Some("Vacation".to_string()),
                    sync_id: Some("ctr_9999".to_string()),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::RoutingPreview(d) => d,
        other => panic!("preview failed: {other:?}"),
    };
    assert_eq!(
        preview,
        orcsync_core::routing::RoutingDecision::Routed {
            routed_relative_path: "Vacation/RAW/Pixel 6_IMG_0042.CR3".to_string(),
            used_fallback: false,
            selected_timestamp_field: None,
            explanation: "Routed without timestamp placeholders".to_string(),
        }
    );

    // 5. Renaming starter types (PHOTO -> Pictures) AND fallback (OTHER -> Misc) works!
    match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::UpsertFileTypeMapping {
                    original_category_name: Some("PHOTO".to_string()),
                    category_name: "Pictures".to_string(),
                    extensions: vec!["jpg".to_string(), "png".to_string()],
                    mime_types: vec!["image/*".to_string()],
                    sort_order: None,
                    reassign_conflicts: false,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::FileTypeMapping(m) => {
            assert_eq!(m.category_name, "Pictures");
            assert!(!m.is_system_fallback);
        }
        other => panic!("rename PHOTO -> Pictures failed: {other:?}"),
    }
    match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::UpsertFileTypeMapping {
                    original_category_name: Some("OTHER".to_string()),
                    category_name: "Misc".to_string(),
                    extensions: vec![],
                    mime_types: vec![],
                    sort_order: None,
                    reassign_conflicts: false,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::FileTypeMapping(m) => {
            assert_eq!(m.category_name, "Misc");
            assert!(m.is_system_fallback);
        }
        other => panic!("rename OTHER -> Misc failed: {other:?}"),
    }

    // 6. Deleting renamed fallback (Misc) is rejected; restoring defaults brings back clean set
    match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::DeleteFileTypeMapping {
                    category_name: "Misc".to_string(),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::Error(e) => assert_eq!(e.code, ErrorCode::ValidationError),
        other => panic!("expected ValidationError deleting fallback Misc, got {other:?}"),
    }

    let restored = match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::RestoreDefaultFileTypeMappings,
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::FileTypeMappings { items } => items,
        other => panic!("restore failed: {other:?}"),
    };
    assert!(!restored.iter().any(|f| f.category_name == "RAW"));
    assert!(restored
        .iter()
        .find(|f| f.category_name == "PHOTO")
        .unwrap()
        .extensions
        .contains(&"cr3".to_string()));
}

#[tokio::test]
async fn phase3_receiver_routing_privacy_presets_and_local_reorg() {
    let dir = TempDir::new().unwrap();
    let src_dir = dir.path().join("src");
    let dest_dir = dir.path().join("dest");
    tokio::fs::create_dir_all(&src_dir).await.unwrap();
    tokio::fs::create_dir_all(&dest_dir).await.unwrap();
    tokio::fs::write(src_dir.join("first.jpg"), b"img1").await.unwrap();

    let src_store = PersistenceStore::open(&dir.path().join("src.db")).await.unwrap();
    let tgt_store = PersistenceStore::open(&dir.path().join("tgt.db")).await.unwrap();
    let src_agent = OrcsyncAgent::initialize(
        src_store.clone(),
        Arc::new(FileCredentialStore::new(dir.path().join("src_creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            dir.path().join("src_unused"),
        )),
        dir.path().join("src_spool"),
        None,
        "Friend Phone",
    )
    .await
    .unwrap();
    let tgt_agent = OrcsyncAgent::initialize(
        tgt_store.clone(),
        Arc::new(FileCredentialStore::new(dir.path().join("tgt_creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(&dest_dir)),
        dir.path().join("tgt_spool"),
        None,
        "My Laptop",
    )
    .await
    .unwrap();

    let src_tok = "orc_p3_src";
    let tgt_tok = "orc_p3_tgt";
    src_agent
        .create_management_token("src", src_tok, &["*".to_string()])
        .await
        .unwrap();
    tgt_agent
        .create_management_token("tgt", tgt_tok, &["*".to_string()])
        .await
        .unwrap();
    let cancel = CancellationFlag::new();

    // 1. Starter presets exist & custom preset CRUD works
    let presets = match tgt_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tgt_tok.to_string(),
                request: ManagementRequest::ListOrganizationPresets,
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::OrganizationPresets { items } => items,
        other => panic!("list presets failed: {other:?}"),
    };
    assert_eq!(presets.len(), 4);

    let custom_preset = match tgt_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tgt_tok.to_string(),
                request: ManagementRequest::UpsertOrganizationPreset {
                    preset_id: None,
                    name: "Vacation Secret Layout".to_string(),
                    subtitle: "Private layout".to_string(),
                    icon_key: "photo_camera".to_string(),
                    default_destination_root: None,
                    routing_rule: RoutingRule {
                        template: "SecretDir/{peer_name}_{filename}".to_string(),
                        ..RoutingRule::default()
                    },
                    max_accepted_file_bytes: None,
                    sort_order: Some(1),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::OrganizationPreset(p) => p,
        other => panic!("upsert preset failed: {other:?}"),
    };

    // 2. Pair source & target
    let src_id = src_agent.current_identity().await;
    let tgt_id = tgt_agent.current_identity().await;
    let tgt_server = PeerTargetServer::new(
        tgt_id.metadata.device_id.clone(),
        tgt_store.clone(),
        tgt_agent.identity_manager().clone(),
        tgt_agent.archive_manager().clone(),
        ReceivingCapabilityManifest::default(),
        1024 * 1024,
    );
    let (tgt_addr, _h) = tgt_server
        .spawn_listener(&tgt_id, "127.0.0.1:0".parse().unwrap(), cancel.clone())
        .await
        .unwrap();
    let src_offer = src_agent.identity_manager().create_pairing_offer(&src_id, None);
    let tgt_offer = tgt_agent
        .identity_manager()
        .create_pairing_offer(&tgt_id, Some(tgt_addr.to_string()));
    let _ = src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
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
                auth_token: tgt_tok.to_string(),
                request: ManagementRequest::ApprovePeerPairing {
                    expected_fingerprint_blake3: src_offer.cert_fingerprint_blake3.clone(),
                    offer: src_offer,
                },
            },
            &cancel,
        )
        .await;

    let col_id = match src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::RegisterLocalSourceCollection {
                    label: "Trip".to_string(),
                    path: src_dir.to_string_lossy().to_string(),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::SourceCollectionRegistered(o) => o.collection_id,
        other => panic!("register failed: {other:?}"),
    };
    let _ = src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::RunScanAndCapture {
                    collection_id: col_id.clone(),
                    options: ScanAndCaptureOptions::default(),
                },
            },
            &cancel,
        )
        .await;

    // 3. Target approves with private local routing rule (share_layout_preview_with_sender = false)
    let cid = ContractId::generate();
    let mid = MappingId::new("map_trip").unwrap();
    let proposal = ContractDocument {
        schema_version: orcsync_core::contracts::CURRENT_CONTRACT_SCHEMA_VERSION,
        protocol_version: orcsync_core::contracts::CURRENT_PROTOCOL_VERSION,
        contract_id: cid.clone(),
        revision: 1,
        source_device_id: src_id.metadata.device_id.clone(),
        target_device_id: tgt_id.metadata.device_id.clone(),
        expires_at: None,
        source_mappings: vec![SourceMappingOffer {
            mapping_id: mid.clone(),
            label: "Trip".to_string(),
            selection_start_mode: SelectionStartMode::IncludeExisting,
            rename_policy: RenameHandlingPolicy::CreateNewEntry,
            include_extensions: vec![],
            max_file_bytes: None,
            offered_metadata_fields: vec!["fs.mtime".to_string()],
        }],
        target_terms: BTreeMap::new(),
    };
    let mut src_binds = BTreeMap::new();
    src_binds.insert(mid.clone(), col_id.clone());
    let _ = src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::ProposeContract {
                    proposal: proposal.clone(),
                    local_source_bindings: src_binds,
                },
            },
            &cancel,
        )
        .await;
    let _ = src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::SubmitProposalToPeer {
                    contract_id: cid.clone(),
                    revision: 1,
                },
            },
            &cancel,
        )
        .await;

    let mut terms = BTreeMap::new();
    terms.insert(
        mid.clone(),
        TargetMappingTerms {
            mapping_id: mid.clone(),
            routing_rule: None,
            naming_policy: TargetNamingPolicy::default(),
            required_guarantees: BTreeSet::from([
                DurabilityGuarantee::AtomicVisibility,
                DurabilityGuarantee::PowerLossDurable,
            ]),
            max_accepted_file_bytes: None,
        },
    );
    let mut local_rules = BTreeMap::new();
    local_rules.insert(mid.clone(), custom_preset.routing_rule.clone());
    let mut eps = BTreeMap::new();
    eps.insert(mid.clone(), "default_archive".to_string());

    let approved_rev = match tgt_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tgt_tok.to_string(),
                request: ManagementRequest::TargetApproveContract {
                    proposal,
                    target_terms: terms,
                    local_target_endpoints: eps,
                    local_routing_rules: local_rules,
                    preset_id: Some(custom_preset.preset_id.clone()),
                    share_layout_preview_with_sender: false,
                    collision_policy: None,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ContractRevision(s) => s,
        other => panic!("approve failed: {other:?}"),
    };

    // Bilateral document MUST NOT contain routing_rule or "SecretDir"!
    assert!(!approved_rev.document_json.contains("SecretDir"));
    assert!(!approved_rev.document_json.contains("routing_rule"));

    // Source fetches revision: shared_layout_preview MUST be None by default
    match src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::FetchPeerContractRevision {
                    contract_id: cid.clone(),
                    revision: 1,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::PeerContractRevision {
            document,
            shared_layout_preview,
            ..
        } => {
            assert!(document.target_terms[&mid].routing_rule.is_none());
            assert!(shared_layout_preview.is_none());
        }
        other => panic!("fetch failed: {other:?}"),
    }

    // Activate & sync first file -> lands in SecretDir/Friend Phone_first.jpg
    let _ = src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::SyncAndConfirmContractWithPeer {
                    contract_id: cid.clone(),
                    revision: 1,
                },
            },
            &cancel,
        )
        .await;
    let _ = src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::RunRemoteIngestion {
                    target_addr: "".to_string(),
                    contract_id: cid.clone(),
                    revision: 1,
                },
            },
            &cancel,
        )
        .await;
    assert!(dest_dir.join("SecretDir/Friend Phone_first.jpg").exists());

    // 4. Receiver updates local routing rule & opts in to preview sharing WITHOUT changing canonical_digest!
    let _ = tgt_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tgt_tok.to_string(),
                request: ManagementRequest::UpdateContractLocalPolicy {
                    contract_id: cid.clone(),
                    destination_root: None,
                    preset_id: None,
                    routing_rule: Some(RoutingRule {
                        template: "Reorganized/{filename}".to_string(),
                        ..RoutingRule::default()
                    }),
                    share_layout_preview_with_sender: Some(true),
                    collision_policy: None,
                },
            },
            &cancel,
        )
        .await;

    // Digest is unchanged and preview is now opt-in visible
    let after_update = tgt_store.get_contract_revision(&cid, 1).await.unwrap().unwrap();
    assert_eq!(after_update.document_digest, approved_rev.document_digest);
    match src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::FetchPeerContractRevision {
                    contract_id: cid.clone(),
                    revision: 1,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::PeerContractRevision {
            shared_layout_preview,
            ..
        } => {
            assert_eq!(
                shared_layout_preview.as_deref(),
                Some("Reorganized/{filename}")
            );
        }
        other => panic!("fetch after opt-in failed: {other:?}"),
    }

    // Under ADR-0002 (amending ADR-0001 D4), updating the local routing rule migrates
    // previously received `first.jpg` into `Reorganized/first.jpg` while preserving its bytes,
    // and newly synced `second.jpg` also lands in `Reorganized/second.jpg`.
    for _ in 0..80 {
        if let Ok(st) = tgt_agent.migration_engine().get_contract_status(&cid).await {
            if st.job.as_ref().is_none_or(|j| !j.status.is_active()) {
                break;
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }

    tokio::fs::write(src_dir.join("second.jpg"), b"img2").await.unwrap();
    let _ = src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::RunScanAndCapture {
                    collection_id: col_id,
                    options: ScanAndCaptureOptions::default(),
                },
            },
            &cancel,
        )
        .await;
    let _ = src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::RunRemoteIngestion {
                    target_addr: "".to_string(),
                    contract_id: cid,
                    revision: 1,
                },
            },
            &cancel,
        )
        .await;
    assert!(dest_dir.join("Reorganized/first.jpg").exists());
    assert!(!dest_dir.join("SecretDir/Friend Phone_first.jpg").exists());
    assert!(dest_dir.join("Reorganized/second.jpg").exists());

    cancel.cancel();
}

#[tokio::test]
async fn phase4_single_step_auto_activation_downgrade_confirmation_and_expiry() {
    let dir = TempDir::new().unwrap();
    let src_dir = dir.path().join("src");
    let dest_dir = dir.path().join("dest");
    tokio::fs::create_dir_all(&src_dir).await.unwrap();
    tokio::fs::create_dir_all(&dest_dir).await.unwrap();
    tokio::fs::write(src_dir.join("hello.txt"), b"p4 data").await.unwrap();

    let src_store = PersistenceStore::open(&dir.path().join("src.db")).await.unwrap();
    let tgt_store = PersistenceStore::open(&dir.path().join("tgt.db")).await.unwrap();

    let src_agent = OrcsyncAgent::initialize(
        src_store.clone(),
        Arc::new(FileCredentialStore::new(dir.path().join("src_creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            dir.path().join("src_unused"),
        )),
        dir.path().join("src_spool"),
        None,
        "Pixel 6",
    )
    .await
    .unwrap();
    let tgt_agent = OrcsyncAgent::initialize(
        tgt_store.clone(),
        Arc::new(FileCredentialStore::new(dir.path().join("tgt_creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(&dest_dir)),
        dir.path().join("tgt_spool"),
        None,
        "Home PC",
    )
    .await
    .unwrap();

    let src_tok = "orc_p4_src";
    let tgt_tok = "orc_p4_tgt";
    src_agent
        .create_management_token("src", src_tok, &["*".to_string()])
        .await
        .unwrap();
    tgt_agent
        .create_management_token("tgt", tgt_tok, &["*".to_string()])
        .await
        .unwrap();
    let cancel = CancellationFlag::new();

    let src_id = src_agent.current_identity().await;
    let tgt_id = tgt_agent.current_identity().await;

    // Both source and target listen over mTLS so target can push TargetApproval back!
    let src_server = PeerTargetServer::new(
        src_id.metadata.device_id.clone(),
        src_store.clone(),
        src_agent.identity_manager().clone(),
        src_agent.archive_manager().clone(),
        ReceivingCapabilityManifest::default(),
        1024 * 1024,
    );
    let (src_addr, _h1) = src_server
        .spawn_listener(&src_id, "127.0.0.1:0".parse().unwrap(), cancel.clone())
        .await
        .unwrap();
    let tgt_server = PeerTargetServer::new(
        tgt_id.metadata.device_id.clone(),
        tgt_store.clone(),
        tgt_agent.identity_manager().clone(),
        tgt_agent.archive_manager().clone(),
        ReceivingCapabilityManifest::default(),
        1024 * 1024,
    );
    let (tgt_addr, _h2) = tgt_server
        .spawn_listener(&tgt_id, "127.0.0.1:0".parse().unwrap(), cancel.clone())
        .await
        .unwrap();

    // Pair mutually with live endpoints
    let src_offer = src_agent
        .identity_manager()
        .create_pairing_offer(&src_id, Some(src_addr.to_string()));
    let tgt_offer = tgt_agent
        .identity_manager()
        .create_pairing_offer(&tgt_id, Some(tgt_addr.to_string()));
    let _ = src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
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
                auth_token: tgt_tok.to_string(),
                request: ManagementRequest::ApprovePeerPairing {
                    expected_fingerprint_blake3: src_offer.cert_fingerprint_blake3.clone(),
                    offer: src_offer,
                },
            },
            &cancel,
        )
        .await;

    let col_id = match src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::RegisterLocalSourceCollection {
                    label: "Camera".to_string(),
                    path: src_dir.to_string_lossy().to_string(),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::SourceCollectionRegistered(o) => o.collection_id,
        other => panic!("register failed: {other:?}"),
    };

    // Scenario A: Happy-path single-step activation (source Unlimited, target Unlimited)
    let cid_fast = ContractId::generate();
    let mid = MappingId::new("map_cam").unwrap();
    let prop_fast = ContractDocument {
        schema_version: orcsync_core::contracts::CURRENT_CONTRACT_SCHEMA_VERSION,
        protocol_version: orcsync_core::contracts::CURRENT_PROTOCOL_VERSION,
        contract_id: cid_fast.clone(),
        revision: 1,
        source_device_id: src_id.metadata.device_id.clone(),
        target_device_id: tgt_id.metadata.device_id.clone(),
        expires_at: Some(chrono::Utc::now() + chrono::Duration::days(7)),
        source_mappings: vec![SourceMappingOffer {
            mapping_id: mid.clone(),
            label: "Camera".to_string(),
            selection_start_mode: SelectionStartMode::IncludeExisting,
            rename_policy: RenameHandlingPolicy::CreateNewEntry,
            include_extensions: vec![],
            max_file_bytes: None,
            offered_metadata_fields: vec!["fs.mtime".to_string()],
        }],
        target_terms: BTreeMap::new(),
    };
    let mut binds = BTreeMap::new();
    binds.insert(mid.clone(), col_id.clone());
    let _ = src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::ProposeContract {
                    proposal: prop_fast.clone(),
                    local_source_bindings: binds.clone(),
                },
            },
            &cancel,
        )
        .await;
    let _ = src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::SubmitProposalToPeer {
                    contract_id: cid_fast.clone(),
                    revision: 1,
                },
            },
            &cancel,
        )
        .await;

    let mut terms_ok = BTreeMap::new();
    terms_ok.insert(
        mid.clone(),
        TargetMappingTerms {
            mapping_id: mid.clone(),
            routing_rule: None,
            naming_policy: TargetNamingPolicy::default(),
            required_guarantees: BTreeSet::from([
                DurabilityGuarantee::AtomicVisibility,
                DurabilityGuarantee::PowerLossDurable,
            ]),
            max_accepted_file_bytes: None,
        },
    );
    let mut eps = BTreeMap::new();
    eps.insert(mid.clone(), "default_archive".to_string());
    let tgt_approved = match tgt_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tgt_tok.to_string(),
                request: ManagementRequest::TargetApproveContract {
                    proposal: prop_fast,
                    target_terms: terms_ok.clone(),
                    local_target_endpoints: eps.clone(),
                    local_routing_rules: BTreeMap::new(),
                    preset_id: None,
                    share_layout_preview_with_sender: false,
                    collision_policy: None,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ContractRevision(s) => s,
        other => panic!("target approve failed: {other:?}"),
    };
    // Both Target AND Source are IMMEDIATELY Active without a second manual uploader step!
    assert_eq!(tgt_approved.state, ContractState::Active);
    let src_after = src_store
        .get_contract_revision(&cid_fast, 1)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(src_after.state, ContractState::Active);
    assert_eq!(src_after.document_digest, tgt_approved.document_digest);

    // Scenario B: Target downgrades max_accepted_file_bytes (500 MB vs Unlimited) -> NeedsConfirmation!
    let cid_down = ContractId::generate();
    let prop_down = ContractDocument {
        schema_version: orcsync_core::contracts::CURRENT_CONTRACT_SCHEMA_VERSION,
        protocol_version: orcsync_core::contracts::CURRENT_PROTOCOL_VERSION,
        contract_id: cid_down.clone(),
        revision: 1,
        source_device_id: src_id.metadata.device_id.clone(),
        target_device_id: tgt_id.metadata.device_id.clone(),
        expires_at: Some(chrono::Utc::now() + chrono::Duration::days(7)),
        source_mappings: vec![SourceMappingOffer {
            mapping_id: mid.clone(),
            label: "Videos".to_string(),
            selection_start_mode: SelectionStartMode::IncludeExisting,
            rename_policy: RenameHandlingPolicy::CreateNewEntry,
            include_extensions: vec![],
            max_file_bytes: None,
            offered_metadata_fields: vec!["fs.mtime".to_string()],
        }],
        target_terms: BTreeMap::new(),
    };
    let _ = src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::ProposeContract {
                    proposal: prop_down.clone(),
                    local_source_bindings: binds.clone(),
                },
            },
            &cancel,
        )
        .await;
    let _ = src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::SubmitProposalToPeer {
                    contract_id: cid_down.clone(),
                    revision: 1,
                },
            },
            &cancel,
        )
        .await;

    let mut terms_narrow = BTreeMap::new();
    terms_narrow.insert(
        mid.clone(),
        TargetMappingTerms {
            mapping_id: mid.clone(),
            routing_rule: None,
            naming_policy: TargetNamingPolicy::default(),
            required_guarantees: BTreeSet::from([
                DurabilityGuarantee::AtomicVisibility,
                DurabilityGuarantee::PowerLossDurable,
            ]),
            max_accepted_file_bytes: Some(500 * 1024 * 1024),
        },
    );
    let tgt_narrow = match tgt_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tgt_tok.to_string(),
                request: ManagementRequest::TargetApproveContract {
                    proposal: prop_down,
                    target_terms: terms_narrow,
                    local_target_endpoints: eps.clone(),
                    local_routing_rules: BTreeMap::new(),
                    preset_id: None,
                    share_layout_preview_with_sender: false,
                    collision_policy: None,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ContractRevision(s) => s,
        other => panic!("target approve narrow failed: {other:?}"),
    };
    assert_eq!(tgt_narrow.state, ContractState::TargetApproved);
    let src_narrow = src_store
        .get_contract_revision(&cid_down, 1)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(src_narrow.state, ContractState::NeedsConfirmation);

    // Scenario C: Expired proposal is rejected on target approval and marked Expired on ListContracts
    let cid_exp = ContractId::generate();
    let prop_exp = ContractDocument {
        schema_version: orcsync_core::contracts::CURRENT_CONTRACT_SCHEMA_VERSION,
        protocol_version: orcsync_core::contracts::CURRENT_PROTOCOL_VERSION,
        contract_id: cid_exp.clone(),
        revision: 1,
        source_device_id: src_id.metadata.device_id.clone(),
        target_device_id: tgt_id.metadata.device_id.clone(),
        expires_at: Some(chrono::Utc::now() - chrono::Duration::minutes(5)),
        source_mappings: vec![SourceMappingOffer {
            mapping_id: mid.clone(),
            label: "Old Invite".to_string(),
            selection_start_mode: SelectionStartMode::IncludeExisting,
            rename_policy: RenameHandlingPolicy::CreateNewEntry,
            include_extensions: vec![],
            max_file_bytes: None,
            offered_metadata_fields: vec!["fs.mtime".to_string()],
        }],
        target_terms: BTreeMap::new(),
    };
    let _ = src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::ProposeContract {
                    proposal: prop_exp.clone(),
                    local_source_bindings: binds,
                },
            },
            &cancel,
        )
        .await;
    match tgt_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tgt_tok.to_string(),
                request: ManagementRequest::TargetApproveContract {
                    proposal: prop_exp,
                    target_terms: terms_ok,
                    local_target_endpoints: eps,
                    local_routing_rules: BTreeMap::new(),
                    preset_id: None,
                    share_layout_preview_with_sender: false,
                    collision_policy: None,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::Error(e) => assert_eq!(e.code, ErrorCode::ContractMismatch),
        other => panic!("expected expired proposal error, got {other:?}"),
    }
    let _ = src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::ListContracts,
            },
            &cancel,
        )
        .await;
    let exp_rev = src_store
        .get_contract_revision(&cid_exp, 1)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(exp_rev.state, ContractState::Expired);
    // Expired proposal can be deleted cleanly
    match src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::DeleteContract {
                    contract_id: cid_exp,
                    revision: 1,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ContractDeleted { .. } => {}
        other => panic!("expected expired contract delete to succeed, got {other:?}"),
    }

    cancel.cancel();
}

#[tokio::test]
async fn phase5_pairing_v2_qr_channel_bound_and_lan_sas() {
    use orcsync_core::identity::{compute_sas_code, PendingPairingStatus};

    let dir = TempDir::new().unwrap();
    let store_host = PersistenceStore::open(&dir.path().join("host.db")).await.unwrap();
    let store_phone = PersistenceStore::open(&dir.path().join("phone.db")).await.unwrap();
    let store_linux2 = PersistenceStore::open(&dir.path().join("linux2.db")).await.unwrap();

    let host = OrcsyncAgent::initialize(
        store_host.clone(),
        Arc::new(FileCredentialStore::new(dir.path().join("host_creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            dir.path().join("host_dest"),
        )),
        dir.path().join("host_spool"),
        None,
        "Ubuntu Desktop",
    )
    .await
    .unwrap();
    let phone = OrcsyncAgent::initialize(
        store_phone.clone(),
        Arc::new(FileCredentialStore::new(dir.path().join("phone_creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            dir.path().join("phone_dest"),
        )),
        dir.path().join("phone_spool"),
        None,
        "Pixel 6",
    )
    .await
    .unwrap();
    let linux2 = OrcsyncAgent::initialize(
        store_linux2.clone(),
        Arc::new(FileCredentialStore::new(dir.path().join("l2_creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            dir.path().join("l2_dest"),
        )),
        dir.path().join("l2_spool"),
        None,
        "ThinkPad Linux",
    )
    .await
    .unwrap();

    let h_tok = "orc_p5_host";
    let p_tok = "orc_p5_phone";
    let l_tok = "orc_p5_l2";
    host.create_management_token("h", h_tok, &["*".to_string()]).await.unwrap();
    phone.create_management_token("p", p_tok, &["*".to_string()]).await.unwrap();
    linux2.create_management_token("l", l_tok, &["*".to_string()]).await.unwrap();

    let cancel = CancellationFlag::new();
    let host_id = host.current_identity().await;
    let phone_id = phone.current_identity().await;
    let l2_id = linux2.current_identity().await;

    let host_srv = PeerTargetServer::new(
        host_id.metadata.device_id.clone(),
        store_host.clone(),
        host.identity_manager().clone(),
        host.archive_manager().clone(),
        ReceivingCapabilityManifest::default(),
        1024 * 1024,
    )
    .with_pairing_sessions(host.pairing_sessions().clone());
    let (host_addr, _h1) = host_srv
        .spawn_listener(&host_id, "127.0.0.1:0".parse().unwrap(), cancel.clone())
        .await
        .unwrap();
    host.set_peer_bound_addr(host_addr).await;

    // 1. Untrusted peer cannot call GetCapabilities on pairing-aware TLS listener
    match phone
        .transfer_engine()
        .send_pairing_request_with_tls(
            phone.identity_manager(),
            &phone_id,
            host_addr,
            Some(&host_id.metadata.cert_fingerprint_blake3),
            &orcsync_core::protocol::PeerRequest::GetCapabilities,
            std::time::Duration::from_secs(5),
        )
        .await
    {
        Err(e) => assert_eq!(e.code, ErrorCode::Unauthorized),
        Ok(other) => panic!("untrusted peer must not access GetCapabilities: {other:?}"),
    }

    // 2. Host starts a v2 QR session (compact PEM-less offer with 128-bit single-use token)
    let offer_v2 = match host
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: h_tok.to_string(),
                request: ManagementRequest::StartPairingSessionV2 {
                    endpoint_addr: Some(host_addr.to_string()),
                    ttl_secs: Some(300),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::PairingOfferV2(o) => o,
        other => panic!("start pairing v2 failed: {other:?}"),
    };
    assert_eq!(offer_v2.version, 2);
    assert!(!offer_v2.pairing_token.is_empty());

    // 3. MitM check: wrong cert_fingerprint_blake3 fails TLS verification!
    let mut mitm_offer = offer_v2.clone();
    mitm_offer.cert_fingerprint_blake3 = "f".repeat(64);
    match phone
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: p_tok.to_string(),
                request: ManagementRequest::InitiateQrPairingV2 { offer: mitm_offer },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::Error(e) => assert_eq!(e.code, ErrorCode::Unauthorized),
        other => panic!("wrong server fingerprint must fail TLS pinning: {other:?}"),
    }

    // 4. Phone scans genuine QR -> submits channel-bound proof -> host queues 1-click approval & burns token!
    let (req_id, host_cert_pem, host_fp) = match phone
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: p_tok.to_string(),
                request: ManagementRequest::InitiateQrPairingV2 {
                    offer: offer_v2.clone(),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::OutboundPairingInitiated {
            request_id,
            peer_cert_pem,
            peer_cert_fingerprint_blake3,
            sas_code,
            ..
        } => {
            assert_eq!(
                sas_code,
                compute_sas_code(
                    &host_id.metadata.cert_fingerprint_blake3,
                    &phone_id.metadata.cert_fingerprint_blake3
                )
            );
            (request_id, peer_cert_pem, peer_cert_fingerprint_blake3)
        }
        other => panic!("InitiateQrPairingV2 failed: {other:?}"),
    };

    // 5. Replay attack with the exact same QR token MUST fail (single-use token already burned!)
    match linux2
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: l_tok.to_string(),
                request: ManagementRequest::InitiateQrPairingV2 { offer: offer_v2 },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::Error(e) => assert_eq!(e.code, ErrorCode::Unauthorized),
        other => panic!("replayed QR token must be rejected: {other:?}"),
    }

    // 6. Host sees pending incoming request for Pixel 6 and approves with 1 click!
    let pending = match host
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: h_tok.to_string(),
                request: ManagementRequest::ListPendingPairingRequests,
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::PendingPairingRequests { items } => items,
        other => panic!("list pending failed: {other:?}"),
    };
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].request_id, req_id);
    assert_eq!(pending[0].peer_display_name, "Pixel 6");

    match host
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: h_tok.to_string(),
                request: ManagementRequest::ApprovePendingPairing {
                    request_id: req_id.clone(),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::PeerPaired(p) => assert_eq!(p.device_id, phone_id.metadata.device_id),
        other => panic!("host 1-click approve failed: {other:?}"),
    }

    // 7. Phone polls status -> Approved -> auto-pins host cert -> full mTLS succeeds!
    match phone
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: p_tok.to_string(),
                request: ManagementRequest::PollOutboundPairingV2 {
                    endpoint_addr: host_addr.to_string(),
                    expected_fingerprint_blake3: host_fp,
                    request_id: req_id,
                    peer_device_id: host_id.metadata.device_id.clone(),
                    peer_display_name: "Ubuntu Desktop".to_string(),
                    peer_cert_pem: host_cert_pem,
                    auto_trust_on_approved: true,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::OutboundPairingStatus {
            pairing_status,
            paired_peer,
            ..
        } => {
            assert_eq!(pairing_status, PendingPairingStatus::Approved);
            assert!(paired_peer.is_some());
        }
        other => panic!("poll failed: {other:?}"),
    }

    // Full mTLS QueryPeerCapabilities works immediately!
    match phone
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: p_tok.to_string(),
                request: ManagementRequest::QueryPeerCapabilities {
                    peer_device_id: host_id.metadata.device_id.clone(),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::PeerCapabilities {
            target_device_id, ..
        } => assert_eq!(target_device_id, host_id.metadata.device_id),
        other => panic!("mTLS after v2 QR pairing failed: {other:?}"),
    }

    // 8. LAN Discovery 6-digit SAS pairing (Linux2 -> Host without camera or QR!)
    let (sas_req_id, sas_on_l2, l2_host_cert, l2_host_fp) = match linux2
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: l_tok.to_string(),
                request: ManagementRequest::InitiateSasPairingV2 {
                    endpoint_addr: host_addr.to_string(),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::OutboundPairingInitiated {
            request_id,
            sas_code,
            peer_cert_pem,
            peer_cert_fingerprint_blake3,
            ..
        } => (request_id, sas_code, peer_cert_pem, peer_cert_fingerprint_blake3),
        other => panic!("SAS pairing init failed: {other:?}"),
    };

    let host_pending_sas = match host
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: h_tok.to_string(),
                request: ManagementRequest::ListPendingPairingRequests,
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::PendingPairingRequests { items } => items,
        other => panic!("list pending SAS failed: {other:?}"),
    };
    assert_eq!(host_pending_sas.len(), 1);
    assert_eq!(host_pending_sas[0].sas_code, sas_on_l2);
    assert_eq!(host_pending_sas[0].peer_device_id, l2_id.metadata.device_id);

    // Host clicks "Codes Match - Trust", Linux2 polls & trusts -> mTLS works!
    let _ = host
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: h_tok.to_string(),
                request: ManagementRequest::ApprovePendingPairing {
                    request_id: sas_req_id.clone(),
                },
            },
            &cancel,
        )
        .await;
    match linux2
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: l_tok.to_string(),
                request: ManagementRequest::PollOutboundPairingV2 {
                    endpoint_addr: host_addr.to_string(),
                    expected_fingerprint_blake3: l2_host_fp,
                    request_id: sas_req_id,
                    peer_device_id: host_id.metadata.device_id.clone(),
                    peer_display_name: "Ubuntu Desktop".to_string(),
                    peer_cert_pem: l2_host_cert,
                    auto_trust_on_approved: true,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::OutboundPairingStatus {
            pairing_status,
            paired_peer,
            ..
        } => {
            assert_eq!(pairing_status, PendingPairingStatus::Approved);
            assert!(paired_peer.is_some());
        }
        other => panic!("SAS poll failed: {other:?}"),
    }

    match linux2
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: l_tok.to_string(),
                request: ManagementRequest::QueryPeerCapabilities {
                    peer_device_id: host_id.metadata.device_id,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::PeerCapabilities { .. } => {}
        other => panic!("mTLS after LAN SAS pairing failed: {other:?}"),
    }

    cancel.cancel();
}

#[tokio::test]
async fn wave2_cancellation_flag_immediate_wakeup_without_polling() {
    use std::time::{Duration, Instant};

    // 1. Pre-cancelled flag resolves immediately without blocking.
    let pre = CancellationFlag::new();
    pre.cancel();
    let t0 = Instant::now();
    tokio::time::timeout(Duration::from_millis(50), pre.cancelled())
        .await
        .expect("pre-cancelled flag must resolve immediately");
    assert!(t0.elapsed() < Duration::from_millis(25));

    // 2. Multiple concurrent waiters wake immediately on cancel() with no polling delay.
    let flag = CancellationFlag::new();
    let mut handles = Vec::new();
    for _ in 0..4 {
        let f = flag.clone();
        handles.push(tokio::spawn(async move {
            f.cancelled().await;
        }));
    }
    tokio::task::yield_now().await;
    let t1 = Instant::now();
    flag.cancel();
    for h in handles {
        tokio::time::timeout(Duration::from_millis(100), h)
            .await
            .expect("waiter must wake immediately")
            .unwrap();
    }
    assert!(
        t1.elapsed() < Duration::from_millis(40),
        "wakeup took {:?}, expected immediate notify",
        t1.elapsed()
    );

    // 3. PeerTargetServer and LoopbackManagementServer exit immediately on cancel().
    let dir = TempDir::new().unwrap();
    let store = PersistenceStore::open(&dir.path().join("node.db")).await.unwrap();
    let agent = OrcsyncAgent::initialize(
        store.clone(),
        Arc::new(FileCredentialStore::new(dir.path().join("creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            dir.path().join("archive"),
        )),
        dir.path().join("spool"),
        None,
        "Cancel Test Node",
    )
    .await
    .unwrap();
    let id = agent.current_identity().await;
    let srv_cancel = CancellationFlag::new();
    let peer_srv = PeerTargetServer::new(
        id.metadata.device_id.clone(),
        store,
        agent.identity_manager().clone(),
        agent.archive_manager().clone(),
        ReceivingCapabilityManifest::default(),
        1024 * 1024,
    );
    let (_, peer_handle) = peer_srv
        .spawn_listener(&id, "127.0.0.1:0".parse().unwrap(), srv_cancel.clone())
        .await
        .unwrap();
    let ipc_srv = LoopbackManagementServer::new(agent.clone());
    let (_, ipc_handle) = ipc_srv
        .spawn_loopback("127.0.0.1:0".parse().unwrap(), srv_cancel.clone())
        .await
        .unwrap();

    tokio::task::yield_now().await;
    let t2 = Instant::now();
    srv_cancel.cancel();
    tokio::time::timeout(Duration::from_millis(100), peer_handle)
        .await
        .expect("PeerTargetServer must stop immediately")
        .unwrap();
    tokio::time::timeout(Duration::from_millis(100), ipc_handle)
        .await
        .expect("LoopbackManagementServer must stop immediately")
        .unwrap();
    assert!(
        t2.elapsed() < Duration::from_millis(40),
        "servers took {:?} to shut down",
        t2.elapsed()
    );
}

#[tokio::test]
async fn wave2_remote_ingestion_skips_connect_when_zero_pending() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let dir = TempDir::new().unwrap();
    let src_dir = dir.path().join("src_files");
    tokio::fs::create_dir_all(&src_dir).await.unwrap();

    let src_store = PersistenceStore::open(&dir.path().join("src.db")).await.unwrap();
    let tgt_store = PersistenceStore::open(&dir.path().join("tgt.db")).await.unwrap();
    let src_agent = OrcsyncAgent::initialize(
        src_store.clone(),
        Arc::new(FileCredentialStore::new(dir.path().join("src_creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            dir.path().join("src_archive"),
        )),
        dir.path().join("src_spool"),
        None,
        "Source Phone",
    )
    .await
    .unwrap();
    let tgt_agent = OrcsyncAgent::initialize(
        tgt_store.clone(),
        Arc::new(FileCredentialStore::new(dir.path().join("tgt_creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            dir.path().join("tgt_archive"),
        )),
        dir.path().join("tgt_spool"),
        None,
        "Target Laptop",
    )
    .await
    .unwrap();

    let src_tok = "orc_w2_empty_src";
    let tgt_tok = "orc_w2_empty_tgt";
    src_agent.create_management_token("s", src_tok, &["*".to_string()]).await.unwrap();
    tgt_agent.create_management_token("t", tgt_tok, &["*".to_string()]).await.unwrap();

    // Bind a spy TCP listener that counts any incoming connections.
    let spy_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let spy_addr = spy_listener.local_addr().unwrap();
    let accepted = Arc::new(AtomicUsize::new(0));
    let accepted_clone = Arc::clone(&accepted);
    let spy_task = tokio::spawn(async move {
        while let Ok((_sock, _)) = spy_listener.accept().await {
            accepted_clone.fetch_add(1, Ordering::SeqCst);
        }
    });

    let src_id = src_agent.current_identity().await;
    let tgt_id = tgt_agent.current_identity().await;
    let cancel = CancellationFlag::new();

    // Pair peers (target endpoint points to spy_addr)
    let tgt_offer = tgt_agent
        .identity_manager()
        .create_pairing_offer(&tgt_id, Some(spy_addr.to_string()));
    src_agent
        .identity_manager()
        .approve_and_pair_peer(&tgt_offer, &tgt_id.metadata.cert_fingerprint_blake3, "test")
        .await
        .unwrap();

    // Register empty source collection & activate a contract directly on source
    let col_id = match src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::RegisterLocalSourceCollection {
                    label: "EmptyFolder".to_string(),
                    path: src_dir.to_string_lossy().to_string(),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::SourceCollectionRegistered(o) => o.collection_id,
        other => panic!("register failed: {other:?}"),
    };

    let cid = ContractId::generate();
    let mid = MappingId::generate();
    let mut target_terms = BTreeMap::new();
    target_terms.insert(
        mid.clone(),
        TargetMappingTerms {
            mapping_id: mid.clone(),
            routing_rule: None,
            naming_policy: TargetNamingPolicy::default(),
            required_guarantees: BTreeSet::from([
                DurabilityGuarantee::AtomicVisibility,
                DurabilityGuarantee::PowerLossDurable,
            ]),
            max_accepted_file_bytes: None,
        },
    );
    let doc = ContractDocument {
        schema_version: orcsync_core::contracts::CURRENT_CONTRACT_SCHEMA_VERSION,
        protocol_version: orcsync_core::contracts::CURRENT_PROTOCOL_VERSION,
        contract_id: cid.clone(),
        revision: 1,
        source_device_id: src_id.metadata.device_id.clone(),
        target_device_id: tgt_id.metadata.device_id.clone(),
        expires_at: None,
        source_mappings: vec![SourceMappingOffer {
            mapping_id: mid.clone(),
            label: "EmptyFolder".to_string(),
            selection_start_mode: SelectionStartMode::IncludeExisting,
            rename_policy: RenameHandlingPolicy::CreateNewEntry,
            include_extensions: vec![],
            max_file_bytes: None,
            offered_metadata_fields: vec!["fs.mtime".to_string()],
        }],
        target_terms,
    };
    let digest = doc.canonical_digest().unwrap();
    src_store
        .bind_contract_mapping_local(&cid, &mid, Some(&col_id), None)
        .await
        .unwrap();
    src_store
        .upsert_contract_revision(&orcsync_core::persistence::StoredContractRevision {
            contract_id: cid.clone(),
            revision: 1,
            source_device_id: src_id.metadata.device_id.clone(),
            target_device_id: tgt_id.metadata.device_id.clone(),
            document_json: doc.canonical_json().unwrap(),
            document_digest: digest,
            state: ContractState::Active,
            source_approved_at: Some(chrono::Utc::now()),
            target_approved_at: Some(chrono::Utc::now()),
            source_confirmed_at: Some(chrono::Utc::now()),
            activated_at_seq_no: 0,
            updated_at: chrono::Utc::now(),
            local_alias: None,
        })
        .await
        .unwrap();

    // 1. Running against spy_addr with 0 pending deliveries must NOT open a TCP socket!
    let summary = src_agent
        .transfer_engine()
        .run_remote_mtls_ingestion(
            src_agent.identity_manager(),
            &src_id,
            spy_addr,
            &cid,
            1,
            &cancel,
        )
        .await
        .expect("empty remote ingestion must succeed without connecting");
    assert_eq!(summary.deliveries_planned, 0);
    assert_eq!(summary.deliveries_committed, 0);
    assert_eq!(summary.bytes_sent_in_session, 0);

    tokio::time::sleep(std::time::Duration::from_millis(30)).await;
    assert_eq!(
        accepted.load(Ordering::SeqCst),
        0,
        "must not open any TCP socket when 0 deliveries are pending"
    );

    // 2. Also succeeds cleanly even against an unreachable closed port (127.0.0.1:1)
    let unreachable: SocketAddr = "127.0.0.1:1".parse().unwrap();
    let summary2 = src_agent
        .transfer_engine()
        .run_remote_mtls_ingestion(
            src_agent.identity_manager(),
            &src_id,
            unreachable,
            &cid,
            1,
            &cancel,
        )
        .await
        .expect("empty remote ingestion must succeed even with unreachable target");
    assert_eq!(summary2.bytes_sent_in_session, 0);

    spy_task.abort();
}

#[tokio::test]
async fn wave2_cancel_active_transfers_and_bounded_connect_timeout() {
    use std::time::{Duration, Instant};

    // Verify wire JSON contract for CancelActiveTransfers / ActiveTransfersCancelled
    let req_json = serde_json::to_value(&ManagementRequest::CancelActiveTransfers).unwrap();
    assert_eq!(req_json, serde_json::json!({ "cmd": "cancel_active_transfers" }));
    let resp_json = serde_json::to_value(&ManagementResponse::ActiveTransfersCancelled {
        cancelled_count: 2,
    })
    .unwrap();
    assert_eq!(
        resp_json,
        serde_json::json!({ "status": "active_transfers_cancelled", "cancelled_count": 2 })
    );

    let dir = TempDir::new().unwrap();
    let src_dir = dir.path().join("src_files");
    tokio::fs::create_dir_all(&src_dir).await.unwrap();
    tokio::fs::write(src_dir.join("shot.jpg"), b"payload-bytes").await.unwrap();

    let src_store = PersistenceStore::open(&dir.path().join("src.db")).await.unwrap();
    let tgt_store = PersistenceStore::open(&dir.path().join("tgt.db")).await.unwrap();
    let src_agent = OrcsyncAgent::initialize(
        src_store.clone(),
        Arc::new(FileCredentialStore::new(dir.path().join("src_creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            dir.path().join("src_archive"),
        )),
        dir.path().join("src_spool"),
        None,
        "Android Phone",
    )
    .await
    .unwrap();
    let tgt_agent = OrcsyncAgent::initialize(
        tgt_store,
        Arc::new(FileCredentialStore::new(dir.path().join("tgt_creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            dir.path().join("tgt_archive"),
        )),
        dir.path().join("tgt_spool"),
        None,
        "Laptop",
    )
    .await
    .unwrap();

    let src_tok = "orc_w2_cancel_src";
    src_agent.create_management_token("s", src_tok, &["*".to_string()]).await.unwrap();

    let src_id = src_agent.current_identity().await;
    let tgt_id = tgt_agent.current_identity().await;
    let cancel = CancellationFlag::new();

    // Calling CancelActiveTransfers when idle returns 0
    match src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::CancelActiveTransfers,
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ActiveTransfersCancelled { cancelled_count } => {
            assert_eq!(cancelled_count, 0);
        }
        other => panic!("expected ActiveTransfersCancelled(0), got {other:?}"),
    }

    // Bind a stalled TCP server that accepts connections but NEVER responds to TLS ClientHello
    let stalled_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let stalled_addr = stalled_listener.local_addr().unwrap();
    let (accepted_tx, mut accepted_rx) = tokio::sync::mpsc::channel::<()>(4);
    let stalled_task = tokio::spawn(async move {
        let mut held_sockets = Vec::new();
        while let Ok((sock, _)) = stalled_listener.accept().await {
            let _ = accepted_tx.send(()).await;
            held_sockets.push(sock);
        }
    });

    let tgt_offer = tgt_agent
        .identity_manager()
        .create_pairing_offer(&tgt_id, Some(stalled_addr.to_string()));
    src_agent
        .identity_manager()
        .approve_and_pair_peer(&tgt_offer, &tgt_id.metadata.cert_fingerprint_blake3, "test")
        .await
        .unwrap();

    let col_id = match src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::RegisterLocalSourceCollection {
                    label: "Screenshots".to_string(),
                    path: src_dir.to_string_lossy().to_string(),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::SourceCollectionRegistered(o) => o.collection_id,
        other => panic!("register failed: {other:?}"),
    };
    let _ = src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::RunScanAndCapture {
                    collection_id: col_id.clone(),
                    options: ScanAndCaptureOptions::default(),
                },
            },
            &cancel,
        )
        .await;

    let cid = ContractId::generate();
    let mid = MappingId::generate();
    let mut target_terms = BTreeMap::new();
    target_terms.insert(
        mid.clone(),
        TargetMappingTerms {
            mapping_id: mid.clone(),
            routing_rule: None,
            naming_policy: TargetNamingPolicy::default(),
            required_guarantees: BTreeSet::from([
                DurabilityGuarantee::AtomicVisibility,
                DurabilityGuarantee::PowerLossDurable,
            ]),
            max_accepted_file_bytes: None,
        },
    );
    let doc = ContractDocument {
        schema_version: orcsync_core::contracts::CURRENT_CONTRACT_SCHEMA_VERSION,
        protocol_version: orcsync_core::contracts::CURRENT_PROTOCOL_VERSION,
        contract_id: cid.clone(),
        revision: 1,
        source_device_id: src_id.metadata.device_id.clone(),
        target_device_id: tgt_id.metadata.device_id.clone(),
        expires_at: None,
        source_mappings: vec![SourceMappingOffer {
            mapping_id: mid.clone(),
            label: "Screenshots".to_string(),
            selection_start_mode: SelectionStartMode::IncludeExisting,
            rename_policy: RenameHandlingPolicy::CreateNewEntry,
            include_extensions: vec![],
            max_file_bytes: None,
            offered_metadata_fields: vec!["fs.mtime".to_string()],
        }],
        target_terms,
    };
    let digest = doc.canonical_digest().unwrap();
    src_store
        .bind_contract_mapping_local(&cid, &mid, Some(&col_id), None)
        .await
        .unwrap();
    src_store
        .upsert_contract_revision(&orcsync_core::persistence::StoredContractRevision {
            contract_id: cid.clone(),
            revision: 1,
            source_device_id: src_id.metadata.device_id.clone(),
            target_device_id: tgt_id.metadata.device_id.clone(),
            document_json: doc.canonical_json().unwrap(),
            document_digest: digest,
            state: ContractState::Active,
            source_approved_at: Some(chrono::Utc::now()),
            target_approved_at: Some(chrono::Utc::now()),
            source_confirmed_at: Some(chrono::Utc::now()),
            activated_at_seq_no: 0,
            updated_at: chrono::Utc::now(),
            local_alias: None,
        })
        .await
        .unwrap();

    // Part A: Start RunRemoteIngestion against stalled peer, then cancel via CancelActiveTransfers
    let agent_bg = src_agent.clone();
    let cid_bg = cid.clone();
    let cancel_bg = cancel.clone();
    let transfer_task = tokio::spawn(async move {
        agent_bg
            .execute_authenticated(
                AuthenticatedManagementEnvelope {
                    auth_token: src_tok.to_string(),
                    request: ManagementRequest::RunRemoteIngestion {
                        target_addr: stalled_addr.to_string(),
                        contract_id: cid_bg,
                        revision: 1,
                    },
                },
                &cancel_bg,
            )
            .await
    });

    // Wait until the TCP socket was accepted (now blocked inside TLS handshake)
    tokio::time::timeout(Duration::from_secs(2), accepted_rx.recv())
        .await
        .expect("expected stalled listener to accept connect")
        .unwrap();

    let cancel_started = Instant::now();
    match src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::CancelActiveTransfers,
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ActiveTransfersCancelled { cancelled_count } => {
            assert_eq!(cancelled_count, 1);
        }
        other => panic!("expected ActiveTransfersCancelled(1), got {other:?}"),
    }

    let transfer_resp = tokio::time::timeout(Duration::from_millis(500), transfer_task)
        .await
        .expect("stalled transfer must abort promptly on CancelActiveTransfers")
        .unwrap();
    match transfer_resp {
        ManagementResponse::Error(err) => assert_eq!(err.code, ErrorCode::Cancelled),
        other => panic!("expected Cancelled error, got {other:?}"),
    }
    assert!(cancel_started.elapsed() < Duration::from_millis(500));

    // RAII guard must have cleaned up the active transfer cancel entry
    match src_agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: src_tok.to_string(),
                request: ManagementRequest::CancelActiveTransfers,
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ActiveTransfersCancelled { cancelled_count } => {
            assert_eq!(cancelled_count, 0);
        }
        other => panic!("expected ActiveTransfersCancelled(0) after cleanup, got {other:?}"),
    }

    // Part B: Without cancellation, stalled TLS handshake hits bounded REMOTE_CONNECT_TIMEOUT (~5s)
    // AND control-plane send_peer_request hits bounded 3s timeout.
    let cp_start = Instant::now();
    let cp_err = src_agent
        .transfer_engine()
        .send_peer_request(
            src_agent.identity_manager(),
            &src_id,
            &tgt_id.metadata.device_id,
            stalled_addr,
            &orcsync_core::protocol::PeerRequest::GetCapabilities,
        )
        .await
        .unwrap_err();
    assert_eq!(cp_err.code, ErrorCode::PeerUnavailable);
    assert!(
        cp_start.elapsed() < Duration::from_secs(5),
        "control-plane request took {:?}, expected ~3s timeout",
        cp_start.elapsed()
    );

    let connect_start = Instant::now();
    let connect_err = src_agent
        .transfer_engine()
        .run_remote_mtls_ingestion(
            src_agent.identity_manager(),
            &src_id,
            stalled_addr,
            &cid,
            1,
            &cancel,
        )
        .await
        .unwrap_err();
    assert_eq!(connect_err.code, ErrorCode::PeerUnavailable);
    assert!(
        connect_start.elapsed() < Duration::from_secs(8),
        "remote connect timeout took {:?}, expected ~5s",
        connect_start.elapsed()
    );

    stalled_task.abort();
}

#[test]
fn wave2_ffi_idempotent_init_and_deadlock_free_shutdown() {
    let _guard = FFI_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir1 = TempDir::new().unwrap();
    let dir2 = TempDir::new().unwrap();
    let c_dir1 = CString::new(dir1.path().to_str().unwrap()).unwrap();
    // Same canonical directory via trailing `/.`
    let non_canonical = format!("{}/.", dir1.path().to_str().unwrap());
    let c_dir1_alias = CString::new(non_canonical).unwrap();
    let c_dir2 = CString::new(dir2.path().to_str().unwrap()).unwrap();
    let c_name = CString::new("Android Idempotent Test").unwrap();
    let c_bind = CString::new("127.0.0.1:0").unwrap();

    unsafe {
        // Ensure clean slate
        orcsync_core_shutdown();

        // First init
        let p1 = orcsync_core_init_android(
            c_dir1.as_ptr(),
            c_name.as_ptr(),
            c_bind.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
        );
        let j1: serde_json::Value =
            serde_json::from_str(CStr::from_ptr(p1).to_str().unwrap()).unwrap();
        orcsync_core_free_string(p1);
        assert_eq!(j1["ok"], true);

        // Second init for same canonical data_dir reuses existing node, token, and peer_addr
        let p2 = orcsync_core_init_android(
            c_dir1_alias.as_ptr(),
            c_name.as_ptr(),
            c_bind.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
        );
        let j2: serde_json::Value =
            serde_json::from_str(CStr::from_ptr(p2).to_str().unwrap()).unwrap();
        orcsync_core_free_string(p2);
        assert_eq!(j2["ok"], true);
        assert_eq!(j1["auth_token"], j2["auth_token"]);
        assert_eq!(j1["peer_addr"], j2["peer_addr"]);
        assert_eq!(j1["device_id"], j2["device_id"]);

        // Execute CancelActiveTransfers through FFI JSON bridge
        let env = serde_json::json!({
            "auth_token": j1["auth_token"],
            "request": { "cmd": "cancel_active_transfers" }
        })
        .to_string();
        let c_env = CString::new(env).unwrap();
        let rp = orcsync_core_execute_json(c_env.as_ptr());
        let rj: serde_json::Value =
            serde_json::from_str(CStr::from_ptr(rp).to_str().unwrap()).unwrap();
        orcsync_core_free_string(rp);
        assert_eq!(rj["status"], "active_transfers_cancelled");
        assert_eq!(rj["cancelled_count"], 0);

        // Switching to a different data_dir cleanly replaces previous state without deadlock
        let p3 = orcsync_core_init(c_dir2.as_ptr(), c_name.as_ptr(), c_bind.as_ptr());
        let j3: serde_json::Value =
            serde_json::from_str(CStr::from_ptr(p3).to_str().unwrap()).unwrap();
        orcsync_core_free_string(p3);
        assert_eq!(j3["ok"], true);
        assert_ne!(j3["auth_token"], j1["auth_token"]);

        // Shutdown releases state outside lock cleanly (idempotent on repeated call too)
        orcsync_core_shutdown();
        orcsync_core_shutdown();
    }
}

#[tokio::test]
async fn wave2_target_reapproval_persists_local_policy_clear_dest_and_delete_cleanup() {
    let dir = TempDir::new().unwrap();
    let dest_shared = dir.path().join("Shared");
    let dest_screens = dir.path().join("Pictures/Screenshots");
    let default_archive = dir.path().join("default_archive");
    tokio::fs::create_dir_all(&dest_shared).await.unwrap();
    tokio::fs::create_dir_all(&dest_screens).await.unwrap();
    tokio::fs::create_dir_all(&default_archive).await.unwrap();

    let store = PersistenceStore::open(&dir.path().join("tgt.db")).await.unwrap();
    let agent = OrcsyncAgent::initialize(
        store.clone(),
        Arc::new(FileCredentialStore::new(dir.path().join("creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            &default_archive,
        )),
        dir.path().join("spool"),
        None,
        "Linux Receiver",
    )
    .await
    .unwrap();
    let tok = "orc_w2_b6_tok";
    agent.create_management_token("t", tok, &["*".to_string()]).await.unwrap();
    let tgt_id = agent.current_identity().await;
    let src_dev = orcsync_core::domain::DeviceId::generate();
    let cancel = CancellationFlag::new();

    let cid = ContractId::generate();
    let mid = MappingId::generate();
    let proposal = ContractDocument {
        schema_version: orcsync_core::contracts::CURRENT_CONTRACT_SCHEMA_VERSION,
        protocol_version: orcsync_core::contracts::CURRENT_PROTOCOL_VERSION,
        contract_id: cid.clone(),
        revision: 1,
        source_device_id: src_dev,
        target_device_id: tgt_id.metadata.device_id.clone(),
        expires_at: Some(chrono::Utc::now() + chrono::Duration::days(7)),
        source_mappings: vec![SourceMappingOffer {
            mapping_id: mid.clone(),
            label: "Screenshots".to_string(),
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
            required_guarantees: BTreeSet::from([
                DurabilityGuarantee::AtomicVisibility,
                DurabilityGuarantee::PowerLossDurable,
            ]),
            max_accepted_file_bytes: None,
        },
    );

    // 1. First approval (source offline -> TargetApproved) with Shared + Keep Folders
    let mut eps1 = BTreeMap::new();
    eps1.insert(mid.clone(), dest_shared.to_string_lossy().to_string());
    let mut rules1 = BTreeMap::new();
    rules1.insert(
        mid.clone(),
        RoutingRule {
            template: "{rel_dir}/{filename}".to_string(),
            ..RoutingRule::default()
        },
    );
    let rev1 = match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::TargetApproveContract {
                    proposal: proposal.clone(),
                    target_terms: terms.clone(),
                    local_target_endpoints: eps1,
                    local_routing_rules: rules1,
                    preset_id: Some("preset_keep_folders".to_string()),
                    share_layout_preview_with_sender: false,
                    collision_policy: None,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ContractRevision(s) => s,
        other => panic!("first approve failed: {other:?}"),
    };
    assert_eq!(rev1.state, ContractState::TargetApproved);

    // 2. Re-approve SAME (contract_id, revision) with identical bilateral digest but updated
    // private local destination & routing rule -> MUST NOT silently drop!
    let mut eps2 = BTreeMap::new();
    eps2.insert(mid.clone(), dest_screens.to_string_lossy().to_string());
    let mut rules2 = BTreeMap::new();
    rules2.insert(
        mid.clone(),
        RoutingRule {
            template: "{yyyy}/{yyyy}-{mm}/{filename}".to_string(),
            ..RoutingRule::default()
        },
    );
    let rev2 = match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::TargetApproveContract {
                    proposal,
                    target_terms: terms,
                    local_target_endpoints: eps2,
                    local_routing_rules: rules2,
                    preset_id: Some("preset_by_date".to_string()),
                    share_layout_preview_with_sender: true,
                    collision_policy: None,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ContractRevision(s) => s,
        other => panic!("re-approve failed: {other:?}"),
    };
    assert_eq!(rev2.document_digest, rev1.document_digest);

    match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::GetContractBindings {
                    contract_id: cid.clone(),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ContractBindings {
            target_endpoints, ..
        } => {
            assert_eq!(
                target_endpoints.get(&mid).map(String::as_str),
                Some(dest_screens.to_string_lossy().as_ref())
            );
        }
        other => panic!("unexpected bindings resp: {other:?}"),
    }

    match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::GetContractLocalPolicy {
                    contract_id: cid.clone(),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ContractLocalPolicy {
            destination_root,
            policies,
            ..
        } => {
            assert_eq!(
                destination_root.as_deref(),
                Some(dest_screens.to_string_lossy().as_ref())
            );
            assert_eq!(policies.len(), 1);
            assert_eq!(policies[0].routing_rule.template, "{yyyy}/{yyyy}-{mm}/{filename}");
            assert_eq!(policies[0].preset_id.as_deref(), Some("preset_by_date"));
            assert!(policies[0].share_layout_preview_with_sender);
        }
        other => panic!("unexpected local policy resp: {other:?}"),
    }

    // 3. UpdateContractLocalPolicy with destination_root: None leaves custom destination unchanged
    match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::UpdateContractLocalPolicy {
                    contract_id: cid.clone(),
                    destination_root: None,
                    preset_id: None,
                    routing_rule: Some(RoutingRule {
                        template: "{category}/{filename}".to_string(),
                        ..RoutingRule::default()
                    }),
                    share_layout_preview_with_sender: None,
                    collision_policy: None,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ContractLocalPolicy {
            destination_root,
            policies,
            ..
        } => {
            assert_eq!(
                destination_root.as_deref(),
                Some(dest_screens.to_string_lossy().as_ref())
            );
            assert_eq!(policies[0].routing_rule.template, "{category}/{filename}");
        }
        other => panic!("unexpected update(None) resp: {other:?}"),
    }

    // 4. UpdateContractLocalPolicy with destination_root: Some("") clears custom destination override
    match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::UpdateContractLocalPolicy {
                    contract_id: cid.clone(),
                    destination_root: Some("   ".to_string()),
                    preset_id: None,
                    routing_rule: None,
                    share_layout_preview_with_sender: None,
                    collision_policy: None,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ContractLocalPolicy {
            destination_root, ..
        } => {
            assert_eq!(destination_root, None);
        }
        other => panic!("unexpected update(empty) resp: {other:?}"),
    }
    match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::GetContractBindings {
                    contract_id: cid.clone(),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ContractBindings {
            target_endpoints, ..
        } => {
            assert_eq!(
                target_endpoints.get(&mid).map(String::as_str),
                Some("default_archive")
            );
        }
        other => panic!("unexpected bindings after clear: {other:?}"),
    }

    // 5. Revoke & Delete contract -> cleans up BOTH contract_local_bindings AND contract_local_routing_policies
    let _ = agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::RevokeContract {
                    contract_id: cid.clone(),
                    revision: 1,
                },
            },
            &cancel,
        )
        .await;
    match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::DeleteContract {
                    contract_id: cid.clone(),
                    revision: 1,
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::ContractDeleted { .. } => {}
        other => panic!("delete contract failed: {other:?}"),
    }
    assert!(
        store
            .list_contract_local_bindings(&cid)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        store
            .list_contract_local_routing_policies(&cid)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn wave2_list_source_collections_sql_counts_and_caches() {
    let dir = TempDir::new().unwrap();
    let folder = dir.path().join("photos");
    tokio::fs::create_dir_all(&folder).await.unwrap();
    tokio::fs::write(folder.join("a.jpg"), b"file-a").await.unwrap();
    tokio::fs::write(folder.join("b.jpg"), b"file-b").await.unwrap();
    tokio::fs::write(folder.join("c.jpg"), b"file-c").await.unwrap();

    let store = PersistenceStore::open(&dir.path().join("node.db")).await.unwrap();
    let agent = OrcsyncAgent::initialize(
        store.clone(),
        Arc::new(FileCredentialStore::new(dir.path().join("creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            dir.path().join("archive"),
        )),
        dir.path().join("spool"),
        None,
        "Count & Cache Node",
    )
    .await
    .unwrap();

    let admin_tok = "orc_w2_admin_tok";
    let read_tok = "orc_w2_read_tok";
    agent
        .create_management_token("admin", admin_tok, &["*".to_string()])
        .await
        .unwrap();
    let read_tok_id = agent
        .create_management_token("reader", read_tok, &["read".to_string()])
        .await
        .unwrap();
    let cancel = CancellationFlag::new();

    // Register & scan 3 files
    let col_id = match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: admin_tok.to_string(),
                request: ManagementRequest::RegisterLocalSourceCollection {
                    label: "Photos".to_string(),
                    path: folder.to_string_lossy().to_string(),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::SourceCollectionRegistered(o) => o.collection_id,
        other => panic!("register failed: {other:?}"),
    };
    let _ = agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: admin_tok.to_string(),
                request: ManagementRequest::RunScanAndCapture {
                    collection_id: col_id.clone(),
                    options: ScanAndCaptureOptions::default(),
                },
            },
            &cancel,
        )
        .await;

    // SQL COUNT(*) in ListSourceCollections reports 3 files, 3 versions (via cached read token)
    match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: read_tok.to_string(),
                request: ManagementRequest::ListSourceCollections,
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::SourceCollections { items } => {
            assert_eq!(items.len(), 1);
            assert_eq!(items[0].indexed_files_count, 3);
            assert_eq!(items[0].captured_versions_count, 3);
        }
        other => panic!("list collections failed: {other:?}"),
    }

    // Add 2 more files & modify 1 existing file -> 5 indexed files, 6 captured versions
    tokio::fs::write(folder.join("d.jpg"), b"file-d").await.unwrap();
    tokio::fs::write(folder.join("e.jpg"), b"file-e").await.unwrap();
    tokio::fs::write(folder.join("a.jpg"), b"file-a-modified-v2").await.unwrap();
    let _ = agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: admin_tok.to_string(),
                request: ManagementRequest::RunScanAndCapture {
                    collection_id: col_id.clone(),
                    options: ScanAndCaptureOptions::default(),
                },
            },
            &cancel,
        )
        .await;

    let exact_files_len = store.list_indexed_files(&col_id).await.unwrap().len();
    let exact_versions_len = store
        .list_captured_versions_for_collection(&col_id)
        .await
        .unwrap()
        .len();
    match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: read_tok.to_string(),
                request: ManagementRequest::ListSourceCollections,
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::SourceCollections { items } => {
            assert_eq!(items[0].indexed_files_count, 5);
            assert_eq!(items[0].captured_versions_count, 6);
            assert_eq!(items[0].indexed_files_count, exact_files_len);
            assert_eq!(items[0].captured_versions_count, exact_versions_len);
        }
        other => panic!("list collections 2 failed: {other:?}"),
    }

    // Cached read-only token still enforces scopes & immediately invalidates on RevokeManagementToken
    match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: read_tok.to_string(),
                request: ManagementRequest::CancelActiveTransfers,
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::Error(e) => assert_eq!(e.code, ErrorCode::Unauthorized),
        other => panic!("read token must not execute write command: {other:?}"),
    }
    let _ = agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: admin_tok.to_string(),
                request: ManagementRequest::RevokeManagementToken {
                    token_id: read_tok_id,
                },
            },
            &cancel,
        )
        .await;
    match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: read_tok.to_string(),
                request: ManagementRequest::ListSourceCollections,
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::Error(e) => assert_eq!(e.code, ErrorCode::Unauthorized),
        other => panic!("revoked cached token must be rejected: {other:?}"),
    }

    // Verify rustls::ClientConfig cache hits same Arc and invalidates on rotation / peer revocation
    let peer_store = PersistenceStore::open(&dir.path().join("peer.db")).await.unwrap();
    let peer_agent = OrcsyncAgent::initialize(
        peer_store,
        Arc::new(FileCredentialStore::new(dir.path().join("peer_creds"))),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
            dir.path().join("peer_archive"),
        )),
        dir.path().join("peer_spool"),
        None,
        "Peer",
    )
    .await
    .unwrap();
    let peer_id = peer_agent.current_identity().await;
    let peer_offer = peer_agent
        .identity_manager()
        .create_pairing_offer(&peer_id, Some("127.0.0.1:49210".to_string()));
    agent
        .identity_manager()
        .approve_and_pair_peer(&peer_offer, &peer_id.metadata.cert_fingerprint_blake3, "test")
        .await
        .unwrap();

    let local_id = agent.current_identity().await;
    let cfg1 = agent
        .identity_manager()
        .build_mtls_client_config(&local_id, &peer_id.metadata.device_id)
        .await
        .unwrap();
    let cfg2 = agent
        .identity_manager()
        .build_mtls_client_config(&local_id, &peer_id.metadata.device_id)
        .await
        .unwrap();
    assert!(Arc::ptr_eq(&cfg1, &cfg2), "expected cached ClientConfig Arc reuse");

    let rotated_id = agent
        .identity_manager()
        .rotate_device_credentials()
        .await
        .unwrap();
    let cfg3 = agent
        .identity_manager()
        .build_mtls_client_config(&rotated_id, &peer_id.metadata.device_id)
        .await
        .unwrap();
    assert!(!Arc::ptr_eq(&cfg1, &cfg3), "cert rotation must refresh ClientConfig cache");

    agent
        .identity_manager()
        .revoke_peer_trust(&peer_id.metadata.device_id, "test")
        .await
        .unwrap();
    let revoked_err = agent
        .identity_manager()
        .build_mtls_client_config(&rotated_id, &peer_id.metadata.device_id)
        .await
        .unwrap_err();
    assert_eq!(revoked_err.code, ErrorCode::Revoked);
}

#[tokio::test]
async fn adr0003_default_destination_root_persists_and_applies_to_new_syncs_only() {
    use orcsync_core::contracts::{CURRENT_CONTRACT_SCHEMA_VERSION, CURRENT_PROTOCOL_VERSION};
    use orcsync_core::domain::{DeviceId, TokenId};
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("node.db");
    let creds_dir = dir.path().join("creds");
    let built_in_default = dir.path().join("built_in_archive");
    let custom_default = dir.path().join("custom_default_dest");
    tokio::fs::create_dir_all(&built_in_default).await.unwrap();
    tokio::fs::create_dir_all(&custom_default).await.unwrap();

    let store = PersistenceStore::open(&db_path).await.unwrap();
    let tok = "adr3-p1-token";
    store
        .insert_management_token(
            &TokenId::generate(),
            "admin",
            tok,
            &["*".to_string()],
        )
        .await
        .unwrap();

    let agent = OrcsyncAgent::initialize(
        store.clone(),
        Arc::new(FileCredentialStore::new(&creds_dir)),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(&built_in_default)),
        dir.path().join("spool"),
        None,
        "Desktop Receiver",
    )
    .await
    .unwrap();
    let cancel = CancellationFlag::new();

    // 1. Initially uses built-in default
    match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::GetDefaultDestinationRoot,
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::DefaultDestinationRoot {
            destination_root,
            is_configured,
            is_app_private_fallback,
            ..
        } => {
            assert_eq!(
                destination_root.as_deref(),
                Some(built_in_default.to_string_lossy().as_ref())
            );
            assert!(is_configured);
            assert!(!is_app_private_fallback);
        }
        other => panic!("unexpected get default resp: {other:?}"),
    }

    // 2. Approve Contract A under built-in default + simulate a legacy "default_archive" binding
    let tgt_dev = agent.current_identity().await.metadata.device_id;
    let src_dev = DeviceId::generate();
    let cid_a = ContractId::generate();
    let mid_a = MappingId::generate();
    let prop_a = ContractDocument {
        schema_version: CURRENT_CONTRACT_SCHEMA_VERSION,
        protocol_version: CURRENT_PROTOCOL_VERSION,
        contract_id: cid_a.clone(),
        revision: 1,
        source_device_id: src_dev.clone(),
        target_device_id: tgt_dev.clone(),
        expires_at: None,
        source_mappings: vec![SourceMappingOffer {
            mapping_id: mid_a.clone(),
            label: "Sync A".to_string(),
            selection_start_mode: SelectionStartMode::IncludeExisting,
            rename_policy: RenameHandlingPolicy::CreateNewEntry,
            include_extensions: vec![],
            max_file_bytes: None,
            offered_metadata_fields: vec!["fs.mtime".to_string()],
        }],
        target_terms: BTreeMap::new(),
    };
    let mut terms_a = BTreeMap::new();
    let mut guarantees = BTreeSet::new();
    guarantees.insert(DurabilityGuarantee::AtomicVisibility);
    guarantees.insert(DurabilityGuarantee::PowerLossDurable);
    guarantees.insert(DurabilityGuarantee::ReadBackVerified);
    terms_a.insert(
        mid_a.clone(),
        TargetMappingTerms {
            mapping_id: mid_a.clone(),
            routing_rule: None,
            naming_policy: TargetNamingPolicy::default(),
            max_accepted_file_bytes: None,
            required_guarantees: guarantees.clone(),
        },
    );
    let mut rules_a = BTreeMap::new();
    rules_a.insert(mid_a.clone(), RoutingRule::default());

    assert!(matches!(
        agent
            .execute_authenticated(
                AuthenticatedManagementEnvelope {
                    auth_token: tok.to_string(),
                    request: ManagementRequest::TargetApproveContract {
                        proposal: prop_a,
                        target_terms: terms_a,
                        local_target_endpoints: BTreeMap::new(),
                        local_routing_rules: rules_a,
                        preset_id: None,
                        share_layout_preview_with_sender: false,
                        collision_policy: None,
                    },
                },
                &cancel,
            )
            .await,
        ManagementResponse::ContractRevision(_)
    ));

    // Also simulate a legacy pre-ADR-0003 binding storing literal "default_archive"
    let cid_legacy = ContractId::generate();
    let mid_legacy = MappingId::generate();
    store
        .bind_contract_mapping_local(&cid_legacy, &mid_legacy, None, Some("default_archive"))
        .await
        .unwrap();

    // 3. Change app-wide Default Destination Folder to `custom_default`
    match agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::SetDefaultDestinationRoot {
                    destination_root: custom_default.to_string_lossy().to_string(),
                },
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::DefaultDestinationRoot {
            destination_root,
            is_configured,
            ..
        } => {
            assert_eq!(
                destination_root.as_deref(),
                Some(custom_default.to_string_lossy().as_ref())
            );
            assert!(is_configured);
        }
        other => panic!("unexpected set default resp: {other:?}"),
    }

    // Existing Sync A AND legacy binding MUST stay pinned to `built_in_default` (new syncs only!)
    let (_, ep_a) = store
        .get_contract_mapping_binding(&cid_a, &mid_a)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(ep_a.as_deref(), Some(built_in_default.to_string_lossy().as_ref()));
    let (_, ep_legacy) = store
        .get_contract_mapping_binding(&cid_legacy, &mid_legacy)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        ep_legacy.as_deref(),
        Some(built_in_default.to_string_lossy().as_ref())
    );

    // 4. Approve a NEW Sync B -> MUST default to `custom_default`
    let cid_b = ContractId::generate();
    let mid_b = MappingId::generate();
    let prop_b = ContractDocument {
        schema_version: CURRENT_CONTRACT_SCHEMA_VERSION,
        protocol_version: CURRENT_PROTOCOL_VERSION,
        contract_id: cid_b.clone(),
        revision: 1,
        source_device_id: src_dev,
        target_device_id: tgt_dev,
        expires_at: None,
        source_mappings: vec![SourceMappingOffer {
            mapping_id: mid_b.clone(),
            label: "Sync B".to_string(),
            selection_start_mode: SelectionStartMode::IncludeExisting,
            rename_policy: RenameHandlingPolicy::CreateNewEntry,
            include_extensions: vec![],
            max_file_bytes: None,
            offered_metadata_fields: vec!["fs.mtime".to_string()],
        }],
        target_terms: BTreeMap::new(),
    };
    let mut terms_b = BTreeMap::new();
    terms_b.insert(
        mid_b.clone(),
        TargetMappingTerms {
            mapping_id: mid_b.clone(),
            routing_rule: None,
            naming_policy: TargetNamingPolicy::default(),
            max_accepted_file_bytes: None,
            required_guarantees: guarantees,
        },
    );
    let mut rules_b = BTreeMap::new();
    rules_b.insert(mid_b.clone(), RoutingRule::default());

    assert!(matches!(
        agent
            .execute_authenticated(
                AuthenticatedManagementEnvelope {
                    auth_token: tok.to_string(),
                    request: ManagementRequest::TargetApproveContract {
                        proposal: prop_b,
                        target_terms: terms_b,
                        local_target_endpoints: BTreeMap::new(),
                        local_routing_rules: rules_b,
                        preset_id: None,
                        share_layout_preview_with_sender: false,
                        collision_policy: None,
                    },
                },
                &cancel,
            )
            .await,
        ManagementResponse::ContractRevision(_)
    ));
    let (_, ep_b) = store
        .get_contract_mapping_binding(&cid_b, &mid_b)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(ep_b.as_deref(), Some(custom_default.to_string_lossy().as_ref()));

    // 5. Restart agent -> custom_default persists across restarts and appears in GetDiagnostics
    drop(agent);
    let restarted = OrcsyncAgent::initialize(
        store,
        Arc::new(FileCredentialStore::new(&creds_dir)),
        Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(&built_in_default)),
        dir.path().join("spool"),
        None,
        "Desktop Receiver",
    )
    .await
    .unwrap();
    match restarted
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: tok.to_string(),
                request: ManagementRequest::GetDiagnostics,
            },
            &cancel,
        )
        .await
    {
        ManagementResponse::Diagnostics(diag) => {
            assert_eq!(
                diag.default_destination_root.as_deref(),
                Some(custom_default.to_string_lossy().as_ref())
            );
            assert!(diag.default_destination_is_configured);
            assert!(!diag.default_destination_is_app_private);
        }
        other => panic!("unexpected diag resp: {other:?}"),
    }
}


