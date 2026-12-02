use super::{
    parse_dt, ActivationBaselineEntry, CapturedVersionRecord, IndexedFileRecord,
    ObservationJournalRecord, PersistenceStore, SourceCollectionRecord, SpoolObjectRecord,
};
use crate::domain::{
    AvailabilityState, CollectionId, ContentDigest, ContractId, CoreError, ErrorCode,
    ExtractedMetadata, FileId, MappingId, ObservationEventType, ScanOutcome, ScanRunId,
    SpoolObjectId, VersionId,
};
use chrono::{DateTime, Utc};
use sqlx::Row;

impl PersistenceStore {
    pub async fn register_source_collection(
        &self,
        collection_id: &CollectionId,
        label: &str,
        adapter_kind: &str,
    ) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        sqlx::query(
            "INSERT INTO source_collections (collection_id, label, adapter_kind, latest_generation, availability_state, created_at)
             VALUES (?, ?, ?, 0, 'available', ?)
             ON CONFLICT(collection_id) DO UPDATE SET label = excluded.label",
        )
        .bind(collection_id.as_str())
        .bind(label)
        .bind(adapter_kind)
        .bind(Utc::now().to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_source_collections(&self) -> Result<Vec<SourceCollectionRecord>, CoreError> {
        let rows = sqlx::query("SELECT * FROM source_collections ORDER BY created_at ASC")
            .fetch_all(&self.pool)
            .await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let avail_raw: String = r.get("availability_state");
            let availability_state: AvailabilityState =
                serde_json::from_value(serde_json::Value::String(avail_raw))
                    .unwrap_or(AvailabilityState::Available);
            out.push(SourceCollectionRecord {
                collection_id: CollectionId::new(r.get::<String, _>("collection_id"))?,
                label: r.get("label"),
                adapter_kind: r.get("adapter_kind"),
                latest_generation: r.get::<i64, _>("latest_generation") as u64,
                availability_state,
                created_at: parse_dt(&r.get::<String, _>("created_at"))?,
            });
        }
        Ok(out)
    }

    /// Returns a map of every `source_collection_id` currently bound in `contract_local_bindings`
    /// to whether it is bound to at least one live (non-revoked, non-rejected, non-expired) contract.
    pub async fn list_bound_source_collection_states(
        &self,
    ) -> Result<std::collections::BTreeMap<CollectionId, bool>, CoreError> {
        let rows = sqlx::query(
            r#"
            SELECT b.source_collection_id AS source_collection_id,
                   cr.state AS state
            FROM contract_local_bindings b
            LEFT JOIN (
                SELECT contract_id, state
                FROM contract_revisions c1
                WHERE revision = (
                    SELECT MAX(c2.revision)
                    FROM contract_revisions c2
                    WHERE c2.contract_id = c1.contract_id
                )
            ) cr ON cr.contract_id = b.contract_id
            WHERE b.source_collection_id IS NOT NULL AND b.source_collection_id != ''
            "#,
        )
        .fetch_all(&self.pool)
        .await?;

        let mut out = std::collections::BTreeMap::new();
        for r in rows {
            let col_str: String = r.get("source_collection_id");
            if let Ok(col_id) = CollectionId::new(col_str) {
                let state: Option<String> = r.get("state");
                let is_live = state
                    .as_deref()
                    .map(|s| !matches!(s, "revoked" | "rejected" | "expired"))
                    .unwrap_or(false);
                out.entry(col_id)
                    .and_modify(|live| *live = *live || is_live)
                    .or_insert(is_live);
            }
        }
        Ok(out)
    }

