mod common;

use common::{exec_cmd, setup_agent};
use orcsync_core::discovery::{
    is_wifi_direct_ipv4, process_incoming_discovery_datagram_verified,
    process_incoming_discovery_datagram_with_ephemeral, DiscoveryPacket, DiscoveryPacketKind,
    TrustedEndpointVerifier,
};
use orcsync_core::domain::DeviceId;
use orcsync_core::identity::{PairingOffer, PendingPairingMode, PendingPairingRequest, PendingPairingStatus};
use orcsync_core::management::{ManagementRequest, ManagementResponse, OrcsyncAgent};
use orcsync_core::persistence::PersistenceStore;
use orcsync_core::platform::{
    CancellationFlag, FileCredentialStore, LocalFilesystemTargetAdapter,
};
use orcsync_core::transfer::PeerTargetServer;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use tempfile::tempdir;

#[tokio::test]
async fn ephemeral_endpoint_overrides_sqlite_and_reverts_cleanly() {
    let dir_a = tempdir().unwrap();
    let dir_b = tempdir().unwrap();
    let (agent_a, _, token_a) = setup_agent(dir_a.path(), "Phone A").await;
    let (agent_b, _, token_b) = setup_agent(dir_b.path(), "Phone B").await;

    let id_a = agent_a.current_identity().await;
    let id_b = agent_b.current_identity().await;

    // Start real mTLS listener on Phone B
    let cancel = CancellationFlag::new();
    let server_b = PeerTargetServer::new(
        id_b.metadata.device_id.clone(),
        agent_b.store().clone(),
        agent_b.identity_manager().clone(),
        agent_b.archive_manager().clone(),
        1024 * 1024,
    )
    .with_ephemeral_peer_endpoints(agent_b.ephemeral_peer_endpoints().clone());
    let (bound_b, _handle_b) = server_b
        .spawn_listener(&id_b, "127.0.0.1:0".parse().unwrap(), cancel.clone())
        .await
        .unwrap();

    // Pair A <-> B, giving A a dead/unreachable persisted home-Wi-Fi IP for B
    let stale_home_wifi = "192.0.2.99:49210".to_string();
    let offer_b = PairingOffer {
        device_id: id_b.metadata.device_id.clone(),
        display_name: id_b.metadata.display_name.clone(),
        cert_pem: id_b.cert_pem.clone(),
        cert_fingerprint_blake3: id_b.metadata.cert_fingerprint_blake3.clone(),
        endpoint_addr: Some(stale_home_wifi.clone()),
    };
    let offer_a = PairingOffer {
        device_id: id_a.metadata.device_id.clone(),
        display_name: id_a.metadata.display_name.clone(),
        cert_pem: id_a.cert_pem.clone(),
        cert_fingerprint_blake3: id_a.metadata.cert_fingerprint_blake3.clone(),
        endpoint_addr: None,
    };
    assert!(matches!(
        exec_cmd(
            &agent_a,
            &token_a,
            ManagementRequest::ApprovePeerPairing {
                offer: offer_b,
                expected_fingerprint_blake3: id_b.metadata.cert_fingerprint_blake3.clone(),
            },
        )
        .await,
        ManagementResponse::PeerPaired(_)
    ));
    assert!(matches!(
        exec_cmd(
            &agent_b,
            &token_b,
            ManagementRequest::ApprovePeerPairing {
                offer: offer_a,
                expected_fingerprint_blake3: id_a.metadata.cert_fingerprint_blake3.clone(),
            },
        )
        .await,
        ManagementResponse::PeerPaired(_)
    ));

    // Set ephemeral endpoint on A pointing to B's live listener
    match exec_cmd(
        &agent_a,
        &token_a,
        ManagementRequest::SetEphemeralPeerEndpoint {
            peer_device_id: id_b.metadata.device_id.clone(),
            endpoint_addr: bound_b.to_string(),
        },
    )
    .await
    {
        ManagementResponse::EphemeralPeerEndpointUpdated {
            peer_device_id,
            endpoint_addr,
        } => {
            assert_eq!(peer_device_id, id_b.metadata.device_id);
            assert_eq!(endpoint_addr, bound_b.to_string());
        }
        other => panic!("unexpected response: {other:?}"),
    }

    // Persisted SQLite endpoint MUST remain untouched (still the home Wi-Fi address)
    let stored_b = agent_a
        .store()
        .get_trusted_peer(&id_b.metadata.device_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored_b.endpoint_addr.as_deref(), Some(stale_home_wifi.as_str()));

    // PingPeer MUST succeed using the ephemeral endpoint override
    match exec_cmd(
        &agent_a,
        &token_a,
        ManagementRequest::PingPeer {
            peer_device_id: id_b.metadata.device_id.clone(),
        },
    )
    .await
    {
        ManagementResponse::PeerPong {
            peer_device_id, ..
        } => assert_eq!(peer_device_id, id_b.metadata.device_id),
        other => panic!("expected PeerPong via ephemeral endpoint, got {other:?}"),
    }

    // Clear ephemeral endpoint -> reverts cleanly to persisted SQLite address
    match exec_cmd(
        &agent_a,
        &token_a,
        ManagementRequest::ClearEphemeralPeerEndpoints {
            peer_device_id: None,
        },
    )
    .await
    {
        ManagementResponse::EphemeralPeerEndpointsCleared { cleared_count } => {
            assert_eq!(cleared_count, 1);
        }
        other => panic!("unexpected clear response: {other:?}"),
    }
    assert!(agent_a.ephemeral_peer_endpoints().read().await.is_empty());

    // Persisted SQLite endpoint is still intact
    let stored_b_after = agent_a
        .store()
        .get_trusted_peer(&id_b.metadata.device_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        stored_b_after.endpoint_addr.as_deref(),
        Some(stale_home_wifi.as_str())
    );

    cancel.cancel();
}

