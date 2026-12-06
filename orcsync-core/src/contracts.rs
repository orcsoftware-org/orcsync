use crate::domain::{
    canonical_json_digest, canonical_json_string, CollectionId, ContentDigest, ContractId,
    ContractState, CoreError, DeviceId, DurabilityGuarantee, ErrorCode, MappingId,
    RenameHandlingPolicy, SelectionStartMode, TargetNamingPolicy,
};
use crate::persistence::{PersistenceStore, StoredContractRevision};
use crate::routing::{validate_routing_rule, RoutingRule, CURRENT_ROUTING_TEMPLATE_VERSION};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const CURRENT_PROTOCOL_VERSION: u32 = 1;
pub const CURRENT_CAPABILITY_SCHEMA_VERSION: u32 = 1;
pub const CURRENT_CONTRACT_SCHEMA_VERSION: u32 = 2;

/// Receiving capabilities advertised to an authenticated peer (Section 11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct ReceivingCapabilityManifest {
    pub schema_version: u32,
    pub generation: u64,
    pub supported_protocol_versions: Vec<u32>,
    pub supported_routing_template_versions: Vec<u32>,
    pub supported_metadata_fields: Vec<String>,
    pub max_transfer_bytes: u64,
    pub max_concurrent_transfers: u32,
    pub supports_resumable_staging: bool,
    pub naming_policy: TargetNamingPolicy,
    pub available_guarantees: BTreeSet<DurabilityGuarantee>,
}

impl Default for ReceivingCapabilityManifest {
    fn default() -> Self {
        let mut guarantees = BTreeSet::new();
        guarantees.insert(DurabilityGuarantee::AtomicVisibility);
        guarantees.insert(DurabilityGuarantee::PowerLossDurable);
        guarantees.insert(DurabilityGuarantee::ReadBackVerified);

        Self {
            schema_version: CURRENT_CAPABILITY_SCHEMA_VERSION,
            generation: 1,
            supported_protocol_versions: vec![CURRENT_PROTOCOL_VERSION],
            supported_routing_template_versions: vec![1, CURRENT_ROUTING_TEMPLATE_VERSION],
            supported_metadata_fields: vec![
                "exif.capture_time".to_string(),
                "exif.camera_model".to_string(),
                "media.creation_time".to_string(),
                "fs.mtime".to_string(),
                "fs.created".to_string(),
            ],
            max_transfer_bytes: 100 * 1024 * 1024 * 1024, // 100 GiB
            max_concurrent_transfers: 4,
            supports_resumable_staging: true,
            naming_policy: TargetNamingPolicy::default(),
            available_guarantees: guarantees,
        }
    }
}

/// Dynamic operational status kept distinct from implemented capability (Section 11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct TargetOperationalStatus {
    pub available_capacity_bytes: Option<u64>,
    pub temporarily_paused_background: bool,
}

/// Source-owned logical mapping offer inside a bilateral contract (Section 12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct SourceMappingOffer {
    pub mapping_id: MappingId,
    pub label: String,
    pub selection_start_mode: SelectionStartMode,
    pub rename_policy: RenameHandlingPolicy,
    /// Optional lowercase file extensions (without dot); empty means all files in collection.
    pub include_extensions: Vec<String>,
    pub max_file_bytes: Option<u64>,
    pub offered_metadata_fields: Vec<String>,
}

impl SourceMappingOffer {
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
}

/// Target-owned acceptance limits and durability terms for a mapping (Section 12).
/// Receiver-local routing rules are stored privately in `contract_local_routing_policies`
/// and MUST NOT be serialized into the bilateral `ContractDocument` / `canonical_digest`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct TargetMappingTerms {
    pub mapping_id: MappingId,
    /// Legacy/v1 optional input; always stripped to `None` before hashing v2 bilateral contracts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub routing_rule: Option<RoutingRule>,
    pub naming_policy: TargetNamingPolicy,
    pub required_guarantees: BTreeSet<DurabilityGuarantee>,
    /// Maximum accepted bytes per file (`None` = unlimited up to target `max_transfer_bytes` capability).
    #[serde(default)]
    pub max_accepted_file_bytes: Option<u64>,
}

/// Immutable bilateral contract document exchanged between source and target (Section 12).
/// Private source filesystem roots and private target directories are never included here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct ContractDocument {
    pub schema_version: u32,
    pub protocol_version: u32,
    pub contract_id: ContractId,
    pub revision: u64,
    pub source_device_id: DeviceId,
    pub target_device_id: DeviceId,
    /// Optional proposal expiry deadline (default 7 days on v2 proposals; ADR-0001 D3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<DateTime<Utc>>,
    pub source_mappings: Vec<SourceMappingOffer>,
    pub target_terms: BTreeMap<MappingId, TargetMappingTerms>,
}

