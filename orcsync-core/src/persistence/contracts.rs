use super::{
    parse_dt, ContractLocalRoutingPolicyRecord, ContractTombstoneRecord, PersistenceStore,
    StoredContractRevision,
};
use crate::domain::{
    CollectionId, ContentDigest, ContractId, ContractState, CoreError, DeviceId, ErrorCode,
    MappingId,
};
use crate::routing::{validate_routing_rule, RoutingRule};
use chrono::Utc;
use sqlx::Row;

impl PersistenceStore {
    pub async fn upsert_contract_revision(
        &self,
        rev: &StoredContractRevision,
    ) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        sqlx::query(
            "INSERT INTO contract_revisions (
                contract_id, revision, source_device_id, target_device_id, document_json,
                document_digest, state, source_approved_at, target_approved_at,
                source_confirmed_at, activated_at_seq_no, updated_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(contract_id, revision) DO UPDATE SET
                document_json = excluded.document_json,
                document_digest = excluded.document_digest,
                state = excluded.state,
                source_approved_at = excluded.source_approved_at,
                target_approved_at = excluded.target_approved_at,
                source_confirmed_at = excluded.source_confirmed_at,
                activated_at_seq_no = excluded.activated_at_seq_no,
                updated_at = excluded.updated_at",
        )
        .bind(rev.contract_id.as_str())
        .bind(rev.revision as i64)
        .bind(rev.source_device_id.as_str())
        .bind(rev.target_device_id.as_str())
        .bind(&rev.document_json)
        .bind(rev.document_digest.to_prefixed_string())
        .bind(rev.state.as_str())
        .bind(rev.source_approved_at.map(|d| d.to_rfc3339()))
        .bind(rev.target_approved_at.map(|d| d.to_rfc3339()))
        .bind(rev.source_confirmed_at.map(|d| d.to_rfc3339()))
        .bind(rev.activated_at_seq_no)
        .bind(rev.updated_at.to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn get_contract_revision(
        &self,
        contract_id: &ContractId,
        revision: u64,
    ) -> Result<Option<StoredContractRevision>, CoreError> {
        let row = sqlx::query(
            "SELECT cr.*, ca.local_alias AS local_alias
             FROM contract_revisions cr
             LEFT JOIN contract_aliases ca ON ca.contract_id = cr.contract_id
             WHERE cr.contract_id = ? AND cr.revision = ?",
        )
        .bind(contract_id.as_str())
        .bind(revision as i64)
        .fetch_optional(&self.pool)
        .await?;
        match row {
            Some(r) => Ok(Some(parse_contract_revision_row(&r)?)),
            None => Ok(None),
        }
    }

    pub async fn get_latest_contract_revision(
        &self,
        contract_id: &ContractId,
    ) -> Result<Option<StoredContractRevision>, CoreError> {
        let row = sqlx::query(
            "SELECT cr.*, ca.local_alias AS local_alias
             FROM contract_revisions cr
             LEFT JOIN contract_aliases ca ON ca.contract_id = cr.contract_id
             WHERE cr.contract_id = ?
             ORDER BY cr.revision DESC
             LIMIT 1",
        )
        .bind(contract_id.as_str())
        .fetch_optional(&self.pool)
        .await?;
        match row {
            Some(r) => Ok(Some(parse_contract_revision_row(&r)?)),
            None => Ok(None),
        }
    }

    pub async fn list_contract_revisions(
        &self,
        contract_id: &ContractId,
    ) -> Result<Vec<StoredContractRevision>, CoreError> {
        let rows = sqlx::query(
            "SELECT cr.*, ca.local_alias AS local_alias
             FROM contract_revisions cr
             LEFT JOIN contract_aliases ca ON ca.contract_id = cr.contract_id
             WHERE cr.contract_id = ?
             ORDER BY cr.revision ASC",
        )
        .bind(contract_id.as_str())
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(parse_contract_revision_row).collect()
    }

    pub async fn list_all_active_contracts(&self) -> Result<Vec<StoredContractRevision>, CoreError> {
        let rows = sqlx::query(
            "SELECT cr.*, ca.local_alias AS local_alias
             FROM contract_revisions cr
             LEFT JOIN contract_aliases ca ON ca.contract_id = cr.contract_id
             WHERE cr.state = 'active'
             ORDER BY cr.contract_id ASC, cr.revision DESC",
        )
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(parse_contract_revision_row).collect()
    }

    pub async fn list_all_contract_revisions(&self) -> Result<Vec<StoredContractRevision>, CoreError> {
        let rows = sqlx::query(
            "SELECT cr.*, ca.local_alias AS local_alias
             FROM contract_revisions cr
             LEFT JOIN contract_aliases ca ON ca.contract_id = cr.contract_id
             ORDER BY COALESCE(cr.source_approved_at, cr.target_approved_at, cr.source_confirmed_at, cr.updated_at) DESC,
                      cr.contract_id ASC,
                      cr.revision DESC",
        )
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(parse_contract_revision_row).collect()
    }

    pub async fn list_contract_revisions_for_peer(
        &self,
        peer_device_id: &DeviceId,
    ) -> Result<Vec<StoredContractRevision>, CoreError> {
        let rows = sqlx::query(
            "SELECT cr.*, ca.local_alias AS local_alias
             FROM contract_revisions cr
             LEFT JOIN contract_aliases ca ON ca.contract_id = cr.contract_id
             WHERE cr.source_device_id = ? OR cr.target_device_id = ?
             ORDER BY cr.contract_id ASC, cr.revision DESC",
        )
        .bind(peer_device_id.as_str())
        .bind(peer_device_id.as_str())
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(parse_contract_revision_row).collect()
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
        revision: u64,
    ) -> Result<Option<ContractTombstoneRecord>, CoreError> {
        let row = sqlx::query(
            "SELECT * FROM contract_tombstones WHERE contract_id = ? AND revision = ?",
        )
        .bind(contract_id.as_str())
        .bind(revision as i64)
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
            "SELECT * FROM contract_tombstones WHERE source_device_id = ? OR target_device_id = ? ORDER BY contract_id ASC, revision DESC",
        )
        .bind(peer_device_id.as_str())
        .bind(peer_device_id.as_str())
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(parse_contract_tombstone_row).collect()
    }

