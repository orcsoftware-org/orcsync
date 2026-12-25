mod backup;
mod contracts;
mod feed;
mod migration_jobs;
mod migrations;
mod observation;
mod peers;
mod presets_and_types;
mod records;
mod refresh;
mod transfers_archive;

pub use backup::*;
pub use feed::{NewSyncFeedEvent, DEFAULT_SYNC_FEED_RETENTION};
pub use migrations::{MigrationStep, MIGRATIONS};
pub use records::*;

use crate::domain::{ContentDigest, CoreError, ErrorCode, TokenId};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::{Row, SqlitePool};
use std::path::Path;
use std::str::FromStr;
use std::sync::Arc;
use tokio::sync::Mutex;

/// SQLite persistence store with serialized write coordinator and explicit migrations (Section 15).
#[derive(Clone)]
pub struct PersistenceStore {
    pool: SqlitePool,
    writer_lock: Arc<Mutex<()>>,
}

impl PersistenceStore {
    /// Opens a file-backed SQLite database in WAL + NORMAL synchronous mode and applies verified migrations.
    pub async fn open(db_path: &Path) -> Result<Self, CoreError> {
        if let Some(parent) = db_path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let db_url = format!("sqlite://{}?mode=rwc", db_path.display());
        let opts = SqliteConnectOptions::from_str(&db_url)
            .map_err(|e| CoreError::new(ErrorCode::InternalFailure, format!("Invalid DB URL: {e}")))?
            .create_if_missing(true)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .busy_timeout(std::time::Duration::from_secs(5));

        let pool = SqlitePoolOptions::new()
            .max_connections(4)
            .connect_with(opts)
            .await?;

        let store = Self {
            pool,
            writer_lock: Arc::new(Mutex::new(())),
        };
        store.run_migrations().await?;
        Ok(store)
    }

