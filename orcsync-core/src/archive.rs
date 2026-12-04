use crate::contracts::{ContractManager, TargetMappingTerms};
use crate::domain::{
    ArchiveEntryId, ArchiveEntryState, CollisionPolicy, ContentDigest, ContractId, ContractState,
    CoreError, DeliveryId, DeviceId, DurabilityGuarantee, ErrorCode, ExtractedMetadata, MappingId,
    PublicationState, RefreshItemState, RefreshRequestId, RefreshRequestStatus, VersionId,
};
use crate::migration::MigrationCoordinator;
use crate::persistence::{
    ArchiveEntryRecord, FileTypeMappingRecord, PersistenceStore, TargetStagingRecord,
};
use crate::platform::{
    AndroidSafTargetAdapter, DurableRecoveryRecord, LocalFilesystemTargetAdapter, TargetAdapter,
};
use crate::routing::{
    allocate_timestamp_collision_path, evaluate_routing, paths_equivalent_under_policy,
    resolve_routing_timestamp_utc, RoutingContext, RoutingDecision, RoutingInput,
};
use crate::saf_bridge::AndroidSafTargetBridge;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock as StdRwLock};
use tokio::sync::Mutex;

/// Lightweight in-memory index of existing archive and staging paths for O(1) collision checks across a batch.
struct CollisionPathIndex {
    /// Keyed by lowercase path (NFC-safe superset); checked with exact `paths_equivalent_under_policy`.
    by_lower: HashMap<String, Vec<(Option<DeliveryId>, String, ContentDigest)>>,
}

impl CollisionPathIndex {
    async fn load(store: &PersistenceStore) -> Result<Self, CoreError> {
        let catalog = store.list_archive_path_digests().await?;
        let stagings = store.list_incomplete_staging_path_digests().await?;
        let mut by_lower: HashMap<String, Vec<(Option<DeliveryId>, String, ContentDigest)>> =
            HashMap::with_capacity(catalog.len() + stagings.len());
        for (path, digest) in catalog {
            by_lower
                .entry(path.to_lowercase())
                .or_default()
                .push((None, path, digest));
        }
        for (did, path, digest) in stagings {
            by_lower
                .entry(path.to_lowercase())
                .or_default()
                .push((Some(did), path, digest));
        }
        Ok(Self { by_lower })
    }

    fn has_conflict(
        &self,
        candidate_path: &str,
        offer_delivery_id: &DeliveryId,
        offer_digest: &ContentDigest,
        policy: &crate::domain::TargetNamingPolicy,
    ) -> bool {
        let key = candidate_path.to_lowercase();
        let Some(entries) = self.by_lower.get(&key) else {
            return false;
        };
        entries.iter().any(|(did_opt, existing_path, existing_digest)| {
            if let Some(did) = did_opt {
                if did == offer_delivery_id {
                    return false;
                }
            }
            paths_equivalent_under_policy(existing_path, candidate_path, policy)
                && existing_digest != offer_digest
        })
    }

    fn record_staging(&mut self, delivery_id: DeliveryId, path: String, digest: ContentDigest) {
        self.by_lower
            .entry(path.to_lowercase())
            .or_default()
            .push((Some(delivery_id), path, digest));
    }

    fn remove_path(&mut self, path: &str, policy: &crate::domain::TargetNamingPolicy) {
        let key = path.to_lowercase();
        if let Some(vec) = self.by_lower.get_mut(&key) {
            vec.retain(|(_, existing_path, _)| {
                !paths_equivalent_under_policy(existing_path, path, policy)
            });
            if vec.is_empty() {
                self.by_lower.remove(&key);
            }
        }
    }
}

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

/// Manages target staging, crash-consistent publication, catalog queries, export, and recovery (Section 14).
#[derive(Clone)]
pub struct ArchiveManager {
    store: PersistenceStore,
    target_adapter: Arc<StdRwLock<Arc<dyn TargetAdapter>>>,
    saf_target_bridge: Arc<StdRwLock<Option<Arc<dyn AndroidSafTargetBridge>>>>,
    local_staging_root: Arc<StdRwLock<PathBuf>>,
    local_recovery_root: Arc<StdRwLock<PathBuf>>,
    /// Serializes commit and revocation decisions so no commit is authorized after revocation completes (Section 13).
    commit_revocation_gate: Arc<Mutex<()>>,
    /// Per-contract migration gate so incoming transfers never race with local destination migration (ADR-0002 D3.1).
    migration_coordinator: MigrationCoordinator,
}

impl ArchiveManager {
    pub fn new(store: PersistenceStore, target_adapter: Arc<dyn TargetAdapter>) -> Self {
        Self::with_migration_coordinator(store, target_adapter, MigrationCoordinator::new())
    }

    pub fn with_migration_coordinator(
        store: PersistenceStore,
        target_adapter: Arc<dyn TargetAdapter>,
        migration_coordinator: MigrationCoordinator,
    ) -> Self {
        let base_dir = target_adapter
            .root_path()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(std::env::temp_dir);
        Self {
            store,
            target_adapter: Arc::new(StdRwLock::new(target_adapter)),
            saf_target_bridge: Arc::new(StdRwLock::new(None)),
            local_staging_root: Arc::new(StdRwLock::new(base_dir.join("staging_saf"))),
            local_recovery_root: Arc::new(StdRwLock::new(base_dir.join("recovery_saf"))),
            commit_revocation_gate: Arc::new(Mutex::new(())),
            migration_coordinator,
        }
    }

    /// Configures the Android SAF receiver target bridge and local POSIX staging/recovery directories (ADR-0003 D2).
    pub fn configure_saf_target(
        &self,
        bridge: Arc<dyn AndroidSafTargetBridge>,
        local_staging_root: PathBuf,
        local_recovery_root: PathBuf,
    ) {
        if let Ok(mut g) = self.saf_target_bridge.write() {
            *g = Some(bridge);
        }
        if let Ok(mut g) = self.local_staging_root.write() {
            *g = local_staging_root;
        }
        if let Ok(mut g) = self.local_recovery_root.write() {
            *g = local_recovery_root;
        }
    }

    pub fn saf_target_bridge(&self) -> Option<Arc<dyn AndroidSafTargetBridge>> {
        self.saf_target_bridge
            .read()
            .ok()
            .and_then(|g| g.clone())
    }

    pub async fn resolve_saf_subfolder(
        &self,
        root_uri: &str,
        subfolder_name: &str,
    ) -> Result<String, CoreError> {
        let bridge = self.saf_target_bridge().ok_or_else(|| {
            CoreError::new(
                ErrorCode::UnsupportedCapability,
                "Android SAF target bridge is not available on this platform",
            )
        })?;
        bridge.target_resolve_subfolder(root_uri, subfolder_name).await
    }

    pub fn migration_coordinator(&self) -> &MigrationCoordinator {
        &self.migration_coordinator
    }

    pub fn target_adapter(&self) -> Arc<dyn TargetAdapter> {
        self.target_adapter
            .read()
            .expect("target_adapter lock poisoned")
            .clone()
    }

    pub fn set_default_target_adapter(&self, adapter: Arc<dyn TargetAdapter>) {
        if let Ok(mut guard) = self.target_adapter.write() {
            *guard = adapter;
        }
    }

    pub fn default_root_identifier(&self) -> String {
        let id = self.target_adapter().root_identifier();
        if id.trim().is_empty() {
            "default_archive".to_string()
        } else {
            id
        }
    }

