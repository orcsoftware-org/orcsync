mod common;

use common::setup_agent;
use orcsync_core::archive::ArchiveManager;
use orcsync_core::contracts::{ContractManager, ContractProposal, CURRENT_PROTOCOL_VERSION};
use orcsync_core::discovery::{
    process_incoming_discovery_datagram_verified, DiscoveryPacket, DiscoveryPacketKind,
    DISCOVERY_PACKET_MAGIC,
};
use orcsync_core::domain::{
    ArchiveEntryId, ContentDigest, ContractId, DeliveryId, DeviceId, ErrorCode,
    RenameHandlingPolicy, SelectionStartMode,
};
use orcsync_core::identity::{
    compute_pairing_v2_proof, PairingOffer, PairingOfferV2, PairingSessionManager,
    PendingPairingMode, PendingPairingRequest, PendingPairingStatus, MAX_PENDING_PAIRING_REQUESTS,
    MAX_QR_FAILED_ATTEMPTS,
};
use orcsync_core::management::{
    AuthenticatedManagementEnvelope, ManagementRequest, ManagementResponse, OrcsyncAgent,
};
use orcsync_core::metadata::extract_metadata_bounded;
use orcsync_core::platform::{
    CancellationFlag, DiscoveryAdapter, LanAndManualDiscoveryAdapter, LocalFilesystemTargetAdapter,
    PeerDiscoveryBeacon, ProviderEntryRef, SourceEntryDescriptor, TargetAdapter,
};
use orcsync_core::protocol::{PeerRequest, PeerResponse};
use orcsync_core::transfer::PeerTargetServer;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;
use tempfile::tempdir;

async fn exec_cmd(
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

#[tokio::test]
async fn d1_rejects_trusted_peer_hijacking_and_contract_id_collision() {
    let dir_host = tempdir().unwrap();
    let dir_legit = tempdir().unwrap();
    let dir_evil = tempdir().unwrap();
    let (host, _, tok_host) = setup_agent(dir_host.path(), "Host").await;
    let (legit, _, _) = setup_agent(dir_legit.path(), "Legit Phone").await;
    let (evil, _, _) = setup_agent(dir_evil.path(), "Evil Device").await;

    let id_host = host.current_identity().await;
    let id_legit = legit.current_identity().await;
    let id_evil = evil.current_identity().await;

    // 1. Pair Legit Phone with Host
    let legit_offer = PairingOffer {
        device_id: id_legit.metadata.device_id.clone(),
        display_name: id_legit.metadata.display_name.clone(),
        cert_pem: id_legit.cert_pem.clone(),
        cert_fingerprint_blake3: id_legit.metadata.cert_fingerprint_blake3.clone(),
        endpoint_addr: Some("127.0.0.1:49401".to_string()),
    };
    assert!(matches!(
        exec_cmd(
            &host,
            &tok_host,
            ManagementRequest::ApprovePeerPairing {
                offer: legit_offer,
                expected_fingerprint_blake3: id_legit.metadata.cert_fingerprint_blake3.clone(),
            },
        )
        .await,
        ManagementResponse::PeerPaired(_)
    ));

    // 2. Attacker attempts to pair claiming Legit's device_id with Evil's cert -> MUST FAIL
    let hijack_offer = PairingOffer {
        device_id: id_legit.metadata.device_id.clone(),
        display_name: "Legit Phone".to_string(),
        cert_pem: id_evil.cert_pem.clone(),
        cert_fingerprint_blake3: id_evil.metadata.cert_fingerprint_blake3.clone(),
        endpoint_addr: Some("127.0.0.1:49999".to_string()),
    };
    match exec_cmd(
        &host,
        &tok_host,
        ManagementRequest::ApprovePeerPairing {
            offer: hijack_offer,
            expected_fingerprint_blake3: id_evil.metadata.cert_fingerprint_blake3.clone(),
        },
    )
    .await
    {
        ManagementResponse::Error(err) => assert_eq!(err.code, ErrorCode::Unauthorized),
        other => panic!("expected Unauthorized on device_id hijacking, got {other:?}"),
    }

    // Legit's original pinned fingerprint MUST remain untouched
    let stored = host
        .store()
        .get_trusted_peer(&id_legit.metadata.device_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        stored.cert_fingerprint_blake3,
        id_legit.metadata.cert_fingerprint_blake3
    );

    // 3. Self-pairing with own device_id MUST FAIL
    let self_offer = PairingOffer {
        device_id: id_host.metadata.device_id.clone(),
        display_name: "Clone".to_string(),
        cert_pem: id_evil.cert_pem.clone(),
        cert_fingerprint_blake3: id_evil.metadata.cert_fingerprint_blake3.clone(),
        endpoint_addr: None,
    };
    match exec_cmd(
        &host,
        &tok_host,
        ManagementRequest::ApprovePeerPairing {
            offer: self_offer,
            expected_fingerprint_blake3: id_evil.metadata.cert_fingerprint_blake3.clone(),
        },
    )
    .await
    {
        ManagementResponse::Error(err) => assert_eq!(err.code, ErrorCode::ValidationError),
        other => panic!("expected ValidationError on self device_id, got {other:?}"),
    }

    // 4. Contract proposal sender immutability: different peer cannot overwrite existing contract_id
    let cm = ContractManager::new(host.store().clone());
    let shared_cid = ContractId::generate();
    let prop_legit = ContractProposal {
        protocol_version: CURRENT_PROTOCOL_VERSION,
        contract_id: shared_cid.clone(),
        source_device_id: id_legit.metadata.device_id.clone(),
        target_device_id: id_host.metadata.device_id.clone(),
        label: "Photos".to_string(),
        selection_start_mode: SelectionStartMode::IncludeExisting,
        rename_policy: RenameHandlingPolicy::CreateNewEntry,
        include_extensions: vec![],
        max_file_bytes: None,
        expires_at: None,
        one_time: false,
        one_time_file_count: None,
        one_time_total_bytes: None,
    };
    cm.record_inbound_proposal(&prop_legit, "legit")
        .await
        .unwrap();

    let mut prop_evil = prop_legit.clone();
    prop_evil.source_device_id = id_evil.metadata.device_id.clone();
    let err = cm
        .record_inbound_proposal(&prop_evil, "evil")
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::Unauthorized);
}

