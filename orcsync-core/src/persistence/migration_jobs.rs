use super::{
    parse_dt, MigratedEntryBatchCommit, MigrationItemRecord, MigrationJobRecord, PersistenceStore,
    StoragePolicyHistoryRecord,
};
use crate::domain::{
    ArchiveEntryId, ContentDigest, ContractId, CoreError, ErrorCode, MappingId,
    MigrationItemClassification, MigrationItemState, MigrationJobId, MigrationJobStatus,
};
use crate::routing::{validate_routing_rule, RoutingRule};
use chrono::{DateTime, Utc};
use sqlx::Row;

impl PersistenceStore {
    pub async fn get_latest_storage_policy_history(
        &self,
        contract_id: &ContractId,
        mapping_id: &MappingId,
    ) -> Result<Option<StoragePolicyHistoryRecord>, CoreError> {
        let row = sqlx::query(
            "SELECT * FROM contract_storage_policy_history
             WHERE contract_id = ? AND mapping_id = ?
             ORDER BY policy_seq DESC LIMIT 1",
        )
        .bind(contract_id.as_str())
        .bind(mapping_id.as_str())
        .fetch_optional(&self.pool)
        .await?;
        row.as_ref().map(parse_storage_policy_history_row).transpose()
    }

    pub async fn list_storage_policy_history(
        &self,
        contract_id: &ContractId,
        mapping_id: &MappingId,
    ) -> Result<Vec<StoragePolicyHistoryRecord>, CoreError> {
        let rows = sqlx::query(
            "SELECT * FROM contract_storage_policy_history
             WHERE contract_id = ? AND mapping_id = ?
             ORDER BY policy_seq DESC",
        )
        .bind(contract_id.as_str())
        .bind(mapping_id.as_str())
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(parse_storage_policy_history_row).collect()
    }

    pub async fn list_all_distinct_historical_destination_roots(
        &self,
    ) -> Result<Vec<String>, CoreError> {
        let rows = sqlx::query(
            "SELECT DISTINCT destination_root FROM contract_storage_policy_history
             WHERE destination_root IS NOT NULL AND destination_root != ''",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .filter_map(|r| r.get::<Option<String>, _>("destination_root"))
            .collect())
    }

    /// Appends a new storage policy history row if `(concrete_destination_root, routing_rule, effective_peer_name)` differs
    /// from the latest active history row. Returns `(policy_seq, changed)`.
    pub async fn record_storage_policy_history_if_changed(
        &self,
        contract_id: &ContractId,
        mapping_id: &MappingId,
        concrete_destination_root: &str,
        preset_id: Option<&str>,
        routing_rule: &RoutingRule,
    ) -> Result<(i64, bool), CoreError> {
        self.record_storage_policy_history_with_peer_if_changed(
            contract_id,
            mapping_id,
            concrete_destination_root,
            preset_id,
            routing_rule,
            None,
        )
        .await
    }

