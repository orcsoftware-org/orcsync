use super::PersistenceStore;
use crate::domain::{CoreError, ErrorCode};
use serde::{Deserialize, Serialize};
use sqlx::Row;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupNodeSettingRow {
    pub key: String,
    pub value_json: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupTrustedPeerRow {
    pub device_id: String,
    pub display_name: String,
    pub local_alias: Option<String>,
    pub cert_pem: String,
    pub cert_fingerprint_blake3: String,
    pub endpoint_addr: Option<String>,
    pub paired_at: String,
    pub revoked: i64,
    pub capabilities_json: Option<String>,
    pub capabilities_generation: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupSourceCollectionRow {
    pub collection_id: String,
    pub label: String,
    pub adapter_kind: String,
    pub latest_generation: i64,
    pub availability_state: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupFileTypeMappingRow {
    pub category_name: String,
    pub extensions_json: String,
    pub mime_types_json: String,
    pub is_system_fallback: i64,
    pub sort_order: i64,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupOrganizationPresetRow {
    pub preset_id: String,
    pub name: String,
    pub subtitle: String,
    pub icon_key: String,
    pub default_destination_root: Option<String>,
    pub routing_rule_json: String,
    pub max_accepted_file_bytes: Option<i64>,
    pub sort_order: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupContractRow {
    pub contract_id: String,
    pub protocol_version: i64,
    pub source_device_id: String,
    pub target_device_id: String,
    pub label: String,
    pub selection_start_mode: String,
    pub rename_policy: String,
    pub include_extensions_json: String,
    pub max_file_bytes: Option<i64>,
    pub expires_at: Option<String>,
    pub state: String,
    pub source_approved_at: Option<String>,
    pub target_approved_at: Option<String>,
    pub activated_at_seq_no: i64,
    pub shared_layout_preview: Option<String>,
    pub updated_at: String,
    #[serde(default)]
    pub one_time: i64,
    #[serde(default)]
    pub one_time_file_count: Option<i64>,
    #[serde(default)]
    pub one_time_total_bytes: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupContractBindingRow {
    pub contract_id: String,
    pub source_collection_id: Option<String>,
    pub target_endpoint_id: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupContractLocalPolicyRow {
    pub contract_id: String,
    pub preset_id: Option<String>,
    pub routing_rule_json: String,
    pub share_layout_preview_with_sender: i64,
    pub collision_policy: String,
    pub max_accepted_file_bytes: Option<i64>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupContractTombstoneV2Row {
    pub contract_id: String,
    pub source_device_id: String,
    pub target_device_id: String,
    pub terminal_state: String,
    pub recorded_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupContractRevisionRow {
    pub contract_id: String,
    pub revision: i64,
    pub source_device_id: String,
    pub target_device_id: String,
    pub document_json: String,
    pub document_digest: String,
    pub state: String,
    pub source_approved_at: Option<String>,
    pub target_approved_at: Option<String>,
    pub source_confirmed_at: Option<String>,
    pub activated_at_seq_no: i64,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupContractLocalBindingRow {
    pub contract_id: String,
    pub mapping_id: String,
    pub source_collection_id: Option<String>,
    pub target_endpoint_id: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupContractLocalRoutingPolicyRow {
    pub contract_id: String,
    pub mapping_id: String,
    pub preset_id: Option<String>,
    pub routing_rule_json: String,
    pub share_layout_preview_with_sender: i64,
    pub collision_policy: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupContractAliasRow {
    pub contract_id: String,
    pub local_alias: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupContractTombstoneRow {
    pub contract_id: String,
    pub revision: i64,
    pub source_device_id: String,
    pub target_device_id: String,
    pub terminal_state: String,
    pub document_digest: String,
    pub recorded_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupStoragePolicyHistoryRow {
    pub policy_seq: i64,
    pub contract_id: String,
    pub mapping_id: String,
    pub destination_root: String,
    pub preset_id: Option<String>,
    pub routing_rule_json: String,
    pub effective_peer_name: Option<String>,
    pub effective_from: String,
    pub superseded_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupActivationBaselineStateRow {
    pub contract_id: String,
    pub contract_revision: i64,
    pub mapping_id: String,
    pub status: String,
    pub captured_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupActivationBaselineEntryRow {
    pub contract_id: String,
    pub contract_revision: i64,
    pub mapping_id: String,
    pub relative_path: String,
    pub byte_len: i64,
    pub change_indicator: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupScanRunRow {
    pub scan_run_id: String,
    pub collection_id: String,
    pub generation: i64,
    pub outcome: String,
    pub entries_seen: i64,
    pub skipped_symlinks: i64,
    pub skipped_special_files: i64,
    pub diagnostic_message: Option<String>,
    pub started_at: String,
    pub completed_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupIndexedFileRow {
    pub file_id: String,
    pub collection_id: String,
    pub provider_ref: String,
    pub provider_identity: Option<String>,
    pub relative_path: String,
    pub file_name: String,
    pub byte_len: i64,
    pub change_indicator: Option<String>,
    pub metadata_json: String,
    pub extractor_version: i64,
    pub content_digest: Option<String>,
    pub last_observed_generation: i64,
    pub availability_state: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupObservationJournalRow {
    pub seq_no: i64,
    pub collection_id: String,
    pub file_id: String,
    pub event_type: String,
    pub relative_path: String,
    pub previous_relative_path: Option<String>,
    pub generation: i64,
    pub version_id: Option<String>,
    pub details_json: Option<String>,
    pub occurred_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupCapturedVersionRow {
    pub version_id: String,
    pub collection_id: String,
    pub file_id: String,
    pub relative_path: String,
    pub byte_len: i64,
    pub content_digest: String,
    pub metadata_json: String,
    pub journal_seq_no: i64,
    pub coherent_read_verified: i64,
    pub source_change_indicator: Option<String>,
    pub captured_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupDeliveryRow {
    pub delivery_id: String,
    pub contract_id: String,
    pub contract_revision: i64,
    pub contract_digest: String,
    pub mapping_id: String,
    pub version_id: String,
    pub source_relative_path: String,
    pub byte_len: i64,
    pub content_digest: String,
    pub metadata_json: String,
    pub journal_seq_no: i64,
    pub state: String,
    pub bytes_transferred: i64,
    pub attempt_count: i64,
    pub last_error_code: Option<String>,
    pub last_error_message: Option<String>,
    pub committed_archive_entry_id: Option<String>,
    pub provenance_hops_json: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupArchiveEntryRow {
    pub archive_entry_id: String,
    pub delivery_id: String,
    pub source_device_id: String,
    pub contract_id: String,
    pub contract_revision: i64,
    pub contract_digest: String,
    pub mapping_id: String,
    pub source_relative_path: String,
    pub captured_version_id: String,
    pub routed_relative_path: String,
    pub byte_len: i64,
    pub content_digest: String,
    pub metadata_json: String,
    pub recovery_record_ref: String,
    pub committed_at: String,
    pub storage_root: String,
    pub policy_seq: Option<i64>,
    pub migrated_at: Option<String>,
    pub refreshed_at: Option<String>,
    pub entry_state: String,
    pub superseded_by_entry_id: Option<String>,
    pub missing_acknowledged_at: Option<String>,
    pub provenance_hops_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupContractReceiveSessionRow {
    pub contract_id: String,
    pub last_sync_added_files: i64,
    pub last_sync_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupSyncFeedEventRow {
    pub seq_no: i64,
    pub event_id: String,
    pub event_kind: String,
    pub direction: String,
    pub severity: String,
    pub action_state: String,
    pub dedup_key: Option<String>,
    pub peer_device_id: Option<String>,
    pub contract_id: Option<String>,
    pub mapping_label: Option<String>,
    pub title: String,
    pub detail: Option<String>,
    pub payload_json: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupAuditEventRow {
    pub seq_no: i64,
    pub audit_event_id: String,
    pub category: String,
    pub action: String,
    pub actor: String,
    pub details_json: String,
    pub occurred_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BackupDatabaseHistorySnapshot {
    #[serde(default)]
    pub scan_runs: Vec<BackupScanRunRow>,
    #[serde(default)]
    pub indexed_files: Vec<BackupIndexedFileRow>,
    #[serde(default)]
    pub observation_journal: Vec<BackupObservationJournalRow>,
    #[serde(default)]
    pub captured_versions: Vec<BackupCapturedVersionRow>,
    #[serde(default)]
    pub deliveries: Vec<BackupDeliveryRow>,
    #[serde(default)]
    pub archive_entries: Vec<BackupArchiveEntryRow>,
    #[serde(default)]
    pub contract_receive_sessions: Vec<BackupContractReceiveSessionRow>,
    #[serde(default)]
    pub sync_feed_events: Vec<BackupSyncFeedEventRow>,
    #[serde(default)]
    pub audit_events: Vec<BackupAuditEventRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupDatabaseSnapshot {
    pub node_settings: Vec<BackupNodeSettingRow>,
    pub trusted_peers: Vec<BackupTrustedPeerRow>,
    pub source_collections: Vec<BackupSourceCollectionRow>,
    pub file_type_mappings: Vec<BackupFileTypeMappingRow>,
    pub organization_presets: Vec<BackupOrganizationPresetRow>,
    #[serde(default)]
    pub contracts: Vec<BackupContractRow>,
    #[serde(default)]
    pub contract_bindings: Vec<BackupContractBindingRow>,
    #[serde(default)]
    pub contract_local_policies: Vec<BackupContractLocalPolicyRow>,
    #[serde(default)]
    pub contract_tombstones_v2: Vec<BackupContractTombstoneV2Row>,
    #[serde(default)]
    pub contract_revisions: Vec<BackupContractRevisionRow>,
    #[serde(default)]
    pub contract_local_bindings: Vec<BackupContractLocalBindingRow>,
    #[serde(default)]
    pub contract_local_routing_policies: Vec<BackupContractLocalRoutingPolicyRow>,
    #[serde(default)]
    pub contract_aliases: Vec<BackupContractAliasRow>,
    #[serde(default)]
    pub contract_tombstones: Vec<BackupContractTombstoneRow>,
    #[serde(default)]
    pub contract_storage_policy_history: Vec<BackupStoragePolicyHistoryRow>,
    #[serde(default)]
    pub contract_activation_baseline_state: Vec<BackupActivationBaselineStateRow>,
    #[serde(default)]
    pub contract_activation_baselines: Vec<BackupActivationBaselineEntryRow>,
    #[serde(default)]
    pub history: Option<BackupDatabaseHistorySnapshot>,
}

impl PersistenceStore {
    pub async fn export_database_snapshot(
        &self,
        include_history: bool,
    ) -> Result<BackupDatabaseSnapshot, CoreError> {
        let node_settings = sqlx::query("SELECT key, value_json, updated_at FROM node_settings ORDER BY key ASC")
            .fetch_all(&self.pool)
            .await?
            .into_iter()
            .map(|r| BackupNodeSettingRow {
                key: r.get("key"),
                value_json: r.get("value_json"),
                updated_at: r.get("updated_at"),
            })
            .collect();

        let trusted_peers = sqlx::query(
            "SELECT device_id, display_name, local_alias, cert_pem, cert_fingerprint_blake3, endpoint_addr, paired_at, revoked, capabilities_json, capabilities_generation
             FROM trusted_peers ORDER BY device_id ASC",
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|r| BackupTrustedPeerRow {
            device_id: r.get("device_id"),
            display_name: r.get("display_name"),
            local_alias: r.get("local_alias"),
            cert_pem: r.get("cert_pem"),
            cert_fingerprint_blake3: r.get("cert_fingerprint_blake3"),
            endpoint_addr: r.get("endpoint_addr"),
            paired_at: r.get("paired_at"),
            revoked: r.get("revoked"),
            capabilities_json: r.get("capabilities_json"),
            capabilities_generation: r.get("capabilities_generation"),
        })
        .collect();

        let source_collections = sqlx::query(
            "SELECT collection_id, label, adapter_kind, latest_generation, availability_state, created_at
             FROM source_collections ORDER BY collection_id ASC",
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|r| BackupSourceCollectionRow {
            collection_id: r.get("collection_id"),
            label: r.get("label"),
            adapter_kind: r.get("adapter_kind"),
            latest_generation: r.get("latest_generation"),
            availability_state: r.get("availability_state"),
            created_at: r.get("created_at"),
        })
        .collect();

        let file_type_mappings = sqlx::query(
            "SELECT category_name, extensions_json, mime_types_json, is_system_fallback, sort_order, updated_at
             FROM file_type_mappings ORDER BY sort_order ASC, category_name ASC",
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|r| BackupFileTypeMappingRow {
            category_name: r.get("category_name"),
            extensions_json: r.get("extensions_json"),
            mime_types_json: r.get("mime_types_json"),
            is_system_fallback: r.get("is_system_fallback"),
            sort_order: r.get("sort_order"),
            updated_at: r.get("updated_at"),
        })
        .collect();

        let organization_presets = sqlx::query(
            "SELECT preset_id, name, subtitle, icon_key, default_destination_root, routing_rule_json, max_accepted_file_bytes, sort_order, created_at, updated_at
             FROM organization_presets ORDER BY sort_order ASC, preset_id ASC",
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|r| BackupOrganizationPresetRow {
            preset_id: r.get("preset_id"),
            name: r.get("name"),
            subtitle: r.get("subtitle"),
            icon_key: r.get("icon_key"),
            default_destination_root: r.get("default_destination_root"),
            routing_rule_json: r.get("routing_rule_json"),
            max_accepted_file_bytes: r.get("max_accepted_file_bytes"),
            sort_order: r.get("sort_order"),
            created_at: r.get("created_at"),
            updated_at: r.get("updated_at"),
        })
        .collect();

        let contracts = sqlx::query(
            "SELECT contract_id, protocol_version, source_device_id, target_device_id, label,
                    selection_start_mode, rename_policy, include_extensions_json, max_file_bytes,
                    expires_at, state, source_approved_at, target_approved_at, activated_at_seq_no,
                    shared_layout_preview, updated_at, one_time, one_time_file_count, one_time_total_bytes
             FROM contracts ORDER BY contract_id ASC",
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|r| BackupContractRow {
            contract_id: r.get("contract_id"),
            protocol_version: r.get("protocol_version"),
            source_device_id: r.get("source_device_id"),
            target_device_id: r.get("target_device_id"),
            label: r.get("label"),
            selection_start_mode: r.get("selection_start_mode"),
            rename_policy: r.get("rename_policy"),
            include_extensions_json: r.get("include_extensions_json"),
            max_file_bytes: r.get("max_file_bytes"),
            expires_at: r.get("expires_at"),
            state: r.get("state"),
            source_approved_at: r.get("source_approved_at"),
            target_approved_at: r.get("target_approved_at"),
            activated_at_seq_no: r.get("activated_at_seq_no"),
            shared_layout_preview: r.get("shared_layout_preview"),
            updated_at: r.get("updated_at"),
            one_time: r.get("one_time"),
            one_time_file_count: r.get("one_time_file_count"),
            one_time_total_bytes: r.get("one_time_total_bytes"),
        })
        .collect();

        let contract_bindings = sqlx::query(
            "SELECT contract_id, source_collection_id, target_endpoint_id, updated_at
             FROM contract_bindings ORDER BY contract_id ASC",
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|r| BackupContractBindingRow {
            contract_id: r.get("contract_id"),
            source_collection_id: r.get("source_collection_id"),
            target_endpoint_id: r.get("target_endpoint_id"),
            updated_at: r.get("updated_at"),
        })
        .collect();

        let contract_local_policies = sqlx::query(
            "SELECT contract_id, preset_id, routing_rule_json, share_layout_preview_with_sender,
                    collision_policy, max_accepted_file_bytes, updated_at
             FROM contract_local_policies ORDER BY contract_id ASC",
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|r| BackupContractLocalPolicyRow {
            contract_id: r.get("contract_id"),
            preset_id: r.get("preset_id"),
            routing_rule_json: r.get("routing_rule_json"),
            share_layout_preview_with_sender: r.get("share_layout_preview_with_sender"),
            collision_policy: r.get("collision_policy"),
            max_accepted_file_bytes: r.get("max_accepted_file_bytes"),
            updated_at: r.get("updated_at"),
        })
        .collect();

        let contract_tombstones_v2 = sqlx::query(
            "SELECT contract_id, source_device_id, target_device_id, terminal_state, recorded_at
             FROM contract_tombstones_v2 ORDER BY contract_id ASC",
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|r| BackupContractTombstoneV2Row {
            contract_id: r.get("contract_id"),
            source_device_id: r.get("source_device_id"),
            target_device_id: r.get("target_device_id"),
            terminal_state: r.get("terminal_state"),
            recorded_at: r.get("recorded_at"),
        })
        .collect();

        let contract_revisions = sqlx::query(
            "SELECT contract_id, revision, source_device_id, target_device_id, document_json, document_digest, state, source_approved_at, target_approved_at, source_confirmed_at, activated_at_seq_no, updated_at
             FROM contract_revisions ORDER BY contract_id ASC, revision ASC",
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|r| BackupContractRevisionRow {
            contract_id: r.get("contract_id"),
            revision: r.get("revision"),
            source_device_id: r.get("source_device_id"),
            target_device_id: r.get("target_device_id"),
            document_json: r.get("document_json"),
            document_digest: r.get("document_digest"),
            state: r.get("state"),
            source_approved_at: r.get("source_approved_at"),
            target_approved_at: r.get("target_approved_at"),
            source_confirmed_at: r.get("source_confirmed_at"),
            activated_at_seq_no: r.get("activated_at_seq_no"),
            updated_at: r.get("updated_at"),
        })
        .collect();

        let contract_local_bindings = sqlx::query(
            "SELECT contract_id, mapping_id, source_collection_id, target_endpoint_id, updated_at
             FROM contract_local_bindings ORDER BY contract_id ASC, mapping_id ASC",
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|r| BackupContractLocalBindingRow {
            contract_id: r.get("contract_id"),
            mapping_id: r.get("mapping_id"),
            source_collection_id: r.get("source_collection_id"),
            target_endpoint_id: r.get("target_endpoint_id"),
            updated_at: r.get("updated_at"),
        })
        .collect();

        let contract_local_routing_policies = sqlx::query(
            "SELECT contract_id, mapping_id, preset_id, routing_rule_json, share_layout_preview_with_sender, collision_policy, updated_at
             FROM contract_local_routing_policies ORDER BY contract_id ASC, mapping_id ASC",
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|r| BackupContractLocalRoutingPolicyRow {
            contract_id: r.get("contract_id"),
            mapping_id: r.get("mapping_id"),
            preset_id: r.get("preset_id"),
            routing_rule_json: r.get("routing_rule_json"),
            share_layout_preview_with_sender: r.get("share_layout_preview_with_sender"),
            collision_policy: r.get("collision_policy"),
            updated_at: r.get("updated_at"),
        })
        .collect();

        let contract_aliases = sqlx::query(
            "SELECT contract_id, local_alias, updated_at FROM contract_aliases ORDER BY contract_id ASC",
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|r| BackupContractAliasRow {
            contract_id: r.get("contract_id"),
            local_alias: r.get("local_alias"),
            updated_at: r.get("updated_at"),
        })
        .collect();

        let contract_tombstones = sqlx::query(
            "SELECT contract_id, revision, source_device_id, target_device_id, terminal_state, document_digest, recorded_at
             FROM contract_tombstones ORDER BY contract_id ASC, revision ASC",
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|r| BackupContractTombstoneRow {
            contract_id: r.get("contract_id"),
            revision: r.get("revision"),
            source_device_id: r.get("source_device_id"),
            target_device_id: r.get("target_device_id"),
            terminal_state: r.get("terminal_state"),
            document_digest: r.get("document_digest"),
            recorded_at: r.get("recorded_at"),
        })
        .collect();

        let contract_storage_policy_history = sqlx::query(
            "SELECT policy_seq, contract_id, mapping_id, destination_root, preset_id, routing_rule_json, effective_peer_name, effective_from, superseded_at
             FROM contract_storage_policy_history ORDER BY policy_seq ASC",
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|r| BackupStoragePolicyHistoryRow {
            policy_seq: r.get("policy_seq"),
            contract_id: r.get("contract_id"),
            mapping_id: r.get("mapping_id"),
            destination_root: r.get("destination_root"),
            preset_id: r.get("preset_id"),
            routing_rule_json: r.get("routing_rule_json"),
            effective_peer_name: r.get("effective_peer_name"),
            effective_from: r.get("effective_from"),
            superseded_at: r.get("superseded_at"),
        })
        .collect();

        let contract_activation_baseline_state = sqlx::query(
            "SELECT contract_id, contract_revision, mapping_id, status, captured_at
             FROM contract_activation_baseline_state ORDER BY contract_id ASC, contract_revision ASC, mapping_id ASC",
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|r| BackupActivationBaselineStateRow {
            contract_id: r.get("contract_id"),
            contract_revision: r.get("contract_revision"),
            mapping_id: r.get("mapping_id"),
            status: r.get("status"),
            captured_at: r.get("captured_at"),
        })
        .collect();

        let contract_activation_baselines = sqlx::query(
            "SELECT contract_id, contract_revision, mapping_id, relative_path, byte_len, change_indicator
             FROM contract_activation_baselines ORDER BY contract_id ASC, contract_revision ASC, mapping_id ASC, relative_path ASC",
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|r| BackupActivationBaselineEntryRow {
            contract_id: r.get("contract_id"),
            contract_revision: r.get("contract_revision"),
            mapping_id: r.get("mapping_id"),
            relative_path: r.get("relative_path"),
            byte_len: r.get("byte_len"),
            change_indicator: r.get("change_indicator"),
        })
        .collect();

        let history = if include_history {
            let scan_runs = sqlx::query(
                "SELECT scan_run_id, collection_id, generation, outcome, entries_seen, skipped_symlinks, skipped_special_files, diagnostic_message, started_at, completed_at
                 FROM scan_runs ORDER BY collection_id ASC, generation ASC",
            )
            .fetch_all(&self.pool)
            .await?
            .into_iter()
            .map(|r| BackupScanRunRow {
                scan_run_id: r.get("scan_run_id"),
                collection_id: r.get("collection_id"),
                generation: r.get("generation"),
                outcome: r.get("outcome"),
                entries_seen: r.get("entries_seen"),
                skipped_symlinks: r.get("skipped_symlinks"),
                skipped_special_files: r.get("skipped_special_files"),
                diagnostic_message: r.get("diagnostic_message"),
                started_at: r.get("started_at"),
                completed_at: r.get("completed_at"),
            })
            .collect();

            let indexed_files = sqlx::query(
                "SELECT file_id, collection_id, provider_ref, provider_identity, relative_path, file_name, byte_len, change_indicator, metadata_json, extractor_version, content_digest, last_observed_generation, availability_state, updated_at
                 FROM indexed_files ORDER BY collection_id ASC, relative_path ASC",
            )
            .fetch_all(&self.pool)
            .await?
            .into_iter()
            .map(|r| BackupIndexedFileRow {
                file_id: r.get("file_id"),
                collection_id: r.get("collection_id"),
                provider_ref: r.get("provider_ref"),
                provider_identity: r.get("provider_identity"),
                relative_path: r.get("relative_path"),
                file_name: r.get("file_name"),
                byte_len: r.get("byte_len"),
                change_indicator: r.get("change_indicator"),
                metadata_json: r.get("metadata_json"),
                extractor_version: r.get("extractor_version"),
                content_digest: r.get("content_digest"),
                last_observed_generation: r.get("last_observed_generation"),
                availability_state: r.get("availability_state"),
                updated_at: r.get("updated_at"),
            })
            .collect();

            let observation_journal = sqlx::query(
                "SELECT seq_no, collection_id, file_id, event_type, relative_path, previous_relative_path, generation, version_id, details_json, occurred_at
                 FROM observation_journal ORDER BY seq_no ASC",
            )
            .fetch_all(&self.pool)
            .await?
            .into_iter()
            .map(|r| BackupObservationJournalRow {
                seq_no: r.get("seq_no"),
                collection_id: r.get("collection_id"),
                file_id: r.get("file_id"),
                event_type: r.get("event_type"),
                relative_path: r.get("relative_path"),
                previous_relative_path: r.get("previous_relative_path"),
                generation: r.get("generation"),
                version_id: r.get("version_id"),
                details_json: r.get("details_json"),
                occurred_at: r.get("occurred_at"),
            })
            .collect();

            let captured_versions = sqlx::query(
                "SELECT version_id, collection_id, file_id, relative_path, byte_len, content_digest, metadata_json, journal_seq_no, coherent_read_verified, source_change_indicator, captured_at
                 FROM captured_versions ORDER BY journal_seq_no ASC, version_id ASC",
            )
            .fetch_all(&self.pool)
            .await?
            .into_iter()
            .map(|r| BackupCapturedVersionRow {
                version_id: r.get("version_id"),
                collection_id: r.get("collection_id"),
                file_id: r.get("file_id"),
                relative_path: r.get("relative_path"),
                byte_len: r.get("byte_len"),
                content_digest: r.get("content_digest"),
                metadata_json: r.get("metadata_json"),
                journal_seq_no: r.get("journal_seq_no"),
                coherent_read_verified: r.get("coherent_read_verified"),
                source_change_indicator: r.get("source_change_indicator"),
                captured_at: r.get("captured_at"),
            })
            .collect();

            let deliveries = sqlx::query(
                "SELECT delivery_id, contract_id, contract_revision, contract_digest, mapping_id, version_id, source_relative_path, byte_len, content_digest, metadata_json, journal_seq_no, state, bytes_transferred, attempt_count, last_error_code, last_error_message, committed_archive_entry_id, provenance_hops_json, created_at, updated_at
                 FROM deliveries ORDER BY journal_seq_no ASC, delivery_id ASC",
            )
            .fetch_all(&self.pool)
            .await?
            .into_iter()
            .map(|r| BackupDeliveryRow {
                delivery_id: r.get("delivery_id"),
                contract_id: r.get("contract_id"),
                contract_revision: r.get("contract_revision"),
                contract_digest: r.get("contract_digest"),
                mapping_id: r.get("mapping_id"),
                version_id: r.get("version_id"),
                source_relative_path: r.get("source_relative_path"),
                byte_len: r.get("byte_len"),
                content_digest: r.get("content_digest"),
                metadata_json: r.get("metadata_json"),
                journal_seq_no: r.get("journal_seq_no"),
                state: r.get("state"),
                bytes_transferred: r.get("bytes_transferred"),
                attempt_count: r.get("attempt_count"),
                last_error_code: r.get("last_error_code"),
                last_error_message: r.get("last_error_message"),
                committed_archive_entry_id: r.get("committed_archive_entry_id"),
                provenance_hops_json: r.get("provenance_hops_json"),
                created_at: r.get("created_at"),
                updated_at: r.get("updated_at"),
            })
            .collect();

            let archive_entries = sqlx::query(
                "SELECT archive_entry_id, delivery_id, source_device_id, contract_id, contract_revision, contract_digest, mapping_id, source_relative_path, captured_version_id, routed_relative_path, byte_len, content_digest, metadata_json, recovery_record_ref, committed_at, storage_root, policy_seq, migrated_at, refreshed_at, entry_state, superseded_by_entry_id, missing_acknowledged_at, provenance_hops_json
                 FROM archive_entries ORDER BY committed_at ASC, archive_entry_id ASC",
            )
            .fetch_all(&self.pool)
            .await?
            .into_iter()
            .map(|r| BackupArchiveEntryRow {
                archive_entry_id: r.get("archive_entry_id"),
                delivery_id: r.get("delivery_id"),
                source_device_id: r.get("source_device_id"),
                contract_id: r.get("contract_id"),
                contract_revision: r.get("contract_revision"),
                contract_digest: r.get("contract_digest"),
                mapping_id: r.get("mapping_id"),
                source_relative_path: r.get("source_relative_path"),
                captured_version_id: r.get("captured_version_id"),
                routed_relative_path: r.get("routed_relative_path"),
                byte_len: r.get("byte_len"),
                content_digest: r.get("content_digest"),
                metadata_json: r.get("metadata_json"),
                recovery_record_ref: r.get("recovery_record_ref"),
                committed_at: r.get("committed_at"),
                storage_root: r.get("storage_root"),
                policy_seq: r.get("policy_seq"),
                migrated_at: r.get("migrated_at"),
                refreshed_at: r.get("refreshed_at"),
                entry_state: r.get("entry_state"),
                superseded_by_entry_id: r.get("superseded_by_entry_id"),
                missing_acknowledged_at: r.get("missing_acknowledged_at"),
                provenance_hops_json: r.get("provenance_hops_json"),
            })
            .collect();

            let contract_receive_sessions = sqlx::query(
                "SELECT contract_id, last_sync_added_files, last_sync_at FROM contract_receive_sessions ORDER BY contract_id ASC",
            )
            .fetch_all(&self.pool)
            .await?
            .into_iter()
            .map(|r| BackupContractReceiveSessionRow {
                contract_id: r.get("contract_id"),
                last_sync_added_files: r.get("last_sync_added_files"),
                last_sync_at: r.get("last_sync_at"),
            })
            .collect();

            let sync_feed_events = sqlx::query(
                "SELECT seq_no, event_id, event_kind, direction, severity, action_state, dedup_key, peer_device_id, contract_id, mapping_label, title, detail, payload_json, created_at, updated_at
                 FROM sync_feed_events ORDER BY seq_no ASC",
            )
            .fetch_all(&self.pool)
            .await?
            .into_iter()
            .map(|r| BackupSyncFeedEventRow {
                seq_no: r.get("seq_no"),
                event_id: r.get("event_id"),
                event_kind: r.get("event_kind"),
                direction: r.get("direction"),
                severity: r.get("severity"),
                action_state: r.get("action_state"),
                dedup_key: r.get("dedup_key"),
                peer_device_id: r.get("peer_device_id"),
                contract_id: r.get("contract_id"),
                mapping_label: r.get("mapping_label"),
                title: r.get("title"),
                detail: r.get("detail"),
                payload_json: r.get("payload_json"),
                created_at: r.get("created_at"),
                updated_at: r.get("updated_at"),
            })
            .collect();

            let audit_events = sqlx::query(
                "SELECT seq_no, audit_event_id, category, action, actor, details_json, occurred_at
                 FROM audit_events ORDER BY seq_no ASC",
            )
            .fetch_all(&self.pool)
            .await?
            .into_iter()
            .map(|r| BackupAuditEventRow {
                seq_no: r.get("seq_no"),
                audit_event_id: r.get("audit_event_id"),
                category: r.get("category"),
                action: r.get("action"),
                actor: r.get("actor"),
                details_json: r.get("details_json"),
                occurred_at: r.get("occurred_at"),
            })
            .collect();

            Some(BackupDatabaseHistorySnapshot {
                scan_runs,
                indexed_files,
                observation_journal,
                captured_versions,
                deliveries,
                archive_entries,
                contract_receive_sessions,
                sync_feed_events,
                audit_events,
            })
        } else {
            None
        };

        Ok(BackupDatabaseSnapshot {
            node_settings,
            trusted_peers,
            source_collections,
            file_type_mappings,
            organization_presets,
            contracts,
            contract_bindings,
            contract_local_policies,
            contract_tombstones_v2,
            contract_revisions,
            contract_local_bindings,
            contract_local_routing_policies,
            contract_aliases,
            contract_tombstones,
            contract_storage_policy_history,
            contract_activation_baseline_state,
            contract_activation_baselines,
            history,
        })
    }

    /// Atomically replaces persisted node configuration, peers, contracts, and optional history
    /// from a validated [`BackupDatabaseSnapshot`], preserving `management_tokens` and `_orcsync_migrations`.
    pub async fn restore_database_snapshot(
        &self,
        snapshot: &BackupDatabaseSnapshot,
    ) -> Result<usize, CoreError> {
        let include_history = snapshot.history.is_some();
        let _guard = self.writer_lock.lock().await;
        let mut tx = self.pool.begin().await?;

        // Clear tables in child-to-parent foreign-key order (never touch management_tokens or _orcsync_migrations).
        for table in [
            "target_staging_publications",
            "migration_items",
            "migration_jobs",
            "contract_refresh_items",
            "contract_refresh_requests",
            "deliveries",
            "captured_versions",
            "spool_objects",
            "observation_journal",
            "indexed_files",
            "scan_runs",
            "archive_entries",
            "contract_receive_sessions",
            "contract_activation_baselines",
            "contract_activation_baseline_state",
            "contract_storage_policy_history",
            "contract_aliases",
            "contract_local_policies",
            "contract_bindings",
            "contracts",
            "contract_tombstones_v2",
            "contract_local_routing_policies",
            "contract_local_bindings",
            "contract_revisions",
            "contract_tombstones",
            "source_collections",
            "trusted_peers",
            "organization_presets",
            "file_type_mappings",
            "sync_feed_events",
            "audit_events",
            "node_settings",
        ] {
            let sql = format!("DELETE FROM {table}");
            sqlx::query(&sql).execute(&mut *tx).await.map_err(|e| {
                CoreError::new(
                    ErrorCode::InternalFailure,
                    format!("Failed clearing table {table} during restore: {e}"),
                )
            })?;
        }

        // Reset autoincrement counters if sqlite_sequence exists.
        let has_seq_table: Option<String> = sqlx::query_scalar(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name = 'sqlite_sequence'",
        )
        .fetch_optional(&mut *tx)
        .await?;
        if has_seq_table.is_some() {
            sqlx::query(
                "DELETE FROM sqlite_sequence WHERE name IN ('observation_journal', 'audit_events', 'sync_feed_events', 'contract_storage_policy_history')",
            )
            .execute(&mut *tx)
            .await?;
        }

        for r in &snapshot.node_settings {
            sqlx::query("INSERT INTO node_settings (key, value_json, updated_at) VALUES (?, ?, ?)")
                .bind(&r.key)
                .bind(&r.value_json)
                .bind(&r.updated_at)
                .execute(&mut *tx)
                .await?;
        }

        for r in &snapshot.trusted_peers {
            sqlx::query(
                "INSERT INTO trusted_peers (device_id, display_name, local_alias, cert_pem, cert_fingerprint_blake3, endpoint_addr, paired_at, revoked, capabilities_json, capabilities_generation)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&r.device_id)
            .bind(&r.display_name)
            .bind(&r.local_alias)
            .bind(&r.cert_pem)
            .bind(&r.cert_fingerprint_blake3)
            .bind(&r.endpoint_addr)
            .bind(&r.paired_at)
            .bind(r.revoked)
            .bind(&r.capabilities_json)
            .bind(r.capabilities_generation)
            .execute(&mut *tx)
            .await?;
        }

        for r in &snapshot.source_collections {
            let latest_gen = if include_history { r.latest_generation } else { 0 };
            sqlx::query(
                "INSERT INTO source_collections (collection_id, label, adapter_kind, latest_generation, availability_state, created_at)
                 VALUES (?, ?, ?, ?, ?, ?)",
            )
            .bind(&r.collection_id)
            .bind(&r.label)
            .bind(&r.adapter_kind)
            .bind(latest_gen)
            .bind(&r.availability_state)
            .bind(&r.created_at)
            .execute(&mut *tx)
            .await?;
        }

        for r in &snapshot.file_type_mappings {
            sqlx::query(
                "INSERT INTO file_type_mappings (category_name, extensions_json, mime_types_json, is_system_fallback, sort_order, updated_at)
                 VALUES (?, ?, ?, ?, ?, ?)",
            )
            .bind(&r.category_name)
            .bind(&r.extensions_json)
            .bind(&r.mime_types_json)
            .bind(r.is_system_fallback)
            .bind(r.sort_order)
            .bind(&r.updated_at)
            .execute(&mut *tx)
            .await?;
        }

        for r in &snapshot.organization_presets {
            sqlx::query(
                "INSERT INTO organization_presets (preset_id, name, subtitle, icon_key, default_destination_root, routing_rule_json, max_accepted_file_bytes, sort_order, created_at, updated_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&r.preset_id)
            .bind(&r.name)
            .bind(&r.subtitle)
            .bind(&r.icon_key)
            .bind(&r.default_destination_root)
            .bind(&r.routing_rule_json)
            .bind(r.max_accepted_file_bytes)
            .bind(r.sort_order)
            .bind(&r.created_at)
            .bind(&r.updated_at)
            .execute(&mut *tx)
            .await?;
        }

        for r in &snapshot.contracts {
            let activated_seq = if include_history {
                r.activated_at_seq_no
            } else {
                0
            };
            sqlx::query(
                "INSERT INTO contracts (
                    contract_id, protocol_version, source_device_id, target_device_id, label,
                    selection_start_mode, rename_policy, include_extensions_json, max_file_bytes,
                    expires_at, state, source_approved_at, target_approved_at, activated_at_seq_no,
                    shared_layout_preview, updated_at, one_time, one_time_file_count, one_time_total_bytes
                 ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&r.contract_id)
            .bind(r.protocol_version)
            .bind(&r.source_device_id)
            .bind(&r.target_device_id)
            .bind(&r.label)
            .bind(&r.selection_start_mode)
            .bind(&r.rename_policy)
            .bind(&r.include_extensions_json)
            .bind(r.max_file_bytes)
            .bind(&r.expires_at)
            .bind(&r.state)
            .bind(&r.source_approved_at)
            .bind(&r.target_approved_at)
            .bind(activated_seq)
            .bind(&r.shared_layout_preview)
            .bind(&r.updated_at)
            .bind(r.one_time)
            .bind(r.one_time_file_count)
            .bind(r.one_time_total_bytes)
            .execute(&mut *tx)
            .await?;
        }

        for r in &snapshot.contract_bindings {
            sqlx::query(
                "INSERT INTO contract_bindings (contract_id, source_collection_id, target_endpoint_id, updated_at)
                 VALUES (?, ?, ?, ?)",
            )
            .bind(&r.contract_id)
            .bind(&r.source_collection_id)
            .bind(&r.target_endpoint_id)
            .bind(&r.updated_at)
            .execute(&mut *tx)
            .await?;
        }

        for r in &snapshot.contract_local_policies {
            sqlx::query(
                "INSERT INTO contract_local_policies (
                    contract_id, preset_id, routing_rule_json, share_layout_preview_with_sender,
                    collision_policy, max_accepted_file_bytes, updated_at
                 ) VALUES (?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&r.contract_id)
            .bind(&r.preset_id)
            .bind(&r.routing_rule_json)
            .bind(r.share_layout_preview_with_sender)
            .bind(&r.collision_policy)
            .bind(r.max_accepted_file_bytes)
            .bind(&r.updated_at)
            .execute(&mut *tx)
            .await?;
        }

        for r in &snapshot.contract_tombstones_v2 {
            sqlx::query(
                "INSERT INTO contract_tombstones_v2 (contract_id, source_device_id, target_device_id, terminal_state, recorded_at)
                 VALUES (?, ?, ?, ?, ?)",
            )
            .bind(&r.contract_id)
            .bind(&r.source_device_id)
            .bind(&r.target_device_id)
            .bind(&r.terminal_state)
            .bind(&r.recorded_at)
            .execute(&mut *tx)
            .await?;
        }

        for r in &snapshot.contract_revisions {
            // When importing without history, reset activated_at_seq_no to 0 because
            // observation_journal starts fresh at seq_no 1; FromActivation still skips
            // pre-existing files via contract_activation_baselines.
            let activated_seq = if include_history {
                r.activated_at_seq_no
            } else {
                0
            };
            sqlx::query(
                "INSERT INTO contract_revisions (contract_id, revision, source_device_id, target_device_id, document_json, document_digest, state, source_approved_at, target_approved_at, source_confirmed_at, activated_at_seq_no, updated_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&r.contract_id)
            .bind(r.revision)
            .bind(&r.source_device_id)
            .bind(&r.target_device_id)
            .bind(&r.document_json)
            .bind(&r.document_digest)
            .bind(&r.state)
            .bind(&r.source_approved_at)
            .bind(&r.target_approved_at)
            .bind(&r.source_confirmed_at)
            .bind(activated_seq)
            .bind(&r.updated_at)
            .execute(&mut *tx)
            .await?;
        }

        for r in &snapshot.contract_local_bindings {
            sqlx::query(
                "INSERT INTO contract_local_bindings (contract_id, mapping_id, source_collection_id, target_endpoint_id, updated_at)
                 VALUES (?, ?, ?, ?, ?)",
            )
            .bind(&r.contract_id)
            .bind(&r.mapping_id)
            .bind(&r.source_collection_id)
            .bind(&r.target_endpoint_id)
            .bind(&r.updated_at)
            .execute(&mut *tx)
            .await?;
        }

        for r in &snapshot.contract_local_routing_policies {
            sqlx::query(
                "INSERT INTO contract_local_routing_policies (contract_id, mapping_id, preset_id, routing_rule_json, share_layout_preview_with_sender, collision_policy, updated_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&r.contract_id)
            .bind(&r.mapping_id)
            .bind(&r.preset_id)
            .bind(&r.routing_rule_json)
            .bind(r.share_layout_preview_with_sender)
            .bind(&r.collision_policy)
            .bind(&r.updated_at)
            .execute(&mut *tx)
            .await?;
        }

        for r in &snapshot.contract_aliases {
            sqlx::query(
                "INSERT INTO contract_aliases (contract_id, local_alias, updated_at) VALUES (?, ?, ?)",
            )
            .bind(&r.contract_id)
            .bind(&r.local_alias)
            .bind(&r.updated_at)
            .execute(&mut *tx)
            .await?;
        }

        for r in &snapshot.contract_tombstones {
            sqlx::query(
                "INSERT INTO contract_tombstones (contract_id, revision, source_device_id, target_device_id, terminal_state, document_digest, recorded_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&r.contract_id)
            .bind(r.revision)
            .bind(&r.source_device_id)
            .bind(&r.target_device_id)
            .bind(&r.terminal_state)
            .bind(&r.document_digest)
            .bind(&r.recorded_at)
            .execute(&mut *tx)
            .await?;
        }

        for r in &snapshot.contract_storage_policy_history {
            sqlx::query(
                "INSERT INTO contract_storage_policy_history (policy_seq, contract_id, mapping_id, destination_root, preset_id, routing_rule_json, effective_peer_name, effective_from, superseded_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(r.policy_seq)
            .bind(&r.contract_id)
            .bind(&r.mapping_id)
            .bind(&r.destination_root)
            .bind(&r.preset_id)
            .bind(&r.routing_rule_json)
            .bind(&r.effective_peer_name)
            .bind(&r.effective_from)
            .bind(&r.superseded_at)
            .execute(&mut *tx)
            .await?;
        }

        for r in &snapshot.contract_activation_baseline_state {
            sqlx::query(
                "INSERT INTO contract_activation_baseline_state (contract_id, contract_revision, mapping_id, status, captured_at)
                 VALUES (?, ?, ?, ?, ?)",
            )
            .bind(&r.contract_id)
            .bind(r.contract_revision)
            .bind(&r.mapping_id)
            .bind(&r.status)
            .bind(&r.captured_at)
            .execute(&mut *tx)
            .await?;
        }

        for r in &snapshot.contract_activation_baselines {
            sqlx::query(
                "INSERT INTO contract_activation_baselines (contract_id, contract_revision, mapping_id, relative_path, byte_len, change_indicator)
                 VALUES (?, ?, ?, ?, ?, ?)",
            )
            .bind(&r.contract_id)
            .bind(r.contract_revision)
            .bind(&r.mapping_id)
            .bind(&r.relative_path)
            .bind(r.byte_len)
            .bind(&r.change_indicator)
            .execute(&mut *tx)
            .await?;
        }

        let mut history_count = 0usize;
        if let Some(ref hist) = snapshot.history {
            for r in &hist.scan_runs {
                sqlx::query(
                    "INSERT INTO scan_runs (scan_run_id, collection_id, generation, outcome, entries_seen, skipped_symlinks, skipped_special_files, diagnostic_message, started_at, completed_at)
                     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                )
                .bind(&r.scan_run_id)
                .bind(&r.collection_id)
                .bind(r.generation)
                .bind(&r.outcome)
                .bind(r.entries_seen)
                .bind(r.skipped_symlinks)
                .bind(r.skipped_special_files)
                .bind(&r.diagnostic_message)
                .bind(&r.started_at)
                .bind(&r.completed_at)
                .execute(&mut *tx)
                .await?;
            }

            for r in &hist.indexed_files {
                sqlx::query(
                    "INSERT INTO indexed_files (file_id, collection_id, provider_ref, provider_identity, relative_path, file_name, byte_len, change_indicator, metadata_json, extractor_version, content_digest, last_observed_generation, availability_state, updated_at)
                     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                )
                .bind(&r.file_id)
                .bind(&r.collection_id)
                .bind(&r.provider_ref)
                .bind(&r.provider_identity)
                .bind(&r.relative_path)
                .bind(&r.file_name)
                .bind(r.byte_len)
                .bind(&r.change_indicator)
                .bind(&r.metadata_json)
                .bind(r.extractor_version)
                .bind(&r.content_digest)
                .bind(r.last_observed_generation)
                .bind(&r.availability_state)
                .bind(&r.updated_at)
                .execute(&mut *tx)
                .await?;
            }

            for r in &hist.observation_journal {
                sqlx::query(
                    "INSERT INTO observation_journal (seq_no, collection_id, file_id, event_type, relative_path, previous_relative_path, generation, version_id, details_json, occurred_at)
                     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                )
                .bind(r.seq_no)
                .bind(&r.collection_id)
                .bind(&r.file_id)
                .bind(&r.event_type)
                .bind(&r.relative_path)
                .bind(&r.previous_relative_path)
                .bind(r.generation)
                .bind(&r.version_id)
                .bind(&r.details_json)
                .bind(&r.occurred_at)
                .execute(&mut *tx)
                .await?;
            }

            for r in &hist.captured_versions {
                sqlx::query(
                    "INSERT INTO captured_versions (version_id, collection_id, file_id, relative_path, byte_len, content_digest, metadata_json, spool_object_id, journal_seq_no, coherent_read_verified, source_change_indicator, captured_at)
                     VALUES (?, ?, ?, ?, ?, ?, ?, NULL, ?, ?, ?, ?)",
                )
                .bind(&r.version_id)
                .bind(&r.collection_id)
                .bind(&r.file_id)
                .bind(&r.relative_path)
                .bind(r.byte_len)
                .bind(&r.content_digest)
                .bind(&r.metadata_json)
                .bind(r.journal_seq_no)
                .bind(r.coherent_read_verified)
                .bind(&r.source_change_indicator)
                .bind(&r.captured_at)
                .execute(&mut *tx)
                .await?;
            }

            for r in &hist.deliveries {
                // Any in-flight state at export time becomes pending on restore so it retries cleanly.
                let restored_state = if r.state == "offered" || r.state == "transferring" {
                    "pending"
                } else {
                    r.state.as_str()
                };
                sqlx::query(
                    "INSERT INTO deliveries (delivery_id, contract_id, contract_revision, contract_digest, mapping_id, version_id, source_relative_path, byte_len, content_digest, metadata_json, journal_seq_no, state, bytes_transferred, attempt_count, last_error_code, last_error_message, committed_archive_entry_id, refresh_request_id, provenance_hops_json, created_at, updated_at)
                     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, NULL, ?, ?, ?)",
                )
                .bind(&r.delivery_id)
                .bind(&r.contract_id)
                .bind(r.contract_revision)
                .bind(&r.contract_digest)
                .bind(&r.mapping_id)
                .bind(&r.version_id)
                .bind(&r.source_relative_path)
                .bind(r.byte_len)
                .bind(&r.content_digest)
                .bind(&r.metadata_json)
                .bind(r.journal_seq_no)
                .bind(restored_state)
                .bind(r.bytes_transferred)
                .bind(r.attempt_count)
                .bind(&r.last_error_code)
                .bind(&r.last_error_message)
                .bind(&r.committed_archive_entry_id)
                .bind(&r.provenance_hops_json)
                .bind(&r.created_at)
                .bind(&r.updated_at)
                .execute(&mut *tx)
                .await?;
            }

            for r in &hist.archive_entries {
                sqlx::query(
                    "INSERT INTO archive_entries (archive_entry_id, delivery_id, source_device_id, contract_id, contract_revision, contract_digest, mapping_id, source_relative_path, captured_version_id, routed_relative_path, byte_len, content_digest, metadata_json, recovery_record_ref, committed_at, storage_root, policy_seq, migrated_at, refreshed_at, entry_state, superseded_by_entry_id, missing_acknowledged_at, provenance_hops_json)
                     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                )
                .bind(&r.archive_entry_id)
                .bind(&r.delivery_id)
                .bind(&r.source_device_id)
                .bind(&r.contract_id)
                .bind(r.contract_revision)
                .bind(&r.contract_digest)
                .bind(&r.mapping_id)
                .bind(&r.source_relative_path)
                .bind(&r.captured_version_id)
                .bind(&r.routed_relative_path)
                .bind(r.byte_len)
                .bind(&r.content_digest)
                .bind(&r.metadata_json)
                .bind(&r.recovery_record_ref)
                .bind(&r.committed_at)
                .bind(&r.storage_root)
                .bind(r.policy_seq)
                .bind(&r.migrated_at)
                .bind(&r.refreshed_at)
                .bind(&r.entry_state)
                .bind(&r.superseded_by_entry_id)
                .bind(&r.missing_acknowledged_at)
                .bind(&r.provenance_hops_json)
                .execute(&mut *tx)
                .await?;
            }

            for r in &hist.contract_receive_sessions {
                sqlx::query(
                    "INSERT INTO contract_receive_sessions (contract_id, last_sync_added_files, last_sync_at)
                     VALUES (?, ?, ?)",
                )
                .bind(&r.contract_id)
                .bind(r.last_sync_added_files)
                .bind(&r.last_sync_at)
                .execute(&mut *tx)
                .await?;
            }

            for r in &hist.sync_feed_events {
                sqlx::query(
                    "INSERT INTO sync_feed_events (seq_no, event_id, event_kind, direction, severity, action_state, dedup_key, peer_device_id, contract_id, mapping_label, title, detail, payload_json, created_at, updated_at)
                     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                )
                .bind(r.seq_no)
                .bind(&r.event_id)
                .bind(&r.event_kind)
                .bind(&r.direction)
                .bind(&r.severity)
                .bind(&r.action_state)
                .bind(&r.dedup_key)
                .bind(&r.peer_device_id)
                .bind(&r.contract_id)
                .bind(&r.mapping_label)
                .bind(&r.title)
                .bind(&r.detail)
                .bind(&r.payload_json)
                .bind(&r.created_at)
                .bind(&r.updated_at)
                .execute(&mut *tx)
                .await?;
            }

            for r in &hist.audit_events {
                sqlx::query(
                    "INSERT INTO audit_events (seq_no, audit_event_id, category, action, actor, details_json, occurred_at)
                     VALUES (?, ?, ?, ?, ?, ?, ?)",
                )
                .bind(r.seq_no)
                .bind(&r.audit_event_id)
                .bind(&r.category)
                .bind(&r.action)
                .bind(&r.actor)
                .bind(&r.details_json)
                .bind(&r.occurred_at)
                .execute(&mut *tx)
                .await?;
            }

            history_count = hist.archive_entries.len() + hist.deliveries.len();
        }

        tx.commit().await?;
        Ok(history_count)
    }
}