#[tokio::test]
async fn d2_pairing_window_qr_verify_before_consume_and_queue_bounds() {
    let dir_host = tempdir().unwrap();
    let dir_scanner = tempdir().unwrap();
    let dir_other = tempdir().unwrap();
    let (host, _, tok_host) = setup_agent(dir_host.path(), "Host").await;
    let (scanner, _, tok_scanner) = setup_agent(dir_scanner.path(), "Scanner").await;
    let (other, _, _) = setup_agent(dir_other.path(), "Other").await;

    let id_host = host.current_identity().await;
    let id_scanner = scanner.current_identity().await;
    let id_other = other.current_identity().await;

    let cancel = CancellationFlag::new();
    let host_srv = PeerTargetServer::new(
        id_host.metadata.device_id.clone(),
        host.store().clone(),
        host.identity_manager().clone(),
        host.archive_manager().clone(),
        0,
    )
    .with_pairing_sessions(host.pairing_sessions().clone());
    let (host_addr, _srv_handle) = host_srv
        .spawn_listener(&id_host, "127.0.0.1:0".parse().unwrap(), cancel.clone())
        .await
        .unwrap();

    // 1. PairV2SasHello MUST be rejected when Host has NOT opened pairing window
    match exec_cmd(
        &scanner,
        &tok_scanner,
        ManagementRequest::InitiateSasPairingV2 {
            endpoint_addr: host_addr.to_string(),
        },
    )
    .await
    {
        ManagementResponse::Error(err) => assert_eq!(err.code, ErrorCode::Unauthorized),
        other => panic!("expected Unauthorized when pairing window closed, got {other:?}"),
    }

    // 2. Host starts QR session (opens pairing window)
    let offer: PairingOfferV2 = match exec_cmd(
        &host,
        &tok_host,
        ManagementRequest::StartPairingSessionV2 {
            endpoint_addr: Some(host_addr.to_string()),
            ttl_secs: Some(300),
        },
    )
    .await
    {
        ManagementResponse::PairingOfferV2(o) => o,
        other => panic!("expected PairingOfferV2, got {other:?}"),
    };

    // 3. Attacker sends an invalid PairV2Submit proof -> MUST NOT burn legitimate QR session!
    let mut bad_offer = offer.clone();
    bad_offer.pairing_token = "invalid_token_attempt".to_string();
    match exec_cmd(
        &scanner,
        &tok_scanner,
        ManagementRequest::InitiateQrPairingV2 { offer: bad_offer },
    )
    .await
    {
        ManagementResponse::Error(err) => assert_eq!(err.code, ErrorCode::Unauthorized),
        other => panic!("expected Unauthorized on invalid QR proof, got {other:?}"),
    }

    // Legitimate scanner with real QR offer MUST STILL SUCCEED!
    let (req_id, _sas) = match exec_cmd(
        &scanner,
        &tok_scanner,
        ManagementRequest::InitiateQrPairingV2 {
            offer: offer.clone(),
        },
    )
    .await
    {
        ManagementResponse::OutboundPairingInitiated {
            request_id,
            sas_code,
            ..
        } => (request_id, sas_code),
        other => panic!("expected legitimate QR pairing to succeed after bogus attempt, got {other:?}"),
    };

    // 4. Another peer polling scanner's request_id MUST NOT observe scanner's Pending status
    let (poll_resp, _, _) = other
        .transfer_engine()
        .send_pairing_request_with_tls(
            other.identity_manager(),
            &id_other,
            host_addr,
            Some(&id_host.metadata.cert_fingerprint_blake3),
            &PeerRequest::PairV2PollStatus {
                request_id: req_id.clone(),
            },
            Duration::from_secs(5),
        )
        .await
        .unwrap();
    match poll_resp {
        PeerResponse::PairV2Status { status, .. } => {
            assert_eq!(status, PendingPairingStatus::Expired);
        }
        other => panic!("expected PairV2Status Expired for mismatched peer, got {other:?}"),
    }

    // 5. Unit-test QR lockout after MAX_QR_FAILED_ATTEMPTS & pending queue cap at 16
    let mgr = PairingSessionManager::new();
    let unit_offer = mgr.start_qr_session(&id_host, "127.0.0.1:49210".to_string(), 300);
    for _ in 0..MAX_QR_FAILED_ATTEMPTS {
        assert!(mgr
            .consume_and_verify_qr_token(
                &id_host.metadata.cert_fingerprint_blake3,
                &id_scanner.metadata.cert_fingerprint_blake3,
                &"0".repeat(64),
            )
            .is_err());
    }
    // After MAX_QR_FAILED_ATTEMPTS failures, even the valid proof is now locked out
    let real_proof = compute_pairing_v2_proof(
        &unit_offer.pairing_token,
        &id_host.metadata.cert_fingerprint_blake3,
        &id_scanner.metadata.cert_fingerprint_blake3,
    );
    assert!(mgr
        .consume_and_verify_qr_token(
            &id_host.metadata.cert_fingerprint_blake3,
            &id_scanner.metadata.cert_fingerprint_blake3,
            &real_proof,
        )
        .is_err());

    let now = chrono::Utc::now();
    for i in 0..MAX_PENDING_PAIRING_REQUESTS {
        mgr.register_pending_request(PendingPairingRequest {
            request_id: format!("req_{i}"),
            mode: PendingPairingMode::LanSas,
            peer_device_id: DeviceId::generate(),
            peer_display_name: format!("Peer {i}"),
            peer_cert_pem: id_scanner.cert_pem.clone(),
            peer_cert_fingerprint_blake3: format!("{i:064x}"),
            peer_endpoint_addr: None,
            sas_code: "123 • 456".to_string(),
            status: PendingPairingStatus::Pending,
            created_at: now,
            expires_at: now + chrono::Duration::seconds(120),
        })
        .unwrap();
    }
    // 17th distinct peer MUST be rejected
    let overflow_res = mgr.register_pending_request(PendingPairingRequest {
        request_id: "req_overflow".to_string(),
        mode: PendingPairingMode::LanSas,
        peer_device_id: DeviceId::generate(),
        peer_display_name: "Overflow".to_string(),
        peer_cert_pem: id_scanner.cert_pem.clone(),
        peer_cert_fingerprint_blake3: format!("{:064x}", 999),
        peer_endpoint_addr: None,
        sas_code: "123 • 456".to_string(),
        status: PendingPairingStatus::Pending,
        created_at: now,
        expires_at: now + chrono::Duration::seconds(120),
    });
    assert!(overflow_res.is_err());

    cancel.cancel();
}