    pub async fn record_storage_policy_history_with_peer_if_changed(
        &self,
        contract_id: &ContractId,
        mapping_id: &MappingId,
        concrete_destination_root: &str,
        preset_id: Option<&str>,
        routing_rule: &RoutingRule,
        effective_peer_name: Option<&str>,
    ) -> Result<(i64, bool), CoreError> {
        validate_routing_rule(routing_rule)?;
        let rule_json = serde_json::to_string(routing_rule).map_err(|e| {
            CoreError::new(
                ErrorCode::InternalFailure,
                format!("Failed to serialize routing_rule: {e}"),
            )
        })?;
        let now = Utc::now().to_rfc3339();
        let clean_peer_name = effective_peer_name
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let _guard = self.writer_lock.lock().await;
        let mut tx = self.pool.begin().await?;

        let latest = sqlx::query(
            "SELECT policy_seq, destination_root, routing_rule_json, effective_peer_name
             FROM contract_storage_policy_history
             WHERE contract_id = ? AND mapping_id = ?
             ORDER BY policy_seq DESC LIMIT 1",
        )
        .bind(contract_id.as_str())
        .bind(mapping_id.as_str())
        .fetch_optional(&mut *tx)
        .await?;

        if let Some(row) = latest {
            let prev_seq: i64 = row.get("policy_seq");
            let prev_root: String = row.get("destination_root");
            let prev_rule_raw: String = row.get("routing_rule_json");
            let prev_peer: Option<String> = row
                .try_get::<Option<String>, _>("effective_peer_name")
                .unwrap_or(None);
            let prev_rule: Option<RoutingRule> = serde_json::from_str(&prev_rule_raw).ok();
            let peer_same = match clean_peer_name {
                Some(p) => prev_peer.as_deref() == Some(p),
                None => true,
            };
            if prev_root == concrete_destination_root
                && prev_rule.as_ref() == Some(routing_rule)
                && peer_same
            {
                tx.commit().await?;
                return Ok((prev_seq, false));
            }
            sqlx::query(
                "UPDATE contract_storage_policy_history
                 SET superseded_at = ?
                 WHERE policy_seq = ? AND superseded_at IS NULL",
            )
            .bind(&now)
            .bind(prev_seq)
            .execute(&mut *tx)
            .await?;
        }

        let res = sqlx::query(
            "INSERT INTO contract_storage_policy_history (
                contract_id, mapping_id, destination_root, preset_id, routing_rule_json, effective_peer_name, effective_from, superseded_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?, NULL)",
        )
        .bind(contract_id.as_str())
        .bind(mapping_id.as_str())
        .bind(concrete_destination_root)
        .bind(preset_id)
        .bind(&rule_json)
        .bind(clean_peer_name)
        .bind(&now)
        .execute(&mut *tx)
        .await?;
        let new_seq = res.last_insert_rowid();
        tx.commit().await?;
        Ok((new_seq, true))
    }

    /// Idempotent post-Migration-7 backfill: seeds initial `contract_storage_policy_history` rows
    /// for existing receiving contracts and populates `archive_entries.storage_root` / `policy_seq`
    /// where `storage_root = ''`.
    pub async fn backfill_storage_policy_history_and_archive_provenance(
        &self,
        default_archive_root: &str,
    ) -> Result<u64, CoreError> {
        let now = Utc::now().to_rfc3339();
        let _guard = self.writer_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let mut updated = 0u64;

        // 1. Seed history for every (contract_id, mapping_id) present in local policies, bindings, or archive_entries
        let candidate_pairs = sqlx::query(
            "SELECT DISTINCT contract_id, mapping_id FROM (
                SELECT contract_id, mapping_id FROM contract_local_routing_policies
                UNION
                SELECT contract_id, mapping_id FROM contract_local_bindings WHERE target_endpoint_id IS NOT NULL
                UNION
                SELECT contract_id, mapping_id FROM archive_entries
             )",
        )
        .fetch_all(&mut *tx)
        .await?;

        for pair in candidate_pairs {
            let cid: String = pair.get("contract_id");
            let mid: String = pair.get("mapping_id");

            let existing_hist = sqlx::query(
                "SELECT policy_seq, destination_root FROM contract_storage_policy_history
                 WHERE contract_id = ? AND mapping_id = ?
                 ORDER BY policy_seq DESC LIMIT 1",
            )
            .bind(&cid)
            .bind(&mid)
            .fetch_optional(&mut *tx)
            .await?;

            let (policy_seq, concrete_root) = if let Some(h) = existing_hist {
                (h.get::<i64, _>("policy_seq"), h.get::<String, _>("destination_root"))
            } else {
                // Resolve binding target root
                let binding_root: Option<String> = sqlx::query(
                    "SELECT target_endpoint_id FROM contract_local_bindings WHERE contract_id = ? AND mapping_id = ?",
                )
                .bind(&cid)
                .bind(&mid)
                .fetch_optional(&mut *tx)
                .await?
                .and_then(|r| r.get::<Option<String>, _>("target_endpoint_id"));

                let concrete = match binding_root.as_deref().map(str::trim) {
                    Some(ep) if !ep.is_empty() && ep != "default_archive" => ep.to_string(),
                    _ => default_archive_root.to_string(),
                };

                // Resolve local routing rule (or fall back to contract document / default)
                let policy_row = sqlx::query(
                    "SELECT preset_id, routing_rule_json FROM contract_local_routing_policies
                     WHERE contract_id = ? AND mapping_id = ?",
                )
                .bind(&cid)
                .bind(&mid)
                .fetch_optional(&mut *tx)
                .await?;

                let (preset_id, rule_json) = if let Some(pr) = policy_row {
                    (
                        pr.get::<Option<String>, _>("preset_id"),
                        pr.get::<String, _>("routing_rule_json"),
                    )
                } else {
                    let default_json = serde_json::to_string(&RoutingRule::default())
                        .unwrap_or_else(|_| "{}".to_string());
                    (None, default_json)
                };

                let ins = sqlx::query(
                    "INSERT INTO contract_storage_policy_history (
                        contract_id, mapping_id, destination_root, preset_id, routing_rule_json, effective_from, superseded_at
                     ) VALUES (?, ?, ?, ?, ?, ?, NULL)",
                )
                .bind(&cid)
                .bind(&mid)
                .bind(&concrete)
                .bind(preset_id)
                .bind(&rule_json)
                .bind(&now)
                .execute(&mut *tx)
                .await?;
                updated += 1;
                (ins.last_insert_rowid(), concrete)
            };

            // 2. Backfill archive_entries rows with empty storage_root for this (contract_id, mapping_id)
            let res = sqlx::query(
                "UPDATE archive_entries
                 SET storage_root = ?, policy_seq = COALESCE(policy_seq, ?)
                 WHERE contract_id = ? AND mapping_id = ? AND (storage_root IS NULL OR storage_root = '')",
            )
            .bind(&concrete_root)
            .bind(policy_seq)
            .bind(&cid)
            .bind(&mid)
            .execute(&mut *tx)
            .await?;
            updated += res.rows_affected();
        }

        tx.commit().await?;
        Ok(updated)
    }

    pub async fn create_migration_job_with_items(
        &self,
        job: &MigrationJobRecord,
        items: &[MigrationItemRecord],
    ) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO migration_jobs (
                job_id, contract_id, target_policy_seq, target_destination_root, status,
                total_entries, already_in_place_count, movable_count, moved_count,
                missing_count, conflict_count, unroutable_count, failed_count, acknowledged_count,
                bytes_total, bytes_migrated, current_file_name, last_error,
                started_at, updated_at, completed_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(job.job_id.as_str())
        .bind(job.contract_id.as_str())
        .bind(job.target_policy_seq)
        .bind(&job.target_destination_root)
        .bind(job.status.as_str())
        .bind(job.total_entries as i64)
        .bind(job.already_in_place_count as i64)
        .bind(job.movable_count as i64)
        .bind(job.moved_count as i64)
        .bind(job.missing_count as i64)
        .bind(job.conflict_count as i64)
        .bind(job.unroutable_count as i64)
        .bind(job.failed_count as i64)
        .bind(job.acknowledged_count as i64)
        .bind(job.bytes_total as i64)
        .bind(job.bytes_migrated as i64)
        .bind(&job.current_file_name)
        .bind(&job.last_error)
        .bind(job.started_at.to_rfc3339())
        .bind(job.updated_at.to_rfc3339())
        .bind(job.completed_at.map(|d| d.to_rfc3339()))
        .execute(&mut *tx)
        .await?;

        for item in items {
            sqlx::query(
                "INSERT INTO migration_items (
                    job_id, archive_entry_id, classification, state,
                    source_root, source_rel_path, target_root, target_rel_path,
                    resolved_target_rel_path, byte_len, content_digest,
                    keep_source_copy, error_message, updated_at
                 ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(item.job_id.as_str())
            .bind(item.archive_entry_id.as_str())
            .bind(item.classification.as_str())
            .bind(item.state.as_str())
            .bind(&item.source_root)
            .bind(&item.source_rel_path)
            .bind(&item.target_root)
            .bind(&item.target_rel_path)
            .bind(&item.resolved_target_rel_path)
            .bind(item.byte_len as i64)
            .bind(item.content_digest.to_prefixed_string())
            .bind(if item.keep_source_copy { 1i64 } else { 0i64 })
            .bind(&item.error_message)
            .bind(item.updated_at.to_rfc3339())
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn update_migration_job(&self, job: &MigrationJobRecord) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        sqlx::query(
            "UPDATE migration_jobs SET
                status = ?, total_entries = ?, already_in_place_count = ?, movable_count = ?,
                moved_count = ?, missing_count = ?, conflict_count = ?, unroutable_count = ?,
                failed_count = ?, acknowledged_count = ?, bytes_total = ?, bytes_migrated = ?, current_file_name = ?,
                last_error = ?, updated_at = ?, completed_at = ?
             WHERE job_id = ?",
        )
        .bind(job.status.as_str())
        .bind(job.total_entries as i64)
        .bind(job.already_in_place_count as i64)
        .bind(job.movable_count as i64)
        .bind(job.moved_count as i64)
        .bind(job.missing_count as i64)
        .bind(job.conflict_count as i64)
        .bind(job.unroutable_count as i64)
        .bind(job.failed_count as i64)
        .bind(job.acknowledged_count as i64)
        .bind(job.bytes_total as i64)
        .bind(job.bytes_migrated as i64)
        .bind(&job.current_file_name)
        .bind(&job.last_error)
        .bind(job.updated_at.to_rfc3339())
        .bind(job.completed_at.map(|d| d.to_rfc3339()))
        .bind(job.job_id.as_str())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn update_migration_job_current_file(
        &self,
        job_id: &MigrationJobId,
        current_file_name: Option<&str>,
    ) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        sqlx::query(
            "UPDATE migration_jobs SET current_file_name = ?, updated_at = ? WHERE job_id = ?",
        )
        .bind(current_file_name)
        .bind(Utc::now().to_rfc3339())
        .bind(job_id.as_str())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn get_migration_job(
        &self,
        job_id: &MigrationJobId,
    ) -> Result<Option<MigrationJobRecord>, CoreError> {
        let row = sqlx::query("SELECT * FROM migration_jobs WHERE job_id = ?")
            .bind(job_id.as_str())
            .fetch_optional(&self.pool)
            .await?;
        row.as_ref().map(parse_migration_job_row).transpose()
    }

    pub async fn get_latest_migration_job_for_contract(
        &self,
        contract_id: &ContractId,
    ) -> Result<Option<MigrationJobRecord>, CoreError> {
        let row = sqlx::query(
            "SELECT * FROM migration_jobs
             WHERE contract_id = ?
             ORDER BY started_at DESC, rowid DESC LIMIT 1",
        )
        .bind(contract_id.as_str())
        .fetch_optional(&self.pool)
        .await?;
        row.as_ref().map(parse_migration_job_row).transpose()
    }

    pub async fn list_latest_migration_jobs_by_contract(
        &self,
    ) -> Result<Vec<MigrationJobRecord>, CoreError> {
        let rows = sqlx::query(
            "SELECT m.* FROM migration_jobs m
             INNER JOIN (
                SELECT contract_id, MAX(rowid) AS max_rowid
                FROM migration_jobs
                GROUP BY contract_id
             ) latest ON m.contract_id = latest.contract_id AND m.rowid = latest.max_rowid
             ORDER BY m.updated_at DESC",
        )
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(parse_migration_job_row).collect()
    }

    pub async fn list_resumable_migration_jobs(&self) -> Result<Vec<MigrationJobRecord>, CoreError> {
        let rows = sqlx::query(
            "SELECT * FROM migration_jobs
             WHERE status IN ('validating', 'out_of_sync', 'migrating')
             ORDER BY started_at ASC",
        )
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(parse_migration_job_row).collect()
    }

    pub async fn mark_open_migration_jobs_superseded(
        &self,
        contract_id: &ContractId,
        except_job_id: Option<&MigrationJobId>,
    ) -> Result<u64, CoreError> {
        let _guard = self.writer_lock.lock().await;
        let now = Utc::now().to_rfc3339();
        let res = if let Some(except) = except_job_id {
            sqlx::query(
                "UPDATE migration_jobs
                 SET status = 'superseded', updated_at = ?, completed_at = ?
                 WHERE contract_id = ?
                   AND job_id != ?
                   AND status IN ('validating', 'out_of_sync', 'migrating')",
            )
            .bind(&now)
            .bind(&now)
            .bind(contract_id.as_str())
            .bind(except.as_str())
            .execute(&self.pool)
            .await?
        } else {
            sqlx::query(
                "UPDATE migration_jobs
                 SET status = 'superseded', updated_at = ?, completed_at = ?
                 WHERE contract_id = ?
                   AND status IN ('validating', 'out_of_sync', 'migrating')",
            )
            .bind(&now)
            .bind(&now)
            .bind(contract_id.as_str())
            .execute(&self.pool)
            .await?
        };
        Ok(res.rows_affected())
    }

    pub async fn list_migration_items(
        &self,
        job_id: &MigrationJobId,
    ) -> Result<Vec<MigrationItemRecord>, CoreError> {
        let rows = sqlx::query(
            "SELECT * FROM migration_items WHERE job_id = ? ORDER BY rowid ASC",
        )
        .bind(job_id.as_str())
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(parse_migration_item_row).collect()
    }

    pub async fn update_migration_item_state(
        &self,
        job_id: &MigrationJobId,
        archive_entry_id: &ArchiveEntryId,
        state: MigrationItemState,
        resolved_target_rel_path: Option<&str>,
        error_message: Option<&str>,
    ) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            "UPDATE migration_items
             SET state = ?,
                 resolved_target_rel_path = COALESCE(?, resolved_target_rel_path),
                 error_message = ?,
                 updated_at = ?
             WHERE job_id = ? AND archive_entry_id = ?",
        )
        .bind(state.as_str())
        .bind(resolved_target_rel_path)
        .bind(error_message)
        .bind(&now)
        .bind(job_id.as_str())
        .bind(archive_entry_id.as_str())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Durable commit point for a migrated file: atomically updates `archive_entries`,
    /// `migration_items`, and `migration_jobs` counters in a single SQLite WAL/FULL transaction.
    #[allow(clippy::too_many_arguments)]
    pub async fn commit_migrated_entry_atomically(
        &self,
        job_id: &MigrationJobId,
        archive_entry_id: &ArchiveEntryId,
        new_storage_root: &str,
        new_routed_relative_path: &str,
        new_policy_seq: i64,
        new_recovery_record_ref: &str,
        migrated_at: DateTime<Utc>,
        item_state: MigrationItemState,
        increment_moved_bytes: Option<u64>,
        increment_conflict: bool,
    ) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let now_str = Utc::now().to_rfc3339();

        sqlx::query(
            "UPDATE archive_entries
             SET storage_root = ?,
                 routed_relative_path = ?,
                 policy_seq = ?,
                 recovery_record_ref = ?,
                 migrated_at = ?
             WHERE archive_entry_id = ?",
        )
        .bind(new_storage_root)
        .bind(new_routed_relative_path)
        .bind(new_policy_seq)
        .bind(new_recovery_record_ref)
        .bind(migrated_at.to_rfc3339())
        .bind(archive_entry_id.as_str())
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "UPDATE migration_items
             SET state = ?,
                 resolved_target_rel_path = ?,
                 error_message = NULL,
                 updated_at = ?
             WHERE job_id = ? AND archive_entry_id = ?",
        )
        .bind(item_state.as_str())
        .bind(new_routed_relative_path)
        .bind(&now_str)
        .bind(job_id.as_str())
        .bind(archive_entry_id.as_str())
        .execute(&mut *tx)
        .await?;

        let inc_moved = if increment_moved_bytes.is_some() { 1i64 } else { 0i64 };
        let inc_bytes = increment_moved_bytes.unwrap_or(0) as i64;
        let inc_conflict = if increment_conflict { 1i64 } else { 0i64 };
        sqlx::query(
            "UPDATE migration_jobs
             SET moved_count = moved_count + ?,
                 bytes_migrated = bytes_migrated + ?,
                 conflict_count = conflict_count + ?,
                 updated_at = ?
             WHERE job_id = ?",
        )
        .bind(inc_moved)
        .bind(inc_bytes)
        .bind(inc_conflict)
        .bind(&now_str)
        .bind(job_id.as_str())
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(())
    }

    /// Batched durable commit for bulk SAF migrations: updates `archive_entries`, sets
    /// `migration_items.state = 'ledger_updated'`, and advances `migration_jobs` counters
    /// for an entire batch in ONE SQLite WAL/FULL transaction.
    pub async fn commit_migrated_entries_batch_atomically(
        &self,
        job_id: &MigrationJobId,
        commits: &[MigratedEntryBatchCommit],
        current_file_name: Option<&str>,
    ) -> Result<(), CoreError> {
        if commits.is_empty() {
            return Ok(());
        }
        let _guard = self.writer_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let now_str = Utc::now().to_rfc3339();
        let mut total_moved: i64 = 0;
        let mut total_bytes: i64 = 0;
        let mut total_conflicts: i64 = 0;

        for c in commits {
            sqlx::query(
                "UPDATE archive_entries
                 SET storage_root = ?,
                     routed_relative_path = ?,
                     policy_seq = ?,
                     recovery_record_ref = ?,
                     migrated_at = ?
                 WHERE archive_entry_id = ?",
            )
            .bind(&c.new_storage_root)
            .bind(&c.new_routed_relative_path)
            .bind(c.new_policy_seq)
            .bind(&c.new_recovery_record_ref)
            .bind(c.migrated_at.to_rfc3339())
            .bind(c.archive_entry_id.as_str())
            .execute(&mut *tx)
            .await?;

            sqlx::query(
                "UPDATE migration_items
                 SET state = ?,
                     resolved_target_rel_path = ?,
                     error_message = NULL,
                     updated_at = ?
                 WHERE job_id = ? AND archive_entry_id = ?",
            )
            .bind(MigrationItemState::LedgerUpdated.as_str())
            .bind(&c.new_routed_relative_path)
            .bind(&now_str)
            .bind(job_id.as_str())
            .bind(c.archive_entry_id.as_str())
            .execute(&mut *tx)
            .await?;

            if let Some(b) = c.increment_moved_bytes {
                total_moved += 1;
                total_bytes += b as i64;
            }
            if c.increment_conflict {
                total_conflicts += 1;
            }
        }

        sqlx::query(
            "UPDATE migration_jobs
             SET moved_count = moved_count + ?,
                 bytes_migrated = bytes_migrated + ?,
                 conflict_count = conflict_count + ?,
                 current_file_name = COALESCE(?, current_file_name),
                 updated_at = ?
             WHERE job_id = ?",
        )
        .bind(total_moved)
        .bind(total_bytes)
        .bind(total_conflicts)
        .bind(current_file_name)
        .bind(&now_str)
        .bind(job_id.as_str())
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(())
    }

    /// Marks a batch of migrated items `Completed` in a single SQLite transaction after
    /// their old source copies and old recovery sidecars have been cleaned up.
    pub async fn mark_migration_items_completed_batch(
        &self,
        job_id: &MigrationJobId,
        completed: &[(ArchiveEntryId, String)],
    ) -> Result<(), CoreError> {
        if completed.is_empty() {
            return Ok(());
        }
        let _guard = self.writer_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let now_str = Utc::now().to_rfc3339();
        for (entry_id, resolved_rel) in completed {
            sqlx::query(
                "UPDATE migration_items
                 SET state = ?,
                     resolved_target_rel_path = ?,
                     error_message = NULL,
                     updated_at = ?
                 WHERE job_id = ? AND archive_entry_id = ?",
            )
            .bind(MigrationItemState::Completed.as_str())
            .bind(resolved_rel)
            .bind(&now_str)
            .bind(job_id.as_str())
            .bind(entry_id.as_str())
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn reconcile_in_place_entry_ledger(
        &self,
        archive_entry_id: &ArchiveEntryId,
        storage_root: &str,
        routed_relative_path: &str,
        policy_seq: i64,
        recovery_record_ref: &str,
    ) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        sqlx::query(
            "UPDATE archive_entries
             SET storage_root = ?,
                 routed_relative_path = ?,
                 policy_seq = ?,
                 recovery_record_ref = ?
             WHERE archive_entry_id = ?",
        )
        .bind(storage_root)
        .bind(routed_relative_path)
        .bind(policy_seq)
        .bind(recovery_record_ref)
        .bind(archive_entry_id.as_str())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Atomically acknowledges locally missing saved files for a contract (ADR-0006 D2).
    /// Marks targeted `archive_entries` as `missing_acknowledged`, updates matching `migration_items`
    /// to `acknowledged`, and recomputes the latest migration job's `missing_count` / `status`.
    pub async fn acknowledge_missing_entries_atomically(
        &self,
        contract_id: &ContractId,
        archive_entry_ids: Option<&[ArchiveEntryId]>,
    ) -> Result<(u64, Option<MigrationJobRecord>), CoreError> {
        let _guard = self.writer_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let now_str = Utc::now().to_rfc3339();

        let latest_job_row = sqlx::query(
            "SELECT * FROM migration_jobs
             WHERE contract_id = ?
             ORDER BY started_at DESC, rowid DESC LIMIT 1",
        )
        .bind(contract_id.as_str())
        .fetch_optional(&mut *tx)
        .await?;

        let filter_set: Option<std::collections::HashSet<&str>> = archive_entry_ids
            .filter(|ids| !ids.is_empty())
            .map(|ids| ids.iter().map(ArchiveEntryId::as_str).collect());

        let mut target_entry_ids: Vec<String> = Vec::new();
        let latest_job_id: Option<String> = latest_job_row
            .as_ref()
            .map(|r| r.get::<String, _>("job_id"));

        if let Some(ref jid) = latest_job_id {
            let item_rows = sqlx::query(
                "SELECT archive_entry_id FROM migration_items
                 WHERE job_id = ? AND state = 'skipped_missing'",
            )
            .bind(jid)
            .fetch_all(&mut *tx)
            .await?;
            for r in item_rows {
                let eid: String = r.get("archive_entry_id");
                if filter_set
                    .as_ref()
                    .map(|set| set.contains(eid.as_str()))
                    .unwrap_or(true)
                {
                    target_entry_ids.push(eid);
                }
            }
        } else if let Some(ids) = archive_entry_ids {
            for id in ids {
                target_entry_ids.push(id.as_str().to_string());
            }
        }

        let mut acked_count = 0u64;
        for eid in &target_entry_ids {
            let res = sqlx::query(
                "UPDATE archive_entries
                 SET entry_state = 'missing_acknowledged',
                     missing_acknowledged_at = ?
                 WHERE archive_entry_id = ? AND contract_id = ? AND entry_state = 'active'",
            )
            .bind(&now_str)
            .bind(eid)
            .bind(contract_id.as_str())
            .execute(&mut *tx)
            .await?;
            if res.rows_affected() > 0 {
                acked_count += 1;
            }
            if let Some(ref jid) = latest_job_id {
                sqlx::query(
                    "UPDATE migration_items
                     SET state = 'acknowledged',
                         updated_at = ?
                     WHERE job_id = ? AND archive_entry_id = ? AND state = 'skipped_missing'",
                )
                .bind(&now_str)
                .bind(jid)
                .bind(eid)
                .execute(&mut *tx)
                .await?;
            }
        }

        let updated_job = if let Some(ref jid) = latest_job_id {
            let remaining_missing: i64 = sqlx::query(
                "SELECT COUNT(*) AS cnt FROM migration_items
                 WHERE job_id = ? AND state = 'skipped_missing'",
            )
            .bind(jid)
            .fetch_one(&mut *tx)
            .await?
            .get("cnt");

            let total_acked: i64 = sqlx::query(
                "SELECT COUNT(*) AS cnt FROM migration_items
                 WHERE job_id = ? AND state = 'acknowledged'",
            )
            .bind(jid)
            .fetch_one(&mut *tx)
            .await?
            .get("cnt");

            let remaining_pending: i64 = sqlx::query(
                "SELECT COUNT(*) AS cnt FROM migration_items
                 WHERE job_id = ? AND state IN ('planned', 'copying', 'verified_at_target', 'ledger_updated')",
            )
            .bind(jid)
            .fetch_one(&mut *tx)
            .await?
            .get("cnt");

            let prev_job = parse_migration_job_row(latest_job_row.as_ref().unwrap())?;
            let new_status = if remaining_missing == 0
                && remaining_pending == 0
                && prev_job.failed_count == 0
                && matches!(
                    prev_job.status,
                    MigrationJobStatus::CompletedWithMissing | MigrationJobStatus::OutOfSync
                )
            {
                MigrationJobStatus::Completed
            } else {
                prev_job.status
            };

            sqlx::query(
                "UPDATE migration_jobs
                 SET missing_count = ?,
                     acknowledged_count = ?,
                     status = ?,
                     updated_at = ?,
                     completed_at = COALESCE(completed_at, ?)
                 WHERE job_id = ?",
            )
            .bind(remaining_missing)
            .bind(total_acked)
            .bind(new_status.as_str())
            .bind(&now_str)
            .bind(&now_str)
            .bind(jid)
            .execute(&mut *tx)
            .await?;

            let refreshed_row = sqlx::query("SELECT * FROM migration_jobs WHERE job_id = ?")
                .bind(jid)
                .fetch_one(&mut *tx)
                .await?;
            Some(parse_migration_job_row(&refreshed_row)?)
        } else {
            None
        };

        tx.commit().await?;
        Ok((acked_count, updated_job))
    }

}

fn parse_storage_policy_history_row(
    r: &sqlx::sqlite::SqliteRow,
) -> Result<StoragePolicyHistoryRecord, CoreError> {
    let rr: RoutingRule =
        serde_json::from_str(&r.get::<String, _>("routing_rule_json")).map_err(|e| {
            CoreError::new(
                ErrorCode::InternalFailure,
                format!("Invalid policy history routing_rule_json: {e}"),
            )
        })?;
    Ok(StoragePolicyHistoryRecord {
        policy_seq: r.get("policy_seq"),
        contract_id: ContractId::new(r.get::<String, _>("contract_id"))?,
        mapping_id: MappingId::new(r.get::<String, _>("mapping_id"))?,
        destination_root: r.get("destination_root"),
        preset_id: r.get("preset_id"),
        routing_rule: rr,
        effective_peer_name: r
            .try_get::<Option<String>, _>("effective_peer_name")
            .unwrap_or(None),
        effective_from: parse_dt(&r.get::<String, _>("effective_from"))?,
        superseded_at: match r.get::<Option<String>, _>("superseded_at") {
            Some(s) => Some(parse_dt(&s)?),
            None => None,
        },
    })
}

fn parse_migration_job_row(r: &sqlx::sqlite::SqliteRow) -> Result<MigrationJobRecord, CoreError> {
    Ok(MigrationJobRecord {
        job_id: MigrationJobId::new(r.get::<String, _>("job_id"))?,
        contract_id: ContractId::new(r.get::<String, _>("contract_id"))?,
        target_policy_seq: r.get("target_policy_seq"),
        target_destination_root: r.get("target_destination_root"),
        status: MigrationJobStatus::parse(&r.get::<String, _>("status"))?,
        total_entries: r.get::<i64, _>("total_entries").max(0) as u64,
        already_in_place_count: r.get::<i64, _>("already_in_place_count").max(0) as u64,
        movable_count: r.get::<i64, _>("movable_count").max(0) as u64,
        moved_count: r.get::<i64, _>("moved_count").max(0) as u64,
        missing_count: r.get::<i64, _>("missing_count").max(0) as u64,
        conflict_count: r.get::<i64, _>("conflict_count").max(0) as u64,
        unroutable_count: r.get::<i64, _>("unroutable_count").max(0) as u64,
        failed_count: r.get::<i64, _>("failed_count").max(0) as u64,
        acknowledged_count: r
            .try_get::<i64, _>("acknowledged_count")
            .unwrap_or(0)
            .max(0) as u64,
        bytes_total: r.get::<i64, _>("bytes_total").max(0) as u64,
        bytes_migrated: r.get::<i64, _>("bytes_migrated").max(0) as u64,
        current_file_name: r.get("current_file_name"),
        last_error: r.get("last_error"),
        started_at: parse_dt(&r.get::<String, _>("started_at"))?,
        updated_at: parse_dt(&r.get::<String, _>("updated_at"))?,
        completed_at: match r.get::<Option<String>, _>("completed_at") {
            Some(s) => Some(parse_dt(&s)?),
            None => None,
        },
    })
}

fn parse_migration_item_row(r: &sqlx::sqlite::SqliteRow) -> Result<MigrationItemRecord, CoreError> {
    Ok(MigrationItemRecord {
        job_id: MigrationJobId::new(r.get::<String, _>("job_id"))?,
        archive_entry_id: ArchiveEntryId::new(r.get::<String, _>("archive_entry_id"))?,
        classification: MigrationItemClassification::parse(&r.get::<String, _>("classification"))?,
        state: MigrationItemState::parse(&r.get::<String, _>("state"))?,
        source_root: r.get("source_root"),
        source_rel_path: r.get("source_rel_path"),
        target_root: r.get("target_root"),
        target_rel_path: r.get("target_rel_path"),
        resolved_target_rel_path: r.get("resolved_target_rel_path"),
        byte_len: r.get::<i64, _>("byte_len").max(0) as u64,
        content_digest: ContentDigest::parse_prefixed(&r.get::<String, _>("content_digest"))?,
        keep_source_copy: r.get::<i64, _>("keep_source_copy") != 0,
        error_message: r.get("error_message"),
        updated_at: parse_dt(&r.get::<String, _>("updated_at"))?,
    })
}
