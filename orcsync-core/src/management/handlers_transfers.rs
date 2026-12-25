use super::{
    ContractRefreshStatusSummary, CoreEventPayload, ManagementRequest, ManagementResponse,
    OrcsyncAgent,
};
use crate::contracts::ContractManager;
use crate::domain::{
    ArchiveEntryId, ContractId, ContractState, CoreError, ErrorCode, MigrationItemState,
    RefreshItemState, RefreshRequestId, RefreshRequestStatus, SelectionStartMode,
};
use crate::persistence::{ContractRefreshItemRecord, ContractRefreshRequestRecord};
use crate::platform::CancellationFlag;
use crate::protocol::{PeerRequest, PeerResponse, RefreshItemDescriptor};
use crate::transfer::TransferRunSummary;
use chrono::Utc;
use std::net::SocketAddr;
use std::time::Duration;

impl OrcsyncAgent {
    pub(crate) async fn run_remote_ingestion_internal(
        &self,
        target_addr: &str,
        contract_id: &ContractId,
        revision: u64,
        cancel: &CancellationFlag,
    ) -> Result<(TransferRunSummary, SocketAddr), CoreError> {
        let sock_addr: SocketAddr = if target_addr.trim().is_empty() {
            let stored = self
                .store
                .get_contract_revision(contract_id, revision)
                .await?
                .ok_or_else(|| CoreError::new(ErrorCode::NotFound, "Contract revision not found"))?;
            self.resolve_peer_socket_addr(&stored.target_device_id)
                .await?
        } else {
            target_addr.parse().map_err(|e| {
                CoreError::new(
                    ErrorCode::ValidationError,
                    format!("Invalid target socket address: {e}"),
                )
            })?
        };
        let id = self.identity.read().await.clone();
        let (transfer_cancel, _cancel_guard) = self.register_active_transfer_cancel(cancel);
        let committed_before = self
            .store
            .compute_contract_progress(contract_id, revision)
            .await
            .map(|p| p.committed_count)
            .unwrap_or(0);
        let started_at = std::time::Instant::now();
        let res = self
            .transfer
            .run_remote_mtls_ingestion(
                &self.identity_mgr,
                &id,
                sock_addr,
                contract_id,
                revision,
                &transfer_cancel,
            )
            .await;
        let stored_rev = self
            .store
            .get_contract_revision(contract_id, revision)
            .await
            .ok()
            .flatten();
        let target_peer = stored_rev.as_ref().map(|r| r.target_device_id.clone());
        let mapping_label = stored_rev
            .as_ref()
            .and_then(|r| crate::contracts::ContractManager::parse_stored_document(r).ok())
            .and_then(|d| d.source_mappings.into_iter().next().map(|m| m.label));
        let err_dedup = format!("transfer_err:{}:outgoing", contract_id.as_str());
        match res {
            Ok(summary) => {
                let _ = self.store.resolve_sync_feed_by_dedup_key(&err_dedup).await;
                let newly_committed = summary
                    .deliveries_committed
                    .saturating_sub(committed_before);
                if newly_committed > 0 || summary.bytes_sent_in_session > 0 {
                    let elapsed_ms = started_at.elapsed().as_millis() as u64;
                    let files_sent = newly_committed.max(1);
                    let src_col_id = self
                        .store
                        .list_contract_local_bindings(contract_id)
                        .await
                        .ok()
                        .and_then(|rows| rows.into_iter().find_map(|(_, src, _)| src));
                    let src_path = if let Some(ref cid) = src_col_id {
                        self.local_source_paths.read().await.get(cid).cloned()
                    } else {
                        None
                    };
                    let folder_name = src_path
                        .as_deref()
                        .and_then(super::location::folder_name_from_location)
                        .or_else(|| mapping_label.clone());
                    let mut payload = serde_json::json!({
                        "files_count": files_sent,
                        "total_bytes": summary.bytes_sent_in_session,
                        "duration_ms": elapsed_ms,
                    });
                    if let Some(ref fname) = folder_name {
                        payload["folder_name"] = serde_json::Value::String(fname.clone());
                    }
                    let _ = self
                        .store
                        .record_sync_feed_event(&crate::persistence::NewSyncFeedEvent {
                            event_kind: "transfer_batch_sent".to_string(),
                            direction: crate::domain::SyncFeedDirection::Outgoing,
                            severity: crate::domain::SyncFeedSeverity::Success,
                            action_state: crate::domain::SyncFeedActionState::None,
                            dedup_key: None,
                            peer_device_id: target_peer,
                            contract_id: Some(contract_id.clone()),
                            mapping_label: mapping_label.clone(),
                            title: format!(
                                "Sent {} {}",
                                files_sent,
                                if files_sent == 1 { "file" } else { "files" }
                            ),
                            detail: None,
                            payload_json: payload.to_string(),
                        })
                        .await;
                    let open_count = self
                        .store
                        .count_open_sync_feed_attention()
                        .await
                        .unwrap_or(0);
                    self.emit_typed_event(
                        "feed",
                        "sync_feed_updated",
                        CoreEventPayload::SyncFeedUpdated {
                            latest_seq: None,
                            open_attention_count: open_count,
                        },
                    );
                }
                self.emit_event("transfer", "remote_ingestion_completed");
                Ok((summary, sock_addr))
            }
            Err(err) => {
                if err.code != ErrorCode::Cancelled {
                    let _ = self
                        .store
                        .record_sync_feed_event(&crate::persistence::NewSyncFeedEvent {
                            event_kind: "transfer_error".to_string(),
                            direction: crate::domain::SyncFeedDirection::Outgoing,
                            severity: crate::domain::SyncFeedSeverity::Error,
                            action_state: crate::domain::SyncFeedActionState::Open,
                            dedup_key: Some(err_dedup),
                            peer_device_id: target_peer,
                            contract_id: Some(contract_id.clone()),
                            mapping_label,
                            title: "Failed to send files".to_string(),
                            detail: Some(err.message.clone()),
                            payload_json: serde_json::json!({
                                "error_code": format!("{:?}", err.code),
                                "retryable": err.is_retryable(),
                            })
                            .to_string(),
                        })
                        .await;
                    let open_count = self
                        .store
                        .count_open_sync_feed_attention()
                        .await
                        .unwrap_or(0);
                    self.emit_typed_event(
                        "feed",
                        "sync_feed_updated",
                        CoreEventPayload::SyncFeedUpdated {
                            latest_seq: None,
                            open_attention_count: open_count,
                        },
                    );
                }
                Err(err)
            }
        }
    }

