use super::PeerTargetServer;
use crate::contracts::{
    validate_protocol_version, ContractManager, ContractProposal, CURRENT_PROTOCOL_VERSION,
};
use crate::discovery::is_wifi_direct_ipv4;
use crate::domain::{ContractId, ContractState, CoreError, DeviceId, ErrorCode, RefreshRequestId};
use crate::identity::DeviceIdentity;
use crate::management::CoreEventPayload;
use crate::platform::CancellationFlag;
use crate::protocol::{
    write_frame, ContractStateSummary, DirectLinkCredentialPair, PeerResponse,
    PendingRefreshNotice, RefreshItemDescriptor,
};
use std::net::SocketAddr;
use tokio::net::TcpStream;

impl PeerTargetServer {
    pub(super) async fn handle_ping(
        &self,
        stream: &mut tokio_rustls::server::TlsStream<TcpStream>,
    ) -> Result<(), CoreError> {
        let avail = self
            .archive
            .target_adapter()
            .available_space_bytes()
            .await
            .ok()
            .flatten();
        write_frame(
            stream,
            &PeerResponse::Pong {
                device_id: self.local_device_id().await,
                protocol_version: CURRENT_PROTOCOL_VERSION,
                available_capacity_bytes: avail,
            },
        )
        .await
    }

    pub(super) async fn handle_submit_contract_proposal(
        &self,
        stream: &mut tokio_rustls::server::TlsStream<TcpStream>,
        authenticated_peer_id: &DeviceId,
        proposal: ContractProposal,
    ) -> Result<(), CoreError> {
        if let Err(error) = validate_protocol_version(proposal.protocol_version) {
            return write_frame(stream, &PeerResponse::Error { error }).await;
        }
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
        let cm = ContractManager::new(self.store.clone());
        match cm
            .record_inbound_proposal(&proposal, authenticated_peer_id.as_str())
            .await
        {
            Ok(stored) => {
                let mapping_label = Some(stored.label.clone());
                let label_display = if stored.label.is_empty() {
                    if stored.one_time {
                        "Files"
                    } else {
                        "Folder"
                    }
                } else {
                    stored.label.as_str()
                };
                let (title, detail) = if stored.one_time {
                    let count_part = stored
                        .one_time_file_count
                        .map(|n| format!("{n} {}", if n == 1 { "file" } else { "files" }));
                    let size_part = stored.one_time_total_bytes.map(format_human_bytes);
                    let meta_summary = match (count_part, size_part) {
                        (Some(c), Some(s)) => format!("{c} · {s} — tap Accept to save."),
                        (Some(c), None) => format!("{c} — tap Accept to save."),
                        _ => "Tap Accept to save files.".to_string(),
                    };
                    (
                        format!("One-time send: \"{label_display}\""),
                        Some(meta_summary),
                    )
                } else {
                    (
                        format!("Invited to receive \"{label_display}\""),
                        Some("Pick a destination folder to start receiving.".to_string()),
                    )
                };
                let mut payload = serde_json::json!({
                    "contract_id": stored.contract_id.as_str(),
                    "one_time": stored.one_time,
                });
                if let Some(cnt) = stored.one_time_file_count {
                    payload["file_count"] = serde_json::json!(cnt);
                }
                if let Some(bytes) = stored.one_time_total_bytes {
                    payload["total_bytes"] = serde_json::json!(bytes);
                }
                let _ = self
                    .store
                    .record_sync_feed_event(&crate::persistence::NewSyncFeedEvent {
                        event_kind: "proposal_incoming".to_string(),
                        direction: crate::domain::SyncFeedDirection::Incoming,
                        severity: crate::domain::SyncFeedSeverity::Warning,
                        action_state: crate::domain::SyncFeedActionState::Open,
                        dedup_key: Some(format!("proposal:{}", stored.contract_id.as_str())),
                        peer_device_id: Some(stored.source_device_id.clone()),
                        contract_id: Some(stored.contract_id.clone()),
                        mapping_label: mapping_label.clone(),
                        title,
                        detail,
                        payload_json: payload.to_string(),
                    })
                    .await;
                self.emit_event(
                    "contract",
                    "proposal_received",
                    CoreEventPayload::ContractsChanged {
                        contract_id: Some(stored.contract_id.clone()),
                        reason: "proposal_received".to_string(),
                    },
                );
                self.emit_feed_updated().await;
                write_frame(
                    stream,
                    &PeerResponse::ContractProposalRecorded {
                        contract_id: stored.contract_id,
                    },
                )
                .await
            }
            Err(error) => write_frame(stream, &PeerResponse::Error { error }).await,
        }
    }