#[derive(Debug, Clone)]
pub enum AutoActivationOutcome {
    Activated(StoredContractRevision),
    NeedsConfirmation(StoredContractRevision),
}

impl ContractDocument {
    pub fn canonical_json(&self) -> Result<String, CoreError> {
        canonical_json_string(self)
    }

    pub fn canonical_digest(&self) -> Result<ContentDigest, CoreError> {
        canonical_json_digest(self)
    }

    pub fn validate_proposal(&self) -> Result<(), CoreError> {
        if self.schema_version != 1 && self.schema_version != CURRENT_CONTRACT_SCHEMA_VERSION {
            return Err(CoreError::new(
                ErrorCode::UnsupportedCapability,
                format!("Unsupported contract schema version: {}", self.schema_version),
            ));
        }
        if self.protocol_version != CURRENT_PROTOCOL_VERSION {
            return Err(CoreError::new(
                ErrorCode::UnsupportedCapability,
                format!("Unsupported protocol version: {}", self.protocol_version),
            ));
        }
        if self.revision == 0 {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                "Contract revision must be >= 1",
            ));
        }
        if self.source_device_id == self.target_device_id {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                "Source and target device IDs must be distinct",
            ));
        }
        if self.source_mappings.is_empty() {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                "Contract must contain at least one source mapping",
            ));
        }
        let mut seen = BTreeSet::new();
        for m in &self.source_mappings {
            if !seen.insert(&m.mapping_id) {
                return Err(CoreError::new(
                    ErrorCode::ValidationError,
                    format!("Duplicate mapping ID in contract: {}", m.mapping_id),
                ));
            }
        }
        Ok(())
    }

    /// Validates that a completed contract has target terms for every source mapping and satisfies `capabilities`.
    pub fn validate_completed_against_capabilities(
        &self,
        capabilities: &ReceivingCapabilityManifest,
    ) -> Result<(), CoreError> {
        self.validate_proposal()?;

        if !capabilities
            .supported_protocol_versions
            .contains(&self.protocol_version)
        {
            return Err(CoreError::new(
                ErrorCode::UnsupportedCapability,
                "Target capability manifest does not support contract protocol version",
            ));
        }

        for src_map in &self.source_mappings {
            let terms = self.target_terms.get(&src_map.mapping_id).ok_or_else(|| {
                CoreError::new(
                    ErrorCode::ValidationError,
                    format!(
                        "Completed contract is missing target terms for mapping {}",
                        src_map.mapping_id
                    ),
                )
            })?;
            if let Some(ref routing_rule) = terms.routing_rule {
                validate_routing_rule(routing_rule)?;
                if !capabilities
                    .supported_routing_template_versions
                    .contains(&routing_rule.template_version)
                {
                    return Err(CoreError::new(
                        ErrorCode::UnsupportedCapability,
                        format!(
                            "Target does not support routing template version {}",
                            routing_rule.template_version
                        ),
                    ));
                }
            }

            if let Some(max_accepted) = terms.max_accepted_file_bytes {
                if max_accepted > capabilities.max_transfer_bytes {
                    return Err(CoreError::new(
                        ErrorCode::UnsupportedCapability,
                        "Mapping max_accepted_file_bytes exceeds target max_transfer_bytes capability",
                    ));
                }
            }

            for req_guarantee in &terms.required_guarantees {
                if !capabilities.available_guarantees.contains(req_guarantee) {
                    return Err(CoreError::new(
                        ErrorCode::UnsupportedCapability,
                        format!(
                            "Target lacks required durability guarantee {req_guarantee:?} for mapping {}",
                            src_map.mapping_id
                        ),
                    ));
                }
            }
        }

        Ok(())
    }
}

pub struct ContractManager {
    store: PersistenceStore,
}

impl ContractManager {
    pub fn new(store: PersistenceStore) -> Self {
        Self { store }
    }

