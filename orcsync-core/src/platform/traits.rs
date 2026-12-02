use super::CancellationFlag;
use crate::domain::{
    AvailabilityState, ContentDigest, CoreError, DurabilityGuarantee, ErrorCode,
    MetadataFieldValue, PreservedTimestamp, ScanOutcome, TargetNamingPolicy, TargetPlatform,
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::broadcast;

/// Opaque reference to an entry within a source adapter (POSIX relative path, Android content:// URI, etc.).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ProviderEntryRef(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceEntryDescriptor {
    pub entry_ref: ProviderEntryRef,
    pub provider_identity: Option<String>,
    pub relative_path: String,
    pub file_name: String,
    pub byte_len: u64,
    pub modified_at: Option<PreservedTimestamp>,
    pub created_at: Option<PreservedTimestamp>,
    pub change_indicator: Option<String>,
    pub provider_metadata: BTreeMap<String, MetadataFieldValue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnumerationResult {
    pub outcome: ScanOutcome,
    pub entries: Vec<SourceEntryDescriptor>,
    pub skipped_symlinks: u64,
    pub skipped_special_files: u64,
    pub diagnostic_message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceCapabilities {
    pub supports_seek_reopen: bool,
    pub reliable_change_detection: bool,
    pub supports_change_notifications: bool,
    pub platform: TargetPlatform,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceNotification {
    pub relative_path_hint: Option<String>,
    pub occurred_at: DateTime<Utc>,
}

/// Abstract read-only source storage adapter (Section 6).
#[async_trait]
pub trait SourceAdapter: Send + Sync {
    fn adapter_kind(&self) -> &'static str;
    fn capabilities(&self) -> SourceCapabilities;
    /// Canonical root identifier for this source collection (POSIX path or Android SAF `content://` URI).
    fn root_identifier(&self) -> Option<String> {
        None
    }
    async fn check_availability(&self) -> AvailabilityState;

    /// Enumerates entries within the authorized collection scope without following symlinks or special files.
    async fn enumerate(
        &self,
        cancel: &CancellationFlag,
    ) -> Result<EnumerationResult, CoreError>;

    /// Queries the current metadata/change indicators of a single entry for pre/post-read verification.
    async fn stat_entry(
        &self,
        entry_ref: &ProviderEntryRef,
    ) -> Result<SourceEntryDescriptor, CoreError>;

    /// Opens a streaming reader starting at `offset` bytes.
    async fn open_read_stream(
        &self,
        entry_ref: &ProviderEntryRef,
        offset: u64,
    ) -> Result<Box<dyn AsyncRead + Unpin + Send>, CoreError>;

    /// Reads up to `max_bytes` from the start of the entry (used for bounded metadata extraction).
    async fn read_header_bytes(
        &self,
        entry_ref: &ProviderEntryRef,
        max_bytes: usize,
    ) -> Result<Vec<u8>, CoreError> {
        let mut reader = self.open_read_stream(entry_ref, 0).await?;
        let mut buf = vec![0u8; max_bytes];
        let mut total = 0usize;
        while total < max_bytes {
            let n = reader.read(&mut buf[total..]).await?;
            if n == 0 {
                break;
            }
            total += n;
        }
        buf.truncate(total);
        Ok(buf)
    }

    fn subscribe_notifications(&self) -> Option<broadcast::Receiver<SourceNotification>> {
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct TargetMigrationCapabilities {
    pub supports_same_fs_hardlink_move: bool,
    pub supports_atomic_noreplace_rename: bool,
    pub supports_empty_dir_prune: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetCapabilities {
    pub guarantees: BTreeSet<DurabilityGuarantee>,
    pub naming_policy: TargetNamingPolicy,
    pub supports_resumable_staging: bool,
    pub platform: TargetPlatform,
    #[serde(default)]
    pub migration: TargetMigrationCapabilities,
}

/// Durable per-entry recovery record stored outside SQLite in `.orcsync_internal/recovery/` (Section 14 & ADR-0002).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DurableRecoveryRecord {
    pub schema_version: u32,
    pub archive_entry_id: String,
    pub delivery_id: String,
    pub source_device_id: String,
    pub contract_id: String,
    pub contract_revision: u64,
    pub contract_digest: ContentDigest,
    pub mapping_id: String,
    pub source_relative_path: String,
    pub captured_version_id: String,
    pub routed_relative_path: String,
    pub byte_len: u64,
    pub content_digest: ContentDigest,
    pub metadata_json: String,
    pub committed_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub storage_root: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub migrated_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refreshed_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supersedes_archive_entry_id: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub provenance_hops: Vec<String>,
}

/// Lightweight non-following stat result for a published file path (ADR-0002).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublishedFileStat {
    pub byte_len: u64,
    pub is_symlink: bool,
    pub is_regular_file: bool,
    pub dev_ino: Option<(u64, u64)>,
}

/// Outcome of attempting a same-filesystem non-overwriting link/move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SameFsMoveOutcome {
    /// Target path now points to the file's bytes (hardlinked or atomically moved).
    /// When `hard_link` was used, the source path still exists until unlinked after ledger commit.
    HardLinked,
    /// Atomically moved via `renameat2(RENAME_NOREPLACE)` (source path is already gone).
    RenamedInPlace,
    /// Cross-filesystem (`EXDEV`) or hardlink/noreplace unsupported; caller must use staged copy.
    NeedsCrossFsCopy,
    /// An entry already exists at `dst`; caller must inspect/disambiguate without overwriting.
    TargetExists,
}

/// Abstract archive target storage adapter (Section 6 & 14).
#[async_trait]
pub trait TargetAdapter: Send + Sync {
    fn adapter_kind(&self) -> &'static str;
    fn capabilities(&self) -> TargetCapabilities;
    fn root_path(&self) -> Option<PathBuf> {
        None
    }
    /// Canonical string identifier for this target root (POSIX absolute path or Android SAF `content://` URI).
    fn root_identifier(&self) -> String {
        self.root_path()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default()
    }
    async fn available_space_bytes(&self) -> Result<Option<u64>, CoreError>;

    /// Validates that all required durability guarantees are supported by this adapter.
    fn verify_guarantees(
        &self,
        required: &BTreeSet<DurabilityGuarantee>,
    ) -> Result<(), CoreError> {
        let caps = self.capabilities();
        for req in required {
            if !caps.guarantees.contains(req) {
                return Err(CoreError::new(
                    ErrorCode::UnsupportedCapability,
                    format!("Target adapter does not support required guarantee: {req:?}"),
                ));
            }
        }
        Ok(())
    }

    /// Creates or opens a staging object for `staging_id` and returns its current byte length.
    async fn prepare_staging(&self, staging_id: &str) -> Result<u64, CoreError>;

    /// Appends bytes to a staging object at exact `expected_offset` and returns the new byte length.
    async fn append_staging_chunk(
        &self,
        staging_id: &str,
        expected_offset: u64,
        bytes: &[u8],
    ) -> Result<u64, CoreError>;

    /// Opens a writable staging file positioned at `expected_offset` for zero-reopen streaming writes.
    /// Returns `Ok(None)` if this adapter does not expose a direct `tokio::fs::File`.
    async fn open_staging_writer(
        &self,
        _staging_id: &str,
        _expected_offset: u64,
        _incoming_len: u64,
    ) -> Result<Option<tokio::fs::File>, CoreError> {
        Ok(None)
    }

    /// Verifies the staged content length and BLAKE3 digest, syncing staging data to disk if required.
    async fn verify_staging(
        &self,
        staging_id: &str,
        expected_len: u64,
        expected_digest: &ContentDigest,
        durable: bool,
    ) -> Result<(), CoreError>;

    /// Writes a durable per-entry recovery record into the reserved namespace before/during publication.
    async fn write_recovery_record(
        &self,
        record: &DurableRecoveryRecord,
        durable: bool,
    ) -> Result<String, CoreError>;

    /// Publishes staged content to `routed_relative_path` without overwriting unrelated files.
    /// If `routed_relative_path` already exists with identical length and digest, succeeds idempotently.
    /// If it exists with different content, returns `ErrorCode::Conflict`.
    async fn publish_staged(
        &self,
        staging_id: &str,
        routed_relative_path: &str,
        expected_len: u64,
        expected_digest: &ContentDigest,
        required_guarantees: &BTreeSet<DurabilityGuarantee>,
    ) -> Result<(), CoreError>;

    /// Atomically publishes staged content to `routed_relative_path`, replacing any existing file
    /// at that path ONLY after the caller has verified same-contract ownership (ADR-0006 D1).
    /// Returns `ErrorCode::UnsupportedCapability` when the target storage cannot safely replace.
    async fn publish_staged_replace(
        &self,
        _staging_id: &str,
        _routed_relative_path: &str,
        _expected_len: u64,
        _expected_digest: &ContentDigest,
        _required_guarantees: &BTreeSet<DurabilityGuarantee>,
    ) -> Result<(), CoreError> {
        Err(CoreError::new(
            ErrorCode::UnsupportedCapability,
            "Target adapter does not support atomic replacement",
        ))
    }

    /// Renames or hard-links an existing published file from `src_relative_path` to `dst_relative_path`
    /// without overwriting any existing file at `dst_relative_path` (ADR-0006 D1 `rename_and_replace`).
    /// Returns `ErrorCode::Conflict` if `dst_relative_path` already exists, or
    /// `ErrorCode::UnsupportedCapability` if the storage backend does not support in-place rename.
    async fn rename_published_noreplace(
        &self,
        _src_relative_path: &str,
        _dst_relative_path: &str,
        _durable: bool,
    ) -> Result<(), CoreError> {
        Err(CoreError::new(
            ErrorCode::UnsupportedCapability,
            "Target adapter does not support in-place non-overwriting rename",
        ))
    }

    /// Reads committed archive entry bytes.
    async fn read_published_bytes(&self, routed_relative_path: &str) -> Result<Vec<u8>, CoreError>;

    /// Checks whether a published file exists and matches the expected digest.
    async fn verify_published(
        &self,
        routed_relative_path: &str,
        expected_len: u64,
        expected_digest: &ContentDigest,
    ) -> Result<bool, CoreError>;

    /// Lists all durable recovery records stored in `.orcsync_internal/recovery/` for catalog rebuild.
    async fn list_recovery_records(&self) -> Result<Vec<DurableRecoveryRecord>, CoreError>;

    /// Lists durable recovery records whose `archive_entry_id` is NOT in `existing_ids`.
    /// Adapters override this to filter by sidecar filename before reading JSON from disk.
    async fn list_recovery_records_excluding(
        &self,
        existing_ids: &std::collections::HashSet<String>,
    ) -> Result<Vec<DurableRecoveryRecord>, CoreError> {
        let all = self.list_recovery_records().await?;
        Ok(all
            .into_iter()
            .filter(|rec| !existing_ids.contains(&rec.archive_entry_id))
            .collect())
    }

    /// Removes a stale staging object.
    async fn remove_staging(&self, staging_id: &str) -> Result<(), CoreError>;

    /// Non-following stat of a published file relative to this target root.
    async fn stat_published(
        &self,
        _routed_relative_path: &str,
    ) -> Result<Option<PublishedFileStat>, CoreError> {
        Ok(None)
    }

    /// Best-effort removal of a durable recovery sidecar record (ignores `NotFound`).
    async fn remove_recovery_record(&self, _archive_entry_id: &str) -> Result<(), CoreError> {
        Ok(())
    }

    /// Removes a previously published source file after ledger commit, re-verifying size and `(dev, ino)`
    /// so externally replaced files are never deleted. Returns `true` if the file was unlinked.
    async fn remove_verified_published(
        &self,
        _routed_relative_path: &str,
        _expected_len: u64,
        _expected_dev_ino: Option<(u64, u64)>,
    ) -> Result<bool, CoreError> {
        Ok(false)
    }

    /// Opens a streaming reader over a committed published file (avoids buffering large files in RAM).
    async fn open_published_read_stream(
        &self,
        routed_relative_path: &str,
    ) -> Result<Box<dyn AsyncRead + Unpin + Send>, CoreError> {
        let bytes = self.read_published_bytes(routed_relative_path).await?;
        Ok(Box::new(std::io::Cursor::new(bytes)))
    }

    /// Attempts an in-place non-overwriting move within this target root (e.g. SAF `moveDocument`).
    /// Defaults to `NeedsCrossFsCopy` so callers fall back to verified streaming copy.
    async fn try_same_root_move(
        &self,
        _src_rel: &str,
        _dst_rel: &str,
    ) -> Result<SameFsMoveOutcome, CoreError> {
        Ok(SameFsMoveOutcome::NeedsCrossFsCopy)
    }

    /// Safely prunes strictly empty generated subdirectories strictly below the target root.
    async fn prune_empty_parents(&self, _removed_relative_paths: &[String]) -> Result<u64, CoreError> {
        Ok(0)
    }

    /// Optional fast-path that publishes an already-verified local POSIX file directly without
    /// copying into local staging first (e.g. POSIX -> Android SAF migration).
    /// Returns `Ok(true)` if published directly, or `Ok(false)` if the adapter does not support
    /// direct local-file publishing and the caller should fall back to `prepare_staging` + `publish_staged`.
    async fn publish_local_file(
        &self,
        _local_src_path: &Path,
        _routed_relative_path: &str,
        _expected_len: u64,
        _expected_digest: &ContentDigest,
        _required_guarantees: &BTreeSet<DurabilityGuarantee>,
    ) -> Result<bool, CoreError> {
        Ok(false)
    }

    /// Flushes the recovery sidecar directory once after a batch of `write_recovery_record(..., false)` calls.
    async fn sync_recovery_dir(&self) -> Result<(), CoreError> {
        Ok(())
    }
}

/// Fault injection step for testing crash consistency at every publication boundary (Section 17).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PublicationFaultPoint {
    DiskFullOnStaging,
    FailAfterVerifyBeforeRecoveryRecord,
    FailAfterRecoveryRecordBeforeRename,
    FailAfterRenameBeforeCatalogCommit,
    CorruptStagedBytesBeforeVerify,
}

/// Android Storage Access Framework (SAF) / MediaStore provider adapter backed by host callbacks (Section 4 & 6).
/// Does not require POSIX paths; uses opaque content URIs (`content://...`) and explicit capability reporting.
#[async_trait]
pub trait AndroidStorageProviderBridge: Send + Sync {
    async fn check_uri_permission(&self, tree_uri: &str) -> AvailabilityState;
    async fn query_children(
        &self,
        tree_uri: &str,
        cancel: &CancellationFlag,
    ) -> Result<EnumerationResult, CoreError>;
    async fn stat_document(
        &self,
        document_uri: &str,
    ) -> Result<SourceEntryDescriptor, CoreError>;
    async fn open_document_bytes(
        &self,
        document_uri: &str,
        offset: u64,
    ) -> Result<Vec<u8>, CoreError>;
    async fn open_document_stream(
        &self,
        document_uri: &str,
        offset: u64,
    ) -> Result<Box<dyn AsyncRead + Unpin + Send>, CoreError> {
        let bytes = self.open_document_bytes(document_uri, offset).await?;
        Ok(Box::new(std::io::Cursor::new(bytes)))
    }
    fn supports_reliable_change_generation(&self) -> bool;
}
