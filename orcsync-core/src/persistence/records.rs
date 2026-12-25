use crate::domain::{
    ArchiveEntryId, ArchiveEntryState, AvailabilityState, CollectionId, CollisionPolicy,
    ContentDigest, ContractId, ContractState, DeliveryId, DeliveryState, DeviceId,
    ExtractedMetadata, FileId, MigrationItemClassification, MigrationItemState, MigrationJobId,
    MigrationJobStatus, ObservationEventType, PublicationState, RefreshItemState,
    RefreshRequestId, RefreshRequestStatus, RenameHandlingPolicy, SelectionStartMode,
    SpoolObjectId, SyncFeedActionState, SyncFeedDirection, SyncFeedSeverity, VersionId,
};
use crate::routing::RoutingRule;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct OrganizationPresetRecord {
    pub preset_id: String,
    pub name: String,
    pub subtitle: String,
    pub icon_key: String,
    pub default_destination_root: Option<String>,
    pub routing_rule: RoutingRule,
    pub max_accepted_file_bytes: Option<u64>,
    pub sort_order: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct ContractLocalRoutingPolicyRecord {
    pub contract_id: ContractId,
    pub preset_id: Option<String>,
    pub routing_rule: RoutingRule,
    pub share_layout_preview_with_sender: bool,
    #[serde(default)]
    pub collision_policy: CollisionPolicy,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_accepted_file_bytes: Option<u64>,
    pub updated_at: DateTime<Utc>,
}

pub fn default_organization_presets() -> Vec<OrganizationPresetRecord> {
    use crate::domain::MissingMetadataPolicy;
    let now = Utc::now();
    vec![
        OrganizationPresetRecord {
            preset_id: "preset_keep_folders".to_string(),
            name: "Keep Folders".to_string(),
            subtitle: "Original folders".to_string(),
            icon_key: "folder_copy".to_string(),
            default_destination_root: None,
            routing_rule: RoutingRule::default(),
            max_accepted_file_bytes: None,
            sort_order: 10,
            created_at: now,
            updated_at: now,
        },
        OrganizationPresetRecord {
            preset_id: "preset_by_date".to_string(),
            name: "By Date".to_string(),
            subtitle: "Year / Month".to_string(),
            icon_key: "calendar_month".to_string(),
            default_destination_root: None,
            routing_rule: RoutingRule {
                template: "{yyyy}/{yyyy}-{mm}/{filename}".to_string(),
                missing_metadata_policy: MissingMetadataPolicy::RouteToFallbackDir(
                    "UNSORTED/{filename}".to_string(),
                ),
                ..RoutingRule::default()
            },
            max_accepted_file_bytes: None,
            sort_order: 20,
            created_at: now,
            updated_at: now,
        },
        OrganizationPresetRecord {
            preset_id: "preset_type_date".to_string(),
            name: "Type & Date".to_string(),
            subtitle: "PHOTO / 2026-11".to_string(),
            icon_key: "perm_media".to_string(),
            default_destination_root: None,
            routing_rule: RoutingRule {
                template: "{category}/{yyyy}-{mm}/{filename}".to_string(),
                missing_metadata_policy: MissingMetadataPolicy::RouteToFallbackDir(
                    "{category}/UNSORTED/{filename}".to_string(),
                ),
                ..RoutingRule::default()
            },
            max_accepted_file_bytes: None,
            sort_order: 30,
            created_at: now,
            updated_at: now,
        },
        OrganizationPresetRecord {
            preset_id: "preset_sender_date".to_string(),
            name: "By Sender & Date".to_string(),
            subtitle: "Device / Month".to_string(),
            icon_key: "group".to_string(),
            default_destination_root: None,
            routing_rule: RoutingRule {
                template: "{peer_name}/{yyyy}-{mm}/{filename}".to_string(),
                missing_metadata_policy: MissingMetadataPolicy::RouteToFallbackDir(
                    "{peer_name}/UNSORTED/{filename}".to_string(),
                ),
                ..RoutingRule::default()
            },
            max_accepted_file_bytes: None,
            sort_order: 40,
            created_at: now,
            updated_at: now,
        },
    ]
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct FileTypeMappingRecord {
    pub category_name: String,
    pub extensions: Vec<String>,
    pub mime_types: Vec<String>,
    #[serde(default)]
    pub is_system_fallback: bool,
    #[serde(default)]
    pub sort_order: i32,
    pub updated_at: DateTime<Utc>,
}

pub fn default_file_type_mappings() -> Vec<FileTypeMappingRecord> {
    let now = Utc::now();
    vec![
        FileTypeMappingRecord {
            category_name: "PHOTO".to_string(),
            extensions: vec![
                "jpg", "jpeg", "png", "heic", "heif", "webp", "gif", "dng", "raw", "cr2", "cr3",
                "nef", "arw",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            mime_types: vec!["image/*".to_string()],
            is_system_fallback: false,
            sort_order: 10,
            updated_at: now,
        },
        FileTypeMappingRecord {
            category_name: "VIDEO".to_string(),
            extensions: vec!["mp4", "mov", "mkv", "avi", "webm", "m4v", "3gp"]
                .into_iter()
                .map(String::from)
                .collect(),
            mime_types: vec!["video/*".to_string()],
            is_system_fallback: false,
            sort_order: 20,
            updated_at: now,
        },
        FileTypeMappingRecord {
            category_name: "AUDIO".to_string(),
            extensions: vec!["mp3", "flac", "wav", "aac", "m4a", "ogg", "opus"]
                .into_iter()
                .map(String::from)
                .collect(),
            mime_types: vec!["audio/*".to_string()],
            is_system_fallback: false,
            sort_order: 30,
            updated_at: now,
        },
        FileTypeMappingRecord {
            category_name: "DOCUMENT".to_string(),
            extensions: vec![
                "pdf", "doc", "docx", "txt", "md", "xls", "xlsx", "csv", "ppt", "pptx", "odt",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            mime_types: vec!["application/pdf".to_string(), "text/*".to_string()],
            is_system_fallback: false,
            sort_order: 40,
            updated_at: now,
        },
        FileTypeMappingRecord {
            category_name: "OTHER".to_string(),
            extensions: vec![],
            mime_types: vec![],
            is_system_fallback: true,
            sort_order: 999,
            updated_at: now,
        },
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct SourceCollectionRecord {
    pub collection_id: CollectionId,
    pub label: String,
    pub adapter_kind: String,
    pub latest_generation: u64,
    pub availability_state: AvailabilityState,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct TrustedPeerRecord {
    pub device_id: DeviceId,
    pub display_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_alias: Option<String>,
    pub cert_pem: String,
    pub cert_fingerprint_blake3: String,
    pub endpoint_addr: Option<String>,
    pub paired_at: DateTime<Utc>,
    pub revoked: bool,
    pub capabilities_json: Option<String>,
    pub capabilities_generation: u64,
}

impl TrustedPeerRecord {
    /// Returns the trimmed local alias if configured, otherwise the peer's advertised `display_name`.
    pub fn effective_display_name(&self) -> &str {
        self.local_alias
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.display_name)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct IndexedFileRecord {
    pub file_id: FileId,
    pub collection_id: CollectionId,
    pub provider_ref: String,
    pub provider_identity: Option<String>,
    pub relative_path: String,
    pub file_name: String,
    pub byte_len: u64,
    pub change_indicator: Option<String>,
    pub metadata: ExtractedMetadata,
    pub content_digest: Option<ContentDigest>,
    pub last_observed_generation: u64,
    pub availability_state: AvailabilityState,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct ObservationJournalRecord {
    pub seq_no: i64,
    pub collection_id: CollectionId,
    pub file_id: FileId,
    pub event_type: ObservationEventType,
    pub relative_path: String,
    pub previous_relative_path: Option<String>,
    pub generation: u64,
    pub version_id: Option<VersionId>,
    pub occurred_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct CapturedVersionRecord {
    pub version_id: VersionId,
    pub collection_id: CollectionId,
    pub file_id: FileId,
    pub relative_path: String,
    pub byte_len: u64,
    pub content_digest: ContentDigest,
    pub metadata: ExtractedMetadata,
    pub spool_object_id: Option<SpoolObjectId>,
    pub journal_seq_no: i64,
    pub coherent_read_verified: bool,
    pub captured_at: DateTime<Utc>,
    #[serde(default)]
    pub source_change_indicator: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct ActivationBaselineEntry {
    pub relative_path: String,
    pub byte_len: u64,
    pub change_indicator: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct SpoolObjectRecord {
    pub spool_object_id: SpoolObjectId,
    pub content_digest: ContentDigest,
    pub byte_len: u64,
    pub spool_rel_path: String,
    pub created_at: DateTime<Utc>,
}

/// Flat Protocol v2 sync contract record (ADR-0009): 1 sync = 1 folder, sole PK `contract_id`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct ContractRecord {
    pub contract_id: ContractId,
    pub protocol_version: u32,
    pub source_device_id: DeviceId,
    pub target_device_id: DeviceId,
    pub label: String,
    pub selection_start_mode: SelectionStartMode,
    pub rename_policy: RenameHandlingPolicy,
    #[serde(default)]
    pub include_extensions: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_file_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<DateTime<Utc>>,
    pub state: ContractState,
    pub source_approved_at: Option<DateTime<Utc>>,
    pub target_approved_at: Option<DateTime<Utc>>,
    pub activated_at_seq_no: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared_layout_preview: Option<String>,
    pub updated_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_alias: Option<String>,
    #[serde(default)]
    pub one_time: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub one_time_file_count: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub one_time_total_bytes: Option<u64>,
}

impl ContractRecord {
    pub fn matches_file(&self, relative_path: &str, byte_len: u64) -> bool {
        if let Some(max_b) = self.max_file_bytes {
            if byte_len > max_b {
                return false;
            }
        }
        if self.include_extensions.is_empty() {
            return true;
        }
        let ext = relative_path
            .rsplit_once('.')
            .map(|(_, e)| e.to_ascii_lowercase())
            .unwrap_or_default();
        self.include_extensions
            .iter()
            .any(|allowed| allowed.eq_ignore_ascii_case(&ext))
    }

    pub fn is_expired(&self, now: DateTime<Utc>) -> bool {
        self.state == ContractState::Proposed
            && self.expires_at.is_some_and(|exp| now > exp)
    }

    pub fn effective_sync_name(&self) -> &str {
        self.local_alias
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.label)
    }
}

/// Lightweight tombstone kept when a disabled (`revoked`, `rejected`, or expired) contract is
/// deleted locally so offline peers still learn the terminal state upon reconciliation.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct ContractTombstoneRecord {
    pub contract_id: ContractId,
    pub source_device_id: DeviceId,
    pub target_device_id: DeviceId,
    pub terminal_state: ContractState,
    pub recorded_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct DeliveryRecord {
    pub delivery_id: DeliveryId,
    pub contract_id: ContractId,
    pub version_id: VersionId,
    pub source_relative_path: String,
    pub byte_len: u64,
    pub content_digest: ContentDigest,
    pub metadata: ExtractedMetadata,
    pub journal_seq_no: i64,
    pub state: DeliveryState,
    pub bytes_transferred: u64,
    pub attempt_count: u32,
    pub last_error_code: Option<String>,
    pub last_error_message: Option<String>,
    pub committed_archive_entry_id: Option<ArchiveEntryId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub provenance_hops: Vec<DeviceId>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct ContractProgressSummary {
    pub contract_id: ContractId,
    /// Highest contiguous `journal_seq_no` where all deliveries up to and including that sequence are committed.
    pub contiguous_acknowledged_watermark_seq: i64,
    pub committed_count: u64,
    pub pending_count: u64,
    pub in_flight_count: u64,
    pub suspended_user_action_count: u64,
    pub failed_terminal_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct TargetStagingRecord {
    pub delivery_id: DeliveryId,
    pub source_device_id: DeviceId,
    pub contract_id: ContractId,
    pub captured_version_id: VersionId,
    pub source_relative_path: String,
    pub routed_relative_path: String,
    pub staging_id: String,
    pub archive_entry_id: ArchiveEntryId,
    pub byte_len: u64,
    pub bytes_received: u64,
    pub content_digest: ContentDigest,
    pub metadata: ExtractedMetadata,
    pub publication_state: PublicationState,
    pub recovery_record_ref: Option<String>,
    pub updated_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh_request_id: Option<RefreshRequestId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub provenance_hops: Vec<DeviceId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct ArchiveEntryRecord {
    pub archive_entry_id: ArchiveEntryId,
    pub delivery_id: DeliveryId,
    pub source_device_id: DeviceId,
    pub contract_id: ContractId,
    pub source_relative_path: String,
    pub captured_version_id: VersionId,
    pub routed_relative_path: String,
    pub byte_len: u64,
    pub content_digest: ContentDigest,
    pub metadata: ExtractedMetadata,
    pub recovery_record_ref: String,
    pub committed_at: DateTime<Utc>,
    #[serde(default)]
    pub storage_root: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy_seq: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub migrated_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refreshed_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub entry_state: ArchiveEntryState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub superseded_by_entry_id: Option<ArchiveEntryId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missing_acknowledged_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub provenance_hops: Vec<DeviceId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct StoragePolicyHistoryRecord {
    pub policy_seq: i64,
    pub contract_id: ContractId,
    pub destination_root: String,
    pub preset_id: Option<String>,
    pub routing_rule: RoutingRule,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_peer_name: Option<String>,
    pub effective_from: DateTime<Utc>,
    pub superseded_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct MigrationJobRecord {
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct MigrationItemRecord {
    pub job_id: MigrationJobId,
    pub archive_entry_id: ArchiveEntryId,
    pub classification: MigrationItemClassification,
    pub state: MigrationItemState,
    pub source_root: Option<String>,
    pub source_rel_path: Option<String>,
    pub target_root: String,
    pub target_rel_path: String,
    pub resolved_target_rel_path: Option<String>,
    pub byte_len: u64,
    pub content_digest: ContentDigest,
    pub keep_source_copy: bool,
    pub error_message: Option<String>,
    pub updated_at: DateTime<Utc>,
}

/// Payload for committing a verified migrated entry as part of a batched SQLite transaction.
#[derive(Debug, Clone)]
pub struct MigratedEntryBatchCommit {
    pub archive_entry_id: ArchiveEntryId,
    pub new_storage_root: String,
    pub new_routed_relative_path: String,
    pub new_policy_seq: i64,
    pub new_recovery_record_ref: String,
    pub migrated_at: DateTime<Utc>,
    pub increment_moved_bytes: Option<u64>,
    pub increment_conflict: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct ContractRefreshRequestRecord {
    pub refresh_request_id: RefreshRequestId,
    pub contract_id: ContractId,
    pub peer_device_id: DeviceId,
    pub direction: String,
    pub status: RefreshRequestStatus,
    pub total_requested: u64,
    pub available_on_sender: u64,
    pub refreshed_count: u64,
    pub unavailable_on_sender: u64,
    pub modified_on_sender: u64,
    pub last_error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct ContractRefreshItemRecord {
    pub refresh_request_id: RefreshRequestId,
    pub archive_entry_id: ArchiveEntryId,
    pub original_delivery_id: DeliveryId,
    pub expected_content_digest: ContentDigest,
    pub expected_byte_len: u64,
    pub refresh_delivery_id: Option<DeliveryId>,
    pub state: RefreshItemState,
    pub error_message: Option<String>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct SyncFeedEventRecord {
    pub seq_no: i64,
    pub event_id: String,
    pub event_kind: String,
    pub direction: SyncFeedDirection,
    pub severity: SyncFeedSeverity,
    pub action_state: SyncFeedActionState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dedup_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peer_device_id: Option<DeviceId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contract_id: Option<ContractId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mapping_label: Option<String>,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    pub payload_json: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct AuditEventRecord {
    pub seq_no: i64,
    pub audit_event_id: String,
    pub category: String,
    pub action: String,
    pub actor: String,
    pub details_json: String,
    pub occurred_at: DateTime<Utc>,
}
