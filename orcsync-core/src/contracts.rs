use crate::domain::{
    CollectionId, CollisionPolicy, ContractId, ContractState, CoreError, DeviceId, ErrorCode,
    RenameHandlingPolicy, SelectionStartMode,
};
use crate::persistence::{ContractRecord, PersistenceStore};
use crate::routing::{validate_routing_rule, RoutingRule};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

pub const CURRENT_PROTOCOL_VERSION: u32 = 2;

/// Protocol v2 flat bilateral sync proposal sent from source to target (ADR-0009).
/// 1 sync = 1 folder; private source roots and target folders/routing rules are never included.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct ContractProposal {
    pub protocol_version: u32,
    pub contract_id: ContractId,
    pub source_device_id: DeviceId,
    pub target_device_id: DeviceId,
    pub label: String,
    #[serde(default)]
    pub selection_start_mode: SelectionStartMode,
    #[serde(default)]
    pub rename_policy: RenameHandlingPolicy,
    #[serde(default)]
    pub include_extensions: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_file_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub one_time: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub one_time_file_count: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub one_time_total_bytes: Option<u64>,
}

impl ContractProposal {
    pub fn from_record(rec: &ContractRecord) -> Self {
        Self {
            protocol_version: CURRENT_PROTOCOL_VERSION,
            contract_id: rec.contract_id.clone(),
            source_device_id: rec.source_device_id.clone(),
            target_device_id: rec.target_device_id.clone(),
            label: rec.label.clone(),
            selection_start_mode: rec.selection_start_mode,
            rename_policy: rec.rename_policy,
            include_extensions: rec.include_extensions.clone(),
            max_file_bytes: rec.max_file_bytes,
            expires_at: rec.expires_at,
            one_time: rec.one_time,
            one_time_file_count: rec.one_time_file_count,
            one_time_total_bytes: rec.one_time_total_bytes,
        }
    }

    pub fn validate(&self) -> Result<(), CoreError> {
        validate_protocol_version(self.protocol_version)?;
        if self.source_device_id == self.target_device_id {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                "Source and target device IDs must be distinct",
            ));
        }
        if self.label.trim().is_empty() {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                "Sync label must not be empty",
            ));
        }
        Ok(())
    }
}

pub fn validate_protocol_version(peer_version: u32) -> Result<(), CoreError> {
    if peer_version != CURRENT_PROTOCOL_VERSION {
        return Err(CoreError::new(
            ErrorCode::UnsupportedCapability,
            format!(
                "Protocol version mismatch: peer uses v{peer_version}, this device requires v{CURRENT_PROTOCOL_VERSION}; update both devices to the same ORCSync version"
            ),
        ));
    }
    Ok(())
}

pub struct ContractManager {
    store: PersistenceStore,
}

impl ContractManager {
    pub fn new(store: PersistenceStore) -> Self {
        Self { store }
    }

    /// Step 1 (Source): Persists a new flat sync proposal and binds the local source collection.
    pub async fn propose_contract(
        &self,
        proposal: &ContractProposal,
        source_collection_id: &CollectionId,
        actor: &str,
    ) -> Result<ContractRecord, CoreError> {
        proposal.validate()?;

        if let Some(tombstone) = self.store.get_contract_tombstone(&proposal.contract_id).await? {
            return Err(CoreError::new(
                ErrorCode::Revoked,
                format!(
                    "Contract {} was already terminally {} and deleted",
                    proposal.contract_id,
                    tombstone.terminal_state.as_str()
                ),
            ));
        }

        if let Some(existing) = self.store.get_contract(&proposal.contract_id).await? {
            if existing.state == ContractState::Proposed
                && existing.source_device_id == proposal.source_device_id
                && existing.target_device_id == proposal.target_device_id
                && existing.label == proposal.label
            {
                return Ok(existing);
            }
            return Err(CoreError::new(
                ErrorCode::Conflict,
                format!("Contract {} already exists", proposal.contract_id),
            ));
        }

        self.store
            .bind_contract_local(&proposal.contract_id, Some(source_collection_id), None)
            .await?;

        let now = Utc::now();
        let normalized_exts: Vec<String> = proposal
            .include_extensions
            .iter()
            .map(|e| e.trim().trim_start_matches('.').to_ascii_lowercase())
            .filter(|e| !e.is_empty())
            .collect();

        let stored = ContractRecord {
            contract_id: proposal.contract_id.clone(),
            protocol_version: CURRENT_PROTOCOL_VERSION,
            source_device_id: proposal.source_device_id.clone(),
            target_device_id: proposal.target_device_id.clone(),
            label: proposal.label.trim().to_string(),
            selection_start_mode: proposal.selection_start_mode,
            rename_policy: proposal.rename_policy,
            include_extensions: normalized_exts,
            max_file_bytes: proposal.max_file_bytes,
            expires_at: proposal.expires_at,
            state: ContractState::Proposed,
            source_approved_at: Some(now),
            target_approved_at: None,
            activated_at_seq_no: 0,
            shared_layout_preview: None,
            updated_at: now,
            local_alias: None,
            one_time: proposal.one_time,
            one_time_file_count: proposal.one_time_file_count,
            one_time_total_bytes: proposal.one_time_total_bytes,
        };
        self.store.upsert_contract(&stored).await?;
        self.store
            .append_audit_event(
                "contract",
                "propose_contract",
                actor,
                &serde_json::json!({
                    "contract_id": stored.contract_id,
                    "target_device_id": stored.target_device_id,
                }),
            )
            .await?;
        Ok(stored)
    }

