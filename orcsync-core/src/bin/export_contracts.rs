//! Deterministic exporter for `spec/contracts/management.schema.json` and
//! `spec/contracts/management_golden.json` (ADR-0004).
//!
//! Run from `orcsync-core/` via:
//!   cargo run --features contract-schema --bin export_contracts
//!   cargo run --features contract-schema --bin export_contracts -- --check

use chrono::{DateTime, TimeZone, Utc};
use orcsync_core::contracts::{
    ContractDocument, ReceivingCapabilityManifest, SourceMappingOffer, TargetMappingTerms,
    TargetOperationalStatus, CURRENT_CONTRACT_SCHEMA_VERSION, CURRENT_PROTOCOL_VERSION,
};
use orcsync_core::discovery::DiscoveryRunSummary;
use orcsync_core::domain::{
    ArchiveEntryId, ArchiveEntryState, AvailabilityState, CollectionId, CollisionPolicy,
    ContentDigest, ContractId, ContractState, CoreError, DeliveryId, DeliveryState, DeviceId,
    DurabilityGuarantee, ErrorCode, ExtractedMetadata, FileId, MappingId, MetadataFieldValue,
    MetadataProvenance, MigrationItemClassification, MigrationItemState, MigrationJobId,
    MigrationJobStatus, MissingMetadataPolicy, NaiveTimestampPolicy, NetworkTransportKind,
    PeerReachabilityState, PreservedTimestamp, RefreshItemState, RefreshRequestId,
    RefreshRequestStatus, RenameHandlingPolicy, ScanOutcome, ScanRunId, SchedulePolicy,
    SchedulerConfig, SchedulerStatusSummary, SelectionStartMode, SpoolObjectId,
    SyncFeedActionState, SyncFeedDirection, SyncFeedFilter, SyncFeedSeverity, SyncRunPhase,
    TargetNamingPolicy, TargetPlatform, TokenId, VersionId,
};
use orcsync_core::identity::{
    PairingOffer, PairingOfferV2, PendingPairingMode, PendingPairingRequest, PendingPairingStatus,
};
use orcsync_core::logging::RuntimeLogEntry;
use orcsync_core::management::{
    AgentDiagnosticsReport, AuthenticatedManagementEnvelope, ContractRefreshStatusSummary,
    CoreEventPayload, EphemeralPeerEndpointEntry, ManagementRequest, ManagementResponse,
    PeerDirectCredentialsSummary, ReceivedDestinationSummary, SequencedManagementEvent,
    SourceCollectionOverview,
};
use orcsync_core::migration::{
    ContractMigrationStatusSummary, MigrationItemSummary, MigrationJobSummary,
};
use orcsync_core::observation::{ScanAndCaptureOptions, ScanSummary};
use orcsync_core::persistence::{
    ArchiveEntryRecord, AuditEventRecord, ContractLocalRoutingPolicyRecord,
    ContractProgressSummary, ContractRefreshItemRecord, ContractRefreshRequestRecord,
    DeliveryRecord, FileTypeMappingRecord, IndexedFileRecord, OrganizationPresetRecord,
    StoredContractRevision, SyncFeedEventRecord, TrustedPeerRecord,
};
use orcsync_core::platform::PeerDiscoveryBeacon;
use orcsync_core::routing::{RoutingDecision, RoutingRule, CURRENT_ROUTING_TEMPLATE_VERSION};
use orcsync_core::scheduler::PeerReachabilitySnapshot;
use orcsync_core::transfer::{ActiveTransferSnapshot, TransferRunSummary};
use schemars::{schema_for, JsonSchema};
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

#[derive(JsonSchema)]
#[allow(dead_code)]
struct ManagementContractBundle {
    envelope: AuthenticatedManagementEnvelope,
    request: ManagementRequest,
    response: ManagementResponse,
    event: SequencedManagementEvent,
    network_transport: NetworkTransportKind,
    scheduler_config: SchedulerConfig,
}

#[derive(Serialize)]
struct GoldenBundle {
    schema_version: u32,
    command_response_map: BTreeMap<String, String>,
    requests: Vec<Value>,
    responses: Vec<Value>,
    events: Vec<Value>,
}

fn fixed_dt() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 1, 12, 0, 0).unwrap()
}

fn sample_digest() -> ContentDigest {
    ContentDigest::blake3_from_bytes(b"orcsync-golden-sample")
}

fn sample_routing_rule() -> RoutingRule {
    RoutingRule {
        template_version: CURRENT_ROUTING_TEMPLATE_VERSION,
        template: "{category}/{yyyy}-{mm}/{filename}".to_string(),
        primary_timestamp_field: "exif.capture_time".to_string(),
        fallback_timestamp_fields: vec!["fs.mtime".to_string(), "fs.created".to_string()],
        naive_timestamp_policy: NaiveTimestampPolicy::AssumeUtc,
        calendar_timezone: "UTC".to_string(),
        missing_metadata_policy: MissingMetadataPolicy::RouteToFallbackDir(
            "{category}/UNSORTED/{filename}".to_string(),
        ),
        category_overrides: BTreeMap::from([(
            "PHOTO".to_string(),
            "Photos/{yyyy}/{mm}/{filename}".to_string(),
        )]),
    }
}

fn sample_metadata() -> ExtractedMetadata {
    let dt = fixed_dt();
    let mut fields = BTreeMap::new();
    fields.insert(
        "exif.capture_time".to_string(),
        MetadataFieldValue {
            provenance: MetadataProvenance::ExifCaptureTime,
            extractor_version: 1,
            timestamp: Some(PreservedTimestamp::from_utc(dt)),
            text: None,
        },
    );
    fields.insert(
        "exif.camera_model".to_string(),
        MetadataFieldValue {
            provenance: MetadataProvenance::ExifCameraModel,
            extractor_version: 1,
            timestamp: None,
            text: Some("Pixel 6".to_string()),
        },
    );
    ExtractedMetadata {
        extractor_version: 1,
        detected_mime: Some("image/jpeg".to_string()),
        container_format: Some("jpeg".to_string()),
        fields,
        extraction_warnings: Vec::new(),
    }
}

fn sample_contract_doc() -> ContractDocument {
    let cid = ContractId::new("ctr_sample_1").unwrap();
    let map_id = MappingId::new("map_1").unwrap();
    let mut target_terms = BTreeMap::new();
    target_terms.insert(
        map_id.clone(),
        TargetMappingTerms {
            mapping_id: map_id.clone(),
            routing_rule: None,
            naming_policy: TargetNamingPolicy::default(),
            required_guarantees: BTreeSet::from([DurabilityGuarantee::AtomicVisibility]),
            max_accepted_file_bytes: Some(500 * 1024 * 1024),
        },
    );
    ContractDocument {
        schema_version: CURRENT_CONTRACT_SCHEMA_VERSION,
        protocol_version: CURRENT_PROTOCOL_VERSION,
        contract_id: cid,
        revision: 1,
        source_device_id: DeviceId::new("dev_source_1").unwrap(),
        target_device_id: DeviceId::new("dev_target_1").unwrap(),
        expires_at: Some(fixed_dt()),
        source_mappings: vec![SourceMappingOffer {
            mapping_id: map_id,
            label: "Camera".to_string(),
            selection_start_mode: SelectionStartMode::IncludeExisting,
            rename_policy: RenameHandlingPolicy::CreateNewEntry,
            include_extensions: vec!["jpg".to_string(), "mp4".to_string()],
            max_file_bytes: Some(500 * 1024 * 1024),
            offered_metadata_fields: vec![
                "exif.capture_time".to_string(),
                "fs.mtime".to_string(),
            ],
        }],
        target_terms,
    }
}

fn sample_stored_contract() -> StoredContractRevision {
    let doc = sample_contract_doc();
    let doc_json = serde_json::to_string(&doc).unwrap();
    StoredContractRevision {
        contract_id: doc.contract_id.clone(),
        revision: doc.revision,
        source_device_id: doc.source_device_id.clone(),
        target_device_id: doc.target_device_id.clone(),
        document_json: doc_json,
        document_digest: sample_digest(),
        state: ContractState::Active,
        source_approved_at: Some(fixed_dt()),
        target_approved_at: Some(fixed_dt()),
        source_confirmed_at: Some(fixed_dt()),
        activated_at_seq_no: 42,
        updated_at: fixed_dt(),
        local_alias: Some("Camera Backup".to_string()),
    }
}

fn sample_trusted_peer() -> TrustedPeerRecord {
    TrustedPeerRecord {
        device_id: DeviceId::new("dev_peer_1").unwrap(),
        display_name: "Ubuntu Desktop".to_string(),
        local_alias: Some("Workstation".to_string()),
        cert_pem: "-----BEGIN CERTIFICATE-----\nSAMPLE\n-----END CERTIFICATE-----".to_string(),
        cert_fingerprint_blake3: "a".repeat(64),
        endpoint_addr: Some("192.168.1.10:49210".to_string()),
        paired_at: fixed_dt(),
        revoked: false,
        capabilities_json: Some("{}".to_string()),
        capabilities_generation: 1,
    }
}

