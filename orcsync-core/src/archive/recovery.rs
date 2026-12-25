use super::ArchiveManager;
use crate::domain::{ArchiveEntryId, ContentDigest, CoreError, ErrorCode, PublicationState};
use crate::persistence::ArchiveEntryRecord;
use crate::platform::{DurableRecoveryRecord, TargetAdapter};
use chrono::Utc;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::Arc;

impl ArchiveManager {
    /// Recovers incomplete `Verified` or `Publishing` target stagings on agent restart and rebuilds
    /// any missing SQLite catalog entries from durable sidecar recovery records (Section 14).
    pub async fn recover_on_startup(&self) -> Result<u64, CoreError> {
        let mut recovered_count = 0u64;

        // 1. Complete any interrupted stagings that reached Verified or Publishing
        let incomplete = self.store.list_incomplete_target_stagings().await?;
        for st in incomplete {
            match st.publication_state {
                PublicationState::Verified | PublicationState::Publishing => {
                    if self
                        .finalize_and_publish_delivery(&st.delivery_id)
                        .await
                        .is_ok()
                    {
                        recovered_count += 1;
                    }
                }
                PublicationState::Receiving | PublicationState::Failed => {
                    // Resumable staging remains available for retry or bounded cleanup
                }
                PublicationState::Committed => {}
            }
        }

        // 2. Rebuild any MISSING catalog rows from durable sidecar recovery records across default,
        //    active, and historical destination roots (ADR-0002 D1.2).
        //    Skip sidecars whose `archive_entry_id` is already committed in SQLite so startup stays
        //    O(1) with respect to committed file count and never re-hashes thousands of files on launch.
        let existing_entry_ids = self.store.list_all_archive_entry_ids().await?;

        let mut seen_roots: BTreeSet<String> = BTreeSet::new();
        let mut adapters: Vec<Arc<dyn TargetAdapter>> = Vec::new();
        let default_adapter = self.target_adapter();
        let default_root_id = default_adapter.root_identifier();
        if !default_root_id.is_empty() {
            seen_roots.insert(default_root_id);
        }
        adapters.push(default_adapter);

        let mut extra_roots = self
            .store
            .list_distinct_target_endpoints()
            .await
            .unwrap_or_default();
        if let Ok(hist_roots) = self
            .store
            .list_all_distinct_historical_destination_roots()
            .await
        {
            extra_roots.extend(hist_roots);
        }
        for ep in extra_roots {
            let trimmed = ep.trim();
            if trimmed.is_empty()
                || trimmed == "default_archive"
                || !seen_roots.insert(trimmed.to_string())
            {
                continue;
            }
            if let Ok(adapter) = self.adapter_for_root(trimmed).await {
                adapters.push(adapter);
            }
        }

        // Deduplicate dual-sidecar crash states (same archive_entry_id present in both old & new root):
        // the verified sidecar with the newest (migrated_at, refreshed_at, committed_at) wins.
        let mut best_by_entry_id: HashMap<String, DurableRecoveryRecord> = HashMap::new();
        for adapter in adapters {
            let adapter_root = {
                let id = adapter.root_identifier();
                if id.is_empty() {
                    None
                } else {
                    Some(id)
                }
            };
            if let Ok(sidecars) = adapter
                .list_recovery_records_excluding(&existing_entry_ids)
                .await
            {
                for mut rec in sidecars {
                    if existing_entry_ids.contains(&rec.archive_entry_id) {
                        continue;
                    }
                    if adapter
                        .verify_published(
                            &rec.routed_relative_path,
                            rec.byte_len,
                            &rec.content_digest,
                        )
                        .await
                        .unwrap_or(false)
                    {
                        if rec.storage_root.is_none() {
                            rec.storage_root = adapter_root.clone();
                        }
                        let candidate_ts = rec
                            .migrated_at
                            .into_iter()
                            .chain(rec.refreshed_at)
                            .chain(std::iter::once(rec.committed_at))
                            .max()
                            .unwrap_or(rec.committed_at);
                        let replace = match best_by_entry_id.get(&rec.archive_entry_id) {
                            None => true,
                            Some(existing) => {
                                let existing_ts = existing
                                    .migrated_at
                                    .into_iter()
                                    .chain(existing.refreshed_at)
                                    .chain(std::iter::once(existing.committed_at))
                                    .max()
                                    .unwrap_or(existing.committed_at);
                                candidate_ts > existing_ts
                            }
                        };
                        if replace {
                            best_by_entry_id.insert(rec.archive_entry_id.clone(), rec);
                        }
                    }
                }
            }
        }
        if best_by_entry_id.is_empty() {
            return Ok(recovered_count);
        }
        let verified_sidecars: Vec<DurableRecoveryRecord> = best_by_entry_id.into_values().collect();
        let rebuilt = self
            .store
            .rebuild_catalog_from_recovery_records(&verified_sidecars)
            .await?;

        Ok(recovered_count + rebuilt)
    }

    /// Cleans up stale partial uploads older than `max_age` without touching committed content (Section 14).
    pub async fn cleanup_stale_partial_stagings(
        &self,
        max_age: chrono::Duration,
    ) -> Result<u64, CoreError> {
        let cutoff = Utc::now() - max_age;
        let incomplete = self.store.list_incomplete_target_stagings().await?;
        let mut cleaned = 0u64;
        for mut st in incomplete {
            if st.publication_state == PublicationState::Receiving && st.updated_at < cutoff {
                let adapter = self
                    .resolve_target_adapter_for_mapping(&st.contract_id, &st.mapping_id)
                    .await?;
                adapter.remove_staging(&st.staging_id).await?;
                st.bytes_received = 0;
                st.publication_state = PublicationState::Failed;
                st.updated_at = Utc::now();
                self.store.upsert_target_staging(&st).await?;
                cleaned += 1;
            }
        }
        Ok(cleaned)
    }

    /// Exports a committed archive entry to `destination_path`, verifying its content digest (Section 2 & 16).
    pub async fn export_committed_entry(
        &self,
        archive_entry_id: &ArchiveEntryId,
        destination_path: &Path,
    ) -> Result<ArchiveEntryRecord, CoreError> {
        let entry = self
            .store
            .get_archive_entry(archive_entry_id)
            .await?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::NotFound,
                    format!("Archive entry {archive_entry_id} not found"),
                )
            })?;
        let adapter: Arc<dyn TargetAdapter> = if !entry.storage_root.trim().is_empty()
            && entry.storage_root.trim() != "default_archive"
        {
            self.adapter_for_root(entry.storage_root.trim()).await?
        } else {
            self.resolve_target_adapter_for_mapping(&entry.contract_id, &entry.mapping_id)
                .await?
        };
        let bytes = adapter
            .read_published_bytes(&entry.routed_relative_path)
            .await?;
        let actual_digest = ContentDigest::blake3_from_bytes(&bytes);
        if actual_digest != entry.content_digest || (bytes.len() as u64) != entry.byte_len {
            return Err(CoreError::new(
                ErrorCode::IntegrityFailure,
                "Stored archive content failed integrity verification during export",
            ));
        }
        if let Some(parent) = destination_path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        tokio::fs::write(destination_path, &bytes).await?;
        Ok(entry)
    }
}