    /// Records an inbound proposal received from a trusted source peer over mTLS.
    pub async fn record_inbound_proposal(
        &self,
        proposal: &ContractProposal,
        actor: &str,
    ) -> Result<ContractRecord, CoreError> {
        proposal.validate()?;
        if let Some(exp) = proposal.expires_at {
            if Utc::now() > exp {
                return Err(CoreError::new(
                    ErrorCode::ContractMismatch,
                    "Sync proposal has already expired",
                ));
            }
        }
        if let Some(tombstone) = self.store.get_contract_tombstone(&proposal.contract_id).await? {
            return Err(CoreError::new(
                ErrorCode::Revoked,
                format!(
                    "Contract {} was already terminally {} and deleted",
                    proposal.contract_id,
                    tombstone.terminal_state.as_str()
                ),
            ));
        }
        if let Some(existing) = self.store.get_contract(&proposal.contract_id).await? {
            if existing.source_device_id != proposal.source_device_id
                || existing.target_device_id != proposal.target_device_id
            {
                return Err(CoreError::new(
                    ErrorCode::Unauthorized,
                    "Contract ID already belongs to a different peer",
                ));
            }
            if matches!(
                existing.state,
                ContractState::Revoked | ContractState::Rejected | ContractState::Completed
            ) {
                return Err(CoreError::new(
                    ErrorCode::Revoked,
                    format!(
                        "Contract {} is already {}",
                        existing.contract_id,
                        existing.state.as_str()
                    ),
                ));
            }
            if existing.state == ContractState::Active || existing.state == ContractState::Paused {
                return Ok(existing);
            }
        }

        let now = Utc::now();
        let normalized_exts: Vec<String> = proposal
            .include_extensions
            .iter()
            .map(|e| e.trim().trim_start_matches('.').to_ascii_lowercase())
            .filter(|e| !e.is_empty())
            .collect();
        let stored = ContractRecord {
            contract_id: proposal.contract_id.clone(),
            protocol_version: CURRENT_PROTOCOL_VERSION,
            source_device_id: proposal.source_device_id.clone(),
            target_device_id: proposal.target_device_id.clone(),
            label: proposal.label.trim().to_string(),
            selection_start_mode: proposal.selection_start_mode,
            rename_policy: proposal.rename_policy,
            include_extensions: normalized_exts,
            max_file_bytes: proposal.max_file_bytes,
            expires_at: proposal.expires_at,
            state: ContractState::Proposed,
            source_approved_at: Some(now),
            target_approved_at: None,
            activated_at_seq_no: 0,
            shared_layout_preview: None,
            updated_at: now,
            local_alias: None,
            one_time: proposal.one_time,
            one_time_file_count: proposal.one_time_file_count,
            one_time_total_bytes: proposal.one_time_total_bytes,
        };
        self.store.upsert_contract(&stored).await?;
        self.store
            .append_audit_event(
                "contract",
                "record_inbound_proposal",
                actor,
                &serde_json::json!({
                    "contract_id": stored.contract_id,
                    "source_device_id": stored.source_device_id,
                }),
            )
            .await?;
        Ok(stored)
    }

