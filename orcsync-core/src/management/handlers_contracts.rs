use super::location::normalize_location_key;
use super::{
    ManagementRequest, ManagementResponse, OrcsyncAgent, SETTING_KEY_LOCAL_SOURCE_PATHS,
    SETTING_KEY_PINNED_FILE_COLLECTIONS,
};
use crate::contracts::{ContractManager, ContractProposal, CURRENT_PROTOCOL_VERSION};
use crate::discovery::is_wifi_direct_ipv4;
use crate::domain::{
    CollectionId, ContractId, ContractState, CoreError, DeviceId, ErrorCode, MigrationJobStatus,
    PeerReachabilityState, RenameHandlingPolicy, SelectionStartMode,
};
use crate::persistence::ContractRecord;
use crate::platform::{
    build_pinned_source_files, CancellationFlag, PinnedFilesSourceAdapter, ProviderEntryRef,
    SourceAdapter,
};
use crate::protocol::{ContractStateSummary, PeerRequest, PeerResponse};
use chrono::Utc;
use std::collections::BTreeSet;
use std::time::Duration;

impl OrcsyncAgent {
    pub(super) async fn dispatch_contracts(
        &self,
        req: ManagementRequest,
        actor: &str,
        _cancel: &CancellationFlag,
    ) -> Result<ManagementResponse, CoreError> {
        let cm = ContractManager::new(self.store.clone());
        match req {
            ManagementRequest::PingPeer { peer_device_id } => {
                let peer_addr = self.resolve_peer_socket_addr(&peer_device_id).await?;
                let id = self.identity.read().await.clone();
                let resp = self
                    .transfer
                    .send_peer_request(
                        &self.identity_mgr,
                        &id,
                        &peer_device_id,
                        peer_addr,
                        &PeerRequest::Ping,
                    )
                    .await?;
                match resp {
                    PeerResponse::Pong {
                        device_id,
                        protocol_version,
                        available_capacity_bytes,
                    } => {
                        let reachability = if is_wifi_direct_ipv4(peer_addr.ip()) {
                            PeerReachabilityState::OnlineDirect
                        } else {
                            PeerReachabilityState::OnlineWifi
                        };
                        self.scheduler_state.reachability().record_verified_online(
                            &peer_device_id,
                            reachability,
                            Some(peer_addr.to_string()),
                        );
                        // Also reconcile contract states automatically when a peer is reachable
                        let _ = self.reconcile_contracts_with_peer(&peer_device_id).await;
                        Ok(ManagementResponse::PeerPong {
                            peer_device_id: device_id,
                            protocol_version,
                            available_capacity_bytes,
                        })
                    }
                    _ => Err(CoreError::new(
                        ErrorCode::PeerUnavailable,
                        "Unexpected response to Ping",
                    )),
                }
            }
            ManagementRequest::ListContracts => {
                let items = self.store.list_all_contracts().await?;
                Ok(ManagementResponse::Contracts { items })
            }
            ManagementRequest::SubmitProposalToPeer { contract_id } => {
                let stored = self
                    .store
                    .get_contract(&contract_id)
                    .await?
                    .ok_or_else(|| CoreError::new(ErrorCode::NotFound, "Contract not found"))?;
                let proposal = ContractProposal::from_record(&stored);
                let peer_addr = self
                    .resolve_peer_socket_addr(&stored.target_device_id)
                    .await?;
                let id = self.identity.read().await.clone();
                let resp = self
                    .transfer
                    .send_peer_request(
                        &self.identity_mgr,
                        &id,
                        &stored.target_device_id,
                        peer_addr,
                        &PeerRequest::SubmitContractProposal { proposal },
                    )
                    .await?;
                match resp {
                    PeerResponse::ContractProposalRecorded { .. } => {
                        self.emit_event("contract", "proposal_submitted_to_peer");
                        Ok(ManagementResponse::Contract(stored))
                    }
                    _ => Err(CoreError::new(
                        ErrorCode::PeerUnavailable,
                        "Unexpected response to SubmitContractProposal",
                    )),
                }
            }
            ManagementRequest::GetContractLocalPolicy { contract_id } => {
                let binding = self.store.get_contract_binding(&contract_id).await?;
                let destination_root = binding
                    .and_then(|(_, tgt)| tgt)
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty() && s != "default_archive");
                let policy = self
                    .store
                    .get_contract_local_routing_policy(&contract_id)
                    .await?;
                let migration = self.migration.get_contract_status(&contract_id).await.ok();
                Ok(ManagementResponse::ContractLocalPolicy {
                    contract_id,
                    destination_root,
                    policy,
                    migration,
                })
            }
            ManagementRequest::UpdateContractLocalPolicy {
                contract_id,
                destination_root,
                preset_id,
                routing_rule,
                share_layout_preview_with_sender,
                collision_policy,
                max_accepted_file_bytes,
                clear_max_accepted_file_bytes,
            } => {
                let latest = self
                    .store
                    .get_contract(&contract_id)
                    .await?
                    .ok_or_else(|| CoreError::new(ErrorCode::NotFound, "Contract not found"))?;

                let (saved, any_storage_policy_changed) = {
                    let _gate = self.archive.commit_revocation_gate().lock().await;

                    if let Some(ref dest) = destination_root {
                        let trimmed = dest.trim().to_string();
                        let normalized = if trimmed.is_empty() || trimmed == "default_archive" {
                            if self.require_saf_targets_only {
                                let default_root = self.archive.default_root_identifier();
                                self.validate_destination_root_policy(&default_root)?
                            } else {
                                "default_archive".to_string()
                            }
                        } else {
                            self.validate_destination_root_policy(&trimmed)?;
                            let adapter = self.archive.adapter_for_root(&trimmed).await?;
                            adapter.root_identifier()
                        };
                        let effective_check_root = if normalized == "default_archive" {
                            self.archive.default_root_identifier()
                        } else {
                            normalized.clone()
                        };
                        if !latest.one_time {
                            self.check_same_peer_cycle_overlap(
                                &latest.source_device_id,
                                &effective_check_root,
                                false,
                                Some(&contract_id),
                            )
                            .await?;
                        }
                        self.store
                            .bind_contract_local(&contract_id, None, Some(&normalized))
                            .await?;
                    }

                    let existing = self
                        .store
                        .get_contract_local_routing_policy(&contract_id)
                        .await?;
                    let next_rule = routing_rule
                        .clone()
                        .or_else(|| existing.as_ref().map(|e| e.routing_rule.clone()))
                        .unwrap_or_default();
                    let next_preset = preset_id
                        .clone()
                        .or_else(|| existing.as_ref().and_then(|e| e.preset_id.clone()));
                    let next_share = if latest.one_time {
                        false
                    } else {
                        share_layout_preview_with_sender.unwrap_or_else(|| {
                            existing
                                .as_ref()
                                .map(|e| e.share_layout_preview_with_sender)
                                .unwrap_or(false)
                        })
                    };
                    let max_accepted_update = if clear_max_accepted_file_bytes {
                        Some(None)
                    } else if let Some(bytes) = max_accepted_file_bytes {
                        Some(Some(bytes))
                    } else {
                        None
                    };
                    let saved = self
                        .store
                        .upsert_contract_local_routing_policy_full(
                            &contract_id,
                            next_preset.as_deref(),
                            &next_rule,
                            next_share,
                            collision_policy,
                            max_accepted_update,
                        )
                        .await?;
                    let active_root = self
                        .migration
                        .resolve_active_destination_root(&contract_id)
                        .await?;
                    let (_, changed) = self
                        .migration
                        .record_policy_change(
                            &contract_id,
                            Some(&active_root),
                            next_preset.as_deref(),
                            &next_rule,
                        )
                        .await?;
                    (saved, changed)
                };

                let migration = if any_storage_policy_changed {
                    self.migration_coordinator
                        .cancel_and_wait_for_idle(&contract_id, Duration::from_secs(5))
                        .await;
                    let mut summary = self.migration.validate_contract(&contract_id, false).await?;
                    if let Some(ref mut job) = summary.job {
                        if job.status == MigrationJobStatus::OutOfSync {
                            let jid = job.job_id.clone();
                            let _ = self.migration.start_background_migration(jid).await?;
                            job.status = MigrationJobStatus::Migrating;
                            summary.sync_state = "migrating".to_string();
                        }
                    }
                    Some(summary)
                } else {
                    self.migration.get_contract_status(&contract_id).await.ok()
                };

                let effective_dest = self
                    .store
                    .get_contract_binding(&contract_id)
                    .await?
                    .and_then(|(_, tgt)| tgt)
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty() && s != "default_archive");
                self.emit_event("contract", "contract_local_policy_updated");
                Ok(ManagementResponse::ContractLocalPolicy {
                    contract_id,
                    destination_root: effective_dest,
                    policy: Some(saved),
                    migration,
                })
            }
            ManagementRequest::ProposeContract {
                contract_id,
                target_device_id,
                source_collection_id,
                label,
                selection_start_mode,
                rename_policy,
                include_extensions,
                max_file_bytes,
                expires_at,
            } => {
                let cid = contract_id.unwrap_or_else(ContractId::generate);
                let local_device_id = self.identity.read().await.metadata.device_id.clone();

                // Layer-1 same-peer cycle guard (ADR-0006 D4): block sharing a folder that overlaps
                // an existing receiving destination from the same peer.
                let source_paths = self.local_source_paths.read().await.clone();
                let source_adapters = self.source_adapters.read().await.clone();
                let candidate_root = source_paths.get(&source_collection_id).cloned().or_else(|| {
                    source_adapters
                        .get(&source_collection_id)
                        .and_then(|a| a.root_identifier())
                });
                if let Some(root) = candidate_root {
                    self.check_same_peer_cycle_overlap(
                        &target_device_id,
                        &root,
                        true,
                        Some(&cid),
                    )
                    .await?;
                }

                let proposal = ContractProposal {
                    protocol_version: CURRENT_PROTOCOL_VERSION,
                    contract_id: cid,
                    source_device_id: local_device_id,
                    target_device_id,
                    label,
                    selection_start_mode,
                    rename_policy,
                    include_extensions,
                    max_file_bytes,
                    expires_at,
                    one_time: false,
                    one_time_file_count: None,
                    one_time_total_bytes: None,
                };
                let stored = cm
                    .propose_contract(&proposal, &source_collection_id, actor)
                    .await?;
                self.emit_event("contract", "contract_proposed");
                Ok(ManagementResponse::Contract(stored))
            }
            ManagementRequest::ProposeOneTimeSend {
                contract_id,
                target_device_id,
                label,
                files,
                expires_at,
            } => {
                let pinned_files = build_pinned_source_files(&files)?;
                let saf_bridge = self.saf_bridge.read().await.clone();
                let adapter = std::sync::Arc::new(PinnedFilesSourceAdapter::new(
                    pinned_files.clone(),
                    saf_bridge,
                ));

                // Validate every selected file is currently readable and compute preview count + bytes.
                let mut total_bytes: u64 = 0;
                for entry in &pinned_files {
                    let stat = adapter
                        .stat_entry(&ProviderEntryRef(entry.source_uri_or_path.clone()))
                        .await?;
                    total_bytes = total_bytes.saturating_add(stat.byte_len);
                }

                let resolved_label = if label.trim().is_empty() {
                    if pinned_files.len() == 1 {
                        pinned_files[0].relative_path.clone()
                    } else {
                        format!("{} files", pinned_files.len())
                    }
                } else {
                    label.trim().to_string()
                };

                let col_id = CollectionId::generate();
                self.store
                    .register_source_collection(&col_id, &resolved_label, "pinned_files")
                    .await?;
                self.source_adapters
                    .write()
                    .await
                    .insert(col_id.clone(), adapter);
                {
                    let mut pinned_map = self.pinned_file_collections.write().await;
                    pinned_map.insert(col_id.clone(), pinned_files.clone());
                    self.store
                        .set_node_setting(SETTING_KEY_PINNED_FILE_COLLECTIONS, &*pinned_map)
                        .await?;
                }

                let cid = contract_id.unwrap_or_else(ContractId::generate);
                let local_device_id = self.identity.read().await.metadata.device_id.clone();
                let default_expiry =
                    expires_at.or_else(|| Some(Utc::now() + chrono::Duration::days(7)));
                let proposal = ContractProposal {
                    protocol_version: CURRENT_PROTOCOL_VERSION,
                    contract_id: cid,
                    source_device_id: local_device_id,
                    target_device_id,
                    label: resolved_label,
                    selection_start_mode: SelectionStartMode::IncludeExisting,
                    rename_policy: RenameHandlingPolicy::CreateNewEntry,
                    include_extensions: Vec::new(),
                    max_file_bytes: None,
                    expires_at: default_expiry,
                    one_time: true,
                    one_time_file_count: Some(pinned_files.len() as u64),
                    one_time_total_bytes: Some(total_bytes),
                };
                let stored = cm.propose_contract(&proposal, &col_id, actor).await?;
                self.emit_event("contract", "one_time_contract_proposed");
                Ok(ManagementResponse::Contract(stored))
            }
            ManagementRequest::TargetApproveContract {
                contract_id,
                destination_root,
                routing_rule,
                preset_id,
                share_layout_preview_with_sender,
                collision_policy,
                max_accepted_file_bytes,
            } => {
                let existing = self
                    .store
                    .get_contract(&contract_id)
                    .await?
                    .ok_or_else(|| CoreError::new(ErrorCode::NotFound, "Contract not found"))?;

                // Validate and materialize a concrete destination root so changing the default
                // destination later never shifts already-approved syncs (ADR-0003 D3.2).
                let default_root = self.archive.default_root_identifier();
                let raw = destination_root.as_deref().map(str::trim).unwrap_or("");
                let concrete = if raw.is_empty() || raw == "default_archive" {
                    self.validate_destination_root_policy(&default_root)?;
                    default_root.clone()
                } else {
                    self.validate_destination_root_policy(raw)?;
                    let adapter = self.archive.adapter_for_root(raw).await?;
                    adapter.root_identifier()
                };
                if !existing.one_time {
                    self.check_same_peer_cycle_overlap(
                        &existing.source_device_id,
                        &concrete,
                        false,
                        Some(&contract_id),
                    )
                    .await?;
                }

                let rule = routing_rule.unwrap_or_default();
                let effective_share_layout_preview = if existing.one_time {
                    false
                } else {
                    share_layout_preview_with_sender
                };
                let stored = {
                    let _gate = self.archive.commit_revocation_gate().lock().await;
                    cm.target_approve_contract(
                        &contract_id,
                        &concrete,
                        &rule,
                        preset_id.as_deref(),
                        effective_share_layout_preview,
                        collision_policy,
                        max_accepted_file_bytes,
                        actor,
                    )
                    .await?
                };

                // Record initial storage policy history snapshot for ADR-0002 migration tracking.
                let _ = self
                    .migration
                    .record_policy_change(
                        &stored.contract_id,
                        Some(&concrete),
                        preset_id.as_deref(),
                        &rule,
                    )
                    .await;

                // Best-effort 1-RT push of `AcceptContract` back to source (ADR-0009 D2).
                // If source is currently offline, source activates automatically on ReconcileContracts.
                let shared_preview = if effective_share_layout_preview {
                    Some(rule.template.clone())
                } else {
                    None
                };
                if let Ok(source_addr) = self
                    .resolve_peer_socket_addr(&stored.source_device_id)
                    .await
                {
                    let local_id = self.identity.read().await.clone();
                    let push_req = PeerRequest::AcceptContract {
                        protocol_version: CURRENT_PROTOCOL_VERSION,
                        contract_id: stored.contract_id.clone(),
                        shared_layout_preview: shared_preview,
                    };
                    if let Ok(PeerResponse::ContractAccepted { .. }) = self
                        .transfer
                        .send_peer_request_with_timeout(
                            &self.identity_mgr,
                            &local_id,
                            &stored.source_device_id,
                            source_addr,
                            &push_req,
                            Duration::from_millis(3000),
                        )
                        .await
                    {
                        self.record_runtime_log(
                            "INFO",
                            "contract",
                            format!(
                                "Activated contract {} on source peer via 1-RT AcceptContract",
                                stored.contract_id
                            ),
                        );
                    }
                }
                let _ = self
                    .store
                    .resolve_sync_feed_by_dedup_key(&format!(
                        "proposal:{}",
                        stored.contract_id.as_str()
                    ))
                    .await;
                let sync_label = stored.effective_sync_name().to_string();
                let _ = self
                    .store
                    .record_sync_feed_event(&crate::persistence::NewSyncFeedEvent {
                        event_kind: "contract_activated".to_string(),
                        direction: crate::domain::SyncFeedDirection::Incoming,
                        severity: crate::domain::SyncFeedSeverity::Success,
                        action_state: crate::domain::SyncFeedActionState::None,
                        dedup_key: None,
                        peer_device_id: Some(stored.source_device_id.clone()),
                        contract_id: Some(stored.contract_id.clone()),
                        mapping_label: Some(sync_label.clone()),
                        title: format!("Accepted \"{sync_label}\""),
                        detail: Some("Ready to receive files.".to_string()),
                        payload_json: serde_json::json!({
                            "contract_id": stored.contract_id.as_str(),
                            "state": stored.state.as_str(),
                        })
                        .to_string(),
                    })
                    .await;
                self.emit_event("contract", "contract_target_approved");
                Ok(ManagementResponse::Contract(stored))
            }
            ManagementRequest::TargetRejectContract {
                contract_id,
                reason,
            } => {
                let stored = cm.target_reject_contract(&contract_id, &reason, actor).await?;
                let _ = self
                    .store
                    .resolve_sync_feed_by_dedup_key(&format!(
                        "proposal:{}",
                        stored.contract_id.as_str()
                    ))
                    .await;
                let sync_label = stored.effective_sync_name().to_string();
                let _ = self
                    .store
                    .record_sync_feed_event(&crate::persistence::NewSyncFeedEvent {
                        event_kind: "contract_declined".to_string(),
                        direction: crate::domain::SyncFeedDirection::Incoming,
                        severity: crate::domain::SyncFeedSeverity::Info,
                        action_state: crate::domain::SyncFeedActionState::None,
                        dedup_key: None,
                        peer_device_id: Some(stored.source_device_id.clone()),
                        contract_id: Some(stored.contract_id.clone()),
                        mapping_label: Some(sync_label.clone()),
                        title: format!("Declined \"{sync_label}\""),
                        detail: if reason.trim().is_empty() {
                            None
                        } else {
                            Some(reason.clone())
                        },
                        payload_json: serde_json::json!({
                            "contract_id": stored.contract_id.as_str(),
                        })
                        .to_string(),
                    })
                    .await;
                self.emit_event("contract", "contract_rejected");
                self.notify_peer_contract_state(&stored).await;
                Ok(ManagementResponse::Contract(stored))
            }
            ManagementRequest::PauseContract { contract_id } => {
                let stored = cm.pause_contract(&contract_id, actor).await?;
                self.emit_event("contract", "contract_paused");
                Ok(ManagementResponse::Contract(stored))
            }
            ManagementRequest::ResumeContract { contract_id } => {
                let stored = cm.resume_contract(&contract_id, actor).await?;
                self.emit_event("contract", "contract_resumed");
                Ok(ManagementResponse::Contract(stored))
            }
            ManagementRequest::RevokeContract { contract_id } => {
                // Serialize revocation with target commits so no commit occurs after revocation completes (Section 13)
                let stored = {
                    let _gate = self.archive.commit_revocation_gate().lock().await;
                    cm.revoke_contract(&contract_id, actor).await?
                };
                self.emit_event("contract", "contract_revoked");
                // Immediately inform the counterpart peer if reachable (offline peers will reconcile on next contact)
                self.notify_peer_contract_state(&stored).await;
                Ok(ManagementResponse::Contract(stored))
            }
            ManagementRequest::DeleteContract { contract_id } => {
                let previously_bound_cols: Vec<CollectionId> = self
                    .store
                    .get_contract_binding(&contract_id)
                    .await?
                    .and_then(|(col, _)| col)
                    .into_iter()
                    .collect();

                let removed_stagings = {
                    let _gate = self.archive.commit_revocation_gate().lock().await;
                    cm.delete_disabled_contract(&contract_id, actor).await?
                };
                self.archive
                    .remove_staging_files_for_contract(&contract_id, &removed_stagings)
                    .await;

                // Clean up any now-unreferenced duplicate source collections that share a
                // canonical location with another remaining collection.
                self.cleanup_duplicate_source_collections(&previously_bound_cols)
                    .await;

                self.emit_event("contract", "contract_deleted");
                Ok(ManagementResponse::ContractDeleted { contract_id })
            }
            ManagementRequest::ReconcilePeerContracts { peer_device_id } => {
                let peer_ids: Vec<DeviceId> = if let Some(pid) = peer_device_id {
                    vec![pid]
                } else {
                    let ephemeral = self.ephemeral_peer_endpoints.read().await;
                    self.store
                        .list_trusted_peers()
                        .await?
                        .into_iter()
                        .filter(|p| {
                            !p.revoked
                                && (p.endpoint_addr.is_some()
                                    || ephemeral.contains_key(&p.device_id))
                        })
                        .map(|p| p.device_id)
                        .collect()
                };
                let mut peers_contacted = 0usize;
                let mut contracts_updated = 0usize;
                for pid in peer_ids {
                    if let Ok(updated) = self.reconcile_contracts_with_peer(&pid).await {
                        peers_contacted += 1;
                        contracts_updated += updated;
                    }
                }
                Ok(ManagementResponse::ContractsReconciled {
                    peers_contacted,
                    contracts_updated,
                })
            }
            ManagementRequest::GetContractBindings { contract_id } => {
                let (source_collection_id, target_endpoint) = self
                    .store
                    .get_contract_binding(&contract_id)
                    .await?
                    .unwrap_or((None, None));
                Ok(ManagementResponse::ContractBindings {
                    contract_id,
                    source_collection_id,
                    target_endpoint,
                })
            }
            ManagementRequest::SetContractAlias { contract_id, alias } => {
                let normalized_alias: Option<String> = match alias {
                    Some(raw) => {
                        let trimmed = raw.trim();
                        if trimmed.is_empty() {
                            None
                        } else {
                            if trimmed.chars().count() > 64 {
                                return Err(CoreError::new(
                                    ErrorCode::ValidationError,
                                    "Sync alias must be at most 64 characters",
                                ));
                            }
                            if trimmed.chars().any(|c| c.is_control()) {
                                return Err(CoreError::new(
                                    ErrorCode::ValidationError,
                                    "Sync alias cannot contain control characters",
                                ));
                            }
                            Some(trimmed.to_string())
                        }
                    }
                    None => None,
                };

                let latest = self
                    .store
                    .get_contract(&contract_id)
                    .await?
                    .ok_or_else(|| {
                        CoreError::new(
                            ErrorCode::NotFound,
                            format!("Sync contract {contract_id} not found"),
                        )
                    })?;

                let prev_effective = latest.effective_sync_name().to_string();

                self.store
                    .set_contract_local_alias(&contract_id, normalized_alias.as_deref())
                    .await?;

                self.store
                    .append_audit_event(
                        "contract",
                        "set_contract_alias",
                        actor,
                        &serde_json::json!({
                            "contract_id": contract_id.as_str(),
                            "local_alias": normalized_alias,
                            "previous_label": prev_effective,
                        }),
                    )
                    .await?;

                self.emit_event("contract", "contract_alias_updated");
                Ok(ManagementResponse::ContractAliasUpdated {
                    contract_id,
                    local_alias: normalized_alias,
                })
            }
            _ => unreachable!("non-contract request routed to dispatch_contracts"),
        }
    }

    pub(super) async fn cleanup_duplicate_source_collections(
        &self,
        previously_bound_cols: &[CollectionId],
    ) {
        if previously_bound_cols.is_empty() {
            return;
        }
        let mut paths = self.local_source_paths.write().await;
        let mut changed = false;
        for col_id in previously_bound_cols {
            let Some(col_path) = paths.get(col_id).cloned() else {
                continue;
            };
            let key = normalize_location_key(&col_path);
            let has_sibling = !key.is_empty()
                && paths.iter().any(|(other_id, other_path)| {
                    other_id != col_id && normalize_location_key(other_path) == key
                });
            if has_sibling
                && self
                    .store
                    .delete_unreferenced_source_collection(col_id)
                    .await
                    .unwrap_or(false)
            {
                paths.remove(col_id);
                self.source_adapters.write().await.remove(col_id);
                changed = true;
            }
        }
        if changed {
            let _ = self
                .store
                .set_node_setting(SETTING_KEY_LOCAL_SOURCE_PATHS, &*paths)
                .await;
        }
        drop(paths);

        // Also remove any now-unreferenced pinned_files collections from deleted one-time contracts.
        let mut pinned = self.pinned_file_collections.write().await;
        let mut pinned_changed = false;
        for col_id in previously_bound_cols {
            if pinned.contains_key(col_id)
                && self
                    .store
                    .delete_unreferenced_source_collection(col_id)
                    .await
                    .unwrap_or(false)
            {
                pinned.remove(col_id);
                self.source_adapters.write().await.remove(col_id);
                pinned_changed = true;
            }
        }
        if pinned_changed {
            let _ = self
                .store
                .set_node_setting(SETTING_KEY_PINNED_FILE_COLLECTIONS, &*pinned)
                .await;
        }
    }

    /// Checks whether an active outgoing one-time contract has delivered all planned files;
    /// if so, marks it `Completed`, emits a `ContractsChanged` event, and notifies the receiver.
    pub(crate) async fn maybe_complete_one_time_contract(&self, contract_id: &ContractId) {
        let Ok(Some(stored)) = self.store.get_contract(contract_id).await else {
            return;
        };
        if !stored.one_time || stored.state != ContractState::Active {
            return;
        }
        let Ok(prog) = self.store.compute_contract_progress(contract_id).await else {
            return;
        };
        let expected = stored.one_time_file_count.unwrap_or(1).max(1);
        let all_settled = prog.pending_count == 0
            && prog.in_flight_count == 0
            && prog.suspended_user_action_count == 0
            && prog.committed_count > 0
            && prog.committed_count.saturating_add(prog.failed_terminal_count) >= expected;
        if !all_settled {
            return;
        }
        let cm = ContractManager::new(self.store.clone());
        if let Ok(Some(completed)) = cm
            .complete_contract(contract_id, "one_time_auto_complete")
            .await
        {
            self.emit_typed_event(
                "contract",
                "one_time_contract_completed",
                super::CoreEventPayload::ContractsChanged {
                    contract_id: Some(contract_id.clone()),
                    reason: "one_time_completed".to_string(),
                },
            );
            self.scheduler_state
                .notify_wake(crate::scheduler::SchedulerWakeEvent::ContractsUpdated);
            self.notify_peer_contract_state(&completed).await;
        }
    }

    pub(super) async fn notify_peer_contract_state(&self, stored: &ContractRecord) {
        let local_id = self.identity.read().await.clone();
        let peer_id = if stored.source_device_id == local_id.metadata.device_id {
            &stored.target_device_id
        } else {
            &stored.source_device_id
        };
        let Ok(peer_addr) = self.resolve_peer_socket_addr(peer_id).await else {
            return;
        };
        let req = PeerRequest::NotifyContractState {
            contract_id: stored.contract_id.clone(),
            state: stored.state,
        };
        match self
            .transfer
            .send_peer_request_with_timeout(
                &self.identity_mgr,
                &local_id,
                peer_id,
                peer_addr,
                &req,
                Duration::from_millis(2500),
            )
            .await
        {
            Ok(_) => {
                self.record_runtime_log(
                    "INFO",
                    "contract",
                    format!(
                        "Notified peer {} that contract {} is {}",
                        peer_id,
                        stored.contract_id,
                        stored.state.as_str()
                    ),
                );
            }
            Err(e) => {
                self.record_runtime_log(
                    "WARN",
                    "contract",
                    format!(
                        "Could not notify peer {} immediately (will reconcile on next connection): {}",
                        peer_id, e.message
                    ),
                );
            }
        }
    }

    /// Bilaterally reconciles contract states (and deleted tombstones) with a single trusted peer.
    /// Returns the number of local contracts updated.
    pub async fn reconcile_contracts_with_peer(&self, peer_id: &DeviceId) -> Result<usize, CoreError> {
        let peer_addr = self.resolve_peer_socket_addr(peer_id).await?;
        let local_id = self.identity.read().await.clone();

        let local_contracts = self.store.list_contracts_for_peer(peer_id).await?;
        let mut local_summaries = Vec::new();
        for rec in &local_contracts {
            let shared_layout_preview =
                if !rec.one_time && rec.target_device_id == local_id.metadata.device_id {
                self.store
                    .get_contract_local_routing_policy(&rec.contract_id)
                    .await
                    .ok()
                    .flatten()
                    .filter(|p| p.share_layout_preview_with_sender)
                    .map(|p| p.routing_rule.template)
            } else {
                None
            };
            local_summaries.push(ContractStateSummary {
                contract_id: rec.contract_id.clone(),
                state: rec.state,
                shared_layout_preview,
            });
        }
        for t in self.store.list_contract_tombstones_for_peer(peer_id).await? {
            local_summaries.push(ContractStateSummary {
                contract_id: t.contract_id,
                state: t.terminal_state,
                shared_layout_preview: None,
            });
        }

        let sender_peer_port = self.current_peer_port().await;
        let local_direct_creds = super::handlers_peers::load_local_direct_link_credentials(
            self.credentials.as_ref(),
            cfg!(target_os = "android") || self.require_saf_targets_only,
        )
        .await
        .ok()
        .flatten();
        let resp = match self
            .transfer
            .send_peer_request_with_timeout(
                &self.identity_mgr,
                &local_id,
                peer_id,
                peer_addr,
                &PeerRequest::ReconcileContracts {
                    protocol_version: CURRENT_PROTOCOL_VERSION,
                    contracts: local_summaries,
                    sender_peer_port,
                    direct_link_credentials: local_direct_creds,
                },
                Duration::from_millis(2500),
            )
            .await
        {
            Ok(resp) => {
                let reachability = if is_wifi_direct_ipv4(peer_addr.ip()) {
                    PeerReachabilityState::OnlineDirect
                } else {
                    PeerReachabilityState::OnlineWifi
                };
                self.scheduler_state.reachability().record_verified_online(
                    peer_id,
                    reachability,
                    Some(peer_addr.to_string()),
                );
                resp
            }
            Err(err) => {
                let is_auth = matches!(
                    err.code,
                    ErrorCode::Unauthorized | ErrorCode::Revoked
                );
                if err.is_retryable() || err.code == ErrorCode::PeerUnavailable || is_auth {
                    self.scheduler_state
                        .reachability()
                        .record_failure(peer_id, is_auth);
                }
                return Err(err);
            }
        };

        let (remote_contracts, pending_refresh_requests, remote_direct_creds) = match resp {
            PeerResponse::ReconcileContractsResult {
                contracts,
                pending_refresh_requests,
                direct_link_credentials,
            } => (contracts, pending_refresh_requests, direct_link_credentials),
            _ => {
                return Err(CoreError::new(
                    ErrorCode::PeerUnavailable,
                    "Unexpected response to ReconcileContracts",
                ));
            }
        };

        if let Some(ref peer_creds) = remote_direct_creds {
            let _ = super::handlers_peers::save_peer_direct_link_credentials_if_changed(
                self.credentials.as_ref(),
                peer_id,
                peer_creds,
            )
            .await;
        }

        // Pick up any queued receiver-initiated refresh requests targeting us as sender (ADR-0002 D5.2 Step 4 / E16)
        for notice in pending_refresh_requests {
            if let Ok((_report, prepared)) = self
                .transfer
                .assess_refresh_request_as_sender(
                    peer_id,
                    &notice.refresh_request_id,
                    &notice.contract_id,
                    &notice.missing_items,
                )
                .await
            {
                if !prepared.is_empty() {
                    let engine = self.transfer.clone();
                    let id_mgr = self.identity_mgr.clone();
                    let id_clone = local_id.clone();
                    let pid = peer_id.clone();
                    tokio::spawn(async move {
                        let _ = engine
                            .run_refresh_mtls_delivery_session(
                                &id_mgr,
                                &id_clone,
                                &pid,
                                peer_addr,
                                &prepared,
                                &CancellationFlag::new(),
                            )
                            .await;
                    });
                }
            }
        }

        let cm = ContractManager::new(self.store.clone());
        let now = Utc::now();
        let mut updated_count = 0usize;
        let mut remote_ids: BTreeSet<ContractId> = BTreeSet::new();
        for remote in remote_contracts {
            remote_ids.insert(remote.contract_id.clone());
            if matches!(
                remote.state,
                ContractState::Revoked | ContractState::Rejected | ContractState::Completed
            ) {
                let _gate = self.archive.commit_revocation_gate().lock().await;
                if cm
                    .apply_remote_terminal_state(
                        &remote.contract_id,
                        peer_id,
                        remote.state,
                        "reconcile_contracts",
                    )
                    .await
                    .unwrap_or(false)
                {
                    updated_count += 1;
                    self.record_runtime_log(
                        "INFO",
                        "contract",
                        format!(
                            "Reconciled contract {} as {} from peer {}",
                            remote.contract_id,
                            remote.state.as_str(),
                            peer_id
                        ),
                    );
                }
            } else if remote.state == ContractState::Active {
                // Offline-source reconnect reconciliation: activate outgoing Proposed contracts
                // that the target already approved while we were offline (ADR-0009 D2).
                if let Ok(Some(local_rec)) = self.store.get_contract(&remote.contract_id).await {
                    if local_rec.source_device_id == local_id.metadata.device_id
                        && local_rec.target_device_id == *peer_id
                    {
                        if local_rec.state == ContractState::Proposed && !local_rec.is_expired(now)
                        {
                            if let Ok(active_local) = cm
                                .source_accept_contract(
                                    &remote.contract_id,
                                    peer_id,
                                    remote.shared_layout_preview.clone(),
                                    "reconcile_auto_activate",
                                )
                                .await
                            {
                                let _ = self
                                    .transfer
                                    .capture_activation_baseline_if_needed(
                                        &active_local.contract_id,
                                        &CancellationFlag::new(),
                                    )
                                    .await;
                                updated_count += 1;
                            }
                        } else if local_rec.state == ContractState::Active
                            && remote.shared_layout_preview.is_some()
                            && local_rec.shared_layout_preview != remote.shared_layout_preview
                        {
                            let _ = cm
                                .source_accept_contract(
                                    &remote.contract_id,
                                    peer_id,
                                    remote.shared_layout_preview.clone(),
                                    "reconcile_layout_preview",
                                )
                                .await;
                        }
                    }
                }
            }
        }

        // Offline-target proposal re-delivery: if we have an outgoing non-expired Proposed
        // contract that the target doesn't know about yet, push it now.
        for rec in &local_contracts {
            if rec.source_device_id == local_id.metadata.device_id
                && rec.target_device_id == *peer_id
                && rec.state == ContractState::Proposed
                && !rec.is_expired(now)
                && !remote_ids.contains(&rec.contract_id)
            {
                let proposal = ContractProposal::from_record(rec);
                let _ = self
                    .transfer
                    .send_peer_request_with_timeout(
                        &self.identity_mgr,
                        &local_id,
                        peer_id,
                        peer_addr,
                        &PeerRequest::SubmitContractProposal { proposal },
                        Duration::from_millis(2500),
                    )
                    .await;
            }
        }

        if updated_count > 0 {
            self.emit_event("contract", "contracts_reconciled");
        }
        Ok(updated_count)
    }
}