    pub(super) async fn dispatch_transfers(
        &self,
        req: ManagementRequest,
        cancel: &CancellationFlag,
    ) -> Result<ManagementResponse, CoreError> {
        match req {
            ManagementRequest::GetActiveTransfers => {
                let items = self.active_transfers.list_snapshots();
                Ok(ManagementResponse::ActiveTransfers { items })
            }
            ManagementRequest::CancelActiveTransfers => {
                let cancelled_count = self.cancel_active_transfers();
                if cancelled_count > 0 {
                    self.record_runtime_log(
                        "INFO",
                        "transfer",
                        format!("Cancelled {cancelled_count} active transfer(s)"),
                    );
                    self.emit_event("transfer", "active_transfers_cancelled");
                }
                Ok(ManagementResponse::ActiveTransfersCancelled { cancelled_count })
            }
            ManagementRequest::RunScanAndCapture {
                collection_id,
                options,
            } => {
                let adapter = self
                    .source_adapters
                    .read()
                    .await
                    .get(&collection_id)
                    .cloned()
                    .ok_or_else(|| {
                        CoreError::new(
                            ErrorCode::NotFound,
                            format!("Source collection {collection_id} has no registered adapter"),
                        )
                    })?;
                let summary = self
                    .observation
                    .run_scan_and_capture(&collection_id, adapter.as_ref(), &options, cancel)
                    .await?;
                self.emit_event("observation", "scan_completed");
                Ok(ManagementResponse::ScanCompleted(summary))
            }
            ManagementRequest::RunLocalIngestion {
                contract_id,
                revision,
            } => {
                let min_free = self.schedule_policy.read().await.min_archive_free_bytes;
                let (transfer_cancel, _cancel_guard) =
                    self.register_active_transfer_cancel(cancel);
                let summary = self
                    .transfer
                    .run_local_ingestion(
                        &contract_id,
                        revision,
                        &self.archive,
                        min_free,
                        &transfer_cancel,
                    )
                    .await?;
                self.emit_event("transfer", "local_ingestion_completed");
                Ok(ManagementResponse::TransferCompleted(summary))
            }
            ManagementRequest::RunRemoteIngestion {
                target_addr,
                contract_id,
                revision,
            } => {
                let (summary, _sock_addr) = self
                    .run_remote_ingestion_internal(&target_addr, &contract_id, revision, cancel)
                    .await?;
                Ok(ManagementResponse::TransferCompleted(summary))
            }
            ManagementRequest::GetContractProgress {
                contract_id,
                revision,
            } => {
                let prog = self
                    .store
                    .compute_contract_progress(&contract_id, revision)
                    .await?;
                Ok(ManagementResponse::ContractProgress(prog))
            }
            ManagementRequest::ListDeliveries {
                contract_id,
                revision,
            } => {
                let items = self
                    .store
                    .list_deliveries_for_contract(&contract_id, revision)
                    .await?;
                Ok(ManagementResponse::Deliveries { items })
            }
            ManagementRequest::RequestContractRefresh {
                contract_id,
                archive_entry_ids,
            } => {
                let local_id = self.identity.read().await.clone();
                let stored = self
                    .store
                    .get_latest_contract_revision(&contract_id)
                    .await?
                    .ok_or_else(|| {
                        CoreError::new(ErrorCode::NotFound, format!("Contract {contract_id} not found"))
                    })?;
                if stored.target_device_id != local_id.metadata.device_id {
                    return Err(CoreError::new(
                        ErrorCode::ValidationError,
                        "Only the receiving device can request a contract refresh",
                    ));
                }
                if stored.state != ContractState::Active {
                    return Err(CoreError::new(
                        ErrorCode::ContractMismatch,
                        "Refresh is only available for active syncs",
                    ));
                }
                let doc = ContractManager::parse_stored_document(&stored)?;
                // Strict receiver-core gating on SelectionStartMode::IncludeExisting (ADR-0002 D5.1 / E14)
                let all_include_existing = !doc.source_mappings.is_empty()
                    && doc
                        .source_mappings
                        .iter()
                        .all(|m| m.selection_start_mode == SelectionStartMode::IncludeExisting);
                if !all_include_existing {
                    return Err(CoreError::new(
                        ErrorCode::UnsupportedCapability,
                        "Refresh isn't available for 'New files only' syncs",
                    ));
                }

                // Collect missing archive entries from either explicit IDs or latest migration job
                let target_entry_ids: Vec<ArchiveEntryId> = if let Some(explicit) = archive_entry_ids {
                    explicit
                } else {
                    let latest_job = self
                        .store
                        .get_latest_migration_job_for_contract(&contract_id)
                        .await?;
                    match latest_job {
                        Some(job) => self
                            .store
                            .list_migration_items(&job.job_id)
                            .await?
                            .into_iter()
                            .filter(|i| i.state == MigrationItemState::SkippedMissing)
                            .map(|i| i.archive_entry_id)
                            .collect(),
                        None => Vec::new(),
                    }
                };

                if target_entry_ids.is_empty() {
                    return Err(CoreError::new(
                        ErrorCode::ValidationError,
                        "No missing saved files found to refresh",
                    ));
                }

                let now = Utc::now();
                let refresh_request_id = RefreshRequestId::generate();
                let mut refresh_items = Vec::new();
                let mut descriptors = Vec::new();
                for aid in target_entry_ids {
                    if let Some(entry) = self.store.get_archive_entry(&aid).await? {
                        if entry.contract_id != contract_id {
                            continue;
                        }
                        refresh_items.push(ContractRefreshItemRecord {
                            refresh_request_id: refresh_request_id.clone(),
                            archive_entry_id: entry.archive_entry_id.clone(),
                            original_delivery_id: entry.delivery_id.clone(),
                            mapping_id: entry.mapping_id.clone(),
                            expected_content_digest: entry.content_digest.clone(),
                            expected_byte_len: entry.byte_len,
                            refresh_delivery_id: None,
                            state: RefreshItemState::Pending,
                            error_message: None,
                            updated_at: now,
                        });
                        descriptors.push(RefreshItemDescriptor {
                            original_delivery_id: entry.delivery_id,
                            mapping_id: entry.mapping_id,
                            archive_entry_id: entry.archive_entry_id,
                            expected_content_digest: entry.content_digest,
                            expected_byte_len: entry.byte_len,
                        });
                    }
                }

                if refresh_items.is_empty() {
                    return Err(CoreError::new(
                        ErrorCode::ValidationError,
                        "No matching saved-file records found to refresh",
                    ));
                }

                let mut req_rec = ContractRefreshRequestRecord {
                    refresh_request_id: refresh_request_id.clone(),
                    contract_id: contract_id.clone(),
                    contract_revision: stored.revision,
                    peer_device_id: stored.source_device_id.clone(),
                    direction: "receiver_requested".to_string(),
                    status: RefreshRequestStatus::QueuedForPeer,
                    total_requested: refresh_items.len() as u64,
                    available_on_sender: 0,
                    refreshed_count: 0,
                    unavailable_on_sender: 0,
                    modified_on_sender: 0,
                    last_error: None,
                    created_at: now,
                    updated_at: now,
                    completed_at: None,
                };
                self.store
                    .create_refresh_request_with_items(&req_rec, &refresh_items)
                    .await?;

                // Best-effort immediate mTLS contact with sender; if sender is offline/sleeping
                // (e.g. Android), keep `queued_for_peer` for automatic pickup on ReconcileContracts (E16).
                if let Ok(sender_addr) = self
                    .resolve_peer_socket_addr(&stored.source_device_id)
                    .await
                {
                    let wire_req = PeerRequest::RequestContractRefresh {
                        refresh_request_id: refresh_request_id.clone(),
                        contract_id: contract_id.clone(),
                        contract_revision: stored.revision,
                        contract_digest: stored.document_digest.clone(),
                        missing_items: descriptors,
                    };
                    match self
                        .transfer
                        .send_peer_request_with_timeout(
                            &self.identity_mgr,
                            &local_id,
                            &stored.source_device_id,
                            sender_addr,
                            &wire_req,
                            Duration::from_secs(5),
                        )
                        .await
                    {
                        Ok(PeerResponse::RefreshPlanReport {
                            available_count,
                            unavailable_on_sender_count,
                            modified_on_sender_count,
                            items: plan_items,
                            ..
                        }) => {
                            for pi in &plan_items {
                                let st = match pi.status.as_str() {
                                    "available" => RefreshItemState::Available,
                                    "missing_on_sender" => RefreshItemState::MissingOnSender,
                                    "modified_on_sender" => RefreshItemState::ModifiedOnSender,
                                    _ => RefreshItemState::Failed,
                                };
                                let _ = self
                                    .store
                                    .update_refresh_item(
                                        &refresh_request_id,
                                        &pi.archive_entry_id,
                                        st,
                                        None,
                                        pi.detail.as_deref(),
                                    )
                                    .await;
                            }
                            req_rec.available_on_sender = available_count;
                            req_rec.unavailable_on_sender = unavailable_on_sender_count;
                            req_rec.modified_on_sender = modified_on_sender_count;
                            req_rec.updated_at = Utc::now();
                            if available_count > 0 {
                                req_rec.status = RefreshRequestStatus::InProgress;
                            } else {
                                req_rec.status = RefreshRequestStatus::CompletedPartial;
                                req_rec.completed_at = Some(Utc::now());
                            }
                            self.store.update_refresh_request(&req_rec).await?;
                        }
                        Ok(PeerResponse::Error { error }) => {
                            req_rec.status = RefreshRequestStatus::Rejected;
                            req_rec.last_error = Some(error.message.clone());
                            req_rec.updated_at = Utc::now();
                            req_rec.completed_at = Some(Utc::now());
                            self.store.update_refresh_request(&req_rec).await?;
                            return Err(error);
                        }
                        Ok(_) => {}
                        Err(_) => {
                            // Sender temporarily unreachable: keep `queued_for_peer` for reconnect pickup!
                        }
                    }
                }

                let final_req = self
                    .store
                    .get_refresh_request(&refresh_request_id)
                    .await?;
                let final_items = self.store.list_refresh_items(&refresh_request_id).await?;
                self.emit_event("refresh", "contract_refresh_requested");
                Ok(ManagementResponse::RefreshStatus(
                    ContractRefreshStatusSummary {
                        contract_id,
                        refresh_eligible: true,
                        request: final_req,
                        items: final_items,
                    },
                ))
            }
            ManagementRequest::GetContractRefreshStatus { contract_id } => {
                let stored = self
                    .store
                    .get_latest_contract_revision(&contract_id)
                    .await?;
                let refresh_eligible = stored
                    .as_ref()
                    .filter(|s| s.state == ContractState::Active)
                    .and_then(|s| ContractManager::parse_stored_document(s).ok())
                    .map(|doc| {
                        !doc.source_mappings.is_empty()
                            && doc
                                .source_mappings
                                .iter()
                                .all(|m| m.selection_start_mode == SelectionStartMode::IncludeExisting)
                    })
                    .unwrap_or(false);
                let request = self
                    .store
                    .get_latest_refresh_request_for_contract(&contract_id)
                    .await?;
                let items = match request {
                    Some(ref r) => self.store.list_refresh_items(&r.refresh_request_id).await?,
                    None => Vec::new(),
                };
                Ok(ManagementResponse::RefreshStatus(
                    ContractRefreshStatusSummary {
                        contract_id,
                        refresh_eligible,
                        request,
                        items,
                    },
                ))
            }
            _ => unreachable!("non-transfer request routed to dispatch_transfers"),
        }
    }
}