    /// Permanently deletes a locally disabled (`revoked` or `rejected`) contract revision from this
    /// device while recording a lightweight tombstone for peer reconciliation and preserving all
    /// committed `archive_entries`. Returns `(mapping_id, staging_id)` pairs for any removed
    /// uncommitted staging rows so the caller can clean up `.part` files on disk.
    pub async fn delete_contract_revision_with_tombstone(
        &self,
        rev: &StoredContractRevision,
    ) -> Result<Vec<(MappingId, String)>, CoreError> {
        let _guard = self.writer_lock.lock().await;
        let mut tx = self.pool.begin().await?;

        sqlx::query(
            "INSERT INTO contract_tombstones (
                contract_id, revision, source_device_id, target_device_id,
                terminal_state, document_digest, recorded_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(contract_id, revision) DO UPDATE SET
                terminal_state = excluded.terminal_state,
                recorded_at = excluded.recorded_at",
        )
        .bind(rev.contract_id.as_str())
        .bind(rev.revision as i64)
        .bind(rev.source_device_id.as_str())
        .bind(rev.target_device_id.as_str())
        .bind(rev.state.as_str())
        .bind(rev.document_digest.to_prefixed_string())
        .bind(Utc::now().to_rfc3339())
        .execute(&mut *tx)
        .await?;

        let staging_rows = sqlx::query(
            "SELECT mapping_id, staging_id FROM target_staging_publications WHERE contract_id = ? AND contract_revision = ? AND publication_state != 'committed'",
        )
        .bind(rev.contract_id.as_str())
        .bind(rev.revision as i64)
        .fetch_all(&mut *tx)
        .await?;

        let mut removed_stagings = Vec::with_capacity(staging_rows.len());
        for r in staging_rows {
            let mapping_id = MappingId::new(r.get::<String, _>("mapping_id"))?;
            let staging_id: String = r.get("staging_id");
            removed_stagings.push((mapping_id, staging_id));
        }

        sqlx::query(
            "DELETE FROM target_staging_publications WHERE contract_id = ? AND contract_revision = ? AND publication_state != 'committed'",
        )
        .bind(rev.contract_id.as_str())
        .bind(rev.revision as i64)
        .execute(&mut *tx)
        .await?;

        sqlx::query("DELETE FROM deliveries WHERE contract_id = ? AND contract_revision = ?")
            .bind(rev.contract_id.as_str())
            .bind(rev.revision as i64)
            .execute(&mut *tx)
            .await?;

        sqlx::query(
            "DELETE FROM contract_activation_baselines WHERE contract_id = ? AND contract_revision = ?",
        )
        .bind(rev.contract_id.as_str())
        .bind(rev.revision as i64)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "DELETE FROM contract_activation_baseline_state WHERE contract_id = ? AND contract_revision = ?",
        )
        .bind(rev.contract_id.as_str())
        .bind(rev.revision as i64)
        .execute(&mut *tx)
        .await?;