#[tokio::test]
async fn d4_spoofed_udp_with_stolen_fingerprint_cannot_hijack_endpoint_and_discovery_is_bounded() {
    let dir_a = tempdir().unwrap();
    let dir_b = tempdir().unwrap();
    let (agent_a, _, tok_a) = setup_agent(dir_a.path(), "Node A").await;
    let (agent_b, _, _) = setup_agent(dir_b.path(), "Node B").await;

    let id_a = agent_a.current_identity().await;
    let id_b = agent_b.current_identity().await;

    let orig_ep = "127.0.0.1:49555".to_string();
    let offer_b = PairingOffer {
        device_id: id_b.metadata.device_id.clone(),
        display_name: id_b.metadata.display_name.clone(),
        cert_pem: id_b.cert_pem.clone(),
        cert_fingerprint_blake3: id_b.metadata.cert_fingerprint_blake3.clone(),
        endpoint_addr: Some(orig_ep.clone()),
    };
    assert!(matches!(
        exec_cmd(
            &agent_a,
            &tok_a,
            ManagementRequest::ApprovePeerPairing {
                offer: offer_b,
                expected_fingerprint_blake3: id_b.metadata.cert_fingerprint_blake3.clone(),
            },
        )
        .await,
        ManagementResponse::PeerPaired(_)
    ));

    // Attacker copies B's REAL device_id AND REAL cert_fingerprint_blake3 and points to a closed/fake port
    let spoofed_pkt = DiscoveryPacket {
        magic: DISCOVERY_PACKET_MAGIC.to_string(),
        kind: DiscoveryPacketKind::Announce,
        device_id: id_b.metadata.device_id.clone(),
        display_name: id_b.metadata.display_name.clone(),
        protocol_version: CURRENT_PROTOCOL_VERSION,
        peer_port: 1, // unreachable / non-mTLS port
        cert_fingerprint_blake3: id_b.metadata.cert_fingerprint_blake3.clone(),
        direct_link: false,
    };
    let bytes = serde_json::to_vec(&spoofed_pkt).unwrap();
    let verifier = agent_a.endpoint_verifier();
    let (_, _, updated) = process_incoming_discovery_datagram_verified(
        &bytes,
        "127.0.0.1:42024".parse().unwrap(),
        &id_a.metadata.device_id,
        agent_a.store(),
        agent_a.discovery(),
        agent_a.log_buffer(),
        Some(agent_a.ephemeral_peer_endpoints()),
        Some(verifier.as_ref()),
    )
    .await
    .unwrap();
    assert!(!updated, "unverifiable UDP endpoint must not overwrite SQLite");
    let after = agent_a
        .store()
        .get_trusted_peer(&id_b.metadata.device_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(after.endpoint_addr.as_deref(), Some(orig_ep.as_str()));

    // Discovery adapter MUST cap total peers to <= 128 under flood
    let adapter = LanAndManualDiscoveryAdapter::new();
    for i in 0..300usize {
        adapter
            .register_manual_peer(PeerDiscoveryBeacon {
                device_id: DeviceId::generate(),
                display_name: format!("Flood {i}"),
                protocol_version: CURRENT_PROTOCOL_VERSION,
                endpoint_addr: format!("10.0.0.{}:49210", (i % 250) + 1),
                cert_fingerprint_blake3: format!("{i:064x}"),
                observed_at: chrono::Utc::now(),
            })
            .await
            .unwrap();
    }
    let listed = adapter.list_discovered_peers().await.unwrap();
    assert!(listed.len() <= 128, "discovered peer cache must be bounded");
}

#[tokio::test]
async fn d5_wire_id_deserialization_and_chunk_offset_overflow_guards() {
    // Malformed wire IDs MUST fail at JSON deserialization boundary
    for bad in [
        "\"../etc/passwd\"",
        "\"dlv_abc:ads\"",
        "\"dlv_abc.part\"",
        "\"dlv/sub\"",
        "\"\"",
    ] {
        assert!(
            serde_json::from_str::<DeliveryId>(bad).is_err(),
            "DeliveryId should reject {bad}"
        );
        assert!(
            serde_json::from_str::<ContractId>(bad).is_err(),
            "ContractId should reject {bad}"
        );
        assert!(
            serde_json::from_str::<DeviceId>(bad).is_err(),
            "DeviceId should reject {bad}"
        );
        assert!(
            serde_json::from_str::<ArchiveEntryId>(bad).is_err(),
            "ArchiveEntryId should reject {bad}"
        );
    }

    // Valid wire IDs succeed
    assert!(serde_json::from_str::<DeliveryId>("\"dlv_0123abcd-EF\"").is_ok());

    // Chunk offset overflow (u64::MAX) MUST fail with ValidationError rather than wrapping
    let dir = tempdir().unwrap();
    let (agent, _, _) = setup_agent(dir.path(), "Target").await;
    let dlv_id = DeliveryId::generate();
    let ctr_id = ContractId::generate();
    let now = chrono::Utc::now();
    let id_target = agent.current_identity().await;
    agent
        .store()
        .upsert_target_staging(&orcsync_core::persistence::TargetStagingRecord {
            delivery_id: dlv_id.clone(),
            source_device_id: id_target.metadata.device_id,
            contract_id: ctr_id,
            captured_version_id: orcsync_core::domain::VersionId::generate(),
            staging_id: format!("stg_{}", dlv_id.as_str()),
            source_relative_path: "a.bin".to_string(),
            content_digest: ContentDigest::blake3_from_bytes(b"hello"),
            byte_len: 5,
            bytes_received: 0,
            metadata: orcsync_core::domain::ExtractedMetadata::default(),
            routed_relative_path: "a.bin".to_string(),
            publication_state: orcsync_core::domain::PublicationState::Receiving,
            archive_entry_id: ArchiveEntryId::generate(),
            recovery_record_ref: None,
            refresh_request_id: None,
            provenance_hops: vec![],
            updated_at: now,
        })
        .await
        .unwrap();

    let err = agent
        .archive_manager()
        .receive_delivery_chunk(&dlv_id, u64::MAX, b"abc")
        .await
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::ValidationError);

    let err2 = match agent
        .archive_manager()
        .prepare_staging_stream(&dlv_id, u64::MAX, 5)
        .await
    {
        Err(e) => e,
        Ok(_) => panic!("expected ValidationError on u64::MAX stream offset"),
    };
    assert_eq!(err2.code, ErrorCode::ValidationError);
}

