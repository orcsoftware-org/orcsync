use super::{parse_dt, PersistenceStore, SyncFeedEventRecord};
use crate::domain::{
    ContractId, ContractState, CoreError, DeviceId, ErrorCode, SyncFeedActionState,
    SyncFeedDirection, SyncFeedFilter, SyncFeedSeverity,
};
use chrono::Utc;
use sqlx::{QueryBuilder, Row, Sqlite};

pub const DEFAULT_SYNC_FEED_RETENTION: usize = 2000;

/// Builder payload for inserting or coalescing a Sync Feed event (ADR-0006 D5).
#[derive(Debug, Clone)]
pub struct NewSyncFeedEvent {
    pub event_kind: String,
    pub direction: SyncFeedDirection,
    pub severity: SyncFeedSeverity,
    pub action_state: SyncFeedActionState,
    pub dedup_key: Option<String>,
    pub peer_device_id: Option<DeviceId>,
    pub contract_id: Option<ContractId>,
    pub mapping_label: Option<String>,
    pub title: String,
    pub detail: Option<String>,
    pub payload_json: String,
}

impl PersistenceStore {
    /// Inserts a timeline event or upserts an open actionable event sharing `dedup_key`.
    pub async fn record_sync_feed_event(
        &self,
        ev: &NewSyncFeedEvent,
    ) -> Result<SyncFeedEventRecord, CoreError> {
        let now = Utc::now();
        let now_str = now.to_rfc3339();
        let _guard = self.writer_lock.lock().await;
        let mut tx = self.pool.begin().await?;

        // Coalesce repeated open actionable events with the same dedup_key in place.
        if ev.action_state == SyncFeedActionState::Open {
            if let Some(ref dk) = ev.dedup_key {
                let existing = sqlx::query(
                    "SELECT event_id FROM sync_feed_events
                     WHERE dedup_key = ? AND action_state = 'open'
                     LIMIT 1",
                )
                .bind(dk)
                .fetch_optional(&mut *tx)
                .await?;
                if let Some(row) = existing {
                    let event_id: String = row.get("event_id");
                    sqlx::query(
                        "UPDATE sync_feed_events
                         SET event_kind = ?,
                             direction = ?,
                             severity = ?,
                             peer_device_id = COALESCE(?, peer_device_id),
                             contract_id = COALESCE(?, contract_id),
                             mapping_label = COALESCE(?, mapping_label),
                             title = ?,
                             detail = ?,
                             payload_json = ?,
                             updated_at = ?
                         WHERE event_id = ?",
                    )
                    .bind(&ev.event_kind)
                    .bind(ev.direction.as_str())
                    .bind(ev.severity.as_str())
                    .bind(ev.peer_device_id.as_ref().map(DeviceId::as_str))
                    .bind(ev.contract_id.as_ref().map(ContractId::as_str))
                    .bind(&ev.mapping_label)
                    .bind(&ev.title)
                    .bind(&ev.detail)
                    .bind(&ev.payload_json)
                    .bind(&now_str)
                    .bind(&event_id)
                    .execute(&mut *tx)
                    .await?;
                    let updated = sqlx::query("SELECT * FROM sync_feed_events WHERE event_id = ?")
                        .bind(&event_id)
                        .fetch_one(&mut *tx)
                        .await?;
                    tx.commit().await?;
                    return parse_sync_feed_row(&updated);
                }
            }
        }

        let event_id = format!("fev_{}", uuid::Uuid::new_v4().simple());
        sqlx::query(
            "INSERT INTO sync_feed_events (
                event_id, event_kind, direction, severity, action_state, dedup_key,
                peer_device_id, contract_id, mapping_label, title, detail, payload_json,
                created_at, updated_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&event_id)
        .bind(&ev.event_kind)
        .bind(ev.direction.as_str())
        .bind(ev.severity.as_str())
        .bind(ev.action_state.as_str())
        .bind(&ev.dedup_key)
        .bind(ev.peer_device_id.as_ref().map(DeviceId::as_str))
        .bind(ev.contract_id.as_ref().map(ContractId::as_str))
        .bind(&ev.mapping_label)
        .bind(&ev.title)
        .bind(&ev.detail)
        .bind(&ev.payload_json)
        .bind(&now_str)
        .bind(&now_str)
        .execute(&mut *tx)
        .await?;

        let inserted = sqlx::query("SELECT * FROM sync_feed_events WHERE event_id = ?")
            .bind(&event_id)
            .fetch_one(&mut *tx)
            .await?;

        // Bounded retention for non-open events (never prune `action_state = 'open'`).
        sqlx::query(
            "DELETE FROM sync_feed_events
             WHERE action_state != 'open'
               AND seq_no NOT IN (
                   SELECT seq_no FROM sync_feed_events
                   WHERE action_state != 'open'
                   ORDER BY seq_no DESC
                   LIMIT ?
               )",
        )
        .bind(DEFAULT_SYNC_FEED_RETENTION as i64)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        parse_sync_feed_row(&inserted)
    }

