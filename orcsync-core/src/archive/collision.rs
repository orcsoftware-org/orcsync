use super::{
    merge_provenance_hops, ArchiveManager, DeliveryManifestOffer, ManifestAdmissionOutcome,
    RECOVERY_RECORD_SCHEMA_VERSION,
};
use crate::contracts::TargetMappingTerms;
use crate::domain::{
    ArchiveEntryId, ArchiveEntryState, ContentDigest, ContractId, CoreError, DeliveryId,
    DurabilityGuarantee, ErrorCode, TargetNamingPolicy,
};
use crate::persistence::{ArchiveEntryRecord, PersistenceStore};
use crate::platform::{DurableRecoveryRecord, TargetAdapter};
use crate::routing::{allocate_timestamp_collision_path, paths_equivalent_under_policy};
use chrono::Utc;
use std::collections::HashMap;

/// Lightweight in-memory index of existing archive and staging paths for O(1) collision checks across a batch.
pub(super) struct CollisionPathIndex {
    /// Keyed by lowercase path (NFC-safe superset); checked with exact `paths_equivalent_under_policy`.
    by_lower: HashMap<String, Vec<(Option<DeliveryId>, String, ContentDigest)>>,
}

impl CollisionPathIndex {
    pub(super) async fn load(store: &PersistenceStore) -> Result<Self, CoreError> {
        let catalog = store.list_archive_path_digests().await?;
        let stagings = store.list_incomplete_staging_path_digests().await?;
        let mut by_lower: HashMap<String, Vec<(Option<DeliveryId>, String, ContentDigest)>> =
            HashMap::with_capacity(catalog.len() + stagings.len());
        for (path, digest) in catalog {
            by_lower
                .entry(path.to_lowercase())
                .or_default()
                .push((None, path, digest));
        }
        for (did, path, digest) in stagings {
            by_lower
                .entry(path.to_lowercase())
                .or_default()
                .push((Some(did), path, digest));
        }
        Ok(Self { by_lower })
    }

    pub(super) fn has_conflict(
        &self,
        candidate_path: &str,
        offer_delivery_id: &DeliveryId,
        offer_digest: &ContentDigest,
        policy: &TargetNamingPolicy,
    ) -> bool {
        let key = candidate_path.to_lowercase();
        let Some(entries) = self.by_lower.get(&key) else {
            return false;
        };
        entries.iter().any(|(did_opt, existing_path, existing_digest)| {
            if let Some(did) = did_opt {
                if did == offer_delivery_id {
                    return false;
                }
            }
            paths_equivalent_under_policy(existing_path, candidate_path, policy)
                && existing_digest != offer_digest
        })
    }

    pub(super) fn record_staging(
        &mut self,
        delivery_id: DeliveryId,
        path: String,
        digest: ContentDigest,
    ) {
        self.by_lower
            .entry(path.to_lowercase())
            .or_default()
            .push((Some(delivery_id), path, digest));
    }

    pub(super) fn remove_path(&mut self, path: &str, policy: &TargetNamingPolicy) {
        let key = path.to_lowercase();
        if let Some(vec) = self.by_lower.get_mut(&key) {
            vec.retain(|(_, existing_path, _)| {
                !paths_equivalent_under_policy(existing_path, path, policy)
            });
            if vec.is_empty() {
                self.by_lower.remove(&key);
            }
        }
    }
}