#[tokio::test]
async fn d6_symlink_escape_blocked_and_non_ascii_exif_never_panics() {
    // 1. Non-ASCII / invalid UTF-8 bytes in EXIF DateTimeOriginal (0x9003) MUST NOT panic
    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"MM\x00\x2A\x00\x00\x00\x08"); // Big-endian TIFF, IFD0 at 8
    tiff.extend_from_slice(&1u16.to_be_bytes()); // 1 IFD entry
    tiff.extend_from_slice(&0x9003u16.to_be_bytes()); // Tag DateTimeOriginal
    tiff.extend_from_slice(&2u16.to_be_bytes()); // ASCII
    tiff.extend_from_slice(&20u32.to_be_bytes()); // 20 bytes
    tiff.extend_from_slice(&26u32.to_be_bytes()); // offset 26
    tiff.extend_from_slice(&0u32.to_be_bytes()); // next IFD = 0
    // 20 bytes starting with invalid UTF-8 bytes -> String::from_utf8_lossy inserts 3-byte U+FFFD
    tiff.extend_from_slice(&[0xFF; 20]);

    let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE1];
    let payload_len = (2 + 6 + tiff.len()) as u16;
    jpeg.extend_from_slice(&payload_len.to_be_bytes());
    jpeg.extend_from_slice(b"Exif\0\0");
    jpeg.extend_from_slice(&tiff);
    jpeg.extend_from_slice(&[0xFF, 0xD9]);

    let desc = SourceEntryDescriptor {
        entry_ref: ProviderEntryRef("evil.jpg".to_string()),
        provider_identity: None,
        relative_path: "evil.jpg".to_string(),
        file_name: "evil.jpg".to_string(),
        byte_len: jpeg.len() as u64,
        modified_at: None,
        created_at: None,
        change_indicator: None,
        provider_metadata: BTreeMap::new(),
    };
    let meta = extract_metadata_bounded(&desc, &jpeg, &CancellationFlag::new()).unwrap();
    assert_eq!(meta.detected_mime.as_deref(), Some("image/jpeg"));

    // 2. Destination symlink escape blocked on Unix
    #[cfg(unix)]
    {
        let root_dir = tempdir().unwrap();
        let outside_dir = tempdir().unwrap();
        std::os::unix::fs::symlink(outside_dir.path(), root_dir.path().join("escape")).unwrap();

        let adapter =
            LocalFilesystemTargetAdapter::with_default_desktop_capabilities(root_dir.path());
        let data = b"secret payload";
        let digest = ContentDigest::blake3_from_bytes(data);
        adapter
            .append_staging_chunk("stg_symlink_test", 0, data)
            .await
            .unwrap();
        let err = adapter
            .publish_staged(
                "stg_symlink_test",
                "escape/pwned.txt",
                data.len() as u64,
                &digest,
                false,
            )
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::ValidationError);
        assert!(
            !outside_dir.path().join("pwned.txt").exists(),
            "file must never be published through a symlink outside root"
        );

        let err_replace = adapter
            .publish_staged_replace(
                "stg_symlink_test",
                "escape/pwned.txt",
                data.len() as u64,
                &digest,
                false,
            )
            .await
            .unwrap_err();
        assert_eq!(err_replace.code, ErrorCode::ValidationError);
        assert!(!outside_dir.path().join("pwned.txt").exists());
        let _ = ArchiveManager::new;
    }
}