    /// Step 1 (Source): Persists a new contract revision proposal and local source collection bindings.
    pub async fn propose_contract_revision(
        &self,
        proposal: &ContractDocument,
        local_source_bindings: &BTreeMap<MappingId, CollectionId>,
        actor: &str,
    ) -> Result<StoredContractRevision, CoreError> {
        proposal.validate_proposal()?;

        if let Some(tombstone) = self
            .store
            .get_contract_tombstone(&proposal.contract_id, proposal.revision)
            .await?
        {
            return Err(CoreError::new(
                ErrorCode::Revoked,
                format!(
                    "Contract {} rev {} was already terminally {} and deleted",
                    proposal.contract_id,
                    proposal.revision,
                    tombstone.terminal_state.as_str()
                ),
            ));
        }

        if let Some(latest) = self
            .store
            .get_latest_contract_revision(&proposal.contract_id)
            .await?
        {
            if proposal.revision <= latest.revision {
                // Idempotent retry if identical proposal digest in Proposed state
                let prop_digest = proposal.canonical_digest()?;
                if proposal.revision == latest.revision
                    && latest.document_digest == prop_digest
                    && latest.state == ContractState::Proposed
                {
                    return Ok(latest);
                }
                return Err(CoreError::new(
                    ErrorCode::Conflict,
                    format!(
                        "New revision ({}) must be greater than latest revision ({})",
                        proposal.revision, latest.revision
                    ),
                ));
            }
        }

        for m in &proposal.source_mappings {
            let col_id = local_source_bindings.get(&m.mapping_id).ok_or_else(|| {
                CoreError::new(
                    ErrorCode::ValidationError,
                    format!(
                        "Source local binding missing for mapping {}",
                        m.mapping_id
                    ),
                )
            })?;
            self.store
                .bind_contract_mapping_local(&proposal.contract_id, &m.mapping_id, Some(col_id), None)
                .await?;
        }

        let now = Utc::now();
        let doc_json = proposal.canonical_json()?;
        let doc_digest = proposal.canonical_digest()?;

        let stored = StoredContractRevision {
            contract_id: proposal.contract_id.clone(),
            revision: proposal.revision,
            source_device_id: proposal.source_device_id.clone(),
            target_device_id: proposal.target_device_id.clone(),
            document_json: doc_json,
            document_digest: doc_digest.clone(),
            state: ContractState::Proposed,
            source_approved_at: Some(now),
            target_approved_at: None,
            source_confirmed_at: None,
            activated_at_seq_no: 0,
            updated_at: now,
            local_alias: None,
        };
        self.store.upsert_contract_revision(&stored).await?;
        self.store
            .append_audit_event(
                "contract",
                "propose_revision",
                actor,
                &serde_json::json!({
                    "contract_id": proposal.contract_id,
                    "revision": proposal.revision,
                    "digest": doc_digest.to_prefixed_string(),
                }),
            )
            .await?;
        Ok(stored)
    }

