use super::TransferEngine;
use crate::archive::merge_provenance_hops;
use crate::contracts::ContractManager;
use crate::domain::{
    AvailabilityState, ContractId, ContractState, CoreError, DeliveryId, DeliveryState, DeviceId,
    ErrorCode, FileId, ScanOutcome, SelectionStartMode, VersionId,
};
use crate::management::location::normalized_file_location_key;
use crate::persistence::{
    ActivationBaselineEntry, ArchiveEntryRecord, DeliveryRecord, IndexedFileRecord,
};
use crate::platform::CancellationFlag;
use chrono::Utc;
use std::collections::HashMap;
use std::time::Duration;

impl TransferEngine {
    /// Captures a fast metadata-only snapshot of pre-existing files for any `FromActivation`
    /// mapping on the newly activated contract so existing files are never synced unless modified.
    /// Does not hash or spool file bytes; if the source folder is temporarily unavailable, marks
    /// the baseline `pending` so the first subsequent complete scan records it cleanly.
    pub async fn capture_activation_baseline_if_needed(
        &self,
        contract_id: &ContractId,
        revision: u64,
        cancel: &CancellationFlag,
    ) -> Result<(), CoreError> {
        let Some(stored) = self
            .store
            .get_contract_revision(contract_id, revision)
            .await?
        else {
            return Ok(());
        };
        if stored.state != ContractState::Active {
            return Ok(());
        }
        let doc = ContractManager::parse_stored_document(&stored)?;

        for mapping in &doc.source_mappings {
            if mapping.selection_start_mode != SelectionStartMode::FromActivation {
                continue;
            }
            if self
                .store
                .get_activation_baseline_status(contract_id, revision, &mapping.mapping_id)
                .await?
                .as_deref()
                == Some("captured")
            {
                continue;
            }
            let Some((Some(collection_id), _)) = self
                .store
                .get_contract_mapping_binding(contract_id, &mapping.mapping_id)
                .await?
            else {
                continue;
            };
            let adapter = self
                .source_adapters
                .read()
                .await
                .get(&collection_id)
                .cloned();
            let Some(adapter) = adapter else {
                continue;
            };

            let enum_outcome = tokio::time::timeout(
                Duration::from_secs(10),
                adapter.enumerate(cancel),
            )
            .await;

            match enum_outcome {
                Ok(Ok(enum_res)) if enum_res.outcome == ScanOutcome::Complete => {
                    let entries: Vec<ActivationBaselineEntry> = enum_res
                        .entries
                        .iter()
                        .map(|d| ActivationBaselineEntry {
                            relative_path: d.relative_path.clone(),
                            byte_len: d.byte_len,
                            change_indicator: d.change_indicator.clone(),
                        })
                        .collect();
                    self.store
                        .save_activation_baseline(
                            contract_id,
                            revision,
                            &mapping.mapping_id,
                            &entries,
                        )
                        .await?;
                }
                _ => {
                    self.store
                        .mark_activation_baseline_pending(contract_id, revision, &mapping.mapping_id)
                        .await?;
                }
            }
        }
        Ok(())
    }