impl ArchiveManager {
    /// Checks whether `base_routed_path` may be safely replaced/renamed under `Replace` or
    /// `RenameAndReplace` (ADR-0006 D1.3): requires target rename support on SAF, no conflicting
    /// owner from another contract, and (when on-disk) a verified same-contract `archive_entries` match.
    #[allow(clippy::too_many_arguments)]
    pub(super) async fn can_safely_replace_path(
        &self,
        target_adapter: &dyn TargetAdapter,
        concrete_storage_root: &str,
        contract_id: &ContractId,
        base_routed_path: &str,
        naming_policy: &TargetNamingPolicy,
        index_conflict: bool,
        disk_occupied_different: bool,
    ) -> Result<bool, CoreError> {
        if target_adapter.adapter_kind() == "android_saf_target"
            && !target_adapter
                .capabilities()
                .migration
                .supports_atomic_noreplace_rename
        {
            return Ok(false);
        }

        if disk_occupied_different {
            return Ok(self
                .find_verified_same_contract_owner(
                    target_adapter,
                    concrete_storage_root,
                    contract_id,
                    base_routed_path,
                    naming_policy,
                )
                .await?
                .is_some());
        }

        if index_conflict {
            // Only allow canonical path reuse in-batch when no *other* contract owns this path.
            let active_in_root = self
                .store
                .list_active_archive_entries_for_root(concrete_storage_root)
                .await?;
            let owned_by_other = active_in_root.iter().any(|e| {
                e.contract_id != *contract_id
                    && paths_equivalent_under_policy(
                        &e.routed_relative_path,
                        base_routed_path,
                        naming_policy,
                    )
            });
            if owned_by_other {
                return Ok(false);
            }
            let stagings = self.store.list_incomplete_target_stagings().await?;
            let staged_by_other = stagings.iter().any(|s| {
                s.contract_id != *contract_id
                    && paths_equivalent_under_policy(
                        &s.routed_relative_path,
                        base_routed_path,
                        naming_policy,
                    )
            });
            return Ok(!staged_by_other);
        }

        Ok(true)
    }

