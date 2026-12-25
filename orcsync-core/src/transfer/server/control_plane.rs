use super::PeerTargetServer;
use crate::contracts::{
    AutoActivationOutcome, ContractDocument, ContractManager, TargetOperationalStatus,
};
use crate::discovery::is_wifi_direct_ipv4;
use crate::domain::{
    ContentDigest, ContractId, ContractState, CoreError, DeviceId, ErrorCode, RefreshRequestId,
};
use crate::identity::DeviceIdentity;
use crate::management::CoreEventPayload;
use crate::persistence::StoredContractRevision;
use crate::platform::CancellationFlag;
use crate::protocol::{
    write_frame, ContractStateSummary, DirectLinkCredentialPair, PeerResponse,
    PendingRefreshNotice, RefreshItemDescriptor,
};
use chrono::Utc;
use std::net::SocketAddr;
use tokio::net::TcpStream;

impl PeerTargetServer {
    pub(super) async fn handle_get_capabilities(
        &self,
        stream: &mut tokio_rustls::server::TlsStream<TcpStream>,
    ) -> Result<(), CoreError> {
        let caps = self.capabilities.read().await.clone();
        let avail = self
            .archive
            .target_adapter()
            .available_space_bytes()
            .await
            .ok()
            .flatten();
        write_frame(
            stream,
            &PeerResponse::Capabilities {
                target_device_id: self.local_device_id().await,
                manifest: caps,
                operational_status: TargetOperationalStatus {
                    available_capacity_bytes: avail,
                    temporarily_paused_background: false,
                },
            },
        )
        .await
    }

    pub(super) async fn handle_submit_contract_proposal(
        &self,
        stream: &mut tokio_rustls::server::TlsStream<TcpStream>,
        authenticated_peer_id: &DeviceId,
        proposal: ContractDocument,
    ) -> Result<(), CoreError> {
        if proposal.source_device_id != *authenticated_peer_id
            || proposal.target_device_id != self.local_device_id().await
        {
            write_frame(
                stream,
                &PeerResponse::Error {
                    error: CoreError::new(
                        ErrorCode::Unauthorized,
                        "Proposal participant device IDs do not match authenticated session",
                    ),
                },
            )
            .await?;
            return Ok(());
        }
        match proposal.validate_proposal() {
            Ok(()) => {
                let now = Utc::now();
                let digest = proposal.canonical_digest()?;
                let stored = StoredContractRevision {
                    contract_id: proposal.contract_id.clone(),
                    revision: proposal.revision,
                    source_device_id: proposal.source_device_id.clone(),
                    target_device_id: proposal.target_device_id.clone(),
                    document_json: proposal.canonical_json()?,
                    document_digest: digest.clone(),
                    state: ContractState::Proposed,
                    source_approved_at: Some(now),
                    target_approved_at: None,
                    source_confirmed_at: None,
                    activated_at_seq_no: 0,
                    updated_at: now,
                    local_alias: None,
                };
                self.store.upsert_contract_revision(&stored).await?;
                let mapping_label = proposal.source_mappings.first().map(|m| m.label.clone());
                let _ = self
                    .store
                    .record_sync_feed_event(&crate::persistence::NewSyncFeedEvent {
                        event_kind: "proposal_incoming".to_string(),
                        direction: crate::domain::SyncFeedDirection::Incoming,
                        severity: crate::domain::SyncFeedSeverity::Warning,
                        action_state: crate::domain::SyncFeedActionState::Open,
                        dedup_key: Some(format!("proposal:{}", proposal.contract_id.as_str())),
                        peer_device_id: Some(proposal.source_device_id.clone()),
                        contract_id: Some(proposal.contract_id.clone()),
                        mapping_label: mapping_label.clone(),
                        title: format!(
                            "Invited to receive \"{}\"",
                            mapping_label.as_deref().unwrap_or("Folder")
                        ),
                        detail: Some("Pick a destination folder to start receiving.".to_string()),
                        payload_json: serde_json::json!({
                            "contract_id": proposal.contract_id.as_str(),
                            "revision": proposal.revision,
                        })
                        .to_string(),
                    })
                    .await;
                self.emit_event(
                    "contract",
                    "proposal_received",
                    CoreEventPayload::ContractsChanged {
                        contract_id: Some(proposal.contract_id.clone()),
                        reason: "proposal_received".to_string(),
                    },
                );
                self.emit_feed_updated().await;
                write_frame(
                    stream,
                    &PeerResponse::ContractProposalRecorded {
                        contract_id: proposal.contract_id,
                        revision: proposal.revision,
                        digest,
                    },
                )
                .await
            }
            Err(error) => write_frame(stream, &PeerResponse::Error { error }).await,
        }
    }

