use super::location::{normalize_location_key, received_state_rank, source_collection_rank};
use super::{
    ManagementRequest, ManagementResponse, OrcsyncAgent, ReceivedDestinationSummary,
    SourceCollectionOverview, SETTING_KEY_LOCAL_SOURCE_PATHS,
};
use crate::contracts::ContractManager;
use crate::domain::{CollectionId, ContractId, ContractState, CoreError, DeviceId, ErrorCode};
use crate::migration::ContractMigrationStatusSummary;
use crate::persistence::StoredContractRevision;
use crate::platform::{
    AndroidSafSourceAdapter, LocalFilesystemSourceAdapter, SourceAdapter,
};
use crate::routing::{evaluate_routing, RoutingContext, RoutingInput};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

impl OrcsyncAgent {
    pub(super) async fn dispatch_catalog(
        &self,
        req: ManagementRequest,
    ) -> Result<ManagementResponse, CoreError> {
        match req {
            ManagementRequest::RegisterLocalSourceCollection { label, path } => {
                let trimmed_path = path.trim().to_string();
                let target_key = normalize_location_key(&trimmed_path);

                let (adapter, adapter_kind): (Arc<dyn SourceAdapter>, String) =
                    if trimmed_path.starts_with("content://") {
                        let bridge = self.saf_bridge.read().await.clone().ok_or_else(|| {
                            CoreError::new(
                                ErrorCode::UnsupportedCapability,
                                "Android Storage Access Framework bridge is not initialized",
                            )
                        })?;
                        let saf_adapter =
                            Arc::new(AndroidSafSourceAdapter::new(&trimmed_path, bridge));
                        match saf_adapter.check_availability().await {
                            crate::domain::AvailabilityState::Available => {}
                            crate::domain::AvailabilityState::PermissionDenied => {
                                return Err(CoreError::new(
                                    ErrorCode::MissingPermission,
                                    "Android did not grant read permission for this folder",
                                ));
                            }
                            _ => {
                                return Err(CoreError::new(
                                    ErrorCode::UnavailableSource,
                                    "Selected Android folder is currently unavailable",
                                ));
                            }
                        }
                        (saf_adapter, "android_saf_source".to_string())
                    } else {
                        let path_buf = PathBuf::from(&trimmed_path);
                        match tokio::fs::metadata(&path_buf).await {
                            Ok(meta) if meta.is_dir() => {}
                            Ok(_) => {
                                return Err(CoreError::new(
                                    ErrorCode::ValidationError,
                                    "Selected path is a file, not a folder",
                                ));
                            }
                            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                                tokio::fs::create_dir_all(&path_buf).await?;
                            }
                            Err(e) => return Err(CoreError::from(e)),
                        }
                        (
                            Arc::new(LocalFilesystemSourceAdapter::new(&path_buf)),
                            "local_filesystem_source".to_string(),
                        )
                    };

                // Reuse existing source collection when the exact same normalized path/SAF URI
                // is already registered, preventing duplicate folder entries.
                let existing_cols = self.store.list_source_collections().await?;
                let existing_paths = self.local_source_paths.read().await.clone();
                let bound_states = self.store.list_bound_source_collection_states().await?;
                let mut matching_ids: Vec<(CollectionId, (u8, usize, u64, usize), String)> =
                    Vec::new();
                if !target_key.is_empty() {
                    for c in &existing_cols {
                        if let Some(p) = existing_paths.get(&c.collection_id) {
                            if normalize_location_key(p) == target_key {
                                let files_count =
                                    self.store.count_indexed_files(&c.collection_id).await?;
                                let versions_count = self
                                    .store
                                    .count_captured_versions_for_collection(&c.collection_id)
                                    .await?;
                                let rank = source_collection_rank(
                                    bound_states.get(&c.collection_id).copied(),
                                    files_count,
                                    c.latest_generation,
                                    versions_count,
                                );
                                matching_ids.push((c.collection_id.clone(), rank, c.label.clone()));
                            }
                        }
                    }
                }
                matching_ids.sort_by(|a, b| b.1.cmp(&a.1));

                let (col_id, effective_label) = if let Some((winner_id, _, existing_label)) =
                    matching_ids.first()
                {
                    let next_label = if label.trim().is_empty() {
                        existing_label.clone()
                    } else {
                        label.trim().to_string()
                    };
                    (winner_id.clone(), next_label)
                } else {
                    (CollectionId::generate(), label.trim().to_string())
                };

                self.register_source_collection(col_id.clone(), &effective_label, adapter)
                    .await?;
                {
                    let mut paths = self.local_source_paths.write().await;
                    paths.insert(col_id.clone(), trimmed_path.clone());
                    // Prune any unreferenced legacy duplicates for the exact same location
                    for (dup_id, _, _) in matching_ids.iter().skip(1) {
                        if self
                            .store
                            .delete_unreferenced_source_collection(dup_id)
                            .await
                            .unwrap_or(false)
                        {
                            paths.remove(dup_id);
                            self.source_adapters.write().await.remove(dup_id);
                        }
                    }
                    self.store
                        .set_node_setting(SETTING_KEY_LOCAL_SOURCE_PATHS, &*paths)
                        .await?;
                }
                let updated_record = self
                    .store
                    .list_source_collections()
                    .await?
                    .into_iter()
                    .find(|c| c.collection_id == col_id);
                let files_count = self.store.count_indexed_files(&col_id).await?;
                let versions_count = self
                    .store
                    .count_captured_versions_for_collection(&col_id)
                    .await?;
                self.emit_event("collection", "source_collection_registered");
                Ok(ManagementResponse::SourceCollectionRegistered(
                    SourceCollectionOverview {
                        collection_id: col_id,
                        label: effective_label,
                        adapter_kind,
                        local_path: Some(trimmed_path),
                        latest_generation: updated_record
                            .map(|r| r.latest_generation)
                            .unwrap_or(0),
                        indexed_files_count: files_count,
                        captured_versions_count: versions_count,
                    },
                ))
            }
            ManagementRequest::ListSourceCollections => {
                let cols = self.store.list_source_collections().await?;
                let paths = self.local_source_paths.read().await.clone();
                let bound_states = self.store.list_bound_source_collection_states().await?;

                let mut raw_overviews = Vec::with_capacity(cols.len());
                for c in cols {
                    let files_count = self.store.count_indexed_files(&c.collection_id).await?;
                    let versions_count = self
                        .store
                        .count_captured_versions_for_collection(&c.collection_id)
                        .await?;
                    let rank = source_collection_rank(
                        bound_states.get(&c.collection_id).copied(),
                        files_count,
                        c.latest_generation,
                        versions_count,
                    );
                    raw_overviews.push((
                        SourceCollectionOverview {
                            local_path: paths.get(&c.collection_id).cloned(),
                            collection_id: c.collection_id,
                            label: c.label,
                            adapter_kind: c.adapter_kind,
                            latest_generation: c.latest_generation,
                            indexed_files_count: files_count,
                            captured_versions_count: versions_count,
                        },
                        rank,
                    ));
                }

                // Deduplicate any legacy collections pointing to the same normalized path/URI,
                // keeping the live-bound / most accurately indexed entry.
                let mut overviews: Vec<SourceCollectionOverview> =
                    Vec::with_capacity(raw_overviews.len());
                let mut by_key_index: BTreeMap<String, (usize, (u8, usize, u64, usize))> =
                    BTreeMap::new();
                for (overview, rank) in raw_overviews {
                    let norm_key = overview
                        .local_path
                        .as_deref()
                        .map(normalize_location_key)
                        .unwrap_or_default();
                    if norm_key.is_empty() {
                        overviews.push(overview);
                        continue;
                    }
                    if let Some((idx, existing_rank)) = by_key_index.get_mut(&norm_key) {
                        if rank > *existing_rank {
                            overviews[*idx] = overview;
                            *existing_rank = rank;
                        }
                    } else {
                        let idx = overviews.len();
                        overviews.push(overview);
                        by_key_index.insert(norm_key, (idx, rank));
                    }
                }
                Ok(ManagementResponse::SourceCollections { items: overviews })
            }
            ManagementRequest::ListIndexedFiles { collection_id } => {
                let items = self.store.list_indexed_files(&collection_id).await?;
                Ok(ManagementResponse::IndexedFiles { items })
            }
            ManagementRequest::PreviewRouting {
                rule,
                naming_policy,
                source_relative_path,
                content_digest,
                metadata,
                peer_name,
                peer_id,
                sync_name,
                sync_id,
            } => {
                let file_types = self.store.list_file_type_mappings().await?;
                let decision = evaluate_routing(
                    &rule,
                    &naming_policy,
                    &RoutingInput {
                        source_relative_path: &source_relative_path,
                        content_digest: &content_digest,
                        metadata: &metadata,
                        stable_entry_disambiguator: Some("preview"),
                        context: RoutingContext {
                            peer_name: peer_name.as_deref(),
                            peer_id: peer_id.as_deref(),
                            sync_name: sync_name.as_deref(),
                            sync_id: sync_id.as_deref(),
                        },
                        file_type_mappings: &file_types,
                    },
                )?;
                Ok(ManagementResponse::RoutingPreview(decision))
            }
            ManagementRequest::ListFileTypeMappings => {
                let items = self.store.list_file_type_mappings().await?;
                Ok(ManagementResponse::FileTypeMappings { items })
            }
            ManagementRequest::UpsertFileTypeMapping {
                original_category_name,
                category_name,
                extensions,
                mime_types,
                sort_order,
                reassign_conflicts,
            } => {
                let saved = self
                    .store
                    .upsert_file_type_mapping(
                        original_category_name.as_deref(),
                        &category_name,
                        &extensions,
                        &mime_types,
                        sort_order,
                        reassign_conflicts,
                    )
                    .await?;
                self.emit_event("routing", "file_type_mapping_updated");
                Ok(ManagementResponse::FileTypeMapping(saved))
            }
            ManagementRequest::DeleteFileTypeMapping { category_name } => {
                self.store.delete_file_type_mapping(&category_name).await?;
                self.emit_event("routing", "file_type_mapping_deleted");
                Ok(ManagementResponse::FileTypeMappingDeleted { category_name })
            }
            ManagementRequest::RestoreDefaultFileTypeMappings => {
                let items = self.store.restore_default_file_type_mappings().await?;
                self.emit_event("routing", "file_type_mappings_restored");
                Ok(ManagementResponse::FileTypeMappings { items })
            }
            ManagementRequest::ListOrganizationPresets => {
                let items = self.store.list_organization_presets().await?;
                Ok(ManagementResponse::OrganizationPresets { items })
            }
            ManagementRequest::UpsertOrganizationPreset {
                preset_id,
                name,
                subtitle,
                icon_key,
                default_destination_root,
                routing_rule,
                max_accepted_file_bytes,
                sort_order,
            } => {
                if let Some(ref dest) = default_destination_root {
                    if !dest.trim().is_empty() {
                        self.validate_destination_root_policy(dest.trim())?;
                    }
                }
                let saved = self
                    .store
                    .upsert_organization_preset(
                        preset_id.as_deref(),
                        &name,
                        &subtitle,
                        &icon_key,
                        default_destination_root.as_deref(),
                        &routing_rule,
                        max_accepted_file_bytes,
                        sort_order,
                    )
                    .await?;
                self.emit_event("routing", "organization_preset_saved");
                Ok(ManagementResponse::OrganizationPreset(saved))
            }
            ManagementRequest::DeleteOrganizationPreset { preset_id } => {
                self.store.delete_organization_preset(&preset_id).await?;
                self.emit_event("routing", "organization_preset_deleted");
                Ok(ManagementResponse::OrganizationPresetDeleted { preset_id })
            }
            ManagementRequest::RestoreDefaultOrganizationPresets => {
                let items = self.store.restore_default_organization_presets().await?;
                self.emit_event("routing", "organization_presets_restored");
                Ok(ManagementResponse::OrganizationPresets { items })
            }
            ManagementRequest::ListArchiveCatalog => {
                let items = self.store.list_archive_entries().await?;
                Ok(ManagementResponse::ArchiveCatalog { items })
            }
            ManagementRequest::QueryReceivedDestinationSummaries => {
                let local_device_id = self.identity.read().await.metadata.device_id.clone();
                let all_revs = self.store.list_all_contract_revisions().await?;
                let mut latest_by_contract: BTreeMap<ContractId, StoredContractRevision> =
                    BTreeMap::new();
                for rev in all_revs {
                    if rev.target_device_id != local_device_id {
                        continue;
                    }
                    if matches!(
                        rev.state,
                        ContractState::Proposed | ContractState::Rejected | ContractState::Expired
                    ) {
                        continue;
                    }
                    let replace = latest_by_contract
                        .get(&rev.contract_id)
                        .map(|existing| rev.revision > existing.revision)
                        .unwrap_or(true);
                    if replace {
                        latest_by_contract.insert(rev.contract_id.clone(), rev);
                    }
                }

                let peers = self.store.list_trusted_peers().await?;
                let peer_names: BTreeMap<DeviceId, String> = peers
                    .into_iter()
                    .map(|p| (p.device_id, p.display_name))
                    .collect();
                let counts = self.store.count_archive_entries_by_contract().await?;
                let sessions = self.store.list_receive_sessions().await?;
                let migration_statuses: BTreeMap<ContractId, ContractMigrationStatusSummary> = self
                    .migration
                    .list_all_contract_statuses()
                    .await
                    .unwrap_or_default()
                    .into_iter()
                    .map(|s| (s.contract_id.clone(), s))
                    .collect();
                let default_root = self.archive.default_root_identifier();

                let mut raw_items = Vec::with_capacity(latest_by_contract.len());
                for (cid, rev) in latest_by_contract {
                    let (total_files, max_committed_at) =
                        counts.get(&cid).copied().unwrap_or((0, None));
                    if rev.state == ContractState::Revoked && total_files == 0 {
                        continue;
                    }

                    let doc = ContractManager::parse_stored_document(&rev).ok();
                    let sync_name = rev
                        .local_alias
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .or_else(|| {
                            doc.as_ref()
                                .and_then(|d| d.source_mappings.first().map(|m| m.label.clone()))
                                .filter(|s| !s.trim().is_empty())
                        })
                        .unwrap_or_else(|| cid.as_str().to_string());
                    let source_device_name = peer_names
                        .get(&rev.source_device_id)
                        .cloned()
                        .unwrap_or_else(|| rev.source_device_id.as_str().to_string());

                    let bindings = self.store.list_contract_local_bindings(&cid).await?;
                    let custom_root = bindings
                        .into_iter()
                        .find_map(|(_, _, tgt)| tgt)
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty() && s != "default_archive");
                    let destination_root = custom_root.unwrap_or_else(|| default_root.clone());

                    let (last_sync_added_files, last_sync_at) =
                        if let Some((added, dt)) = sessions.get(&cid).copied() {
                            (added, dt.or(max_committed_at))
                        } else {
                            (total_files, max_committed_at)
                        };

                    let migration_status = migration_statuses.get(&cid).cloned();
                    raw_items.push(ReceivedDestinationSummary {
                        contract_id: cid,
                        contract_revision: rev.revision,
                        sync_name,
                        source_device_id: rev.source_device_id,
                        source_device_name,
                        contract_state: rev.state,
                        destination_root,
                        total_files,
                        last_sync_added_files,
                        last_sync_at,
                        migration_status,
                    });
                }

                // Collapse duplicate destination entries pointing to the exact same canonical path
                // so a stopped/older sync never appears as a duplicate folder card with stale count.
                let mut items: Vec<ReceivedDestinationSummary> = Vec::with_capacity(raw_items.len());
                let mut by_dest_idx: BTreeMap<String, usize> = BTreeMap::new();
                for item in raw_items {
                    let norm_root = normalize_location_key(&item.destination_root);
                    if norm_root.is_empty() {
                        items.push(item);
                        continue;
                    }
                    if let Some(&idx) = by_dest_idx.get(&norm_root) {
                        let existing = &mut items[idx];
                        let combined_total = existing.total_files.saturating_add(item.total_files);
                        let (latest_at, latest_added) = match (existing.last_sync_at, item.last_sync_at) {
                            (Some(a), Some(b)) if b > a => (Some(b), item.last_sync_added_files),
                            (None, Some(b)) => (Some(b), item.last_sync_added_files),
                            _ => (existing.last_sync_at, existing.last_sync_added_files),
                        };
                        let existing_rank = (
                            received_state_rank(existing.contract_state),
                            existing.last_sync_at,
                        );
                        let candidate_rank = (
                            received_state_rank(item.contract_state),
                            item.last_sync_at,
                        );
                        if candidate_rank > existing_rank {
                            *existing = item;
                        }
                        existing.total_files = combined_total;
                        existing.last_sync_at = latest_at;
                        existing.last_sync_added_files = latest_added;
                    } else {
                        let idx = items.len();
                        items.push(item);
                        by_dest_idx.insert(norm_root, idx);
                    }
                }

                items.sort_by(|a, b| b.last_sync_at.cmp(&a.last_sync_at).then_with(|| a.sync_name.cmp(&b.sync_name)));
                Ok(ManagementResponse::ReceivedDestinationSummaries { items })
            }
            ManagementRequest::ExportArchiveEntry {
                archive_entry_id,
                destination_path,
            } => {
                let entry = self
                    .archive
                    .export_committed_entry(&archive_entry_id, std::path::Path::new(&destination_path))
                    .await?;
                Ok(ManagementResponse::ArchiveEntryExported(entry))
            }
            ManagementRequest::EvictSpoolObject { spool_object_id } => {
                let rel = self.store.try_evict_spool_object(&spool_object_id).await?;
                if let Some(ref p) = rel {
                    let full = self.observation.spool_root().join(p);
                    let _ = tokio::fs::remove_file(full).await;
                }
                Ok(ManagementResponse::SpoolEvicted {
                    removed_rel_path: rel,
                })
            }
            ManagementRequest::QueryAuditEvents { after_seq_no } => {
                let items = self.store.list_audit_events(after_seq_no).await?;
                Ok(ManagementResponse::AuditEvents { items })
            }
            ManagementRequest::GetRecentLogs {
                after_seq_no,
                limit,
            } => {
                let items = self.log_buffer.list_after(after_seq_no, limit);
                Ok(ManagementResponse::RecentLogs { items })
            }
            _ => unreachable!("non-catalog request routed to dispatch_catalog"),
        }
    }
}