fn sample_migration_job() -> MigrationJobSummary {
    MigrationJobSummary {
        job_id: MigrationJobId::new("mig_1").unwrap(),
        contract_id: ContractId::new("ctr_sample_1").unwrap(),
        target_policy_seq: 2,
        target_destination_root: "/home/user/Pictures".to_string(),
        status: MigrationJobStatus::Migrating,
        total_entries: 100,
        already_in_place_count: 10,
        movable_count: 90,
        moved_count: 45,
        missing_count: 0,
        conflict_count: 1,
        unroutable_count: 0,
        failed_count: 0,
        acknowledged_count: 0,
        bytes_total: 1024 * 1024 * 50,
        bytes_migrated: 1024 * 1024 * 25,
        current_file_name: Some("IMG_0001.jpg".to_string()),
        last_error: None,
        started_at: fixed_dt(),
        updated_at: fixed_dt(),
        completed_at: None,
    }
}

fn sample_migration_status() -> ContractMigrationStatusSummary {
    ContractMigrationStatusSummary {
        contract_id: ContractId::new("ctr_sample_1").unwrap(),
        sync_state: "migrating".to_string(),
        job: Some(sample_migration_job()),
    }
}

fn sample_archive_entry() -> ArchiveEntryRecord {
    ArchiveEntryRecord {
        archive_entry_id: ArchiveEntryId::new("arc_1").unwrap(),
        delivery_id: DeliveryId::new("dlv_1").unwrap(),
        source_device_id: DeviceId::new("dev_source_1").unwrap(),
        contract_id: ContractId::new("ctr_sample_1").unwrap(),
        contract_revision: 1,
        contract_digest: sample_digest(),
        mapping_id: MappingId::new("map_1").unwrap(),
        source_relative_path: "DCIM/IMG_0001.jpg".to_string(),
        captured_version_id: VersionId::new("ver_1").unwrap(),
        routed_relative_path: "PHOTO/2026-12/IMG_0001.jpg".to_string(),
        byte_len: 4096,
        content_digest: sample_digest(),
        metadata: sample_metadata(),
        recovery_record_ref: "arc_1.json".to_string(),
        committed_at: fixed_dt(),
        storage_root: "/home/user/Pictures".to_string(),
        policy_seq: Some(1),
        migrated_at: None,
        refreshed_at: None,
        entry_state: ArchiveEntryState::Active,
        superseded_by_entry_id: None,
        missing_acknowledged_at: None,
        provenance_hops: vec![DeviceId::new("dev_source_1").unwrap()],
    }
}

fn sample_sync_feed_event() -> SyncFeedEventRecord {
    SyncFeedEventRecord {
        seq_no: 1,
        event_id: "fev_1".to_string(),
        event_kind: "transfer_batch_received".to_string(),
        direction: SyncFeedDirection::Incoming,
        severity: SyncFeedSeverity::Success,
        action_state: SyncFeedActionState::None,
        dedup_key: None,
        peer_device_id: Some(DeviceId::new("dev_peer_1").unwrap()),
        contract_id: Some(ContractId::new("ctr_sample_1").unwrap()),
        mapping_label: Some("Camera".to_string()),
        title: "Received 4 files".to_string(),
        detail: Some("Saved cleanly • BLAKE3 verified".to_string()),
        payload_json: "{\"files_count\":4,\"total_bytes\":16384}".to_string(),
        created_at: fixed_dt(),
        updated_at: fixed_dt(),
    }
}

fn sample_refresh_request() -> ContractRefreshRequestRecord {
    ContractRefreshRequestRecord {
        refresh_request_id: RefreshRequestId::new("rfr_1").unwrap(),
        contract_id: ContractId::new("ctr_sample_1").unwrap(),
        contract_revision: 1,
        peer_device_id: DeviceId::new("dev_source_1").unwrap(),
        direction: "receiver_requested".to_string(),
        status: RefreshRequestStatus::InProgress,
        total_requested: 2,
        available_on_sender: 1,
        refreshed_count: 1,
        unavailable_on_sender: 0,
        modified_on_sender: 1,
        last_error: None,
        created_at: fixed_dt(),
        updated_at: fixed_dt(),
        completed_at: None,
    }
}

fn sample_refresh_item() -> ContractRefreshItemRecord {
    ContractRefreshItemRecord {
        refresh_request_id: RefreshRequestId::new("rfr_1").unwrap(),
        archive_entry_id: ArchiveEntryId::new("arc_1").unwrap(),
        original_delivery_id: DeliveryId::new("dlv_1").unwrap(),
        mapping_id: MappingId::new("map_1").unwrap(),
        expected_content_digest: sample_digest(),
        expected_byte_len: 4096,
        refresh_delivery_id: Some(DeliveryId::new("dlv_rfr_1").unwrap()),
        state: RefreshItemState::Refreshed,
        error_message: None,
        updated_at: fixed_dt(),
    }
}

/// Compiler-enforced exhaustive mapping from every `ManagementRequest` variant
/// to the exact `ManagementResponse` `status` tag returned on success.
fn expected_response_status(req: &ManagementRequest) -> &'static str {
    match req {
        ManagementRequest::GetDiagnostics => "diagnostics",
        ManagementRequest::GetPairingOffer { .. } => "pairing_offer",
        ManagementRequest::StartPairingSessionV2 { .. } => "pairing_offer_v2",
        ManagementRequest::CancelPairingSessionV2 => "pairing_session_cancelled",
        ManagementRequest::ListPendingPairingRequests => "pending_pairing_requests",
        ManagementRequest::ApprovePendingPairing { .. } => "peer_paired",
        ManagementRequest::RejectPendingPairing { .. } => "pending_pairing_rejected",
        ManagementRequest::InitiateQrPairingV2 { .. } => "outbound_pairing_initiated",
        ManagementRequest::InitiateSasPairingV2 { .. } => "outbound_pairing_initiated",
        ManagementRequest::PollOutboundPairingV2 { .. } => "outbound_pairing_status",
        ManagementRequest::ApprovePeerPairing { .. } => "peer_paired",
        ManagementRequest::RevokePeerTrust { .. } => "peer_revoked",
        ManagementRequest::DeleteTrustedPeer { .. } => "peer_deleted",
        ManagementRequest::ListTrustedPeers => "trusted_peers",
        ManagementRequest::RotateDeviceCredentials => "credentials_rotated",
        ManagementRequest::RevokeManagementToken { .. } => "token_revoked",
        ManagementRequest::RegisterLocalSourceCollection { .. } => "source_collection_registered",
        ManagementRequest::ListSourceCollections => "source_collections",
        ManagementRequest::ListIndexedFiles { .. } => "indexed_files",
        ManagementRequest::QueryPeerCapabilities { .. } => "peer_capabilities",
        ManagementRequest::ListContracts => "contracts",
        ManagementRequest::SubmitProposalToPeer { .. } => "contract_revision",
        ManagementRequest::SyncAndConfirmContractWithPeer { .. } => "contract_revision",
        ManagementRequest::PreviewRouting { .. } => "routing_preview",
        ManagementRequest::ListFileTypeMappings => "file_type_mappings",
        ManagementRequest::UpsertFileTypeMapping { .. } => "file_type_mapping",
        ManagementRequest::DeleteFileTypeMapping { .. } => "file_type_mapping_deleted",
        ManagementRequest::RestoreDefaultFileTypeMappings => "file_type_mappings",
        ManagementRequest::ListOrganizationPresets => "organization_presets",
        ManagementRequest::UpsertOrganizationPreset { .. } => "organization_preset",
        ManagementRequest::DeleteOrganizationPreset { .. } => "organization_preset_deleted",
        ManagementRequest::RestoreDefaultOrganizationPresets => "organization_presets",
        ManagementRequest::GetContractLocalPolicy { .. } => "contract_local_policy",
        ManagementRequest::UpdateContractLocalPolicy { .. } => "contract_local_policy",
        ManagementRequest::ProposeContract { .. } => "contract_revision",
        ManagementRequest::TargetApproveContract { .. } => "contract_revision",
        ManagementRequest::TargetRejectContract { .. } => "contract_revision",
        ManagementRequest::SourceConfirmContract { .. } => "contract_revision",
        ManagementRequest::TargetActivateConfirmedContract { .. } => "contract_revision",
        ManagementRequest::PauseContract { .. } => "contract_revision",
        ManagementRequest::ResumeContract { .. } => "contract_revision",
        ManagementRequest::RevokeContract { .. } => "contract_revision",
        ManagementRequest::DeleteContract { .. } => "contract_deleted",
        ManagementRequest::ReconcilePeerContracts { .. } => "contracts_reconciled",
        ManagementRequest::DiscoverLanPeers { .. } => "lan_peers_discovered",
        ManagementRequest::SetLanDiscoveryResponder { .. } => "lan_discovery_responder_state",
        ManagementRequest::ListDiscoveredPeers => "discovered_peers",
        ManagementRequest::GetActiveTransfers => "active_transfers",
        ManagementRequest::CancelActiveTransfers => "active_transfers_cancelled",
        ManagementRequest::RunScanAndCapture { .. } => "scan_completed",
        ManagementRequest::RunLocalIngestion { .. } => "transfer_completed",
        ManagementRequest::RunRemoteIngestion { .. } => "transfer_completed",
        ManagementRequest::GetContractProgress { .. } => "contract_progress",
        ManagementRequest::ListDeliveries { .. } => "deliveries",
        ManagementRequest::ListArchiveCatalog => "archive_catalog",
        ManagementRequest::QueryReceivedDestinationSummaries => "received_destination_summaries",
        ManagementRequest::ExportArchiveEntry { .. } => "archive_entry_exported",
        ManagementRequest::EvictSpoolObject { .. } => "spool_evicted",
        ManagementRequest::QueryAuditEvents { .. } => "audit_events",
        ManagementRequest::GetRecentLogs { .. } => "recent_logs",
        ManagementRequest::UpdateDisplayName { .. } => "display_name_updated",
        ManagementRequest::UpdatePeerEndpoint { .. } => "peer_endpoint_updated",
        ManagementRequest::SetPeerAlias { .. } => "peer_alias_updated",
        ManagementRequest::SetContractAlias { .. } => "contract_alias_updated",
        ManagementRequest::AcknowledgeMissingEntries { .. } => "migration_status",
        ManagementRequest::FetchPeerContractRevision { .. } => "peer_contract_revision",
        ManagementRequest::GetContractBindings { .. } => "contract_bindings",
        ManagementRequest::UpdateContractTargetRoot { .. } => "contract_target_root_updated",
        ManagementRequest::ValidateContractDestination { .. } => "migration_status",
        ManagementRequest::CancelContractMigration { .. } => "migration_status",
        ManagementRequest::GetContractMigrationStatus { .. } => "migration_status",
        ManagementRequest::ListMigrationStatuses => "migration_statuses",
        ManagementRequest::RequestContractRefresh { .. } => "refresh_status",
        ManagementRequest::GetContractRefreshStatus { .. } => "refresh_status",
        ManagementRequest::GetDefaultDestinationRoot => "default_destination_root",
        ManagementRequest::SetDefaultDestinationRoot { .. } => "default_destination_root",
        ManagementRequest::ResolveSafSubfolder { .. } => "saf_subfolder_resolved",
        ManagementRequest::SetEphemeralPeerEndpoint { .. } => "ephemeral_peer_endpoint_updated",
        ManagementRequest::ClearEphemeralPeerEndpoints { .. } => "ephemeral_peer_endpoints_cleared",
        ManagementRequest::ListEphemeralPeerEndpoints => "ephemeral_peer_endpoints",
        ManagementRequest::GetOrCreateDirectLinkCredentials => "direct_link_credentials",
        ManagementRequest::RotateDirectLinkCredentials => "direct_link_credentials",
        ManagementRequest::SavePeerDirectCredentials { .. } => "peer_direct_credentials_saved",
        ManagementRequest::GetPeerDirectCredentials { .. } => "peer_direct_credentials",
        ManagementRequest::ListPeerDirectCredentialIds => "peer_direct_credential_ids",
        ManagementRequest::AnnounceDirectPresence { .. } => "direct_presence_announced",
        ManagementRequest::QuerySyncFeed { .. } => "sync_feed_page",
        ManagementRequest::DismissFeedEvent { .. } => "sync_feed_event_updated",
        ManagementRequest::ExportDatabaseBackup { .. } => "database_backup_exported",
        ManagementRequest::ImportDatabaseBackup { .. } => "database_backup_imported",
        ManagementRequest::SubscribeEvents { .. } => "event_subscription_started",
        ManagementRequest::GetSchedulerStatus => "scheduler_status",
        ManagementRequest::UpdateSchedulerConfig { .. } => "scheduler_status",
        ManagementRequest::TriggerSyncNow { .. } => "sync_triggered",
        ManagementRequest::TriggerSyncAll => "sync_all_triggered",
        ManagementRequest::NotifyNetworkState { .. } => "scheduler_acknowledged",
        ManagementRequest::SetAppForeground { .. } => "scheduler_acknowledged",
        ManagementRequest::NotifySourceHint { .. } => "scheduler_acknowledged",
        ManagementRequest::ShutdownDaemon => "daemon_shutting_down",
    }
}

