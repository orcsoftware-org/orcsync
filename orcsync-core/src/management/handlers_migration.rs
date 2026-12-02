use super::location::{is_android_app_private_path, roots_overlap, OverlapKind};
use super::{
    ManagementRequest, ManagementResponse, OrcsyncAgent, SETTING_KEY_DEFAULT_DESTINATION_ROOT,
};
use crate::contracts::ContractManager;
use crate::domain::{ContractId, ContractState, CoreError, DeviceId, ErrorCode, MigrationJobStatus};
use crate::migration::MigrationItemSummary;
use std::collections::BTreeMap;
use std::time::Duration;

impl OrcsyncAgent {
    pub(super) async fn dispatch_migration(
        &self,
        req: ManagementRequest,
        actor: &str,
    ) -> Result<ManagementResponse, CoreError> {
        match req {
            ManagementRequest::UpdateContractTargetRoot {
                contract_id,
                archive_root,
            } => {
                let trimmed = archive_root.trim().to_string();
                let normalized = if trimmed.is_empty() || trimmed == "default_archive" {
                    let default_root = self.archive.default_root_identifier();
                    self.validate_destination_root_policy(&default_root)?
                } else {
                    self.validate_destination_root_policy(&trimmed)?;
                    let adapter = self.archive.adapter_for_root(&trimmed).await?;
                    adapter.root_identifier()
                };

                let all_revs = self.store.list_all_contract_revisions().await?;
                let latest = all_revs
                    .into_iter()
                    .filter(|c| c.contract_id == contract_id)
                    .max_by_key(|c| c.revision)
                    .ok_or_else(|| CoreError::new(ErrorCode::NotFound, "Contract not found"))?;
                let doc = ContractManager::parse_stored_document(&latest)?;

                // Layer-1 same-peer cycle guard (ADR-0006 D4)
                self.check_same_peer_cycle_overlap(
                    &latest.source_device_id,
                    &normalized,
                    false,
                    Some(&contract_id),
                )
                .await?;

                // Serialize with active publications so in-flight commits finish cleanly before switching root
                let mut any_changed = false;
                {
                    let _gate = self.archive.commit_revocation_gate().lock().await;
                    for m in &doc.source_mappings {
                        self.store
                            .bind_contract_mapping_local(
                                &contract_id,
                                &m.mapping_id,
                                None,
                                Some(&normalized),
                            )
                            .await?;
                        let local_pol = self
                            .store
                            .get_contract_local_routing_policy(&contract_id, &m.mapping_id)
                            .await?;
                        let rule = local_pol
                            .as_ref()
                            .map(|p| p.routing_rule.clone())
                            .or_else(|| {
                                doc.target_terms
                                    .get(&m.mapping_id)
                                    .and_then(|t| t.routing_rule.clone())
                            })
                            .unwrap_or_default();
                        let preset_id = local_pol.as_ref().and_then(|p| p.preset_id.clone());
                        let (_, changed) = self
                            .migration
                            .record_policy_change(
                                &contract_id,
                                &m.mapping_id,
                                Some(&normalized),
                                preset_id.as_deref(),
                                &rule,
                            )
                            .await?;
                        if changed {
                            any_changed = true;
                        }
                    }
                }
                let migration = if any_changed {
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
                self.store
                    .append_audit_event(
                        "contract",
                        "update_target_archive_root",
                        &actor,
                        &serde_json::json!({
                            "contract_id": contract_id.as_str(),
                            "archive_root": normalized,
                        }),
                    )
                    .await?;
                self.emit_event("contract", "contract_target_root_updated");
                Ok(ManagementResponse::ContractTargetRootUpdated {
                    contract_id,
                    archive_root: normalized,
                    migration,
                })
            }
            ManagementRequest::ValidateContractDestination {
                contract_id,
                deep_verify,
                auto_migrate,
            } => {
                self.migration_coordinator
                    .cancel_and_wait_for_idle(&contract_id, Duration::from_secs(5))
                    .await;
                let mut summary = self
                    .migration
                    .validate_contract(&contract_id, deep_verify)
                    .await?;
                if auto_migrate {
                    if let Some(ref mut job) = summary.job {
                        if job.status == MigrationJobStatus::OutOfSync {
                            let jid = job.job_id.clone();
                            let _ = self.migration.start_background_migration(jid).await?;
                            job.status = MigrationJobStatus::Migrating;
                            summary.sync_state = "migrating".to_string();
                        }
                    }
                }
                if let Some(ref job) = summary.job {
                    let dedup = format!("missing:{}", contract_id.as_str());
                    if job.missing_count > 0 {
                        let peer_id = self
                            .store
                            .get_latest_contract_revision(&contract_id)
                            .await
                            .ok()
                            .flatten()
                            .map(|r| r.source_device_id);
                        let _ = self
                            .store
                            .record_sync_feed_event(&crate::persistence::NewSyncFeedEvent {
                                event_kind: "missing_files_detected".to_string(),
                                direction: crate::domain::SyncFeedDirection::Incoming,
                                severity: crate::domain::SyncFeedSeverity::Warning,
                                action_state: crate::domain::SyncFeedActionState::Open,
                                dedup_key: Some(dedup),
                                peer_device_id: peer_id,
                                contract_id: Some(contract_id.clone()),
                                mapping_label: None,
                                title: format!(
                                    "{} saved {} not found locally",
                                    job.missing_count,
                                    if job.missing_count == 1 { "file" } else { "files" }
                                ),
                                detail: Some(
                                    "Acknowledge to clear this notice if you deleted them intentionally."
                                        .to_string(),
                                ),
                                payload_json: serde_json::json!({
                                    "contract_id": contract_id.as_str(),
                                    "missing_count": job.missing_count,
                                    "moved_count": job.moved_count,
                                })
                                .to_string(),
                            })
                            .await;
                    } else {
                        let _ = self.store.resolve_sync_feed_by_dedup_key(&dedup).await;
                    }
                }
                self.emit_event("migration", "contract_destination_validated");
                Ok(ManagementResponse::MigrationStatus {
                    contract_id: summary.contract_id,
                    sync_state: summary.sync_state,
                    job: summary.job,
                    items: Vec::new(),
                })
            }
            ManagementRequest::AcknowledgeMissingEntries {
                contract_id,
                archive_entry_ids,
            } => {
                let (acked_count, summary) = self
                    .migration
                    .acknowledge_missing_entries(
                        &contract_id,
                        archive_entry_ids.as_deref(),
                    )
                    .await?;
                if summary
                    .job
                    .as_ref()
                    .map(|j| j.missing_count == 0)
                    .unwrap_or(true)
                {
                    let _ = self
                        .store
                        .resolve_sync_feed_by_dedup_key(&format!(
                            "missing:{}",
                            contract_id.as_str()
                        ))
                        .await;
                }
                let _ = self
                    .store
                    .append_audit_event(
                        "migration",
                        "missing_entries_acknowledged",
                        actor,
                        &serde_json::json!({
                            "contract_id": contract_id.as_str(),
                            "acknowledged_count": acked_count,
                        }),
                    )
                    .await;
                self.emit_event("migration", "missing_entries_acknowledged");
                Ok(ManagementResponse::MigrationStatus {
                    contract_id: summary.contract_id,
                    sync_state: summary.sync_state,
                    job: summary.job,
                    items: Vec::new(),
                })
            }
            ManagementRequest::CancelContractMigration { contract_id } => {
                self.migration_coordinator
                    .cancel_and_wait_for_idle(&contract_id, Duration::from_secs(5))
                    .await;
                let summary = self.migration.get_contract_status(&contract_id).await?;
                self.emit_event("migration", "contract_migration_cancel_requested");
                Ok(ManagementResponse::MigrationStatus {
                    contract_id: summary.contract_id,
                    sync_state: summary.sync_state,
                    job: summary.job,
                    items: Vec::new(),
                })
            }
            ManagementRequest::GetContractMigrationStatus {
                contract_id,
                include_items,
            } => {
                let summary = self.migration.get_contract_status(&contract_id).await?;
                let items = if include_items {
                    if let Some(ref job) = summary.job {
                        self.store
                            .list_migration_items(&job.job_id)
                            .await?
                            .iter()
                            .map(MigrationItemSummary::from)
                            .collect()
                    } else {
                        Vec::new()
                    }
                } else {
                    Vec::new()
                };
                Ok(ManagementResponse::MigrationStatus {
                    contract_id: summary.contract_id,
                    sync_state: summary.sync_state,
                    job: summary.job,
                    items,
                })
            }
            ManagementRequest::ListMigrationStatuses => {
                let items = self.migration.list_all_contract_statuses().await?;
                Ok(ManagementResponse::MigrationStatuses { items })
            }
            ManagementRequest::GetDefaultDestinationRoot => {
                let (destination_root, is_configured, is_app_private_fallback) =
                    self.default_destination_info().await?;
                let available_bytes = self
                    .archive
                    .target_adapter()
                    .available_space_bytes()
                    .await
                    .ok()
                    .flatten();
                let overlapping_outbound_contract_ids = if let Some(ref root) = destination_root {
                    self.find_overlapping_outbound_contracts(root).await?
                } else {
                    Vec::new()
                };
                Ok(ManagementResponse::DefaultDestinationRoot {
                    destination_root,
                    fallback_archive_dir: self.fallback_archive_dir.clone(),
                    is_configured,
                    is_app_private_fallback,
                    available_bytes,
                    overlapping_outbound_contract_ids,
                })
            }
            ManagementRequest::SetDefaultDestinationRoot { destination_root } => {
                let trimmed = destination_root.trim().to_string();
                let _gate = self.archive.commit_revocation_gate().lock().await;

                // Materialize any legacy `"default_archive"` bindings to the PREVIOUS concrete
                // default root so changing the app-wide default applies to new syncs only (ADR-0003 D3.2).
                let previous_root = self.archive.default_root_identifier();
                let _ = self
                    .store
                    .materialize_default_archive_bindings(&previous_root)
                    .await?;

                let new_adapter = if trimmed.is_empty() || trimmed == "default_archive" {
                    self.store
                        .set_node_setting(SETTING_KEY_DEFAULT_DESTINATION_ROOT, &Option::<String>::None)
                        .await?;
                    self.archive
                        .adapter_for_root(&self.fallback_archive_dir)
                        .await?
                } else {
                    self.validate_destination_root_policy(&trimmed)?;
                    let validated = self.archive.adapter_for_root(&trimmed).await?;
                    let canonical_root = validated.root_identifier();
                    self.store
                        .set_node_setting(
                            SETTING_KEY_DEFAULT_DESTINATION_ROOT,
                            &Some(canonical_root),
                        )
                        .await?;
                    validated
                };

                let target_caps = new_adapter.capabilities();
                self.archive.set_default_target_adapter(new_adapter.clone());
                {
                    let mut caps = self.capabilities.write().await;
                    caps.available_guarantees = target_caps.guarantees;
                    caps.naming_policy = target_caps.naming_policy;
                    caps.supports_resumable_staging = target_caps.supports_resumable_staging;
                }

                let _ = self
                    .store
                    .append_audit_event(
                        "storage",
                        "set_default_destination_root",
                        &actor,
                        &serde_json::json!({
                            "is_reset": trimmed.is_empty() || trimmed == "default_archive",
                            "is_saf": trimmed.starts_with("content://"),
                        }),
                    )
                    .await;
                self.emit_event("storage", "default_destination_root_updated");

                let (effective_root, is_configured, is_app_private_fallback) =
                    self.default_destination_info().await?;
                let available_bytes = new_adapter.available_space_bytes().await.ok().flatten();
                let overlapping_outbound_contract_ids = if let Some(ref root) = effective_root {
                    self.find_overlapping_outbound_contracts(root).await?
                } else {
                    Vec::new()
                };
                Ok(ManagementResponse::DefaultDestinationRoot {
                    destination_root: effective_root,
                    fallback_archive_dir: self.fallback_archive_dir.clone(),
                    is_configured,
                    is_app_private_fallback,
                    available_bytes,
                    overlapping_outbound_contract_ids,
                })
            }
            ManagementRequest::ResolveSafSubfolder {
                root_uri,
                subfolder_name,
            } => {
                let document_uri = self
                    .archive
                    .resolve_saf_subfolder(root_uri.trim(), subfolder_name.trim())
                    .await?;
                Ok(ManagementResponse::SafSubfolderResolved { document_uri })
            }
            _ => unreachable!("non-migration request routed to dispatch_migration"),
        }
    }

    pub(super) fn validate_destination_root_policy(&self, raw_root: &str) -> Result<String, CoreError> {
        let trimmed = raw_root.trim();
        if self.require_saf_targets_only && !trimmed.starts_with("content://") {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                "Please choose a shared folder on this device. Saving received files into app-private storage is not supported on Android.",
            ));
        }
        Ok(trimmed.to_string())
    }

    pub(super) async fn default_destination_info(&self) -> Result<(Option<String>, bool, bool), CoreError> {
        let configured: Option<String> = self
            .store
            .get_node_setting::<Option<String>>(SETTING_KEY_DEFAULT_DESTINATION_ROOT)
            .await?
            .flatten()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if let Some(root) = configured {
            if self.require_saf_targets_only && !root.starts_with("content://") {
                return Ok((None, false, true));
            }
            let is_priv = is_android_app_private_path(&root);
            return Ok((Some(root), true, is_priv));
        }
        if self.require_saf_targets_only || is_android_app_private_path(&self.fallback_archive_dir) {
            Ok((None, false, true))
        } else {
            Ok((Some(self.fallback_archive_dir.clone()), true, false))
        }
    }

    /// Layer-1 setup-time same-peer cycle guard (ADR-0006 D4).
    /// Blocks creating, approving, or migrating a contract whose folder overlaps (equal, parent,
    /// or subdirectory) an opposite-direction non-terminal sync with the **same** peer.
    /// Cross-peer fan-out/relay (`A -> B -> C`) is explicitly allowed.
    pub(super) async fn check_same_peer_cycle_overlap(
        &self,
        peer_device_id: &DeviceId,
        candidate_root: &str,
        candidate_is_sending: bool,
        ignore_contract_id: Option<&ContractId>,
    ) -> Result<(), CoreError> {
        let trimmed = candidate_root.trim();
        if trimmed.is_empty() {
            return Ok(());
        }
        let local_id = self.identity.read().await.metadata.device_id.clone();
        // Self-loop contracts (unit tests targeting local node) are exempt from peer-cycle checks.
        if *peer_device_id == local_id {
            return Ok(());
        }

        let all_revs = self.store.list_all_contract_revisions().await?;
        let mut latest_by_contract: BTreeMap<
            ContractId,
            crate::persistence::StoredContractRevision,
        > = BTreeMap::new();
        for rev in all_revs {
            let replace = latest_by_contract
                .get(&rev.contract_id)
                .map(|cur| rev.revision > cur.revision)
                .unwrap_or(true);
            if replace {
                latest_by_contract.insert(rev.contract_id.clone(), rev);
            }
        }

        let peer_label = self
            .store
            .get_trusted_peer(peer_device_id)
            .await?
            .map(|p| p.effective_display_name().to_string())
            .unwrap_or_else(|| peer_device_id.as_str().to_string());

        let source_paths = self.local_source_paths.read().await.clone();
        let source_adapters = self.source_adapters.read().await.clone();
        let default_target_root = self.archive.default_root_identifier();

        for (cid, rev) in latest_by_contract {
            if ignore_contract_id == Some(&cid) {
                continue;
            }
            if matches!(
                rev.state,
                ContractState::Rejected | ContractState::Revoked | ContractState::Expired
            ) {
                continue;
            }

            let is_opposite_same_peer = if candidate_is_sending {
                rev.source_device_id == *peer_device_id && rev.target_device_id == local_id
            } else {
                rev.source_device_id == local_id && rev.target_device_id == *peer_device_id
            };
            if !is_opposite_same_peer {
                continue;
            }

            let bindings = self.store.list_contract_local_bindings(&cid).await?;
            let existing_label = ContractManager::parse_stored_document(&rev)
                .ok()
                .and_then(|d| d.source_mappings.into_iter().next().map(|m| m.label))
                .unwrap_or_else(|| cid.as_str().to_string());

            for (_mid, col_opt, tgt_opt) in bindings {
                let existing_root = if candidate_is_sending {
                    match tgt_opt.as_deref().map(str::trim) {
                        Some(r) if !r.is_empty() && r != "default_archive" => Some(r.to_string()),
                        _ => Some(default_target_root.clone()),
                    }
                } else {
                    col_opt.and_then(|col_id| {
                        source_paths.get(&col_id).cloned().or_else(|| {
                            source_adapters
                                .get(&col_id)
                                .and_then(|a| a.root_identifier())
                        })
                    })
                };

                if let Some(other_root) = existing_root {
                    if roots_overlap(trimmed, &other_root) != OverlapKind::None {
                        let msg = if candidate_is_sending {
                            format!(
                                "This folder overlaps your receiving folder for \"{existing_label}\" from {peer_label}. Sharing it back to {peer_label} would create a sync loop. Please pick a separate folder."
                            )
                        } else {
                            format!(
                                "This destination folder overlaps your outgoing sync \"{existing_label}\" to {peer_label}. Saving files from {peer_label} here would send them back in a sync loop. Please choose a different folder."
                            )
                        };
                        return Err(CoreError::new(ErrorCode::ValidationError, msg));
                    }
                }
            }
        }
        Ok(())
    }

    /// Returns IDs of non-terminal outbound contracts whose source root overlaps `candidate_root`.
    /// Used as a non-blocking warning when changing the app-wide Default Destination Folder.
    pub(super) async fn find_overlapping_outbound_contracts(
        &self,
        candidate_root: &str,
    ) -> Result<Vec<ContractId>, CoreError> {
        let trimmed = candidate_root.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }
        let local_id = self.identity.read().await.metadata.device_id.clone();
        let all_revs = self.store.list_all_contract_revisions().await?;
        let mut latest_by_contract: BTreeMap<
            ContractId,
            crate::persistence::StoredContractRevision,
        > = BTreeMap::new();
        for rev in all_revs {
            let replace = latest_by_contract
                .get(&rev.contract_id)
                .map(|cur| rev.revision > cur.revision)
                .unwrap_or(true);
            if replace {
                latest_by_contract.insert(rev.contract_id.clone(), rev);
            }
        }
        let source_paths = self.local_source_paths.read().await.clone();
        let source_adapters = self.source_adapters.read().await.clone();
        let mut overlapping = Vec::new();
        for (cid, rev) in latest_by_contract {
            if rev.source_device_id != local_id
                || matches!(
                    rev.state,
                    ContractState::Rejected | ContractState::Revoked | ContractState::Expired
                )
            {
                continue;
            }
            let bindings = self.store.list_contract_local_bindings(&cid).await?;
            for (_mid, col_opt, _) in bindings {
                let src_root = col_opt.and_then(|col_id| {
                    source_paths.get(&col_id).cloned().or_else(|| {
                        source_adapters
                            .get(&col_id)
                            .and_then(|a| a.root_identifier())
                    })
                });
                if let Some(root) = src_root {
                    if roots_overlap(trimmed, &root) != OverlapKind::None {
                        overlapping.push(cid.clone());
                        break;
                    }
                }
            }
        }
        Ok(overlapping)
    }
}