        sqlx::query("DELETE FROM contract_revisions WHERE contract_id = ? AND revision = ?")
            .bind(rev.contract_id.as_str())
            .bind(rev.revision as i64)
            .execute(&mut *tx)
            .await?;

        let remaining_row =
            sqlx::query("SELECT COUNT(*) AS cnt FROM contract_revisions WHERE contract_id = ?")
                .bind(rev.contract_id.as_str())
                .fetch_one(&mut *tx)
                .await?;
        let remaining: i64 = remaining_row.get("cnt");
        if remaining == 0 {
            sqlx::query("DELETE FROM contract_local_bindings WHERE contract_id = ?")
                .bind(rev.contract_id.as_str())
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM contract_local_routing_policies WHERE contract_id = ?")
                .bind(rev.contract_id.as_str())
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM contract_aliases WHERE contract_id = ?")
                .bind(rev.contract_id.as_str())
                .execute(&mut *tx)
                .await?;
        }

        tx.commit().await?;
        Ok(removed_stagings)
    }

    pub async fn bind_contract_mapping_local(
        &self,
        contract_id: &ContractId,
        mapping_id: &MappingId,
        source_collection_id: Option<&CollectionId>,
        target_endpoint_id: Option<&str>,
    ) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        sqlx::query(
            "INSERT INTO contract_local_bindings (contract_id, mapping_id, source_collection_id, target_endpoint_id, updated_at)
             VALUES (?, ?, ?, ?, ?)
             ON CONFLICT(contract_id, mapping_id) DO UPDATE SET
                source_collection_id = COALESCE(excluded.source_collection_id, contract_local_bindings.source_collection_id),
                target_endpoint_id = COALESCE(excluded.target_endpoint_id, contract_local_bindings.target_endpoint_id),
                updated_at = excluded.updated_at",
        )
        .bind(contract_id.as_str())
        .bind(mapping_id.as_str())
        .bind(source_collection_id.map(CollectionId::as_str))
        .bind(target_endpoint_id)
        .bind(Utc::now().to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn get_contract_mapping_binding(
        &self,
        contract_id: &ContractId,
        mapping_id: &MappingId,
    ) -> Result<Option<(Option<CollectionId>, Option<String>)>, CoreError> {
        let row = sqlx::query(
            "SELECT source_collection_id, target_endpoint_id FROM contract_local_bindings WHERE contract_id = ? AND mapping_id = ?",
        )
        .bind(contract_id.as_str())
        .bind(mapping_id.as_str())
        .fetch_optional(&self.pool)
        .await?;
        match row {
            Some(r) => {
                let col_opt: Option<String> = r.get("source_collection_id");
                let col_id = match col_opt {
                    Some(s) => Some(CollectionId::new(s)?),
                    None => None,
                };
                let target_ep: Option<String> = r.get("target_endpoint_id");
                Ok(Some((col_id, target_ep)))
            }
            None => Ok(None),
        }
    }

    pub async fn list_contract_local_bindings(
        &self,
        contract_id: &ContractId,
    ) -> Result<Vec<(MappingId, Option<CollectionId>, Option<String>)>, CoreError> {
        let rows = sqlx::query(
            "SELECT mapping_id, source_collection_id, target_endpoint_id FROM contract_local_bindings WHERE contract_id = ? ORDER BY mapping_id ASC",
        )
        .bind(contract_id.as_str())
        .fetch_all(&self.pool)
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let map_id_str: String = r.get("mapping_id");
            let map_id = MappingId::new(map_id_str)?;
            let col_opt: Option<String> = r.get("source_collection_id");
            let col_id = match col_opt {
                Some(s) => Some(CollectionId::new(s)?),
                None => None,
            };
            let target_ep: Option<String> = r.get("target_endpoint_id");
            out.push((map_id, col_id, target_ep));
        }
        Ok(out)
    }

    pub async fn list_distinct_target_endpoints(&self) -> Result<Vec<String>, CoreError> {
        let rows = sqlx::query(
            "SELECT DISTINCT target_endpoint_id FROM contract_local_bindings WHERE target_endpoint_id IS NOT NULL AND target_endpoint_id != ''",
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
            "UPDATE contract_local_bindings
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
        mapping_id: &MappingId,
        preset_id: Option<&str>,
        routing_rule: &RoutingRule,
        share_layout_preview_with_sender: bool,
    ) -> Result<ContractLocalRoutingPolicyRecord, CoreError> {
        self.upsert_contract_local_routing_policy_with_collision(
            contract_id,
            mapping_id,
            preset_id,
            routing_rule,
            share_layout_preview_with_sender,
            None,
        )
        .await
    }

    pub async fn upsert_contract_local_routing_policy_with_collision(
        &self,
        contract_id: &ContractId,
        mapping_id: &MappingId,
        preset_id: Option<&str>,
        routing_rule: &RoutingRule,
        share_layout_preview_with_sender: bool,
        collision_policy: Option<crate::domain::CollisionPolicy>,
    ) -> Result<ContractLocalRoutingPolicyRecord, CoreError> {
        validate_routing_rule(routing_rule)?;
        let now = Utc::now();
        let rr_json = serde_json::to_string(routing_rule).map_err(|e| {
            CoreError::new(ErrorCode::InternalFailure, format!("Serialize routing rule: {e}"))
        })?;
        let clean_preset = preset_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from);

        let _guard = self.writer_lock.lock().await;
        let effective_policy = if let Some(cp) = collision_policy {
            cp
        } else {
            let existing: Option<String> = sqlx::query(
                "SELECT collision_policy FROM contract_local_routing_policies
                 WHERE contract_id = ? AND mapping_id = ?",
            )
            .bind(contract_id.as_str())
            .bind(mapping_id.as_str())
            .fetch_optional(&self.pool)
            .await?
            .and_then(|r| r.try_get::<String, _>("collision_policy").ok());
            match existing {
                Some(raw) => crate::domain::CollisionPolicy::parse(&raw).unwrap_or_default(),
                None => crate::domain::CollisionPolicy::default(),
            }
        };

        sqlx::query(
            "INSERT INTO contract_local_routing_policies (
                contract_id, mapping_id, preset_id, routing_rule_json, share_layout_preview_with_sender, collision_policy, updated_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(contract_id, mapping_id) DO UPDATE SET
                preset_id = excluded.preset_id,
                routing_rule_json = excluded.routing_rule_json,
                share_layout_preview_with_sender = excluded.share_layout_preview_with_sender,
                collision_policy = excluded.collision_policy,
                updated_at = excluded.updated_at",
        )
        .bind(contract_id.as_str())
        .bind(mapping_id.as_str())
        .bind(&clean_preset)
        .bind(&rr_json)
        .bind(if share_layout_preview_with_sender { 1i64 } else { 0i64 })
        .bind(effective_policy.as_str())
        .bind(now.to_rfc3339())
        .execute(&self.pool)
        .await?;

        Ok(ContractLocalRoutingPolicyRecord {
            contract_id: contract_id.clone(),
            mapping_id: mapping_id.clone(),
            preset_id: clean_preset,
            routing_rule: routing_rule.clone(),
            share_layout_preview_with_sender,
            collision_policy: effective_policy,
            updated_at: now,
        })
    }

    pub async fn get_contract_local_routing_policy(
        &self,
        contract_id: &ContractId,
        mapping_id: &MappingId,
    ) -> Result<Option<ContractLocalRoutingPolicyRecord>, CoreError> {
        let row = sqlx::query(
            "SELECT contract_id, mapping_id, preset_id, routing_rule_json, share_layout_preview_with_sender, collision_policy, updated_at
             FROM contract_local_routing_policies
             WHERE contract_id = ? AND mapping_id = ?",
        )
        .bind(contract_id.as_str())
        .bind(mapping_id.as_str())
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
                    .and_then(|s| crate::domain::CollisionPolicy::parse(&s).ok())
                    .unwrap_or_default();
                Ok(Some(ContractLocalRoutingPolicyRecord {
                    contract_id: ContractId::new(r.get::<String, _>("contract_id"))?,
                    mapping_id: MappingId::new(r.get::<String, _>("mapping_id"))?,
                    preset_id: r.get("preset_id"),
                    routing_rule: rr,
                    share_layout_preview_with_sender: r
                        .get::<i64, _>("share_layout_preview_with_sender")
                        != 0,
                    collision_policy,
                    updated_at: parse_dt(&r.get::<String, _>("updated_at"))?,
                }))
            }
            None => Ok(None),
        }
    }

    pub async fn list_contract_local_routing_policies(
        &self,
        contract_id: &ContractId,
    ) -> Result<Vec<ContractLocalRoutingPolicyRecord>, CoreError> {
        let rows = sqlx::query(
            "SELECT contract_id, mapping_id, preset_id, routing_rule_json, share_layout_preview_with_sender, collision_policy, updated_at
             FROM contract_local_routing_policies
             WHERE contract_id = ?",
        )
        .bind(contract_id.as_str())
        .fetch_all(&self.pool)
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let rr: RoutingRule =
                serde_json::from_str(&r.get::<String, _>("routing_rule_json")).map_err(|e| {
                    CoreError::new(
                        ErrorCode::InternalFailure,
                        format!("Invalid local routing_rule_json: {e}"),
                    )
                })?;
            let collision_policy = r
                .try_get::<String, _>("collision_policy")
                .ok()
                .and_then(|s| crate::domain::CollisionPolicy::parse(&s).ok())
                .unwrap_or_default();
            out.push(ContractLocalRoutingPolicyRecord {
                contract_id: ContractId::new(r.get::<String, _>("contract_id"))?,
                mapping_id: MappingId::new(r.get::<String, _>("mapping_id"))?,
                preset_id: r.get("preset_id"),
                routing_rule: rr,
                share_layout_preview_with_sender: r
                    .get::<i64, _>("share_layout_preview_with_sender")
                    != 0,
                collision_policy,
                updated_at: parse_dt(&r.get::<String, _>("updated_at"))?,
            });
        }
        Ok(out)
    }

}