    pub(super) async fn handle_fetch_contract_revision(
        &self,
        stream: &mut tokio_rustls::server::TlsStream<TcpStream>,
        authenticated_peer_id: &DeviceId,
        contract_id: ContractId,
        revision: u64,
    ) -> Result<(), CoreError> {
        match self.store.get_contract_revision(&contract_id, revision).await {
            Ok(Some(stored)) => {
                if stored.source_device_id != *authenticated_peer_id
                    && stored.target_device_id != *authenticated_peer_id
                {
                    write_frame(
                        stream,
                        &PeerResponse::Error {
                            error: CoreError::new(
                                ErrorCode::Unauthorized,
                                "Not a participant in requested contract",
                            ),
                        },
                    )
                    .await?;
                    return Ok(());
                }
                match ContractManager::parse_stored_document(&stored) {
                    Ok(doc) => {
                        // Only include an informational layout preview if the receiver explicitly enabled opt-in sharing!
                        let shared_layout_preview = if stored.target_device_id
                            == self.local_device_id().await
                        {
                            if let Ok(policies) = self
                                .store
                                .list_contract_local_routing_policies(&stored.contract_id)
                                .await
                            {
                                policies
                                    .into_iter()
                                    .find(|p| p.share_layout_preview_with_sender)
                                    .map(|p| p.routing_rule.template)
                            } else {
                                None
                            }
                        } else {
                            None
                        };
                        write_frame(
                            stream,
                            &PeerResponse::ContractRevisionState {
                                contract_id: stored.contract_id,
                                revision: stored.revision,
                                state: stored.state,
                                document: doc,
                                digest: stored.document_digest,
                                shared_layout_preview,
                            },
                        )
                        .await
                    }
                    Err(error) => write_frame(stream, &PeerResponse::Error { error }).await,
                }
            }
            Ok(None) => {
                if let Ok(Some(tombstone)) = self
                    .store
                    .get_contract_tombstone(&contract_id, revision)
                    .await
                {
                    if tombstone.source_device_id == *authenticated_peer_id
                        || tombstone.target_device_id == *authenticated_peer_id
                    {
                        let code = if tombstone.terminal_state == ContractState::Revoked {
                            ErrorCode::Revoked
                        } else {
                            ErrorCode::ContractMismatch
                        };
                        write_frame(
                            stream,
                            &PeerResponse::Error {
                                error: CoreError::new(
                                    code,
                                    format!(
                                        "Contract revision was {} and removed on peer",
                                        tombstone.terminal_state.as_str()
                                    ),
                                ),
                            },
                        )
                        .await?;
                        return Ok(());
                    }
                }
                write_frame(
                    stream,
                    &PeerResponse::Error {
                        error: CoreError::new(
                            ErrorCode::NotFound,
                            "Contract revision not found on peer",
                        ),
                    },
                )
                .await
            }
            Err(error) => write_frame(stream, &PeerResponse::Error { error }).await,
        }
    }