    /// Step 2 (Target): Persists private local destination & routing policy and transitions
    /// directly to `Active` in a single step (ADR-0009 D2).
    #[allow(clippy::too_many_arguments)]
    pub async fn target_approve_contract(
        &self,
        contract_id: &ContractId,
        target_endpoint: &str,
        routing_rule: &RoutingRule,
        preset_id: Option<&str>,
        share_layout_preview_with_sender: bool,
        collision_policy: Option<CollisionPolicy>,
        max_accepted_file_bytes: Option<u64>,
        actor: &str,
    ) -> Result<ContractRecord, CoreError> {
        let mut stored = self
            .store
            .get_contract(contract_id)
            .await?
            .ok_or_else(|| CoreError::new(ErrorCode::NotFound, "Contract not found"))?;

        if matches!(
            stored.state,
            ContractState::Revoked | ContractState::Rejected | ContractState::Completed
        ) {
            return Err(CoreError::new(
                ErrorCode::Revoked,
                format!(
                    "Cannot approve a contract in state {}",
                    stored.state.as_str()
                ),
            ));
        }
        let now = Utc::now();
        if stored.is_expired(now) {
            return Err(CoreError::new(
                ErrorCode::ContractMismatch,
                "Sync proposal has expired and can no longer be approved",
            ));
        }

        validate_routing_rule(routing_rule)?;
        let ep = target_endpoint.trim();
        let resolved_ep = if ep.is_empty() { "default_archive" } else { ep };

        self.store
            .bind_contract_local(contract_id, None, Some(resolved_ep))
            .await?;
        self.store
            .upsert_contract_local_routing_policy_full(
                contract_id,
                preset_id,
                routing_rule,
                share_layout_preview_with_sender,
                collision_policy,
                Some(max_accepted_file_bytes),
            )
            .await?;

        if stored.state != ContractState::Active {
            stored.state = ContractState::Active;
            stored.target_approved_at = Some(now);
            stored.updated_at = now;
            self.store.upsert_contract(&stored).await?;
        }

        self.store
            .append_audit_event(
                "contract",
                "target_approve_contract",
                actor,
                &serde_json::json!({
                    "contract_id": stored.contract_id,
                }),
            )
            .await?;
        Ok(stored)
    }

    /// Step 2 (Source): Activates an outgoing `Proposed` contract upon receiving `AcceptContract`
    /// or `ReconcileContracts` from the target peer (ADR-0009 D2).
    pub async fn source_accept_contract(
        &self,
        contract_id: &ContractId,
        reporting_target_id: &DeviceId,
        shared_layout_preview: Option<String>,
        actor: &str,
    ) -> Result<ContractRecord, CoreError> {
        let mut stored = self
            .store
            .get_contract(contract_id)
            .await?
            .ok_or_else(|| CoreError::new(ErrorCode::NotFound, "Contract proposal not found"))?;

        if stored.target_device_id != *reporting_target_id {
            return Err(CoreError::new(
                ErrorCode::Unauthorized,
                "Peer device is not the target for this contract",
            ));
        }

        if stored.state == ContractState::Active {
            if shared_layout_preview.is_some()
                && stored.shared_layout_preview != shared_layout_preview
            {
                stored.shared_layout_preview = shared_layout_preview;
                stored.updated_at = Utc::now();
                self.store.upsert_contract(&stored).await?;
            }
            return Ok(stored);
        }

        if stored.state != ContractState::Proposed {
            return Err(CoreError::new(
                ErrorCode::ContractMismatch,
                format!(
                    "Contract is no longer open for activation (state={})",
                    stored.state.as_str()
                ),
            ));
        }

        let now = Utc::now();
        if stored.is_expired(now) {
            return Err(CoreError::new(
                ErrorCode::ContractMismatch,
                "Sync proposal has expired",
            ));
        }

        let current_seq = self.store.latest_journal_seq_no().await?;
        stored.state = ContractState::Active;
        stored.target_approved_at = Some(now);
        stored.activated_at_seq_no = current_seq;
        stored.shared_layout_preview = shared_layout_preview;
        stored.updated_at = now;
        self.store.upsert_contract(&stored).await?;
        self.store
            .append_audit_event(
                "contract",
                "source_accept_contract",
                actor,
                &serde_json::json!({
                    "contract_id": stored.contract_id,
                    "activated_at_seq_no": current_seq,
                }),
            )
            .await?;
        Ok(stored)
    }

