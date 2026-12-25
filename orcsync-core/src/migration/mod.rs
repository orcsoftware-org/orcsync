//! Receiver-local destination & structure validation and crash-safe migration engine (ADR-0002).

mod coordinator;
mod executor_posix;
mod executor_saf;
mod types;
mod validator;

pub use coordinator::{IncomingSessionGuard, MigrationCoordinator, MigrationGateGuard};
pub use types::{
    ContractMigrationStatusSummary, MigrationFaultPoint, MigrationItemSummary, MigrationJobSummary,
};

use crate::archive::{ArchiveManager, RECOVERY_RECORD_SCHEMA_VERSION};
use crate::domain::{
    ContentDigest, ContractId, CoreError, ErrorCode, MappingId, MigrationJobId, MigrationJobStatus,
};
use crate::management::{CoreEventPayload, EventHub};
use crate::persistence::{ArchiveEntryRecord, PersistenceStore};
use crate::platform::{CancellationFlag, DurableRecoveryRecord};
use chrono::{DateTime, Utc};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant};
use tokio::sync::RwLock;

const MAX_FALLBACK_SCAN_ENTRIES_PER_ROOT: usize = 50_000;
const MIGRATION_COPY_BUFFER_BYTES: usize = 256 * 1024;
const MIGRATION_CANCEL_CHECK_INTERVAL_BYTES: u64 = 4 * 1024 * 1024;
const DEFAULT_INCOMING_DRAIN_TIMEOUT: Duration = Duration::from_secs(5);
const SAF_MIGRATION_CONCURRENCY: usize = 6;
const SAF_MIGRATION_BATCH_SIZE: usize = 32;
const MIGRATION_PROGRESS_EVENT_THROTTLE: Duration = Duration::from_millis(250);

#[derive(Clone)]
pub struct MigrationEngine {
    store: PersistenceStore,
    archive: ArchiveManager,
    coordinator: MigrationCoordinator,
    min_free_bytes: u64,
    fault_point: Arc<RwLock<Option<MigrationFaultPoint>>>,
    force_exdev: Arc<AtomicBool>,
    event_hub: Option<Arc<EventHub>>,
    last_progress_emit: Arc<StdMutex<Option<Instant>>>,
}

impl MigrationEngine {
    pub fn new(
        store: PersistenceStore,
        archive: ArchiveManager,
        coordinator: MigrationCoordinator,
        min_free_bytes: u64,
    ) -> Self {
        Self {
            store,
            archive,
            coordinator,
            min_free_bytes,
            fault_point: Arc::new(RwLock::new(None)),
            force_exdev: Arc::new(AtomicBool::new(false)),
            event_hub: None,
            last_progress_emit: Arc::new(StdMutex::new(None)),
        }
    }

    pub fn with_event_hub(mut self, event_hub: Arc<EventHub>) -> Self {
        self.event_hub = Some(event_hub);
        self
    }

    pub(super) fn emit_migration_summary(&self, summary: &ContractMigrationStatusSummary, force: bool) {
        let Some(ref hub) = self.event_hub else {
            return;
        };
        if !force {
            let mut last = self
                .last_progress_emit
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if let Some(prev) = *last {
                if prev.elapsed() < MIGRATION_PROGRESS_EVENT_THROTTLE {
                    return;
                }
            }
            *last = Some(Instant::now());
        } else {
            let mut last = self
                .last_progress_emit
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            *last = Some(Instant::now());
        }
        let _ = hub.emit(
            "migration",
            "migration_progress",
            CoreEventPayload::MigrationProgress {
                contract_id: summary.contract_id.clone(),
                summary: summary.clone(),
            },
        );
    }

    pub fn coordinator(&self) -> &MigrationCoordinator {
        &self.coordinator
    }

    pub async fn set_fault_point(&self, fault: Option<MigrationFaultPoint>) {
        *self.fault_point.write().await = fault;
    }

    pub fn set_force_exdev(&self, force: bool) {
        self.force_exdev.store(force, Ordering::SeqCst);
    }

    pub fn default_archive_root_string(&self) -> String {
        self.archive.default_root_identifier()
    }

    /// Resolves a raw destination root (`None`, `""`, `"default_archive"`, or absolute path)
    /// into a concrete directory path string suitable for `contract_storage_policy_history`.
    pub fn resolve_concrete_root_str(&self, raw_root: Option<&str>) -> String {
        match raw_root.map(str::trim) {
            Some(ep) if !ep.is_empty() && ep != "default_archive" => ep.to_string(),
            _ => self.default_archive_root_string(),
        }
    }

    /// Resolves the active concrete destination root for `(contract_id, mapping_id)` from bindings.
    pub async fn resolve_active_destination_root(
        &self,
        contract_id: &ContractId,
        mapping_id: &MappingId,
    ) -> Result<String, CoreError> {
        let binding = self
            .store
            .get_contract_mapping_binding(contract_id, mapping_id)
            .await?;
        let raw = binding.and_then(|(_, ep)| ep);
        Ok(self.resolve_concrete_root_str(raw.as_deref()))
    }