/// Compiler-enforced exhaustive response variant discriminant counter/validator.
fn response_variant_name(resp: &ManagementResponse) -> &'static str {
    match resp {
        ManagementResponse::Diagnostics(_) => "diagnostics",
        ManagementResponse::PairingOffer(_) => "pairing_offer",
        ManagementResponse::PairingOfferV2(_) => "pairing_offer_v2",
        ManagementResponse::PairingSessionCancelled => "pairing_session_cancelled",
        ManagementResponse::PendingPairingRequests { .. } => "pending_pairing_requests",
        ManagementResponse::PendingPairingRejected { .. } => "pending_pairing_rejected",
        ManagementResponse::OutboundPairingInitiated { .. } => "outbound_pairing_initiated",
        ManagementResponse::OutboundPairingStatus { .. } => "outbound_pairing_status",
        ManagementResponse::PeerPaired(_) => "peer_paired",
        ManagementResponse::PeerRevoked => "peer_revoked",
        ManagementResponse::PeerDeleted { .. } => "peer_deleted",
        ManagementResponse::TrustedPeers { .. } => "trusted_peers",
        ManagementResponse::CredentialsRotated { .. } => "credentials_rotated",
        ManagementResponse::TokenRevoked => "token_revoked",
        ManagementResponse::SourceCollectionRegistered(_) => "source_collection_registered",
        ManagementResponse::SourceCollections { .. } => "source_collections",
        ManagementResponse::IndexedFiles { .. } => "indexed_files",
        ManagementResponse::PeerCapabilities { .. } => "peer_capabilities",
        ManagementResponse::Contracts { .. } => "contracts",
        ManagementResponse::RoutingPreview(_) => "routing_preview",
        ManagementResponse::FileTypeMappings { .. } => "file_type_mappings",
        ManagementResponse::FileTypeMapping(_) => "file_type_mapping",
        ManagementResponse::FileTypeMappingDeleted { .. } => "file_type_mapping_deleted",
        ManagementResponse::OrganizationPresets { .. } => "organization_presets",
        ManagementResponse::OrganizationPreset(_) => "organization_preset",
        ManagementResponse::OrganizationPresetDeleted { .. } => "organization_preset_deleted",
        ManagementResponse::ContractLocalPolicy { .. } => "contract_local_policy",
        ManagementResponse::ContractRevision(_) => "contract_revision",
        ManagementResponse::ScanCompleted(_) => "scan_completed",
        ManagementResponse::TransferCompleted(_) => "transfer_completed",
        ManagementResponse::ContractProgress(_) => "contract_progress",
        ManagementResponse::Deliveries { .. } => "deliveries",
        ManagementResponse::ArchiveCatalog { .. } => "archive_catalog",
        ManagementResponse::ReceivedDestinationSummaries { .. } => {
            "received_destination_summaries"
        }
        ManagementResponse::ArchiveEntryExported(_) => "archive_entry_exported",
        ManagementResponse::SpoolEvicted { .. } => "spool_evicted",
        ManagementResponse::AuditEvents { .. } => "audit_events",
        ManagementResponse::RecentLogs { .. } => "recent_logs",
        ManagementResponse::DisplayNameUpdated { .. } => "display_name_updated",
        ManagementResponse::PeerEndpointUpdated(_) => "peer_endpoint_updated",
        ManagementResponse::PeerAliasUpdated { .. } => "peer_alias_updated",
        ManagementResponse::ContractAliasUpdated { .. } => "contract_alias_updated",
        ManagementResponse::PeerContractRevision { .. } => "peer_contract_revision",
        ManagementResponse::ContractBindings { .. } => "contract_bindings",
        ManagementResponse::ContractTargetRootUpdated { .. } => "contract_target_root_updated",
        ManagementResponse::MigrationStatus { .. } => "migration_status",
        ManagementResponse::MigrationStatuses { .. } => "migration_statuses",
        ManagementResponse::RefreshStatus(_) => "refresh_status",
        ManagementResponse::DefaultDestinationRoot { .. } => "default_destination_root",
        ManagementResponse::SafSubfolderResolved { .. } => "saf_subfolder_resolved",
        ManagementResponse::ContractDeleted { .. } => "contract_deleted",
        ManagementResponse::ContractsReconciled { .. } => "contracts_reconciled",
        ManagementResponse::LanPeersDiscovered(_) => "lan_peers_discovered",
        ManagementResponse::LanDiscoveryResponderState { .. } => "lan_discovery_responder_state",
        ManagementResponse::DiscoveredPeers { .. } => "discovered_peers",
        ManagementResponse::ActiveTransfers { .. } => "active_transfers",
        ManagementResponse::ActiveTransfersCancelled { .. } => "active_transfers_cancelled",
        ManagementResponse::EphemeralPeerEndpointUpdated { .. } => {
            "ephemeral_peer_endpoint_updated"
        }
        ManagementResponse::EphemeralPeerEndpointsCleared { .. } => {
            "ephemeral_peer_endpoints_cleared"
        }
        ManagementResponse::EphemeralPeerEndpoints { .. } => "ephemeral_peer_endpoints",
        ManagementResponse::DirectLinkCredentials { .. } => "direct_link_credentials",
        ManagementResponse::PeerDirectCredentialsSaved { .. } => "peer_direct_credentials_saved",
        ManagementResponse::PeerDirectCredentials { .. } => "peer_direct_credentials",
        ManagementResponse::PeerDirectCredentialIds { .. } => "peer_direct_credential_ids",
        ManagementResponse::DirectPresenceAnnounced { .. } => "direct_presence_announced",
        ManagementResponse::SyncFeedPage { .. } => "sync_feed_page",
        ManagementResponse::SyncFeedEventUpdated(_) => "sync_feed_event_updated",
        ManagementResponse::DatabaseBackupExported { .. } => "database_backup_exported",
        ManagementResponse::DatabaseBackupImported { .. } => "database_backup_imported",
        ManagementResponse::EventSubscriptionStarted { .. } => "event_subscription_started",
        ManagementResponse::SchedulerStatus { .. } => "scheduler_status",
        ManagementResponse::SyncTriggered { .. } => "sync_triggered",
        ManagementResponse::SyncAllTriggered { .. } => "sync_all_triggered",
        ManagementResponse::SchedulerAcknowledged => "scheduler_acknowledged",
        ManagementResponse::DaemonShuttingDown => "daemon_shutting_down",
        ManagementResponse::Error(_) => "error",
    }
}