#[tokio::test]
async fn phase2_d9_backup_passphrase_600k_kdf_and_log_redaction() {
    let dir = tempdir().unwrap();
    let (agent, _, tok) = setup_agent(dir.path(), "Backup Node").await;

    // 1. Empty passphrase MUST be rejected
    match exec_cmd(
        &agent,
        &tok,
        ManagementRequest::ExportDatabaseBackup {
            include_history: false,
            passphrase: None,
            output_path: None,
        },
    )
    .await
    {
        ManagementResponse::Error(err) => assert_eq!(err.code, ErrorCode::ValidationError),
        other => panic!("expected ValidationError on empty backup passphrase, got {other:?}"),
    }

    // 2. Short passphrase (< 8 chars) MUST be rejected
    match exec_cmd(
        &agent,
        &tok,
        ManagementRequest::ExportDatabaseBackup {
            include_history: false,
            passphrase: Some("1234567".to_string()),
            output_path: None,
        },
    )
    .await
    {
        ManagementResponse::Error(err) => assert_eq!(err.code, ErrorCode::ValidationError),
        other => panic!("expected ValidationError on short backup passphrase, got {other:?}"),
    }

    // 3. Valid passphrase (>= 8 chars) exports encrypted bundle with 600,000 PBKDF2 iterations and 0600 file perms
    let out_file = dir.path().join("node.orcsync");
    match exec_cmd(
        &agent,
        &tok,
        ManagementRequest::ExportDatabaseBackup {
            include_history: false,
            passphrase: Some("correct-horse-battery".to_string()),
            output_path: Some(out_file.to_string_lossy().to_string()),
        },
    )
    .await
    {
        ManagementResponse::DatabaseBackupExported { encrypted, .. } => assert!(encrypted),
        other => panic!("expected DatabaseBackupExported, got {other:?}"),
    }

    let raw = std::fs::read_to_string(&out_file).unwrap();
    let val: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(val["encrypted"], true);
    assert_eq!(val["kdf_iterations"], 600_000);
    assert!(val["payload"].is_null());

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&out_file).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "exported backup file must have 0600 permissions");
    }

    // 4. Expanded log redaction covers mgmt token, SAF header/query, pairing secrets, orcsync:// URI, and PEM keys
    let r1 = orcsync_core::logging::redact_sensitive_tokens(
        "auth=orc_mgmt_0123456789abcdef X-Orcsync-Saf-Token: saf_secret_999 saf_token=another_secret",
    );
    assert!(!r1.contains("0123456789abcdef"));
    assert!(!r1.contains("saf_secret_999"));
    assert!(!r1.contains("another_secret"));

    let r2 = orcsync_core::logging::redact_sensitive_tokens(
        "invite orcsync://pair?v=2&a=10.0.0.1:49210&f=abcd&t=SUPER_SECRET_TOKEN&p=WIFI_PASS_123&s=DIRECT-XY",
    );
    assert!(!r2.contains("SUPER_SECRET_TOKEN"));
    assert!(!r2.contains("WIFI_PASS_123"));
    assert!(r2.contains("t=[REDACTED]"));
    assert!(r2.contains("p=[REDACTED]"));

    let r3 = orcsync_core::logging::redact_sensitive_tokens(
        "pairing_token=\"tok_abc\" passphrase=\"hunter2\"",
    );
    assert!(!r3.contains("tok_abc"));
    assert!(!r3.contains("hunter2"));

    let r4 = orcsync_core::logging::redact_sensitive_tokens(
        "-----BEGIN EC PRIVATE KEY-----\nMIGHAgEAMBMG...\n-----END EC PRIVATE KEY-----",
    );
    assert_eq!(r4, "[REDACTED_PRIVATE_KEY]");
}

