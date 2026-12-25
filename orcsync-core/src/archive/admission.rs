use super::collision::CollisionPathIndex;
use super::{
    merge_provenance_hops, ArchiveManager, DeliveryManifestOffer, ManifestAdmissionOutcome,
};
use crate::contracts::{ContractManager, TargetMappingTerms};
use crate::domain::{
    ArchiveEntryId, CollisionPolicy, ContentDigest, ContractId, ContractState, CoreError,
    DeliveryId, DeviceId, ErrorCode, MappingId, PublicationState, RefreshItemState,
    RefreshRequestId, RefreshRequestStatus,
};
use crate::persistence::{ArchiveEntryRecord, FileTypeMappingRecord, TargetStagingRecord};
use crate::routing::{
    allocate_timestamp_collision_path, evaluate_routing, resolve_routing_timestamp_utc,
    RoutingContext, RoutingDecision, RoutingInput,
};
use chrono::Utc;

enum RefreshAuthorization {
    NotRefresh,
    AlreadyCommitted {
        archive_entry_id: ArchiveEntryId,
        routed_relative_path: String,
    },
    Authorized {
        refresh_request_id: RefreshRequestId,
        replaces_archive_entry_id: ArchiveEntryId,
    },
}

impl ArchiveManager {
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

    async fn authorize_refresh_offer(
        &self,
        offer: &DeliveryManifestOffer,
    ) -> Result<RefreshAuthorization, CoreError> {
        match (&offer.refresh_request_id, &offer.replaces_archive_entry_id) {
            (None, None) => Ok(RefreshAuthorization::NotRefresh),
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
                    if let Some(existing_entry) = self.store.get_archive_entry(replaces_id).await? {
                        return Ok(RefreshAuthorization::AlreadyCommitted {
                            archive_entry_id: existing_entry.archive_entry_id,
                            routed_relative_path: existing_entry.routed_relative_path,
                        });
                    }
                }
                Ok(RefreshAuthorization::Authorized {
                    refresh_request_id: rfr_id.clone(),
                    replaces_archive_entry_id: replaces_id.clone(),
                })
            }
            _ => Err(CoreError::new(
                ErrorCode::ValidationError,
                "Refresh offer must specify both refresh_request_id and replaces_archive_entry_id",
            )),
        }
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
        let authorized_refresh = match self.authorize_refresh_offer(offer).await? {
            RefreshAuthorization::NotRefresh => None,
            RefreshAuthorization::AlreadyCommitted {
                archive_entry_id,
                routed_relative_path,
            } => {
                return Ok(ManifestAdmissionOutcome::AlreadyCommitted {
                    archive_entry_id,
                    routed_relative_path,
                });
            }
            RefreshAuthorization::Authorized {
                refresh_request_id,
                replaces_archive_entry_id,
            } => Some((refresh_request_id, replaces_archive_entry_id)),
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
                // `commit_revocation_gate` inside `finalize_and_publish_delivery_inner`.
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

    pub(super) async fn validate_active_contract_and_mapping(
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
}