    /// Step 2 Alternative (Target): Declines a proposed contract.
    pub async fn target_reject_contract(
        &self,
        contract_id: &ContractId,
        reason: &str,
        actor: &str,
    ) -> Result<ContractRecord, CoreError> {
        let mut stored = self
            .store
            .get_contract(contract_id)
            .await?
            .ok_or_else(|| CoreError::new(ErrorCode::NotFound, "Contract not found"))?;
        stored.state = ContractState::Rejected;
        stored.updated_at = Utc::now();
        self.store.upsert_contract(&stored).await?;
        self.store
            .append_audit_event(
                "contract",
                "target_reject_contract",
                actor,
                &serde_json::json!({
                    "contract_id": contract_id,
                    "reason": reason,
                }),
            )
            .await?;
        Ok(stored)
    }

    pub async fn pause_contract(
        &self,
        contract_id: &ContractId,
        actor: &str,
    ) -> Result<ContractRecord, CoreError> {
        let mut stored = self
            .store
            .get_contract(contract_id)
            .await?
            .ok_or_else(|| CoreError::new(ErrorCode::NotFound, "Contract not found"))?;
        if matches!(
            stored.state,
            ContractState::Revoked | ContractState::Rejected | ContractState::Completed
        ) {
            return Err(CoreError::new(
                ErrorCode::Revoked,
                "Stopped, declined, or completed contract cannot be paused",
            ));
        }
        stored.state = ContractState::Paused;
        stored.updated_at = Utc::now();
        self.store.upsert_contract(&stored).await?;
        self.store
            .append_audit_event(
                "contract",
                "pause_contract",
                actor,
                &serde_json::json!({ "contract_id": contract_id }),
            )
            .await?;
        Ok(stored)
    }

    pub async fn resume_contract(
        &self,
        contract_id: &ContractId,
        actor: &str,
    ) -> Result<ContractRecord, CoreError> {
        let mut stored = self
            .store
            .get_contract(contract_id)
            .await?
            .ok_or_else(|| CoreError::new(ErrorCode::NotFound, "Contract not found"))?;
        if matches!(
            stored.state,
            ContractState::Revoked | ContractState::Rejected | ContractState::Completed
        ) {
            return Err(CoreError::new(
                ErrorCode::Revoked,
                "Stopped, declined, or completed contract cannot be resumed; create a new sync instead",
            ));
        }
        if stored.state == ContractState::Proposed {
            return Err(CoreError::new(
                ErrorCode::Conflict,
                "Pending sync proposal must be accepted before resuming",
            ));
        }
        stored.state = ContractState::Active;
        stored.updated_at = Utc::now();
        self.store.upsert_contract(&stored).await?;
        self.store
            .append_audit_event(
                "contract",
                "resume_contract",
                actor,
                &serde_json::json!({ "contract_id": contract_id }),
            )
            .await?;
        Ok(stored)
    }

    /// Terminal revocation for a contract.
    pub async fn revoke_contract(
        &self,
        contract_id: &ContractId,
        actor: &str,
    ) -> Result<ContractRecord, CoreError> {
        let mut stored = self
            .store
            .get_contract(contract_id)
            .await?
            .ok_or_else(|| CoreError::new(ErrorCode::NotFound, "Contract not found"))?;
        stored.state = ContractState::Revoked;
        stored.updated_at = Utc::now();
        self.store.upsert_contract(&stored).await?;
        self.store
            .append_audit_event(
                "contract",
                "revoke_contract",
                actor,
                &serde_json::json!({ "contract_id": contract_id }),
            )
            .await?;
        Ok(stored)
    }