    pub async fn resolve_sync_feed_by_dedup_key(&self, dedup_key: &str) -> Result<u64, CoreError> {
        let _guard = self.writer_lock.lock().await;
        let now_str = Utc::now().to_rfc3339();
        let res = sqlx::query(
            "UPDATE sync_feed_events
             SET action_state = 'resolved', updated_at = ?
             WHERE dedup_key = ? AND action_state = 'open'",
        )
        .bind(&now_str)
        .bind(dedup_key)
        .execute(&self.pool)
        .await?;
        Ok(res.rows_affected())
    }

    /// Resolves any open actionable Sync Feed events associated with `peer_device_id`
    /// or any of `contract_ids` (used when deleting a peer and its sync contracts).
    pub async fn resolve_sync_feed_for_peer_and_contracts(
        &self,
        peer_device_id: &DeviceId,
        contract_ids: &[ContractId],
    ) -> Result<u64, CoreError> {
        let _guard = self.writer_lock.lock().await;
        let now_str = Utc::now().to_rfc3339();
        let mut qb = QueryBuilder::<Sqlite>::new(
            "UPDATE sync_feed_events SET action_state = 'resolved', updated_at = ",
        );
        qb.push_bind(&now_str);
        qb.push(" WHERE action_state = 'open' AND (peer_device_id = ");
        qb.push_bind(peer_device_id.as_str());
        if !contract_ids.is_empty() {
            qb.push(" OR contract_id IN (");
            let mut separated = qb.separated(", ");
            for cid in contract_ids {
                separated.push_bind(cid.as_str());
            }
            qb.push(")");
        }
        qb.push(")");
        let res = qb.build().execute(&self.pool).await?;
        Ok(res.rows_affected())
    }

    pub async fn get_sync_feed_event(
        &self,
        event_id: &str,
    ) -> Result<Option<SyncFeedEventRecord>, CoreError> {
        let row = sqlx::query("SELECT * FROM sync_feed_events WHERE event_id = ?")
            .bind(event_id)
            .fetch_optional(&self.pool)
            .await?;
        row.as_ref().map(parse_sync_feed_row).transpose()
    }

    pub async fn update_sync_feed_action_state(
        &self,
        event_id: &str,
        new_state: SyncFeedActionState,
    ) -> Result<SyncFeedEventRecord, CoreError> {
        let _guard = self.writer_lock.lock().await;
        let now_str = Utc::now().to_rfc3339();
        let res = sqlx::query(
            "UPDATE sync_feed_events SET action_state = ?, updated_at = ? WHERE event_id = ?",
        )
        .bind(new_state.as_str())
        .bind(&now_str)
        .bind(event_id)
        .execute(&self.pool)
        .await?;
        if res.rows_affected() == 0 {
            return Err(CoreError::new(
                ErrorCode::NotFound,
                format!("Sync feed event '{event_id}' not found"),
            ));
        }
        let row = sqlx::query("SELECT * FROM sync_feed_events WHERE event_id = ?")
            .bind(event_id)
            .fetch_one(&self.pool)
            .await?;
        parse_sync_feed_row(&row)
    }

