use crate::contracts::{
    ContractDocument, ReceivingCapabilityManifest, TargetMappingTerms, TargetOperationalStatus,
};
use crate::discovery::DiscoveryRunSummary;
use crate::domain::{
    ArchiveEntryId, CollectionId, ContentDigest, ContractId, ContractState, CoreError, DeviceId,
    ExtractedMetadata, MappingId, NetworkTransportKind, SchedulePolicy, SchedulerConfig,
    SchedulerStatusSummary, SpoolObjectId, TargetNamingPolicy, TargetPlatform, TokenId,
};
use crate::identity::{
    PairingOffer, PairingOfferV2, PendingPairingRequest, PendingPairingStatus,
};
use crate::logging::RuntimeLogEntry;
use crate::migration::{
    ContractMigrationStatusSummary, MigrationItemSummary, MigrationJobSummary,
};
use crate::observation::{ScanAndCaptureOptions, ScanSummary};
use crate::persistence::{
    ArchiveEntryRecord, AuditEventRecord, ContractLocalRoutingPolicyRecord,
    ContractProgressSummary, ContractRefreshItemRecord, ContractRefreshRequestRecord,
    DeliveryRecord, FileTypeMappingRecord, IndexedFileRecord, OrganizationPresetRecord,
    StoredContractRevision, TrustedPeerRecord,
};
use crate::platform::PeerDiscoveryBeacon;
use crate::routing::{RoutingDecision, RoutingRule};
use crate::scheduler::PeerReachabilitySnapshot;
use crate::transfer::{ActiveTransferSnapshot, TransferRunSummary};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct SourceCollectionOverview {
    pub collection_id: CollectionId,
    pub label: String,
    pub adapter_kind: String,
    pub local_path: Option<String>,
    pub latest_generation: u64,
    pub indexed_files_count: usize,
    pub captured_versions_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct ContractRefreshStatusSummary {
    pub contract_id: ContractId,
    pub refresh_eligible: bool,
    pub request: Option<ContractRefreshRequestRecord>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<ContractRefreshItemRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct ReceivedDestinationSummary {
    pub contract_id: ContractId,
    pub contract_revision: u64,
    pub sync_name: String,
    pub source_device_id: DeviceId,
    pub source_device_name: String,
    pub contract_state: ContractState,
    pub destination_root: String,
    pub total_files: u64,
    pub last_sync_added_files: u64,
    pub last_sync_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub migration_status: Option<ContractMigrationStatusSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct AgentDiagnosticsReport {
    pub device_id: DeviceId,
    pub display_name: String,
    pub cert_fingerprint_blake3: String,
    pub peer_listen_addr: Option<String>,
    pub platform: TargetPlatform,
    pub observation_limitation_notice: String,
    pub total_spool_bytes: u64,
    pub max_spool_bytes: u64,
    pub available_archive_bytes: Option<u64>,
    pub active_contracts_count: usize,
    pub trusted_peers_count: usize,
    pub archive_entries_count: usize,
    pub schedule_policy: SchedulePolicy,
    #[serde(default = "default_core_version")]
    pub core_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_destination_root: Option<String>,
    #[serde(default)]
    pub default_destination_is_configured: bool,
    #[serde(default)]
    pub default_destination_is_app_private: bool,
    #[serde(default)]
    pub require_saf_targets_only: bool,
    #[serde(default)]
    pub watcher_active_collections: usize,
}

fn default_core_version() -> String {
    crate::CORE_VERSION.to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct PeerDirectCredentialsSummary {
    pub peer_device_id: DeviceId,
    pub ssid: String,
    pub passphrase: String,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct EphemeralPeerEndpointEntry {
    pub peer_device_id: DeviceId,
    pub endpoint_addr: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct SequencedManagementEvent {
    pub seq_no: i64,
    pub event_kind: String,
    pub summary: String,
    pub occurred_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload: Option<super::CoreEventPayload>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum ManagementRequest {
    GetDiagnostics,
    GetPairingOffer {
        endpoint_addr: Option<String>,
    },
    StartPairingSessionV2 {
        #[serde(default)]
        endpoint_addr: Option<String>,
        #[serde(default)]
        ttl_secs: Option<u64>,
    },
    CancelPairingSessionV2,
    ListPendingPairingRequests,
    ApprovePendingPairing {
        request_id: String,
    },
    RejectPendingPairing {
        request_id: String,
    },
    InitiateQrPairingV2 {
        offer: PairingOfferV2,
    },
    InitiateSasPairingV2 {
        endpoint_addr: String,
    },
    PollOutboundPairingV2 {
        endpoint_addr: String,
        expected_fingerprint_blake3: String,
        request_id: String,
        peer_device_id: DeviceId,
        peer_display_name: String,
        peer_cert_pem: String,
        #[serde(default)]
        auto_trust_on_approved: bool,
    },
    ApprovePeerPairing {
        offer: PairingOffer,
        expected_fingerprint_blake3: String,
    },
    RevokePeerTrust {
        peer_device_id: DeviceId,
    },
    DeleteTrustedPeer {
        peer_device_id: DeviceId,
    },
    ListTrustedPeers,
    RotateDeviceCredentials,
    RevokeManagementToken {
        token_id: TokenId,
    },
    RegisterLocalSourceCollection {
        label: String,
        path: String,
    },
    ListSourceCollections,
    ListIndexedFiles {
        collection_id: CollectionId,
    },
    QueryPeerCapabilities {
        peer_device_id: DeviceId,
    },
    ListContracts,
    SubmitProposalToPeer {
        contract_id: ContractId,
        revision: u64,
    },
    SyncAndConfirmContractWithPeer {
        contract_id: ContractId,
        revision: u64,
    },
    PreviewRouting {
        rule: RoutingRule,
        naming_policy: TargetNamingPolicy,
        source_relative_path: String,
        content_digest: ContentDigest,
        metadata: ExtractedMetadata,
        #[serde(default)]
        peer_name: Option<String>,
        #[serde(default)]
        peer_id: Option<String>,
        #[serde(default)]
        sync_name: Option<String>,
        #[serde(default)]
        sync_id: Option<String>,
    },
    ListFileTypeMappings,
    UpsertFileTypeMapping {
        #[serde(default)]
        original_category_name: Option<String>,
        category_name: String,
        extensions: Vec<String>,
        mime_types: Vec<String>,
        #[serde(default)]
        sort_order: Option<i32>,
        #[serde(default)]
        reassign_conflicts: bool,
    },
    DeleteFileTypeMapping {
        category_name: String,
    },
    RestoreDefaultFileTypeMappings,
    ListOrganizationPresets,
    UpsertOrganizationPreset {
        #[serde(default)]
        preset_id: Option<String>,
        name: String,
        #[serde(default)]
        subtitle: String,
        #[serde(default)]
        icon_key: String,
        #[serde(default)]
        default_destination_root: Option<String>,
        routing_rule: RoutingRule,
        #[serde(default)]
        max_accepted_file_bytes: Option<u64>,
        #[serde(default)]
        sort_order: Option<i32>,
    },
    DeleteOrganizationPreset {
        preset_id: String,
    },
    RestoreDefaultOrganizationPresets,
    GetContractLocalPolicy {
        contract_id: ContractId,
    },
    UpdateContractLocalPolicy {
        contract_id: ContractId,
        #[serde(default)]
        destination_root: Option<String>,
        #[serde(default)]
        preset_id: Option<String>,
        #[serde(default)]
        routing_rule: Option<RoutingRule>,
        #[serde(default)]
        share_layout_preview_with_sender: Option<bool>,
        #[serde(default)]
        collision_policy: Option<crate::domain::CollisionPolicy>,
    },
    ProposeContract {
        proposal: ContractDocument,
        local_source_bindings: BTreeMap<MappingId, CollectionId>,
    },
    TargetApproveContract {
        proposal: ContractDocument,
        target_terms: BTreeMap<MappingId, TargetMappingTerms>,
        local_target_endpoints: BTreeMap<MappingId, String>,
        #[serde(default)]
        local_routing_rules: BTreeMap<MappingId, RoutingRule>,
        #[serde(default)]
        preset_id: Option<String>,
        #[serde(default)]
        share_layout_preview_with_sender: bool,
        #[serde(default)]
        collision_policy: Option<crate::domain::CollisionPolicy>,
    },
    TargetRejectContract {
        proposal: ContractDocument,
        reason: String,
    },
    SourceConfirmContract {
        completed_doc: ContractDocument,
        expected_target_digest: ContentDigest,
    },
    TargetActivateConfirmedContract {
        contract_id: ContractId,
        revision: u64,
        confirmed_digest: ContentDigest,
    },
    PauseContract {
        contract_id: ContractId,
        revision: u64,
    },
    ResumeContract {
        contract_id: ContractId,
        revision: u64,
    },
    RevokeContract {
        contract_id: ContractId,
        revision: u64,
    },
    DeleteContract {
        contract_id: ContractId,
        revision: u64,
    },
    ReconcilePeerContracts {
        peer_device_id: Option<DeviceId>,
    },
    DiscoverLanPeers {
        timeout_ms: Option<u64>,
        discovery_port: Option<u16>,
    },
    SetLanDiscoveryResponder {
        enabled: bool,
        discovery_port: Option<u16>,
    },
    ListDiscoveredPeers,
    GetActiveTransfers,
    CancelActiveTransfers,
    RunScanAndCapture {
        collection_id: CollectionId,
        options: ScanAndCaptureOptions,
    },
    RunLocalIngestion {
        contract_id: ContractId,
        revision: u64,
    },
    RunRemoteIngestion {
        target_addr: String,
        contract_id: ContractId,
        revision: u64,
    },
    GetContractProgress {
        contract_id: ContractId,
        revision: u64,
    },
    ListDeliveries {
        contract_id: ContractId,
        revision: u64,
    },
    ListArchiveCatalog,
    QueryReceivedDestinationSummaries,
    ExportArchiveEntry {
        archive_entry_id: ArchiveEntryId,
        destination_path: String,
    },
    EvictSpoolObject {
        spool_object_id: SpoolObjectId,
    },
    QueryAuditEvents {
        after_seq_no: i64,
    },
    GetRecentLogs {
        after_seq_no: i64,
        limit: Option<usize>,
    },
    UpdateDisplayName {
        display_name: String,
    },
    UpdatePeerEndpoint {
        peer_device_id: DeviceId,
        endpoint_addr: Option<String>,
    },
    SetPeerAlias {
        peer_device_id: DeviceId,
        #[serde(default)]
        alias: Option<String>,
    },
    SetContractAlias {
        contract_id: ContractId,
        #[serde(default)]
        alias: Option<String>,
    },
    AcknowledgeMissingEntries {
        contract_id: ContractId,
        #[serde(default)]
        archive_entry_ids: Option<Vec<ArchiveEntryId>>,
    },
    FetchPeerContractRevision {
        contract_id: ContractId,
        revision: u64,
    },
    GetContractBindings {
        contract_id: ContractId,
    },
    UpdateContractTargetRoot {
        contract_id: ContractId,
        archive_root: String,
    },
    ValidateContractDestination {
        contract_id: ContractId,
        #[serde(default)]
        deep_verify: bool,
        #[serde(default = "default_true_bool")]
        auto_migrate: bool,
    },
    CancelContractMigration {
        contract_id: ContractId,
    },
    GetContractMigrationStatus {
        contract_id: ContractId,
        #[serde(default)]
        include_items: bool,
    },
    ListMigrationStatuses,
    RequestContractRefresh {
        contract_id: ContractId,
        #[serde(default)]
        archive_entry_ids: Option<Vec<ArchiveEntryId>>,
    },
    GetContractRefreshStatus {
        contract_id: ContractId,
    },
    GetDefaultDestinationRoot,
    SetDefaultDestinationRoot {
        destination_root: String,
    },
    ResolveSafSubfolder {
        root_uri: String,
        subfolder_name: String,
    },
    SetEphemeralPeerEndpoint {
        peer_device_id: DeviceId,
        endpoint_addr: String,
    },
    ClearEphemeralPeerEndpoints {
        #[serde(default)]
        peer_device_id: Option<DeviceId>,
    },
    ListEphemeralPeerEndpoints,
    GetOrCreateDirectLinkCredentials,
    RotateDirectLinkCredentials,
    SavePeerDirectCredentials {
        peer_device_id: DeviceId,
        ssid: String,
        passphrase: String,
    },
    GetPeerDirectCredentials {
        peer_device_id: DeviceId,
    },
    ListPeerDirectCredentialIds,
    AnnounceDirectPresence {
        target_host_ip: String,
        #[serde(default)]
        discovery_port: Option<u16>,
    },
    QuerySyncFeed {
        #[serde(default)]
        before_seq: Option<i64>,
        #[serde(default)]
        limit: Option<u32>,
        #[serde(default)]
        filter: Option<crate::domain::SyncFeedFilter>,
        #[serde(default)]
        peer_device_id: Option<DeviceId>,
        #[serde(default)]
        contract_id: Option<ContractId>,
    },
    DismissFeedEvent {
        event_id: String,
    },
    ExportDatabaseBackup {
        #[serde(default)]
        include_history: bool,
        #[serde(default)]
        passphrase: Option<String>,
        #[serde(default)]
        output_path: Option<String>,
    },
    ImportDatabaseBackup {
        #[serde(default)]
        backup_json: Option<String>,
        #[serde(default)]
        input_path: Option<String>,
        #[serde(default)]
        passphrase: Option<String>,
    },
    SubscribeEvents {
        #[serde(default)]
        after_seq: Option<i64>,
    },
    GetSchedulerStatus,
    UpdateSchedulerConfig {
        config: SchedulerConfig,
    },
    TriggerSyncNow {
        contract_id: ContractId,
        revision: u64,
        #[serde(default)]
        await_completion: bool,
    },
    TriggerSyncAll,
    NotifyNetworkState {
        online: bool,
        transport: NetworkTransportKind,
    },
    SetAppForeground {
        foreground: bool,
    },
    NotifySourceHint {
        #[serde(default)]
        collection_id: Option<CollectionId>,
        #[serde(default)]
        tree_uri: Option<String>,
    },
    ShutdownDaemon,
}

fn default_true_bool() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct AuthenticatedManagementEnvelope {
    pub auth_token: String,
    pub request: ManagementRequest,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ManagementResponse {
    Diagnostics(AgentDiagnosticsReport),
    PairingOffer(PairingOffer),
    PairingOfferV2(PairingOfferV2),
    PairingSessionCancelled,
    PendingPairingRequests {
        items: Vec<PendingPairingRequest>,
    },
    PendingPairingRejected {
        request_id: String,
    },
    OutboundPairingInitiated {
        request_id: String,
        sas_code: String,
        peer_device_id: DeviceId,
        peer_display_name: String,
        peer_cert_pem: String,
        peer_cert_fingerprint_blake3: String,
        endpoint_addr: String,
        already_trusted: bool,
    },
    OutboundPairingStatus {
        request_id: String,
        pairing_status: PendingPairingStatus,
        paired_peer: Option<TrustedPeerRecord>,
    },
    PeerPaired(TrustedPeerRecord),
    PeerRevoked,
    PeerDeleted {
        peer_device_id: DeviceId,
    },
    TrustedPeers {
        items: Vec<TrustedPeerRecord>,
    },
    CredentialsRotated {
        new_fingerprint_blake3: String,
        key_generation: u64,
    },
    TokenRevoked,
    SourceCollectionRegistered(SourceCollectionOverview),
    SourceCollections {
        items: Vec<SourceCollectionOverview>,
    },
    IndexedFiles {
        items: Vec<IndexedFileRecord>,
    },
    PeerCapabilities {
        target_device_id: DeviceId,
        manifest: ReceivingCapabilityManifest,
        operational_status: TargetOperationalStatus,
    },
    Contracts {
        items: Vec<StoredContractRevision>,
    },
    RoutingPreview(RoutingDecision),
    FileTypeMappings {
        items: Vec<FileTypeMappingRecord>,
    },
    FileTypeMapping(FileTypeMappingRecord),
    FileTypeMappingDeleted {
        category_name: String,
    },
    OrganizationPresets {
        items: Vec<OrganizationPresetRecord>,
    },
    OrganizationPreset(OrganizationPresetRecord),
    OrganizationPresetDeleted {
        preset_id: String,
    },
    ContractLocalPolicy {
        contract_id: ContractId,
        destination_root: Option<String>,
        policies: Vec<ContractLocalRoutingPolicyRecord>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        migration: Option<ContractMigrationStatusSummary>,
    },
    ContractRevision(StoredContractRevision),
    ScanCompleted(ScanSummary),
    TransferCompleted(TransferRunSummary),
    ContractProgress(ContractProgressSummary),
    Deliveries {
        items: Vec<DeliveryRecord>,
    },
    ArchiveCatalog {
        items: Vec<ArchiveEntryRecord>,
    },
    ReceivedDestinationSummaries {
        items: Vec<ReceivedDestinationSummary>,
    },
    ArchiveEntryExported(ArchiveEntryRecord),
    SpoolEvicted {
        removed_rel_path: Option<String>,
    },
    AuditEvents {
        items: Vec<AuditEventRecord>,
    },
    RecentLogs {
        items: Vec<RuntimeLogEntry>,
    },
    DisplayNameUpdated {
        display_name: String,
    },
    PeerEndpointUpdated(TrustedPeerRecord),
    PeerAliasUpdated {
        peer: TrustedPeerRecord,
        affected_contract_ids: Vec<ContractId>,
    },
    ContractAliasUpdated {
        contract_id: ContractId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        local_alias: Option<String>,
    },
    PeerContractRevision {
        contract_id: ContractId,
        revision: u64,
        state: ContractState,
        document: ContractDocument,
        digest: ContentDigest,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        shared_layout_preview: Option<String>,
    },
    ContractBindings {
        contract_id: ContractId,
        source_bindings: BTreeMap<MappingId, CollectionId>,
        target_endpoints: BTreeMap<MappingId, String>,
    },
    ContractTargetRootUpdated {
        contract_id: ContractId,
        archive_root: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        migration: Option<ContractMigrationStatusSummary>,
    },
    MigrationStatus {
        contract_id: ContractId,
        sync_state: String,
        job: Option<MigrationJobSummary>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        items: Vec<MigrationItemSummary>,
    },
    MigrationStatuses {
        items: Vec<ContractMigrationStatusSummary>,
    },
    RefreshStatus(ContractRefreshStatusSummary),
    DefaultDestinationRoot {
        destination_root: Option<String>,
        fallback_archive_dir: String,
        is_configured: bool,
        is_app_private_fallback: bool,
        available_bytes: Option<u64>,
        #[serde(default)]
        overlapping_outbound_contract_ids: Vec<ContractId>,
    },
    SafSubfolderResolved {
        document_uri: String,
    },
    ContractDeleted {
        contract_id: ContractId,
        revision: u64,
    },
    ContractsReconciled {
        peers_contacted: usize,
        contracts_updated: usize,
    },
    LanPeersDiscovered(DiscoveryRunSummary),
    LanDiscoveryResponderState {
        enabled: bool,
    },
    DiscoveredPeers {
        items: Vec<PeerDiscoveryBeacon>,
    },
    ActiveTransfers {
        items: Vec<ActiveTransferSnapshot>,
    },
    ActiveTransfersCancelled {
        cancelled_count: usize,
    },
    EphemeralPeerEndpointUpdated {
        peer_device_id: DeviceId,
        endpoint_addr: String,
    },
    EphemeralPeerEndpointsCleared {
        cleared_count: usize,
    },
    EphemeralPeerEndpoints {
        items: Vec<EphemeralPeerEndpointEntry>,
    },
    DirectLinkCredentials {
        ssid: String,
        passphrase: String,
    },
    PeerDirectCredentialsSaved {
        peer_device_id: DeviceId,
    },
    PeerDirectCredentials {
        peer_device_id: DeviceId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        credentials: Option<PeerDirectCredentialsSummary>,
    },
    PeerDirectCredentialIds {
        items: Vec<DeviceId>,
    },
    DirectPresenceAnnounced {
        target_addr: String,
    },
    SyncFeedPage {
        items: Vec<crate::persistence::SyncFeedEventRecord>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        next_before_seq: Option<i64>,
        has_more: bool,
        open_attention_count: u64,
    },
    SyncFeedEventUpdated(crate::persistence::SyncFeedEventRecord),
    DatabaseBackupExported {
        backup_json: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        output_path: Option<String>,
        include_history: bool,
        encrypted: bool,
        trusted_peers_count: usize,
        contracts_count: usize,
        history_entries_count: usize,
    },
    DatabaseBackupImported {
        device_id: DeviceId,
        display_name: String,
        include_history: bool,
        trusted_peers_count: usize,
        contracts_count: usize,
        history_entries_count: usize,
    },
    EventSubscriptionStarted {
        current_seq: i64,
    },
    SchedulerStatus {
        config: SchedulerConfig,
        summary: SchedulerStatusSummary,
        peer_reachability: Vec<PeerReachabilitySnapshot>,
    },
    SyncTriggered {
        contract_id: ContractId,
        revision: u64,
        already_running: bool,
    },
    SyncAllTriggered {
        contract_ids: Vec<ContractId>,
    },
    SchedulerAcknowledged,
    DaemonShuttingDown,
    Error(CoreError),
}

pub(super) fn required_scope_for_request(req: &ManagementRequest) -> &'static str {
    match req {
        ManagementRequest::GetDiagnostics
        | ManagementRequest::ListTrustedPeers
        | ManagementRequest::ListSourceCollections
        | ManagementRequest::ListIndexedFiles { .. }
        | ManagementRequest::ListContracts
        | ManagementRequest::PreviewRouting { .. }
        | ManagementRequest::ListFileTypeMappings
        | ManagementRequest::ListOrganizationPresets
        | ManagementRequest::GetContractLocalPolicy { .. }
        | ManagementRequest::GetContractProgress { .. }
        | ManagementRequest::ListDeliveries { .. }
        | ManagementRequest::ListArchiveCatalog
        | ManagementRequest::QueryReceivedDestinationSummaries
        | ManagementRequest::QueryAuditEvents { .. }
        | ManagementRequest::GetRecentLogs { .. }
        | ManagementRequest::FetchPeerContractRevision { .. }
        | ManagementRequest::GetContractBindings { .. }
        | ManagementRequest::ListPendingPairingRequests
        | ManagementRequest::GetActiveTransfers
        | ManagementRequest::DiscoverLanPeers { .. }
        | ManagementRequest::ListDiscoveredPeers
        | ManagementRequest::GetContractMigrationStatus { .. }
        | ManagementRequest::ListMigrationStatuses
        | ManagementRequest::GetContractRefreshStatus { .. }
        | ManagementRequest::GetDefaultDestinationRoot
        | ManagementRequest::ListEphemeralPeerEndpoints
        | ManagementRequest::ListPeerDirectCredentialIds
        | ManagementRequest::AnnounceDirectPresence { .. }
        | ManagementRequest::QuerySyncFeed { .. }
        | ManagementRequest::ReconcilePeerContracts { .. }
        | ManagementRequest::SubscribeEvents { .. }
        | ManagementRequest::GetSchedulerStatus => "read",
        ManagementRequest::ApprovePeerPairing { .. }
        | ManagementRequest::RevokePeerTrust { .. }
        | ManagementRequest::DeleteTrustedPeer { .. }
        | ManagementRequest::RotateDeviceCredentials
        | ManagementRequest::RevokeManagementToken { .. }
        | ManagementRequest::GetPairingOffer { .. }
        | ManagementRequest::StartPairingSessionV2 { .. }
        | ManagementRequest::CancelPairingSessionV2
        | ManagementRequest::ApprovePendingPairing { .. }
        | ManagementRequest::RejectPendingPairing { .. }
        | ManagementRequest::InitiateQrPairingV2 { .. }
        | ManagementRequest::InitiateSasPairingV2 { .. }
        | ManagementRequest::PollOutboundPairingV2 { .. }
        | ManagementRequest::UpdateDisplayName { .. }
        | ManagementRequest::UpdatePeerEndpoint { .. }
        | ManagementRequest::SetPeerAlias { .. }
        | ManagementRequest::SetEphemeralPeerEndpoint { .. }
        | ManagementRequest::ClearEphemeralPeerEndpoints { .. }
        | ManagementRequest::GetOrCreateDirectLinkCredentials
        | ManagementRequest::RotateDirectLinkCredentials
        | ManagementRequest::SavePeerDirectCredentials { .. }
        | ManagementRequest::GetPeerDirectCredentials { .. }
        | ManagementRequest::ExportDatabaseBackup { .. }
        | ManagementRequest::ImportDatabaseBackup { .. }
        | ManagementRequest::ShutdownDaemon => "admin",
        _ => "write",
    }
}