    /// Step 2 (Target): Receives source proposal, persists private local routing policies &
    /// destination bindings, strips routing rules from the bilateral `ContractDocument` before
    /// hashing `canonical_digest`, validates against capabilities, and records `TargetApproved`.
    #[allow(clippy::too_many_arguments)]
    pub async fn target_approve_revision_with_policy(
        &self,
        mut document: ContractDocument,
        mut target_terms: BTreeMap<MappingId, TargetMappingTerms>,
        local_target_endpoints: &BTreeMap<MappingId, String>,
        local_routing_rules: &BTreeMap<MappingId, RoutingRule>,
        preset_id: Option<&str>,
        share_layout_preview_with_sender: bool,
        capabilities: &ReceivingCapabilityManifest,
        actor: &str,
    ) -> Result<(ContractDocument, StoredContractRevision), CoreError> {
        // Reject expired proposals before recording target approval (ADR-0001 D3)
        if let Some(exp) = document.expires_at {
            if Utc::now() > exp {
                return Err(CoreError::new(
                    ErrorCode::ContractMismatch,
                    "Sync proposal has expired and can no longer be approved",
                ));
            }
        }

        // Resolve & validate private local routing rules for every mapping BEFORE stripping them
        // from the bilateral ContractDocument / canonical_digest (ADR-0001 D4).
        let mut resolved_local_rules: BTreeMap<MappingId, RoutingRule> = BTreeMap::new();
        for m in &document.source_mappings {
            let terms = target_terms.get_mut(&m.mapping_id).ok_or_else(|| {
                CoreError::new(
                    ErrorCode::ValidationError,
                    format!(
                        "Completed contract is missing target terms for mapping {}",
                        m.mapping_id
                    ),
                )
            })?;
            let local_rule = local_routing_rules
                .get(&m.mapping_id)
                .cloned()
                .or_else(|| terms.routing_rule.take())
                .unwrap_or_default();
            validate_routing_rule(&local_rule)?;
            if !capabilities
                .supported_routing_template_versions
                .contains(&local_rule.template_version)
            {
                return Err(CoreError::new(
                    ErrorCode::UnsupportedCapability,
                    format!(
                        "Target does not support routing template version {}",
                        local_rule.template_version
                    ),
                ));
            }
            // Strip routing_rule from bilateral terms so receiver layout stays strictly private!
            terms.routing_rule = None;
            resolved_local_rules.insert(m.mapping_id.clone(), local_rule);
        }

        document.target_terms = target_terms;
        document.validate_completed_against_capabilities(capabilities)?;

        let doc_json = document.canonical_json()?;
        let doc_digest = document.canonical_digest()?;

        let existing = self
            .store
            .get_contract_revision(&document.contract_id, document.revision)
            .await?;
        if let Some(ref ex) = existing {
            if ex.state == ContractState::Revoked {
                return Err(CoreError::new(
                    ErrorCode::Revoked,
                    "Cannot approve a revision that has been revoked",
                ));
            }
        }

        // Persist private local destination bindings & routing policies unconditionally before
        // any idempotent early return, because local policies are excluded from `doc_digest`.
        for m in &document.source_mappings {
            let ep = local_target_endpoints
                .get(&m.mapping_id)
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or("default_archive");
            self.store
                .bind_contract_mapping_local(&document.contract_id, &m.mapping_id, None, Some(ep))
                .await?;
            if let Some(rule) = resolved_local_rules.get(&m.mapping_id) {
                self.store
                    .upsert_contract_local_routing_policy(
                        &document.contract_id,
                        &m.mapping_id,
                        preset_id,
                        rule,
                        share_layout_preview_with_sender,
                    )
                    .await?;
            }
        }

        // Idempotency check if already approved/active with identical bilateral digest
        if let Some(ex) = existing {
            if ex.document_digest == doc_digest
                && matches!(
                    ex.state,
                    ContractState::TargetApproved | ContractState::Active
                )
            {
                return Ok((document, ex));
            }
        }

        let now = Utc::now();
        let stored = StoredContractRevision {
            contract_id: document.contract_id.clone(),
            revision: document.revision,
            source_device_id: document.source_device_id.clone(),
            target_device_id: document.target_device_id.clone(),
            document_json: doc_json,
            document_digest: doc_digest.clone(),
            state: ContractState::TargetApproved,
            source_approved_at: Some(now),
            target_approved_at: Some(now),
            source_confirmed_at: None,
            activated_at_seq_no: 0,
            updated_at: now,
            local_alias: None,
        };
        self.store.upsert_contract_revision(&stored).await?;
        self.store
            .append_audit_event(
                "contract",
                "target_approve_revision",
                actor,
                &serde_json::json!({
                    "contract_id": document.contract_id,
                    "revision": document.revision,
                    "digest": doc_digest.to_prefixed_string(),
                }),
            )
            .await?;

        Ok((document, stored))
    }

    pub async fn target_approve_revision(
        &self,
        document: ContractDocument,
        target_terms: BTreeMap<MappingId, TargetMappingTerms>,
        local_target_endpoints: &BTreeMap<MappingId, String>,
        capabilities: &ReceivingCapabilityManifest,
        actor: &str,
    ) -> Result<(ContractDocument, StoredContractRevision), CoreError> {
        self.target_approve_revision_with_policy(
            document,
            target_terms,
            local_target_endpoints,
            &BTreeMap::new(),
            None,
            false,
            capabilities,
            actor,
        )
        .await
    }

    /// Step 2 Alternative (Target): Rejects a proposed contract revision.
    pub async fn target_reject_revision(
        &self,
        proposal: &ContractDocument,
        reason: &str,
        actor: &str,
    ) -> Result<StoredContractRevision, CoreError> {
        let now = Utc::now();
        let stored = StoredContractRevision {
            contract_id: proposal.contract_id.clone(),
            revision: proposal.revision,
            source_device_id: proposal.source_device_id.clone(),
            target_device_id: proposal.target_device_id.clone(),
            document_json: proposal.canonical_json()?,
            document_digest: proposal.canonical_digest()?,
            state: ContractState::Rejected,
            source_approved_at: Some(now),
            target_approved_at: None,
            source_confirmed_at: None,
            activated_at_seq_no: 0,
            updated_at: now,
            local_alias: None,
        };
        self.store.upsert_contract_revision(&stored).await?;
        self.store
            .append_audit_event(
                "contract",
                "target_reject_revision",
                actor,
                &serde_json::json!({
                    "contract_id": proposal.contract_id,
                    "revision": proposal.revision,
                    "reason": reason,
                }),
            )
            .await?;
        Ok(stored)
    }