fn parse_contract_revision_row(
    r: &sqlx::sqlite::SqliteRow,
) -> Result<StoredContractRevision, CoreError> {
    let src_app: Option<String> = r.get("source_approved_at");
    let tgt_app: Option<String> = r.get("target_approved_at");
    let src_cnf: Option<String> = r.get("source_confirmed_at");
    Ok(StoredContractRevision {
        contract_id: ContractId::new(r.get::<String, _>("contract_id"))?,
        revision: r.get::<i64, _>("revision") as u64,
        source_device_id: DeviceId::new(r.get::<String, _>("source_device_id"))?,
        target_device_id: DeviceId::new(r.get::<String, _>("target_device_id"))?,
        document_json: r.get("document_json"),
        document_digest: ContentDigest::parse_prefixed(&r.get::<String, _>("document_digest"))?,
        state: ContractState::parse(&r.get::<String, _>("state"))?,
        source_approved_at: src_app.as_deref().map(parse_dt).transpose()?,
        target_approved_at: tgt_app.as_deref().map(parse_dt).transpose()?,
        source_confirmed_at: src_cnf.as_deref().map(parse_dt).transpose()?,
        activated_at_seq_no: r.get("activated_at_seq_no"),
        updated_at: parse_dt(&r.get::<String, _>("updated_at"))?,
        local_alias: r.try_get::<Option<String>, _>("local_alias").unwrap_or(None),
    })
}

fn parse_contract_tombstone_row(
    r: &sqlx::sqlite::SqliteRow,
) -> Result<ContractTombstoneRecord, CoreError> {
    Ok(ContractTombstoneRecord {
        contract_id: ContractId::new(r.get::<String, _>("contract_id"))?,
        revision: r.get::<i64, _>("revision") as u64,
        source_device_id: DeviceId::new(r.get::<String, _>("source_device_id"))?,
        target_device_id: DeviceId::new(r.get::<String, _>("target_device_id"))?,
        terminal_state: ContractState::parse(&r.get::<String, _>("terminal_state"))?,
        document_digest: ContentDigest::parse_prefixed(&r.get::<String, _>("document_digest"))?,
        recorded_at: parse_dt(&r.get::<String, _>("recorded_at"))?,
    })
}