fn build_all_golden_requests() -> Vec<ManagementRequest> {
    let cid = ContractId::new("ctr_sample_1").unwrap();
    let col_id = CollectionId::new("col_1").unwrap();
    let dev_id = DeviceId::new("dev_peer_1").unwrap();
    let map_id = MappingId::new("map_1").unwrap();
    let arc_id = ArchiveEntryId::new("arc_1").unwrap();
    let spool_id = SpoolObjectId::new("spl_1").unwrap();
    let tok_id = TokenId::new("tok_1").unwrap();
    let doc = sample_contract_doc();
    let rule = sample_routing_rule();

    vec![
        ManagementRequest::GetDiagnostics,
        ManagementRequest::GetPairingOffer {
            endpoint_addr: Some("192.168.1.10:49210".to_string()),
        },
        ManagementRequest::StartPairingSessionV2 {
            endpoint_addr: Some("192.168.1.10:49210".to_string()),
            ttl_secs: Some(300),
        },
        ManagementRequest::CancelPairingSessionV2,
        ManagementRequest::ListPendingPairingRequests,
        ManagementRequest::ApprovePendingPairing {
            request_id: "prq_1".to_string(),
        },
        ManagementRequest::RejectPendingPairing {
            request_id: "prq_1".to_string(),
        },
        ManagementRequest::InitiateQrPairingV2 {
            offer: PairingOfferV2 {
                version: 2,
                device_id: dev_id.clone(),
                display_name: "Ubuntu Desktop".to_string(),
                endpoint_addr: "192.168.1.10:49210".to_string(),
                cert_fingerprint_blake3: "a".repeat(64),
                pairing_token: "b".repeat(32),
                expires_at: fixed_dt(),
            },
        },
        ManagementRequest::InitiateSasPairingV2 {
            endpoint_addr: "192.168.1.10:49210".to_string(),
        },
        ManagementRequest::PollOutboundPairingV2 {
            endpoint_addr: "192.168.1.10:49210".to_string(),
            expected_fingerprint_blake3: "a".repeat(64),
            request_id: "prq_1".to_string(),
            peer_device_id: dev_id.clone(),
            peer_display_name: "Ubuntu Desktop".to_string(),
            peer_cert_pem: "-----BEGIN CERTIFICATE-----\nSAMPLE\n-----END CERTIFICATE-----"
                .to_string(),
            auto_trust_on_approved: true,
        },
        ManagementRequest::ApprovePeerPairing {
            offer: PairingOffer {
                device_id: dev_id.clone(),
                display_name: "Ubuntu Desktop".to_string(),
                cert_pem: "-----BEGIN CERTIFICATE-----\nSAMPLE\n-----END CERTIFICATE-----"
                    .to_string(),
                cert_fingerprint_blake3: "a".repeat(64),
                endpoint_addr: Some("192.168.1.10:49210".to_string()),
            },
            expected_fingerprint_blake3: "a".repeat(64),
        },
        ManagementRequest::RevokePeerTrust {
            peer_device_id: dev_id.clone(),
        },
        ManagementRequest::DeleteTrustedPeer {
            peer_device_id: dev_id.clone(),
        },
        ManagementRequest::ListTrustedPeers,
        ManagementRequest::RotateDeviceCredentials,
        ManagementRequest::RevokeManagementToken { token_id: tok_id },
        ManagementRequest::RegisterLocalSourceCollection {
            label: "Camera".to_string(),
            path: "/home/user/DCIM".to_string(),
        },
        ManagementRequest::ListSourceCollections,
        ManagementRequest::ListIndexedFiles {
            collection_id: col_id.clone(),
        },
        ManagementRequest::QueryPeerCapabilities {
            peer_device_id: dev_id.clone(),
        },
        ManagementRequest::ListContracts,
        ManagementRequest::SubmitProposalToPeer {
            contract_id: cid.clone(),
            revision: 1,
        },
        ManagementRequest::SyncAndConfirmContractWithPeer {
            contract_id: cid.clone(),
            revision: 1,
        },
        ManagementRequest::PreviewRouting {
            rule: rule.clone(),
            naming_policy: TargetNamingPolicy::default(),
            source_relative_path: "DCIM/IMG_0001.jpg".to_string(),
            content_digest: sample_digest(),
            metadata: sample_metadata(),
            peer_name: Some("Pixel 6".to_string()),
            peer_id: Some("dev_source_1".to_string()),
            sync_name: Some("Camera".to_string()),
            sync_id: Some("ctr_sample_1".to_string()),
        },
        ManagementRequest::ListFileTypeMappings,
        ManagementRequest::UpsertFileTypeMapping {
            original_category_name: Some("PHOTO".to_string()),
            category_name: "PHOTO".to_string(),
            extensions: vec!["jpg".to_string(), "png".to_string()],
            mime_types: vec!["image/*".to_string()],
            sort_order: Some(10),
            reassign_conflicts: false,
        },
        ManagementRequest::DeleteFileTypeMapping {
            category_name: "RAW".to_string(),
        },
        ManagementRequest::RestoreDefaultFileTypeMappings,
        ManagementRequest::ListOrganizationPresets,
        ManagementRequest::UpsertOrganizationPreset {
            preset_id: Some("preset_custom_1".to_string()),
            name: "Camera Roll".to_string(),
            subtitle: "By year and month".to_string(),
            icon_key: "photo_camera".to_string(),
            default_destination_root: Some("/home/user/Pictures".to_string()),
            routing_rule: rule.clone(),
            max_accepted_file_bytes: Some(500 * 1024 * 1024),
            sort_order: Some(20),
        },
        ManagementRequest::DeleteOrganizationPreset {
            preset_id: "preset_custom_1".to_string(),
        },
        ManagementRequest::RestoreDefaultOrganizationPresets,
        ManagementRequest::GetContractLocalPolicy {
            contract_id: cid.clone(),
        },
        ManagementRequest::UpdateContractLocalPolicy {
            contract_id: cid.clone(),
            destination_root: Some("/home/user/Pictures".to_string()),
            preset_id: Some("preset_type_date".to_string()),
            routing_rule: Some(rule.clone()),
            share_layout_preview_with_sender: Some(true),
            collision_policy: Some(CollisionPolicy::RenameAndReplace),
        },
        ManagementRequest::ProposeContract {
            proposal: doc.clone(),
            local_source_bindings: BTreeMap::from([(map_id.clone(), col_id.clone())]),
        },
        ManagementRequest::TargetApproveContract {
            proposal: doc.clone(),
            target_terms: doc.target_terms.clone(),
            local_target_endpoints: BTreeMap::from([(
                map_id.clone(),
                "/home/user/Pictures".to_string(),
            )]),
            local_routing_rules: BTreeMap::from([(map_id.clone(), rule)]),
            preset_id: Some("preset_type_date".to_string()),
            share_layout_preview_with_sender: true,
            collision_policy: Some(CollisionPolicy::AddTimestamp),
        },
        ManagementRequest::TargetRejectContract {
            proposal: doc.clone(),
            reason: "Not needed".to_string(),
        },
        ManagementRequest::SourceConfirmContract {
            completed_doc: doc,
            expected_target_digest: sample_digest(),
        },
        ManagementRequest::TargetActivateConfirmedContract {
            contract_id: cid.clone(),
            revision: 1,
            confirmed_digest: sample_digest(),
        },
        ManagementRequest::PauseContract {
            contract_id: cid.clone(),
            revision: 1,
        },
        ManagementRequest::ResumeContract {
            contract_id: cid.clone(),
            revision: 1,
        },
        ManagementRequest::RevokeContract {
            contract_id: cid.clone(),
            revision: 1,
        },
        ManagementRequest::DeleteContract {
            contract_id: cid.clone(),
            revision: 1,
        },
        ManagementRequest::ReconcilePeerContracts {
            peer_device_id: Some(dev_id.clone()),
        },
        ManagementRequest::DiscoverLanPeers {
            timeout_ms: Some(1800),
            discovery_port: Some(42024),
        },
        ManagementRequest::SetLanDiscoveryResponder {
            enabled: true,
            discovery_port: Some(42024),
        },
        ManagementRequest::ListDiscoveredPeers,
        ManagementRequest::GetActiveTransfers,
        ManagementRequest::CancelActiveTransfers,
        ManagementRequest::RunScanAndCapture {
            collection_id: col_id,
            options: ScanAndCaptureOptions {
                force_content_verification: false,
                max_spool_bytes: 512 * 1024 * 1024,
                capture_enabled: true,
                rename_policy: RenameHandlingPolicy::CreateNewEntry,
                pause_capture_when_spool_full: true,
                direct_stream_no_spool: false,
                max_capture_entries: Some(250),
                max_capture_bytes: Some(256 * 1024 * 1024),
                reuse_cached_enumeration: true,
            },
        },
        ManagementRequest::RunLocalIngestion {
            contract_id: cid.clone(),
            revision: 1,
        },
        ManagementRequest::RunRemoteIngestion {
            target_addr: "192.168.1.10:49210".to_string(),
            contract_id: cid.clone(),
            revision: 1,
        },
        ManagementRequest::GetContractProgress {
            contract_id: cid.clone(),
            revision: 1,
        },
        ManagementRequest::ListDeliveries {
            contract_id: cid.clone(),
            revision: 1,
        },
        ManagementRequest::ListArchiveCatalog,
        ManagementRequest::QueryReceivedDestinationSummaries,
        ManagementRequest::ExportArchiveEntry {
            archive_entry_id: arc_id.clone(),
            destination_path: "/tmp/export/IMG_0001.jpg".to_string(),
        },
        ManagementRequest::EvictSpoolObject {
            spool_object_id: spool_id,
        },
        ManagementRequest::QueryAuditEvents { after_seq_no: 0 },
        ManagementRequest::GetRecentLogs {
            after_seq_no: 0,
            limit: Some(100),
        },
        ManagementRequest::UpdateDisplayName {
            display_name: "Pixel 6".to_string(),
        },
        ManagementRequest::UpdatePeerEndpoint {
            peer_device_id: dev_id.clone(),
            endpoint_addr: Some("192.168.1.10:49210".to_string()),
        },
        ManagementRequest::SetPeerAlias {
            peer_device_id: dev_id.clone(),
            alias: Some("Workstation".to_string()),
        },
        ManagementRequest::SetContractAlias {
            contract_id: cid.clone(),
            alias: Some("Camera Backup".to_string()),
        },
        ManagementRequest::AcknowledgeMissingEntries {
            contract_id: cid.clone(),
            archive_entry_ids: Some(vec![arc_id.clone()]),
        },
        ManagementRequest::FetchPeerContractRevision {
            contract_id: cid.clone(),
            revision: 1,
        },
        ManagementRequest::GetContractBindings {
            contract_id: cid.clone(),
        },
        ManagementRequest::UpdateContractTargetRoot {
            contract_id: cid.clone(),
            archive_root: "/home/user/Pictures".to_string(),
        },
        ManagementRequest::ValidateContractDestination {
            contract_id: cid.clone(),
            deep_verify: false,
            auto_migrate: true,
        },
        ManagementRequest::CancelContractMigration {
            contract_id: cid.clone(),
        },
        ManagementRequest::GetContractMigrationStatus {
            contract_id: cid.clone(),
            include_items: true,
        },
        ManagementRequest::ListMigrationStatuses,
        ManagementRequest::RequestContractRefresh {
            contract_id: cid.clone(),
            archive_entry_ids: Some(vec![arc_id]),
        },
        ManagementRequest::GetContractRefreshStatus { contract_id: cid },
        ManagementRequest::GetDefaultDestinationRoot,
        ManagementRequest::SetDefaultDestinationRoot {
            destination_root: "/home/user/ORCSync".to_string(),
        },
        ManagementRequest::ResolveSafSubfolder {
            root_uri: "content://com.android.externalstorage.documents/tree/primary%3ADocuments"
                .to_string(),
            subfolder_name: "Camera".to_string(),
        },
        ManagementRequest::SetEphemeralPeerEndpoint {
            peer_device_id: dev_id.clone(),
            endpoint_addr: "192.168.49.1:49210".to_string(),
        },
        ManagementRequest::ClearEphemeralPeerEndpoints {
            peer_device_id: Some(dev_id.clone()),
        },
        ManagementRequest::ListEphemeralPeerEndpoints,
        ManagementRequest::GetOrCreateDirectLinkCredentials,
        ManagementRequest::RotateDirectLinkCredentials,
        ManagementRequest::SavePeerDirectCredentials {
            peer_device_id: dev_id.clone(),
            ssid: "DIRECT-OR-A1B2C3D4".to_string(),
            passphrase: "SamplePassphrase1234".to_string(),
        },
        ManagementRequest::GetPeerDirectCredentials {
            peer_device_id: dev_id.clone(),
        },
        ManagementRequest::ListPeerDirectCredentialIds,
        ManagementRequest::AnnounceDirectPresence {
            target_host_ip: "192.168.49.1".to_string(),
            discovery_port: Some(42024),
        },
        ManagementRequest::QuerySyncFeed {
            before_seq: Some(100),
            limit: Some(30),
            filter: Some(SyncFeedFilter::All),
            peer_device_id: Some(dev_id),
            contract_id: Some(ContractId::new("ctr_sample_1").unwrap()),
        },
        ManagementRequest::DismissFeedEvent {
            event_id: "fev_1".to_string(),
        },
        ManagementRequest::ExportDatabaseBackup {
            include_history: false,
            passphrase: None,
            output_path: None,
        },
        ManagementRequest::ImportDatabaseBackup {
            backup_json: Some("{\"format_version\":1}".to_string()),
            input_path: None,
            passphrase: None,
        },
        ManagementRequest::SubscribeEvents {
            after_seq: Some(0),
        },
        ManagementRequest::GetSchedulerStatus,
        ManagementRequest::UpdateSchedulerConfig {
            config: SchedulerConfig::default(),
        },
        ManagementRequest::TriggerSyncNow {
            contract_id: ContractId::new("ctr_sample_1").unwrap(),
            revision: 1,
            await_completion: false,
        },
        ManagementRequest::TriggerSyncAll,
        ManagementRequest::NotifyNetworkState {
            online: true,
            transport: NetworkTransportKind::Wifi,
        },
        ManagementRequest::SetAppForeground { foreground: true },
        ManagementRequest::NotifySourceHint {
            collection_id: Some(CollectionId::new("col_1").unwrap()),
            tree_uri: Some(
                "content://com.android.externalstorage.documents/tree/primary%3ADCIM".to_string(),
            ),
        },
        ManagementRequest::ShutdownDaemon,
    ]
}