    /// Deletes a source collection if and only if no contract binding and no delivery row
    /// references it (cascading indexed_files, scan_runs, observation_journal, captured_versions).
    pub async fn delete_unreferenced_source_collection(
        &self,
        collection_id: &CollectionId,
    ) -> Result<bool, CoreError> {
        let _guard = self.writer_lock.lock().await;
        let mut tx = self.pool.begin().await?;

        let bound_row = sqlx::query(
            "SELECT COUNT(*) AS cnt FROM contract_local_bindings WHERE source_collection_id = ?",
        )
        .bind(collection_id.as_str())
        .fetch_one(&mut *tx)
        .await?;
        let bound_cnt: i64 = bound_row.get("cnt");
        if bound_cnt > 0 {
            tx.rollback().await?;
            return Ok(false);
        }

        let delivery_row = sqlx::query(
            r#"
            SELECT COUNT(*) AS cnt
            FROM deliveries d
            JOIN captured_versions cv ON d.version_id = cv.version_id
            WHERE cv.collection_id = ?
            "#,
        )
        .bind(collection_id.as_str())
        .fetch_one(&mut *tx)
        .await?;
        let delivery_cnt: i64 = delivery_row.get("cnt");
        if delivery_cnt > 0 {
            tx.rollback().await?;
            return Ok(false);
        }

        let res = sqlx::query("DELETE FROM source_collections WHERE collection_id = ?")
            .bind(collection_id.as_str())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn next_scan_generation(
        &self,
        collection_id: &CollectionId,
    ) -> Result<u64, CoreError> {
        let _guard = self.writer_lock.lock().await;
        let row = sqlx::query(
            "SELECT latest_generation FROM source_collections WHERE collection_id = ?",
        )
        .bind(collection_id.as_str())
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| {
            CoreError::new(
                ErrorCode::NotFound,
                format!("Source collection {collection_id} not found"),
            )
        })?;
        let latest_gen: i64 = row.get("latest_generation");
        let next = (latest_gen + 1) as u64;
        sqlx::query("UPDATE source_collections SET latest_generation = ? WHERE collection_id = ?")
            .bind(next as i64)
            .bind(collection_id.as_str())
            .execute(&self.pool)
            .await?;
        Ok(next)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn record_scan_run(
        &self,
        scan_run_id: &ScanRunId,
        collection_id: &CollectionId,
        generation: u64,
        outcome: ScanOutcome,
        entries_seen: u64,
        skipped_symlinks: u64,
        skipped_special_files: u64,
        diagnostic_message: Option<&str>,
        started_at: DateTime<Utc>,
        completed_at: DateTime<Utc>,
    ) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        let outcome_str = serde_json::to_value(outcome)
            .ok()
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_else(|| "complete".to_string());
        sqlx::query(
            "INSERT INTO scan_runs (scan_run_id, collection_id, generation, outcome, entries_seen, skipped_symlinks, skipped_special_files, diagnostic_message, started_at, completed_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(scan_run_id.as_str())
        .bind(collection_id.as_str())
        .bind(generation as i64)
        .bind(outcome_str)
        .bind(entries_seen as i64)
        .bind(skipped_symlinks as i64)
        .bind(skipped_special_files as i64)
        .bind(diagnostic_message)
        .bind(started_at.to_rfc3339())
        .bind(completed_at.to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_indexed_files(
        &self,
        collection_id: &CollectionId,
    ) -> Result<Vec<IndexedFileRecord>, CoreError> {
        let rows = sqlx::query(
            "SELECT * FROM indexed_files WHERE collection_id = ? ORDER BY relative_path ASC",
        )
        .bind(collection_id.as_str())
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(parse_indexed_file_row).collect()
    }

    pub async fn count_indexed_files(
        &self,
        collection_id: &CollectionId,
    ) -> Result<usize, CoreError> {
        let row = sqlx::query("SELECT COUNT(*) AS cnt FROM indexed_files WHERE collection_id = ?")
            .bind(collection_id.as_str())
            .fetch_one(&self.pool)
            .await?;
        let cnt: i64 = row.get("cnt");
        Ok(cnt.max(0) as usize)
    }

    pub async fn get_indexed_file(
        &self,
        file_id: &FileId,
    ) -> Result<Option<IndexedFileRecord>, CoreError> {
        let row = sqlx::query("SELECT * FROM indexed_files WHERE file_id = ?")
            .bind(file_id.as_str())
            .fetch_optional(&self.pool)
            .await?;
        row.as_ref().map(parse_indexed_file_row).transpose()
    }

    /// Commits an indexed file update and its observation journal record in the same SQLite transaction (Section 8).
    pub async fn upsert_indexed_file_with_journal(
        &self,
        file: &IndexedFileRecord,
        event_type: ObservationEventType,
        previous_relative_path: Option<&str>,
        generation: u64,
        version_id: Option<&VersionId>,
    ) -> Result<i64, CoreError> {
        let _guard = self.writer_lock.lock().await;
        let mut tx = self.pool.begin().await?;

        let metadata_json = serde_json::to_string(&file.metadata).map_err(|e| {
            CoreError::new(
                ErrorCode::InternalFailure,
                format!("Failed to serialize metadata: {e}"),
            )
        })?;
        let avail_str = serde_json::to_value(file.availability_state)
            .ok()
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_else(|| "available".to_string());
        let event_str = serde_json::to_value(event_type)
            .ok()
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_else(|| "discovered".to_string());
        let digest_str = file
            .content_digest
            .as_ref()
            .map(ContentDigest::to_prefixed_string);

        sqlx::query(
            "INSERT INTO indexed_files (
                file_id, collection_id, provider_ref, provider_identity, relative_path, file_name,
                byte_len, change_indicator, metadata_json, extractor_version, content_digest,
                last_observed_generation, availability_state, updated_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(file_id) DO UPDATE SET
                provider_ref = excluded.provider_ref,
                provider_identity = excluded.provider_identity,
                relative_path = excluded.relative_path,
                file_name = excluded.file_name,
                byte_len = excluded.byte_len,
                change_indicator = excluded.change_indicator,
                metadata_json = excluded.metadata_json,
                extractor_version = excluded.extractor_version,
                content_digest = COALESCE(excluded.content_digest, indexed_files.content_digest),
                last_observed_generation = excluded.last_observed_generation,
                availability_state = excluded.availability_state,
                updated_at = excluded.updated_at",
        )
        .bind(file.file_id.as_str())
        .bind(file.collection_id.as_str())
        .bind(&file.provider_ref)
        .bind(&file.provider_identity)
        .bind(&file.relative_path)
        .bind(&file.file_name)
        .bind(file.byte_len as i64)
        .bind(&file.change_indicator)
        .bind(metadata_json)
        .bind(file.metadata.extractor_version as i64)
        .bind(digest_str)
        .bind(file.last_observed_generation as i64)
        .bind(avail_str)
        .bind(file.updated_at.to_rfc3339())
        .execute(&mut *tx)
        .await?;

        let res = sqlx::query(
            "INSERT INTO observation_journal (
                collection_id, file_id, event_type, relative_path, previous_relative_path,
                generation, version_id, details_json, occurred_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?, NULL, ?)",
        )
        .bind(file.collection_id.as_str())
        .bind(file.file_id.as_str())
        .bind(event_str)
        .bind(&file.relative_path)
        .bind(previous_relative_path)
        .bind(generation as i64)
        .bind(version_id.map(VersionId::as_str))
        .bind(Utc::now().to_rfc3339())
        .execute(&mut *tx)
        .await?;

        let seq_no = res.last_insert_rowid();
        tx.commit().await?;
        Ok(seq_no)
    }

    /// Indexes baseline-suppressed pre-existing files in a single transaction without hashing or
    /// per-file fsync overhead, so rename tracking and indexed file counts stay accurate.
    pub async fn upsert_indexed_files_baseline_batch(
        &self,
        files: &[IndexedFileRecord],
        generation: u64,
    ) -> Result<(), CoreError> {
        if files.is_empty() {
            return Ok(());
        }
        let _guard = self.writer_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let now_str = Utc::now().to_rfc3339();

        for file in files {
            let metadata_json = serde_json::to_string(&file.metadata).map_err(|e| {
                CoreError::new(
                    ErrorCode::InternalFailure,
                    format!("Metadata serialization failed: {e}"),
                )
            })?;
            let avail_str = match file.availability_state {
                AvailabilityState::Available => "available",
                AvailabilityState::Missed => "missed",
                AvailabilityState::Disappeared => "disappeared",
                AvailabilityState::PermissionDenied => "permission_denied",
                AvailabilityState::Unavailable => "unavailable",
            };
            let digest_str = file
                .content_digest
                .as_ref()
                .map(ContentDigest::to_prefixed_string);

            sqlx::query(
                "INSERT INTO indexed_files (
                    file_id, collection_id, provider_ref, provider_identity, relative_path, file_name,
                    byte_len, change_indicator, metadata_json, extractor_version, content_digest,
                    last_observed_generation, availability_state, updated_at
                 ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                 ON CONFLICT(collection_id, relative_path) DO UPDATE SET
                    provider_ref = excluded.provider_ref,
                    provider_identity = excluded.provider_identity,
                    file_name = excluded.file_name,
                    byte_len = excluded.byte_len,
                    change_indicator = excluded.change_indicator,
                    last_observed_generation = excluded.last_observed_generation,
                    availability_state = excluded.availability_state,
                    updated_at = excluded.updated_at",
            )
            .bind(file.file_id.as_str())
            .bind(file.collection_id.as_str())
            .bind(&file.provider_ref)
            .bind(&file.provider_identity)
            .bind(&file.relative_path)
            .bind(&file.file_name)
            .bind(file.byte_len as i64)
            .bind(&file.change_indicator)
            .bind(&metadata_json)
            .bind(file.metadata.extractor_version as i64)
            .bind(digest_str)
            .bind(generation as i64)
            .bind(avail_str)
            .bind(&now_str)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        Ok(())
    }

    pub async fn get_activation_baseline_status(
        &self,
        contract_id: &ContractId,
        revision: u64,
        mapping_id: &MappingId,
    ) -> Result<Option<String>, CoreError> {
        let row = sqlx::query(
            "SELECT status FROM contract_activation_baseline_state
             WHERE contract_id = ? AND contract_revision = ? AND mapping_id = ?",
        )
        .bind(contract_id.as_str())
        .bind(revision as i64)
        .bind(mapping_id.as_str())
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|r| r.get::<String, _>("status")))
    }

    pub async fn mark_activation_baseline_pending(
        &self,
        contract_id: &ContractId,
        revision: u64,
        mapping_id: &MappingId,
    ) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        sqlx::query(
            "INSERT INTO contract_activation_baseline_state (
                contract_id, contract_revision, mapping_id, status, captured_at
             ) VALUES (?, ?, ?, 'pending', ?)
             ON CONFLICT(contract_id, contract_revision, mapping_id) DO NOTHING",
        )
        .bind(contract_id.as_str())
        .bind(revision as i64)
        .bind(mapping_id.as_str())
        .bind(Utc::now().to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn save_activation_baseline(
        &self,
        contract_id: &ContractId,
        revision: u64,
        mapping_id: &MappingId,
        entries: &[ActivationBaselineEntry],
    ) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        let mut tx = self.pool.begin().await?;

        sqlx::query(
            "DELETE FROM contract_activation_baselines
             WHERE contract_id = ? AND contract_revision = ? AND mapping_id = ?",
        )
        .bind(contract_id.as_str())
        .bind(revision as i64)
        .bind(mapping_id.as_str())
        .execute(&mut *tx)
        .await?;

        for entry in entries {
            sqlx::query(
                "INSERT INTO contract_activation_baselines (
                    contract_id, contract_revision, mapping_id, relative_path, byte_len, change_indicator
                 ) VALUES (?, ?, ?, ?, ?, ?)",
            )
            .bind(contract_id.as_str())
            .bind(revision as i64)
            .bind(mapping_id.as_str())
            .bind(&entry.relative_path)
            .bind(entry.byte_len as i64)
            .bind(&entry.change_indicator)
            .execute(&mut *tx)
            .await?;
        }

