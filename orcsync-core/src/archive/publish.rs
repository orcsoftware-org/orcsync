use super::{
    merge_provenance_hops, ArchiveManager, CommitAcknowledgement, RECOVERY_RECORD_SCHEMA_VERSION,
};
use crate::contracts::TargetMappingTerms;
use crate::domain::{
    ArchiveEntryId, ArchiveEntryState, CollisionPolicy, ContractId, CoreError, DeliveryId,
    DurabilityGuarantee, ErrorCode, MappingId, PublicationState,
};
use crate::persistence::{ArchiveEntryRecord, TargetStagingRecord};
use crate::platform::{DurableRecoveryRecord, TargetAdapter};
use crate::routing::{resolve_routing_timestamp_utc, RoutingRule};
use chrono::Utc;
use std::sync::Arc;

struct PublishCollisionPlan {
    supersede_entry_id: Option<ArchiveEntryId>,
    rename_previous_info: Option<(ArchiveEntryId, String, String)>,
    use_atomic_replace_publish: bool,
}

impl ArchiveManager {
    /// Prepares a single-handle streaming write into an admitted staging file for `StreamDelivery`.
    pub async fn prepare_staging_stream(
        &self,
        delivery_id: &DeliveryId,
        offset: u64,
        incoming_len: u64,
    ) -> Result<(Arc<dyn TargetAdapter>, TargetStagingRecord, Option<tokio::fs::File>), CoreError> {
        let st = self
            .store
            .get_target_staging(delivery_id)
            .await?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::NotFound,
                    format!("No admitted staging found for delivery {delivery_id}"),
                )
            })?;

        if st.publication_state == PublicationState::Committed {
            let target_adapter = self
                .resolve_target_adapter_for_mapping(&st.contract_id, &st.mapping_id)
                .await?;
            return Ok((target_adapter, st, None));
        }

        if offset.saturating_add(incoming_len) > st.byte_len {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                "Streamed bytes exceed declared delivery byte_len",
            ));
        }

        let target_adapter = self
            .resolve_target_adapter_for_mapping(&st.contract_id, &st.mapping_id)
            .await?;
        let writer = target_adapter
            .open_staging_writer(&st.staging_id, offset, incoming_len)
            .await?;
        Ok((target_adapter, st, writer))
    }

    /// Updates durable staging bytes_received progress after a streamed write finishes or checkpoints.
    pub async fn record_staging_bytes_received(
        &self,
        st: &mut TargetStagingRecord,
        new_len: u64,
    ) -> Result<(), CoreError> {
        st.bytes_received = new_len;
        st.updated_at = Utc::now();
        self.store.upsert_target_staging(st).await
    }

    /// Removes orphaned `.part` staging files after deleting a disabled contract revision.
    pub async fn remove_staging_files_for_contract(
        &self,
        contract_id: &ContractId,
        removed: &[(MappingId, String)],
    ) {
        for (mapping_id, staging_id) in removed {
            if let Ok(adapter) = self
                .resolve_target_adapter_for_mapping(contract_id, mapping_id)
                .await
            {
                let _ = adapter.remove_staging(staging_id).await;
            }
        }
    }

    /// Appends a chunk to an admitted staging delivery, bound to the staging record and offset (Section 13).
    pub async fn receive_delivery_chunk(
        &self,
        delivery_id: &DeliveryId,
        offset: u64,
        bytes: &[u8],
    ) -> Result<u64, CoreError> {
        let mut st = self
            .store
            .get_target_staging(delivery_id)
            .await?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::NotFound,
                    format!("No admitted staging found for delivery {delivery_id}"),
                )
            })?;

        if st.publication_state == PublicationState::Committed {
            return Ok(st.byte_len);
        }
        if offset + (bytes.len() as u64) > st.byte_len {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                "Chunk exceeds declared delivery byte_len",
            ));
        }

        let target_adapter = self
            .resolve_target_adapter_for_mapping(&st.contract_id, &st.mapping_id)
            .await?;
        let prev_checkpoint_bucket = st.bytes_received / (4 * 1024 * 1024);
        let new_len = target_adapter
            .append_staging_chunk(&st.staging_id, offset, bytes)
            .await?;
        let new_checkpoint_bucket = new_len / (4 * 1024 * 1024);
        // Checkpoint SQLite every 4 MiB or on final chunk (on-disk staging file length is authoritative on resume)
        if new_len >= st.byte_len
            || new_checkpoint_bucket != prev_checkpoint_bucket
            || st.bytes_received == 0
        {
            st.bytes_received = new_len;
            st.updated_at = Utc::now();
            self.store.upsert_target_staging(&st).await?;
        }
        Ok(new_len)
    }

    /// Finalizes verification, writes durable sidecar recovery record, publishes staged content,
    /// commits the SQLite catalog entry, and returns the durable `CommitAcknowledgement` (Sections 13 & 14).
    pub async fn finalize_and_publish_delivery(
        &self,
        delivery_id: &DeliveryId,
    ) -> Result<CommitAcknowledgement, CoreError> {
        self.finalize_and_publish_delivery_inner(delivery_id, true)
            .await
    }

    /// Internal variant invoked by `MigrationEngine` after holding the per-contract migration gate
    /// to finish already-verified stagings before running local migration.
    pub(crate) async fn finalize_and_publish_delivery_bypassing_migration_gate(
        &self,
        delivery_id: &DeliveryId,
    ) -> Result<CommitAcknowledgement, CoreError> {
        self.finalize_and_publish_delivery_inner(delivery_id, false)
            .await
    }

    #[allow(clippy::too_many_arguments)]
    async fn resolve_publish_collision(
        &self,
        st: &mut TargetStagingRecord,
        target_adapter: &dyn TargetAdapter,
        concrete_storage_root: &str,
        terms: &TargetMappingTerms,
        collision_policy: CollisionPolicy,
        effective_routing_rule: &RoutingRule,
        committed_at: chrono::DateTime<Utc>,
        durable: bool,
    ) -> Result<PublishCollisionPlan, CoreError> {
        let mut plan = PublishCollisionPlan {
            supersede_entry_id: None,
            rename_previous_info: None,
            use_atomic_replace_publish: false,
        };

        let owned_previous = self
            .find_verified_same_contract_owner(
                target_adapter,
                concrete_storage_root,
                &st.contract_id,
                &st.routed_relative_path,
                &terms.naming_policy,
            )
            .await?;

        match (collision_policy, owned_previous) {
            (CollisionPolicy::Replace, Some(old_entry)) => {
                plan.supersede_entry_id = Some(old_entry.archive_entry_id);
                plan.use_atomic_replace_publish = true;
            }
            (CollisionPolicy::RenameAndReplace, Some(old_entry)) => {
                let archived_path = self
                    .allocate_free_timestamp_path_on_target(
                        target_adapter,
                        concrete_storage_root,
                        &old_entry.routed_relative_path,
                        old_entry.committed_at,
                        &effective_routing_rule.calendar_timezone,
                        &old_entry.content_digest,
                        old_entry.archive_entry_id.as_str(),
                        &terms.naming_policy,
                    )
                    .await?;
                match target_adapter
                    .rename_published_noreplace(
                        &old_entry.routed_relative_path,
                        &archived_path,
                        durable,
                    )
                    .await
                {
                    Ok(()) => {
                        let old_meta_json = serde_json::to_string(&old_entry.metadata)
                            .unwrap_or_else(|_| "{}".to_string());
                        let old_rec = DurableRecoveryRecord {
                            schema_version: RECOVERY_RECORD_SCHEMA_VERSION,
                            archive_entry_id: old_entry.archive_entry_id.as_str().to_string(),
                            delivery_id: old_entry.delivery_id.as_str().to_string(),
                            source_device_id: old_entry.source_device_id.as_str().to_string(),
                            contract_id: old_entry.contract_id.as_str().to_string(),
                            contract_revision: old_entry.contract_revision,
                            contract_digest: old_entry.contract_digest.clone(),
                            mapping_id: old_entry.mapping_id.as_str().to_string(),
                            source_relative_path: old_entry.source_relative_path.clone(),
                            captured_version_id: old_entry
                                .captured_version_id
                                .as_str()
                                .to_string(),
                            routed_relative_path: archived_path.clone(),
                            byte_len: old_entry.byte_len,
                            content_digest: old_entry.content_digest.clone(),
                            metadata_json: old_meta_json,
                            committed_at: old_entry.committed_at,
                            storage_root: if concrete_storage_root.is_empty() {
                                None
                            } else {
                                Some(concrete_storage_root.to_string())
                            },
                            migrated_at: old_entry.migrated_at,
                            refreshed_at: old_entry.refreshed_at,
                            supersedes_archive_entry_id: None,
                            provenance_hops: old_entry
                                .provenance_hops
                                .iter()
                                .map(|d| d.as_str().to_string())
                                .collect(),
                        };
                        let old_rec_ref = target_adapter
                            .write_recovery_record(&old_rec, durable)
                            .await?;
                        plan.rename_previous_info =
                            Some((old_entry.archive_entry_id, archived_path, old_rec_ref));
                        plan.use_atomic_replace_publish = true;
                    }
                    Err(e) if e.code == ErrorCode::UnsupportedCapability => {
                        // SAF provider lacks rename: safely fall back to `add_timestamp`.
                        self.reassign_staging_to_timestamp_fallback(
                            st,
                            target_adapter,
                            concrete_storage_root,
                            terms,
                            effective_routing_rule,
                            committed_at,
                        )
                        .await?;
                    }
                    Err(e) => return Err(e),
                }
            }
            _ => {
                // AddTimestamp or safety fallback (untracked / cross-contract / locally modified file):
                // allocate a sortable `_YYYYMMDDHHMMSS` path without touching the existing file.
                self.reassign_staging_to_timestamp_fallback(
                    st,
                    target_adapter,
                    concrete_storage_root,
                    terms,
                    effective_routing_rule,
                    committed_at,
                )
                .await?;
            }
        }

        Ok(plan)
    }

    async fn reassign_staging_to_timestamp_fallback(
        &self,
        st: &mut TargetStagingRecord,
        target_adapter: &dyn TargetAdapter,
        concrete_storage_root: &str,
        terms: &TargetMappingTerms,
        effective_routing_rule: &RoutingRule,
        committed_at: chrono::DateTime<Utc>,
    ) -> Result<(), CoreError> {
        let fallback_ts =
            resolve_routing_timestamp_utc(effective_routing_rule, &st.metadata)
                .unwrap_or(committed_at);
        st.routed_relative_path = self
            .allocate_free_timestamp_path_on_target(
                target_adapter,
                concrete_storage_root,
                &st.routed_relative_path,
                fallback_ts,
                &effective_routing_rule.calendar_timezone,
                &st.content_digest,
                st.archive_entry_id.as_str(),
                &terms.naming_policy,
            )
            .await?;
        st.publication_state = PublicationState::Verified;
        st.updated_at = Utc::now();
        self.store.upsert_target_staging(st).await
    }

    async fn finalize_and_publish_delivery_inner(
        &self,
        delivery_id: &DeliveryId,
        check_migration_gate: bool,
    ) -> Result<CommitAcknowledgement, CoreError> {
        // Serialize against concurrent revocation (Section 13)
        let _gate = self.commit_revocation_gate.lock().await;

        if let Some(committed) = self
            .store
            .get_archive_entry_by_delivery(delivery_id)
            .await?
        {
            return Ok(CommitAcknowledgement {
                delivery_id: committed.delivery_id,
                archive_entry_id: committed.archive_entry_id,
                contract_id: committed.contract_id,
                contract_revision: committed.contract_revision,
                contract_digest: committed.contract_digest,
                routed_relative_path: committed.routed_relative_path,
                content_digest: committed.content_digest,
                committed_at: committed.committed_at,
            });
        }

        let mut st = self
            .store
            .get_target_staging(delivery_id)
            .await?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::NotFound,
                    format!("Staging record not found for delivery {delivery_id}"),
                )
            })?;

        if check_migration_gate {
            self.migration_coordinator
                .check_incoming_allowed(&st.contract_id)
                .await?;
        }

        // Re-check local peer trust and contract status at publication boundary (Section 13)
        let (terms, _, _) = self
            .validate_active_contract_and_mapping(
                &st.source_device_id,
                &st.contract_id,
                st.contract_revision,
                &st.contract_digest,
                &st.mapping_id,
            )
            .await?;

        let target_adapter = self
            .resolve_target_adapter_for_mapping(&st.contract_id, &st.mapping_id)
            .await?;
        target_adapter.verify_guarantees(&terms.required_guarantees)?;
        let durable = terms
            .required_guarantees
            .contains(&DurabilityGuarantee::PowerLossDurable);

        // State transition 1: Receiving -> Verified
        if st.publication_state == PublicationState::Receiving {
            target_adapter
                .verify_staging(&st.staging_id, st.byte_len, &st.content_digest, durable)
                .await?;
            st.publication_state = PublicationState::Verified;
            st.updated_at = Utc::now();
            self.store.upsert_target_staging(&st).await?;
        }

        let committed_at = Utc::now();
        let metadata_json = serde_json::to_string(&st.metadata).map_err(|e| {
            CoreError::new(
                ErrorCode::InternalFailure,
                format!("Metadata serialization failed: {e}"),
            )
        })?;

        let concrete_storage_root = target_adapter.root_identifier();
        let active_policy_seq = self
            .store
            .get_latest_storage_policy_history(&st.contract_id, &st.mapping_id)
            .await?
            .map(|h| h.policy_seq);

        let is_refresh = st.refresh_request_id.is_some();
        let existing_for_refresh = if is_refresh {
            self.store.get_archive_entry(&st.archive_entry_id).await?
        } else {
            None
        };
        let sidecar_delivery_id = existing_for_refresh
            .as_ref()
            .map(|e| e.delivery_id.as_str().to_string())
            .unwrap_or_else(|| st.delivery_id.as_str().to_string());
        let sidecar_committed_at = existing_for_refresh
            .as_ref()
            .map(|e| e.committed_at)
            .unwrap_or(committed_at);

        let local_policy = self
            .store
            .get_contract_local_routing_policy(&st.contract_id, &st.mapping_id)
            .await?;
        let collision_policy = local_policy
            .as_ref()
            .map(|p| p.collision_policy)
            .unwrap_or_default();
        let effective_routing_rule = local_policy
            .map(|p| p.routing_rule)
            .or_else(|| terms.routing_rule.clone())
            .unwrap_or_default();

        let effective_provenance_hops =
            merge_provenance_hops(&st.provenance_hops, &st.source_device_id);
        let provenance_hop_strings: Vec<String> = effective_provenance_hops
            .iter()
            .map(|d| d.as_str().to_string())
            .collect();

        // Inspect on-disk occupancy under `commit_revocation_gate` so TOCTOU races cannot
        // overwrite unrelated or locally-modified user files (ADR-0006 D1.3).
        let disk_occupied_different = if !is_refresh {
            match target_adapter.stat_published(&st.routed_relative_path).await {
                Ok(Some(_)) => !target_adapter
                    .verify_published(&st.routed_relative_path, st.byte_len, &st.content_digest)
                    .await
                    .unwrap_or(false),
                _ => false,
            }
        } else {
            false
        };

        let mut collision_plan = if disk_occupied_different {
            self.resolve_publish_collision(
                &mut st,
                target_adapter.as_ref(),
                &concrete_storage_root,
                &terms,
                collision_policy,
                &effective_routing_rule,
                committed_at,
                durable,
            )
            .await?
        } else {
            PublishCollisionPlan {
                supersede_entry_id: None,
                rename_previous_info: None,
                use_atomic_replace_publish: false,
            }
        };

        // State transition 2: Verified -> Publishing (write durable sidecar recovery record)
        if st.publication_state == PublicationState::Verified {
            let recovery_rec = DurableRecoveryRecord {
                schema_version: RECOVERY_RECORD_SCHEMA_VERSION,
                archive_entry_id: st.archive_entry_id.as_str().to_string(),
                delivery_id: sidecar_delivery_id,
                source_device_id: st.source_device_id.as_str().to_string(),
                contract_id: st.contract_id.as_str().to_string(),
                contract_revision: st.contract_revision,
                contract_digest: st.contract_digest.clone(),
                mapping_id: st.mapping_id.as_str().to_string(),
                source_relative_path: st.source_relative_path.clone(),
                captured_version_id: st.captured_version_id.as_str().to_string(),
                routed_relative_path: st.routed_relative_path.clone(),
                byte_len: st.byte_len,
                content_digest: st.content_digest.clone(),
                metadata_json: metadata_json.clone(),
                committed_at: sidecar_committed_at,
                storage_root: if concrete_storage_root.is_empty() {
                    None
                } else {
                    Some(concrete_storage_root.clone())
                },
                migrated_at: existing_for_refresh.as_ref().and_then(|e| e.migrated_at),
                refreshed_at: if is_refresh { Some(committed_at) } else { None },
                supersedes_archive_entry_id: collision_plan
                    .supersede_entry_id
                    .as_ref()
                    .map(|id| id.as_str().to_string()),
                provenance_hops: provenance_hop_strings.clone(),
            };
            let rec_ref = target_adapter
                .write_recovery_record(&recovery_rec, durable)
                .await?;
            st.recovery_record_ref = Some(rec_ref);
            st.publication_state = PublicationState::Publishing;
            st.updated_at = Utc::now();
            self.store.upsert_target_staging(&st).await?;
        }

        // State transition 3: Publishing -> Committed (atomic file publication + SQLite catalog commit)
        if collision_plan.use_atomic_replace_publish {
            match target_adapter
                .publish_staged_replace(
                    &st.staging_id,
                    &st.routed_relative_path,
                    st.byte_len,
                    &st.content_digest,
                    &terms.required_guarantees,
                )
                .await
            {
                Ok(()) => {}
                Err(e) if e.code == ErrorCode::UnsupportedCapability => {
                    // Fallback to timestamped non-overwriting publish if target adapter cannot replace.
                    collision_plan.supersede_entry_id = None;
                    let fallback_ts =
                        resolve_routing_timestamp_utc(&effective_routing_rule, &st.metadata)
                            .unwrap_or(committed_at);
                    st.routed_relative_path = self
                        .allocate_free_timestamp_path_on_target(
                            target_adapter.as_ref(),
                            &concrete_storage_root,
                            &st.routed_relative_path,
                            fallback_ts,
                            &effective_routing_rule.calendar_timezone,
                            &st.content_digest,
                            st.archive_entry_id.as_str(),
                            &terms.naming_policy,
                        )
                        .await?;
                    target_adapter
                        .publish_staged(
                            &st.staging_id,
                            &st.routed_relative_path,
                            st.byte_len,
                            &st.content_digest,
                            &terms.required_guarantees,
                        )
                        .await?;
                }
                Err(e) => return Err(e),
            }
        } else {
            target_adapter
                .publish_staged(
                    &st.staging_id,
                    &st.routed_relative_path,
                    st.byte_len,
                    &st.content_digest,
                    &terms.required_guarantees,
                )
                .await?;
        }

        let recovery_ref = st.recovery_record_ref.clone().unwrap_or_else(|| {
            format!(
                "{}/recovery/{}.json",
                crate::platform::RESERVED_INTERNAL_NAMESPACE,
                st.archive_entry_id
            )
        });

        if let Some(ref rfr_id) = st.refresh_request_id {
            self.store
                .commit_refreshed_archive_entry(
                    &st.archive_entry_id,
                    rfr_id,
                    &st.delivery_id,
                    &concrete_storage_root,
                    &st.routed_relative_path,
                    active_policy_seq,
                    &recovery_ref,
                    committed_at,
                )
                .await?;
            return Ok(CommitAcknowledgement {
                delivery_id: st.delivery_id,
                archive_entry_id: st.archive_entry_id,
                contract_id: st.contract_id,
                contract_revision: st.contract_revision,
                contract_digest: st.contract_digest,
                routed_relative_path: st.routed_relative_path,
                content_digest: st.content_digest,
                committed_at,
            });
        }

        let entry = ArchiveEntryRecord {
            archive_entry_id: st.archive_entry_id.clone(),
            delivery_id: st.delivery_id.clone(),
            source_device_id: st.source_device_id.clone(),
            contract_id: st.contract_id.clone(),
            contract_revision: st.contract_revision,
            contract_digest: st.contract_digest.clone(),
            mapping_id: st.mapping_id.clone(),
            source_relative_path: st.source_relative_path.clone(),
            captured_version_id: st.captured_version_id.clone(),
            routed_relative_path: st.routed_relative_path.clone(),
            byte_len: st.byte_len,
            content_digest: st.content_digest.clone(),
            metadata: st.metadata.clone(),
            recovery_record_ref: recovery_ref,
            committed_at,
            storage_root: concrete_storage_root,
            policy_seq: active_policy_seq,
            migrated_at: None,
            refreshed_at: None,
            entry_state: ArchiveEntryState::Active,
            superseded_by_entry_id: None,
            missing_acknowledged_at: None,
            provenance_hops: effective_provenance_hops,
        };
        let rename_arg = collision_plan
            .rename_previous_info
            .as_ref()
            .map(|(id, path, rref)| (id, path.as_str(), rref.as_str()));
        self.store
            .commit_archive_entry_with_collision_transition(
                &entry,
                collision_plan.supersede_entry_id.as_ref(),
                rename_arg,
            )
            .await?;

        Ok(CommitAcknowledgement {
            delivery_id: entry.delivery_id,
            archive_entry_id: entry.archive_entry_id,
            contract_id: entry.contract_id,
            contract_revision: entry.contract_revision,
            contract_digest: entry.contract_digest,
            routed_relative_path: entry.routed_relative_path,
            content_digest: entry.content_digest,
            committed_at: entry.committed_at,
        })
    }
}