    /// Step 3 (Source): Validates the target-completed revision, confirms the exact canonical digest,
    /// records the activation sequence number, and marks the revision `Active` on the source.
    pub async fn source_confirm_revision(
        &self,
        completed_doc: &ContractDocument,
        expected_target_digest: &ContentDigest,
        capabilities: &ReceivingCapabilityManifest,
        actor: &str,
    ) -> Result<StoredContractRevision, CoreError> {
        completed_doc.validate_completed_against_capabilities(capabilities)?;
        let computed_digest = completed_doc.canonical_digest()?;
        if &computed_digest != expected_target_digest {
            return Err(CoreError::new(
                ErrorCode::ContractMismatch,
                format!(
                    "Canonical contract digest mismatch: computed={computed_digest}, expected={expected_target_digest}"
                ),
            ));
        }

        let existing = self
            .store
            .get_contract_revision(&completed_doc.contract_id, completed_doc.revision)
            .await?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::NotFound,
                    "Contract revision proposal not found on source",
                )
            })?;

        if existing.state == ContractState::Revoked {
            return Err(CoreError::new(
                ErrorCode::Revoked,
                "Cannot confirm a revoked contract revision",
            ));
        }
        if existing.state == ContractState::Active && existing.document_digest == computed_digest {
            return Ok(existing);
        }

        let current_seq = self.store.latest_journal_seq_no().await?;
        let now = Utc::now();
        let stored = StoredContractRevision {
            contract_id: completed_doc.contract_id.clone(),
            revision: completed_doc.revision,
            source_device_id: completed_doc.source_device_id.clone(),
            target_device_id: completed_doc.target_device_id.clone(),
            document_json: completed_doc.canonical_json()?,
            document_digest: computed_digest.clone(),
            state: ContractState::Active,
            source_approved_at: existing.source_approved_at.or(Some(now)),
            target_approved_at: Some(now),
            source_confirmed_at: Some(now),
            activated_at_seq_no: current_seq,
            updated_at: now,
            local_alias: existing.local_alias.clone(),
        };
        self.store.upsert_contract_revision(&stored).await?;
        self.store
            .append_audit_event(
                "contract",
                "source_confirm_revision",
                actor,
                &serde_json::json!({
                    "contract_id": completed_doc.contract_id,
                    "revision": completed_doc.revision,
                    "digest": computed_digest.to_prefixed_string(),
                    "activated_at_seq_no": current_seq,
                }),
            )
            .await?;
        Ok(stored)
    }

    /// Automatic source-side validation of a target-approved contract revision (ADR-0001 D3).
    /// Verifies source mappings bit-for-bit, proposal expiry, and acceptance/durability bounds.
    /// Auto-activates when terms match upfront expectations, or enters `NeedsConfirmation` if
    /// the target narrowed limits/guarantees below what the source offered.
    pub async fn source_process_target_approval(
        &self,
        completed_doc: &ContractDocument,
        expected_target_digest: &ContentDigest,
        capabilities: &ReceivingCapabilityManifest,
        actor: &str,
    ) -> Result<AutoActivationOutcome, CoreError> {
        completed_doc.validate_completed_against_capabilities(capabilities)?;
        let computed_digest = completed_doc.canonical_digest()?;
        if &computed_digest != expected_target_digest {
            return Err(CoreError::new(
                ErrorCode::ContractMismatch,
                format!(
                    "Canonical contract digest mismatch: computed={computed_digest}, expected={expected_target_digest}"
                ),
            ));
        }

        let existing = self
            .store
            .get_contract_revision(&completed_doc.contract_id, completed_doc.revision)
            .await?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::NotFound,
                    "Contract revision proposal not found on source",
                )
            })?;

        if existing.state == ContractState::Active && existing.document_digest == computed_digest {
            return Ok(AutoActivationOutcome::Activated(existing));
        }
        if !matches!(
            existing.state,
            ContractState::Proposed | ContractState::NeedsConfirmation
        ) {
            return Err(CoreError::new(
                ErrorCode::ContractMismatch,
                format!(
                    "Contract revision is no longer open for activation (state={})",
                    existing.state.as_str()
                ),
            ));
        }

        let stored_proposal = Self::parse_stored_document(&existing)?;

        // 1. Check proposal expiry against source's stored proposal deadline
        if let Some(exp) = stored_proposal.expires_at {
            if Utc::now() > exp {
                let mut expired = existing;
                expired.state = ContractState::Expired;
                expired.updated_at = Utc::now();
                self.store.upsert_contract_revision(&expired).await?;
                return Err(CoreError::new(
                    ErrorCode::ContractMismatch,
                    "Sync proposal has expired",
                ));
            }
        }

        // 2. Verify participating IDs, expiry, and source_mappings match bit-for-bit
        if completed_doc.contract_id != stored_proposal.contract_id
            || completed_doc.revision != stored_proposal.revision
            || completed_doc.source_device_id != stored_proposal.source_device_id
            || completed_doc.target_device_id != stored_proposal.target_device_id
            || completed_doc.expires_at != stored_proposal.expires_at
            || completed_doc.source_mappings != stored_proposal.source_mappings
        {
            return Err(CoreError::new(
                ErrorCode::ContractMismatch,
                "Target approval tampered with source mappings or proposal identity",
            ));
        }

        // 3. Check whether target downgraded acceptance limits or durability guarantees
        let mut downgraded = false;
        for src_map in &stored_proposal.source_mappings {
            let Some(terms) = completed_doc.target_terms.get(&src_map.mapping_id) else {
                downgraded = true;
                break;
            };
            if !terms
                .required_guarantees
                .contains(&DurabilityGuarantee::AtomicVisibility)
                || !terms
                    .required_guarantees
                    .contains(&DurabilityGuarantee::PowerLossDurable)
            {
                downgraded = true;
                break;
            }
            if let Some(target_cap) = terms.max_accepted_file_bytes {
                match src_map.max_file_bytes {
                    None => {
                        downgraded = true;
                        break;
                    }
                    Some(src_cap) if target_cap < src_cap => {
                        downgraded = true;
                        break;
                    }
                    _ => {}
                }
            }
        }

        if downgraded {
            let now = Utc::now();
            let pending_confirm = StoredContractRevision {
                contract_id: completed_doc.contract_id.clone(),
                revision: completed_doc.revision,
                source_device_id: completed_doc.source_device_id.clone(),
                target_device_id: completed_doc.target_device_id.clone(),
                document_json: completed_doc.canonical_json()?,
                document_digest: computed_digest,
                state: ContractState::NeedsConfirmation,
                source_approved_at: existing.source_approved_at.or(Some(now)),
                target_approved_at: Some(now),
                source_confirmed_at: None,
                activated_at_seq_no: 0,
                updated_at: now,
                local_alias: existing.local_alias.clone(),
            };
            self.store.upsert_contract_revision(&pending_confirm).await?;
            self.store
                .append_audit_event(
                    "contract",
                    "source_needs_confirmation",
                    actor,
                    &serde_json::json!({
                        "contract_id": completed_doc.contract_id,
                        "revision": completed_doc.revision,
                        "reason": "target_narrowed_limits_or_guarantees",
                    }),
                )
                .await?;
            return Ok(AutoActivationOutcome::NeedsConfirmation(pending_confirm));
        }

        // Fast path: terms satisfy all source expectations -> auto-activate!
        let activated = self
            .source_confirm_revision(completed_doc, expected_target_digest, capabilities, actor)
            .await?;
        Ok(AutoActivationOutcome::Activated(activated))
    }

    /// Marks any locally stored `Proposed` or `NeedsConfirmation` revisions past `expires_at` as `Expired`.
    pub async fn expire_stale_proposals(&self) -> Result<usize, CoreError> {
        let all = self.store.list_all_contract_revisions().await?;
        let now = Utc::now();
        let mut expired_count = 0usize;
        for mut rev in all {
            if !matches!(
                rev.state,
                ContractState::Proposed | ContractState::NeedsConfirmation
            ) {
                continue;
            }
            if let Ok(doc) = Self::parse_stored_document(&rev) {
                if let Some(exp) = doc.expires_at {
                    if now > exp {
                        rev.state = ContractState::Expired;
                        rev.updated_at = now;
                        self.store.upsert_contract_revision(&rev).await?;
                        expired_count += 1;
                    }
                }
            }
        }
        Ok(expired_count)
    }

    /// Step 4 (Target): Persists the source's confirmation of the exact completed revision digest,
    /// transitioning the target's revision record to `Active`.
    pub async fn target_activate_confirmed_revision(
        &self,
        contract_id: &ContractId,
        revision: u64,
        confirmed_digest: &ContentDigest,
        actor: &str,
    ) -> Result<StoredContractRevision, CoreError> {
        let mut stored = self
            .store
            .get_contract_revision(contract_id, revision)
            .await?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::NotFound,
                    format!("Contract {contract_id} rev {revision} not found on target"),
                )
            })?;

        if &stored.document_digest != confirmed_digest {
            return Err(CoreError::new(
                ErrorCode::ContractMismatch,
                "Confirmed contract digest does not match target's approved revision digest",
            ));
        }

        if stored.state == ContractState::Revoked {
            return Err(CoreError::new(
                ErrorCode::Revoked,
                "Contract revision was revoked and cannot be activated",
            ));
        }
        if stored.state == ContractState::Active {
            return Ok(stored);
        }
        if stored.state != ContractState::TargetApproved {
            return Err(CoreError::new(
                ErrorCode::Conflict,
                format!(
                    "Cannot activate contract in state {:?}; expected TargetApproved",
                    stored.state
                ),
            ));
        }

        let now = Utc::now();
        stored.state = ContractState::Active;
        stored.source_confirmed_at = Some(now);
        stored.updated_at = now;
        self.store.upsert_contract_revision(&stored).await?;
        self.store
            .append_audit_event(
                "contract",
                "target_activate_revision",
                actor,
                &serde_json::json!({
                    "contract_id": contract_id,
                    "revision": revision,
                    "digest": confirmed_digest.to_prefixed_string(),
                }),
            )
            .await?;
        Ok(stored)
    }

    pub async fn pause_contract(
        &self,
        contract_id: &ContractId,
        revision: u64,
        actor: &str,
    ) -> Result<StoredContractRevision, CoreError> {
        let mut stored = self
            .store
            .get_contract_revision(contract_id, revision)
            .await?
            .ok_or_else(|| CoreError::new(ErrorCode::NotFound, "Contract revision not found"))?;
        if stored.state == ContractState::Revoked {
            return Err(CoreError::new(
                ErrorCode::Revoked,
                "Revoked contract revision cannot be paused",
            ));
        }
        stored.state = ContractState::Paused;
        stored.updated_at = Utc::now();
        self.store.upsert_contract_revision(&stored).await?;
        self.store
            .append_audit_event(
                "contract",
                "pause_contract",
                actor,
                &serde_json::json!({ "contract_id": contract_id, "revision": revision }),
            )
            .await?;
        Ok(stored)
    }

    pub async fn resume_contract(
        &self,
        contract_id: &ContractId,
        revision: u64,
        capabilities: &ReceivingCapabilityManifest,
        actor: &str,
    ) -> Result<StoredContractRevision, CoreError> {
        let mut stored = self
            .store
            .get_contract_revision(contract_id, revision)
            .await?
            .ok_or_else(|| CoreError::new(ErrorCode::NotFound, "Contract revision not found"))?;
        if stored.state == ContractState::Revoked {
            return Err(CoreError::new(
                ErrorCode::Revoked,
                "Revocation is terminal for this revision; create a new revision to renew cooperation",
            ));
        }
        let doc: ContractDocument = serde_json::from_str(&stored.document_json).map_err(|e| {
            CoreError::new(
                ErrorCode::InternalFailure,
                format!("Invalid stored contract JSON: {e}"),
            )
        })?;
        doc.validate_completed_against_capabilities(capabilities)?;
        stored.state = ContractState::Active;
        stored.updated_at = Utc::now();
        self.store.upsert_contract_revision(&stored).await?;
        self.store
            .append_audit_event(
                "contract",
                "resume_contract",
                actor,
                &serde_json::json!({ "contract_id": contract_id, "revision": revision }),
            )
            .await?;
        Ok(stored)
    }

    /// Terminal revocation for a contract revision (Section 12).
    pub async fn revoke_contract(
        &self,
        contract_id: &ContractId,
        revision: u64,
        actor: &str,
    ) -> Result<StoredContractRevision, CoreError> {
        let mut stored = self
            .store
            .get_contract_revision(contract_id, revision)
            .await?
            .ok_or_else(|| CoreError::new(ErrorCode::NotFound, "Contract revision not found"))?;
        stored.state = ContractState::Revoked;
        stored.updated_at = Utc::now();
        self.store.upsert_contract_revision(&stored).await?;
        self.store
            .append_audit_event(
                "contract",
                "revoke_contract",
                actor,
                &serde_json::json!({ "contract_id": contract_id, "revision": revision }),
            )
            .await?;
        Ok(stored)
    }

    /// Permanently removes a disabled (`revoked` or `rejected`) contract revision from this device
    /// while recording a reconciliation tombstone and preserving all committed archive entries.
    /// Returns any `(mapping_id, staging_id)` pairs whose uncommitted staging rows were removed.
    pub async fn delete_disabled_contract(
        &self,
        contract_id: &ContractId,
        revision: u64,
        actor: &str,
    ) -> Result<Vec<(MappingId, String)>, CoreError> {
        let stored = self
            .store
            .get_contract_revision(contract_id, revision)
            .await?
            .ok_or_else(|| CoreError::new(ErrorCode::NotFound, "Contract revision not found"))?;
        if !matches!(
            stored.state,
            ContractState::Revoked | ContractState::Rejected | ContractState::Expired
        ) {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                format!(
                    "Only stopped (revoked), declined (rejected), or expired syncs can be deleted (current state: {})",
                    stored.state.as_str()
                ),
            ));
        }

        let removed_stagings = self
            .store
            .delete_contract_revision_with_tombstone(&stored)
            .await?;
        self.store
            .append_audit_event(
                "contract",
                "delete_contract",
                actor,
                &serde_json::json!({
                    "contract_id": contract_id,
                    "revision": revision,
                    "previous_state": stored.state.as_str(),
                }),
            )
            .await?;
        Ok(removed_stagings)
    }

    /// Applies an authoritative terminal state reported by the authenticated counterpart device
    /// during push notification or bilateral reconciliation.
    /// Returns `Ok(true)` if local state changed, `Ok(false)` if already reconciled or not applicable.
    pub async fn apply_remote_terminal_state(
        &self,
        contract_id: &ContractId,
        revision: u64,
        reporting_peer_id: &DeviceId,
        remote_state: ContractState,
        actor: &str,
    ) -> Result<bool, CoreError> {
        let Some(mut stored) = self
            .store
            .get_contract_revision(contract_id, revision)
            .await?
        else {
            return Ok(false);
        };

        let peer_is_party =
            stored.source_device_id == *reporting_peer_id || stored.target_device_id == *reporting_peer_id;
        if !peer_is_party {
            return Err(CoreError::new(
                ErrorCode::Unauthorized,
                "Peer device is not a party to this contract revision",
            ));
        }

        match remote_state {
            ContractState::Revoked => {
                if stored.state == ContractState::Revoked {
                    return Ok(false);
                }
                stored.state = ContractState::Revoked;
                stored.updated_at = Utc::now();
                self.store.upsert_contract_revision(&stored).await?;
                self.store
                    .append_audit_event(
                        "contract",
                        "reconcile_peer_revoked",
                        actor,
                        &serde_json::json!({
                            "contract_id": contract_id,
                            "revision": revision,
                            "reported_by": reporting_peer_id.as_str(),
                        }),
                    )
                    .await?;
                Ok(true)
            }
            ContractState::Rejected => {
                if stored.target_device_id != *reporting_peer_id
                    || stored.state != ContractState::Proposed
                {
                    return Ok(false);
                }
                stored.state = ContractState::Rejected;
                stored.updated_at = Utc::now();
                self.store.upsert_contract_revision(&stored).await?;
                self.store
                    .append_audit_event(
                        "contract",
                        "reconcile_peer_rejected",
                        actor,
                        &serde_json::json!({
                            "contract_id": contract_id,
                            "revision": revision,
                            "reported_by": reporting_peer_id.as_str(),
                        }),
                    )
                    .await?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    /// Revalidates all active contracts against updated receiving capabilities (Section 11).
    /// Suspends only those contracts whose required guarantees or versions are no longer satisfied.
    pub async fn revalidate_contracts_against_capabilities(
        &self,
        capabilities: &ReceivingCapabilityManifest,
    ) -> Result<Vec<ContractId>, CoreError> {
        let active_list = self.store.list_all_active_contracts().await?;
        let mut suspended = Vec::new();
        for mut stored in active_list {
            let doc: ContractDocument =
                serde_json::from_str(&stored.document_json).map_err(|e| {
                    CoreError::new(
                        ErrorCode::InternalFailure,
                        format!("Invalid stored contract JSON: {e}"),
                    )
                })?;
            if doc
                .validate_completed_against_capabilities(capabilities)
                .is_err()
            {
                stored.state = ContractState::SuspendedCapabilityLoss;
                stored.updated_at = Utc::now();
                self.store.upsert_contract_revision(&stored).await?;
                suspended.push(stored.contract_id.clone());
            }
        }
        Ok(suspended)
    }

    pub fn parse_stored_document(
        stored: &StoredContractRevision,
    ) -> Result<ContractDocument, CoreError> {
        let doc: ContractDocument = serde_json::from_str(&stored.document_json).map_err(|e| {
            CoreError::new(
                ErrorCode::InternalFailure,
                format!("Invalid contract JSON: {e}"),
            )
        })?;
        let actual_digest = doc.canonical_digest()?;
        if actual_digest != stored.document_digest {
            return Err(CoreError::new(
                ErrorCode::IntegrityFailure,
                "Stored contract JSON digest does not match recorded digest",
            ));
        }
        Ok(doc)
    }
}