    pub(super) async fn handle_notify_contract_state(
        &self,
        stream: &mut tokio_rustls::server::TlsStream<TcpStream>,
        authenticated_peer_id: &DeviceId,
        contract_id: ContractId,
        revision: u64,
        state: ContractState,
    ) -> Result<(), CoreError> {
        let _gate = self.archive.commit_revocation_gate().lock().await;
        let cm = ContractManager::new(self.store.clone());
        match cm
            .apply_remote_terminal_state(
                &contract_id,
                revision,
                authenticated_peer_id,
                state,
                authenticated_peer_id.as_str(),
            )
            .await
        {
            Ok(_) => {
                self.emit_event(
                    "contract",
                    "contract_state_notified",
                    CoreEventPayload::ContractsChanged {
                        contract_id: Some(contract_id.clone()),
                        reason: "contract_state_notified".to_string(),
                    },
                );
                self.emit_feed_updated().await;
                write_frame(
                    stream,
                    &PeerResponse::ContractStateAcknowledged {
                        contract_id,
                        revision,
                        state,
                    },
                )
                .await
            }
            Err(error) => write_frame(stream, &PeerResponse::Error { error }).await,
        }
    }

    pub(super) async fn handle_reconcile_contracts(
        &self,
        stream: &mut tokio_rustls::server::TlsStream<TcpStream>,
        remote_tcp_addr: SocketAddr,
        authenticated_peer_id: &DeviceId,
        contracts: Vec<ContractStateSummary>,
        sender_peer_port: Option<u16>,
        direct_link_credentials: Option<DirectLinkCredentialPair>,
    ) -> Result<(), CoreError> {
        // 0. Passive address learning: update mTLS-authenticated peer's live IP:port
        // Guard Wi-Fi Direct (`192.168.49.0/24`) addresses into ephemeral routing only
        // so Direct Link sessions never clobber persisted home-Wi-Fi endpoints.
        if let Some(port) = sender_peer_port.filter(|&p| p > 0) {
            if is_wifi_direct_ipv4(remote_tcp_addr.ip()) {
                if let Some(ref ephemeral) = self.ephemeral_peer_endpoints {
                    if let Ok(Some(peer_rec)) =
                        self.store.get_trusted_peer(authenticated_peer_id).await
                    {
                        if !peer_rec.revoked {
                            let observed_sock = SocketAddr::new(remote_tcp_addr.ip(), port);
                            ephemeral
                                .write()
                                .await
                                .insert(authenticated_peer_id.clone(), observed_sock);
                        }
                    }
                }
            } else {
                let observed = format!("{}:{}", remote_tcp_addr.ip(), port);
                if let Ok(Some(mut peer_rec)) =
                    self.store.get_trusted_peer(authenticated_peer_id).await
                {
                    if !peer_rec.revoked
                        && peer_rec.endpoint_addr.as_deref() != Some(observed.as_str())
                    {
                        peer_rec.endpoint_addr = Some(observed);
                        let _ = self.store.upsert_trusted_peer(&peer_rec).await;
                    }
                }
            }
        }

        // 0b. Bidirectional Direct Link credential exchange over pinned mTLS (ADR-0005):
        // Save authenticated peer's Direct Link credentials so either phone can become
        // Host with 1-tap reconnect after a single QR scan (or normal Wi-Fi pairing).
        if let Some(ref peer_direct_creds) = direct_link_credentials {
            let _ = crate::management::handlers_peers::save_peer_direct_link_credentials_if_changed(
                self.identity_mgr.credentials().as_ref(),
                authenticated_peer_id,
                peer_direct_creds,
            )
            .await;
        }
        let local_direct_creds =
            crate::management::handlers_peers::load_local_direct_link_credentials(
                self.identity_mgr.credentials().as_ref(),
                cfg!(target_os = "android"),
            )
            .await
            .ok()
            .flatten();

        // 1. Apply any authoritative terminal states reported by the authenticated peer
        let cm = ContractManager::new(self.store.clone());
        for remote in &contracts {
            if matches!(
                remote.state,
                ContractState::Revoked | ContractState::Rejected
            ) {
                let _gate = self.archive.commit_revocation_gate().lock().await;
                let _ = cm
                    .apply_remote_terminal_state(
                        &remote.contract_id,
                        remote.revision,
                        authenticated_peer_id,
                        remote.state,
                        authenticated_peer_id.as_str(),
                    )
                    .await;
            }
        }

        // 2. Reply with all local contracts + tombstones shared with this peer
        let mut local_states = Vec::new();
        if let Ok(revs) = self
            .store
            .list_contract_revisions_for_peer(authenticated_peer_id)
            .await
        {
            for rev in revs {
                local_states.push(ContractStateSummary {
                    contract_id: rev.contract_id,
                    revision: rev.revision,
                    state: rev.state,
                    document_digest: rev.document_digest,
                });
            }
        }
        if let Ok(tombstones) = self
            .store
            .list_contract_tombstones_for_peer(authenticated_peer_id)
            .await
        {
            for t in tombstones {
                local_states.push(ContractStateSummary {
                    contract_id: t.contract_id,
                    revision: t.revision,
                    state: t.terminal_state,
                    document_digest: t.document_digest,
                });
            }
        }

        // 3. Include any queued receiver-initiated refresh requests targeting this sender
        //    so offline/Android senders pick them up automatically on Wi-Fi reconnect (ADR-0002 D5.2 Step 4).
        let mut pending_refresh_requests = Vec::new();
        if let Ok(queued) = self
            .store
            .list_queued_refresh_requests_for_peer(authenticated_peer_id)
            .await
        {
            for (req, items) in queued {
                if let Ok(Some(rev)) = self
                    .store
                    .get_contract_revision(&req.contract_id, req.contract_revision)
                    .await
                {
                    let missing_items = items
                        .into_iter()
                        .filter(|i| !matches!(i.state, crate::domain::RefreshItemState::Refreshed))
                        .map(|i| RefreshItemDescriptor {
                            original_delivery_id: i.original_delivery_id,
                            mapping_id: i.mapping_id,
                            archive_entry_id: i.archive_entry_id,
                            expected_content_digest: i.expected_content_digest,
                            expected_byte_len: i.expected_byte_len,
                        })
                        .collect::<Vec<_>>();
                    if !missing_items.is_empty() {
                        pending_refresh_requests.push(PendingRefreshNotice {
                            refresh_request_id: req.refresh_request_id,
                            contract_id: req.contract_id,
                            contract_revision: req.contract_revision,
                            contract_digest: rev.document_digest,
                            missing_items,
                        });
                    }
                }
            }
        }

        write_frame(
            stream,
            &PeerResponse::ReconcileContractsResult {
                contracts: local_states,
                pending_refresh_requests,
                direct_link_credentials: local_direct_creds,
            },
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) async fn handle_request_contract_refresh(
        &self,
        stream: &mut tokio_rustls::server::TlsStream<TcpStream>,
        local_identity: &DeviceIdentity,
        authenticated_peer_id: &DeviceId,
        refresh_request_id: RefreshRequestId,
        contract_id: ContractId,
        contract_revision: u64,
        contract_digest: ContentDigest,
        missing_items: Vec<RefreshItemDescriptor>,
    ) -> Result<(), CoreError> {
        let Some(ref transfer_engine) = self.transfer_engine else {
            write_frame(
                stream,
                &PeerResponse::Error {
                    error: CoreError::new(
                        ErrorCode::UnsupportedCapability,
                        "Sender refresh fulfillment is not enabled on this peer",
                    ),
                },
            )
            .await?;
            return Ok(());
        };
        match transfer_engine
            .assess_refresh_request_as_sender(
                authenticated_peer_id,
                &refresh_request_id,
                &contract_id,
                contract_revision,
                &contract_digest,
                &missing_items,
            )
            .await
        {
            Ok((report, prepared)) => {
                write_frame(stream, &report).await?;
                if !prepared.is_empty() {
                    // Resolve receiver's mTLS listening address from trusted_peers
                    let receiver_addr_opt = self
                        .store
                        .get_trusted_peer(authenticated_peer_id)
                        .await
                        .ok()
                        .flatten()
                        .and_then(|p| p.endpoint_addr)
                        .and_then(|s| s.parse::<SocketAddr>().ok());
                    if let Some(receiver_addr) = receiver_addr_opt {
                        let engine = transfer_engine.clone();
                        let id_mgr = self.identity_mgr.clone();
                        let local_id = local_identity.clone();
                        let peer_id = authenticated_peer_id.clone();
                        tokio::spawn(async move {
                            if let Err(err) = engine
                                .run_refresh_mtls_delivery_session(
                                    &id_mgr,
                                    &local_id,
                                    &peer_id,
                                    receiver_addr,
                                    &prepared,
                                    &CancellationFlag::new(),
                                )
                                .await
                            {
                                tracing::warn!(
                                    peer_id = %peer_id,
                                    error = %err.message,
                                    "Background sender refresh delivery session failed"
                                );
                            }
                        });
                    }
                }
                Ok(())
            }
            Err(error) => write_frame(stream, &PeerResponse::Error { error }).await,
        }
    }

    pub(super) async fn handle_confirm_contract_revision(
        &self,
        stream: &mut tokio_rustls::server::TlsStream<TcpStream>,
        authenticated_peer_id: &DeviceId,
        contract_id: ContractId,
        revision: u64,
        confirmed_digest: ContentDigest,
    ) -> Result<(), CoreError> {
        let cm = ContractManager::new(self.store.clone());
        match cm
            .target_activate_confirmed_revision(
                &contract_id,
                revision,
                &confirmed_digest,
                authenticated_peer_id.as_str(),
            )
            .await
        {
            Ok(stored) => {
                write_frame(
                    stream,
                    &PeerResponse::ContractRevisionActivated {
                        contract_id: stored.contract_id,
                        revision: stored.revision,
                        digest: stored.document_digest,
                    },
                )
                .await
            }
            Err(error) => write_frame(stream, &PeerResponse::Error { error }).await,
        }
    }

    pub(super) async fn handle_push_target_approval(
        &self,
        stream: &mut tokio_rustls::server::TlsStream<TcpStream>,
        authenticated_peer_id: &DeviceId,
        completed_document: ContractDocument,
        target_digest: ContentDigest,
    ) -> Result<(), CoreError> {
        if completed_document.target_device_id != *authenticated_peer_id
            || completed_document.source_device_id != self.local_device_id().await
        {
            write_frame(
                stream,
                &PeerResponse::Error {
                    error: CoreError::new(
                        ErrorCode::Unauthorized,
                        "Target approval device IDs do not match authenticated session",
                    ),
                },
            )
            .await?;
            return Ok(());
        }
        let cm = ContractManager::new(self.store.clone());
        let caps = self.capabilities.read().await.clone();
        match cm
            .source_process_target_approval(
                &completed_document,
                &target_digest,
                &caps,
                authenticated_peer_id.as_str(),
            )
            .await
        {
            Ok(AutoActivationOutcome::Activated(stored)) => {
                if let Some(ref te) = self.transfer_engine {
                    let _ = te
                        .capture_activation_baseline_if_needed(
                            &stored.contract_id,
                            stored.revision,
                            &CancellationFlag::new(),
                        )
                        .await;
                }
                self.emit_event(
                    "contract",
                    "contract_activated_by_target",
                    CoreEventPayload::ContractsChanged {
                        contract_id: Some(stored.contract_id.clone()),
                        reason: "contract_activated_by_target".to_string(),
                    },
                );
                self.emit_feed_updated().await;
                write_frame(
                    stream,
                    &PeerResponse::TargetApprovalOutcome {
                        contract_id: stored.contract_id,
                        revision: stored.revision,
                        activated: true,
                        confirmed_digest: Some(stored.document_digest),
                        state: stored.state,
                    },
                )
                .await
            }
            Ok(AutoActivationOutcome::NeedsConfirmation(stored)) => {
                self.emit_event(
                    "contract",
                    "contract_needs_confirmation",
                    CoreEventPayload::ContractsChanged {
                        contract_id: Some(stored.contract_id.clone()),
                        reason: "contract_needs_confirmation".to_string(),
                    },
                );
                self.emit_feed_updated().await;
                write_frame(
                    stream,
                    &PeerResponse::TargetApprovalOutcome {
                        contract_id: stored.contract_id,
                        revision: stored.revision,
                        activated: false,
                        confirmed_digest: None,
                        state: stored.state,
                    },
                )
                .await
            }
            Err(error) => write_frame(stream, &PeerResponse::Error { error }).await,
        }
    }
}