fn build_all_golden_responses() -> Vec<ManagementResponse> {
    let cid = ContractId::new("ctr_sample_1").unwrap();
    let col_id = CollectionId::new("col_1").unwrap();
    let dev_id = DeviceId::new("dev_peer_1").unwrap();
    let map_id = MappingId::new("map_1").unwrap();
    let peer = sample_trusted_peer();
    let doc = sample_contract_doc();
    let stored = sample_stored_contract();
    let rule = sample_routing_rule();
    let entry = sample_archive_entry();
    let mig_status = sample_migration_status();

    let source_overview = SourceCollectionOverview {
        collection_id: col_id.clone(),
        label: "Camera".to_string(),
        adapter_kind: "local_fs".to_string(),
        local_path: Some("/home/user/DCIM".to_string()),
        latest_generation: 3,
        indexed_files_count: 42,
        captured_versions_count: 42,
    };

    let preset = OrganizationPresetRecord {
        preset_id: "preset_type_date".to_string(),
        name: "Type & Date".to_string(),
        subtitle: "PHOTO / 2026-12".to_string(),
        icon_key: "perm_media".to_string(),
        default_destination_root: Some("/home/user/Pictures".to_string()),
        routing_rule: rule.clone(),
        max_accepted_file_bytes: Some(500 * 1024 * 1024),
        sort_order: 30,
        created_at: fixed_dt(),
        updated_at: fixed_dt(),
    };

    let ftm = FileTypeMappingRecord {
        category_name: "PHOTO".to_string(),
        extensions: vec!["jpg".to_string(), "png".to_string()],
        mime_types: vec!["image/*".to_string()],
        is_system_fallback: false,
        sort_order: 10,
        updated_at: fixed_dt(),
    };

    vec![
        ManagementResponse::Diagnostics(AgentDiagnosticsReport {
            device_id: DeviceId::new("dev_local_1").unwrap(),
            display_name: "Ubuntu Desktop".to_string(),
            cert_fingerprint_blake3: "a".repeat(64),
            peer_listen_addr: Some("192.168.1.10:49210".to_string()),
            platform: TargetPlatform::Ubuntu,
            observation_limitation_notice: "Captures observed versions only.".to_string(),
            total_spool_bytes: 1024,
            max_spool_bytes: 512 * 1024 * 1024,
            available_archive_bytes: Some(10 * 1024 * 1024 * 1024),
            active_contracts_count: 2,
            trusted_peers_count: 1,
            archive_entries_count: 42,
            schedule_policy: SchedulePolicy::default(),
            core_version: env!("CARGO_PKG_VERSION").to_string(),
            default_destination_root: Some("/home/user/ORCSync".to_string()),
            default_destination_is_configured: true,
            default_destination_is_app_private: false,
            require_saf_targets_only: false,
            watcher_active_collections: 1,
        }),
        ManagementResponse::PairingOffer(PairingOffer {
            device_id: dev_id.clone(),
            display_name: "Ubuntu Desktop".to_string(),
            cert_pem: "-----BEGIN CERTIFICATE-----\nSAMPLE\n-----END CERTIFICATE-----".to_string(),
            cert_fingerprint_blake3: "a".repeat(64),
            endpoint_addr: Some("192.168.1.10:49210".to_string()),
        }),
        ManagementResponse::PairingOfferV2(PairingOfferV2 {
            version: 2,
            device_id: dev_id.clone(),
            display_name: "Ubuntu Desktop".to_string(),
            endpoint_addr: "192.168.1.10:49210".to_string(),
            cert_fingerprint_blake3: "a".repeat(64),
            pairing_token: "b".repeat(32),
            expires_at: fixed_dt(),
        }),
        ManagementResponse::PairingSessionCancelled,
        ManagementResponse::PendingPairingRequests {
            items: vec![PendingPairingRequest {
                request_id: "prq_1".to_string(),
                mode: PendingPairingMode::QrToken,
                peer_device_id: dev_id.clone(),
                peer_display_name: "Pixel 6".to_string(),
                peer_cert_pem: "-----BEGIN CERTIFICATE-----\nSAMPLE\n-----END CERTIFICATE-----"
                    .to_string(),
                peer_cert_fingerprint_blake3: "c".repeat(64),
                peer_endpoint_addr: Some("192.168.1.25:49210".to_string()),
                sas_code: "123456".to_string(),
                status: PendingPairingStatus::Pending,
                created_at: fixed_dt(),
                expires_at: fixed_dt(),
            }],
        },
        ManagementResponse::PendingPairingRejected {
            request_id: "prq_1".to_string(),
        },
        ManagementResponse::OutboundPairingInitiated {
            request_id: "prq_1".to_string(),
            sas_code: "123456".to_string(),
            peer_device_id: dev_id.clone(),
            peer_display_name: "Ubuntu Desktop".to_string(),
            peer_cert_pem: "-----BEGIN CERTIFICATE-----\nSAMPLE\n-----END CERTIFICATE-----"
                .to_string(),
            peer_cert_fingerprint_blake3: "a".repeat(64),
            endpoint_addr: "192.168.1.10:49210".to_string(),
            already_trusted: false,
        },
        ManagementResponse::OutboundPairingStatus {
            request_id: "prq_1".to_string(),
            pairing_status: PendingPairingStatus::Approved,
            paired_peer: Some(peer.clone()),
        },
        ManagementResponse::PeerPaired(peer.clone()),
        ManagementResponse::PeerRevoked,
        ManagementResponse::PeerDeleted {
            peer_device_id: dev_id.clone(),
        },
        ManagementResponse::TrustedPeers {
            items: vec![peer.clone()],
        },
        ManagementResponse::CredentialsRotated {
            new_fingerprint_blake3: "d".repeat(64),
            key_generation: 2,
        },
        ManagementResponse::TokenRevoked,
        ManagementResponse::SourceCollectionRegistered(source_overview.clone()),
        ManagementResponse::SourceCollections {
            items: vec![source_overview],
        },
        ManagementResponse::IndexedFiles {
            items: vec![IndexedFileRecord {
                file_id: FileId::new("fil_1").unwrap(),
                collection_id: col_id.clone(),
                provider_ref: "DCIM/IMG_0001.jpg".to_string(),
                provider_identity: Some("ino:12345".to_string()),
                relative_path: "DCIM/IMG_0001.jpg".to_string(),
                file_name: "IMG_0001.jpg".to_string(),
                byte_len: 4096,
                change_indicator: Some("4096:1700000000".to_string()),
                metadata: sample_metadata(),
                content_digest: Some(sample_digest()),
                last_observed_generation: 3,
                availability_state: AvailabilityState::Available,
                updated_at: fixed_dt(),
            }],
        },
        ManagementResponse::PeerCapabilities {
            target_device_id: dev_id.clone(),
            manifest: ReceivingCapabilityManifest {
                schema_version: 1,
                generation: 1,
                supported_protocol_versions: vec![1],
                supported_routing_template_versions: vec![1, 2],
                supported_metadata_fields: vec!["exif.capture_time".to_string()],
                max_transfer_bytes: 10 * 1024 * 1024 * 1024,
                max_concurrent_transfers: 4,
                supports_resumable_staging: true,
                naming_policy: TargetNamingPolicy::default(),
                available_guarantees: BTreeSet::from([DurabilityGuarantee::AtomicVisibility]),
            },
            operational_status: TargetOperationalStatus {
                available_capacity_bytes: Some(10 * 1024 * 1024 * 1024),
                temporarily_paused_background: false,
            },
        },
        ManagementResponse::Contracts {
            items: vec![stored.clone()],
        },
        ManagementResponse::RoutingPreview(RoutingDecision::Routed {
            routed_relative_path: "PHOTO/2026-12/IMG_0001.jpg".to_string(),
            used_fallback: false,
            selected_timestamp_field: Some("exif.capture_time".to_string()),
            explanation: "Evaluated with EXIF capture time".to_string(),
        }),
        ManagementResponse::FileTypeMappings {
            items: vec![ftm.clone()],
        },
        ManagementResponse::FileTypeMapping(ftm),
        ManagementResponse::FileTypeMappingDeleted {
            category_name: "RAW".to_string(),
        },
        ManagementResponse::OrganizationPresets {
            items: vec![preset.clone()],
        },
        ManagementResponse::OrganizationPreset(preset),
        ManagementResponse::OrganizationPresetDeleted {
            preset_id: "preset_custom_1".to_string(),
        },
        ManagementResponse::ContractLocalPolicy {
            contract_id: cid.clone(),
            destination_root: Some("/home/user/Pictures".to_string()),
            policies: vec![ContractLocalRoutingPolicyRecord {
                contract_id: cid.clone(),
                mapping_id: map_id.clone(),
                preset_id: Some("preset_type_date".to_string()),
                routing_rule: rule,
                share_layout_preview_with_sender: true,
                collision_policy: CollisionPolicy::AddTimestamp,
                updated_at: fixed_dt(),
            }],
            migration: Some(mig_status.clone()),
        },
        ManagementResponse::ContractRevision(stored),
        ManagementResponse::ScanCompleted(ScanSummary {
            scan_run_id: ScanRunId::new("scn_1").unwrap(),
            collection_id: col_id.clone(),
            generation: 3,
            outcome: ScanOutcome::Complete,
            entries_enumerated: 42,
            newly_discovered: 2,
            modified_detected: 1,
            renamed_detected: 0,
            disappeared_detected: 0,
            versions_captured: 3,
            captures_missed: 0,
            skipped_symlinks: 0,
            skipped_special_files: 0,
        }),
        ManagementResponse::TransferCompleted(TransferRunSummary {
            contract_id: cid.clone(),
            contract_revision: 1,
            deliveries_planned: 3,
            deliveries_committed: 3,
            deliveries_deferred: 0,
            deliveries_rejected: 0,
            bytes_sent_in_session: 12288,
        }),
        ManagementResponse::ContractProgress(ContractProgressSummary {
            contract_id: cid.clone(),
            contract_revision: 1,
            contiguous_acknowledged_watermark_seq: 42,
            committed_count: 42,
            pending_count: 0,
            in_flight_count: 0,
            suspended_user_action_count: 0,
            failed_terminal_count: 0,
        }),
        ManagementResponse::Deliveries {
            items: vec![DeliveryRecord {
                delivery_id: DeliveryId::new("dlv_1").unwrap(),
                contract_id: cid.clone(),
                contract_revision: 1,
                contract_digest: sample_digest(),
                mapping_id: map_id.clone(),
                version_id: VersionId::new("ver_1").unwrap(),
                source_relative_path: "DCIM/IMG_0001.jpg".to_string(),
                byte_len: 4096,
                content_digest: sample_digest(),
                metadata: sample_metadata(),
                journal_seq_no: 42,
                state: DeliveryState::Committed,
                bytes_transferred: 4096,
                attempt_count: 1,
                last_error_code: None,
                last_error_message: None,
                committed_archive_entry_id: Some(ArchiveEntryId::new("arc_1").unwrap()),
                provenance_hops: vec![DeviceId::new("dev_source_1").unwrap()],
                created_at: fixed_dt(),
                updated_at: fixed_dt(),
            }],
        },
        ManagementResponse::ArchiveCatalog {
            items: vec![entry.clone()],
        },
        ManagementResponse::ReceivedDestinationSummaries {
            items: vec![ReceivedDestinationSummary {
                contract_id: cid.clone(),
                contract_revision: 1,
                sync_name: "Camera".to_string(),
                source_device_id: DeviceId::new("dev_source_1").unwrap(),
                source_device_name: "Pixel 6".to_string(),
                contract_state: ContractState::Active,
                destination_root: "/home/user/Pictures".to_string(),
                total_files: 42,
                last_sync_added_files: 3,
                last_sync_at: Some(fixed_dt()),
                migration_status: Some(mig_status.clone()),
            }],
        },
        ManagementResponse::ArchiveEntryExported(entry),
        ManagementResponse::SpoolEvicted {
            removed_rel_path: Some("objects/spl_1.bin".to_string()),
        },
        ManagementResponse::AuditEvents {
            items: vec![AuditEventRecord {
                seq_no: 1,
                audit_event_id: "aud_1".to_string(),
                category: "pairing".to_string(),
                action: "approve_peer_pairing".to_string(),
                actor: "token:tok_1".to_string(),
                details_json: "{}".to_string(),
                occurred_at: fixed_dt(),
            }],
        },
        ManagementResponse::RecentLogs {
            items: vec![RuntimeLogEntry {
                seq_no: 1,
                timestamp: fixed_dt(),
                level: "INFO".to_string(),
                target: "orcsync::management".to_string(),
                message: "Daemon ready".to_string(),
            }],
        },
        ManagementResponse::DisplayNameUpdated {
            display_name: "Pixel 6".to_string(),
        },
        ManagementResponse::PeerEndpointUpdated(peer.clone()),
        ManagementResponse::PeerAliasUpdated {
            peer,
            affected_contract_ids: vec![cid.clone()],
        },
        ManagementResponse::ContractAliasUpdated {
            contract_id: cid.clone(),
            local_alias: Some("Camera Backup".to_string()),
        },
        ManagementResponse::PeerContractRevision {
            contract_id: cid.clone(),
            revision: 1,
            state: ContractState::Active,
            document: doc,
            digest: sample_digest(),
            shared_layout_preview: Some("PHOTO/2026-12/IMG_0001.jpg".to_string()),
        },
        ManagementResponse::ContractBindings {
            contract_id: cid.clone(),
            source_bindings: BTreeMap::from([(map_id.clone(), col_id)]),
            target_endpoints: BTreeMap::from([(map_id, "/home/user/Pictures".to_string())]),
        },
        ManagementResponse::ContractTargetRootUpdated {
            contract_id: cid.clone(),
            archive_root: "/home/user/Pictures".to_string(),
            migration: Some(mig_status.clone()),
        },
        ManagementResponse::MigrationStatus {
            contract_id: cid.clone(),
            sync_state: "migrating".to_string(),
            job: Some(sample_migration_job()),
            items: vec![MigrationItemSummary {
                archive_entry_id: ArchiveEntryId::new("arc_1").unwrap(),
                classification: MigrationItemClassification::Movable,
                state: MigrationItemState::Completed,
                source_root: Some("/home/user/Old".to_string()),
                source_rel_path: Some("IMG_0001.jpg".to_string()),
                target_root: "/home/user/Pictures".to_string(),
                target_rel_path: "PHOTO/2026-12/IMG_0001.jpg".to_string(),
                resolved_target_rel_path: Some("PHOTO/2026-12/IMG_0001.jpg".to_string()),
                byte_len: 4096,
                keep_source_copy: false,
                error_message: None,
                updated_at: fixed_dt(),
            }],
        },
        ManagementResponse::MigrationStatuses {
            items: vec![mig_status],
        },
        ManagementResponse::RefreshStatus(ContractRefreshStatusSummary {
            contract_id: cid.clone(),
            refresh_eligible: true,
            request: Some(sample_refresh_request()),
            items: vec![sample_refresh_item()],
        }),
        ManagementResponse::DefaultDestinationRoot {
            destination_root: Some("/home/user/ORCSync".to_string()),
            fallback_archive_dir: "/home/user/.local/share/orcsync/archive".to_string(),
            is_configured: true,
            is_app_private_fallback: false,
            available_bytes: Some(10 * 1024 * 1024 * 1024),
            overlapping_outbound_contract_ids: Vec::new(),
        },
        ManagementResponse::SafSubfolderResolved {
            document_uri:
                "content://com.android.externalstorage.documents/tree/primary%3ADocuments/document/primary%3ADocuments%2FCamera"
                    .to_string(),
        },
        ManagementResponse::ContractDeleted {
            contract_id: cid.clone(),
            revision: 1,
        },
        ManagementResponse::ContractsReconciled {
            peers_contacted: 1,
            contracts_updated: 1,
        },
        ManagementResponse::LanPeersDiscovered(DiscoveryRunSummary {
            discovery_port: 42024,
            peers_discovered: vec![PeerDiscoveryBeacon {
                device_id: dev_id.clone(),
                display_name: "Ubuntu Desktop".to_string(),
                protocol_version: 1,
                endpoint_addr: "192.168.1.10:49210".to_string(),
                cert_fingerprint_blake3: "a".repeat(64),
                observed_at: fixed_dt(),
            }],
            trusted_endpoints_updated: 1,
        }),
        ManagementResponse::LanDiscoveryResponderState { enabled: true },
        ManagementResponse::DiscoveredPeers {
            items: vec![PeerDiscoveryBeacon {
                device_id: dev_id.clone(),
                display_name: "Ubuntu Desktop".to_string(),
                protocol_version: 1,
                endpoint_addr: "192.168.1.10:49210".to_string(),
                cert_fingerprint_blake3: "a".repeat(64),
                observed_at: fixed_dt(),
            }],
        },
        ManagementResponse::ActiveTransfers {
            items: vec![ActiveTransferSnapshot {
                contract_id: cid,
                contract_revision: 1,
                peer_device_id: dev_id.clone(),
                direction: "uploading".to_string(),
                phase: "transferring".to_string(),
                batch_files_total: 10,
                batch_files_done: 4,
                batch_bytes_total: 40960,
                batch_bytes_transferred: 16384,
                current_file_name: Some("IMG_0001.jpg".to_string()),
                current_file_bytes_transferred: 2048,
                current_file_byte_len: 4096,
                bytes_per_sec: 1024 * 1024,
                started_at: fixed_dt(),
                updated_at: fixed_dt(),
            }],
        },
        ManagementResponse::ActiveTransfersCancelled { cancelled_count: 1 },
        ManagementResponse::EphemeralPeerEndpointUpdated {
            peer_device_id: dev_id.clone(),
            endpoint_addr: "192.168.49.1:49210".to_string(),
        },
        ManagementResponse::EphemeralPeerEndpointsCleared { cleared_count: 1 },
        ManagementResponse::EphemeralPeerEndpoints {
            items: vec![EphemeralPeerEndpointEntry {
                peer_device_id: dev_id.clone(),
                endpoint_addr: "192.168.49.42:49210".to_string(),
            }],
        },
        ManagementResponse::DirectLinkCredentials {
            ssid: "DIRECT-OR-A1B2C3D4".to_string(),
            passphrase: "SamplePassphrase1234".to_string(),
        },
        ManagementResponse::PeerDirectCredentialsSaved {
            peer_device_id: dev_id.clone(),
        },
        ManagementResponse::PeerDirectCredentials {
            peer_device_id: dev_id.clone(),
            credentials: Some(PeerDirectCredentialsSummary {
                peer_device_id: dev_id.clone(),
                ssid: "DIRECT-OR-A1B2C3D4".to_string(),
                passphrase: "SamplePassphrase1234".to_string(),
                updated_at: fixed_dt(),
            }),
        },
        ManagementResponse::PeerDirectCredentialIds {
            items: vec![dev_id],
        },
        ManagementResponse::DirectPresenceAnnounced {
            target_addr: "192.168.49.1:42024".to_string(),
        },
        ManagementResponse::SyncFeedPage {
            items: vec![sample_sync_feed_event()],
            next_before_seq: Some(1),
            has_more: false,
            open_attention_count: 0,
        },
        ManagementResponse::SyncFeedEventUpdated(sample_sync_feed_event()),
        ManagementResponse::DatabaseBackupExported {
            backup_json: "{\"format_version\":1}".to_string(),
            output_path: None,
            include_history: false,
            encrypted: false,
            trusted_peers_count: 1,
            contracts_count: 1,
            history_entries_count: 0,
        },
        ManagementResponse::DatabaseBackupImported {
            device_id: DeviceId::new("dev_peer_1").unwrap(),
            display_name: "Pixel 6".to_string(),
            include_history: false,
            trusted_peers_count: 1,
            contracts_count: 1,
            history_entries_count: 0,
        },
        ManagementResponse::EventSubscriptionStarted { current_seq: 42 },
        ManagementResponse::SchedulerStatus {
            config: SchedulerConfig::default(),
            summary: SchedulerStatusSummary {
                auto_sync_enabled: true,
                active_sync_count: 0,
                watcher_active_collections: 1,
                next_reconcile_at: Some(fixed_dt()),
            },
            peer_reachability: vec![PeerReachabilitySnapshot {
                peer_device_id: DeviceId::new("dev_peer_1").unwrap(),
                reachability: PeerReachabilityState::OnlineWifi,
                endpoint_addr: Some("192.168.1.10:49210".to_string()),
                last_verified_at: Some(fixed_dt()),
                consecutive_failures: 0,
                next_retry_at: None,
            }],
        },
        ManagementResponse::SyncTriggered {
            contract_id: ContractId::new("ctr_sample_1").unwrap(),
            revision: 1,
            already_running: false,
        },
        ManagementResponse::SyncAllTriggered {
            contract_ids: vec![ContractId::new("ctr_sample_1").unwrap()],
        },
        ManagementResponse::SchedulerAcknowledged,
        ManagementResponse::DaemonShuttingDown,
        ManagementResponse::Error(CoreError::new(
            ErrorCode::ValidationError,
            "Sample validation error",
        )),
    ]
}