        sqlx::query(
            "INSERT INTO contract_activation_baseline_state (
                contract_id, contract_revision, mapping_id, status, captured_at
             ) VALUES (?, ?, ?, 'captured', ?)
             ON CONFLICT(contract_id, contract_revision, mapping_id) DO UPDATE SET
                status = 'captured',
                captured_at = excluded.captured_at",
        )
        .bind(contract_id.as_str())
        .bind(revision as i64)
        .bind(mapping_id.as_str())
        .bind(Utc::now().to_rfc3339())
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(())
    }

    pub async fn list_activation_baseline_entries(
        &self,
        contract_id: &ContractId,
        revision: u64,
        mapping_id: &MappingId,
    ) -> Result<std::collections::HashMap<String, (u64, Option<String>)>, CoreError> {
        let rows = sqlx::query(
            "SELECT relative_path, byte_len, change_indicator
             FROM contract_activation_baselines
             WHERE contract_id = ? AND contract_revision = ? AND mapping_id = ?",
        )
        .bind(contract_id.as_str())
        .bind(revision as i64)
        .bind(mapping_id.as_str())
        .fetch_all(&self.pool)
        .await?;

        let mut map = std::collections::HashMap::with_capacity(rows.len());
        for r in rows {
            let rel: String = r.get("relative_path");
            let len = r.get::<i64, _>("byte_len").max(0) as u64;
            let ci: Option<String> = r.get("change_indicator");
            map.insert(rel, (len, ci));
        }
        Ok(map)
    }

    /// Commits a captured version and its spool object atomically together with the capture journal event (Section 8).
    pub async fn insert_captured_version_and_spool(
        &self,
        spool: &SpoolObjectRecord,
        version: &CapturedVersionRecord,
        generation: u64,
    ) -> Result<i64, CoreError> {
        let _guard = self.writer_lock.lock().await;
        let mut tx = self.pool.begin().await?;

        sqlx::query(
            "INSERT INTO spool_objects (spool_object_id, content_digest, byte_len, spool_rel_path, created_at)
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(spool.spool_object_id.as_str())
        .bind(spool.content_digest.to_prefixed_string())
        .bind(spool.byte_len as i64)
        .bind(&spool.spool_rel_path)
        .bind(spool.created_at.to_rfc3339())
        .execute(&mut *tx)
        .await?;

        let j_res = sqlx::query(
            "INSERT INTO observation_journal (
                collection_id, file_id, event_type, relative_path, previous_relative_path,
                generation, version_id, details_json, occurred_at
             ) VALUES (?, ?, 'captured', ?, NULL, ?, ?, NULL, ?)",
        )
        .bind(version.collection_id.as_str())
        .bind(version.file_id.as_str())
        .bind(&version.relative_path)
        .bind(generation as i64)
        .bind(version.version_id.as_str())
        .bind(version.captured_at.to_rfc3339())
        .execute(&mut *tx)
        .await?;
        let seq_no = j_res.last_insert_rowid();

        let metadata_json = serde_json::to_string(&version.metadata).map_err(|e| {
            CoreError::new(
                ErrorCode::InternalFailure,
                format!("Metadata serialization failed: {e}"),
            )
        })?;

        sqlx::query(
            "INSERT INTO captured_versions (
                version_id, collection_id, file_id, relative_path, byte_len, content_digest,
                metadata_json, spool_object_id, journal_seq_no, coherent_read_verified, captured_at,
                source_change_indicator
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(version.version_id.as_str())
        .bind(version.collection_id.as_str())
        .bind(version.file_id.as_str())
        .bind(&version.relative_path)
        .bind(version.byte_len as i64)
        .bind(version.content_digest.to_prefixed_string())
        .bind(&metadata_json)
        .bind(version.spool_object_id.as_ref().map(SpoolObjectId::as_str))
        .bind(seq_no)
        .bind(if version.coherent_read_verified { 1i64 } else { 0i64 })
        .bind(version.captured_at.to_rfc3339())
        .bind(&version.source_change_indicator)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "UPDATE indexed_files
             SET byte_len = ?,
                 change_indicator = COALESCE(?, change_indicator),
                 content_digest = ?,
                 metadata_json = ?,
                 last_observed_generation = ?,
                 availability_state = 'available',
                 updated_at = ?
             WHERE file_id = ?",
        )
        .bind(version.byte_len as i64)
        .bind(&version.source_change_indicator)
        .bind(version.content_digest.to_prefixed_string())
        .bind(&metadata_json)
        .bind(generation as i64)
        .bind(Utc::now().to_rfc3339())
        .bind(version.file_id.as_str())
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(seq_no)
    }

    /// Commits a captured version without duplicating bytes into `spool_objects` (zero-copy direct streaming).
    pub async fn insert_captured_version_without_spool(
        &self,
        version: &CapturedVersionRecord,
        generation: u64,
    ) -> Result<i64, CoreError> {
        let _guard = self.writer_lock.lock().await;
        let mut tx = self.pool.begin().await?;

        let j_res = sqlx::query(
            "INSERT INTO observation_journal (
                collection_id, file_id, event_type, relative_path, previous_relative_path,
                generation, version_id, details_json, occurred_at
             ) VALUES (?, ?, 'captured', ?, NULL, ?, ?, NULL, ?)",
        )
        .bind(version.collection_id.as_str())
        .bind(version.file_id.as_str())
        .bind(&version.relative_path)
        .bind(generation as i64)
        .bind(version.version_id.as_str())
        .bind(version.captured_at.to_rfc3339())
        .execute(&mut *tx)
        .await?;
        let seq_no = j_res.last_insert_rowid();

        let metadata_json = serde_json::to_string(&version.metadata).map_err(|e| {
            CoreError::new(
                ErrorCode::InternalFailure,
                format!("Metadata serialization failed: {e}"),
            )
        })?;

        sqlx::query(
            "INSERT INTO captured_versions (
                version_id, collection_id, file_id, relative_path, byte_len, content_digest,
                metadata_json, spool_object_id, journal_seq_no, coherent_read_verified, captured_at,
                source_change_indicator
             ) VALUES (?, ?, ?, ?, ?, ?, ?, NULL, ?, ?, ?, ?)",
        )
        .bind(version.version_id.as_str())
        .bind(version.collection_id.as_str())
        .bind(version.file_id.as_str())
        .bind(&version.relative_path)
        .bind(version.byte_len as i64)
        .bind(version.content_digest.to_prefixed_string())
        .bind(&metadata_json)
        .bind(seq_no)
        .bind(if version.coherent_read_verified { 1i64 } else { 0i64 })
        .bind(version.captured_at.to_rfc3339())
        .bind(&version.source_change_indicator)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "UPDATE indexed_files
             SET byte_len = ?,
                 change_indicator = COALESCE(?, change_indicator),
                 content_digest = ?,
                 metadata_json = ?,
                 last_observed_generation = ?,
                 availability_state = 'available',
                 updated_at = ?
             WHERE file_id = ?",
        )
        .bind(version.byte_len as i64)
        .bind(&version.source_change_indicator)
        .bind(version.content_digest.to_prefixed_string())
        .bind(&metadata_json)
        .bind(generation as i64)
        .bind(Utc::now().to_rfc3339())
        .bind(version.file_id.as_str())
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(seq_no)
    }

    pub async fn get_captured_version(
        &self,
        version_id: &VersionId,
    ) -> Result<Option<CapturedVersionRecord>, CoreError> {
        let row = sqlx::query("SELECT * FROM captured_versions WHERE version_id = ?")
            .bind(version_id.as_str())
            .fetch_optional(&self.pool)
            .await?;
        match row {
            Some(r) => Ok(Some(parse_captured_version_row(&r)?)),
            None => Ok(None),
        }
    }

    pub async fn list_captured_versions_for_collection(
        &self,
        collection_id: &CollectionId,
    ) -> Result<Vec<CapturedVersionRecord>, CoreError> {
        let rows = sqlx::query(
            "SELECT * FROM captured_versions WHERE collection_id = ? ORDER BY journal_seq_no ASC",
        )
        .bind(collection_id.as_str())
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(parse_captured_version_row).collect()
    }

    pub async fn count_captured_versions_for_collection(
        &self,
        collection_id: &CollectionId,
    ) -> Result<usize, CoreError> {
        let row =
            sqlx::query("SELECT COUNT(*) AS cnt FROM captured_versions WHERE collection_id = ?")
                .bind(collection_id.as_str())
                .fetch_one(&self.pool)
                .await?;
        let cnt: i64 = row.get("cnt");
        Ok(cnt.max(0) as usize)
    }

    pub async fn get_spool_object(
        &self,
        spool_object_id: &SpoolObjectId,
    ) -> Result<Option<SpoolObjectRecord>, CoreError> {
        let row = sqlx::query("SELECT * FROM spool_objects WHERE spool_object_id = ?")
            .bind(spool_object_id.as_str())
            .fetch_optional(&self.pool)
            .await?;
        match row {
            Some(r) => Ok(Some(SpoolObjectRecord {
                spool_object_id: SpoolObjectId::new(r.get::<String, _>("spool_object_id"))?,
                content_digest: ContentDigest::parse_prefixed(&r.get::<String, _>("content_digest"))?,
                byte_len: r.get::<i64, _>("byte_len") as u64,
                spool_rel_path: r.get("spool_rel_path"),
                created_at: parse_dt(&r.get::<String, _>("created_at"))?,
            })),
            None => Ok(None),
        }
    }

    pub async fn total_spool_bytes(&self) -> Result<u64, CoreError> {
        let row = sqlx::query("SELECT COALESCE(SUM(byte_len), 0) AS total FROM spool_objects")
            .fetch_one(&self.pool)
            .await?;
        let total: i64 = row.get("total");
        Ok(total.max(0) as u64)
    }

    /// Evicts a spool object ONLY if no non-committed delivery references its captured version (Section 8).
    pub async fn try_evict_spool_object(
        &self,
        spool_object_id: &SpoolObjectId,
    ) -> Result<Option<String>, CoreError> {
        let _guard = self.writer_lock.lock().await;
        let pending_row = sqlx::query(
            r#"
            SELECT COUNT(*) AS cnt
            FROM deliveries d
            JOIN captured_versions cv ON d.version_id = cv.version_id
            WHERE cv.spool_object_id = ? AND d.state != 'committed'
            "#,
        )
        .bind(spool_object_id.as_str())
        .fetch_one(&self.pool)
        .await?;
        let cnt: i64 = pending_row.get("cnt");
        if cnt > 0 {
            return Err(CoreError::new(
                ErrorCode::Conflict,
                "Cannot evict spool object referenced by pending deliveries",
            ));
        }

        let obj_row =
            sqlx::query("SELECT spool_rel_path FROM spool_objects WHERE spool_object_id = ?")
                .bind(spool_object_id.as_str())
                .fetch_optional(&self.pool)
                .await?;
        let Some(r) = obj_row else {
            return Ok(None);
        };
        let rel_path: String = r.get("spool_rel_path");

        let mut tx = self.pool.begin().await?;
        sqlx::query("UPDATE captured_versions SET spool_object_id = NULL WHERE spool_object_id = ?")
            .bind(spool_object_id.as_str())
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM spool_objects WHERE spool_object_id = ?")
            .bind(spool_object_id.as_str())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(Some(rel_path))
    }

    pub async fn list_journal_events(
        &self,
        collection_id: &CollectionId,
        after_seq_no: i64,
    ) -> Result<Vec<ObservationJournalRecord>, CoreError> {
        let rows = sqlx::query(
            "SELECT * FROM observation_journal WHERE collection_id = ? AND seq_no > ? ORDER BY seq_no ASC",
        )
        .bind(collection_id.as_str())
        .bind(after_seq_no)
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let ev_raw: String = r.get("event_type");
            let event_type: ObservationEventType =
                serde_json::from_value(serde_json::Value::String(ev_raw)).map_err(|e| {
                    CoreError::new(ErrorCode::InternalFailure, format!("Bad event_type: {e}"))
                })?;
            let ver_opt: Option<String> = r.get("version_id");
            let version_id = match ver_opt {
                Some(s) => Some(VersionId::new(s)?),
                None => None,
            };
            out.push(ObservationJournalRecord {
                seq_no: r.get("seq_no"),
                collection_id: CollectionId::new(r.get::<String, _>("collection_id"))?,
                file_id: FileId::new(r.get::<String, _>("file_id"))?,
                event_type,
                relative_path: r.get("relative_path"),
                previous_relative_path: r.get("previous_relative_path"),
                generation: r.get::<i64, _>("generation") as u64,
                version_id,
                occurred_at: parse_dt(&r.get::<String, _>("occurred_at"))?,
            });
        }
        Ok(out)
    }

    pub async fn latest_journal_seq_no(&self) -> Result<i64, CoreError> {
        let row = sqlx::query("SELECT COALESCE(MAX(seq_no), 0) AS max_seq FROM observation_journal")
            .fetch_one(&self.pool)
            .await?;
        Ok(row.get("max_seq"))
    }

    /// Compacts historical observation journal entries up to `up_to_seq_no`, preserving any event
    /// whose captured version is still referenced by an uncommitted delivery (Section 8).
    pub async fn compact_observation_journal(&self, up_to_seq_no: i64) -> Result<u64, CoreError> {
        let _guard = self.writer_lock.lock().await;
        let res = sqlx::query(
            r#"
            DELETE FROM observation_journal
            WHERE seq_no <= ?
              AND (
                version_id IS NULL
                OR version_id NOT IN (
                    SELECT version_id FROM deliveries WHERE state != 'committed'
                )
              )
            "#,
        )
        .bind(up_to_seq_no)
        .execute(&self.pool)
        .await?;
        Ok(res.rows_affected())
    }
}