    /// Returns the total count of currently open attention items in `sync_feed_events`.
    pub async fn count_open_sync_feed_attention(&self) -> Result<u64, CoreError> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sync_feed_events WHERE action_state = 'open'",
        )
        .fetch_one(&self.pool)
        .await?;
        Ok(count.max(0) as u64)
    }

    /// Cursor-paginated Sync Feed query (ADR-0006 D5.3).
    /// Returns `(items, next_before_seq, has_more, open_attention_count)`.
    pub async fn query_sync_feed(
        &self,
        before_seq: Option<i64>,
        limit: usize,
        filter: SyncFeedFilter,
        peer_device_id: Option<&DeviceId>,
        contract_id: Option<&ContractId>,
    ) -> Result<(Vec<SyncFeedEventRecord>, Option<i64>, bool, u64), CoreError> {
        let clamped_limit = limit.clamp(1, 100);
        let mut qb: QueryBuilder<Sqlite> =
            QueryBuilder::new("SELECT * FROM sync_feed_events WHERE 1=1");
        if let Some(cursor) = before_seq {
            qb.push(" AND seq_no < ").push_bind(cursor);
        }
        match filter {
            SyncFeedFilter::All => {}
            SyncFeedFilter::NeedsAttention => {
                qb.push(" AND action_state = 'open'");
            }
            SyncFeedFilter::Incoming => {
                qb.push(" AND direction = 'incoming'");
            }
            SyncFeedFilter::Outgoing => {
                qb.push(" AND direction = 'outgoing'");
            }
        }
        if let Some(pid) = peer_device_id {
            qb.push(" AND peer_device_id = ").push_bind(pid.as_str());
        }
        if let Some(cid) = contract_id {
            qb.push(" AND contract_id = ").push_bind(cid.as_str());
        }
        qb.push(" ORDER BY seq_no DESC LIMIT ")
            .push_bind((clamped_limit + 1) as i64);

        let rows = qb.build().fetch_all(&self.pool).await?;
        let has_more = rows.len() > clamped_limit;
        let mut items = Vec::with_capacity(clamped_limit.min(rows.len()));
        for r in rows.iter().take(clamped_limit) {
            items.push(parse_sync_feed_row(r)?);
        }
        let next_before_seq = if has_more {
            items.last().map(|e| e.seq_no)
        } else {
            None
        };

        let open_attention_count: i64 = sqlx::query(
            "SELECT COUNT(*) AS cnt FROM sync_feed_events WHERE action_state = 'open'",
        )
        .fetch_one(&self.pool)
        .await?
        .get("cnt");

        Ok((
            items,
            next_before_seq,
            has_more,
            open_attention_count.max(0) as u64,
        ))
    }

    /// Idempotent startup backfill ensuring existing pending proposals and unacknowledged missing
    /// local files surface in `sync_feed_events` immediately after upgrading to Migration v10.
    pub async fn backfill_open_sync_feed_items(
        &self,
        local_device_id: &DeviceId,
    ) -> Result<u64, CoreError> {
        let mut created = 0u64;
        let all_revs = self.list_all_contract_revisions().await?;
        let mut latest_by_contract: std::collections::BTreeMap<
            ContractId,
            super::StoredContractRevision,
        > = std::collections::BTreeMap::new();
        for rev in all_revs {
            let replace = latest_by_contract
                .get(&rev.contract_id)
                .map(|cur| rev.revision > cur.revision)
                .unwrap_or(true);
            if replace {
                latest_by_contract.insert(rev.contract_id.clone(), rev);
            }
        }

        for (cid, rev) in latest_by_contract {
            let mapping_label = crate::contracts::ContractManager::parse_stored_document(&rev)
                .ok()
                .and_then(|d| d.source_mappings.into_iter().next().map(|m| m.label));
            if rev.state == ContractState::Proposed && rev.target_device_id == *local_device_id {
                let dedup = format!("proposal:{}", cid.as_str());
                let title = format!(
                    "Invited to receive \"{}\"",
                    mapping_label.as_deref().unwrap_or("Folder")
                );
                let _ = self
                    .record_sync_feed_event(&NewSyncFeedEvent {
                        event_kind: "proposal_incoming".to_string(),
                        direction: SyncFeedDirection::Incoming,
                        severity: SyncFeedSeverity::Warning,
                        action_state: SyncFeedActionState::Open,
                        dedup_key: Some(dedup),
                        peer_device_id: Some(rev.source_device_id.clone()),
                        contract_id: Some(cid.clone()),
                        mapping_label: mapping_label.clone(),
                        title,
                        detail: Some("Pick a destination folder to start receiving.".to_string()),
                        payload_json: serde_json::json!({
                            "contract_id": cid.as_str(),
                            "revision": rev.revision,
                        })
                        .to_string(),
                    })
                    .await?;
                created += 1;
            } else if rev.state == ContractState::NeedsConfirmation
                && rev.source_device_id == *local_device_id
            {
                let dedup = format!("counter_proposal:{}", cid.as_str());
                let title = format!(
                    "\"{}\" needs confirmation",
                    mapping_label.as_deref().unwrap_or("Folder")
                );
                let _ = self
                    .record_sync_feed_event(&NewSyncFeedEvent {
                        event_kind: "proposal_countered".to_string(),
                        direction: SyncFeedDirection::Outgoing,
                        severity: SyncFeedSeverity::Warning,
                        action_state: SyncFeedActionState::Open,
                        dedup_key: Some(dedup),
                        peer_device_id: Some(rev.target_device_id.clone()),
                        contract_id: Some(cid.clone()),
                        mapping_label: mapping_label.clone(),
                        title,
                        detail: Some(
                            "The receiving device accepted with narrower limits.".to_string(),
                        ),
                        payload_json: serde_json::json!({
                            "contract_id": cid.as_str(),
                            "revision": rev.revision,
                        })
                        .to_string(),
                    })
                    .await?;
                created += 1;
            }
        }

        let jobs = self.list_latest_migration_jobs_by_contract().await?;
        for job in jobs {
            if job.missing_count > 0 {
                let dedup = format!("missing:{}", job.contract_id.as_str());
                let _ = self
                    .record_sync_feed_event(&NewSyncFeedEvent {
                        event_kind: "missing_files_detected".to_string(),
                        direction: SyncFeedDirection::Incoming,
                        severity: SyncFeedSeverity::Warning,
                        action_state: SyncFeedActionState::Open,
                        dedup_key: Some(dedup),
                        peer_device_id: None,
                        contract_id: Some(job.contract_id.clone()),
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
                            "contract_id": job.contract_id.as_str(),
                            "missing_count": job.missing_count,
                            "moved_count": job.moved_count,
                        })
                        .to_string(),
                    })
                    .await?;
                created += 1;
            }
        }

        Ok(created)
    }

    /// Inserts or coalesces an open `Warning` Sync Feed card for un-spooled source files that
    /// vanished before transfer (`event_kind = "source_files_missing"`), accumulating filenames
    /// across syncs until the user taps **Acknowledge**.
    pub async fn record_source_files_missing_warning(
        &self,
        contract_id: &ContractId,
        missing_paths: &[String],
    ) -> Result<Option<SyncFeedEventRecord>, CoreError> {
        if missing_paths.is_empty() {
            return Ok(None);
        }

        let rev = self.get_latest_contract_revision(contract_id).await?;
        let peer_device_id = rev.as_ref().map(|r| r.target_device_id.clone());
        let mapping_label = rev
            .as_ref()
            .and_then(|r| crate::contracts::ContractManager::parse_stored_document(r).ok())
            .and_then(|d| d.source_mappings.into_iter().next().map(|m| m.label));

        let collection_label: Option<String> = sqlx::query(
            "SELECT sc.label
             FROM contract_local_bindings b
             JOIN source_collections sc ON sc.collection_id = b.source_collection_id
             WHERE b.contract_id = ? AND b.source_collection_id IS NOT NULL
             LIMIT 1",
        )
        .bind(contract_id.as_str())
        .fetch_optional(&self.pool)
        .await?
        .and_then(|r| r.get::<Option<String>, _>("label"))
        .filter(|s| !s.trim().is_empty());

        let folder_label = collection_label
            .clone()
            .or_else(|| mapping_label.clone())
            .unwrap_or_else(|| "source folder".to_string());

        let dedup_key = format!("source_missing:{}", contract_id.as_str());
        let now_str = Utc::now().to_rfc3339();
        let _guard = self.writer_lock.lock().await;
        let mut tx = self.pool.begin().await?;

        let existing = sqlx::query(
            "SELECT event_id, payload_json FROM sync_feed_events
             WHERE dedup_key = ? AND action_state = 'open'
             LIMIT 1",
        )
        .bind(&dedup_key)
        .fetch_optional(&mut *tx)
        .await?;

        let mut merged_paths: Vec<String> = Vec::new();
        let mut prior_extra_count = 0usize;
        if let Some(ref row) = existing {
            let raw_payload: String = row.get("payload_json");
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw_payload) {
                if let Some(arr) = val.get("missing_paths").and_then(|v| v.as_array()) {
                    for item in arr {
                        if let Some(s) = item.as_str() {
                            if !s.is_empty() && !merged_paths.iter().any(|p| p == s) {
                                merged_paths.push(s.to_string());
                            }
                        }
                    }
                }
                if let Some(prev_count) = val.get("file_count").and_then(|v| v.as_u64()) {
                    prior_extra_count = (prev_count as usize).saturating_sub(merged_paths.len());
                }
            }
        }

        let mut newly_added = 0usize;
        for p in missing_paths {
            if p.is_empty() {
                continue;
            }
            if !merged_paths.iter().any(|x| x == p) {
                if merged_paths.len() < 500 {
                    merged_paths.push(p.clone());
                } else {
                    newly_added += 1;
                }
            }
        }
        let total_count = merged_paths.len() + prior_extra_count + newly_added;
        if total_count == 0 {
            tx.rollback().await?;
            return Ok(None);
        }

        let sample_files: Vec<String> = merged_paths
            .iter()
            .take(3)
            .map(|p| p.rsplit('/').next().unwrap_or(p).to_string())
            .collect();
        let title = format!(
            "{} {} missing from {}",
            total_count,
            if total_count == 1 { "file" } else { "files" },
            folder_label
        );
        let detail = "Removed or moved before syncing. Acknowledge to clear this notice.";
        let payload_json = serde_json::json!({
            "contract_id": contract_id.as_str(),
            "folder_name": folder_label,
            "file_count": total_count,
            "sample_files": sample_files,
            "missing_paths": merged_paths,
        })
        .to_string();

        let saved_event_id = if let Some(row) = existing {
            let event_id: String = row.get("event_id");
            sqlx::query(
                "UPDATE sync_feed_events
                 SET severity = 'warning',
                     peer_device_id = COALESCE(?, peer_device_id),
                     mapping_label = COALESCE(?, mapping_label),
                     title = ?,
                     detail = ?,
                     payload_json = ?,
                     updated_at = ?
                 WHERE event_id = ?",
            )
            .bind(peer_device_id.as_ref().map(DeviceId::as_str))
            .bind(&mapping_label)
            .bind(&title)
            .bind(detail)
            .bind(&payload_json)
            .bind(&now_str)
            .bind(&event_id)
            .execute(&mut *tx)
            .await?;
            event_id
        } else {
            let event_id = format!("fev_{}", uuid::Uuid::new_v4().simple());
            sqlx::query(
                "INSERT INTO sync_feed_events (
                    event_id, event_kind, direction, severity, action_state, dedup_key,
                    peer_device_id, contract_id, mapping_label, title, detail, payload_json,
                    created_at, updated_at
                 ) VALUES (?, 'source_files_missing', 'outgoing', 'warning', 'open', ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&event_id)
            .bind(&dedup_key)
            .bind(peer_device_id.as_ref().map(DeviceId::as_str))
            .bind(contract_id.as_str())
            .bind(&mapping_label)
            .bind(&title)
            .bind(detail)
            .bind(&payload_json)
            .bind(&now_str)
            .bind(&now_str)
            .execute(&mut *tx)
            .await?;
            event_id
        };

        let saved_row = sqlx::query("SELECT * FROM sync_feed_events WHERE event_id = ?")
            .bind(&saved_event_id)
            .fetch_one(&mut *tx)
            .await?;
        tx.commit().await?;
        parse_sync_feed_row(&saved_row).map(Some)
    }
}

