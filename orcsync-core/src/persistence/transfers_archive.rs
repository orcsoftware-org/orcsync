use super::{
    parse_dt, ArchiveEntryRecord, ContractProgressSummary, DeliveryRecord, PersistenceStore,
    TargetStagingRecord,
};
use crate::domain::{
    ArchiveEntryId, ArchiveEntryState, CollectionId, ContentDigest, ContractId, CoreError,
    DeliveryId, DeliveryState, DeviceId, ErrorCode, ExtractedMetadata, FileId, MappingId,
    PublicationState, RefreshRequestId, VersionId,
};
use crate::platform::DurableRecoveryRecord;
use chrono::{DateTime, Utc};
use sqlx::Row;

impl PersistenceStore {
    pub async fn list_archive_path_digests(
        &self,
    ) -> Result<Vec<(String, ContentDigest)>, CoreError> {
        let rows = sqlx::query(
            "SELECT routed_relative_path, content_digest FROM archive_entries WHERE entry_state = 'active'",
        )
        .fetch_all(&self.pool)
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let path: String = r.get("routed_relative_path");
            let digest = ContentDigest::parse_prefixed(&r.get::<String, _>("content_digest"))?;
            out.push((path, digest));
        }
        Ok(out)
    }

    pub async fn list_active_archive_entries_for_root(
        &self,
        storage_root: &str,
    ) -> Result<Vec<ArchiveEntryRecord>, CoreError> {
        let rows = sqlx::query(
            "SELECT * FROM archive_entries
             WHERE storage_root = ? AND entry_state = 'active'
             ORDER BY committed_at DESC, archive_entry_id DESC",
        )
        .bind(storage_root)
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(parse_archive_entry_row).collect()
    }

    pub async fn list_incomplete_staging_path_digests(
        &self,
    ) -> Result<Vec<(DeliveryId, String, ContentDigest)>, CoreError> {
        let rows = sqlx::query(
            "SELECT delivery_id, routed_relative_path, content_digest FROM target_staging_publications WHERE publication_state != 'committed'",
        )
        .fetch_all(&self.pool)
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let delivery_id = DeliveryId::new(r.get::<String, _>("delivery_id"))?;
            let path: String = r.get("routed_relative_path");
            let digest = ContentDigest::parse_prefixed(&r.get::<String, _>("content_digest"))?;
            out.push((delivery_id, path, digest));
        }
        Ok(out)
    }

    /// Persists a logical delivery before transmission or returns existing delivery for the same `(contract_id, revision, mapping_id, version_id)` (Section 13).
    pub async fn ensure_delivery(&self, candidate: &DeliveryRecord) -> Result<DeliveryRecord, CoreError> {
        let _guard = self.writer_lock.lock().await;
        let existing = sqlx::query(
            "SELECT * FROM deliveries WHERE contract_id = ? AND contract_revision = ? AND mapping_id = ? AND version_id = ?",
        )
        .bind(candidate.contract_id.as_str())
        .bind(candidate.contract_revision as i64)
        .bind(candidate.mapping_id.as_str())
        .bind(candidate.version_id.as_str())
        .fetch_optional(&self.pool)
        .await?;

        if let Some(row) = existing {
            return parse_delivery_row(&row);
        }

        let metadata_json = serde_json::to_string(&candidate.metadata).map_err(|e| {
            CoreError::new(
                ErrorCode::InternalFailure,
                format!("Metadata serialization failed: {e}"),
            )
        })?;

        let hops_json = serde_json::to_string(&candidate.provenance_hops).unwrap_or_else(|_| "[]".to_string());

        sqlx::query(
            "INSERT INTO deliveries (
                delivery_id, contract_id, contract_revision, contract_digest, mapping_id,
                version_id, source_relative_path, byte_len, content_digest, metadata_json,
                journal_seq_no, state, bytes_transferred, attempt_count, last_error_code,
                last_error_message, committed_archive_entry_id, provenance_hops_json, created_at, updated_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(candidate.delivery_id.as_str())
        .bind(candidate.contract_id.as_str())
        .bind(candidate.contract_revision as i64)
        .bind(candidate.contract_digest.to_prefixed_string())
        .bind(candidate.mapping_id.as_str())
        .bind(candidate.version_id.as_str())
        .bind(&candidate.source_relative_path)
        .bind(candidate.byte_len as i64)
        .bind(candidate.content_digest.to_prefixed_string())
        .bind(metadata_json)
        .bind(candidate.journal_seq_no)
        .bind(candidate.state.as_str())
        .bind(candidate.bytes_transferred as i64)
        .bind(candidate.attempt_count as i64)
        .bind(&candidate.last_error_code)
        .bind(&candidate.last_error_message)
        .bind(
            candidate
                .committed_archive_entry_id
                .as_ref()
                .map(ArchiveEntryId::as_str),
        )
        .bind(hops_json)
        .bind(candidate.created_at.to_rfc3339())
        .bind(candidate.updated_at.to_rfc3339())
        .execute(&self.pool)
        .await?;

        Ok(candidate.clone())
    }

    pub async fn update_delivery_progress(
        &self,
        delivery_id: &DeliveryId,
        state: DeliveryState,
        bytes_transferred: u64,
        attempt_count: u32,
        error_code: Option<ErrorCode>,
        error_message: Option<&str>,
        committed_archive_entry_id: Option<&ArchiveEntryId>,
    ) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        let code_str = error_code.and_then(|c| {
            serde_json::to_value(c)
                .ok()
                .and_then(|v| v.as_str().map(str::to_string))
        });
        sqlx::query(
            "UPDATE deliveries SET
                state = ?,
                bytes_transferred = ?,
                attempt_count = ?,
                last_error_code = ?,
                last_error_message = ?,
                committed_archive_entry_id = COALESCE(?, committed_archive_entry_id),
                updated_at = ?
             WHERE delivery_id = ?",
        )
        .bind(state.as_str())
        .bind(bytes_transferred as i64)
        .bind(attempt_count as i64)
        .bind(code_str)
        .bind(error_message)
        .bind(committed_archive_entry_id.map(ArchiveEntryId::as_str))
        .bind(Utc::now().to_rfc3339())
        .bind(delivery_id.as_str())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn get_delivery(
        &self,
        delivery_id: &DeliveryId,
    ) -> Result<Option<DeliveryRecord>, CoreError> {
        let row = sqlx::query("SELECT * FROM deliveries WHERE delivery_id = ?")
            .bind(delivery_id.as_str())
            .fetch_optional(&self.pool)
            .await?;
        match row {
            Some(r) => Ok(Some(parse_delivery_row(&r)?)),
            None => Ok(None),
        }
    }

    pub async fn list_deliveries_for_contract(
        &self,
        contract_id: &ContractId,
        contract_revision: u64,
    ) -> Result<Vec<DeliveryRecord>, CoreError> {
        let rows = sqlx::query(
            "SELECT * FROM deliveries WHERE contract_id = ? AND contract_revision = ? ORDER BY journal_seq_no ASC, delivery_id ASC",
        )
        .bind(contract_id.as_str())
        .bind(contract_revision as i64)
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(parse_delivery_row).collect()
    }

    /// Computes per-contract durable progress including the contiguous acknowledged watermark
    /// when deliveries complete out of order (Section 8).
    pub async fn compute_contract_progress(
        &self,
        contract_id: &ContractId,
        contract_revision: u64,
    ) -> Result<ContractProgressSummary, CoreError> {
        let deliveries = self
            .list_deliveries_for_contract(contract_id, contract_revision)
            .await?;
        let mut watermark = 0i64;
        let mut all_prior_committed = true;
        let mut committed_count = 0u64;
        let mut pending_count = 0u64;
        let mut in_flight_count = 0u64;
        let mut suspended_user_action_count = 0u64;
        let mut failed_terminal_count = 0u64;

        for d in &deliveries {
            match d.state {
                DeliveryState::Committed => {
                    committed_count += 1;
                    if all_prior_committed {
                        watermark = d.journal_seq_no;
                    }
                }
                DeliveryState::SkippedMissing => {
                    // Retired un-spooled delivery whose source vanished before transfer:
                    // neither pending nor counted as a failed delivery.
                    if all_prior_committed {
                        watermark = d.journal_seq_no;
                    }
                }
                DeliveryState::Pending | DeliveryState::DeferredMetadata => {
                    pending_count += 1;
                    all_prior_committed = false;
                }
                DeliveryState::Offered | DeliveryState::Transferring => {
                    in_flight_count += 1;
                    all_prior_committed = false;
                }
                DeliveryState::SuspendedUserAction => {
                    suspended_user_action_count += 1;
                    all_prior_committed = false;
                }
                DeliveryState::FailedTerminal => {
                    failed_terminal_count += 1;
                    all_prior_committed = false;
                }
            }
        }

        Ok(ContractProgressSummary {
            contract_id: contract_id.clone(),
            contract_revision,
            contiguous_acknowledged_watermark_seq: watermark,
            committed_count,
            pending_count,
            in_flight_count,
            suspended_user_action_count,
            failed_terminal_count,
        })
    }

    pub async fn upsert_target_staging(&self, rec: &TargetStagingRecord) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        let metadata_json = serde_json::to_string(&rec.metadata).map_err(|e| {
            CoreError::new(
                ErrorCode::InternalFailure,
                format!("Metadata serialization failed: {e}"),
            )
        })?;
        let mut tx = self.pool.begin().await?;
        if rec.refresh_request_id.is_some() {
            // Clear the superseded historical committed staging row for this archive_entry_id
            // so the new refresh delivery can stage cleanly without violating UNIQUE(archive_entry_id).
            sqlx::query(
                "DELETE FROM target_staging_publications
                 WHERE archive_entry_id = ? AND delivery_id != ? AND publication_state = 'committed'",
            )
            .bind(rec.archive_entry_id.as_str())
            .bind(rec.delivery_id.as_str())
            .execute(&mut *tx)
            .await?;
        }
        let hops_json =
            serde_json::to_string(&rec.provenance_hops).unwrap_or_else(|_| "[]".to_string());
        sqlx::query(
            "INSERT INTO target_staging_publications (
                delivery_id, source_device_id, contract_id, contract_revision, contract_digest,
                mapping_id, captured_version_id, source_relative_path, routed_relative_path,
                staging_id, archive_entry_id, byte_len, bytes_received, content_digest,
                metadata_json, publication_state, recovery_record_ref, updated_at, refresh_request_id,
                provenance_hops_json
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(delivery_id) DO UPDATE SET
                routed_relative_path = excluded.routed_relative_path,
                bytes_received = excluded.bytes_received,
                publication_state = excluded.publication_state,
                recovery_record_ref = COALESCE(excluded.recovery_record_ref, target_staging_publications.recovery_record_ref),
                updated_at = excluded.updated_at,
                refresh_request_id = COALESCE(excluded.refresh_request_id, target_staging_publications.refresh_request_id),
                provenance_hops_json = excluded.provenance_hops_json",
        )
        .bind(rec.delivery_id.as_str())
        .bind(rec.source_device_id.as_str())
        .bind(rec.contract_id.as_str())
        .bind(rec.contract_revision as i64)
        .bind(rec.contract_digest.to_prefixed_string())
        .bind(rec.mapping_id.as_str())
        .bind(rec.captured_version_id.as_str())
        .bind(&rec.source_relative_path)
        .bind(&rec.routed_relative_path)
        .bind(&rec.staging_id)
        .bind(rec.archive_entry_id.as_str())
        .bind(rec.byte_len as i64)
        .bind(rec.bytes_received as i64)
        .bind(rec.content_digest.to_prefixed_string())
        .bind(metadata_json)
        .bind(rec.publication_state.as_str())
        .bind(&rec.recovery_record_ref)
        .bind(rec.updated_at.to_rfc3339())
        .bind(rec.refresh_request_id.as_ref().map(RefreshRequestId::as_str))
        .bind(hops_json)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn get_target_staging(
        &self,
        delivery_id: &DeliveryId,
    ) -> Result<Option<TargetStagingRecord>, CoreError> {
        let row =
            sqlx::query("SELECT * FROM target_staging_publications WHERE delivery_id = ?")
                .bind(delivery_id.as_str())
                .fetch_optional(&self.pool)
                .await?;
        match row {
            Some(r) => Ok(Some(parse_target_staging_row(&r)?)),
            None => Ok(None),
        }
    }

    pub async fn list_incomplete_target_stagings(&self) -> Result<Vec<TargetStagingRecord>, CoreError> {
        let rows = sqlx::query(
            "SELECT * FROM target_staging_publications WHERE publication_state != 'committed' ORDER BY updated_at ASC",
        )
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(parse_target_staging_row).collect()
    }

    /// Atomically transitions staging to `committed` and inserts the `archive_entries` catalog row.
    pub async fn commit_archive_entry(&self, entry: &ArchiveEntryRecord) -> Result<(), CoreError> {
        self.commit_archive_entry_with_collision_transition(entry, None, None)
            .await
    }

    /// Atomically transitions staging to `committed`, inserts `entry`, and optionally either:
    /// - marks an existing same-contract entry as `superseded` (`replace` policy), OR
    /// - updates an existing same-contract entry's `routed_relative_path` + `recovery_record_ref` (`rename_and_replace` policy).
    pub async fn commit_archive_entry_with_collision_transition(
        &self,
        entry: &ArchiveEntryRecord,
        supersede_entry_id: Option<&ArchiveEntryId>,
        rename_previous: Option<(&ArchiveEntryId, &str, &str)>,
    ) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let metadata_json = serde_json::to_string(&entry.metadata).map_err(|e| {
            CoreError::new(
                ErrorCode::InternalFailure,
                format!("Metadata serialization failed: {e}"),
            )
        })?;
        let hops_json =
            serde_json::to_string(&entry.provenance_hops).unwrap_or_else(|_| "[]".to_string());

        if let Some(old_id) = supersede_entry_id {
            sqlx::query(
                "UPDATE archive_entries
                 SET entry_state = 'superseded',
                     superseded_by_entry_id = ?
                 WHERE archive_entry_id = ?",
            )
            .bind(entry.archive_entry_id.as_str())
            .bind(old_id.as_str())
            .execute(&mut *tx)
            .await?;
        }

        if let Some((old_id, archived_rel_path, new_recovery_ref)) = rename_previous {
            sqlx::query(
                "UPDATE archive_entries
                 SET routed_relative_path = ?,
                     recovery_record_ref = ?
                 WHERE archive_entry_id = ?",
            )
            .bind(archived_rel_path)
            .bind(new_recovery_ref)
            .bind(old_id.as_str())
            .execute(&mut *tx)
            .await?;
        }

        sqlx::query(
            "INSERT INTO archive_entries (
                archive_entry_id, delivery_id, source_device_id, contract_id, contract_revision,
                contract_digest, mapping_id, source_relative_path, captured_version_id,
                routed_relative_path, byte_len, content_digest, metadata_json,
                recovery_record_ref, committed_at, storage_root, policy_seq, migrated_at, refreshed_at,
                entry_state, superseded_by_entry_id, missing_acknowledged_at, provenance_hops_json
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(archive_entry_id) DO NOTHING",
        )
        .bind(entry.archive_entry_id.as_str())
        .bind(entry.delivery_id.as_str())
        .bind(entry.source_device_id.as_str())
        .bind(entry.contract_id.as_str())
        .bind(entry.contract_revision as i64)
        .bind(entry.contract_digest.to_prefixed_string())
        .bind(entry.mapping_id.as_str())
        .bind(&entry.source_relative_path)
        .bind(entry.captured_version_id.as_str())
        .bind(&entry.routed_relative_path)
        .bind(entry.byte_len as i64)
        .bind(entry.content_digest.to_prefixed_string())
        .bind(metadata_json)
        .bind(&entry.recovery_record_ref)
        .bind(entry.committed_at.to_rfc3339())
        .bind(&entry.storage_root)
        .bind(entry.policy_seq)
        .bind(entry.migrated_at.map(|d| d.to_rfc3339()))
        .bind(entry.refreshed_at.map(|d| d.to_rfc3339()))
        .bind(entry.entry_state.as_str())
        .bind(entry.superseded_by_entry_id.as_ref().map(ArchiveEntryId::as_str))
        .bind(entry.missing_acknowledged_at.map(|d| d.to_rfc3339()))
        .bind(hops_json)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "UPDATE target_staging_publications SET publication_state = 'committed', recovery_record_ref = ?, updated_at = ? WHERE delivery_id = ?",
        )
        .bind(&entry.recovery_record_ref)
        .bind(Utc::now().to_rfc3339())
        .bind(entry.delivery_id.as_str())
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(())
    }

    pub async fn get_archive_entry_by_delivery(
        &self,
        delivery_id: &DeliveryId,
    ) -> Result<Option<ArchiveEntryRecord>, CoreError> {
        let row = sqlx::query("SELECT * FROM archive_entries WHERE delivery_id = ?")
            .bind(delivery_id.as_str())
            .fetch_optional(&self.pool)
            .await?;
        match row {
            Some(r) => Ok(Some(parse_archive_entry_row(&r)?)),
            None => Ok(None),
        }
    }

    pub async fn get_archive_entry(
        &self,
        archive_entry_id: &ArchiveEntryId,
    ) -> Result<Option<ArchiveEntryRecord>, CoreError> {
        let row = sqlx::query("SELECT * FROM archive_entries WHERE archive_entry_id = ?")
            .bind(archive_entry_id.as_str())
            .fetch_optional(&self.pool)
            .await?;
        match row {
            Some(r) => Ok(Some(parse_archive_entry_row(&r)?)),
            None => Ok(None),
        }
    }

    pub async fn list_archive_entries(&self) -> Result<Vec<ArchiveEntryRecord>, CoreError> {
        let rows =
            sqlx::query("SELECT * FROM archive_entries ORDER BY committed_at ASC, archive_entry_id ASC")
                .fetch_all(&self.pool)
                .await?;
        rows.iter().map(parse_archive_entry_row).collect()
    }

    /// Lightweight primary-key query returning all committed `archive_entry_id`s so startup
    /// crash recovery can skip already-indexed sidecars without re-hashing thousands of files.
    pub async fn list_all_archive_entry_ids(
        &self,
    ) -> Result<std::collections::HashSet<String>, CoreError> {
        let rows = sqlx::query("SELECT archive_entry_id FROM archive_entries")
            .fetch_all(&self.pool)
            .await?;
        let mut ids = std::collections::HashSet::with_capacity(rows.len());
        for row in rows {
            ids.insert(row.get::<String, _>("archive_entry_id"));
        }
        Ok(ids)
    }

    /// Rebuilds missing `archive_entries` rows from durable sidecar recovery records (Section 14).
    pub async fn rebuild_catalog_from_recovery_records(
        &self,
        records: &[DurableRecoveryRecord],
    ) -> Result<u64, CoreError> {
        let _guard = self.writer_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let mut restored = 0u64;

        for rec in records {
            let recovery_ref = format!(
                "{}/recovery/{}.json",
                crate::platform::RESERVED_INTERNAL_NAMESPACE,
                rec.archive_entry_id
            );
            let res = sqlx::query(
                "INSERT INTO archive_entries (
                    archive_entry_id, delivery_id, source_device_id, contract_id, contract_revision,
                    contract_digest, mapping_id, source_relative_path, captured_version_id,
                    routed_relative_path, byte_len, content_digest, metadata_json,
                    recovery_record_ref, committed_at, storage_root, migrated_at, refreshed_at
                 ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                 ON CONFLICT(archive_entry_id) DO NOTHING",
            )
            .bind(&rec.archive_entry_id)
            .bind(&rec.delivery_id)
            .bind(&rec.source_device_id)
            .bind(&rec.contract_id)
            .bind(rec.contract_revision as i64)
            .bind(rec.contract_digest.to_prefixed_string())
            .bind(&rec.mapping_id)
            .bind(&rec.source_relative_path)
            .bind(&rec.captured_version_id)
            .bind(&rec.routed_relative_path)
            .bind(rec.byte_len as i64)
            .bind(rec.content_digest.to_prefixed_string())
            .bind(&rec.metadata_json)
            .bind(recovery_ref)
            .bind(rec.committed_at.to_rfc3339())
            .bind(rec.storage_root.as_deref().unwrap_or(""))
            .bind(rec.migrated_at.map(|d| d.to_rfc3339()))
            .bind(rec.refreshed_at.map(|d| d.to_rfc3339()))
            .execute(&mut *tx)
            .await?;
            restored += res.rows_affected();
        }
        tx.commit().await?;
        Ok(restored)
    }

    pub async fn record_receive_session_progress(
        &self,
        contract_id: &ContractId,
        last_sync_added_files: u64,
        last_sync_at: DateTime<Utc>,
    ) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        sqlx::query(
            "INSERT INTO contract_receive_sessions (contract_id, last_sync_added_files, last_sync_at)
             VALUES (?, ?, ?)
             ON CONFLICT(contract_id) DO UPDATE SET
               last_sync_added_files = excluded.last_sync_added_files,
               last_sync_at = excluded.last_sync_at",
        )
        .bind(contract_id.as_str())
        .bind(last_sync_added_files as i64)
        .bind(last_sync_at.to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_receive_sessions(
        &self,
    ) -> Result<std::collections::BTreeMap<ContractId, (u64, Option<DateTime<Utc>>)>, CoreError> {
        let rows = sqlx::query(
            "SELECT contract_id, last_sync_added_files, last_sync_at FROM contract_receive_sessions",
        )
        .fetch_all(&self.pool)
        .await?;
        let mut out = std::collections::BTreeMap::new();
        for r in rows {
            let cid = ContractId::new(r.get::<String, _>("contract_id"))?;
            let added = r.get::<i64, _>("last_sync_added_files").max(0) as u64;
            let dt = r
                .get::<Option<String>, _>("last_sync_at")
                .map(|s| parse_dt(&s))
                .transpose()?;
            out.insert(cid, (added, dt));
        }
        Ok(out)
    }

    pub async fn count_archive_entries_by_contract(
        &self,
    ) -> Result<std::collections::BTreeMap<ContractId, (u64, Option<DateTime<Utc>>)>, CoreError> {
        let rows = sqlx::query(
            "SELECT contract_id, COUNT(*) AS cnt, MAX(committed_at) AS max_committed_at
             FROM archive_entries
             WHERE entry_state = 'active'
             GROUP BY contract_id",
        )
        .fetch_all(&self.pool)
        .await?;
        let mut out = std::collections::BTreeMap::new();
        for r in rows {
            let cid = ContractId::new(r.get::<String, _>("contract_id"))?;
            let cnt = r.get::<i64, _>("cnt").max(0) as u64;
            let dt = r
                .get::<Option<String>, _>("max_committed_at")
                .map(|s| parse_dt(&s))
                .transpose()?;
            out.insert(cid, (cnt, dt));
        }
        Ok(out)
    }

    pub async fn list_archive_entries_for_contract(
        &self,
        contract_id: &ContractId,
    ) -> Result<Vec<ArchiveEntryRecord>, CoreError> {
        let rows = sqlx::query(
            "SELECT * FROM archive_entries WHERE contract_id = ? ORDER BY committed_at ASC, archive_entry_id ASC",
        )
        .bind(contract_id.as_str())
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(parse_archive_entry_row).collect()
    }

    pub async fn list_active_archive_entries_for_contract(
        &self,
        contract_id: &ContractId,
    ) -> Result<Vec<ArchiveEntryRecord>, CoreError> {
        let rows = sqlx::query(
            "SELECT * FROM archive_entries
             WHERE contract_id = ? AND entry_state = 'active'
             ORDER BY committed_at ASC, archive_entry_id ASC",
        )
        .bind(contract_id.as_str())
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(parse_archive_entry_row).collect()
    }

    pub async fn list_active_archive_entries(&self) -> Result<Vec<ArchiveEntryRecord>, CoreError> {
        let rows = sqlx::query(
            "SELECT * FROM archive_entries
             WHERE entry_state = 'active'
             ORDER BY committed_at ASC, archive_entry_id ASC",
        )
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(parse_archive_entry_row).collect()
    }

    pub async fn list_archive_path_digests_for_root_excluding_contract(
        &self,
        storage_root: &str,
        exclude_contract_id: &ContractId,
    ) -> Result<Vec<(String, ContentDigest)>, CoreError> {
        let rows = sqlx::query(
            "SELECT routed_relative_path, content_digest
             FROM archive_entries
             WHERE storage_root = ? AND contract_id != ? AND entry_state = 'active'",
        )
        .bind(storage_root)
        .bind(exclude_contract_id.as_str())
        .fetch_all(&self.pool)
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let path: String = r.get("routed_relative_path");
            let digest = ContentDigest::parse_prefixed(&r.get::<String, _>("content_digest"))?;
            out.push((path, digest));
        }
        Ok(out)
    }

    pub async fn count_other_archive_entries_sharing_physical_file(
        &self,
        storage_root: &str,
        routed_relative_path: &str,
        exclude_contract_id: &ContractId,
    ) -> Result<u64, CoreError> {
        let row = sqlx::query(
            "SELECT COUNT(*) AS cnt FROM archive_entries
             WHERE storage_root = ? AND routed_relative_path = ? AND contract_id != ? AND entry_state = 'active'",
        )
        .bind(storage_root)
        .bind(routed_relative_path)
        .bind(exclude_contract_id.as_str())
        .fetch_one(&self.pool)
        .await?;
        Ok(row.get::<i64, _>("cnt").max(0) as u64)
    }

    pub async fn list_incomplete_target_stagings_for_contract(
        &self,
        contract_id: &ContractId,
    ) -> Result<Vec<TargetStagingRecord>, CoreError> {
        let rows = sqlx::query(
            "SELECT * FROM target_staging_publications
             WHERE contract_id = ? AND publication_state != 'committed'
             ORDER BY updated_at ASC",
        )
        .bind(contract_id.as_str())
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(parse_target_staging_row).collect()
    }

    pub async fn delete_receiving_target_stagings_for_contract(
        &self,
        contract_id: &ContractId,
    ) -> Result<Vec<(MappingId, String)>, CoreError> {
        let _guard = self.writer_lock.lock().await;
        let rows = sqlx::query(
            "SELECT mapping_id, staging_id FROM target_staging_publications
             WHERE contract_id = ? AND publication_state IN ('receiving', 'failed')",
        )
        .bind(contract_id.as_str())
        .fetch_all(&self.pool)
        .await?;
        let mut removed = Vec::with_capacity(rows.len());
        for r in rows {
            removed.push((
                MappingId::new(r.get::<String, _>("mapping_id"))?,
                r.get::<String, _>("staging_id"),
            ));
        }
        sqlx::query(
            "DELETE FROM target_staging_publications
             WHERE contract_id = ? AND publication_state IN ('receiving', 'failed')",
        )
        .bind(contract_id.as_str())
        .execute(&self.pool)
        .await?;
        Ok(removed)
    }

    /// Marks any `pending` or `deferred_metadata` un-spooled (`spool_object_id IS NULL`)
    /// deliveries for `file_id` as `skipped_missing`, returning `(contract_id, source_relative_path)`
    /// for each retired delivery. When `exclude_version_id` is `Some`, deliveries for that
    /// version are preserved (used when a newer in-place capture supersedes an older un-sent version).
    pub async fn retire_unspooled_pending_deliveries_for_file(
        &self,
        file_id: &FileId,
        exclude_version_id: Option<&VersionId>,
        reason: &str,
    ) -> Result<Vec<(ContractId, String)>, CoreError> {
        let _guard = self.writer_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let now_str = Utc::now().to_rfc3339();
        let rows = sqlx::query(
            "SELECT d.delivery_id, d.contract_id, d.source_relative_path
             FROM deliveries d
             JOIN captured_versions cv ON d.version_id = cv.version_id
             WHERE cv.file_id = ?
               AND cv.spool_object_id IS NULL
               AND d.state IN ('pending', 'deferred_metadata')
               AND (? IS NULL OR d.version_id != ?)",
        )
        .bind(file_id.as_str())
        .bind(exclude_version_id.map(VersionId::as_str))
        .bind(exclude_version_id.map(VersionId::as_str))
        .fetch_all(&mut *tx)
        .await?;

        let mut retired = Vec::with_capacity(rows.len());
        for row in rows {
            let did: String = row.get("delivery_id");
            let cid = ContractId::new(row.get::<String, _>("contract_id"))?;
            let rel: String = row.get("source_relative_path");
            sqlx::query(
                "UPDATE deliveries
                 SET state = 'skipped_missing',
                     last_error_code = 'unavailable_source',
                     last_error_message = ?,
                     updated_at = ?
                 WHERE delivery_id = ?",
            )
            .bind(reason)
            .bind(&now_str)
            .bind(&did)
            .execute(&mut *tx)
            .await?;
            retired.push((cid, rel));
        }
        tx.commit().await?;
        Ok(retired)
    }

    /// Returns `(collection_id, relative_path, journal_seq_no, byte_len)` if `file_id`'s latest
    /// captured version is un-spooled (`spool_object_id IS NULL`) and has no `deliveries` row yet.
    pub async fn latest_unplanned_unspooled_version_for_file(
        &self,
        file_id: &FileId,
    ) -> Result<Option<(CollectionId, String, i64, u64)>, CoreError> {
        let row = sqlx::query(
            "SELECT cv.version_id, cv.collection_id, cv.relative_path, cv.journal_seq_no, cv.byte_len, cv.spool_object_id
             FROM captured_versions cv
             WHERE cv.file_id = ?
             ORDER BY cv.journal_seq_no DESC, cv.version_id DESC
             LIMIT 1",
        )
        .bind(file_id.as_str())
        .fetch_optional(&self.pool)
        .await?;
        let Some(r) = row else {
            return Ok(None);
        };
        let spool: Option<String> = r.get("spool_object_id");
        if spool.is_some() {
            return Ok(None);
        }
        let vid: String = r.get("version_id");
        let existing_delivery = sqlx::query(
            "SELECT 1 FROM deliveries WHERE version_id = ? LIMIT 1",
        )
        .bind(&vid)
        .fetch_optional(&self.pool)
        .await?;
        if existing_delivery.is_some() {
            return Ok(None);
        }
        let col_id = CollectionId::new(r.get::<String, _>("collection_id"))?;
        let rel: String = r.get("relative_path");
        let seq_no: i64 = r.get("journal_seq_no");
        let byte_len = r.get::<i64, _>("byte_len").max(0) as u64;
        Ok(Some((col_id, rel, seq_no, byte_len)))
    }

    /// Finds the most recent `committed` delivery for the same `(contract_id, mapping_id, file_id)`
    /// with identical `content_digest` so `RenameHandlingPolicy::RenameExisting` can ask the receiver
    /// to rename/move the existing file instead of re-transferring bytes.
    pub async fn find_latest_committed_delivery_for_file(
        &self,
        contract_id: &ContractId,
        mapping_id: &MappingId,
        file_id: &FileId,
        content_digest: &ContentDigest,
        exclude_delivery_id: &DeliveryId,
    ) -> Result<Option<(DeliveryId, String)>, CoreError> {
        let row = sqlx::query(
            "SELECT d.delivery_id, d.source_relative_path
             FROM deliveries d
             JOIN captured_versions cv ON d.version_id = cv.version_id
             WHERE d.contract_id = ?
               AND d.mapping_id = ?
               AND cv.file_id = ?
               AND d.state = 'committed'
               AND d.content_digest = ?
               AND d.delivery_id != ?
             ORDER BY d.journal_seq_no DESC, d.updated_at DESC
             LIMIT 1",
        )
        .bind(contract_id.as_str())
        .bind(mapping_id.as_str())
        .bind(file_id.as_str())
        .bind(content_digest.to_prefixed_string())
        .bind(exclude_delivery_id.as_str())
        .fetch_optional(&self.pool)
        .await?;
        match row {
            Some(r) => Ok(Some((
                DeliveryId::new(r.get::<String, _>("delivery_id"))?,
                r.get::<String, _>("source_relative_path"),
            ))),
            None => Ok(None),
        }
    }

    pub async fn mark_delivery_skipped_missing(
        &self,
        delivery_id: &DeliveryId,
        attempt_count: u32,
        reason: &str,
    ) -> Result<(), CoreError> {
        self.update_delivery_progress(
            delivery_id,
            DeliveryState::SkippedMissing,
            0,
            attempt_count,
            Some(ErrorCode::UnavailableSource),
            Some(reason),
            None,
        )
        .await
    }
}