    /// Finds the active `archive_entries` record occupying `routed_relative_path` in
    /// `concrete_storage_root` ONLY if it belongs exclusively to `contract_id` AND the file on disk
    /// still matches its recorded `BLAKE3` digest (protecting untracked and locally-edited user files).
    pub(super) async fn find_verified_same_contract_owner(
        &self,
        target_adapter: &dyn TargetAdapter,
        concrete_storage_root: &str,
        contract_id: &ContractId,
        routed_relative_path: &str,
        naming_policy: &TargetNamingPolicy,
    ) -> Result<Option<ArchiveEntryRecord>, CoreError> {
        let active_in_root = self
            .store
            .list_active_archive_entries_for_root(concrete_storage_root)
            .await?;
        let mut same_contract_owner: Option<ArchiveEntryRecord> = None;
        for entry in active_in_root {
            if !paths_equivalent_under_policy(
                &entry.routed_relative_path,
                routed_relative_path,
                naming_policy,
            ) {
                continue;
            }
            if entry.contract_id != *contract_id {
                return Ok(None);
            }
            if same_contract_owner.is_none() {
                same_contract_owner = Some(entry);
            }
        }
        let Some(owner) = same_contract_owner else {
            return Ok(None);
        };
        let verified = target_adapter
            .verify_published(
                &owner.routed_relative_path,
                owner.byte_len,
                &owner.content_digest,
            )
            .await
            .unwrap_or(false);
        if verified {
            Ok(Some(owner))
        } else {
            Ok(None)
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) async fn try_admit_rename_from_delivery(
        &self,
        offer: &DeliveryManifestOffer,
        prev_delivery_id: &DeliveryId,
        new_archive_entry_id: &ArchiveEntryId,
        base_routed_path: &str,
        terms: &TargetMappingTerms,
        target_adapter: &dyn TargetAdapter,
        concrete_storage_root: &str,
        collision_index: &mut CollisionPathIndex,
    ) -> Result<Option<ManifestAdmissionOutcome>, CoreError> {
        let _gate = self.commit_revocation_gate.lock().await;
        // Re-check contract activation under commit_revocation_gate before mutating disk/catalog.
        self.validate_active_contract_and_mapping(
            &offer.source_device_id,
            &offer.contract_id,
            offer.contract_revision,
            &offer.contract_digest,
            &offer.mapping_id,
        )
        .await?;

        let Some(old_entry) = self
            .store
            .get_archive_entry_by_delivery(prev_delivery_id)
            .await?
        else {
            return Ok(None);
        };

        if old_entry.entry_state != ArchiveEntryState::Active
            || old_entry.contract_id != offer.contract_id
            || old_entry.mapping_id != offer.mapping_id
            || old_entry.byte_len != offer.byte_len
            || old_entry.content_digest != offer.content_digest
            || old_entry.storage_root != concrete_storage_root
        {
            return Ok(None);
        }

        if !target_adapter
            .verify_published(
                &old_entry.routed_relative_path,
                old_entry.byte_len,
                &old_entry.content_digest,
            )
            .await
            .unwrap_or(false)
        {
            return Ok(None);
        }

        let same_routed_path = paths_equivalent_under_policy(
            &old_entry.routed_relative_path,
            base_routed_path,
            &terms.naming_policy,
        );

        let durable = terms
            .required_guarantees
            .contains(&DurabilityGuarantee::PowerLossDurable);

        if !same_routed_path {
            if target_adapter.adapter_kind() == "android_saf_target"
                && !target_adapter
                    .capabilities()
                    .migration
                    .supports_atomic_noreplace_rename
            {
                return Ok(None);
            }
            let shared_count = self
                .store
                .count_other_archive_entries_sharing_physical_file(
                    concrete_storage_root,
                    &old_entry.routed_relative_path,
                    &offer.contract_id,
                )
                .await?;
            if shared_count > 0 {
                return Ok(None);
            }
            if collision_index.has_conflict(
                base_routed_path,
                &offer.delivery_id,
                &offer.content_digest,
                &terms.naming_policy,
            ) {
                return Ok(None);
            }
            if matches!(
                target_adapter.stat_published(base_routed_path).await,
                Ok(Some(_))
            ) {
                return Ok(None);
            }
            match target_adapter
                .rename_published_noreplace(
                    &old_entry.routed_relative_path,
                    base_routed_path,
                    durable,
                )
                .await
            {
                Ok(()) => {}
                Err(e)
                    if matches!(
                        e.code,
                        ErrorCode::UnsupportedCapability | ErrorCode::Conflict | ErrorCode::NotFound
                    ) =>
                {
                    return Ok(None);
                }
                Err(e) => return Err(e),
            }
        }

        let committed_at = Utc::now();
        let active_policy_seq = self
            .store
            .get_latest_storage_policy_history(&offer.contract_id, &offer.mapping_id)
            .await?
            .map(|h| h.policy_seq);
        let metadata_json = serde_json::to_string(&offer.metadata).map_err(|e| {
            CoreError::new(
                ErrorCode::InternalFailure,
                format!("Metadata serialization failed: {e}"),
            )
        })?;
        let effective_provenance_hops =
            merge_provenance_hops(&offer.provenance_hops, &offer.source_device_id);
        let provenance_hop_strings: Vec<String> = effective_provenance_hops
            .iter()
            .map(|d| d.as_str().to_string())
            .collect();

        let recovery_rec = DurableRecoveryRecord {
            schema_version: RECOVERY_RECORD_SCHEMA_VERSION,
            archive_entry_id: new_archive_entry_id.as_str().to_string(),
            delivery_id: offer.delivery_id.as_str().to_string(),
            source_device_id: offer.source_device_id.as_str().to_string(),
            contract_id: offer.contract_id.as_str().to_string(),
            contract_revision: offer.contract_revision,
            contract_digest: offer.contract_digest.clone(),
            mapping_id: offer.mapping_id.as_str().to_string(),
            source_relative_path: offer.source_relative_path.clone(),
            captured_version_id: offer.captured_version_id.as_str().to_string(),
            routed_relative_path: base_routed_path.to_string(),
            byte_len: offer.byte_len,
            content_digest: offer.content_digest.clone(),
            metadata_json,
            committed_at,
            storage_root: if concrete_storage_root.is_empty() {
                None
            } else {
                Some(concrete_storage_root.to_string())
            },
            migrated_at: None,
            refreshed_at: None,
            supersedes_archive_entry_id: Some(old_entry.archive_entry_id.as_str().to_string()),
            provenance_hops: provenance_hop_strings,
        };
        let recovery_ref = target_adapter
            .write_recovery_record(&recovery_rec, durable)
            .await?;

        let new_entry = ArchiveEntryRecord {
            archive_entry_id: new_archive_entry_id.clone(),
            delivery_id: offer.delivery_id.clone(),
            source_device_id: offer.source_device_id.clone(),
            contract_id: offer.contract_id.clone(),
            contract_revision: offer.contract_revision,
            contract_digest: offer.contract_digest.clone(),
            mapping_id: offer.mapping_id.clone(),
            source_relative_path: offer.source_relative_path.clone(),
            captured_version_id: offer.captured_version_id.clone(),
            routed_relative_path: base_routed_path.to_string(),
            byte_len: offer.byte_len,
            content_digest: offer.content_digest.clone(),
            metadata: offer.metadata.clone(),
            recovery_record_ref: recovery_ref,
            committed_at,
            storage_root: concrete_storage_root.to_string(),
            policy_seq: active_policy_seq,
            migrated_at: None,
            refreshed_at: None,
            entry_state: ArchiveEntryState::Active,
            superseded_by_entry_id: None,
            missing_acknowledged_at: None,
            provenance_hops: effective_provenance_hops,
        };

        self.store
            .commit_archive_entry_with_collision_transition(
                &new_entry,
                Some(&old_entry.archive_entry_id),
                None,
            )
            .await?;

        if !same_routed_path {
            collision_index.remove_path(&old_entry.routed_relative_path, &terms.naming_policy);
        }
        collision_index.record_staging(
            offer.delivery_id.clone(),
            base_routed_path.to_string(),
            offer.content_digest.clone(),
        );

        Ok(Some(ManifestAdmissionOutcome::AlreadyCommitted {
            archive_entry_id: new_entry.archive_entry_id,
            routed_relative_path: base_routed_path.to_string(),
        }))
    }

    /// Allocates a collision-free `_YYYYMMDDHHMMSS` path checking both SQLite active entries and
    /// real on-disk occupancy on `target_adapter`.
    #[allow(clippy::too_many_arguments)]
    pub(super) async fn allocate_free_timestamp_path_on_target(
        &self,
        target_adapter: &dyn TargetAdapter,
        concrete_storage_root: &str,
        base_routed_path: &str,
        timestamp: chrono::DateTime<Utc>,
        calendar_timezone: &str,
        content_digest: &ContentDigest,
        stable_entry_id: &str,
        naming_policy: &TargetNamingPolicy,
    ) -> Result<String, CoreError> {
        let active_in_root = self
            .store
            .list_active_archive_entries_for_root(concrete_storage_root)
            .await?;
        let mut occupied_paths: Vec<String> = active_in_root
            .into_iter()
            .map(|e| e.routed_relative_path)
            .collect();
        // Always treat `base_routed_path` itself as occupied when allocating a fallback/archive path.
        occupied_paths.push(base_routed_path.to_string());

        for _attempt in 0..105usize {
            let candidate = allocate_timestamp_collision_path(
                base_routed_path,
                timestamp,
                calendar_timezone,
                content_digest,
                stable_entry_id,
                naming_policy,
                |cand| {
                    occupied_paths
                        .iter()
                        .any(|p| paths_equivalent_under_policy(p, cand, naming_policy))
                },
            )?;
            let on_disk = target_adapter
                .stat_published(&candidate)
                .await
                .ok()
                .flatten()
                .is_some();
            if !on_disk {
                return Ok(candidate);
            }
            occupied_paths.push(candidate);
        }

        Err(CoreError::new(
            ErrorCode::Conflict,
            "Unable to allocate collision-free timestamped path on target",
        ))
    }
}
