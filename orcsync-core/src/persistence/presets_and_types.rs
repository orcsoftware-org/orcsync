use super::{
    default_file_type_mappings, default_organization_presets, parse_dt, FileTypeMappingRecord,
    OrganizationPresetRecord, PersistenceStore,
};
use crate::domain::{CoreError, ErrorCode};
use crate::routing::{validate_routing_rule, RoutingRule};
use chrono::Utc;
use sqlx::Row;

impl PersistenceStore {
    pub async fn list_file_type_mappings(&self) -> Result<Vec<FileTypeMappingRecord>, CoreError> {
        let rows = sqlx::query(
            "SELECT category_name, extensions_json, mime_types_json, is_system_fallback, sort_order, updated_at
             FROM file_type_mappings
             ORDER BY is_system_fallback ASC, sort_order ASC, category_name ASC",
        )
        .fetch_all(&self.pool)
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let exts: Vec<String> = serde_json::from_str(&r.get::<String, _>("extensions_json"))
                .unwrap_or_default();
            let mimes: Vec<String> = serde_json::from_str(&r.get::<String, _>("mime_types_json"))
                .unwrap_or_default();
            out.push(FileTypeMappingRecord {
                category_name: r.get("category_name"),
                extensions: exts,
                mime_types: mimes,
                is_system_fallback: r.get::<i64, _>("is_system_fallback") != 0,
                sort_order: r.get::<i64, _>("sort_order") as i32,
                updated_at: parse_dt(&r.get::<String, _>("updated_at"))?,
            });
        }
        Ok(out)
    }

    pub async fn upsert_file_type_mapping(
        &self,
        original_category_name: Option<&str>,
        category_name: &str,
        extensions: &[String],
        mime_types: &[String],
        sort_order: Option<i32>,
        reassign_conflicts: bool,
    ) -> Result<FileTypeMappingRecord, CoreError> {
        let clean_name = validate_category_name(category_name)?;
        let orig_trimmed = original_category_name
            .map(str::trim)
            .filter(|s| !s.is_empty());

        let _guard = self.writer_lock.lock().await;
        let existing = self.list_file_type_mappings().await?;

        let existing_source = orig_trimmed
            .and_then(|o| existing.iter().find(|r| r.category_name == o))
            .or_else(|| existing.iter().find(|r| r.category_name == clean_name))
            .cloned();

        // Prevent renaming onto a DIFFERENT existing category name
        if let Some(orig) = orig_trimmed {
            if orig != clean_name && existing.iter().any(|r| r.category_name == clean_name) {
                return Err(CoreError::new(
                    ErrorCode::Conflict,
                    format!("A file type named '{clean_name}' already exists"),
                ));
            }
        }

        let is_fallback = existing_source
            .as_ref()
            .map(|r| r.is_system_fallback)
            .unwrap_or(false);

        let (norm_exts, norm_mimes) = if is_fallback {
            (Vec::new(), Vec::new())
        } else {
            (
                normalize_extensions(extensions)?,
                normalize_mime_types(mime_types)?,
            )
        };

        // Check for extension or exact MIME conflicts in other categories
        let mut updated_others: Vec<FileTypeMappingRecord> = Vec::new();
        if !is_fallback {
            for mut other in existing.into_iter() {
                if other.category_name == clean_name
                    || orig_trimmed.map(|o| other.category_name == o).unwrap_or(false)
                    || other.is_system_fallback
                {
                    continue;
                }
                let ext_conflicts: Vec<String> = norm_exts
                    .iter()
                    .filter(|e| other.extensions.iter().any(|oe| oe == *e))
                    .cloned()
                    .collect();
                let mime_conflicts: Vec<String> = norm_mimes
                    .iter()
                    .filter(|m| other.mime_types.iter().any(|om| om == *m))
                    .cloned()
                    .collect();
                if !ext_conflicts.is_empty() || !mime_conflicts.is_empty() {
                    if !reassign_conflicts {
                        let item = ext_conflicts
                            .first()
                            .map(|e| format!(".{e}"))
                            .or_else(|| mime_conflicts.first().cloned())
                            .unwrap_or_default();
                        return Err(CoreError::new(
                            ErrorCode::Conflict,
                            format!(
                                "'{item}' is already assigned to file type '{}'",
                                other.category_name
                            ),
                        ));
                    }
                    other.extensions.retain(|e| !ext_conflicts.contains(e));
                    other.mime_types.retain(|m| !mime_conflicts.contains(m));
                    other.updated_at = Utc::now();
                    updated_others.push(other);
                }
            }
        }

        let mut tx = self.pool.begin().await?;
        for other in updated_others {
            sqlx::query(
                "UPDATE file_type_mappings SET extensions_json = ?, mime_types_json = ?, updated_at = ?
                 WHERE category_name = ?",
            )
            .bind(serde_json::to_string(&other.extensions).unwrap_or_else(|_| "[]".to_string()))
            .bind(serde_json::to_string(&other.mime_types).unwrap_or_else(|_| "[]".to_string()))
            .bind(other.updated_at.to_rfc3339())
            .bind(&other.category_name)
            .execute(&mut *tx)
            .await?;
        }

        let now = Utc::now();
        let effective_order = sort_order
            .or_else(|| existing_source.as_ref().map(|r| r.sort_order))
            .unwrap_or(50);

        if let Some(orig) = orig_trimmed {
            if orig != clean_name && existing_source.is_some() {
                sqlx::query(
                    "UPDATE file_type_mappings
                     SET category_name = ?, extensions_json = ?, mime_types_json = ?, sort_order = ?, updated_at = ?
                     WHERE category_name = ?",
                )
                .bind(&clean_name)
                .bind(serde_json::to_string(&norm_exts).unwrap_or_else(|_| "[]".to_string()))
                .bind(serde_json::to_string(&norm_mimes).unwrap_or_else(|_| "[]".to_string()))
                .bind(effective_order as i64)
                .bind(now.to_rfc3339())
                .bind(orig)
                .execute(&mut *tx)
                .await?;
                tx.commit().await?;
                return Ok(FileTypeMappingRecord {
                    category_name: clean_name,
                    extensions: norm_exts,
                    mime_types: norm_mimes,
                    is_system_fallback: is_fallback,
                    sort_order: effective_order,
                    updated_at: now,
                });
            }
        }

        sqlx::query(
            "INSERT INTO file_type_mappings (category_name, extensions_json, mime_types_json, is_system_fallback, sort_order, updated_at)
             VALUES (?, ?, ?, ?, ?, ?)
             ON CONFLICT(category_name) DO UPDATE SET
               extensions_json = excluded.extensions_json,
               mime_types_json = excluded.mime_types_json,
               sort_order = COALESCE(?, file_type_mappings.sort_order),
               updated_at = excluded.updated_at",
        )
        .bind(&clean_name)
        .bind(serde_json::to_string(&norm_exts).unwrap_or_else(|_| "[]".to_string()))
        .bind(serde_json::to_string(&norm_mimes).unwrap_or_else(|_| "[]".to_string()))
        .bind(if is_fallback { 1i64 } else { 0i64 })
        .bind(effective_order as i64)
        .bind(now.to_rfc3339())
        .bind(sort_order.map(|v| v as i64))
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;

        Ok(FileTypeMappingRecord {
            category_name: clean_name,
            extensions: norm_exts,
            mime_types: norm_mimes,
            is_system_fallback: is_fallback,
            sort_order: effective_order,
            updated_at: now,
        })
    }

    pub async fn delete_file_type_mapping(&self, category_name: &str) -> Result<(), CoreError> {
        let trimmed = category_name.trim();
        let _guard = self.writer_lock.lock().await;
        let row = sqlx::query(
            "SELECT is_system_fallback FROM file_type_mappings WHERE category_name = ?",
        )
        .bind(trimmed)
        .fetch_optional(&self.pool)
        .await?;
        let Some(r) = row else {
            return Err(CoreError::new(
                ErrorCode::NotFound,
                format!("File type '{trimmed}' not found"),
            ));
        };
        if r.get::<i64, _>("is_system_fallback") != 0 {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                "System fallback file type 'OTHER' cannot be deleted",
            ));
        }
        sqlx::query("DELETE FROM file_type_mappings WHERE category_name = ?")
            .bind(trimmed)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn restore_default_file_type_mappings(
        &self,
    ) -> Result<Vec<FileTypeMappingRecord>, CoreError> {
        let defaults = default_file_type_mappings();
        let _guard = self.writer_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        sqlx::query("DELETE FROM file_type_mappings").execute(&mut *tx).await?;
        for item in &defaults {
            sqlx::query(
                "INSERT INTO file_type_mappings (category_name, extensions_json, mime_types_json, is_system_fallback, sort_order, updated_at)
                 VALUES (?, ?, ?, ?, ?, ?)",
            )
            .bind(&item.category_name)
            .bind(serde_json::to_string(&item.extensions).unwrap_or_else(|_| "[]".to_string()))
            .bind(serde_json::to_string(&item.mime_types).unwrap_or_else(|_| "[]".to_string()))
            .bind(if item.is_system_fallback { 1i64 } else { 0i64 })
            .bind(item.sort_order as i64)
            .bind(item.updated_at.to_rfc3339())
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(defaults)
    }

    pub async fn list_organization_presets(
        &self,
    ) -> Result<Vec<OrganizationPresetRecord>, CoreError> {
        let rows = sqlx::query(
            "SELECT preset_id, name, subtitle, icon_key, default_destination_root, routing_rule_json, max_accepted_file_bytes, sort_order, created_at, updated_at
             FROM organization_presets
             ORDER BY sort_order ASC, name ASC",
        )
        .fetch_all(&self.pool)
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let rr: RoutingRule = serde_json::from_str(&r.get::<String, _>("routing_rule_json"))
                .map_err(|e| {
                    CoreError::new(
                        ErrorCode::InternalFailure,
                        format!("Invalid preset routing_rule_json: {e}"),
                    )
                })?;
            out.push(OrganizationPresetRecord {
                preset_id: r.get("preset_id"),
                name: r.get("name"),
                subtitle: r.get("subtitle"),
                icon_key: r.get("icon_key"),
                default_destination_root: r.get("default_destination_root"),
                routing_rule: rr,
                max_accepted_file_bytes: r
                    .get::<Option<i64>, _>("max_accepted_file_bytes")
                    .map(|v| v.max(0) as u64),
                sort_order: r.get::<i64, _>("sort_order") as i32,
                created_at: parse_dt(&r.get::<String, _>("created_at"))?,
                updated_at: parse_dt(&r.get::<String, _>("updated_at"))?,
            });
        }
        Ok(out)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn upsert_organization_preset(
        &self,
        preset_id: Option<&str>,
        name: &str,
        subtitle: &str,
        icon_key: &str,
        default_destination_root: Option<&str>,
        routing_rule: &RoutingRule,
        max_accepted_file_bytes: Option<u64>,
        sort_order: Option<i32>,
    ) -> Result<OrganizationPresetRecord, CoreError> {
        let clean_name = name.trim();
        if clean_name.is_empty() || clean_name.len() > 64 {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                "Preset name must be 1..64 characters",
            ));
        }
        validate_routing_rule(routing_rule)?;
        let clean_icon = icon_key.trim();
        let icon = if clean_icon.is_empty() {
            "folder_copy"
        } else {
            clean_icon
        };
        let clean_sub = subtitle.trim();
        let clean_root = default_destination_root
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from);

        let id = preset_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .unwrap_or_else(|| format!("preset_{}", uuid::Uuid::new_v4().simple()));
        let now = Utc::now();
        let rr_json = serde_json::to_string(routing_rule).map_err(|e| {
            CoreError::new(ErrorCode::InternalFailure, format!("Serialize preset rule: {e}"))
        })?;
        let effective_order = sort_order.unwrap_or(50);

        let _guard = self.writer_lock.lock().await;
        sqlx::query(
            "INSERT INTO organization_presets (
                preset_id, name, subtitle, icon_key, default_destination_root, routing_rule_json, max_accepted_file_bytes, sort_order, created_at, updated_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(preset_id) DO UPDATE SET
                name = excluded.name,
                subtitle = excluded.subtitle,
                icon_key = excluded.icon_key,
                default_destination_root = excluded.default_destination_root,
                routing_rule_json = excluded.routing_rule_json,
                max_accepted_file_bytes = excluded.max_accepted_file_bytes,
                sort_order = COALESCE(?, organization_presets.sort_order),
                updated_at = excluded.updated_at",
        )
        .bind(&id)
        .bind(clean_name)
        .bind(clean_sub)
        .bind(icon)
        .bind(&clean_root)
        .bind(&rr_json)
        .bind(max_accepted_file_bytes.map(|v| v as i64))
        .bind(effective_order as i64)
        .bind(now.to_rfc3339())
        .bind(now.to_rfc3339())
        .bind(sort_order.map(|v| v as i64))
        .execute(&self.pool)
        .await?;

        Ok(OrganizationPresetRecord {
            preset_id: id,
            name: clean_name.to_string(),
            subtitle: clean_sub.to_string(),
            icon_key: icon.to_string(),
            default_destination_root: clean_root,
            routing_rule: routing_rule.clone(),
            max_accepted_file_bytes,
            sort_order: effective_order,
            created_at: now,
            updated_at: now,
        })
    }

    pub async fn delete_organization_preset(&self, preset_id: &str) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        let res = sqlx::query("DELETE FROM organization_presets WHERE preset_id = ?")
            .bind(preset_id.trim())
            .execute(&self.pool)
            .await?;
        if res.rows_affected() == 0 {
            return Err(CoreError::new(
                ErrorCode::NotFound,
                format!("Organization preset '{preset_id}' not found"),
            ));
        }
        Ok(())
    }

    pub async fn restore_default_organization_presets(
        &self,
    ) -> Result<Vec<OrganizationPresetRecord>, CoreError> {
        let defaults = default_organization_presets();
        let _guard = self.writer_lock.lock().await;
        let mut tx = self.pool.begin().await?;
        sqlx::query("DELETE FROM organization_presets")
            .execute(&mut *tx)
            .await?;
        for item in &defaults {
            let rr_json = serde_json::to_string(&item.routing_rule).unwrap_or_default();
            sqlx::query(
                "INSERT INTO organization_presets (
                    preset_id, name, subtitle, icon_key, default_destination_root, routing_rule_json, max_accepted_file_bytes, sort_order, created_at, updated_at
                 ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&item.preset_id)
            .bind(&item.name)
            .bind(&item.subtitle)
            .bind(&item.icon_key)
            .bind(&item.default_destination_root)
            .bind(&rr_json)
            .bind(item.max_accepted_file_bytes.map(|v| v as i64))
            .bind(item.sort_order as i64)
            .bind(item.created_at.to_rfc3339())
            .bind(item.updated_at.to_rfc3339())
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(defaults)
    }
}

