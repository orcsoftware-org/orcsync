use crate::domain::{
    ArchiveEntryId, ContentDigest, ContractId, DeliveryId, DeviceId, ExtractedMetadata, MappingId,
    RefreshRequestId, VersionId,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};

pub const RECOVERY_RECORD_SCHEMA_VERSION: u32 = 3;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeliveryManifestOffer {
    pub delivery_id: DeliveryId,
    pub captured_version_id: VersionId,
    pub source_device_id: DeviceId,
    pub contract_id: ContractId,
    pub contract_revision: u64,
    pub contract_digest: ContentDigest,
    pub mapping_id: MappingId,
    pub source_relative_path: String,
    pub byte_len: u64,
    pub content_digest: ContentDigest,
    pub metadata: ExtractedMetadata,
    /// Optional ADR-0002 D5 refresh request ID authorizing replacement of a locally missing file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh_request_id: Option<RefreshRequestId>,
    /// Existing `archive_entry_id` whose missing file is being restored by this refresh delivery.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces_archive_entry_id: Option<ArchiveEntryId>,
    /// Ordered list of device IDs whose exact bytes have already passed through this provenance chain (ADR-0006 D4).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub provenance_hops: Vec<DeviceId>,
    /// Optional prior committed delivery ID for the same source file when `RenameHandlingPolicy::RenameExisting` is active.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rename_from_delivery_id: Option<DeliveryId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ManifestAdmissionOutcome {
    /// Already committed on a prior attempt (e.g., crash after commit before ack); returns prior ack immediately.
    AlreadyCommitted {
        archive_entry_id: ArchiveEntryId,
        routed_relative_path: String,
    },
    /// Accepted for new or resumable byte transfer starting at `resume_offset`.
    AcceptedForTransfer {
        staging_id: String,
        resume_offset: u64,
        routed_relative_path: String,
    },
    /// Deferred due to missing metadata policy.
    Deferred {
        reason: String,
    },
    /// Rejected due to missing metadata policy or validation.
    Rejected {
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitAcknowledgement {
    pub delivery_id: DeliveryId,
    pub archive_entry_id: ArchiveEntryId,
    pub contract_id: ContractId,
    pub contract_revision: u64,
    pub contract_digest: ContentDigest,
    pub routed_relative_path: String,
    pub content_digest: ContentDigest,
    pub committed_at: chrono::DateTime<Utc>,
}
