use super::{
    parse_dt, ContractLocalRoutingPolicyRecord, ContractRecord, ContractTombstoneRecord,
    PersistenceStore,
};
use crate::domain::{
    CollectionId, CollisionPolicy, ContractId, ContractState, CoreError, DeviceId, ErrorCode,
    RenameHandlingPolicy, SelectionStartMode,
};
use crate::routing::{validate_routing_rule, RoutingRule};
use chrono::Utc;
use sqlx::Row;

const CONTRACT_SELECT_COLUMNS: &str = "c.contract_id, c.protocol_version, c.source_device_id, c.target_device_id, c.label, \
     c.selection_start_mode, c.rename_policy, c.include_extensions_json, c.max_file_bytes, \
     c.expires_at, c.state, c.source_approved_at, c.target_approved_at, c.activated_at_seq_no, \
     c.shared_layout_preview, c.updated_at, c.one_time, c.one_time_file_count, c.one_time_total_bytes, \
     ca.local_alias AS local_alias";

impl PersistenceStore {
    pub async fn upsert_contract(&self, rec: &ContractRecord) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        let exts_json = serde_json::to_string(&rec.include_extensions).unwrap_or_else(|_| "[]".into());
        let sel_mode = serde_json::to_value(rec.selection_start_mode)
            .ok()
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_else(|| "include_existing".to_string());
        let rename_pol = serde_json::to_value(rec.rename_policy)
            .ok()
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_else(|| "rename_existing".to_string());

        sqlx::query(
            "INSERT INTO contracts (
                contract_id, protocol_version, source_device_id, target_device_id,
                label, selection_start_mode, rename_policy, include_extensions_json,
                max_file_bytes, expires_at, state, source_approved_at, target_approved_at,
                activated_at_seq_no, shared_layout_preview, updated_at,
                one_time, one_time_file_count, one_time_total_bytes
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(contract_id) DO UPDATE SET
                protocol_version = excluded.protocol_version,
                label = excluded.label,
                selection_start_mode = excluded.selection_start_mode,
                rename_policy = excluded.rename_policy,
                include_extensions_json = excluded.include_extensions_json,
                max_file_bytes = excluded.max_file_bytes,
                expires_at = excluded.expires_at,
                state = excluded.state,
                source_approved_at = excluded.source_approved_at,
                target_approved_at = excluded.target_approved_at,
                activated_at_seq_no = excluded.activated_at_seq_no,
                shared_layout_preview = excluded.shared_layout_preview,
                updated_at = excluded.updated_at,
                one_time = excluded.one_time,
                one_time_file_count = excluded.one_time_file_count,
                one_time_total_bytes = excluded.one_time_total_bytes",
        )
        .bind(rec.contract_id.as_str())
        .bind(rec.protocol_version as i64)
        .bind(rec.source_device_id.as_str())
        .bind(rec.target_device_id.as_str())
        .bind(&rec.label)
        .bind(sel_mode)
        .bind(rename_pol)
        .bind(exts_json)
        .bind(rec.max_file_bytes.map(|b| b as i64))
        .bind(rec.expires_at.map(|d| d.to_rfc3339()))
        .bind(rec.state.as_str())
        .bind(rec.source_approved_at.map(|d| d.to_rfc3339()))
        .bind(rec.target_approved_at.map(|d| d.to_rfc3339()))
        .bind(rec.activated_at_seq_no)
        .bind(&rec.shared_layout_preview)
        .bind(rec.updated_at.to_rfc3339())
        .bind(if rec.one_time { 1_i64 } else { 0_i64 })
        .bind(rec.one_time_file_count.map(|n| n as i64))
        .bind(rec.one_time_total_bytes.map(|n| n as i64))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn get_contract(
        &self,
        contract_id: &ContractId,
    ) -> Result<Option<ContractRecord>, CoreError> {
        let query = format!(
            "SELECT {CONTRACT_SELECT_COLUMNS}
             FROM contracts c
             LEFT JOIN contract_aliases ca ON ca.contract_id = c.contract_id
             WHERE c.contract_id = ?"
        );
        let row = sqlx::query(&query)
            .bind(contract_id.as_str())
            .fetch_optional(&self.pool)
            .await?;
        match row {
            Some(r) => Ok(Some(parse_contract_row(&r)?)),
            None => Ok(None),
        }
    }