fn canonicalize_json(val: Value) -> Value {
    match val {
        Value::Object(map) => {
            let mut sorted: BTreeMap<String, Value> = BTreeMap::new();
            for (k, v) in map {
                sorted.insert(k, canonicalize_json(v));
            }
            let mut out = Map::new();
            for (k, v) in sorted {
                out.insert(k, v);
            }
            Value::Object(out)
        }
        Value::Array(arr) => Value::Array(arr.into_iter().map(canonicalize_json).collect()),
        other => other,
    }
}

fn render_schema_json() -> String {
    let schema = schema_for!(ManagementContractBundle);
    let val = serde_json::to_value(&schema).expect("serialize schema");
    let canonical = canonicalize_json(val);
    format!("{}\n", serde_json::to_string_pretty(&canonical).unwrap())
}

fn render_golden_json() -> String {
    let requests = build_all_golden_requests();
    let responses = build_all_golden_responses();

    let mut command_response_map = BTreeMap::new();
    let mut req_values = Vec::with_capacity(requests.len());
    for req in &requests {
        let val = serde_json::to_value(req).expect("serialize golden request");
        let cmd = val
            .get("cmd")
            .and_then(|v| v.as_str())
            .expect("request must have cmd tag")
            .to_string();
        let expected_status = expected_response_status(req).to_string();
        assert!(
            command_response_map
                .insert(cmd.clone(), expected_status)
                .is_none(),
            "duplicate golden request cmd: {cmd}"
        );
        req_values.push(val);
    }

    let mut resp_tags = BTreeSet::new();
    let mut resp_values = Vec::with_capacity(responses.len());
    for resp in &responses {
        let tag = response_variant_name(resp);
        let val = serde_json::to_value(resp).expect("serialize golden response");
        let serialized_tag = val
            .get("status")
            .and_then(|v| v.as_str())
            .expect("response must have status tag");
        assert_eq!(
            tag, serialized_tag,
            "response variant tag mismatch for {tag}"
        );
        assert!(
            resp_tags.insert(tag.to_string()),
            "duplicate golden response status: {tag}"
        );
        resp_values.push(val);
    }

    // Verify every mapped expected response status actually exists in golden responses
    for (cmd, expected_status) in &command_response_map {
        assert!(
            resp_tags.contains(expected_status),
            "cmd '{cmd}' maps to unknown response status '{expected_status}'"
        );
    }

    let mut event_tags = std::collections::BTreeSet::new();
    let mut event_values = Vec::new();
    for (idx, (tag, kind, summary, payload)) in build_golden_events().into_iter().enumerate() {
        let ev = SequencedManagementEvent {
            seq_no: (idx + 1) as i64,
            event_kind: kind.to_string(),
            summary: summary.to_string(),
            occurred_at: fixed_dt(),
            payload: Some(payload),
        };
        let val = serde_json::to_value(&ev).expect("serialize golden event");
        let serialized_tag = val
            .get("payload")
            .and_then(|p| p.get("type"))
            .and_then(|v| v.as_str())
            .expect("event payload must have type tag");
        assert_eq!(tag, serialized_tag, "event payload tag mismatch for {tag}");
        assert!(
            event_tags.insert(tag.to_string()),
            "duplicate golden event payload type: {tag}"
        );
        event_values.push(val);
    }

    let bundle = GoldenBundle {
        schema_version: 1,
        command_response_map,
        requests: req_values,
        responses: resp_values,
        events: event_values,
    };
    let canonical = canonicalize_json(serde_json::to_value(&bundle).unwrap());
    format!("{}\n", serde_json::to_string_pretty(&canonical).unwrap())
}