    /// Opens an in-memory SQLite database for isolated unit testing.
    pub async fn open_in_memory() -> Result<Self, CoreError> {
        let opts = SqliteConnectOptions::from_str("sqlite::memory:")
            .map_err(|e| CoreError::new(ErrorCode::InternalFailure, format!("Invalid DB URL: {e}")))?
            .foreign_keys(true)
            .synchronous(SqliteSynchronous::Normal);

        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await?;

        let store = Self {
            pool,
            writer_lock: Arc::new(Mutex::new(())),
        };
        store.run_migrations().await?;
        Ok(store)
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    /// Best-effort passive WAL checkpoint used on clean daemon/FFI shutdown so
    /// uncheckpointed frames are flushed into the main database file without
    /// blocking concurrent readers.
    pub async fn checkpoint_wal_passive(&self) {
        let _guard = self.writer_lock.lock().await;
        let _ = sqlx::query("PRAGMA wal_checkpoint(PASSIVE)")
            .execute(&self.pool)
            .await;
    }

    pub async fn set_node_setting<T: Serialize>(
        &self,
        key: &str,
        value: &T,
    ) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        let json = serde_json::to_string(value).map_err(|e| {
            CoreError::new(ErrorCode::ValidationError, format!("Serialization failed: {e}"))
        })?;
        sqlx::query(
            "INSERT INTO node_settings (key, value_json, updated_at) VALUES (?, ?, ?)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
        )
        .bind(key)
        .bind(json)
        .bind(Utc::now().to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn get_node_setting<T: for<'de> Deserialize<'de>>(
        &self,
        key: &str,
    ) -> Result<Option<T>, CoreError> {
        let row = sqlx::query("SELECT value_json FROM node_settings WHERE key = ?")
            .bind(key)
            .fetch_optional(&self.pool)
            .await?;
        match row {
            Some(r) => {
                let raw: String = r.get("value_json");
                let parsed = serde_json::from_str(&raw).map_err(|e| {
                    CoreError::new(
                        ErrorCode::InternalFailure,
                        format!("Invalid node setting JSON: {e}"),
                    )
                })?;
                Ok(Some(parsed))
            }
            None => Ok(None),
        }
    }

    /// Management token registration storing only the BLAKE3 verification hash (Section 10).
    pub async fn insert_management_token(
        &self,
        token_id: &TokenId,
        label: &str,
        raw_secret_token: &str,
        scopes: &[String],
    ) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        let verifier = ContentDigest::blake3_from_bytes(raw_secret_token.as_bytes()).value;
        let scopes_json = serde_json::to_string(scopes).unwrap_or_else(|_| "[]".to_string());
        sqlx::query(
            "INSERT INTO management_tokens (token_id, label, verifier_hash_blake3, scopes_json, created_at, revoked)
             VALUES (?, ?, ?, ?, ?, 0)",
        )
        .bind(token_id.as_str())
        .bind(label)
        .bind(verifier)
        .bind(scopes_json)
        .bind(Utc::now().to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn verify_management_token(
        &self,
        raw_secret_token: &str,
        required_scope: &str,
    ) -> Result<TokenId, CoreError> {
        let (token_id, _) = self
            .verify_management_token_with_scopes(raw_secret_token, required_scope)
            .await?;
        Ok(token_id)
    }

    pub async fn verify_management_token_with_scopes(
        &self,
        raw_secret_token: &str,
        required_scope: &str,
    ) -> Result<(TokenId, Vec<String>), CoreError> {
        let verifier = ContentDigest::blake3_from_bytes(raw_secret_token.as_bytes()).value;
        let row = sqlx::query(
            "SELECT token_id, scopes_json, revoked FROM management_tokens WHERE verifier_hash_blake3 = ?",
        )
        .bind(verifier)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| CoreError::new(ErrorCode::Unauthorized, "Invalid management token"))?;

        let revoked: i64 = row.get("revoked");
        if revoked != 0 {
            return Err(CoreError::new(
                ErrorCode::Unauthorized,
                "Management token has been revoked",
            ));
        }
        let scopes_raw: String = row.get("scopes_json");
        let scopes: Vec<String> = serde_json::from_str(&scopes_raw).unwrap_or_default();
        if !scopes.iter().any(|s| s == "*" || s == required_scope) {
            return Err(CoreError::new(
                ErrorCode::Unauthorized,
                format!("Management token lacks required scope '{required_scope}'"),
            ));
        }
        let id_str: String = row.get("token_id");
        Ok((TokenId::new(id_str)?, scopes))
    }

    pub async fn revoke_management_token(&self, token_id: &TokenId) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        sqlx::query("UPDATE management_tokens SET revoked = 1 WHERE token_id = ?")
            .bind(token_id.as_str())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn append_audit_event(
        &self,
        category: &str,
        action: &str,
        actor: &str,
        details: &serde_json::Value,
    ) -> Result<i64, CoreError> {
        let _guard = self.writer_lock.lock().await;
        let event_id = crate::domain::AuditEventId::generate();
        let details_json = serde_json::to_string(details).unwrap_or_else(|_| "{}".to_string());
        let res = sqlx::query(
            "INSERT INTO audit_events (audit_event_id, category, action, actor, details_json, occurred_at)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(event_id.as_str())
        .bind(category)
        .bind(action)
        .bind(actor)
        .bind(details_json)
        .bind(Utc::now().to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(res.last_insert_rowid())
    }

    pub async fn list_audit_events(
        &self,
        after_seq_no: i64,
    ) -> Result<Vec<AuditEventRecord>, CoreError> {
        let rows = sqlx::query(
            "SELECT * FROM audit_events WHERE seq_no > ? ORDER BY seq_no ASC LIMIT 500",
        )
        .bind(after_seq_no)
        .fetch_all(&self.pool)
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(AuditEventRecord {
                seq_no: r.get("seq_no"),
                audit_event_id: r.get("audit_event_id"),
                category: r.get("category"),
                action: r.get("action"),
                actor: r.get("actor"),
                details_json: r.get("details_json"),
                occurred_at: parse_dt(&r.get::<String, _>("occurred_at"))?,
            });
        }
        Ok(out)
    }
}

pub(super) fn parse_dt(raw: &str) -> Result<DateTime<Utc>, CoreError> {
    DateTime::parse_from_rfc3339(raw)
        .map(|dt| dt.with_timezone(&Utc))
        .map_err(|e| CoreError::new(ErrorCode::InternalFailure, format!("Invalid DB timestamp: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn file_store_uses_wal_normal_and_passive_checkpoint() {
        let dir = tempfile::tempdir().expect("tempdir");
        let db_path = dir.path().join("orcsync.db");
        let store = PersistenceStore::open(&db_path).await.expect("open db");

        let journal_mode: String = sqlx::query_scalar("PRAGMA journal_mode")
            .fetch_one(store.pool())
            .await
            .expect("journal_mode");
        assert_eq!(journal_mode.to_ascii_lowercase(), "wal");

        // SQLite PRAGMA synchronous: 0 = OFF, 1 = NORMAL, 2 = FULL, 3 = EXTRA
        let synchronous: i64 = sqlx::query_scalar("PRAGMA synchronous")
            .fetch_one(store.pool())
            .await
            .expect("synchronous");
        assert_eq!(synchronous, 1);

        store
            .set_node_setting("checkpoint_test", &"ok")
            .await
            .expect("write setting");
        store.checkpoint_wal_passive().await;

        let loaded: Option<String> = store
            .get_node_setting("checkpoint_test")
            .await
            .expect("read setting");
        assert_eq!(loaded.as_deref(), Some("ok"));
    }
}