    pub async fn list_all_active_contracts(&self) -> Result<Vec<ContractRecord>, CoreError> {
        let query = format!(
            "SELECT {CONTRACT_SELECT_COLUMNS}
             FROM contracts c
             LEFT JOIN contract_aliases ca ON ca.contract_id = c.contract_id
             WHERE c.state = 'active'
             ORDER BY c.contract_id ASC"
        );
        let rows = sqlx::query(&query).fetch_all(&self.pool).await?;
        rows.iter().map(parse_contract_row).collect()
    }

    pub async fn list_all_contracts(&self) -> Result<Vec<ContractRecord>, CoreError> {
        let query = format!(
            "SELECT {CONTRACT_SELECT_COLUMNS}
             FROM contracts c
             LEFT JOIN contract_aliases ca ON ca.contract_id = c.contract_id
             ORDER BY COALESCE(c.source_approved_at, c.target_approved_at, c.updated_at) DESC,
                      c.contract_id ASC"
        );
        let rows = sqlx::query(&query).fetch_all(&self.pool).await?;
        rows.iter().map(parse_contract_row).collect()
    }

    pub async fn list_contracts_for_peer(
        &self,
        peer_device_id: &DeviceId,
    ) -> Result<Vec<ContractRecord>, CoreError> {
        let query = format!(
            "SELECT {CONTRACT_SELECT_COLUMNS}
             FROM contracts c
             LEFT JOIN contract_aliases ca ON ca.contract_id = c.contract_id
             WHERE c.source_device_id = ? OR c.target_device_id = ?
             ORDER BY c.contract_id ASC"
        );
        let rows = sqlx::query(&query)
            .bind(peer_device_id.as_str())
            .bind(peer_device_id.as_str())
            .fetch_all(&self.pool)
            .await?;
        rows.iter().map(parse_contract_row).collect()
    }