fn parse_delivery_row(r: &sqlx::sqlite::SqliteRow) -> Result<DeliveryRecord, CoreError> {
    let meta_raw: String = r.get("metadata_json");
    let metadata: ExtractedMetadata = serde_json::from_str(&meta_raw).map_err(|e| {
        CoreError::new(
            ErrorCode::InternalFailure,
            format!("Invalid delivery metadata JSON: {e}"),
        )
    })?;
    let arc_opt: Option<String> = r.get("committed_archive_entry_id");
    let committed_archive_entry_id = match arc_opt {
        Some(s) => Some(ArchiveEntryId::new(s)?),
        None => None,
    };
    Ok(DeliveryRecord {
        delivery_id: DeliveryId::new(r.get::<String, _>("delivery_id"))?,
        contract_id: ContractId::new(r.get::<String, _>("contract_id"))?,
        contract_revision: r.get::<i64, _>("contract_revision") as u64,
        contract_digest: ContentDigest::parse_prefixed(&r.get::<String, _>("contract_digest"))?,
        mapping_id: MappingId::new(r.get::<String, _>("mapping_id"))?,
        version_id: VersionId::new(r.get::<String, _>("version_id"))?,
        source_relative_path: r.get("source_relative_path"),
        byte_len: r.get::<i64, _>("byte_len") as u64,
        content_digest: ContentDigest::parse_prefixed(&r.get::<String, _>("content_digest"))?,
        metadata,
        journal_seq_no: r.get("journal_seq_no"),
        state: DeliveryState::parse(&r.get::<String, _>("state"))?,
        bytes_transferred: r.get::<i64, _>("bytes_transferred") as u64,
        attempt_count: r.get::<i64, _>("attempt_count") as u32,
        last_error_code: r.get("last_error_code"),
        last_error_message: r.get("last_error_message"),
        committed_archive_entry_id,
        provenance_hops: parse_device_id_vec(
            r.try_get::<String, _>("provenance_hops_json").ok().as_deref(),
        ),
        created_at: parse_dt(&r.get::<String, _>("created_at"))?,
        updated_at: parse_dt(&r.get::<String, _>("updated_at"))?,
    })
}