#[tokio::test]
async fn pairing_over_wifi_direct_subnet_keeps_sqlite_endpoint_none_and_sets_ephemeral() {
    assert!(is_wifi_direct_ipv4(IpAddr::V4(Ipv4Addr::new(192, 168, 49, 1))));
    assert!(is_wifi_direct_ipv4(IpAddr::V4(Ipv4Addr::new(192, 168, 49, 254))));
    assert!(!is_wifi_direct_ipv4(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 49))));

    let dir_host = tempdir().unwrap();
    let dir_joiner = tempdir().unwrap();
    let (host, _, token_host) = setup_agent(dir_host.path(), "Direct Host").await;
    let (joiner, _, token_joiner) = setup_agent(dir_joiner.path(), "Direct Joiner").await;

    let id_host = host.current_identity().await;
    let id_joiner = joiner.current_identity().await;

    // 1) ApprovePendingPairing on Host with a 192.168.49.x joiner address
    let direct_joiner_ep = "192.168.49.42:49210".to_string();
    let now = chrono::Utc::now();
    host.pairing_sessions()
        .register_pending_request(PendingPairingRequest {
            request_id: "pair_direct_1".to_string(),
            mode: PendingPairingMode::QrToken,
            peer_device_id: id_joiner.metadata.device_id.clone(),
            peer_display_name: id_joiner.metadata.display_name.clone(),
            peer_cert_pem: id_joiner.cert_pem.clone(),
            peer_cert_fingerprint_blake3: id_joiner.metadata.cert_fingerprint_blake3.clone(),
            peer_endpoint_addr: Some(direct_joiner_ep.clone()),
            sas_code: "123 • 456".to_string(),
            status: PendingPairingStatus::Pending,
            created_at: now,
            expires_at: now + chrono::Duration::minutes(5),
        })
        .unwrap();

    match exec_cmd(
        &host,
        &token_host,
        ManagementRequest::ApprovePendingPairing {
            request_id: "pair_direct_1".to_string(),
        },
    )
    .await
    {
        ManagementResponse::PeerPaired(rec) => {
            assert_eq!(rec.endpoint_addr, None, "SQLite endpoint_addr must be None for 192.168.49.x");
        }
        other => panic!("unexpected response: {other:?}"),
    }

    // Ephemeral map on Host MUST contain 192.168.49.42:49210
    let eph_joiner = host
        .ephemeral_peer_endpoints()
        .read()
        .await
        .get(&id_joiner.metadata.device_id)
        .copied();
    assert_eq!(eph_joiner, Some(direct_joiner_ep.parse::<SocketAddr>().unwrap()));

    // 2) ApprovePeerPairing on Joiner with Host at 192.168.49.1:49210
    let direct_host_ep = "192.168.49.1:49210".to_string();
    let host_offer = PairingOffer {
        device_id: id_host.metadata.device_id.clone(),
        display_name: id_host.metadata.display_name.clone(),
        cert_pem: id_host.cert_pem.clone(),
        cert_fingerprint_blake3: id_host.metadata.cert_fingerprint_blake3.clone(),
        endpoint_addr: Some(direct_host_ep.clone()),
    };
    match exec_cmd(
        &joiner,
        &token_joiner,
        ManagementRequest::ApprovePeerPairing {
            offer: host_offer,
            expected_fingerprint_blake3: id_host.metadata.cert_fingerprint_blake3.clone(),
        },
    )
    .await
    {
        ManagementResponse::PeerPaired(rec) => {
            assert_eq!(rec.endpoint_addr, None, "SQLite endpoint_addr must be None for 192.168.49.1");
        }
        other => panic!("unexpected response: {other:?}"),
    }
    let eph_host = joiner
        .ephemeral_peer_endpoints()
        .read()
        .await
        .get(&id_host.metadata.device_id)
        .copied();
    assert_eq!(eph_host, Some(direct_host_ep.parse::<SocketAddr>().unwrap()));
}

