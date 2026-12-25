use super::location::normalize_location_key;
use super::{
    ManagementRequest, ManagementResponse, OrcsyncAgent, SETTING_KEY_LOCAL_SOURCE_PATHS,
};
use crate::contracts::{AutoActivationOutcome, ContractManager};
use crate::discovery::is_wifi_direct_ipv4;
use crate::domain::{
    CollectionId, ContractState, CoreError, DeviceId, ErrorCode, MigrationJobStatus,
    PeerReachabilityState,
};
use crate::persistence::StoredContractRevision;
use crate::platform::CancellationFlag;
use crate::protocol::{ContractStateSummary, PeerRequest, PeerResponse};
use std::collections::BTreeMap;
use std::time::Duration;

impl OrcsyncAgent {
    pub(super) async fn dispatch_contracts(
        &self,
        req: ManagementRequest,
        actor: &str,
        cancel: &CancellationFlag,
    ) -> Result<ManagementResponse, CoreError> {
        let cm = ContractManager::new(self.store.clone());
        match req {
            ManagementRequest::QueryPeerCapabilities { peer_device_id } => {
                let peer_addr = self.resolve_peer_socket_addr(&peer_device_id).await?;
                let id = self.identity.read().await.clone();
                let resp = self
                    .transfer
                    .send_peer_request(
                        &self.identity_mgr,
                        &id,
                        &peer_device_id,
                        peer_addr,
                        &PeerRequest::GetCapabilities,
                    )
                    .await?;
                match resp {
                    PeerResponse::Capabilities {
                        target_device_id,
                        manifest,
                        operational_status,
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
                        if let Some(mut peer_rec) =
                            self.store.get_trusted_peer(&peer_device_id).await?
                        {
                            peer_rec.capabilities_json = serde_json::to_string(&manifest).ok();
                            peer_rec.capabilities_generation = manifest.generation;
                            self.store.upsert_trusted_peer(&peer_rec).await?;
                        }
                        // Also reconcile contract states automatically when a peer is reachable
                        let _ = self.reconcile_contracts_with_peer(&peer_device_id).await;
                        Ok(ManagementResponse::PeerCapabilities {
                            target_device_id,
                            manifest,
                            operational_status,
                        })
                    }
                    _ => Err(CoreError::new(
                        ErrorCode::PeerUnavailable,
                        "Unexpected response to GetCapabilities",
                    )),
                }
            }
            ManagementRequest::ListContracts => {
                let _ = cm.expire_stale_proposals().await;
                let items = self.store.list_all_contract_revisions().await?;
                Ok(ManagementResponse::Contracts { items })
            }
            ManagementRequest::SubmitProposalToPeer {
                contract_id,
                revision,
            } => {
                let stored = self
                    .store
                    .get_contract_revision(&contract_id, revision)
                    .await?
                    .ok_or_else(|| {
                        CoreError::new(ErrorCode::NotFound, "Contract revision not found")
                    })?;
                let doc = ContractManager::parse_stored_document(&stored)?;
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
                        &PeerRequest::SubmitContractProposal { proposal: doc },
                    )
                    .await?;
                match resp {
                    PeerResponse::ContractProposalRecorded { .. } => {
                        self.emit_event("contract", "proposal_submitted_to_peer");
                        Ok(ManagementResponse::ContractRevision(stored))
                    }
                    _ => Err(CoreError::new(
                        ErrorCode::PeerUnavailable,
                        "Unexpected response to SubmitContractProposal",
                    )),
                }
            }
            ManagementRequest::SyncAndConfirmContractWithPeer {
                contract_id,
                revision,
            } => {
                let stored = self
                    .store
                    .get_contract_revision(&contract_id, revision)
                    .await?
                    .ok_or_else(|| {
                        CoreError::new(ErrorCode::NotFound, "Contract revision not found")
                    })?;
                let peer_addr = self
                    .resolve_peer_socket_addr(&stored.target_device_id)
                    .await?;
                let id = self.identity.read().await.clone();

                // 1. Fetch completed target-approved contract from target peer over mTLS
                let fetch_resp = self
                    .transfer
                    .send_peer_request(
                        &self.identity_mgr,
                        &id,
                        &stored.target_device_id,
                        peer_addr,
                        &PeerRequest::FetchContractRevision {
                            contract_id: contract_id.clone(),
                            revision,
                        },
                    )
                    .await?;

                let (completed_doc, target_digest) = match fetch_resp {
                    PeerResponse::ContractRevisionState {
                        document, digest, ..
                    } => (document, digest),
                    _ => {
                        return Err(CoreError::new(
                            ErrorCode::PeerUnavailable,
                            "Unexpected response to FetchContractRevision",
                        ))
                    }
                };

                // 2. Confirm locally on source
                let caps = self.capabilities.read().await.clone();
                let confirmed_local = cm
                    .source_confirm_revision(&completed_doc, &target_digest, &caps, &actor)
                    .await?;
                let _ = self
                    .transfer
                    .capture_activation_baseline_if_needed(
                        &confirmed_local.contract_id,
                        confirmed_local.revision,
                        cancel,
                    )
                    .await;

                // 3. Send ConfirmContractRevision over mTLS so target activates the agreement too
                let confirm_resp = self
                    .transfer
                    .send_peer_request(
                        &self.identity_mgr,
                        &id,
                        &stored.target_device_id,
                        peer_addr,
                        &PeerRequest::ConfirmContractRevision {
                            contract_id,
                            revision,
                            confirmed_digest: confirmed_local.document_digest.clone(),
                        },
                    )
                    .await?;

                match confirm_resp {
                    PeerResponse::ContractRevisionActivated { .. } => {
                        self.emit_event("contract", "contract_confirmed_and_activated");
                        Ok(ManagementResponse::ContractRevision(confirmed_local))
                    }
                    _ => Err(CoreError::new(
                        ErrorCode::PeerUnavailable,
                        "Unexpected response to ConfirmContractRevision",
                    )),
                }
            }
            ManagementRequest::GetContractLocalPolicy { contract_id } => {
                let bindings = self.store.list_contract_local_bindings(&contract_id).await?;
                let destination_root = bindings
                    .into_iter()
                    .find_map(|(_, _, tgt)| tgt)
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty() && s != "default_archive");
                let policies = self
                    .store
                    .list_contract_local_routing_policies(&contract_id)
                    .await?;
                let migration = self.migration.get_contract_status(&contract_id).await.ok();
                Ok(ManagementResponse::ContractLocalPolicy {
                    contract_id,
                    destination_root,
                    policies,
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
            } => {
                let all_revs = self.store.list_all_contract_revisions().await?;
                let latest = all_revs
                    .into_iter()
                    .filter(|c| c.contract_id == contract_id)
                    .max_by_key(|c| c.revision)
                    .ok_or_else(|| CoreError::new(ErrorCode::NotFound, "Contract not found"))?;
                let doc = ContractManager::parse_stored_document(&latest)?;

                let mut updated_policies = Vec::new();
                let mut any_storage_policy_changed = false;
                {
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
                        self.check_same_peer_cycle_overlap(
                            &latest.source_device_id,
                            &effective_check_root,
                            false,
                            Some(&contract_id),
                        )
                        .await?;
                        for m in &doc.source_mappings {
                            self.store
                                .bind_contract_mapping_local(
                                    &contract_id,
                                    &m.mapping_id,
                                    None,
                                    Some(&normalized),
                                )
                                .await?;
                        }
                    }

                    for m in &doc.source_mappings {
                        let existing = self
                            .store
                            .get_contract_local_routing_policy(&contract_id, &m.mapping_id)
                            .await?;
                        let next_rule = routing_rule
                            .clone()
                            .or_else(|| existing.as_ref().map(|e| e.routing_rule.clone()))
                            .unwrap_or_default();
                        let next_preset = preset_id
                            .clone()
                            .or_else(|| existing.as_ref().and_then(|e| e.preset_id.clone()));
                        let next_share = share_layout_preview_with_sender.unwrap_or_else(|| {
                            existing
                                .as_ref()
                                .map(|e| e.share_layout_preview_with_sender)
                                .unwrap_or(false)
                        });
                        let saved = self
                            .store
                            .upsert_contract_local_routing_policy_with_collision(
                                &contract_id,
                                &m.mapping_id,
                                next_preset.as_deref(),
                                &next_rule,
                                next_share,
                                collision_policy,
                            )
                            .await?;
                        let active_root = self
                            .migration
                            .resolve_active_destination_root(&contract_id, &m.mapping_id)
                            .await?;
                        let (_, changed) = self
                            .migration
                            .record_policy_change(
                                &contract_id,
                                &m.mapping_id,
                                Some(&active_root),
                                next_preset.as_deref(),
                                &next_rule,
                            )
                            .await?;
                        if changed {
                            any_storage_policy_changed = true;
                        }
                        updated_policies.push(saved);
                    }
                }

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

                let bindings = self.store.list_contract_local_bindings(&contract_id).await?;
                let effective_dest = bindings
                    .into_iter()
                    .find_map(|(_, _, tgt)| tgt)
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty() && s != "default_archive");
                self.emit_event("contract", "contract_local_policy_updated");
                Ok(ManagementResponse::ContractLocalPolicy {
                    contract_id,
                    destination_root: effective_dest,
                    policies: updated_policies,
                    migration,
                })
            }
            ManagementRequest::ProposeContract {
                proposal,
                local_source_bindings,
            } => {
                // Layer-1 same-peer cycle guard (ADR-0006 D4): block sharing a folder that overlaps
                // an existing receiving destination from the same peer.
                let source_paths = self.local_source_paths.read().await.clone();
                let source_adapters = self.source_adapters.read().await.clone();
                for col_id in local_source_bindings.values() {
                    let candidate_root = source_paths.get(col_id).cloned().or_else(|| {
                        source_adapters
                            .get(col_id)
                            .and_then(|a| a.root_identifier())
                    });
                    if let Some(root) = candidate_root {
                        self.check_same_peer_cycle_overlap(
                            &proposal.target_device_id,
                            &root,
                            true,
                            Some(&proposal.contract_id),
                        )
                        .await?;
                    }
                }
                let stored = cm
                    .propose_contract_revision(&proposal, &local_source_bindings, &actor)
                    .await?;
                self.emit_event("contract", "contract_proposed");
                Ok(ManagementResponse::ContractRevision(stored))
            }
            ManagementRequest::TargetApproveContract {
                proposal,
                target_terms,
                local_target_endpoints,
                local_routing_rules,
                preset_id,
                share_layout_preview_with_sender,
                collision_policy,
            } => {
                // Validate and materialize concrete destination roots so changing the default
                // destination later never shifts already-approved syncs (ADR-0003 D3.2).
                let default_root = self.archive.default_root_identifier();
                let mut resolved_endpoints = BTreeMap::new();
                for m in &proposal.source_mappings {
                    let raw = local_target_endpoints
                        .get(&m.mapping_id)
                        .map(|s| s.trim())
                        .unwrap_or("");
                    let concrete = if raw.is_empty() || raw == "default_archive" {
                        self.validate_destination_root_policy(&default_root)?;
                        default_root.clone()
                    } else {
                        self.validate_destination_root_policy(raw)?;
                        let adapter = self.archive.adapter_for_root(raw).await?;
                        adapter.root_identifier()
                    };
                    self.check_same_peer_cycle_overlap(
                        &proposal.source_device_id,
                        &concrete,
                        false,
                        Some(&proposal.contract_id),
                    )
                    .await?;
                    resolved_endpoints.insert(m.mapping_id.clone(), concrete);
                }
                for (mid, ep) in &local_target_endpoints {
                    if !resolved_endpoints.contains_key(mid) {
                        let trimmed = ep.trim();
                        if !trimmed.is_empty() && trimmed != "default_archive" {
                            self.validate_destination_root_policy(trimmed)?;
                            let adapter = self.archive.adapter_for_root(trimmed).await?;
                            resolved_endpoints.insert(mid.clone(), adapter.root_identifier());
                        } else {
                            self.validate_destination_root_policy(&default_root)?;
                            resolved_endpoints.insert(mid.clone(), default_root.clone());
                        }
                    }
                }
                let caps = self.capabilities.read().await.clone();
                let (completed_doc, mut stored) = {
                    let _gate = self.archive.commit_revocation_gate().lock().await;
                    cm.target_approve_revision_with_policy(
                        proposal,
                        target_terms,
                        &resolved_endpoints,
                        &local_routing_rules,
                        preset_id.as_deref(),
                        share_layout_preview_with_sender,
                        &caps,
                        &actor,
                    )
                    .await?
                };

                // Record initial storage policy history snapshot & collision policy for every approved mapping
                for m in &completed_doc.source_mappings {
                    let raw_root = resolved_endpoints.get(&m.mapping_id).map(String::as_str);
                    let rule = local_routing_rules
                        .get(&m.mapping_id)
                        .cloned()
                        .or_else(|| {
                            completed_doc
                                .target_terms
                                .get(&m.mapping_id)
                                .and_then(|t| t.routing_rule.clone())
                        })
                        .unwrap_or_default();
                    if let Some(cp) = collision_policy {
                        let _ = self
                            .store
                            .upsert_contract_local_routing_policy_with_collision(
                                &stored.contract_id,
                                &m.mapping_id,
                                preset_id.as_deref(),
                                &rule,
                                share_layout_preview_with_sender,
                                Some(cp),
                            )
                            .await;
                    }
                    let _ = self
                        .migration
                        .record_policy_change(
                            &stored.contract_id,
                            &m.mapping_id,
                            raw_root,
                            preset_id.as_deref(),
                            &rule,
                        )
                        .await;
                }

                // Best-effort push of TargetApproval back to source for single-step auto-activation (ADR-0001 D3).
                // If source is currently offline, source reconciles automatically on reconnect.
                let shared_preview = if share_layout_preview_with_sender {
                    self.store
                        .list_contract_local_routing_policies(&stored.contract_id)
                        .await
                        .ok()
                        .and_then(|list| list.into_iter().next().map(|p| p.routing_rule.template))
                } else {
                    None
                };
                if let Ok(source_addr) = self.resolve_peer_socket_addr(&stored.source_device_id).await {
                    let local_id = self.identity.read().await.clone();
                    let push_req = PeerRequest::PushTargetApproval {
                        completed_document: completed_doc,
                        target_digest: stored.document_digest.clone(),
                        shared_layout_preview: shared_preview,
                    };
                    if let Ok(PeerResponse::TargetApprovalOutcome {
                        activated: true,
                        confirmed_digest: Some(digest),
                        ..
                    }) = self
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
                        if let Ok(active_stored) = cm
                            .target_activate_confirmed_revision(
                                &stored.contract_id,
                                stored.revision,
                                &digest,
                                "auto_activate_ack",
                            )
                            .await
                        {
                            stored = active_stored;
                            self.record_runtime_log(
                                "INFO",
                                "contract",
                                format!(
                                    "Auto-activated contract {} rev {} via single-step target push",
                                    stored.contract_id, stored.revision
                                ),
                            );
                        }
                    }
                }
                let _ = self
                    .store
                    .resolve_sync_feed_by_dedup_key(&format!(
                        "proposal:{}",
                        stored.contract_id.as_str()
                    ))
                    .await;
                let mapping_label = ContractManager::parse_stored_document(&stored)
                    .ok()
                    .and_then(|d| d.source_mappings.into_iter().next().map(|m| m.label));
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
                        mapping_label: mapping_label.clone(),
                        title: format!(
                            "Accepted \"{}\"",
                            mapping_label.as_deref().unwrap_or("Sync")
                        ),
                        detail: Some("Ready to receive files.".to_string()),
                        payload_json: serde_json::json!({
                            "contract_id": stored.contract_id.as_str(),
                            "state": stored.state.as_str(),
                        })
                        .to_string(),
                    })
                    .await;
                self.emit_event("contract", "contract_target_approved");
                Ok(ManagementResponse::ContractRevision(stored))
            }
            ManagementRequest::TargetRejectContract { proposal, reason } => {
                let stored = cm.target_reject_revision(&proposal, &reason, &actor).await?;
                let _ = self
                    .store
                    .resolve_sync_feed_by_dedup_key(&format!(
                        "proposal:{}",
                        stored.contract_id.as_str()
                    ))
                    .await;
                let mapping_label = proposal.source_mappings.first().map(|m| m.label.clone());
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
                        mapping_label: mapping_label.clone(),
                        title: format!(
                            "Declined \"{}\"",
                            mapping_label.as_deref().unwrap_or("Sync")
                        ),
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
                Ok(ManagementResponse::ContractRevision(stored))
            }
            ManagementRequest::SourceConfirmContract {
                completed_doc,
                expected_target_digest,
            } => {
                let caps = self.capabilities.read().await.clone();
                let stored = cm
                    .source_confirm_revision(
                        &completed_doc,
                        &expected_target_digest,
                        &caps,
                        &actor,
                    )
                    .await?;
                let _ = self
                    .transfer
                    .capture_activation_baseline_if_needed(
                        &stored.contract_id,
                        stored.revision,
                        cancel,
                    )
                    .await;
                self.emit_event("contract", "contract_source_confirmed");
                Ok(ManagementResponse::ContractRevision(stored))
            }
            ManagementRequest::TargetActivateConfirmedContract {
                contract_id,
                revision,
                confirmed_digest,
            } => {
                let stored = cm
                    .target_activate_confirmed_revision(
                        &contract_id,
                        revision,
                        &confirmed_digest,
                        &actor,
                    )
                    .await?;
                self.emit_event("contract", "contract_activated");
                Ok(ManagementResponse::ContractRevision(stored))
            }
            ManagementRequest::PauseContract {
                contract_id,
                revision,
            } => {
                let stored = cm.pause_contract(&contract_id, revision, &actor).await?;
                self.emit_event("contract", "contract_paused");
                Ok(ManagementResponse::ContractRevision(stored))
            }
            ManagementRequest::ResumeContract {
                contract_id,
                revision,
            } => {
                let caps = self.capabilities.read().await.clone();
                let stored = cm
                    .resume_contract(&contract_id, revision, &caps, &actor)
                    .await?;
                self.emit_event("contract", "contract_resumed");
                Ok(ManagementResponse::ContractRevision(stored))
            }
            ManagementRequest::RevokeContract {
                contract_id,
                revision,
            } => {
                // Serialize revocation with target commits so no commit occurs after revocation completes (Section 13)
                let stored = {
                    let _gate = self.archive.commit_revocation_gate().lock().await;
                    cm.revoke_contract(&contract_id, revision, &actor).await?
                };
                self.emit_event("contract", "contract_revoked");
                // Immediately inform the counterpart peer if reachable (offline peers will reconcile on next contact)
                self.notify_peer_contract_state(&stored).await;
                Ok(ManagementResponse::ContractRevision(stored))
            }
            ManagementRequest::DeleteContract {
                contract_id,
                revision,
            } => {
                let previously_bound_cols: Vec<CollectionId> = self
                    .store
                    .list_contract_local_bindings(&contract_id)
                    .await?
                    .into_iter()
                    .filter_map(|(_, col, _)| col)
                    .collect();

                let removed_stagings = {
                    let _gate = self.archive.commit_revocation_gate().lock().await;
                    cm.delete_disabled_contract(&contract_id, revision, &actor)
                        .await?
                };
                self.archive
                    .remove_staging_files_for_contract(&contract_id, &removed_stagings)
                    .await;

                // Clean up any now-unreferenced duplicate source collections that share a
                // canonical location with another remaining collection.
                self.cleanup_duplicate_source_collections(&previously_bound_cols)
                    .await;

                self.emit_event("contract", "contract_deleted");
                Ok(ManagementResponse::ContractDeleted {
                    contract_id,
                    revision,
                })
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
            ManagementRequest::FetchPeerContractRevision {
                contract_id,
                revision,
            } => {
                let stored = self
                    .store
                    .get_contract_revision(&contract_id, revision)
                    .await?
                    .ok_or_else(|| {
                        CoreError::new(ErrorCode::NotFound, "Contract revision not found")
                    })?;
                let peer_addr = self
                    .resolve_peer_socket_addr(&stored.target_device_id)
                    .await?;
                let id = self.identity.read().await.clone();
                let fetch_resp = self
                    .transfer
                    .send_peer_request(
                        &self.identity_mgr,
                        &id,
                        &stored.target_device_id,
                        peer_addr,
                        &PeerRequest::FetchContractRevision {
                            contract_id: contract_id.clone(),
                            revision,
                        },
                    )
                    .await?;
                match fetch_resp {
                    PeerResponse::ContractRevisionState {
                        contract_id,
                        revision,
                        state,
                        document,
                        digest,
                        shared_layout_preview,
                    } => Ok(ManagementResponse::PeerContractRevision {
                        contract_id,
                        revision,
                        state,
                        document,
                        digest,
                        shared_layout_preview,
                    }),
                    _ => Err(CoreError::new(
                        ErrorCode::PeerUnavailable,
                        "Unexpected response to FetchContractRevision",
                    )),
                }
            }
            ManagementRequest::GetContractBindings { contract_id } => {
                let rows = self.store.list_contract_local_bindings(&contract_id).await?;
                let mut source_bindings = BTreeMap::new();
                let mut target_endpoints = BTreeMap::new();
                for (map_id, src, tgt) in rows {
                    if let Some(c) = src {
                        source_bindings.insert(map_id.clone(), c);
                    }
                    if let Some(t) = tgt {
                        target_endpoints.insert(map_id, t);
                    }
                }
                Ok(ManagementResponse::ContractBindings {
                    contract_id,
                    source_bindings,
                    target_endpoints,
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
                    .get_latest_contract_revision(&contract_id)
                    .await?
                    .ok_or_else(|| {
                        CoreError::new(
                            ErrorCode::NotFound,
                            format!("Sync contract {contract_id} not found"),
                        )
                    })?;

                let prev_effective = latest
                    .local_alias
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .or_else(|| {
                        ContractManager::parse_stored_document(&latest)
                            .ok()
                            .and_then(|d| d.source_mappings.into_iter().next().map(|m| m.label))
                    })
                    .unwrap_or_else(|| contract_id.as_str().to_string());

                self.store
                    .set_contract_local_alias(&contract_id, normalized_alias.as_deref())
                    .await?;

                self.store
                    .append_audit_event(
                        "contract",
                        "set_contract_alias",
                        &actor,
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
    }

    pub(super) async fn notify_peer_contract_state(&self, stored: &StoredContractRevision) {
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
            revision: stored.revision,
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
                        "Notified peer {} that contract {} rev {} is {}",
                        peer_id,
                        stored.contract_id,
                        stored.revision,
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

        let mut local_summaries = Vec::new();
        for rev in self.store.list_contract_revisions_for_peer(peer_id).await? {
            local_summaries.push(ContractStateSummary {
                contract_id: rev.contract_id,
                revision: rev.revision,
                state: rev.state,
                document_digest: rev.document_digest,
            });
        }
        for t in self.store.list_contract_tombstones_for_peer(peer_id).await? {
            local_summaries.push(ContractStateSummary {
                contract_id: t.contract_id,
                revision: t.revision,
                state: t.terminal_state,
                document_digest: t.document_digest,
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
                    notice.contract_revision,
                    &notice.contract_digest,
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
        let mut updated_count = 0usize;
        for remote in remote_contracts {
            if matches!(remote.state, ContractState::Revoked | ContractState::Rejected) {
                let _gate = self.archive.commit_revocation_gate().lock().await;
                if cm
                    .apply_remote_terminal_state(
                        &remote.contract_id,
                        remote.revision,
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
                            "Reconciled contract {} rev {} as {} from peer {}",
                            remote.contract_id,
                            remote.revision,
                            remote.state.as_str(),
                            peer_id
                        ),
                    );
                }
            } else if remote.state == ContractState::TargetApproved {
                // Offline-source reconnect reconciliation: auto-validate & activate pending target approvals!
                if let Ok(Some(local_rev)) = self
                    .store
                    .get_contract_revision(&remote.contract_id, remote.revision)
                    .await
                {
                    if local_rev.source_device_id == local_id.metadata.device_id
                        && local_rev.target_device_id == *peer_id
                        && local_rev.state == ContractState::Proposed
                    {
                        if let Ok(PeerResponse::ContractRevisionState {
                            document,
                            digest,
                            ..
                        }) = self
                            .transfer
                            .send_peer_request_with_timeout(
                                &self.identity_mgr,
                                &local_id,
                                peer_id,
                                peer_addr,
                                &PeerRequest::FetchContractRevision {
                                    contract_id: remote.contract_id.clone(),
                                    revision: remote.revision,
                                },
                                Duration::from_millis(2500),
                            )
                            .await
                        {
                            let caps = self.capabilities.read().await.clone();
                            match cm
                                .source_process_target_approval(
                                    &document,
                                    &digest,
                                    &caps,
                                    "reconcile_auto_activate",
                                )
                                .await
                            {
                                Ok(AutoActivationOutcome::Activated(active_local)) => {
                                    let _ = self
                                        .transfer
                                        .capture_activation_baseline_if_needed(
                                            &active_local.contract_id,
                                            active_local.revision,
                                            &CancellationFlag::new(),
                                        )
                                        .await;
                                    let _ = self
                                        .transfer
                                        .send_peer_request_with_timeout(
                                            &self.identity_mgr,
                                            &local_id,
                                            peer_id,
                                            peer_addr,
                                            &PeerRequest::ConfirmContractRevision {
                                                contract_id: active_local.contract_id.clone(),
                                                revision: active_local.revision,
                                                confirmed_digest: active_local.document_digest,
                                            },
                                            Duration::from_millis(2500),
                                        )
                                        .await;
                                    updated_count += 1;
                                }
                                Ok(AutoActivationOutcome::NeedsConfirmation(_)) => {
                                    updated_count += 1;
                                }
                                Err(_) => {}
                            }
                        }
                    }
                }
            }
        }
        if updated_count > 0 {
            self.emit_event("contract", "contracts_reconciled");
        }
        Ok(updated_count)
    }
}