fn build_golden_events() -> Vec<(&'static str, &'static str, &'static str, CoreEventPayload)> {
    let dt = fixed_dt();
    let cid = ContractId::new("ctr_sample_1").unwrap();
    let dev = DeviceId::new("dev_phone_1").unwrap();
    let col = CollectionId::new("col_1").unwrap();
    let mig_summary = sample_migration_status();
    vec![
        (
            "transfer_progress",
            "transfer",
            "transfer_progress",
            CoreEventPayload::TransferProgress {
                transfers: vec![ActiveTransferSnapshot {
                    contract_id: cid.clone(),
                    contract_revision: 1,
                    peer_device_id: dev.clone(),
                    direction: "uploading".to_string(),
                    phase: "transferring".to_string(),
                    batch_files_total: 5,
                    batch_files_done: 2,
                    batch_bytes_total: 10_000_000,
                    batch_bytes_transferred: 4_000_000,
                    current_file_name: Some("IMG_0001.jpg".to_string()),
                    current_file_bytes_transferred: 500_000,
                    current_file_byte_len: 2_000_000,
                    bytes_per_sec: 2_500_000,
                    started_at: dt,
                    updated_at: dt,
                }],
            },
        ),
        (
            "contract_sync_state_changed",
            "sync",
            "contract_sync_state_changed",
            CoreEventPayload::ContractSyncStateChanged {
                contract_id: cid.clone(),
                revision: 1,
                phase: SyncRunPhase::Uploading,
                status_text: "Uploading batch 1…".to_string(),
                error: None,
            },
        ),
        (
            "contracts_changed",
            "contract",
            "proposal_received",
            CoreEventPayload::ContractsChanged {
                contract_id: Some(cid.clone()),
                reason: "proposal_received".to_string(),
            },
        ),
        (
            "peers_changed",
            "peer",
            "peer_paired_v2",
            CoreEventPayload::PeersChanged {
                peer_device_id: Some(dev.clone()),
                reason: "peer_paired_v2".to_string(),
            },
        ),
        (
            "peer_reachability_changed",
            "peer",
            "peer_verified_inbound_mtls",
            CoreEventPayload::PeerReachabilityChanged {
                peer_device_id: dev,
                reachability: PeerReachabilityState::OnlineWifi,
                endpoint_addr: Some("192.168.1.42:49210".to_string()),
                last_verified_at: Some(dt),
            },
        ),
        (
            "sync_feed_updated",
            "feed",
            "sync_feed_updated",
            CoreEventPayload::SyncFeedUpdated {
                latest_seq: Some(42),
                open_attention_count: 1,
            },
        ),
        (
            "migration_progress",
            "migration",
            "migration_progress",
            CoreEventPayload::MigrationProgress {
                contract_id: cid,
                summary: mig_summary,
            },
        ),
        (
            "pairing_requests_changed",
            "trust",
            "pairing_request_received",
            CoreEventPayload::PairingRequestsChanged { pending_count: 1 },
        ),
        (
            "collections_changed",
            "collection",
            "received_files_updated",
            CoreEventPayload::CollectionsChanged {
                collection_id: Some(col),
                reason: "received_files_updated".to_string(),
            },
        ),
        (
            "scheduler_state_changed",
            "scheduler",
            "scheduler_state_changed",
            CoreEventPayload::SchedulerStateChanged {
                status: SchedulerStatusSummary {
                    auto_sync_enabled: true,
                    active_sync_count: 1,
                    watcher_active_collections: 2,
                    next_reconcile_at: Some(dt),
                },
            },
        ),
        (
            "power_requirement_changed",
            "power",
            "power_requirement_changed",
            CoreEventPayload::PowerRequirementChanged {
                keep_alive: true,
                high_power: true,
                status_text: "Syncing files over Wi-Fi…".to_string(),
            },
        ),
        (
            "resync_required",
            "system",
            "resync_required",
            CoreEventPayload::ResyncRequired {
                reason: "event_buffer_lagged".to_string(),
            },
        ),
        (
            "generic",
            "system",
            "generic_event",
            CoreEventPayload::Generic {
                detail: "generic_event".to_string(),
            },
        ),
    ]
}