#[tokio::test]
async fn direct_credentials_persist_rotate_and_delete_on_revoke_or_delete() {
    let dir = tempdir().unwrap();
    let dir_peer = tempdir().unwrap();
    let (peer_agent, _, _) = setup_agent(dir_peer.path(), "Other Phone").await;
    let peer_id = peer_agent.current_identity().await;

    let db_path = dir.path().join("orcsync.db");
    let spool_dir = dir.path().join("spool");
    let archive_dir = dir.path().join("archive");
    let creds_dir = dir.path().join("credentials");
    tokio::fs::create_dir_all(&archive_dir).await.unwrap();

    // First run with FileCredentialStore
    let (first_ssid, first_pass, rotated_ssid, rotated_pass) = {
        let store = PersistenceStore::open(&db_path).await.unwrap();
        let creds = Arc::new(FileCredentialStore::new(&creds_dir));
        let target = Arc::new(
            LocalFilesystemTargetAdapter::with_default_desktop_capabilities(&archive_dir),
        );
        let agent = OrcsyncAgent::initialize(store, creds, target, spool_dir.clone(), None, "Phone A")
            .await
            .unwrap();
        let token = "direct_cred_tok";
        agent
            .create_management_token("test", token, &["*".to_string()])
            .await
            .unwrap();

        // Create local Direct Link credentials
        let (ssid1, pass1) = match exec_cmd(
            &agent,
            token,
            ManagementRequest::GetOrCreateDirectLinkCredentials,
        )
        .await
        {
            ManagementResponse::DirectLinkCredentials { ssid, passphrase } => {
                assert!(ssid.starts_with("DIRECT-OR-"), "unexpected ssid: {ssid}");
                assert_eq!(ssid.len(), "DIRECT-OR-".len() + 8);
                assert_eq!(passphrase.len(), 20);
                assert!(passphrase.chars().all(|c| c.is_ascii_alphanumeric()));
                (ssid, passphrase)
            }
            other => panic!("unexpected response: {other:?}"),
        };

        // Repeated call returns identical credentials
        match exec_cmd(
            &agent,
            token,
            ManagementRequest::GetOrCreateDirectLinkCredentials,
        )
        .await
        {
            ManagementResponse::DirectLinkCredentials { ssid, passphrase } => {
                assert_eq!(ssid, ssid1);
                assert_eq!(passphrase, pass1);
            }
            other => panic!("unexpected response: {other:?}"),
        }

        // Rotate generates new credentials
        let (ssid2, pass2) = match exec_cmd(
            &agent,
            token,
            ManagementRequest::RotateDirectLinkCredentials,
        )
        .await
        {
            ManagementResponse::DirectLinkCredentials { ssid, passphrase } => {
                assert!(ssid.starts_with("DIRECT-OR-"));
                assert_eq!(passphrase.len(), 20);
                assert!(ssid != ssid1 || passphrase != pass1);
                (ssid, passphrase)
            }
            other => panic!("unexpected response: {other:?}"),
        };

        // Pair peer and save peer Direct credentials
        let offer = PairingOffer {
            device_id: peer_id.metadata.device_id.clone(),
            display_name: peer_id.metadata.display_name.clone(),
            cert_pem: peer_id.cert_pem.clone(),
            cert_fingerprint_blake3: peer_id.metadata.cert_fingerprint_blake3.clone(),
            endpoint_addr: Some("192.168.1.50:49210".to_string()),
        };
        assert!(matches!(
            exec_cmd(
                &agent,
                token,
                ManagementRequest::ApprovePeerPairing {
                    offer,
                    expected_fingerprint_blake3: peer_id.metadata.cert_fingerprint_blake3.clone(),
                },
            )
            .await,
            ManagementResponse::PeerPaired(_)
        ));

        // Reject invalid SSID
        assert!(matches!(
            exec_cmd(
                &agent,
                token,
                ManagementRequest::SavePeerDirectCredentials {
                    peer_device_id: peer_id.metadata.device_id.clone(),
                    ssid: "NOT-DIRECT".to_string(),
                    passphrase: "ValidPassphrase123".to_string(),
                },
            )
            .await,
            ManagementResponse::Error(_)
        ));

        // Save valid peer Direct credentials
        assert!(matches!(
            exec_cmd(
                &agent,
                token,
                ManagementRequest::SavePeerDirectCredentials {
                    peer_device_id: peer_id.metadata.device_id.clone(),
                    ssid: "DIRECT-OR-CAFEBABE".to_string(),
                    passphrase: "PeerPassphrase123456".to_string(),
                },
            )
            .await,
            ManagementResponse::PeerDirectCredentialsSaved { .. }
        ));

        (ssid1, pass1, ssid2, pass2)
    };
    let _ = (first_ssid, first_pass);

    // Second run ("restart"): credentials must persist from FileCredentialStore
    {
        let store = PersistenceStore::open(&db_path).await.unwrap();
        let creds = Arc::new(FileCredentialStore::new(&creds_dir));
        let target = Arc::new(
            LocalFilesystemTargetAdapter::with_default_desktop_capabilities(&archive_dir),
        );
        let agent = OrcsyncAgent::initialize(store, creds, target, spool_dir, None, "Phone A")
            .await
            .unwrap();
        let token = "direct_cred_tok_2";
        agent
            .create_management_token("test2", token, &["*".to_string()])
            .await
            .unwrap();

        match exec_cmd(
            &agent,
            token,
            ManagementRequest::GetOrCreateDirectLinkCredentials,
        )
        .await
        {
            ManagementResponse::DirectLinkCredentials { ssid, passphrase } => {
                assert_eq!(ssid, rotated_ssid);
                assert_eq!(passphrase, rotated_pass);
            }
            other => panic!("unexpected response after restart: {other:?}"),
        }

        match exec_cmd(
            &agent,
            token,
            ManagementRequest::ListPeerDirectCredentialIds,
        )
        .await
        {
            ManagementResponse::PeerDirectCredentialIds { items } => {
                assert_eq!(items, vec![peer_id.metadata.device_id.clone()]);
            }
            other => panic!("unexpected list response: {other:?}"),
        }

        match exec_cmd(
            &agent,
            token,
            ManagementRequest::GetPeerDirectCredentials {
                peer_device_id: peer_id.metadata.device_id.clone(),
            },
        )
        .await
        {
            ManagementResponse::PeerDirectCredentials {
                peer_device_id,
                credentials,
            } => {
                assert_eq!(peer_device_id, peer_id.metadata.device_id);
                let c = credentials.expect("persisted peer Direct credentials");
                assert_eq!(c.ssid, "DIRECT-OR-CAFEBABE");
                assert_eq!(c.passphrase, "PeerPassphrase123456");
            }
            other => panic!("unexpected get response: {other:?}"),
        }

        // Revoking peer deletes cached peer Direct credentials & clears ephemeral endpoint
        assert!(matches!(
            exec_cmd(
                &agent,
                token,
                ManagementRequest::RevokePeerTrust {
                    peer_device_id: peer_id.metadata.device_id.clone(),
                },
            )
            .await,
            ManagementResponse::PeerRevoked
        ));

        match exec_cmd(
            &agent,
            token,
            ManagementRequest::ListPeerDirectCredentialIds,
        )
        .await
        {
            ManagementResponse::PeerDirectCredentialIds { items } => {
                assert!(items.is_empty(), "revoked peer credentials must be deleted");
            }
            other => panic!("unexpected list response: {other:?}"),
        }

        match exec_cmd(
            &agent,
            token,
            ManagementRequest::GetPeerDirectCredentials {
                peer_device_id: peer_id.metadata.device_id.clone(),
            },
        )
        .await
        {
            ManagementResponse::PeerDirectCredentials { credentials, .. } => {
                assert!(credentials.is_none());
            }
            other => panic!("unexpected get response: {other:?}"),
        }

        // Deleting peer also succeeds cleanly
        assert!(matches!(
            exec_cmd(
                &agent,
                token,
                ManagementRequest::DeleteTrustedPeer {
                    peer_device_id: peer_id.metadata.device_id.clone(),
                },
            )
            .await,
            ManagementResponse::PeerDeleted { .. }
        ));
    }
}