    pub(super) async fn handle_accept_contract(
        &self,
        stream: &mut tokio_rustls::server::TlsStream<TcpStream>,
        authenticated_peer_id: &DeviceId,
        protocol_version: u32,
        contract_id: ContractId,
        shared_layout_preview: Option<String>,
    ) -> Result<(), CoreError> {
        if let Err(error) = validate_protocol_version(protocol_version) {
            return write_frame(stream, &PeerResponse::Error { error }).await;
        }
        let cm = ContractManager::new(self.store.clone());
        match cm
            .source_accept_contract(
                &contract_id,
                authenticated_peer_id,
                shared_layout_preview,
                authenticated_peer_id.as_str(),
            )
            .await
        {
            Ok(stored) => {
                if let Some(ref te) = self.transfer_engine {
                    let _ = te
                        .capture_activation_baseline_if_needed(
                            &stored.contract_id,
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
                if let Some(ref sched) = self.scheduler_state {
                    sched.notify_wake(crate::scheduler::SchedulerWakeEvent::ContractsUpdated);
                    sched.notify_wake(crate::scheduler::SchedulerWakeEvent::TriggerSyncNow {
                        contract_id: stored.contract_id.clone(),
                        respond: None,
                    });
                }
                write_frame(
                    stream,
                    &PeerResponse::ContractAccepted {
                        contract_id: stored.contract_id,
                        state: stored.state,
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
        state: ContractState,
    ) -> Result<(), CoreError> {
        let _gate = self.archive.commit_revocation_gate().lock().await;
        let cm = ContractManager::new(self.store.clone());
        match cm
            .apply_remote_terminal_state(
                &contract_id,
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
                    &PeerResponse::ContractStateAcknowledged { contract_id, state },
                )
                .await
            }
            Err(error) => write_frame(stream, &PeerResponse::Error { error }).await,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) async fn handle_reconcile_contracts(
        &self,
        stream: &mut tokio_rustls::server::TlsStream<TcpStream>,
        remote_tcp_addr: SocketAddr,
        authenticated_peer_id: &DeviceId,
        protocol_version: u32,
        contracts: Vec<ContractStateSummary>,
        sender_peer_port: Option<u16>,
        direct_link_credentials: Option<DirectLinkCredentialPair>,
    ) -> Result<(), CoreError> {
        if let Err(error) = validate_protocol_version(protocol_version) {
            return write_frame(stream, &PeerResponse::Error { error }).await;
        }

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

        // 0b. Bidirectional Direct Link credential exchange over pinned mTLS (ADR-0005)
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

        // 1. Apply any authoritative terminal states or target acceptances reported by peer
        let cm = ContractManager::new(self.store.clone());
        let local_id = self.local_device_id().await;
        let mut any_changed = false;
        for remote in &contracts {
            if matches!(
                remote.state,
                ContractState::Revoked | ContractState::Rejected | ContractState::Completed
            ) {
                let _gate = self.archive.commit_revocation_gate().lock().await;
                if cm
                    .apply_remote_terminal_state(
                        &remote.contract_id,
                        authenticated_peer_id,
                        remote.state,
                        authenticated_peer_id.as_str(),
                    )
                    .await
                    .unwrap_or(false)
                {
                    any_changed = true;
                }
            } else if remote.state == ContractState::Active {
                if let Ok(Some(local_contract)) =
                    self.store.get_contract(&remote.contract_id).await
                {
                    if local_contract.source_device_id == local_id
                        && local_contract.target_device_id == *authenticated_peer_id
                        && local_contract.state == ContractState::Proposed
                    {
                        if let Ok(active) = cm
                            .source_accept_contract(
                                &remote.contract_id,
                                authenticated_peer_id,
                                remote.shared_layout_preview.clone(),
                                "reconcile_inbound_accept",
                            )
                            .await
                        {
                            if let Some(ref te) = self.transfer_engine {
                                let _ = te
                                    .capture_activation_baseline_if_needed(
                                        &active.contract_id,
                                        &CancellationFlag::new(),
                                    )
                                    .await;
                            }
                            any_changed = true;
                        }
                    }
                }
            }
        }
        if any_changed {
            self.emit_event(
                "contract",
                "contracts_reconciled_inbound",
                CoreEventPayload::ContractsChanged {
                    contract_id: None,
                    reason: "contracts_reconciled_inbound".to_string(),
                },
            );
        }

        // 2. Reply with all local contracts + tombstones shared with this peer
        let mut local_states = Vec::new();
        if let Ok(local_contracts) = self
            .store
            .list_contracts_for_peer(authenticated_peer_id)
            .await
        {
            for c in local_contracts {
                let shared_layout_preview = if c.target_device_id == local_id {
                    self.store
                        .get_contract_local_routing_policy(&c.contract_id)
                        .await
                        .ok()
                        .flatten()
                        .filter(|p| p.share_layout_preview_with_sender)
                        .map(|p| p.routing_rule.template)
                } else {
                    None
                };
                local_states.push(ContractStateSummary {
                    contract_id: c.contract_id,
                    state: c.state,
                    shared_layout_preview,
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
                    state: t.terminal_state,
                    shared_layout_preview: None,
                });
            }
        }

        // 3. Include any queued receiver-initiated refresh requests targeting this sender
        let mut pending_refresh_requests = Vec::new();
        if let Ok(queued) = self
            .store
            .list_queued_refresh_requests_for_peer(authenticated_peer_id)
            .await
        {
            for (req, items) in queued {
                let missing_items = items
                    .into_iter()
                    .filter(|i| !matches!(i.state, crate::domain::RefreshItemState::Refreshed))
                    .map(|i| RefreshItemDescriptor {
                        original_delivery_id: i.original_delivery_id,
                        archive_entry_id: i.archive_entry_id,
                        expected_content_digest: i.expected_content_digest,
                        expected_byte_len: i.expected_byte_len,
                    })
                    .collect::<Vec<_>>();
                if !missing_items.is_empty() {
                    pending_refresh_requests.push(PendingRefreshNotice {
                        refresh_request_id: req.refresh_request_id,
                        contract_id: req.contract_id,
                        missing_items,
                    });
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
        protocol_version: u32,
        refresh_request_id: RefreshRequestId,
        contract_id: ContractId,
        missing_items: Vec<RefreshItemDescriptor>,
    ) -> Result<(), CoreError> {
        if let Err(error) = validate_protocol_version(protocol_version) {
            return write_frame(stream, &PeerResponse::Error { error }).await;
        }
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

        // Serialize concurrent refresh requests per ContractId to prevent sender I/O amplification (ADR-0010 D5).
        struct ActiveRefreshGuard {
            set: std::sync::Arc<std::sync::Mutex<std::collections::HashSet<ContractId>>>,
            contract_id: ContractId,
        }
        impl Drop for ActiveRefreshGuard {
            fn drop(&mut self) {
                if let Ok(mut guard) = self.set.lock() {
                    guard.remove(&self.contract_id);
                }
            }
        }

        let inserted = {
            let mut active = self
                .active_refresh_contracts
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            active.insert(contract_id.clone())
        };
        if !inserted {
            return write_frame(
                stream,
                &PeerResponse::Error {
                    error: CoreError::new(
                        ErrorCode::Conflict,
                        "A refresh request is already in progress for this sync",
                    ),
                },
            )
            .await;
        }
        let refresh_guard = ActiveRefreshGuard {
            set: self.active_refresh_contracts.clone(),
            contract_id: contract_id.clone(),
        };

        match transfer_engine
            .assess_refresh_request_as_sender(
                authenticated_peer_id,
                &refresh_request_id,
                &contract_id,
                &missing_items,
            )
            .await
        {
            Ok((report, prepared)) => {
                write_frame(stream, &report).await?;
                if !prepared.is_empty() {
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
                            let _guard = refresh_guard;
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
}

fn format_human_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}