fn parse_target_staging_row(r: &sqlx::sqlite::SqliteRow) -> Result<TargetStagingRecord, CoreError> {
    let meta_raw: String = r.get("metadata_json");
    let metadata: ExtractedMetadata = serde_json::from_str(&meta_raw).map_err(|e| {
        CoreError::new(
            ErrorCode::InternalFailure,
            format!("Invalid target staging metadata JSON: {e}"),
        )
    })?;
    Ok(TargetStagingRecord {
        delivery_id: DeliveryId::new(r.get::<String, _>("delivery_id"))?,
        source_device_id: DeviceId::new(r.get::<String, _>("source_device_id"))?,
        contract_id: ContractId::new(r.get::<String, _>("contract_id"))?,
        contract_revision: r.get::<i64, _>("contract_revision") as u64,
        contract_digest: ContentDigest::parse_prefixed(&r.get::<String, _>("contract_digest"))?,
        mapping_id: MappingId::new(r.get::<String, _>("mapping_id"))?,
        captured_version_id: VersionId::new(r.get::<String, _>("captured_version_id"))?,
        source_relative_path: r.get("source_relative_path"),
        routed_relative_path: r.get("routed_relative_path"),
        staging_id: r.get("staging_id"),
        archive_entry_id: ArchiveEntryId::new(r.get::<String, _>("archive_entry_id"))?,
        byte_len: r.get::<i64, _>("byte_len") as u64,
        bytes_received: r.get::<i64, _>("bytes_received") as u64,
        content_digest: ContentDigest::parse_prefixed(&r.get::<String, _>("content_digest"))?,
        metadata,
        publication_state: PublicationState::parse(&r.get::<String, _>("publication_state"))?,
        recovery_record_ref: r.get("recovery_record_ref"),
        updated_at: parse_dt(&r.get::<String, _>("updated_at"))?,
        refresh_request_id: match r
            .try_get::<Option<String>, _>("refresh_request_id")
            .unwrap_or(None)
        {
            Some(s) if !s.is_empty() => Some(RefreshRequestId::new(s)?),
            _ => None,
        },
        provenance_hops: parse_device_id_vec(
            r.try_get::<String, _>("provenance_hops_json").ok().as_deref(),
        ),
    })
}