fn parse_indexed_file_row(r: &sqlx::sqlite::SqliteRow) -> Result<IndexedFileRecord, CoreError> {
    let meta_raw: String = r.get("metadata_json");
    let metadata: ExtractedMetadata = serde_json::from_str(&meta_raw).map_err(|e| {
        CoreError::new(
            ErrorCode::InternalFailure,
            format!("Invalid indexed file metadata JSON: {e}"),
        )
    })?;
    let digest_opt: Option<String> = r.get("content_digest");
    let content_digest = match digest_opt {
        Some(s) => Some(ContentDigest::parse_prefixed(&s)?),
        None => None,
    };
    let avail_raw: String = r.get("availability_state");
    let availability_state: AvailabilityState =
        serde_json::from_value(serde_json::Value::String(avail_raw))
            .unwrap_or(AvailabilityState::Available);

    Ok(IndexedFileRecord {
        file_id: FileId::new(r.get::<String, _>("file_id"))?,
        collection_id: CollectionId::new(r.get::<String, _>("collection_id"))?,
        provider_ref: r.get("provider_ref"),
        provider_identity: r.get("provider_identity"),
        relative_path: r.get("relative_path"),
        file_name: r.get("file_name"),
        byte_len: r.get::<i64, _>("byte_len") as u64,
        change_indicator: r.get("change_indicator"),
        metadata,
        content_digest,
        last_observed_generation: r.get::<i64, _>("last_observed_generation") as u64,
        availability_state,
        updated_at: parse_dt(&r.get::<String, _>("updated_at"))?,
    })
}