fn validate_category_name(raw: &str) -> Result<String, CoreError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 32 {
        return Err(CoreError::new(
            ErrorCode::ValidationError,
            "File type name must be 1..32 characters",
        ));
    }
    if trimmed == "." || trimmed == ".." || trimmed.contains('/') || trimmed.contains('\\') {
        return Err(CoreError::new(
            ErrorCode::ValidationError,
            "File type name cannot contain path separators or traversal tokens",
        ));
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == ' ')
    {
        return Err(CoreError::new(
            ErrorCode::ValidationError,
            "File type name may contain only letters, digits, spaces, '_' and '-'",
        ));
    }
    Ok(trimmed.to_string())
}

fn normalize_extensions(raw: &[String]) -> Result<Vec<String>, CoreError> {
    let mut set = std::collections::BTreeSet::new();
    for item in raw {
        let cleaned = item.trim().trim_start_matches('.').to_ascii_lowercase();
        if cleaned.is_empty() {
            continue;
        }
        if cleaned.len() > 24
            || !cleaned
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '-' || c == '_')
        {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                format!("Invalid file extension: '{item}'"),
            ));
        }
        set.insert(cleaned);
    }
    Ok(set.into_iter().collect())
}

fn normalize_mime_types(raw: &[String]) -> Result<Vec<String>, CoreError> {
    let mut set = std::collections::BTreeSet::new();
    for item in raw {
        let cleaned = item.trim().to_ascii_lowercase();
        if cleaned.is_empty() {
            continue;
        }
        let Some((major, minor)) = cleaned.split_once('/') else {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                format!("Invalid MIME type (expected 'type/subtype' or 'type/*'): '{item}'"),
            ));
        };
        if major.is_empty() || minor.is_empty() || minor.contains('/') {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                format!("Invalid MIME type: '{item}'"),
            ));
        }
        set.insert(cleaned);
    }
    Ok(set.into_iter().collect())
}