#[tokio::test]
async fn phase2_d5_and_d8_reserved_staging_bytes_and_credential_store_permissions() {
    let dir = tempdir().unwrap();
    let (agent, _, _) = setup_agent(dir.path(), "Quota Node").await;
    let id_node = agent.current_identity().await;
    let ctr_id = ContractId::generate();

    // Seed two incomplete stagings and verify count + reserved byte tracking
    for (byte_len, received) in [(1000u64, 250u64), (2000u64, 500u64)] {
        let dlv_id = DeliveryId::generate();
        agent
            .store()
            .upsert_target_staging(&orcsync_core::persistence::TargetStagingRecord {
                delivery_id: dlv_id.clone(),
                source_device_id: id_node.metadata.device_id.clone(),
                contract_id: ctr_id.clone(),
                captured_version_id: orcsync_core::domain::VersionId::generate(),
                staging_id: format!("stg_{}", dlv_id.as_str()),
                source_relative_path: "file.bin".to_string(),
                content_digest: ContentDigest::blake3_from_bytes(b"payload"),
                byte_len,
                bytes_received: received,
                metadata: orcsync_core::domain::ExtractedMetadata::default(),
                routed_relative_path: format!("{}.bin", dlv_id.as_str()),
                publication_state: orcsync_core::domain::PublicationState::Receiving,
                archive_entry_id: ArchiveEntryId::generate(),
                recovery_record_ref: None,
                refresh_request_id: None,
                provenance_hops: vec![],
                updated_at: chrono::Utc::now(),
            })
            .await
            .unwrap();
    }

    assert_eq!(
        agent
            .store()
            .count_incomplete_target_stagings_for_contract(&ctr_id)
            .await
            .unwrap(),
        2
    );
    assert_eq!(
        agent
            .store()
            .sum_reserved_incomplete_staging_bytes()
            .await
            .unwrap(),
        (1000 - 250) + (2000 - 500)
    );

    // FileCredentialStore must create 0700 parent dir and 0600 credentials.json on Unix
    #[cfg(unix)]
    {
        use orcsync_core::platform::{CredentialStore, FileCredentialStore};
        use std::os::unix::fs::PermissionsExt;

        let cred_dir = dir.path().join("creds_test");
        let cred_store = FileCredentialStore::new(&cred_dir);
        cred_store.put_secret("device_key", b"super-secret").await.unwrap();
        let dir_mode = std::fs::metadata(&cred_dir).unwrap().permissions().mode() & 0o777;
        let file_mode = std::fs::metadata(cred_dir.join("credentials.json"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(dir_mode, 0o700);
        assert_eq!(file_mode, 0o600);
    }
}