fn parse_captured_version_row(
    r: &sqlx::sqlite::SqliteRow,
) -> Result<CapturedVersionRecord, CoreError> {
    let meta_raw: String = r.get("metadata_json");
    let metadata: ExtractedMetadata = serde_json::from_str(&meta_raw).map_err(|e| {
        CoreError::new(
            ErrorCode::InternalFailure,
            format!("Invalid version metadata JSON: {e}"),
        )
    })?;
    let spool_opt: Option<String> = r.get("spool_object_id");
    let spool_object_id = match spool_opt {
        Some(s) => Some(SpoolObjectId::new(s)?),
        None => None,
    };
    Ok(CapturedVersionRecord {
        version_id: VersionId::new(r.get::<String, _>("version_id"))?,
        collection_id: CollectionId::new(r.get::<String, _>("collection_id"))?,
        file_id: FileId::new(r.get::<String, _>("file_id"))?,
        relative_path: r.get("relative_path"),
        byte_len: r.get::<i64, _>("byte_len") as u64,
        content_digest: ContentDigest::parse_prefixed(&r.get::<String, _>("content_digest"))?,
        metadata,
        spool_object_id,
        journal_seq_no: r.get("journal_seq_no"),
        coherent_read_verified: r.get::<i64, _>("coherent_read_verified") != 0,
        captured_at: parse_dt(&r.get::<String, _>("captured_at"))?,
        source_change_indicator: r.try_get("source_change_indicator").ok().flatten(),
    })
}