    /// Acquires the per-contract migration gate synchronously, persists `Migrating` status, and
    /// spawns background execution holding the gate so rapid reconfigurations (`A -> B -> C`)
    /// and immediate status polls never observe a race window.
    pub async fn start_background_migration(
        &self,
        job_id: MigrationJobId,
    ) -> Result<tokio::task::JoinHandle<()>, CoreError> {
        let mut job = self
            .store
            .get_migration_job(&job_id)
            .await?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::NotFound,
                    format!("Migration job {job_id} not found"),
                )
            })?;
        let cancel = CancellationFlag::new();
        let gate = self
            .coordinator
            .acquire_migration_gate(
                &job.contract_id,
                cancel.clone(),
                DEFAULT_INCOMING_DRAIN_TIMEOUT,
            )
            .await;
        if job.status == MigrationJobStatus::OutOfSync {
            job.status = MigrationJobStatus::Migrating;
            job.updated_at = Utc::now();
            self.store.update_migration_job(&job).await?;
            self.emit_migration_summary(&ContractMigrationStatusSummary::from_job(&job), true);
        }
        let engine = self.clone();
        Ok(tokio::spawn(async move {
            if let Err(err) = engine
                .execute_migration_job_with_gate(&job_id, cancel, gate)
                .await
            {
                tracing::warn!(
                    job_id = %job_id,
                    code = ?err.code,
                    error = %err.message,
                    "Background destination migration ended with error"
                );
            }
        }))
    }

    /// Automatically resumes any interrupted or pending migrations found in SQLite on startup
    /// (ADR-0002 D2.1 & D3.5).
    pub async fn resume_pending_migrations_on_startup(&self) -> Result<usize, CoreError> {
        let pending = self.store.list_resumable_migration_jobs().await?;
        let count = pending.len();
        for job in pending {
            let engine = self.clone();
            tokio::spawn(async move {
                let job_id = job.job_id.clone();
                if job.status == MigrationJobStatus::Validating {
                    if let Ok(summary) = engine.validate_contract(&job.contract_id, false).await {
                        if let Some(new_job) = summary.job {
                            if new_job.status == MigrationJobStatus::OutOfSync {
                                let _ = engine
                                    .execute_migration_job(&new_job.job_id, CancellationFlag::new())
                                    .await;
                            }
                        }
                    }
                } else {
                    let _ = engine
                        .execute_migration_job(&job_id, CancellationFlag::new())
                        .await;
                }
            });
        }
        Ok(count)
    }
}

pub(super) fn non_empty(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_string())
    }
}

pub(super) fn digest_suffixed_variant(rel_path: &str, digest: &ContentDigest) -> Option<String> {
    let suffix = digest.short_suffix(8);
    let (dir, filename) = match rel_path.rsplit_once('/') {
        Some((d, f)) => (Some(d), f),
        None => (None, rel_path),
    };
    let disambiguated = match filename.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => format!("{stem}__{suffix}.{ext}"),
        _ => format!("{filename}__{suffix}"),
    };
    Some(match dir {
        Some(d) => format!("{d}/{disambiguated}"),
        None => disambiguated,
    })
}

pub(super) fn same_filesystem_roots(src_root: Option<&str>, target_root: &str) -> bool {
    if target_root.starts_with("content://")
        || src_root.is_some_and(|sr| sr.starts_with("content://"))
    {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        use std::path::PathBuf;
        let Some(sr) = src_root else {
            return false;
        };
        let Ok(sm) = std::fs::metadata(sr) else {
            return false;
        };
        let mut tp = PathBuf::from(target_root);
        while !tp.exists() {
            if !tp.pop() {
                return false;
            }
        }
        let Ok(tm) = std::fs::metadata(&tp) else {
            return false;
        };
        sm.dev() == tm.dev()
    }
    #[cfg(not(unix))]
    {
        let _ = (src_root, target_root);
        false
    }
}

pub(super) fn build_v2_recovery_record(
    entry: &ArchiveEntryRecord,
    storage_root: &str,
    routed_relative_path: &str,
    migrated_at: Option<DateTime<Utc>>,
    refreshed_at: Option<DateTime<Utc>>,
) -> DurableRecoveryRecord {
    let metadata_json =
        serde_json::to_string(&entry.metadata).unwrap_or_else(|_| "{}".to_string());
    DurableRecoveryRecord {
        schema_version: RECOVERY_RECORD_SCHEMA_VERSION,
        archive_entry_id: entry.archive_entry_id.as_str().to_string(),
        delivery_id: entry.delivery_id.as_str().to_string(),
        source_device_id: entry.source_device_id.as_str().to_string(),
        contract_id: entry.contract_id.as_str().to_string(),
        contract_revision: entry.contract_revision,
        contract_digest: entry.contract_digest.clone(),
        mapping_id: entry.mapping_id.as_str().to_string(),
        source_relative_path: entry.source_relative_path.clone(),
        captured_version_id: entry.captured_version_id.as_str().to_string(),
        routed_relative_path: routed_relative_path.to_string(),
        byte_len: entry.byte_len,
        content_digest: entry.content_digest.clone(),
        metadata_json,
        committed_at: entry.committed_at,
        storage_root: Some(storage_root.to_string()),
        migrated_at,
        refreshed_at,
        supersedes_archive_entry_id: None,
        provenance_hops: entry
            .provenance_hops
            .iter()
            .map(|d| d.as_str().to_string())
            .collect(),
    }
}