    /// Creates durable `DeliveryRecord` rows for all eligible captured versions matching an active contract revision.
    /// Reuses existing `DeliveryId`s across retries (Section 13).
    pub async fn plan_deliveries_for_contract(
        &self,
        contract_id: &ContractId,
        revision: u64,
    ) -> Result<Vec<DeliveryRecord>, CoreError> {
        let stored = self
            .store
            .get_contract_revision(contract_id, revision)
            .await?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::NotFound,
                    format!("Contract {contract_id} rev {revision} not found"),
                )
            })?;

        if stored.state != ContractState::Active {
            return Err(CoreError::new(
                ErrorCode::ContractMismatch,
                format!("Contract is not active (state={:?})", stored.state),
            ));
        }

        let doc = ContractManager::parse_stored_document(&stored)?;
        let existing_deliveries = self
            .store
            .list_deliveries_for_contract(contract_id, revision)
            .await?;
        let mut existing_by_key: HashMap<(crate::domain::MappingId, crate::domain::VersionId), DeliveryRecord> =
            existing_deliveries
                .into_iter()
                .map(|d| ((d.mapping_id.clone(), d.version_id.clone()), d))
                .collect();

        // Layer-2 runtime provenance loop-breaker (ADR-0006 D4):
        // Index active received files by (normalized_file_location_key, content_digest) and on Unix
        // also by (dev, ino, content_digest) so bind-mounts/symlinks and multi-hop cycles (A->B->C->A)
        // never bounce files back to a device already in their provenance chain, while still permitting
        // intentional copies placed in a separate outbound folder.
        let active_received = self.store.list_active_archive_entries().await?;
        let mut provenance_by_loc: HashMap<(String, String), Vec<DeviceId>> = HashMap::new();
        #[cfg(unix)]
        let mut provenance_by_inode: HashMap<(u64, u64, String), Vec<DeviceId>> = HashMap::new();
        for rec in &active_received {
            let hops = merge_provenance_hops(&rec.provenance_hops, &rec.source_device_id);
            let digest_key = rec.content_digest.to_prefixed_string();
            if !rec.storage_root.is_empty() {
                if let Some(loc_key) =
                    normalized_file_location_key(&rec.storage_root, &rec.routed_relative_path)
                {
                    let entry = provenance_by_loc
                        .entry((loc_key, digest_key.clone()))
                        .or_default();
                    for h in &hops {
                        if !entry.contains(h) && entry.len() < 16 {
                            entry.push(h.clone());
                        }
                    }
                }
                #[cfg(unix)]
                if !rec.storage_root.starts_with("content://") {
                    use std::os::unix::fs::MetadataExt;
                    let full = std::path::Path::new(&rec.storage_root)
                        .join(&rec.routed_relative_path);
                    if let Ok(meta) = std::fs::metadata(&full) {
                        let entry = provenance_by_inode
                            .entry((meta.dev(), meta.ino(), digest_key))
                            .or_default();
                        for h in &hops {
                            if !entry.contains(h) && entry.len() < 16 {
                                entry.push(h.clone());
                            }
                        }
                    }
                }
            }
        }

        let mut planned = Vec::new();

        for mapping in &doc.source_mappings {
            let Some((Some(collection_id), _)) = self
                .store
                .get_contract_mapping_binding(contract_id, &mapping.mapping_id)
                .await?
            else {
                continue;
            };
            let source_root_id = self
                .source_adapters
                .read()
                .await
                .get(&collection_id)
                .and_then(|a| a.root_identifier());

            let activation_baseline =
                if mapping.selection_start_mode == SelectionStartMode::FromActivation {
                    let status = self
                        .store
                        .get_activation_baseline_status(contract_id, revision, &mapping.mapping_id)
                        .await?;
                    if status.as_deref() == Some("captured") {
                        Some(
                            self.store
                                .list_activation_baseline_entries(
                                    contract_id,
                                    revision,
                                    &mapping.mapping_id,
                                )
                                .await?,
                        )
                    } else {
                        None
                    }
                } else {
                    None
                };

            let versions = self
                .store
                .list_captured_versions_for_collection(&collection_id)
                .await?;
            let indexed_by_id: HashMap<FileId, IndexedFileRecord> = self
                .store
                .list_indexed_files(&collection_id)
                .await?
                .into_iter()
                .map(|f| (f.file_id.clone(), f))
                .collect();
            let mut latest_version_by_file: HashMap<FileId, VersionId> = HashMap::new();
            for v in &versions {
                latest_version_by_file.insert(v.file_id.clone(), v.version_id.clone());
            }

            for ver in versions {
                // Enforce explicit contract SelectionStartMode (Section 18)
                if mapping.selection_start_mode == SelectionStartMode::FromActivation {
                    if ver.journal_seq_no <= stored.activated_at_seq_no {
                        continue;
                    }
                    if let Some(ref baseline) = activation_baseline {
                        if let Some((base_len, base_ci)) = baseline.get(&ver.relative_path) {
                            let same_indicator = match (
                                base_ci.as_deref(),
                                ver.source_change_indicator.as_deref(),
                            ) {
                                (Some(b), Some(v)) => b == v,
                                (None, None) => true,
                                _ => false,
                            };
                            if *base_len == ver.byte_len && same_indicator {
                                continue;
                            }
                        }
                    }
                }

                if !mapping.matches_file(&ver.relative_path, ver.byte_len) {
                    continue;
                }

                // Runtime provenance loop-breaker: check if this exact file resides at an active
                // received location (or same POSIX inode) with matching content digest.
                let mut matched_hops: Vec<DeviceId> = Vec::new();
                if let Some(ref src_root) = source_root_id {
                    let digest_key = ver.content_digest.to_prefixed_string();
                    if let Some(loc_key) =
                        normalized_file_location_key(src_root, &ver.relative_path)
                    {
                        if let Some(hops) = provenance_by_loc.get(&(loc_key, digest_key.clone())) {
                            for h in hops {
                                if !matched_hops.contains(h) && matched_hops.len() < 16 {
                                    matched_hops.push(h.clone());
                                }
                            }
                        }
                    }
                    #[cfg(unix)]
                    if matched_hops.is_empty() && !src_root.starts_with("content://") {
                        use std::os::unix::fs::MetadataExt;
                        let full = std::path::Path::new(src_root).join(&ver.relative_path);
                        if let Ok(meta) = std::fs::metadata(&full) {
                            if let Some(hops) =
                                provenance_by_inode.get(&(meta.dev(), meta.ino(), digest_key))
                            {
                                for h in hops {
                                    if !matched_hops.contains(h) && matched_hops.len() < 16 {
                                        matched_hops.push(h.clone());
                                    }
                                }
                            }
                        }
                    }
                }

                // Suppress loopback echo if the target peer is already in this file's provenance chain.
                if matched_hops.contains(&stored.target_device_id) {
                    continue;
                }

                let key = (mapping.mapping_id.clone(), ver.version_id.clone());
                if let Some(existing) = existing_by_key.remove(&key) {
                    planned.push(existing);
                    continue;
                }

                // Never plan a brand-new Pending delivery for an un-spooled version if the file
                // has already disappeared or was superseded by a newer captured version.
                if ver.spool_object_id.is_none() {
                    if latest_version_by_file.get(&ver.file_id) != Some(&ver.version_id) {
                        continue;
                    }
                    if indexed_by_id.get(&ver.file_id).is_some_and(|f| {
                        matches!(
                            f.availability_state,
                            AvailabilityState::Disappeared | AvailabilityState::Missed
                        )
                    }) {
                        continue;
                    }
                }

                let now = Utc::now();
                let candidate = DeliveryRecord {
                    delivery_id: DeliveryId::generate(),
                    contract_id: contract_id.clone(),
                    contract_revision: revision,
                    contract_digest: stored.document_digest.clone(),
                    mapping_id: mapping.mapping_id.clone(),
                    version_id: ver.version_id.clone(),
                    source_relative_path: ver.relative_path.clone(),
                    byte_len: ver.byte_len,
                    content_digest: ver.content_digest.clone(),
                    metadata: ver.metadata.clone(),
                    journal_seq_no: ver.journal_seq_no,
                    state: DeliveryState::Pending,
                    bytes_transferred: 0,
                    attempt_count: 0,
                    last_error_code: None,
                    last_error_message: None,
                    committed_archive_entry_id: None,
                    provenance_hops: matched_hops,
                    created_at: now,
                    updated_at: now,
                };
                let persisted = self.store.ensure_delivery(&candidate).await?;
                planned.push(persisted);
            }
        }

        let _ = std::mem::size_of::<ArchiveEntryRecord>();
        Ok(planned)
    }
}