#[tokio::test]
async fn unicast_direct_presence_updates_ephemeral_only_and_rejects_spoofed_fingerprint() {
    let dir_host = tempdir().unwrap();
    let dir_joiner = tempdir().unwrap();
    let (host, _, token_host) = setup_agent(dir_host.path(), "Host Phone").await;
    let (joiner, _, token_joiner) = setup_agent(dir_joiner.path(), "Joiner Phone").await;

    let id_host = host.current_identity().await;
    let id_joiner = joiner.current_identity().await;
    let cancel_srv = CancellationFlag::new();
    let joiner_srv = orcsync_core::transfer::PeerTargetServer::new(
        id_joiner.metadata.device_id.clone(),
        joiner.store().clone(),
        joiner.identity_manager().clone(),
        joiner.archive_manager().clone(),
        0,
    );
    let (joiner_bound, _joiner_handle) = joiner_srv
        .spawn_listener(&id_joiner, "127.0.0.1:0".parse().unwrap(), cancel_srv.clone())
        .await
        .unwrap();
    host.set_peer_bound_addr("127.0.0.1:49301".parse().unwrap())
        .await;
    joiner.set_peer_bound_addr(joiner_bound).await;

    // Pair Host <-> Joiner bidirectionally so Host can cryptographically verify Joiner over mTLS
    let host_offer = PairingOffer {
        device_id: id_host.metadata.device_id.clone(),
        display_name: id_host.metadata.display_name.clone(),
        cert_pem: id_host.cert_pem.clone(),
        cert_fingerprint_blake3: id_host.metadata.cert_fingerprint_blake3.clone(),
        endpoint_addr: Some("127.0.0.1:49301".to_string()),
    };
    assert!(matches!(
        exec_cmd(
            &joiner,
            &token_joiner,
            ManagementRequest::ApprovePeerPairing {
                offer: host_offer,
                expected_fingerprint_blake3: id_host.metadata.cert_fingerprint_blake3.clone(),
            },
        )
        .await,
        ManagementResponse::PeerPaired(_)
    ));

    // Host pairs Joiner with a persisted home Wi-Fi IP
    let home_wifi_ep = "192.168.1.77:49210".to_string();
    let joiner_offer = PairingOffer {
        device_id: id_joiner.metadata.device_id.clone(),
        display_name: id_joiner.metadata.display_name.clone(),
        cert_pem: id_joiner.cert_pem.clone(),
        cert_fingerprint_blake3: id_joiner.metadata.cert_fingerprint_blake3.clone(),
        endpoint_addr: Some(home_wifi_ep.clone()),
    };
    assert!(matches!(
        exec_cmd(
            &host,
            &token_host,
            ManagementRequest::ApprovePeerPairing {
                offer: joiner_offer,
                expected_fingerprint_blake3: id_joiner.metadata.cert_fingerprint_blake3.clone(),
            },
        )
        .await,
        ManagementResponse::PeerPaired(_)
    ));

    // 1) Spoofed fingerprint from 192.168.49.55 MUST be rejected
    let spoof_pkt = DiscoveryPacket {
        magic: orcsync_core::discovery::DISCOVERY_PACKET_MAGIC.to_string(),
        kind: DiscoveryPacketKind::Announce,
        device_id: id_joiner.metadata.device_id.clone(),
        display_name: "Evil Spoofer".to_string(),
        protocol_version: 1,
        peer_port: 49999,
        cert_fingerprint_blake3: "f".repeat(64),
        direct_link: true,
    };
    let spoof_bytes = serde_json::to_vec(&spoof_pkt).unwrap();
    let (_, _, updated_spoof) = process_incoming_discovery_datagram_with_ephemeral(
        &spoof_bytes,
        "192.168.49.55:51000".parse().unwrap(),
        &id_host.metadata.device_id,
        host.store(),
        host.discovery(),
        host.log_buffer(),
        Some(host.ephemeral_peer_endpoints()),
    )
    .await
    .unwrap();
    assert!(!updated_spoof);
    assert!(host.ephemeral_peer_endpoints().read().await.is_empty());

    // 2) Unverified 192.168.49.55 datagram MUST NOT mutate ephemeral endpoint without mTLS verification (ADR-0010 D4)
    let valid_pkt = DiscoveryPacket {
        magic: orcsync_core::discovery::DISCOVERY_PACKET_MAGIC.to_string(),
        kind: DiscoveryPacketKind::Announce,
        device_id: id_joiner.metadata.device_id.clone(),
        display_name: id_joiner.metadata.display_name.clone(),
        protocol_version: 1,
        peer_port: joiner_bound.port(),
        cert_fingerprint_blake3: id_joiner.metadata.cert_fingerprint_blake3.clone(),
        direct_link: false,
    };
    let valid_bytes = serde_json::to_vec(&valid_pkt).unwrap();
    let (_, _, updated_unverified) = process_incoming_discovery_datagram_with_ephemeral(
        &valid_bytes,
        "192.168.49.55:51001".parse().unwrap(),
        &id_host.metadata.device_id,
        host.store(),
        host.discovery(),
        host.log_buffer(),
        Some(host.ephemeral_peer_endpoints()),
    )
    .await
    .unwrap();
    assert!(
        !updated_unverified,
        "unauthenticated UDP datagram without verifier must not overwrite ephemeral endpoints"
    );
    assert!(host.ephemeral_peer_endpoints().read().await.is_empty());

    // 2b) Once verified by TrustedEndpointVerifier, 192.168.49.55 updates ephemeral endpoint WITHOUT touching SQLite
    struct AlwaysAllowVerifier;
    #[async_trait::async_trait]
    impl TrustedEndpointVerifier for AlwaysAllowVerifier {
        async fn verify_peer_endpoint(&self, _: &DeviceId, _: SocketAddr) -> bool {
            true
        }
    }
    let (_, _, updated_valid) = process_incoming_discovery_datagram_verified(
        &valid_bytes,
        "192.168.49.55:51001".parse().unwrap(),
        &id_host.metadata.device_id,
        host.store(),
        host.discovery(),
        host.log_buffer(),
        Some(host.ephemeral_peer_endpoints()),
        Some(&AlwaysAllowVerifier),
    )
    .await
    .unwrap();
    assert!(updated_valid);
    assert_eq!(
        host.ephemeral_peer_endpoints()
            .read()
            .await
            .get(&id_joiner.metadata.device_id)
            .copied(),
        Some(SocketAddr::new("192.168.49.55".parse().unwrap(), joiner_bound.port()))
    );
    assert_eq!(
        host.store()
            .get_trusted_peer(&id_joiner.metadata.device_id)
            .await
            .unwrap()
            .unwrap()
            .endpoint_addr
            .as_deref(),
        Some(home_wifi_ep.as_str())
    );

    // 3) End-to-end real UDP socket test via SetLanDiscoveryResponder + AnnounceDirectPresence
    let probe_sock = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let test_disc_port = probe_sock.local_addr().unwrap().port();
    drop(probe_sock);

    assert!(matches!(
        exec_cmd(
            &host,
            &token_host,
            ManagementRequest::SetLanDiscoveryResponder {
                enabled: true,
                discovery_port: Some(test_disc_port),
            },
        )
        .await,
        ManagementResponse::LanDiscoveryResponderState { enabled: true }
    ));

    // Clear previous synthetic ephemeral entry first
    let _ = exec_cmd(
        &host,
        &token_host,
        ManagementRequest::ClearEphemeralPeerEndpoints {
            peer_device_id: None,
        },
    )
    .await;

    match exec_cmd(
        &joiner,
        &token_joiner,
        ManagementRequest::AnnounceDirectPresence {
            target_host_ip: "127.0.0.1".to_string(),
            discovery_port: Some(test_disc_port),
        },
    )
    .await
    {
        ManagementResponse::DirectPresenceAnnounced { target_addr } => {
            assert_eq!(target_addr, format!("127.0.0.1:{test_disc_port}"));
        }
        other => panic!("unexpected announce response: {other:?}"),
    }

    // Wait briefly for responder to receive unicast UDP packet
    let mut learned: Option<SocketAddr> = None;
    for _ in 0..40 {
        learned = host
            .ephemeral_peer_endpoints()
            .read()
            .await
            .get(&id_joiner.metadata.device_id)
            .copied();
        if learned.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(
        learned,
        Some(joiner_bound),
        "Host responder must learn and mTLS-verify Joiner's ephemeral address from unicast AnnounceDirectPresence"
    );
    cancel_srv.cancel();

    // SQLite home Wi-Fi endpoint MUST still be completely untouched
    let stored_joiner = host
        .store()
        .get_trusted_peer(&id_joiner.metadata.device_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        stored_joiner.endpoint_addr.as_deref(),
        Some(home_wifi_ep.as_str())
    );

    // Cleanly stop responder
    let _ = exec_cmd(
        &host,
        &token_host,
        ManagementRequest::SetLanDiscoveryResponder {
            enabled: false,
            discovery_port: Some(test_disc_port),
        },
    )
    .await;

    // Unused variable guard
    let _: DeviceId = id_host.metadata.device_id;
}

#[tokio::test]
async fn reconcile_contracts_exchanges_direct_link_credentials_bidirectionally_and_lists_ephemeral_endpoints() {
    let dir_a = tempdir().unwrap();
    let dir_b = tempdir().unwrap();
    let (agent_a, _, token_a) = setup_agent(dir_a.path(), "Phone A").await;
    let (agent_b, _, token_b) = setup_agent(dir_b.path(), "Phone B").await;

    let id_a = agent_a.current_identity().await;
    let id_b = agent_b.current_identity().await;

    // Both Android phones have local Direct Link credentials
    let (ssid_a, pass_a) = match exec_cmd(
        &agent_a,
        &token_a,
        ManagementRequest::GetOrCreateDirectLinkCredentials,
    )
    .await
    {
        ManagementResponse::DirectLinkCredentials { ssid, passphrase } => (ssid, passphrase),
        other => panic!("unexpected: {other:?}"),
    };
    let (ssid_b, pass_b) = match exec_cmd(
        &agent_b,
        &token_b,
        ManagementRequest::GetOrCreateDirectLinkCredentials,
    )
    .await
    {
        ManagementResponse::DirectLinkCredentials { ssid, passphrase } => (ssid, passphrase),
        other => panic!("unexpected: {other:?}"),
    };

    // Start real mTLS listener on Phone A (Host)
    let cancel = CancellationFlag::new();
    let server_a = PeerTargetServer::new(
        id_a.metadata.device_id.clone(),
        agent_a.store().clone(),
        agent_a.identity_manager().clone(),
        agent_a.archive_manager().clone(),
        1024 * 1024,
    )
    .with_ephemeral_peer_endpoints(agent_a.ephemeral_peer_endpoints().clone());
    let (bound_a, _handle_a) = server_a
        .spawn_listener(&id_a, "127.0.0.1:0".parse().unwrap(), cancel.clone())
        .await
        .unwrap();

    // Pair A <-> B mutually (neither knows the other's Direct Link credentials yet!)
    let offer_b = PairingOffer {
        device_id: id_b.metadata.device_id.clone(),
        display_name: id_b.metadata.display_name.clone(),
        cert_pem: id_b.cert_pem.clone(),
        cert_fingerprint_blake3: id_b.metadata.cert_fingerprint_blake3.clone(),
        endpoint_addr: None,
    };
    let offer_a = PairingOffer {
        device_id: id_a.metadata.device_id.clone(),
        display_name: id_a.metadata.display_name.clone(),
        cert_pem: id_a.cert_pem.clone(),
        cert_fingerprint_blake3: id_a.metadata.cert_fingerprint_blake3.clone(),
        endpoint_addr: None,
    };
    assert!(matches!(
        exec_cmd(
            &agent_a,
            &token_a,
            ManagementRequest::ApprovePeerPairing {
                offer: offer_b,
                expected_fingerprint_blake3: id_b.metadata.cert_fingerprint_blake3.clone(),
            },
        )
        .await,
        ManagementResponse::PeerPaired(_)
    ));
    assert!(matches!(
        exec_cmd(
            &agent_b,
            &token_b,
            ManagementRequest::ApprovePeerPairing {
                offer: offer_a,
                expected_fingerprint_blake3: id_a.metadata.cert_fingerprint_blake3.clone(),
            },
        )
        .await,
        ManagementResponse::PeerPaired(_)
    ));

    // Set ephemeral endpoint on Phone B pointing to Phone A and verify ListEphemeralPeerEndpoints
    assert!(matches!(
        exec_cmd(
            &agent_b,
            &token_b,
            ManagementRequest::SetEphemeralPeerEndpoint {
                peer_device_id: id_a.metadata.device_id.clone(),
                endpoint_addr: bound_a.to_string(),
            },
        )
        .await,
        ManagementResponse::EphemeralPeerEndpointUpdated { .. }
    ));
    match exec_cmd(
        &agent_b,
        &token_b,
        ManagementRequest::ListEphemeralPeerEndpoints,
    )
    .await
    {
        ManagementResponse::EphemeralPeerEndpoints { items } => {
            assert_eq!(items.len(), 1);
            assert_eq!(items[0].peer_device_id, id_a.metadata.device_id);
            assert_eq!(items[0].endpoint_addr, bound_a.to_string());
        }
        other => panic!("unexpected list ephemeral response: {other:?}"),
    }

    // Single ReconcilePeerContracts from B -> A over pinned mTLS exchanges BOTH sides' Direct credentials!
    match exec_cmd(
        &agent_b,
        &token_b,
        ManagementRequest::ReconcilePeerContracts {
            peer_device_id: Some(id_a.metadata.device_id.clone()),
        },
    )
    .await
    {
        ManagementResponse::ContractsReconciled {
            peers_contacted, ..
        } => assert_eq!(peers_contacted, 1),
        other => panic!("unexpected reconcile response: {other:?}"),
    }

    // Phone A (Host) now has Phone B's Direct Link credentials for reverse 1-tap reconnect!
    match exec_cmd(
        &agent_a,
        &token_a,
        ManagementRequest::GetPeerDirectCredentials {
            peer_device_id: id_b.metadata.device_id.clone(),
        },
    )
    .await
    {
        ManagementResponse::PeerDirectCredentials { credentials, .. } => {
            let creds = credentials.expect("Host A must learn Joiner B's Direct Link credentials");
            assert_eq!(creds.ssid, ssid_b);
            assert_eq!(creds.passphrase, pass_b);
        }
        other => panic!("unexpected A peer creds response: {other:?}"),
    }

    // Phone B (Joiner) also has Phone A's Direct Link credentials!
    match exec_cmd(
        &agent_b,
        &token_b,
        ManagementRequest::GetPeerDirectCredentials {
            peer_device_id: id_a.metadata.device_id.clone(),
        },
    )
    .await
    {
        ManagementResponse::PeerDirectCredentials { credentials, .. } => {
            let creds = credentials.expect("Joiner B must learn Host A's Direct Link credentials");
            assert_eq!(creds.ssid, ssid_a);
            assert_eq!(creds.passphrase, pass_a);
        }
        other => panic!("unexpected B peer creds response: {other:?}"),
    }

    cancel.cancel();
}
