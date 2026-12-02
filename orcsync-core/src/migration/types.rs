use crate::domain::{
    ArchiveEntryId, ContractId, MigrationItemClassification, MigrationItemState, MigrationJobId,
    MigrationJobStatus,
};
use crate::persistence::{MigrationItemRecord, MigrationJobRecord};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Injectable fault points for deterministic crash-recovery testing (ADR-0002 E9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrationFaultPoint {
    AfterCopyBeforePublish,
    AfterPublishBeforeLedgerCommit,
    AfterLedgerCommitBeforeSourceUnlink,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct MigrationJobSummary {
    pub job_id: MigrationJobId,
    pub contract_id: ContractId,
    pub target_policy_seq: i64,
    pub target_destination_root: String,
    pub status: MigrationJobStatus,
    pub total_entries: u64,
    pub already_in_place_count: u64,
    pub movable_count: u64,
    pub moved_count: u64,
    pub missing_count: u64,
    pub conflict_count: u64,
    pub unroutable_count: u64,
    pub failed_count: u64,
    #[serde(default)]
    pub acknowledged_count: u64,
    pub bytes_total: u64,
    pub bytes_migrated: u64,
    pub current_file_name: Option<String>,
    pub last_error: Option<String>,
    pub started_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
}

impl From<&MigrationJobRecord> for MigrationJobSummary {
    fn from(r: &MigrationJobRecord) -> Self {
        Self {
            job_id: r.job_id.clone(),
            contract_id: r.contract_id.clone(),
            target_policy_seq: r.target_policy_seq,
            target_destination_root: r.target_destination_root.clone(),
            status: r.status,
            total_entries: r.total_entries,
            already_in_place_count: r.already_in_place_count,
            movable_count: r.movable_count,
            moved_count: r.moved_count,
            missing_count: r.missing_count,
            conflict_count: r.conflict_count,
            unroutable_count: r.unroutable_count,
            failed_count: r.failed_count,
            acknowledged_count: r.acknowledged_count,
            bytes_total: r.bytes_total,
            bytes_migrated: r.bytes_migrated,
            current_file_name: r.current_file_name.clone(),
            last_error: r.last_error.clone(),
            started_at: r.started_at,
            updated_at: r.updated_at,
            completed_at: r.completed_at,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct MigrationItemSummary {
    pub archive_entry_id: ArchiveEntryId,
    pub classification: MigrationItemClassification,
    pub state: MigrationItemState,
    pub source_root: Option<String>,
    pub source_rel_path: Option<String>,
    pub target_root: String,
    pub target_rel_path: String,
    pub resolved_target_rel_path: Option<String>,
    pub byte_len: u64,
    pub keep_source_copy: bool,
    pub error_message: Option<String>,
    pub updated_at: DateTime<Utc>,
}

impl From<&MigrationItemRecord> for MigrationItemSummary {
    fn from(r: &MigrationItemRecord) -> Self {
        Self {
            archive_entry_id: r.archive_entry_id.clone(),
            classification: r.classification,
            state: r.state,
            source_root: r.source_root.clone(),
            source_rel_path: r.source_rel_path.clone(),
            target_root: r.target_root.clone(),
            target_rel_path: r.target_rel_path.clone(),
            resolved_target_rel_path: r.resolved_target_rel_path.clone(),
            byte_len: r.byte_len,
            keep_source_copy: r.keep_source_copy,
            error_message: r.error_message.clone(),
            updated_at: r.updated_at,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct ContractMigrationStatusSummary {
    pub contract_id: ContractId,
    /// One of: `"in_sync"`, `"validating"`, `"out_of_sync"`, `"migrating"`,
    /// `"completed_with_missing"`, `"failed"`, `"cancelled"`.
    pub sync_state: String,
    pub job: Option<MigrationJobSummary>,
}

impl ContractMigrationStatusSummary {
    pub fn in_sync(contract_id: ContractId, job: Option<MigrationJobSummary>) -> Self {
        Self {
            contract_id,
            sync_state: "in_sync".to_string(),
            job,
        }
    }

    pub fn from_job(job: &MigrationJobRecord) -> Self {
        let sync_state = match job.status {
            MigrationJobStatus::Validating => "validating",
            MigrationJobStatus::OutOfSync => "out_of_sync",
            MigrationJobStatus::Migrating => "migrating",
            MigrationJobStatus::Completed => "in_sync",
            MigrationJobStatus::CompletedWithMissing => "completed_with_missing",
            MigrationJobStatus::Failed => "failed",
            MigrationJobStatus::Cancelled => "cancelled",
            MigrationJobStatus::Superseded => "out_of_sync",
        };
        Self {
            contract_id: job.contract_id.clone(),
            sync_state: sync_state.to_string(),
            job: Some(MigrationJobSummary::from(job)),
        }
    }
}
