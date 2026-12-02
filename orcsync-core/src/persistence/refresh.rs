use super::{
    parse_dt, ContractRefreshItemRecord, ContractRefreshRequestRecord, PersistenceStore,
};
use crate::domain::{
    ArchiveEntryId, ContentDigest, ContractId, CoreError, DeliveryId, DeviceId, MappingId,
    RefreshItemState, RefreshRequestId, RefreshRequestStatus,
};
use chrono::{DateTime, Utc};
use sqlx::Row;

impl PersistenceStore {
    pub async fn create_refresh_request_with_items(
        &self,
        req: &ContractRefreshRequestRecord,
        items: &[ContractRefreshItemRecord],
    ) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO contract_refresh_requests (
                refresh_request_id, contract_id, contract_revision, peer_device_id,
                direction, status, total_requested, available_on_sender, refreshed_count,
                unavailable_on_sender, modified_on_sender, last_error,
                created_at, updated_at, completed_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(req.refresh_request_id.as_str())
        .bind(req.contract_id.as_str())
        .bind(req.contract_revision as i64)
        .bind(req.peer_device_id.as_str())
        .bind(&req.direction)
        .bind(req.status.as_str())
        .bind(req.total_requested as i64)
        .bind(req.available_on_sender as i64)
        .bind(req.refreshed_count as i64)
        .bind(req.unavailable_on_sender as i64)
        .bind(req.modified_on_sender as i64)
        .bind(&req.last_error)
        .bind(req.created_at.to_rfc3339())
        .bind(req.updated_at.to_rfc3339())
        .bind(req.completed_at.map(|d| d.to_rfc3339()))
        .execute(&mut *tx)
        .await?;

        for item in items {
            sqlx::query(
                "INSERT INTO contract_refresh_items (
                    refresh_request_id, archive_entry_id, original_delivery_id, mapping_id,
                    expected_content_digest, expected_byte_len, refresh_delivery_id,
                    state, error_message, updated_at
                 ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(item.refresh_request_id.as_str())
            .bind(item.archive_entry_id.as_str())
            .bind(item.original_delivery_id.as_str())
            .bind(item.mapping_id.as_str())
            .bind(item.expected_content_digest.to_prefixed_string())
            .bind(item.expected_byte_len as i64)
            .bind(item.refresh_delivery_id.as_ref().map(DeliveryId::as_str))
            .bind(item.state.as_str())
            .bind(&item.error_message)
            .bind(item.updated_at.to_rfc3339())
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn get_refresh_request(
        &self,
        refresh_request_id: &RefreshRequestId,
    ) -> Result<Option<ContractRefreshRequestRecord>, CoreError> {
        let row = sqlx::query(
            "SELECT * FROM contract_refresh_requests WHERE refresh_request_id = ?",
        )
        .bind(refresh_request_id.as_str())
        .fetch_optional(&self.pool)
        .await?;
        row.as_ref().map(parse_refresh_request_row).transpose()
    }

    pub async fn get_latest_refresh_request_for_contract(
        &self,
        contract_id: &ContractId,
    ) -> Result<Option<ContractRefreshRequestRecord>, CoreError> {
        let row = sqlx::query(
            "SELECT * FROM contract_refresh_requests
             WHERE contract_id = ?
             ORDER BY created_at DESC, rowid DESC LIMIT 1",
        )
        .bind(contract_id.as_str())
        .fetch_optional(&self.pool)
        .await?;
        row.as_ref().map(parse_refresh_request_row).transpose()
    }

    pub async fn list_refresh_items(
        &self,
        refresh_request_id: &RefreshRequestId,
    ) -> Result<Vec<ContractRefreshItemRecord>, CoreError> {
        let rows = sqlx::query(
            "SELECT * FROM contract_refresh_items WHERE refresh_request_id = ? ORDER BY rowid ASC",
        )
        .bind(refresh_request_id.as_str())
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(parse_refresh_item_row).collect()
    }

    pub async fn get_refresh_item(
        &self,
        refresh_request_id: &RefreshRequestId,
        archive_entry_id: &ArchiveEntryId,
    ) -> Result<Option<ContractRefreshItemRecord>, CoreError> {
        let row = sqlx::query(
            "SELECT * FROM contract_refresh_items
             WHERE refresh_request_id = ? AND archive_entry_id = ?",
        )
        .bind(refresh_request_id.as_str())
        .bind(archive_entry_id.as_str())
        .fetch_optional(&self.pool)
        .await?;
        row.as_ref().map(parse_refresh_item_row).transpose()
    }

    pub async fn list_queued_refresh_requests_for_peer(
        &self,
        peer_device_id: &DeviceId,
    ) -> Result<Vec<(ContractRefreshRequestRecord, Vec<ContractRefreshItemRecord>)>, CoreError> {
        let rows = sqlx::query(
            "SELECT * FROM contract_refresh_requests
             WHERE peer_device_id = ? AND direction = 'receiver_requested' AND status = 'queued_for_peer'
             ORDER BY created_at ASC",
        )
        .bind(peer_device_id.as_str())
        .fetch_all(&self.pool)
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let req = parse_refresh_request_row(&r)?;
            let items = self.list_refresh_items(&req.refresh_request_id).await?;
            out.push((req, items));
        }
        Ok(out)
    }

    pub async fn update_refresh_request(
        &self,
        req: &ContractRefreshRequestRecord,
    ) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        sqlx::query(
            "UPDATE contract_refresh_requests SET
                status = ?, available_on_sender = ?, refreshed_count = ?,
                unavailable_on_sender = ?, modified_on_sender = ?, last_error = ?,
                updated_at = ?, completed_at = ?
             WHERE refresh_request_id = ?",
        )
        .bind(req.status.as_str())
        .bind(req.available_on_sender as i64)
        .bind(req.refreshed_count as i64)
        .bind(req.unavailable_on_sender as i64)
        .bind(req.modified_on_sender as i64)
        .bind(&req.last_error)
        .bind(req.updated_at.to_rfc3339())
        .bind(req.completed_at.map(|d| d.to_rfc3339()))
        .bind(req.refresh_request_id.as_str())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn update_refresh_item(
        &self,
        refresh_request_id: &RefreshRequestId,
        archive_entry_id: &ArchiveEntryId,
        state: RefreshItemState,
        refresh_delivery_id: Option<&DeliveryId>,
        error_message: Option<&str>,
    ) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        sqlx::query(
            "UPDATE contract_refresh_items SET
                state = ?,
                refresh_delivery_id = COALESCE(?, refresh_delivery_id),
                error_message = ?,
                updated_at = ?
             WHERE refresh_request_id = ? AND archive_entry_id = ?",
        )
        .bind(state.as_str())
        .bind(refresh_delivery_id.map(DeliveryId::as_str))
        .bind(error_message)
        .bind(Utc::now().to_rfc3339())
        .bind(refresh_request_id.as_str())
        .bind(archive_entry_id.as_str())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Atomically commits a refreshed replacement copy into an existing `archive_entries` row
    /// (zero duplicate logical entries), updates `contract_refresh_items` & `contract_refresh_requests`,
    /// marks the refresh staging committed, and reconciles the latest migration job's missing count.
    #[allow(clippy::too_many_arguments)]
    pub async fn commit_refreshed_archive_entry(
        &self,
        archive_entry_id: &ArchiveEntryId,
        refresh_request_id: &RefreshRequestId,
        refresh_delivery_id: &DeliveryId,
        new_storage_root: &str,
        new_routed_relative_path: &str,
        new_policy_seq: Option<i64>,
        new_recovery_record_ref: &str,
        refreshed_at: DateTime<Utc>,
    ) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        let now_str = Utc::now().to_rfc3339();

        // 1. Update existing archive_entries row in place (preserving total_files count)
        sqlx::query(
            "UPDATE archive_entries
             SET storage_root = ?,
                 routed_relative_path = ?,
                 policy_seq = COALESCE(?, policy_seq),
                 recovery_record_ref = ?,
                 refreshed_at = ?
             WHERE archive_entry_id = ?",
        )
        .bind(new_storage_root)
        .bind(new_routed_relative_path)
        .bind(new_policy_seq)
        .bind(new_recovery_record_ref)
        .bind(refreshed_at.to_rfc3339())
        .bind(archive_entry_id.as_str())
        .execute(&mut *tx)
        .await?;

        // 2. Mark refresh staging committed
        sqlx::query(
            "UPDATE target_staging_publications
             SET publication_state = 'committed', recovery_record_ref = ?, updated_at = ?
             WHERE delivery_id = ?",
        )
        .bind(new_recovery_record_ref)
        .bind(&now_str)
        .bind(refresh_delivery_id.as_str())
        .execute(&mut *tx)
        .await?;

        // 3. Mark refresh item refreshed & recompute request progress/status
        sqlx::query(
            "UPDATE contract_refresh_items
             SET state = 'refreshed', refresh_delivery_id = ?, error_message = NULL, updated_at = ?
             WHERE refresh_request_id = ? AND archive_entry_id = ?",
        )
        .bind(refresh_delivery_id.as_str())
        .bind(&now_str)
        .bind(refresh_request_id.as_str())
        .bind(archive_entry_id.as_str())
        .execute(&mut *tx)
        .await?;

        let counts_row = sqlx::query(
            "SELECT
                SUM(CASE WHEN state = 'refreshed' THEN 1 ELSE 0 END) AS refreshed_cnt,
                SUM(CASE WHEN state IN ('pending', 'available', 'transferring') THEN 1 ELSE 0 END) AS remaining_cnt,
                SUM(CASE WHEN state = 'missing_on_sender' THEN 1 ELSE 0 END) AS missing_cnt,
                SUM(CASE WHEN state = 'modified_on_sender' THEN 1 ELSE 0 END) AS modified_cnt,
                SUM(CASE WHEN state = 'failed' THEN 1 ELSE 0 END) AS failed_cnt
             FROM contract_refresh_items
             WHERE refresh_request_id = ?",
        )
        .bind(refresh_request_id.as_str())
        .fetch_one(&mut *tx)
        .await?;

        let refreshed_cnt = counts_row.get::<Option<i64>, _>("refreshed_cnt").unwrap_or(0).max(0);
        let remaining_cnt = counts_row.get::<Option<i64>, _>("remaining_cnt").unwrap_or(0).max(0);
        let missing_cnt = counts_row.get::<Option<i64>, _>("missing_cnt").unwrap_or(0).max(0);
        let modified_cnt = counts_row.get::<Option<i64>, _>("modified_cnt").unwrap_or(0).max(0);
        let failed_cnt = counts_row.get::<Option<i64>, _>("failed_cnt").unwrap_or(0).max(0);

        let (new_status, completed_at) = if remaining_cnt == 0 {
            if missing_cnt == 0 && modified_cnt == 0 && failed_cnt == 0 {
                ("completed", Some(now_str.clone()))
            } else {
                ("completed_partial", Some(now_str.clone()))
            }
        } else {
            ("in_progress", None)
        };

        sqlx::query(
            "UPDATE contract_refresh_requests
             SET refreshed_count = ?,
                 unavailable_on_sender = MAX(unavailable_on_sender, ?),
                 modified_on_sender = MAX(modified_on_sender, ?),
                 status = ?,
                 updated_at = ?,
                 completed_at = COALESCE(?, completed_at)
             WHERE refresh_request_id = ?",
        )
        .bind(refreshed_cnt)
        .bind(missing_cnt)
        .bind(modified_cnt)
        .bind(new_status)
        .bind(&now_str)
        .bind(completed_at)
        .bind(refresh_request_id.as_str())
        .execute(&mut *tx)
        .await?;

        // 4. Reconcile the latest migration job for this contract so missing_count clears automatically!
        if let Some(req_row) = sqlx::query(
            "SELECT contract_id FROM contract_refresh_requests WHERE refresh_request_id = ?",
        )
        .bind(refresh_request_id.as_str())
        .fetch_optional(&mut *tx)
        .await?
        {
            let cid: String = req_row.get("contract_id");
            if let Some(mig_row) = sqlx::query(
                "SELECT job_id, status FROM migration_jobs
                 WHERE contract_id = ?
                 ORDER BY started_at DESC, rowid DESC LIMIT 1",
            )
            .bind(&cid)
            .fetch_optional(&mut *tx)
            .await?
            {
                let jid: String = mig_row.get("job_id");
                let jstatus: String = mig_row.get("status");
                if jstatus == "completed_with_missing" {
                    let upd = sqlx::query(
                        "UPDATE migration_items
                         SET state = 'completed', resolved_target_rel_path = ?, error_message = NULL, updated_at = ?
                         WHERE job_id = ? AND archive_entry_id = ? AND state = 'skipped_missing'",
                    )
                    .bind(new_routed_relative_path)
                    .bind(&now_str)
                    .bind(&jid)
                    .bind(archive_entry_id.as_str())
                    .execute(&mut *tx)
                    .await?;
                    if upd.rows_affected() > 0 {
                        let rem_missing: i64 = sqlx::query(
                            "SELECT COUNT(*) AS cnt FROM migration_items
                             WHERE job_id = ? AND state = 'skipped_missing'",
                        )
                        .bind(&jid)
                        .fetch_one(&mut *tx)
                        .await?
                        .get("cnt");
                        let next_mig_status = if rem_missing == 0 {
                            "completed"
                        } else {
                            "completed_with_missing"
                        };
                        sqlx::query(
                            "UPDATE migration_jobs
                             SET missing_count = ?, status = ?, updated_at = ?
                             WHERE job_id = ?",
                        )
                        .bind(rem_missing.max(0))
                        .bind(next_mig_status)
                        .bind(&now_str)
                        .bind(&jid)
                        .execute(&mut *tx)
                        .await?;
                    }
                }
            }
        }

        tx.commit().await?;
        Ok(())
    }
}

fn parse_refresh_request_row(
    r: &sqlx::sqlite::SqliteRow,
) -> Result<ContractRefreshRequestRecord, CoreError> {
    Ok(ContractRefreshRequestRecord {
        refresh_request_id: RefreshRequestId::new(r.get::<String, _>("refresh_request_id"))?,
        contract_id: ContractId::new(r.get::<String, _>("contract_id"))?,
        contract_revision: r.get::<i64, _>("contract_revision") as u64,
        peer_device_id: DeviceId::new(r.get::<String, _>("peer_device_id"))?,
        direction: r.get("direction"),
        status: RefreshRequestStatus::parse(&r.get::<String, _>("status"))?,
        total_requested: r.get::<i64, _>("total_requested").max(0) as u64,
        available_on_sender: r.get::<i64, _>("available_on_sender").max(0) as u64,
        refreshed_count: r.get::<i64, _>("refreshed_count").max(0) as u64,
        unavailable_on_sender: r.get::<i64, _>("unavailable_on_sender").max(0) as u64,
        modified_on_sender: r.get::<i64, _>("modified_on_sender").max(0) as u64,
        last_error: r.get("last_error"),
        created_at: parse_dt(&r.get::<String, _>("created_at"))?,
        updated_at: parse_dt(&r.get::<String, _>("updated_at"))?,
        completed_at: match r.get::<Option<String>, _>("completed_at") {
            Some(s) => Some(parse_dt(&s)?),
            None => None,
        },
    })
}

fn parse_refresh_item_row(
    r: &sqlx::sqlite::SqliteRow,
) -> Result<ContractRefreshItemRecord, CoreError> {
    Ok(ContractRefreshItemRecord {
        refresh_request_id: RefreshRequestId::new(r.get::<String, _>("refresh_request_id"))?,
        archive_entry_id: ArchiveEntryId::new(r.get::<String, _>("archive_entry_id"))?,
        original_delivery_id: DeliveryId::new(r.get::<String, _>("original_delivery_id"))?,
        mapping_id: MappingId::new(r.get::<String, _>("mapping_id"))?,
        expected_content_digest: ContentDigest::parse_prefixed(
            &r.get::<String, _>("expected_content_digest"),
        )?,
        expected_byte_len: r.get::<i64, _>("expected_byte_len").max(0) as u64,
        refresh_delivery_id: match r.get::<Option<String>, _>("refresh_delivery_id") {
            Some(s) if !s.is_empty() => Some(DeliveryId::new(s)?),
            _ => None,
        },
        state: RefreshItemState::parse(&r.get::<String, _>("state"))?,
        error_message: r.get("error_message"),
        updated_at: parse_dt(&r.get::<String, _>("updated_at"))?,
    })
}