fn parse_sync_feed_row(r: &sqlx::sqlite::SqliteRow) -> Result<SyncFeedEventRecord, CoreError> {
    let peer_opt: Option<String> = r.get("peer_device_id");
    let peer_device_id = match peer_opt {
        Some(s) if !s.is_empty() => Some(DeviceId::new(s)?),
        _ => None,
    };
    let cid_opt: Option<String> = r.get("contract_id");
    let contract_id = match cid_opt {
        Some(s) if !s.is_empty() => Some(ContractId::new(s)?),
        _ => None,
    };
    Ok(SyncFeedEventRecord {
        seq_no: r.get("seq_no"),
        event_id: r.get("event_id"),
        event_kind: r.get("event_kind"),
        direction: SyncFeedDirection::parse(&r.get::<String, _>("direction"))?,
        severity: SyncFeedSeverity::parse(&r.get::<String, _>("severity"))?,
        action_state: SyncFeedActionState::parse(&r.get::<String, _>("action_state"))?,
        dedup_key: r.get("dedup_key"),
        peer_device_id,
        contract_id,
        mapping_label: r.get("mapping_label"),
        title: r.get("title"),
        detail: r.get("detail"),
        payload_json: r.get("payload_json"),
        created_at: parse_dt(&r.get::<String, _>("created_at"))?,
        updated_at: parse_dt(&r.get::<String, _>("updated_at"))?,
    })
}