fn parse_archive_entry_row(r: &sqlx::sqlite::SqliteRow) -> Result<ArchiveEntryRecord, CoreError> {
    let meta_raw: String = r.get("metadata_json");
    let metadata: ExtractedMetadata = serde_json::from_str(&meta_raw).map_err(|e| {
        CoreError::new(
            ErrorCode::InternalFailure,
            format!("Invalid archive entry metadata JSON: {e}"),
        )
    })?;
    Ok(ArchiveEntryRecord {
        archive_entry_id: ArchiveEntryId::new(r.get::<String, _>("archive_entry_id"))?,
        delivery_id: DeliveryId::new(r.get::<String, _>("delivery_id"))?,
        source_device_id: DeviceId::new(r.get::<String, _>("source_device_id"))?,
        contract_id: ContractId::new(r.get::<String, _>("contract_id"))?,
        contract_revision: r.get::<i64, _>("contract_revision") as u64,
        contract_digest: ContentDigest::parse_prefixed(&r.get::<String, _>("contract_digest"))?,
        mapping_id: MappingId::new(r.get::<String, _>("mapping_id"))?,
        source_relative_path: r.get("source_relative_path"),
        captured_version_id: VersionId::new(r.get::<String, _>("captured_version_id"))?,
        routed_relative_path: r.get("routed_relative_path"),
        byte_len: r.get::<i64, _>("byte_len") as u64,
        content_digest: ContentDigest::parse_prefixed(&r.get::<String, _>("content_digest"))?,
        metadata,
        recovery_record_ref: r.get("recovery_record_ref"),
        committed_at: parse_dt(&r.get::<String, _>("committed_at"))?,
        storage_root: r.try_get::<String, _>("storage_root").unwrap_or_default(),
        policy_seq: r.try_get::<Option<i64>, _>("policy_seq").unwrap_or(None),
        migrated_at: match r.try_get::<Option<String>, _>("migrated_at").unwrap_or(None) {
            Some(s) => Some(parse_dt(&s)?),
            None => None,
        },
        refreshed_at: match r.try_get::<Option<String>, _>("refreshed_at").unwrap_or(None) {
            Some(s) => Some(parse_dt(&s)?),
            None => None,
        },
        entry_state: r
            .try_get::<String, _>("entry_state")
            .ok()
            .and_then(|s| ArchiveEntryState::parse(&s).ok())
            .unwrap_or_default(),
        superseded_by_entry_id: match r
            .try_get::<Option<String>, _>("superseded_by_entry_id")
            .unwrap_or(None)
        {
            Some(s) if !s.is_empty() => Some(ArchiveEntryId::new(s)?),
            _ => None,
        },
        missing_acknowledged_at: match r
            .try_get::<Option<String>, _>("missing_acknowledged_at")
            .unwrap_or(None)
        {
            Some(s) if !s.is_empty() => Some(parse_dt(&s)?),
            _ => None,
        },
        provenance_hops: parse_device_id_vec(
            r.try_get::<String, _>("provenance_hops_json").ok().as_deref(),
        ),
    })
}

fn parse_device_id_vec(raw: Option<&str>) -> Vec<DeviceId> {
    let Some(s) = raw else {
        return Vec::new();
    };
    let parsed: Vec<String> = serde_json::from_str(s).unwrap_or_default();
    parsed
        .into_iter()
        .filter_map(|id| DeviceId::new(id).ok())
        .collect()
}