fn main() {
    let check_only = std::env::args().any(|a| a == "--check");
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let contracts_dir = manifest_dir
        .parent()
        .expect("repo root")
        .join("spec")
        .join("contracts");

    let schema_path = contracts_dir.join("management.schema.json");
    let golden_path = contracts_dir.join("management_golden.json");

    let schema_text = render_schema_json();
    let golden_text = render_golden_json();

    if check_only {
        let mut drifted = false;
        for (path, expected) in [(&schema_path, &schema_text), (&golden_path, &golden_text)] {
            match std::fs::read_to_string(path) {
                Ok(actual) if actual == *expected => {}
                Ok(_) => {
                    eprintln!("DRIFT DETECTED: {} is out of date. Run `make gen-contracts`.", path.display());
                    drifted = true;
                }
                Err(e) => {
                    eprintln!("MISSING CONTRACT ARTIFACT {}: {e}. Run `make gen-contracts`.", path.display());
                    drifted = true;
                }
            }
        }
        if drifted {
            std::process::exit(1);
        }
        println!("Contract schema and golden fixtures are up to date.");
    } else {
        std::fs::create_dir_all(&contracts_dir).expect("create spec/contracts");
        std::fs::write(&schema_path, schema_text).expect("write management.schema.json");
        std::fs::write(&golden_path, golden_text).expect("write management_golden.json");
        println!(
            "Exported:\n  {}\n  {}",
            schema_path.display(),
            golden_path.display()
        );
    }
}