    /// Marks a one-time contract as `Completed` once all planned files have been delivered.
    /// Idempotent if already `Completed`.
    pub async fn complete_contract(
        &self,
        contract_id: &ContractId,
        actor: &str,
    ) -> Result<Option<ContractRecord>, CoreError> {
        let Some(mut stored) = self.store.get_contract(contract_id).await? else {
            return Ok(None);
        };
        if !stored.one_time {
            return Ok(None);
        }
        if stored.state == ContractState::Completed {
            return Ok(Some(stored));
        }
        if stored.state != ContractState::Active {
            return Ok(None);
        }
        stored.state = ContractState::Completed;
        stored.updated_at = Utc::now();
        self.store.upsert_contract(&stored).await?;
        self.store
            .append_audit_event(
                "contract",
                "complete_one_time_contract",
                actor,
                &serde_json::json!({ "contract_id": contract_id }),
            )
            .await?;
        Ok(Some(stored))
    }

    /// Permanently removes a disabled (`revoked`, `rejected`, `completed`, or expired `proposed`) contract
    /// from this device while recording a reconciliation tombstone and preserving all committed
    /// archive entries. Returns any uncommitted `staging_id`s removed.
    pub async fn delete_disabled_contract(
        &self,
        contract_id: &ContractId,
        actor: &str,
    ) -> Result<Vec<String>, CoreError> {
        let stored = self
            .store
            .get_contract(contract_id)
            .await?
            .ok_or_else(|| CoreError::new(ErrorCode::NotFound, "Contract not found"))?;
        let now = Utc::now();
        let deletable = matches!(
            stored.state,
            ContractState::Revoked | ContractState::Rejected | ContractState::Completed
        ) || stored.is_expired(now);
        if !deletable {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                format!(
                    "Only stopped (revoked), declined (rejected), completed, or expired syncs can be deleted (current state: {})",
                    stored.state.as_str()
                ),
            ));
        }

        let removed_stagings = self.store.delete_contract_with_tombstone(&stored).await?;
        self.store
            .append_audit_event(
                "contract",
                "delete_contract",
                actor,
                &serde_json::json!({
                    "contract_id": contract_id,
                    "previous_state": stored.state.as_str(),
                }),
            )
            .await?;
        Ok(removed_stagings)
    }

    /// Applies an authoritative terminal state reported by the authenticated counterpart device.
    /// Returns `Ok(true)` if local state changed.
    pub async fn apply_remote_terminal_state(
        &self,
        contract_id: &ContractId,
        reporting_peer_id: &DeviceId,
        remote_state: ContractState,
        actor: &str,
    ) -> Result<bool, CoreError> {
        let Some(mut stored) = self.store.get_contract(contract_id).await? else {
            return Ok(false);
        };

        let peer_is_party = stored.source_device_id == *reporting_peer_id
            || stored.target_device_id == *reporting_peer_id;
        if !peer_is_party {
            return Err(CoreError::new(
                ErrorCode::Unauthorized,
                "Peer device is not a party to this contract",
            ));
        }

        match remote_state {
            ContractState::Revoked => {
                if stored.state == ContractState::Revoked {
                    return Ok(false);
                }
                stored.state = ContractState::Revoked;
                stored.updated_at = Utc::now();
                self.store.upsert_contract(&stored).await?;
                self.store
                    .append_audit_event(
                        "contract",
                        "reconcile_peer_revoked",
                        actor,
                        &serde_json::json!({
                            "contract_id": contract_id,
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
                self.store.upsert_contract(&stored).await?;
                self.store
                    .append_audit_event(
                        "contract",
                        "reconcile_peer_rejected",
                        actor,
                        &serde_json::json!({
                            "contract_id": contract_id,
                            "reported_by": reporting_peer_id.as_str(),
                        }),
                    )
                    .await?;
                Ok(true)
            }
            ContractState::Completed => {
                if !stored.one_time
                    || matches!(
                        stored.state,
                        ContractState::Completed | ContractState::Revoked | ContractState::Rejected
                    )
                {
                    return Ok(false);
                }
                stored.state = ContractState::Completed;
                stored.updated_at = Utc::now();
                self.store.upsert_contract(&stored).await?;
                self.store
                    .append_audit_event(
                        "contract",
                        "reconcile_peer_completed",
                        actor,
                        &serde_json::json!({
                            "contract_id": contract_id,
                            "reported_by": reporting_peer_id.as_str(),
                        }),
                    )
                    .await?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}