    /// Sets or clears (`None`) the device-local alias for a contract/sync.
    pub async fn set_contract_local_alias(
        &self,
        contract_id: &ContractId,
        local_alias: Option<&str>,
    ) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        match local_alias.map(str::trim).filter(|s| !s.is_empty()) {
            Some(alias) => {
                sqlx::query(
                    "INSERT INTO contract_aliases (contract_id, local_alias, updated_at)
                     VALUES (?, ?, ?)
                     ON CONFLICT(contract_id) DO UPDATE SET
                        local_alias = excluded.local_alias,
                        updated_at = excluded.updated_at",
                )
                .bind(contract_id.as_str())
                .bind(alias)
                .bind(Utc::now().to_rfc3339())
                .execute(&self.pool)
                .await?;
            }
            None => {
                sqlx::query("DELETE FROM contract_aliases WHERE contract_id = ?")
                    .bind(contract_id.as_str())
                    .execute(&self.pool)
                    .await?;
            }
        }
        Ok(())
    }

    pub async fn get_contract_tombstone(
        &self,
        contract_id: &ContractId,
    ) -> Result<Option<ContractTombstoneRecord>, CoreError> {
        let row = sqlx::query("SELECT * FROM contract_tombstones_v2 WHERE contract_id = ?")
            .bind(contract_id.as_str())
            .fetch_optional(&self.pool)
            .await?;
        match row {
            Some(r) => Ok(Some(parse_contract_tombstone_row(&r)?)),
            None => Ok(None),
        }
    }

    pub async fn list_contract_tombstones_for_peer(
        &self,
        peer_device_id: &DeviceId,
    ) -> Result<Vec<ContractTombstoneRecord>, CoreError> {
        let rows = sqlx::query(
            "SELECT * FROM contract_tombstones_v2
             WHERE source_device_id = ? OR target_device_id = ?
             ORDER BY contract_id ASC",
        )
        .bind(peer_device_id.as_str())
        .bind(peer_device_id.as_str())
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(parse_contract_tombstone_row).collect()
    }

    /// Permanently deletes a locally disabled (`revoked`, `rejected`, or expired `proposed`)
    /// contract from this device while recording a lightweight tombstone for peer reconciliation
    /// and preserving all committed `archive_entries`. Returns `staging_id`s for any removed
    /// uncommitted staging rows so the caller can clean up `.part` files on disk.
    pub async fn delete_contract_with_tombstone(
        &self,
        rec: &ContractRecord,
    ) -> Result<Vec<String>, CoreError> {
        let _guard = self.writer_lock.lock().await;
        let mut tx = self.pool.begin().await?;

        let tombstone_state = match rec.state {
            ContractState::Revoked => ContractState::Revoked,
            ContractState::Completed => ContractState::Completed,
            _ => ContractState::Rejected,
        };

        sqlx::query(
            "INSERT INTO contract_tombstones_v2 (
                contract_id, source_device_id, target_device_id,
                terminal_state, recorded_at
             ) VALUES (?, ?, ?, ?, ?)
             ON CONFLICT(contract_id) DO UPDATE SET
                terminal_state = excluded.terminal_state,
                recorded_at = excluded.recorded_at",
        )
        .bind(rec.contract_id.as_str())
        .bind(rec.source_device_id.as_str())
        .bind(rec.target_device_id.as_str())
        .bind(tombstone_state.as_str())
        .bind(Utc::now().to_rfc3339())
        .execute(&mut *tx)
        .await?;

        let staging_rows = sqlx::query(
            "SELECT staging_id FROM target_staging_publications
             WHERE contract_id = ? AND publication_state != 'committed'",
        )
        .bind(rec.contract_id.as_str())
        .fetch_all(&mut *tx)
        .await?;

        let removed_stagings: Vec<String> = staging_rows
            .into_iter()
            .map(|r| r.get::<String, _>("staging_id"))
            .collect();

        sqlx::query(
            "DELETE FROM target_staging_publications
             WHERE contract_id = ? AND publication_state != 'committed'",
        )
        .bind(rec.contract_id.as_str())
        .execute(&mut *tx)
        .await?;

        sqlx::query("DELETE FROM deliveries WHERE contract_id = ?")
            .bind(rec.contract_id.as_str())
            .execute(&mut *tx)
            .await?;

        sqlx::query("DELETE FROM contract_activation_baselines WHERE contract_id = ?")
            .bind(rec.contract_id.as_str())
            .execute(&mut *tx)
            .await?;

        sqlx::query("DELETE FROM contract_activation_baseline_state WHERE contract_id = ?")
            .bind(rec.contract_id.as_str())
            .execute(&mut *tx)
            .await?;

        sqlx::query("DELETE FROM contracts WHERE contract_id = ?")
            .bind(rec.contract_id.as_str())
            .execute(&mut *tx)
            .await?;

        sqlx::query("DELETE FROM contract_bindings WHERE contract_id = ?")
            .bind(rec.contract_id.as_str())
            .execute(&mut *tx)
            .await?;

        sqlx::query("DELETE FROM contract_local_policies WHERE contract_id = ?")
            .bind(rec.contract_id.as_str())
            .execute(&mut *tx)
            .await?;

        sqlx::query("DELETE FROM contract_aliases WHERE contract_id = ?")
            .bind(rec.contract_id.as_str())
            .execute(&mut *tx)
            .await?;

        tx.commit().await?;
        Ok(removed_stagings)
    }

    pub async fn bind_contract_local(
        &self,
        contract_id: &ContractId,
        source_collection_id: Option<&CollectionId>,
        target_endpoint_id: Option<&str>,
    ) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        sqlx::query(
            "INSERT INTO contract_bindings (contract_id, source_collection_id, target_endpoint_id, updated_at)
             VALUES (?, ?, ?, ?)
             ON CONFLICT(contract_id) DO UPDATE SET
                source_collection_id = COALESCE(excluded.source_collection_id, contract_bindings.source_collection_id),
                target_endpoint_id = COALESCE(excluded.target_endpoint_id, contract_bindings.target_endpoint_id),
                updated_at = excluded.updated_at",
        )
        .bind(contract_id.as_str())
        .bind(source_collection_id.map(CollectionId::as_str))
        .bind(target_endpoint_id)
        .bind(Utc::now().to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn get_contract_binding(
        &self,
        contract_id: &ContractId,
    ) -> Result<Option<(Option<CollectionId>, Option<String>)>, CoreError> {
        let row = sqlx::query(
            "SELECT source_collection_id, target_endpoint_id
             FROM contract_bindings
             WHERE contract_id = ?",
        )
        .bind(contract_id.as_str())
        .fetch_optional(&self.pool)
        .await?;
        match row {
            Some(r) => {
                let col_opt: Option<String> = r.get("source_collection_id");
                let col_id = match col_opt {
                    Some(s) if !s.is_empty() => Some(CollectionId::new(s)?),
                    _ => None,
                };
                let target_ep: Option<String> = r.get("target_endpoint_id");
                Ok(Some((col_id, target_ep)))
            }
            None => Ok(None),
        }
    }

    pub async fn list_distinct_target_endpoints(&self) -> Result<Vec<String>, CoreError> {
        let rows = sqlx::query(
            "SELECT DISTINCT target_endpoint_id FROM contract_bindings
             WHERE target_endpoint_id IS NOT NULL AND target_endpoint_id != ''",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .filter_map(|r| r.get::<Option<String>, _>("target_endpoint_id"))
            .collect())
    }

    /// Rewrites any legacy `"default_archive"` or empty target endpoint bindings to `concrete_root`
    /// so changing the node's default destination folder affects new syncs only (ADR-0003 D3.2).
    pub async fn materialize_default_archive_bindings(
        &self,
        concrete_root: &str,
    ) -> Result<u64, CoreError> {
        let trimmed = concrete_root.trim();
        if trimmed.is_empty() || trimmed == "default_archive" {
            return Ok(0);
        }
        let _guard = self.writer_lock.lock().await;
        let res = sqlx::query(
            "UPDATE contract_bindings
             SET target_endpoint_id = ?, updated_at = ?
             WHERE target_endpoint_id = 'default_archive' OR target_endpoint_id = ''",
        )
        .bind(trimmed)
        .bind(Utc::now().to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(res.rows_affected())
    }

    pub async fn upsert_contract_local_routing_policy(
        &self,
        contract_id: &ContractId,
        preset_id: Option<&str>,
        routing_rule: &RoutingRule,
        share_layout_preview_with_sender: bool,
    ) -> Result<ContractLocalRoutingPolicyRecord, CoreError> {
        self.upsert_contract_local_routing_policy_full(
            contract_id,
            preset_id,
            routing_rule,
            share_layout_preview_with_sender,
            None,
            None,
        )
        .await
    }

    /// Upserts the receiver-local routing, collision, and file-size policy for `contract_id`.
    /// Passing `None` for `collision_policy` or `max_accepted_file_bytes` preserves any existing
    /// value on disk (use `Some(None)` to explicitly clear `max_accepted_file_bytes`).
    pub async fn upsert_contract_local_routing_policy_full(
        &self,
        contract_id: &ContractId,
        preset_id: Option<&str>,
        routing_rule: &RoutingRule,
        share_layout_preview_with_sender: bool,
        collision_policy: Option<CollisionPolicy>,
        max_accepted_file_bytes: Option<Option<u64>>,
    ) -> Result<ContractLocalRoutingPolicyRecord, CoreError> {
        validate_routing_rule(routing_rule)?;
        let now = Utc::now();
        let rr_json = serde_json::to_string(routing_rule).map_err(|e| {
            CoreError::new(
                ErrorCode::InternalFailure,
                format!("Serialize routing rule: {e}"),
            )
        })?;
        let clean_preset = preset_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from);

        let _guard = self.writer_lock.lock().await;
        let existing_row = if collision_policy.is_none() || max_accepted_file_bytes.is_none() {
            sqlx::query(
                "SELECT collision_policy, max_accepted_file_bytes
                 FROM contract_local_policies
                 WHERE contract_id = ?",
            )
            .bind(contract_id.as_str())
            .fetch_optional(&self.pool)
            .await?
        } else {
            None
        };

        let effective_policy = match collision_policy {
            Some(cp) => cp,
            None => existing_row
                .as_ref()
                .and_then(|r| r.try_get::<String, _>("collision_policy").ok())
                .and_then(|s| CollisionPolicy::parse(&s).ok())
                .unwrap_or_default(),
        };

        let effective_max_bytes = match max_accepted_file_bytes {
            Some(v) => v,
            None => existing_row
                .as_ref()
                .and_then(|r| r.try_get::<Option<i64>, _>("max_accepted_file_bytes").ok())
                .flatten()
                .map(|b| b.max(0) as u64),
        };

        sqlx::query(
            "INSERT INTO contract_local_policies (
                contract_id, preset_id, routing_rule_json, share_layout_preview_with_sender,
                collision_policy, max_accepted_file_bytes, updated_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(contract_id) DO UPDATE SET
                preset_id = excluded.preset_id,
                routing_rule_json = excluded.routing_rule_json,
                share_layout_preview_with_sender = excluded.share_layout_preview_with_sender,
                collision_policy = excluded.collision_policy,
                max_accepted_file_bytes = excluded.max_accepted_file_bytes,
                updated_at = excluded.updated_at",
        )
        .bind(contract_id.as_str())
        .bind(&clean_preset)
        .bind(&rr_json)
        .bind(if share_layout_preview_with_sender { 1i64 } else { 0i64 })
        .bind(effective_policy.as_str())
        .bind(effective_max_bytes.map(|b| b as i64))
        .bind(now.to_rfc3339())
        .execute(&self.pool)
        .await?;

        Ok(ContractLocalRoutingPolicyRecord {
            contract_id: contract_id.clone(),
            preset_id: clean_preset,
            routing_rule: routing_rule.clone(),
            share_layout_preview_with_sender,
            collision_policy: effective_policy,
            max_accepted_file_bytes: effective_max_bytes,
            updated_at: now,
        })
    }

    pub async fn get_contract_local_routing_policy(
        &self,
        contract_id: &ContractId,
    ) -> Result<Option<ContractLocalRoutingPolicyRecord>, CoreError> {
        let row = sqlx::query(
            "SELECT contract_id, preset_id, routing_rule_json, share_layout_preview_with_sender,
                    collision_policy, max_accepted_file_bytes, updated_at
             FROM contract_local_policies
             WHERE contract_id = ?",
        )
        .bind(contract_id.as_str())
        .fetch_optional(&self.pool)
        .await?;
        match row {
            Some(r) => {
                let rr: RoutingRule =
                    serde_json::from_str(&r.get::<String, _>("routing_rule_json")).map_err(
                        |e| {
                            CoreError::new(
                                ErrorCode::InternalFailure,
                                format!("Invalid local routing_rule_json: {e}"),
                            )
                        },
                    )?;
                let collision_policy = r
                    .try_get::<String, _>("collision_policy")
                    .ok()
                    .and_then(|s| CollisionPolicy::parse(&s).ok())
                    .unwrap_or_default();
                let max_accepted_file_bytes = r
                    .try_get::<Option<i64>, _>("max_accepted_file_bytes")
                    .unwrap_or(None)
                    .map(|b| b.max(0) as u64);
                Ok(Some(ContractLocalRoutingPolicyRecord {
                    contract_id: ContractId::new(r.get::<String, _>("contract_id"))?,
                    preset_id: r.get("preset_id"),
                    routing_rule: rr,
                    share_layout_preview_with_sender: r
                        .get::<i64, _>("share_layout_preview_with_sender")
                        != 0,
                    collision_policy,
                    max_accepted_file_bytes,
                    updated_at: parse_dt(&r.get::<String, _>("updated_at"))?,
                }))
            }
            None => Ok(None),
        }
    }
}