    /// Centralized root-to-adapter factory (ADR-0003 D2.1).
    /// Resolves `"default_archive"` / empty string to the current default target adapter,
    /// `content://` URIs to `AndroidSafTargetAdapter`, and POSIX absolute paths to `LocalFilesystemTargetAdapter`.
    pub async fn adapter_for_root(&self, root: &str) -> Result<Arc<dyn TargetAdapter>, CoreError> {
        let trimmed = root.trim();
        if trimmed.is_empty() || trimmed == "default_archive" {
            return Ok(self.target_adapter());
        }
        let default = self.target_adapter();
        if default.root_identifier() == trimmed {
            return Ok(default);
        }
        if trimmed.starts_with("content://") {
            let bridge = self.saf_target_bridge().ok_or_else(|| {
                CoreError::new(
                    ErrorCode::UnsupportedCapability,
                    "Android SAF receiver storage bridge is not initialized on this device",
                )
            })?;
            let check = bridge.target_check(trimmed).await?;
            if check.state == crate::domain::AvailabilityState::PermissionDenied || !check.writable
            {
                return Err(CoreError::new(
                    ErrorCode::MissingPermission,
                    check.detail.unwrap_or_else(|| {
                        "Selected Android folder does not have persisted read/write permission"
                            .to_string()
                    }),
                ));
            }
            if check.state != crate::domain::AvailabilityState::Available {
                return Err(CoreError::new(
                    ErrorCode::UnavailableSource,
                    check.detail.unwrap_or_else(|| {
                        "Selected Android folder is currently unavailable".to_string()
                    }),
                ));
            }
            let staging_root = self
                .local_staging_root
                .read()
                .expect("local_staging_root lock poisoned")
                .clone();
            let recovery_root = self
                .local_recovery_root
                .read()
                .expect("local_recovery_root lock poisoned")
                .clone();
            return Ok(Arc::new(AndroidSafTargetAdapter::new(
                trimmed,
                bridge,
                staging_root,
                recovery_root,
                &check,
            )));
        }
        let path = Path::new(trimmed);
        if !path.is_absolute() {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                format!("Destination folder must be an absolute path: '{trimmed}'"),
            ));
        }
        match tokio::fs::metadata(path).await {
            Ok(m) if m.is_dir() => {}
            Ok(_) => {
                return Err(CoreError::new(
                    ErrorCode::ValidationError,
                    format!("Destination path '{trimmed}' is a file, not a directory"),
                ));
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                tokio::fs::create_dir_all(path).await?;
            }
            Err(e) => return Err(CoreError::from(e)),
        }
        Ok(Arc::new(
            LocalFilesystemTargetAdapter::with_default_desktop_capabilities(path),
        ))
    }

    pub fn commit_revocation_gate(&self) -> &Arc<Mutex<()>> {
        &self.commit_revocation_gate
    }

    /// Resolves the target adapter for a contract mapping's private local destination binding.
    /// Falls back to the default `target_adapter` when unset or `"default_archive"`.
    async fn resolve_target_adapter_for_mapping(
        &self,
        contract_id: &ContractId,
        mapping_id: &MappingId,
    ) -> Result<Arc<dyn TargetAdapter>, CoreError> {
        if let Some((_, Some(endpoint))) = self
            .store
            .get_contract_mapping_binding(contract_id, mapping_id)
            .await?
        {
            let trimmed = endpoint.trim();
            if !trimmed.is_empty()
                && trimmed != "default_archive"
                && (trimmed.starts_with("content://") || Path::new(trimmed).is_absolute())
            {
                return self.adapter_for_root(trimmed).await;
            }
        }
        Ok(self.target_adapter())
    }

    /// Evaluates a delivery manifest offer on the target, checking authorization, contract status,
    /// idempotency against prior commits, resumable staging offset, and collision-safe routing (Sections 13 & 14).
    pub async fn admit_delivery_offer(
        &self,
        offer: &DeliveryManifestOffer,
        min_free_bytes: u64,
    ) -> Result<ManifestAdmissionOutcome, CoreError> {
        let mut index = CollisionPathIndex::load(&self.store).await?;
        let file_types = self.store.list_file_type_mappings().await?;
        self.admit_delivery_offer_with_index(offer, min_free_bytes, &mut index, &file_types)
            .await
    }

    /// Evaluates a batch of delivery manifest offers loading the collision index and file-type registry once ($O(N)$ instead of $O(N^2)$).
    pub async fn admit_delivery_offers_batch(
        &self,
        offers: &[DeliveryManifestOffer],
        min_free_bytes: u64,
    ) -> Result<Vec<(DeliveryId, ManifestAdmissionOutcome)>, CoreError> {
        let mut index = CollisionPathIndex::load(&self.store).await?;
        let file_types = self.store.list_file_type_mappings().await?;
        let mut outcomes = Vec::with_capacity(offers.len());
        for offer in offers {
            let outcome = self
                .admit_delivery_offer_with_index(offer, min_free_bytes, &mut index, &file_types)
                .await?;
            outcomes.push((offer.delivery_id.clone(), outcome));
        }
        Ok(outcomes)
    }

    async fn admit_delivery_offer_with_index(
        &self,
        offer: &DeliveryManifestOffer,
        min_free_bytes: u64,
        collision_index: &mut CollisionPathIndex,
        file_types: &[FileTypeMappingRecord],
    ) -> Result<ManifestAdmissionOutcome, CoreError> {
        // 0. Reject new admissions while this contract is undergoing local destination migration (ADR-0002 D3.1)
        self.migration_coordinator
            .check_incoming_allowed(&offer.contract_id)
            .await?;

        // 0b. Authorize refresh offers against locally persisted receiver refresh requests (ADR-0002 D5 / E17)
        let authorized_refresh: Option<(RefreshRequestId, ArchiveEntryId)> =
            match (&offer.refresh_request_id, &offer.replaces_archive_entry_id) {
                (None, None) => None,
                (Some(rfr_id), Some(replaces_id)) => {
                    let req = self
                        .store
                        .get_refresh_request(rfr_id)
                        .await?
                        .ok_or_else(|| {
                            CoreError::new(
                                ErrorCode::Unauthorized,
                                "Unsolicited or unknown refresh_request_id",
                            )
                        })?;
                    if req.direction != "receiver_requested"
                        || req.contract_id != offer.contract_id
                        || req.peer_device_id != offer.source_device_id
                        || !matches!(
                            req.status,
                            RefreshRequestStatus::QueuedForPeer
                                | RefreshRequestStatus::Requested
                                | RefreshRequestStatus::InProgress
                        )
                    {
                        return Err(CoreError::new(
                            ErrorCode::Unauthorized,
                            "Refresh request is not an active receiver-authorized refresh for this contract",
                        ));
                    }
                    let item = self
                        .store
                        .get_refresh_item(rfr_id, replaces_id)
                        .await?
                        .ok_or_else(|| {
                            CoreError::new(
                                ErrorCode::Unauthorized,
                                "Archive entry is not part of the authorized refresh request",
                            )
                        })?;
                    if item.mapping_id != offer.mapping_id
                        || item.expected_content_digest != offer.content_digest
                        || item.expected_byte_len != offer.byte_len
                    {
                        return Err(CoreError::new(
                            ErrorCode::ValidationError,
                            "Refresh delivery offer does not match expected immutable entry digest/length",
                        ));
                    }
                    if item.state == RefreshItemState::Refreshed {
                        if let Some(existing_entry) =
                            self.store.get_archive_entry(replaces_id).await?
                        {
                            return Ok(ManifestAdmissionOutcome::AlreadyCommitted {
                                archive_entry_id: existing_entry.archive_entry_id,
                                routed_relative_path: existing_entry.routed_relative_path,
                            });
                        }
                    }
                    Some((rfr_id.clone(), replaces_id.clone()))
                }
                _ => {
                    return Err(CoreError::new(
                        ErrorCode::ValidationError,
                        "Refresh offer must specify both refresh_request_id and replaces_archive_entry_id",
                    ));
                }
            };

        // 1. Check if already committed (crash after commit before ack returns prior ack on retry - Section 14)
        if let Some(existing_committed) = self
            .store
            .get_archive_entry_by_delivery(&offer.delivery_id)
            .await?
        {
            self.verify_immutable_delivery_identity(offer, &existing_committed)?;
            return Ok(ManifestAdmissionOutcome::AlreadyCommitted {
                archive_entry_id: existing_committed.archive_entry_id,
                routed_relative_path: existing_committed.routed_relative_path,
            });
        }

        // 2. Check existing staging record for immutable field consistency
        let existing_staging = self.store.get_target_staging(&offer.delivery_id).await?;
        if let Some(ref st) = existing_staging {
            if st.source_device_id != offer.source_device_id
                || st.contract_id != offer.contract_id
                || st.contract_revision != offer.contract_revision
                || st.contract_digest != offer.contract_digest
                || st.mapping_id != offer.mapping_id
                || st.captured_version_id != offer.captured_version_id
                || st.source_relative_path != offer.source_relative_path
                || st.byte_len != offer.byte_len
                || st.content_digest != offer.content_digest
            {
                return Err(CoreError::new(
                    ErrorCode::ValidationError,
                    "Protocol error: reused delivery_id with different immutable manifest fields",
                ));
            }
        }

        // 3. Validate contract authorization and mapping terms
        let (terms, peer_name, sync_name) = self
            .validate_active_contract_and_mapping(
                &offer.source_device_id,
                &offer.contract_id,
                offer.contract_revision,
                &offer.contract_digest,
                &offer.mapping_id,
            )
            .await?;

        if let Some(max_accepted) = terms.max_accepted_file_bytes {
            if offer.byte_len > max_accepted {
                return Err(CoreError::new(
                    ErrorCode::ValidationError,
                    format!(
                        "Delivery byte_len ({}) exceeds contract mapping max_accepted_file_bytes ({max_accepted})",
                        offer.byte_len
                    ),
                ));
            }
        }

        // 4. Resolve per-contract private archive root adapter & verify required guarantees
        let target_adapter = self
            .resolve_target_adapter_for_mapping(&offer.contract_id, &offer.mapping_id)
            .await?;
        target_adapter.verify_guarantees(&terms.required_guarantees)?;

        // 5. Check capacity against min_free_bytes + remaining upload size
        if let Some(avail) = target_adapter.available_space_bytes().await? {
            if avail < offer.byte_len.saturating_add(min_free_bytes) {
                return Err(CoreError::new(
                    ErrorCode::InsufficientSpace,
                    format!(
                        "Target available space ({avail}) is below required ({}) + min_free ({min_free_bytes})",
                        offer.byte_len
                    ),
                ));
            }
        }

        // 6. If staging already exists, resume from verified byte length on disk
        if let Some(mut st) = existing_staging {
            let actual_staged_len = target_adapter.prepare_staging(&st.staging_id).await?;
            let safe_offset = actual_staged_len.min(st.byte_len);
            st.bytes_received = safe_offset;
            st.updated_at = Utc::now();
            self.store.upsert_target_staging(&st).await?;
            return Ok(ManifestAdmissionOutcome::AcceptedForTransfer {
                staging_id: st.staging_id,
                resume_offset: safe_offset,
                routed_relative_path: st.routed_relative_path,
            });
        }

        // 7. Evaluate private target-local routing rule and collision policy (ADR-0006 D1)
        let local_policy = self
            .store
            .get_contract_local_routing_policy(&offer.contract_id, &offer.mapping_id)
            .await?;
        let collision_policy = local_policy
            .as_ref()
            .map(|p| p.collision_policy)
            .unwrap_or_default();
        let effective_routing_rule = local_policy
            .map(|p| p.routing_rule)
            .or_else(|| terms.routing_rule.clone())
            .unwrap_or_default();

        let archive_entry_id = authorized_refresh
            .as_ref()
            .map(|(_, replaces_id)| replaces_id.clone())
            .unwrap_or_else(ArchiveEntryId::generate);
        let routing_decision = evaluate_routing(
            &effective_routing_rule,
            &terms.naming_policy,
            &RoutingInput {
                source_relative_path: &offer.source_relative_path,
                content_digest: &offer.content_digest,
                metadata: &offer.metadata,
                stable_entry_disambiguator: Some(archive_entry_id.as_str()),
                context: RoutingContext {
                    peer_name: peer_name.as_deref(),
                    peer_id: Some(offer.source_device_id.as_str()),
                    sync_name: sync_name.as_deref(),
                    sync_id: Some(offer.contract_id.as_str()),
                },
                file_type_mappings: file_types,
            },
        )?;

        let base_routed_path = match routing_decision {
            RoutingDecision::Deferred { reason } => {
                return Ok(ManifestAdmissionOutcome::Deferred { reason })
            }
            RoutingDecision::Rejected { reason } => {
                return Ok(ManifestAdmissionOutcome::Rejected { reason })
            }
            RoutingDecision::Routed {
                routed_relative_path,
                ..
            } => routed_relative_path,
        };

        let incoming_ts = resolve_routing_timestamp_utc(&effective_routing_rule, &offer.metadata)
            .unwrap_or_else(Utc::now);
        let concrete_storage_root = target_adapter.root_identifier();

        // Fast-path for `RenameHandlingPolicy::RenameExisting`: if this offer renames a
        // previously committed entry from the same contract with identical content, move/rename
        // the existing file on disk instead of transferring bytes or duplicating storage.
        if authorized_refresh.is_none() {
            if let Some(ref prev_delivery_id) = offer.rename_from_delivery_id {
                if let Some(renamed_outcome) = self
                    .try_admit_rename_from_delivery(
                        offer,
                        prev_delivery_id,
                        &archive_entry_id,
                        &base_routed_path,
                        &terms,
                        target_adapter.as_ref(),
                        &concrete_storage_root,
                        collision_index,
                    )
                    .await?
                {
                    return Ok(renamed_outcome);
                }
            }
        }

        // Check existing catalog entries, active stagings, and on-disk occupancy.
        let index_conflict = collision_index.has_conflict(
            &base_routed_path,
            &offer.delivery_id,
            &offer.content_digest,
            &terms.naming_policy,
        );
        let disk_occupied_different = match target_adapter.stat_published(&base_routed_path).await {
            Ok(Some(_)) => !target_adapter
                .verify_published(&base_routed_path, offer.byte_len, &offer.content_digest)
                .await
                .unwrap_or(false),
            _ => false,
        };

        let final_routed_path = if !index_conflict && !disk_occupied_different {
            base_routed_path.clone()
        } else {
            let can_replace_in_place = matches!(
                collision_policy,
                CollisionPolicy::Replace | CollisionPolicy::RenameAndReplace
            ) && self
                .can_safely_replace_path(
                    target_adapter.as_ref(),
                    &concrete_storage_root,
                    &offer.contract_id,
                    &base_routed_path,
                    &terms.naming_policy,
                    index_conflict,
                    disk_occupied_different,
                )
                .await?;

            if can_replace_in_place {
                // Keep canonical base path; verified atomic replace / rename+replace executes under
                // `commit_revocation_gate` inside `commit_staged_delivery`.
                base_routed_path.clone()
            } else {
                allocate_timestamp_collision_path(
                    &base_routed_path,
                    incoming_ts,
                    &effective_routing_rule.calendar_timezone,
                    &offer.content_digest,
                    archive_entry_id.as_str(),
                    &terms.naming_policy,
                    |candidate_path| {
                        collision_index.has_conflict(
                            candidate_path,
                            &offer.delivery_id,
                            &offer.content_digest,
                            &terms.naming_policy,
                        )
                    },
                )?
            }
        };

        // If this is a refresh offer and the missing file reappeared with verified bytes at the
        // current active destination in the meantime, reconcile idempotently without re-transferring.
        if let Some((ref rfr_id, ref replaces_id)) = authorized_refresh {
            if target_adapter
                .verify_published(&final_routed_path, offer.byte_len, &offer.content_digest)
                .await
                .unwrap_or(false)
            {
                let concrete_root = target_adapter
                    .root_path()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_default();
                let active_policy_seq = self
                    .store
                    .get_latest_storage_policy_history(&offer.contract_id, &offer.mapping_id)
                    .await?
                    .map(|h| h.policy_seq);
                let rec_ref = format!(
                    "{}/recovery/{}.json",
                    crate::platform::RESERVED_INTERNAL_NAMESPACE,
                    replaces_id
                );
                let _ = self
                    .store
                    .commit_refreshed_archive_entry(
                        replaces_id,
                        rfr_id,
                        &offer.delivery_id,
                        &concrete_root,
                        &final_routed_path,
                        active_policy_seq,
                        &rec_ref,
                        Utc::now(),
                    )
                    .await;
                return Ok(ManifestAdmissionOutcome::AlreadyCommitted {
                    archive_entry_id: replaces_id.clone(),
                    routed_relative_path: final_routed_path,
                });
            }
        }

        let staging_id = format!("stg_{}", offer.delivery_id.as_str());
        let resume_offset = target_adapter.prepare_staging(&staging_id).await?;

        let staging_rec = TargetStagingRecord {
            delivery_id: offer.delivery_id.clone(),
            source_device_id: offer.source_device_id.clone(),
            contract_id: offer.contract_id.clone(),
            contract_revision: offer.contract_revision,
            contract_digest: offer.contract_digest.clone(),
            mapping_id: offer.mapping_id.clone(),
            captured_version_id: offer.captured_version_id.clone(),
            source_relative_path: offer.source_relative_path.clone(),
            routed_relative_path: final_routed_path.clone(),
            staging_id: staging_id.clone(),
            archive_entry_id,
            byte_len: offer.byte_len,
            bytes_received: resume_offset,
            content_digest: offer.content_digest.clone(),
            metadata: offer.metadata.clone(),
            publication_state: PublicationState::Receiving,
            recovery_record_ref: None,
            updated_at: Utc::now(),
            refresh_request_id: authorized_refresh.map(|(rfr_id, _)| rfr_id),
            provenance_hops: merge_provenance_hops(&offer.provenance_hops, &offer.source_device_id),
        };
        self.store.upsert_target_staging(&staging_rec).await?;
        collision_index.record_staging(
            offer.delivery_id.clone(),
            final_routed_path.clone(),
            offer.content_digest.clone(),
        );

        Ok(ManifestAdmissionOutcome::AcceptedForTransfer {
            staging_id,
            resume_offset,
            routed_relative_path: final_routed_path,
        })
    }

    /// Prepares a single-handle streaming write into an admitted staging file for `StreamDelivery`.
    pub async fn prepare_staging_stream(
        &self,
        delivery_id: &DeliveryId,
        offset: u64,
        incoming_len: u64,
    ) -> Result<(Arc<dyn TargetAdapter>, TargetStagingRecord, Option<tokio::fs::File>), CoreError> {
        let st = self
            .store
            .get_target_staging(delivery_id)
            .await?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::NotFound,
                    format!("No admitted staging found for delivery {delivery_id}"),
                )
            })?;

        if st.publication_state == PublicationState::Committed {
            let target_adapter = self
                .resolve_target_adapter_for_mapping(&st.contract_id, &st.mapping_id)
                .await?;
            return Ok((target_adapter, st, None));
        }

        if offset.saturating_add(incoming_len) > st.byte_len {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                "Streamed bytes exceed declared delivery byte_len",
            ));
        }

        let target_adapter = self
            .resolve_target_adapter_for_mapping(&st.contract_id, &st.mapping_id)
            .await?;
        let writer = target_adapter
            .open_staging_writer(&st.staging_id, offset, incoming_len)
            .await?;
        Ok((target_adapter, st, writer))
    }

    /// Updates durable staging bytes_received progress after a streamed write finishes or checkpoints.
    pub async fn record_staging_bytes_received(
        &self,
        st: &mut TargetStagingRecord,
        new_len: u64,
    ) -> Result<(), CoreError> {
        st.bytes_received = new_len;
        st.updated_at = Utc::now();
        self.store.upsert_target_staging(st).await
    }

    /// Removes orphaned `.part` staging files after deleting a disabled contract revision.
    pub async fn remove_staging_files_for_contract(
        &self,
        contract_id: &ContractId,
        removed: &[(MappingId, String)],
    ) {
        for (mapping_id, staging_id) in removed {
            if let Ok(adapter) = self
                .resolve_target_adapter_for_mapping(contract_id, mapping_id)
                .await
            {
                let _ = adapter.remove_staging(staging_id).await;
            }
        }
    }

    /// Appends a chunk to an admitted staging delivery, bound to the staging record and offset (Section 13).
    pub async fn receive_delivery_chunk(
        &self,
        delivery_id: &DeliveryId,
        offset: u64,
        bytes: &[u8],
    ) -> Result<u64, CoreError> {
        let mut st = self
            .store
            .get_target_staging(delivery_id)
            .await?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::NotFound,
                    format!("No admitted staging found for delivery {delivery_id}"),
                )
            })?;

        if st.publication_state == PublicationState::Committed {
            return Ok(st.byte_len);
        }
        if offset + (bytes.len() as u64) > st.byte_len {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                "Chunk exceeds declared delivery byte_len",
            ));
        }

        let target_adapter = self
            .resolve_target_adapter_for_mapping(&st.contract_id, &st.mapping_id)
            .await?;
        let prev_checkpoint_bucket = st.bytes_received / (4 * 1024 * 1024);
        let new_len = target_adapter
            .append_staging_chunk(&st.staging_id, offset, bytes)
            .await?;
        let new_checkpoint_bucket = new_len / (4 * 1024 * 1024);
        // Checkpoint SQLite every 4 MiB or on final chunk (on-disk staging file length is authoritative on resume)
        if new_len >= st.byte_len || new_checkpoint_bucket != prev_checkpoint_bucket || st.bytes_received == 0 {
            st.bytes_received = new_len;
            st.updated_at = Utc::now();
            self.store.upsert_target_staging(&st).await?;
        }
        Ok(new_len)
    }

    /// Finalizes verification, writes durable sidecar recovery record, publishes staged content,
    /// commits the SQLite catalog entry, and returns the durable `CommitAcknowledgement` (Sections 13 & 14).
    pub async fn finalize_and_publish_delivery(
        &self,
        delivery_id: &DeliveryId,
    ) -> Result<CommitAcknowledgement, CoreError> {
        self.finalize_and_publish_delivery_inner(delivery_id, true)
            .await
    }

    /// Internal variant invoked by `MigrationEngine` after holding the per-contract migration gate
    /// to finish already-verified stagings before running local migration.
    pub(crate) async fn finalize_and_publish_delivery_bypassing_migration_gate(
        &self,
        delivery_id: &DeliveryId,
    ) -> Result<CommitAcknowledgement, CoreError> {
        self.finalize_and_publish_delivery_inner(delivery_id, false)
            .await
    }

    async fn finalize_and_publish_delivery_inner(
        &self,
        delivery_id: &DeliveryId,
        check_migration_gate: bool,
    ) -> Result<CommitAcknowledgement, CoreError> {
        // Serialize against concurrent revocation (Section 13)
        let _gate = self.commit_revocation_gate.lock().await;

        if let Some(committed) = self
            .store
            .get_archive_entry_by_delivery(delivery_id)
            .await?
        {
            return Ok(CommitAcknowledgement {
                delivery_id: committed.delivery_id,
                archive_entry_id: committed.archive_entry_id,
                contract_id: committed.contract_id,
                contract_revision: committed.contract_revision,
                contract_digest: committed.contract_digest,
                routed_relative_path: committed.routed_relative_path,
                content_digest: committed.content_digest,
                committed_at: committed.committed_at,
            });
        }

        let mut st = self
            .store
            .get_target_staging(delivery_id)
            .await?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::NotFound,
                    format!("Staging record not found for delivery {delivery_id}"),
                )
            })?;

        if check_migration_gate {
            self.migration_coordinator
                .check_incoming_allowed(&st.contract_id)
                .await?;
        }

        // Re-check local peer trust and contract status at publication boundary (Section 13)
        let (terms, _, _) = self
            .validate_active_contract_and_mapping(
                &st.source_device_id,
                &st.contract_id,
                st.contract_revision,
                &st.contract_digest,
                &st.mapping_id,
            )
            .await?;

        let target_adapter = self
            .resolve_target_adapter_for_mapping(&st.contract_id, &st.mapping_id)
            .await?;
        target_adapter.verify_guarantees(&terms.required_guarantees)?;
        let durable = terms
            .required_guarantees
            .contains(&DurabilityGuarantee::PowerLossDurable);

        // State transition 1: Receiving -> Verified
        if st.publication_state == PublicationState::Receiving {
            target_adapter
                .verify_staging(&st.staging_id, st.byte_len, &st.content_digest, durable)
                .await?;
            st.publication_state = PublicationState::Verified;
            st.updated_at = Utc::now();
            self.store.upsert_target_staging(&st).await?;
        }

        let committed_at = Utc::now();
        let metadata_json = serde_json::to_string(&st.metadata).map_err(|e| {
            CoreError::new(
                ErrorCode::InternalFailure,
                format!("Metadata serialization failed: {e}"),
            )
        })?;

        let concrete_storage_root = target_adapter.root_identifier();
        let active_policy_seq = self
            .store
            .get_latest_storage_policy_history(&st.contract_id, &st.mapping_id)
            .await?
            .map(|h| h.policy_seq);

        let is_refresh = st.refresh_request_id.is_some();
        let existing_for_refresh = if is_refresh {
            self.store.get_archive_entry(&st.archive_entry_id).await?
        } else {
            None
        };
        let sidecar_delivery_id = existing_for_refresh
            .as_ref()
            .map(|e| e.delivery_id.as_str().to_string())
            .unwrap_or_else(|| st.delivery_id.as_str().to_string());
        let sidecar_committed_at = existing_for_refresh
            .as_ref()
            .map(|e| e.committed_at)
            .unwrap_or(committed_at);

        let local_policy = self
            .store
            .get_contract_local_routing_policy(&st.contract_id, &st.mapping_id)
            .await?;
        let collision_policy = local_policy
            .as_ref()
            .map(|p| p.collision_policy)
            .unwrap_or_default();
        let effective_routing_rule = local_policy
            .map(|p| p.routing_rule)
            .or_else(|| terms.routing_rule.clone())
            .unwrap_or_default();

        let effective_provenance_hops =
            merge_provenance_hops(&st.provenance_hops, &st.source_device_id);
        let provenance_hop_strings: Vec<String> = effective_provenance_hops
            .iter()
            .map(|d| d.as_str().to_string())
            .collect();

        // Inspect on-disk occupancy under `commit_revocation_gate` so TOCTOU races cannot
        // overwrite unrelated or locally-modified user files (ADR-0006 D1.3).
        let disk_occupied_different = if !is_refresh {
            match target_adapter.stat_published(&st.routed_relative_path).await {
                Ok(Some(_)) => !target_adapter
                    .verify_published(&st.routed_relative_path, st.byte_len, &st.content_digest)
                    .await
                    .unwrap_or(false),
                _ => false,
            }
        } else {
            false
        };

        let mut supersede_entry_id: Option<ArchiveEntryId> = None;
        let mut rename_previous_info: Option<(ArchiveEntryId, String, String)> = None;
        let mut use_atomic_replace_publish = false;

        if disk_occupied_different {
            let owned_previous = self
                .find_verified_same_contract_owner(
                    target_adapter.as_ref(),
                    &concrete_storage_root,
                    &st.contract_id,
                    &st.routed_relative_path,
                    &terms.naming_policy,
                )
                .await?;

            match (collision_policy, owned_previous) {
                (CollisionPolicy::Replace, Some(old_entry)) => {
                    supersede_entry_id = Some(old_entry.archive_entry_id);
                    use_atomic_replace_publish = true;
                }
                (CollisionPolicy::RenameAndReplace, Some(old_entry)) => {
                    let archived_path = self
                        .allocate_free_timestamp_path_on_target(
                            target_adapter.as_ref(),
                            &concrete_storage_root,
                            &old_entry.routed_relative_path,
                            old_entry.committed_at,
                            &effective_routing_rule.calendar_timezone,
                            &old_entry.content_digest,
                            old_entry.archive_entry_id.as_str(),
                            &terms.naming_policy,
                        )
                        .await?;
                    match target_adapter
                        .rename_published_noreplace(
                            &old_entry.routed_relative_path,
                            &archived_path,
                            durable,
                        )
                        .await
                    {
                        Ok(()) => {
                            let old_meta_json = serde_json::to_string(&old_entry.metadata)
                                .unwrap_or_else(|_| "{}".to_string());
                            let old_rec = DurableRecoveryRecord {
                                schema_version: RECOVERY_RECORD_SCHEMA_VERSION,
                                archive_entry_id: old_entry.archive_entry_id.as_str().to_string(),
                                delivery_id: old_entry.delivery_id.as_str().to_string(),
                                source_device_id: old_entry.source_device_id.as_str().to_string(),
                                contract_id: old_entry.contract_id.as_str().to_string(),
                                contract_revision: old_entry.contract_revision,
                                contract_digest: old_entry.contract_digest.clone(),
                                mapping_id: old_entry.mapping_id.as_str().to_string(),
                                source_relative_path: old_entry.source_relative_path.clone(),
                                captured_version_id: old_entry
                                    .captured_version_id
                                    .as_str()
                                    .to_string(),
                                routed_relative_path: archived_path.clone(),
                                byte_len: old_entry.byte_len,
                                content_digest: old_entry.content_digest.clone(),
                                metadata_json: old_meta_json,
                                committed_at: old_entry.committed_at,
                                storage_root: if concrete_storage_root.is_empty() {
                                    None
                                } else {
                                    Some(concrete_storage_root.clone())
                                },
                                migrated_at: old_entry.migrated_at,
                                refreshed_at: old_entry.refreshed_at,
                                supersedes_archive_entry_id: None,
                                provenance_hops: old_entry
                                    .provenance_hops
                                    .iter()
                                    .map(|d| d.as_str().to_string())
                                    .collect(),
                            };
                            let old_rec_ref = target_adapter
                                .write_recovery_record(&old_rec, durable)
                                .await?;
                            rename_previous_info =
                                Some((old_entry.archive_entry_id, archived_path, old_rec_ref));
                            use_atomic_replace_publish = true;
                        }
                        Err(e) if e.code == ErrorCode::UnsupportedCapability => {
                            // SAF provider lacks rename: safely fall back to `add_timestamp`.
                            let fallback_ts = resolve_routing_timestamp_utc(
                                &effective_routing_rule,
                                &st.metadata,
                            )
                            .unwrap_or(committed_at);
                            st.routed_relative_path = self
                                .allocate_free_timestamp_path_on_target(
                                    target_adapter.as_ref(),
                                    &concrete_storage_root,
                                    &st.routed_relative_path,
                                    fallback_ts,
                                    &effective_routing_rule.calendar_timezone,
                                    &st.content_digest,
                                    st.archive_entry_id.as_str(),
                                    &terms.naming_policy,
                                )
                                .await?;
                            st.publication_state = PublicationState::Verified;
                            st.updated_at = Utc::now();
                            self.store.upsert_target_staging(&st).await?;
                        }
                        Err(e) => return Err(e),
                    }
                }
                _ => {
                    // AddTimestamp or safety fallback (untracked / cross-contract / locally modified file):
                    // allocate a sortable `_YYYYMMDDHHMMSS` path without touching the existing file.
                    let fallback_ts =
                        resolve_routing_timestamp_utc(&effective_routing_rule, &st.metadata)
                            .unwrap_or(committed_at);
                    st.routed_relative_path = self
                        .allocate_free_timestamp_path_on_target(
                            target_adapter.as_ref(),
                            &concrete_storage_root,
                            &st.routed_relative_path,
                            fallback_ts,
                            &effective_routing_rule.calendar_timezone,
                            &st.content_digest,
                            st.archive_entry_id.as_str(),
                            &terms.naming_policy,
                        )
                        .await?;
                    st.publication_state = PublicationState::Verified;
                    st.updated_at = Utc::now();
                    self.store.upsert_target_staging(&st).await?;
                }
            }
        }

        // State transition 2: Verified -> Publishing (write durable sidecar recovery record)
        if st.publication_state == PublicationState::Verified {
            let recovery_rec = DurableRecoveryRecord {
                schema_version: RECOVERY_RECORD_SCHEMA_VERSION,
                archive_entry_id: st.archive_entry_id.as_str().to_string(),
                delivery_id: sidecar_delivery_id,
                source_device_id: st.source_device_id.as_str().to_string(),
                contract_id: st.contract_id.as_str().to_string(),
                contract_revision: st.contract_revision,
                contract_digest: st.contract_digest.clone(),
                mapping_id: st.mapping_id.as_str().to_string(),
                source_relative_path: st.source_relative_path.clone(),
                captured_version_id: st.captured_version_id.as_str().to_string(),
                routed_relative_path: st.routed_relative_path.clone(),
                byte_len: st.byte_len,
                content_digest: st.content_digest.clone(),
                metadata_json: metadata_json.clone(),
                committed_at: sidecar_committed_at,
                storage_root: if concrete_storage_root.is_empty() {
                    None
                } else {
                    Some(concrete_storage_root.clone())
                },
                migrated_at: existing_for_refresh.as_ref().and_then(|e| e.migrated_at),
                refreshed_at: if is_refresh { Some(committed_at) } else { None },
                supersedes_archive_entry_id: supersede_entry_id
                    .as_ref()
                    .map(|id| id.as_str().to_string()),
                provenance_hops: provenance_hop_strings.clone(),
            };
            let rec_ref = target_adapter
                .write_recovery_record(&recovery_rec, durable)
                .await?;
            st.recovery_record_ref = Some(rec_ref);
            st.publication_state = PublicationState::Publishing;
            st.updated_at = Utc::now();
            self.store.upsert_target_staging(&st).await?;
        }

        // State transition 3: Publishing -> Committed (atomic file publication + SQLite catalog commit)
        if use_atomic_replace_publish {
            match target_adapter
                .publish_staged_replace(
                    &st.staging_id,
                    &st.routed_relative_path,
                    st.byte_len,
                    &st.content_digest,
                    &terms.required_guarantees,
                )
                .await
            {
                Ok(()) => {}
                Err(e) if e.code == ErrorCode::UnsupportedCapability => {
                    // Fallback to timestamped non-overwriting publish if target adapter cannot replace.
                    supersede_entry_id = None;
                    let fallback_ts =
                        resolve_routing_timestamp_utc(&effective_routing_rule, &st.metadata)
                            .unwrap_or(committed_at);
                    st.routed_relative_path = self
                        .allocate_free_timestamp_path_on_target(
                            target_adapter.as_ref(),
                            &concrete_storage_root,
                            &st.routed_relative_path,
                            fallback_ts,
                            &effective_routing_rule.calendar_timezone,
                            &st.content_digest,
                            st.archive_entry_id.as_str(),
                            &terms.naming_policy,
                        )
                        .await?;
                    target_adapter
                        .publish_staged(
                            &st.staging_id,
                            &st.routed_relative_path,
                            st.byte_len,
                            &st.content_digest,
                            &terms.required_guarantees,
                        )
                        .await?;
                }
                Err(e) => return Err(e),
            }
        } else {
            target_adapter
                .publish_staged(
                    &st.staging_id,
                    &st.routed_relative_path,
                    st.byte_len,
                    &st.content_digest,
                    &terms.required_guarantees,
                )
                .await?;
        }

        let recovery_ref = st.recovery_record_ref.clone().unwrap_or_else(|| {
            format!(
                "{}/recovery/{}.json",
                crate::platform::RESERVED_INTERNAL_NAMESPACE,
                st.archive_entry_id
            )
        });

        if let Some(ref rfr_id) = st.refresh_request_id {
            self.store
                .commit_refreshed_archive_entry(
                    &st.archive_entry_id,
                    rfr_id,
                    &st.delivery_id,
                    &concrete_storage_root,
                    &st.routed_relative_path,
                    active_policy_seq,
                    &recovery_ref,
                    committed_at,
                )
                .await?;
            return Ok(CommitAcknowledgement {
                delivery_id: st.delivery_id,
                archive_entry_id: st.archive_entry_id,
                contract_id: st.contract_id,
                contract_revision: st.contract_revision,
                contract_digest: st.contract_digest,
                routed_relative_path: st.routed_relative_path,
                content_digest: st.content_digest,
                committed_at,
            });
        }

        let entry = ArchiveEntryRecord {
            archive_entry_id: st.archive_entry_id.clone(),
            delivery_id: st.delivery_id.clone(),
            source_device_id: st.source_device_id.clone(),
            contract_id: st.contract_id.clone(),
            contract_revision: st.contract_revision,
            contract_digest: st.contract_digest.clone(),
            mapping_id: st.mapping_id.clone(),
            source_relative_path: st.source_relative_path.clone(),
            captured_version_id: st.captured_version_id.clone(),
            routed_relative_path: st.routed_relative_path.clone(),
            byte_len: st.byte_len,
            content_digest: st.content_digest.clone(),
            metadata: st.metadata.clone(),
            recovery_record_ref: recovery_ref,
            committed_at,
            storage_root: concrete_storage_root,
            policy_seq: active_policy_seq,
            migrated_at: None,
            refreshed_at: None,
            entry_state: ArchiveEntryState::Active,
            superseded_by_entry_id: None,
            missing_acknowledged_at: None,
            provenance_hops: effective_provenance_hops,
        };
        let rename_arg = rename_previous_info
            .as_ref()
            .map(|(id, path, rref)| (id, path.as_str(), rref.as_str()));
        self.store
            .commit_archive_entry_with_collision_transition(
                &entry,
                supersede_entry_id.as_ref(),
                rename_arg,
            )
            .await?;

        Ok(CommitAcknowledgement {
            delivery_id: entry.delivery_id,
            archive_entry_id: entry.archive_entry_id,
            contract_id: entry.contract_id,
            contract_revision: entry.contract_revision,
            contract_digest: entry.contract_digest,
            routed_relative_path: entry.routed_relative_path,
            content_digest: entry.content_digest,
            committed_at: entry.committed_at,
        })
    }

    /// Recovers incomplete `Verified` or `Publishing` target stagings on agent restart and rebuilds
    /// any missing SQLite catalog entries from durable sidecar recovery records (Section 14).
    pub async fn recover_on_startup(&self) -> Result<u64, CoreError> {
        let mut recovered_count = 0u64;

        // 1. Complete any interrupted stagings that reached Verified or Publishing
        let incomplete = self.store.list_incomplete_target_stagings().await?;
        for st in incomplete {
            match st.publication_state {
                PublicationState::Verified | PublicationState::Publishing => {
                    if self
                        .finalize_and_publish_delivery(&st.delivery_id)
                        .await
                        .is_ok()
                    {
                        recovered_count += 1;
                    }
                }
                PublicationState::Receiving | PublicationState::Failed => {
                    // Resumable staging remains available for retry or bounded cleanup
                }
                PublicationState::Committed => {}
            }
        }

        // 2. Rebuild any MISSING catalog rows from durable sidecar recovery records across default,
        //    active, and historical destination roots (ADR-0002 D1.2).
        //    Skip sidecars whose `archive_entry_id` is already committed in SQLite so startup stays
        //    O(1) with respect to committed file count and never re-hashes thousands of files on launch.
        let existing_entry_ids = self.store.list_all_archive_entry_ids().await?;

        let mut seen_roots: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        let mut adapters: Vec<Arc<dyn TargetAdapter>> = Vec::new();
        let default_adapter = self.target_adapter();
        let default_root_id = default_adapter.root_identifier();
        if !default_root_id.is_empty() {
            seen_roots.insert(default_root_id);
        }
        adapters.push(default_adapter);

        let mut extra_roots = self
            .store
            .list_distinct_target_endpoints()
            .await
            .unwrap_or_default();
        if let Ok(hist_roots) = self
            .store
            .list_all_distinct_historical_destination_roots()
            .await
        {
            extra_roots.extend(hist_roots);
        }
        for ep in extra_roots {
            let trimmed = ep.trim();
            if trimmed.is_empty() || trimmed == "default_archive" || !seen_roots.insert(trimmed.to_string()) {
                continue;
            }
            if let Ok(adapter) = self.adapter_for_root(trimmed).await {
                adapters.push(adapter);
            }
        }

        // Deduplicate dual-sidecar crash states (same archive_entry_id present in both old & new root):
        // the verified sidecar with the newest (migrated_at, refreshed_at, committed_at) wins.
        let mut best_by_entry_id: HashMap<String, DurableRecoveryRecord> = HashMap::new();
        for adapter in adapters {
            let adapter_root = {
                let id = adapter.root_identifier();
                if id.is_empty() { None } else { Some(id) }
            };
            if let Ok(sidecars) = adapter
                .list_recovery_records_excluding(&existing_entry_ids)
                .await
            {
                for mut rec in sidecars {
                    if existing_entry_ids.contains(&rec.archive_entry_id) {
                        continue;
                    }
                    if adapter
                        .verify_published(
                            &rec.routed_relative_path,
                            rec.byte_len,
                            &rec.content_digest,
                        )
                        .await
                        .unwrap_or(false)
                    {
                        if rec.storage_root.is_none() {
                            rec.storage_root = adapter_root.clone();
                        }
                        let candidate_ts = rec
                            .migrated_at
                            .into_iter()
                            .chain(rec.refreshed_at)
                            .chain(std::iter::once(rec.committed_at))
                            .max()
                            .unwrap_or(rec.committed_at);
                        let replace = match best_by_entry_id.get(&rec.archive_entry_id) {
                            None => true,
                            Some(existing) => {
                                let existing_ts = existing
                                    .migrated_at
                                    .into_iter()
                                    .chain(existing.refreshed_at)
                                    .chain(std::iter::once(existing.committed_at))
                                    .max()
                                    .unwrap_or(existing.committed_at);
                                candidate_ts > existing_ts
                            }
                        };
                        if replace {
                            best_by_entry_id.insert(rec.archive_entry_id.clone(), rec);
                        }
                    }
                }
            }
        }
        if best_by_entry_id.is_empty() {
            return Ok(recovered_count);
        }
        let verified_sidecars: Vec<DurableRecoveryRecord> = best_by_entry_id.into_values().collect();
        let rebuilt = self
            .store
            .rebuild_catalog_from_recovery_records(&verified_sidecars)
            .await?;

        Ok(recovered_count + rebuilt)
    }

    /// Cleans up stale partial uploads older than `max_age` without touching committed content (Section 14).
    pub async fn cleanup_stale_partial_stagings(
        &self,
        max_age: chrono::Duration,
    ) -> Result<u64, CoreError> {
        let cutoff = Utc::now() - max_age;
        let incomplete = self.store.list_incomplete_target_stagings().await?;
        let mut cleaned = 0u64;
        for mut st in incomplete {
            if st.publication_state == PublicationState::Receiving && st.updated_at < cutoff {
                let adapter = self
                    .resolve_target_adapter_for_mapping(&st.contract_id, &st.mapping_id)
                    .await?;
                adapter.remove_staging(&st.staging_id).await?;
                st.bytes_received = 0;
                st.publication_state = PublicationState::Failed;
                st.updated_at = Utc::now();
                self.store.upsert_target_staging(&st).await?;
                cleaned += 1;
            }
        }
        Ok(cleaned)
    }

    /// Exports a committed archive entry to `destination_path`, verifying its content digest (Section 2 & 16).
    pub async fn export_committed_entry(
        &self,
        archive_entry_id: &ArchiveEntryId,
        destination_path: &Path,
    ) -> Result<ArchiveEntryRecord, CoreError> {
        let entry = self
            .store
            .get_archive_entry(archive_entry_id)
            .await?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::NotFound,
                    format!("Archive entry {archive_entry_id} not found"),
                )
            })?;
        let adapter: Arc<dyn TargetAdapter> = if !entry.storage_root.trim().is_empty()
            && entry.storage_root.trim() != "default_archive"
        {
            self.adapter_for_root(entry.storage_root.trim()).await?
        } else {
            self.resolve_target_adapter_for_mapping(&entry.contract_id, &entry.mapping_id)
                .await?
        };
        let bytes = adapter
            .read_published_bytes(&entry.routed_relative_path)
            .await?;
        let actual_digest = ContentDigest::blake3_from_bytes(&bytes);
        if actual_digest != entry.content_digest || (bytes.len() as u64) != entry.byte_len {
            return Err(CoreError::new(
                ErrorCode::IntegrityFailure,
                "Stored archive content failed integrity verification during export",
            ));
        }
        if let Some(parent) = destination_path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        tokio::fs::write(destination_path, &bytes).await?;
        Ok(entry)
    }

    fn verify_immutable_delivery_identity(
        &self,
        offer: &DeliveryManifestOffer,
        existing: &ArchiveEntryRecord,
    ) -> Result<(), CoreError> {
        if existing.source_device_id != offer.source_device_id
            || existing.contract_id != offer.contract_id
            || existing.contract_revision != offer.contract_revision
            || existing.contract_digest != offer.contract_digest
            || existing.mapping_id != offer.mapping_id
            || existing.captured_version_id != offer.captured_version_id
            || existing.source_relative_path != offer.source_relative_path
            || existing.byte_len != offer.byte_len
            || existing.content_digest != offer.content_digest
        {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                "Protocol error: reused delivery_id with different immutable fields than committed entry",
            ));
        }
        Ok(())
    }

    async fn validate_active_contract_and_mapping(
        &self,
        source_device_id: &DeviceId,
        contract_id: &ContractId,
        contract_revision: u64,
        contract_digest: &ContentDigest,
        mapping_id: &MappingId,
    ) -> Result<(TargetMappingTerms, Option<String>, Option<String>), CoreError> {
        // Check peer trust if remote peer is in trusted_peers
        let mut peer_name: Option<String> = None;
        if let Some(peer) = self.store.get_trusted_peer(source_device_id).await? {
            if peer.revoked {
                return Err(CoreError::new(
                    ErrorCode::Revoked,
                    format!("Source peer {source_device_id} trust has been revoked"),
                ));
            }
            peer_name = Some(peer.effective_display_name().to_string());
        }

        let stored = self
            .store
            .get_contract_revision(contract_id, contract_revision)
            .await?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::ContractMismatch,
                    format!("Contract {contract_id} revision {contract_revision} not found"),
                )
            })?;

        if &stored.document_digest != contract_digest {
            return Err(CoreError::new(
                ErrorCode::ContractMismatch,
                "Delivery contract digest does not match target's stored revision digest",
            ));
        }
        if stored.source_device_id != *source_device_id {
            return Err(CoreError::new(
                ErrorCode::Unauthorized,
                "Authenticated source device does not match contract source_device_id",
            ));
        }
        match stored.state {
            ContractState::Active => {}
            ContractState::Revoked => {
                return Err(CoreError::new(
                    ErrorCode::Revoked,
                    "Contract revision has been revoked",
                ))
            }
            other => {
                return Err(CoreError::new(
                    ErrorCode::ContractMismatch,
                    format!("Contract revision is not active (state={other:?})"),
                ))
            }
        }

        let doc = ContractManager::parse_stored_document(&stored)?;
        let sync_name = doc
            .source_mappings
            .iter()
            .find(|m| &m.mapping_id == mapping_id)
            .map(|m| m.label.clone());
        let terms = doc.target_terms.get(mapping_id).cloned().ok_or_else(|| {
            CoreError::new(
                ErrorCode::ContractMismatch,
                format!("Mapping {mapping_id} is not authorized in contract {contract_id}"),
            )
        })?;
        Ok((terms, peer_name, sync_name))
    }

    /// Checks whether `base_routed_path` may be safely replaced/renamed under `Replace` or
    /// `RenameAndReplace` (ADR-0006 D1.3): requires target rename support on SAF, no conflicting
    /// owner from another contract, and (when on-disk) a verified same-contract `archive_entries` match.
    #[allow(clippy::too_many_arguments)]
    async fn can_safely_replace_path(
        &self,
        target_adapter: &dyn TargetAdapter,
        concrete_storage_root: &str,
        contract_id: &ContractId,
        base_routed_path: &str,
        naming_policy: &crate::domain::TargetNamingPolicy,
        index_conflict: bool,
        disk_occupied_different: bool,
    ) -> Result<bool, CoreError> {
        if target_adapter.adapter_kind() == "android_saf_target"
            && !target_adapter
                .capabilities()
                .migration
                .supports_atomic_noreplace_rename
        {
            return Ok(false);
        }

        if disk_occupied_different {
            return Ok(self
                .find_verified_same_contract_owner(
                    target_adapter,
                    concrete_storage_root,
                    contract_id,
                    base_routed_path,
                    naming_policy,
                )
                .await?
                .is_some());
        }

        if index_conflict {
            // Only allow canonical path reuse in-batch when no *other* contract owns this path.
            let active_in_root = self
                .store
                .list_active_archive_entries_for_root(concrete_storage_root)
                .await?;
            let owned_by_other = active_in_root.iter().any(|e| {
                e.contract_id != *contract_id
                    && paths_equivalent_under_policy(
                        &e.routed_relative_path,
                        base_routed_path,
                        naming_policy,
                    )
            });
            if owned_by_other {
                return Ok(false);
            }
            let stagings = self.store.list_incomplete_target_stagings().await?;
            let staged_by_other = stagings.iter().any(|s| {
                s.contract_id != *contract_id
                    && paths_equivalent_under_policy(
                        &s.routed_relative_path,
                        base_routed_path,
                        naming_policy,
                    )
            });
            return Ok(!staged_by_other);
        }

        Ok(true)
    }

    /// Finds the active `archive_entries` record occupying `routed_relative_path` in
    /// `concrete_storage_root` ONLY if it belongs exclusively to `contract_id` AND the file on disk
    /// still matches its recorded `BLAKE3` digest (protecting untracked and locally-edited user files).
    async fn find_verified_same_contract_owner(
        &self,
        target_adapter: &dyn TargetAdapter,
        concrete_storage_root: &str,
        contract_id: &ContractId,
        routed_relative_path: &str,
        naming_policy: &crate::domain::TargetNamingPolicy,
    ) -> Result<Option<ArchiveEntryRecord>, CoreError> {
        let active_in_root = self
            .store
            .list_active_archive_entries_for_root(concrete_storage_root)
            .await?;
        let mut same_contract_owner: Option<ArchiveEntryRecord> = None;
        for entry in active_in_root {
            if !paths_equivalent_under_policy(
                &entry.routed_relative_path,
                routed_relative_path,
                naming_policy,
            ) {
                continue;
            }
            if entry.contract_id != *contract_id {
                return Ok(None);
            }
            if same_contract_owner.is_none() {
                same_contract_owner = Some(entry);
            }
        }
        let Some(owner) = same_contract_owner else {
            return Ok(None);
        };
        let verified = target_adapter
            .verify_published(
                &owner.routed_relative_path,
                owner.byte_len,
                &owner.content_digest,
            )
            .await
            .unwrap_or(false);
        if verified {
            Ok(Some(owner))
        } else {
            Ok(None)
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn try_admit_rename_from_delivery(
        &self,
        offer: &DeliveryManifestOffer,
        prev_delivery_id: &DeliveryId,
        new_archive_entry_id: &ArchiveEntryId,
        base_routed_path: &str,
        terms: &TargetMappingTerms,
        target_adapter: &dyn TargetAdapter,
        concrete_storage_root: &str,
        collision_index: &mut CollisionPathIndex,
    ) -> Result<Option<ManifestAdmissionOutcome>, CoreError> {
        let _gate = self.commit_revocation_gate.lock().await;
        // Re-check contract activation under commit_revocation_gate before mutating disk/catalog.
        self.validate_active_contract_and_mapping(
            &offer.source_device_id,
            &offer.contract_id,
            offer.contract_revision,
            &offer.contract_digest,
            &offer.mapping_id,
        )
        .await?;

        let Some(old_entry) = self
            .store
            .get_archive_entry_by_delivery(prev_delivery_id)
            .await?
        else {
            return Ok(None);
        };

        if old_entry.entry_state != ArchiveEntryState::Active
            || old_entry.contract_id != offer.contract_id
            || old_entry.mapping_id != offer.mapping_id
            || old_entry.byte_len != offer.byte_len
            || old_entry.content_digest != offer.content_digest
            || old_entry.storage_root != concrete_storage_root
        {
            return Ok(None);
        }

        if !target_adapter
            .verify_published(
                &old_entry.routed_relative_path,
                old_entry.byte_len,
                &old_entry.content_digest,
            )
            .await
            .unwrap_or(false)
        {
            return Ok(None);
        }

        let same_routed_path = paths_equivalent_under_policy(
            &old_entry.routed_relative_path,
            base_routed_path,
            &terms.naming_policy,
        );

        let durable = terms
            .required_guarantees
            .contains(&DurabilityGuarantee::PowerLossDurable);

        if !same_routed_path {
            if target_adapter.adapter_kind() == "android_saf_target"
                && !target_adapter
                    .capabilities()
                    .migration
                    .supports_atomic_noreplace_rename
            {
                return Ok(None);
            }
            let shared_count = self
                .store
                .count_other_archive_entries_sharing_physical_file(
                    concrete_storage_root,
                    &old_entry.routed_relative_path,
                    &offer.contract_id,
                )
                .await?;
            if shared_count > 0 {
                return Ok(None);
            }
            if collision_index.has_conflict(
                base_routed_path,
                &offer.delivery_id,
                &offer.content_digest,
                &terms.naming_policy,
            ) {
                return Ok(None);
            }
            if matches!(
                target_adapter.stat_published(base_routed_path).await,
                Ok(Some(_))
            ) {
                return Ok(None);
            }
            match target_adapter
                .rename_published_noreplace(
                    &old_entry.routed_relative_path,
                    base_routed_path,
                    durable,
                )
                .await
            {
                Ok(()) => {}
                Err(e)
                    if matches!(
                        e.code,
                        ErrorCode::UnsupportedCapability | ErrorCode::Conflict | ErrorCode::NotFound
                    ) =>
                {
                    return Ok(None);
                }
                Err(e) => return Err(e),
            }
        }

        let committed_at = Utc::now();
        let active_policy_seq = self
            .store
            .get_latest_storage_policy_history(&offer.contract_id, &offer.mapping_id)
            .await?
            .map(|h| h.policy_seq);
        let metadata_json = serde_json::to_string(&offer.metadata).map_err(|e| {
            CoreError::new(
                ErrorCode::InternalFailure,
                format!("Metadata serialization failed: {e}"),
            )
        })?;
        let effective_provenance_hops =
            merge_provenance_hops(&offer.provenance_hops, &offer.source_device_id);
        let provenance_hop_strings: Vec<String> = effective_provenance_hops
            .iter()
            .map(|d| d.as_str().to_string())
            .collect();

        let recovery_rec = DurableRecoveryRecord {
            schema_version: RECOVERY_RECORD_SCHEMA_VERSION,
            archive_entry_id: new_archive_entry_id.as_str().to_string(),
            delivery_id: offer.delivery_id.as_str().to_string(),
            source_device_id: offer.source_device_id.as_str().to_string(),
            contract_id: offer.contract_id.as_str().to_string(),
            contract_revision: offer.contract_revision,
            contract_digest: offer.contract_digest.clone(),
            mapping_id: offer.mapping_id.as_str().to_string(),
            source_relative_path: offer.source_relative_path.clone(),
            captured_version_id: offer.captured_version_id.as_str().to_string(),
            routed_relative_path: base_routed_path.to_string(),
            byte_len: offer.byte_len,
            content_digest: offer.content_digest.clone(),
            metadata_json,
            committed_at,
            storage_root: if concrete_storage_root.is_empty() {
                None
            } else {
                Some(concrete_storage_root.to_string())
            },
            migrated_at: None,
            refreshed_at: None,
            supersedes_archive_entry_id: Some(old_entry.archive_entry_id.as_str().to_string()),
            provenance_hops: provenance_hop_strings,
        };
        let recovery_ref = target_adapter
            .write_recovery_record(&recovery_rec, durable)
            .await?;

        let new_entry = ArchiveEntryRecord {
            archive_entry_id: new_archive_entry_id.clone(),
            delivery_id: offer.delivery_id.clone(),
            source_device_id: offer.source_device_id.clone(),
            contract_id: offer.contract_id.clone(),
            contract_revision: offer.contract_revision,
            contract_digest: offer.contract_digest.clone(),
            mapping_id: offer.mapping_id.clone(),
            source_relative_path: offer.source_relative_path.clone(),
            captured_version_id: offer.captured_version_id.clone(),
            routed_relative_path: base_routed_path.to_string(),
            byte_len: offer.byte_len,
            content_digest: offer.content_digest.clone(),
            metadata: offer.metadata.clone(),
            recovery_record_ref: recovery_ref,
            committed_at,
            storage_root: concrete_storage_root.to_string(),
            policy_seq: active_policy_seq,
            migrated_at: None,
            refreshed_at: None,
            entry_state: ArchiveEntryState::Active,
            superseded_by_entry_id: None,
            missing_acknowledged_at: None,
            provenance_hops: effective_provenance_hops,
        };

        self.store
            .commit_archive_entry_with_collision_transition(
                &new_entry,
                Some(&old_entry.archive_entry_id),
                None,
            )
            .await?;

        if !same_routed_path {
            collision_index.remove_path(&old_entry.routed_relative_path, &terms.naming_policy);
        }
        collision_index.record_staging(
            offer.delivery_id.clone(),
            base_routed_path.to_string(),
            offer.content_digest.clone(),
        );

        Ok(Some(ManifestAdmissionOutcome::AlreadyCommitted {
            archive_entry_id: new_entry.archive_entry_id,
            routed_relative_path: base_routed_path.to_string(),
        }))
    }

    /// Allocates a collision-free `_YYYYMMDDHHMMSS` path checking both SQLite active entries and
    /// real on-disk occupancy on `target_adapter`.
    #[allow(clippy::too_many_arguments)]
    async fn allocate_free_timestamp_path_on_target(
        &self,
        target_adapter: &dyn TargetAdapter,
        concrete_storage_root: &str,
        base_routed_path: &str,
        timestamp: chrono::DateTime<Utc>,
        calendar_timezone: &str,
        content_digest: &ContentDigest,
        stable_entry_id: &str,
        naming_policy: &crate::domain::TargetNamingPolicy,
    ) -> Result<String, CoreError> {
        let active_in_root = self
            .store
            .list_active_archive_entries_for_root(concrete_storage_root)
            .await?;
        let mut occupied_paths: Vec<String> = active_in_root
            .into_iter()
            .map(|e| e.routed_relative_path)
            .collect();
        // Always treat `base_routed_path` itself as occupied when allocating a fallback/archive path.
        occupied_paths.push(base_routed_path.to_string());

        for _attempt in 0..105usize {
            let candidate = allocate_timestamp_collision_path(
                base_routed_path,
                timestamp,
                calendar_timezone,
                content_digest,
                stable_entry_id,
                naming_policy,
                |cand| {
                    occupied_paths
                        .iter()
                        .any(|p| paths_equivalent_under_policy(p, cand, naming_policy))
                },
            )?;
            let on_disk = target_adapter
                .stat_published(&candidate)
                .await
                .ok()
                .flatten()
                .is_some();
            if !on_disk {
                return Ok(candidate);
            }
            occupied_paths.push(candidate);
        }

        Err(CoreError::new(
            ErrorCode::Conflict,
            "Unable to allocate collision-free timestamped path on target",
        ))
    }
}

/// Deduplicates and appends `source_device_id` to `prior_hops`, capped at 16 hops (ADR-0006 D4).
pub(crate) fn merge_provenance_hops(
    prior_hops: &[DeviceId],
    source_device_id: &DeviceId,
) -> Vec<DeviceId> {
    const MAX_PROVENANCE_HOPS: usize = 16;
    let mut out = Vec::with_capacity((prior_hops.len() + 1).min(MAX_PROVENANCE_HOPS));
    for hop in prior_hops {
        if !out.contains(hop) && out.len() < MAX_PROVENANCE_HOPS {
            out.push(hop.clone());
        }
    }
    if !out.contains(source_device_id) && out.len() < MAX_PROVENANCE_HOPS {
        out.push(source_device_id.clone());
    }
    out
}