fn parse_contract_row(r: &sqlx::sqlite::SqliteRow) -> Result<ContractRecord, CoreError> {
    let sel_raw: String = r.get("selection_start_mode");
    let selection_start_mode: SelectionStartMode =
        serde_json::from_value(serde_json::Value::String(sel_raw))
            .unwrap_or(SelectionStartMode::IncludeExisting);
    let rename_raw: String = r.get("rename_policy");
    let rename_policy: RenameHandlingPolicy =
        serde_json::from_value(serde_json::Value::String(rename_raw))
            .unwrap_or(RenameHandlingPolicy::RenameExisting);
    let exts_raw: String = r.get("include_extensions_json");
    let include_extensions: Vec<String> = serde_json::from_str(&exts_raw).unwrap_or_default();
    let max_file_bytes = r
        .get::<Option<i64>, _>("max_file_bytes")
        .map(|b| b.max(0) as u64);
    let expires_at: Option<String> = r.get("expires_at");
    let src_app: Option<String> = r.get("source_approved_at");
    let tgt_app: Option<String> = r.get("target_approved_at");

    Ok(ContractRecord {
        contract_id: ContractId::new(r.get::<String, _>("contract_id"))?,
        protocol_version: r.get::<i64, _>("protocol_version").max(1) as u32,
        source_device_id: DeviceId::new(r.get::<String, _>("source_device_id"))?,
        target_device_id: DeviceId::new(r.get::<String, _>("target_device_id"))?,
        label: r.get("label"),
        selection_start_mode,
        rename_policy,
        include_extensions,
        max_file_bytes,
        expires_at: expires_at.as_deref().map(parse_dt).transpose()?,
        state: ContractState::parse(&r.get::<String, _>("state"))?,
        source_approved_at: src_app.as_deref().map(parse_dt).transpose()?,
        target_approved_at: tgt_app.as_deref().map(parse_dt).transpose()?,
        activated_at_seq_no: r.get("activated_at_seq_no"),
        shared_layout_preview: r.get("shared_layout_preview"),
        updated_at: parse_dt(&r.get::<String, _>("updated_at"))?,
        local_alias: r.try_get::<Option<String>, _>("local_alias").unwrap_or(None),
        one_time: r.try_get::<i64, _>("one_time").unwrap_or(0) != 0,
        one_time_file_count: r
            .try_get::<Option<i64>, _>("one_time_file_count")
            .unwrap_or(None)
            .map(|n| n.max(0) as u64),
        one_time_total_bytes: r
            .try_get::<Option<i64>, _>("one_time_total_bytes")
            .unwrap_or(None)
            .map(|n| n.max(0) as u64),
    })
}

fn parse_contract_tombstone_row(
    r: &sqlx::sqlite::SqliteRow,
) -> Result<ContractTombstoneRecord, CoreError> {
    Ok(ContractTombstoneRecord {
        contract_id: ContractId::new(r.get::<String, _>("contract_id"))?,
        source_device_id: DeviceId::new(r.get::<String, _>("source_device_id"))?,
        target_device_id: DeviceId::new(r.get::<String, _>("target_device_id"))?,
        terminal_state: ContractState::parse(&r.get::<String, _>("terminal_state"))?,
        recorded_at: parse_dt(&r.get::<String, _>("recorded_at"))?,
    })
}
