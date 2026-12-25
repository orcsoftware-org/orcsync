//! Management command handlers for core-owned sync scheduling, network state notifications,
//! and peer reachability inspection (ADR-0008 Phase 3).

use super::location::{OverlapKind, normalize_location_key, roots_overlap};
use super::{ManagementRequest, ManagementResponse, OrcsyncAgent};
use crate::contracts::ContractManager;
use crate::domain::{CollectionId, ContractId, ContractState, CoreError, ErrorCode};
use crate::platform::CancellationFlag;
use crate::scheduler::{SchedulerWakeEvent, SyncRunRequest};
use std::collections::BTreeSet;
use tokio::sync::oneshot;

pub(super) const SETTING_KEY_SCHEDULER_CONFIG: &str = "scheduler_config";

impl OrcsyncAgent {
    pub(super) async fn dispatch_scheduler(
        &self,
        req: ManagementRequest,
        cancel: &CancellationFlag,
    ) -> Result<ManagementResponse, CoreError> {
        match req {
            ManagementRequest::GetSchedulerStatus => {
                let state = self.scheduler_state();
                Ok(ManagementResponse::SchedulerStatus {
                    config: state.config(),
                    summary: state.status_summary(),
                    peer_reachability: state.reachability().list_snapshots(),
                })
            }
            ManagementRequest::UpdateSchedulerConfig { mut config } => {
                // Clamp intervals to sensible safe bounds.
                config.full_reconcile_interval_secs =
                    config.full_reconcile_interval_secs.clamp(1, 86_400);
                config.watcher_debounce_ms = config.watcher_debounce_ms.clamp(200, 30_000);
                self.store
                    .set_node_setting(SETTING_KEY_SCHEDULER_CONFIG, &config)
                    .await?;
                let state = self.scheduler_state();
                state.set_config(config.clone());
                let woke = state.notify_wake(SchedulerWakeEvent::ConfigUpdated);
                if !woke {
                    state.emit_idle_power_requirement();
                    state.emit_scheduler_status();
                }
                Ok(ManagementResponse::SchedulerStatus {
                    config,
                    summary: state.status_summary(),
                    peer_reachability: state.reachability().list_snapshots(),
                })
            }
            ManagementRequest::TriggerSyncNow {
                contract_id,
                revision,
                await_completion,
            } => {
                let stored = self
                    .store
                    .get_contract_revision(&contract_id, revision)
                    .await?
                    .ok_or_else(|| {
                        CoreError::new(
                            ErrorCode::NotFound,
                            format!("Contract {contract_id} revision {revision} not found"),
                        )
                    })?;
                if stored.state != ContractState::Active {
                    return Err(CoreError::new(
                        ErrorCode::ContractMismatch,
                        format!(
                            "Contract {contract_id} is not active (state={})",
                            stored.state.as_str()
                        ),
                    ));
                }

                let state = self.scheduler_state();
                let already_running = state.runner().is_contract_syncing(&contract_id, revision);
                if already_running {
                    if await_completion {
                        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(30);
                        while state.runner().is_contract_syncing(&contract_id, revision)
                            && !cancel.is_cancelled()
                            && tokio::time::Instant::now() < deadline
                        {
                            tokio::select! {
                                _ = cancel.cancelled() => break,
                                _ = tokio::time::sleep(std::time::Duration::from_millis(50)) => {}
                            }
                        }
                    }
                    return Ok(ManagementResponse::SyncTriggered {
                        contract_id,
                        revision,
                        already_running: true,
                    });
                }

                state
                    .reachability()
                    .reset_peer_backoff(&stored.target_device_id);
                state.runner().mark_contract_dirty(&contract_id, revision);

                if await_completion {
                    let (tx, rx) = oneshot::channel();
                    let woke = state.notify_wake(SchedulerWakeEvent::TriggerSyncNow {
                        contract_id: contract_id.clone(),
                        revision,
                        respond: Some(tx),
                    });
                    if woke {
                        match rx.await {
                            Ok(Ok(_)) => {}
                            Ok(Err(err)) => return Err(err),
                            Err(_) => {}
                        }
                    } else if let Some(ag) = self.self_arc() {
                        state
                            .runner()
                            .run_contract_sync(
                                &ag,
                                SyncRunRequest {
                                    contract_id: contract_id.clone(),
                                    revision,
                                    is_background_auto_sync: false,
                                    dirty_paths: None,
                                },
                                cancel,
                            )
                            .await?;
                    }
                } else {
                    let woke = state.notify_wake(SchedulerWakeEvent::TriggerSyncNow {
                        contract_id: contract_id.clone(),
                        revision,
                        respond: None,
                    });
                    if !woke {
                        if let Some(ag) = self.self_arc() {
                            let cid = contract_id.clone();
                            let c = cancel.clone();
                            tokio::spawn(async move {
                                let _ = ag
                                    .scheduler_state()
                                    .runner()
                                    .run_contract_sync(
                                        &ag,
                                        SyncRunRequest {
                                            contract_id: cid,
                                            revision,
                                            is_background_auto_sync: false,
                                            dirty_paths: None,
                                        },
                                        &c,
                                    )
                                    .await;
                            });
                        }
                    }
                }

                Ok(ManagementResponse::SyncTriggered {
                    contract_id,
                    revision,
                    already_running: false,
                })
            }
            ManagementRequest::TriggerSyncAll => {
                let local_id = self.current_identity().await.metadata.device_id;
                let active = self.store.list_all_active_contracts().await?;
                let contract_ids: Vec<ContractId> = active
                    .iter()
                    .filter(|c| c.source_device_id == local_id)
                    .map(|c| c.contract_id.clone())
                    .collect();

                let state = self.scheduler_state();
                state.reachability().reset_all_backoffs();
                state.runner().mark_all_dirty();
                let woke = state.notify_wake(SchedulerWakeEvent::TriggerSyncAll);
                if !woke && !contract_ids.is_empty() {
                    if let Some(ag) = self.self_arc() {
                        let c = cancel.clone();
                        let outgoing: Vec<(ContractId, u64)> = active
                            .into_iter()
                            .filter(|ct| ct.source_device_id == local_id)
                            .map(|ct| (ct.contract_id, ct.revision))
                            .collect();
                        tokio::spawn(async move {
                            for (cid, rev) in outgoing {
                                if c.is_cancelled() {
                                    break;
                                }
                                let _ = ag
                                    .scheduler_state()
                                    .runner()
                                    .run_contract_sync(
                                        &ag,
                                        SyncRunRequest {
                                            contract_id: cid,
                                            revision: rev,
                                            is_background_auto_sync: false,
                                            dirty_paths: None,
                                        },
                                        &c,
                                    )
                                    .await;
                            }
                        });
                    }
                }

                Ok(ManagementResponse::SyncAllTriggered { contract_ids })
            }
            ManagementRequest::NotifyNetworkState { online, transport } => {
                let state = self.scheduler_state();
                let woke =
                    state.notify_wake(SchedulerWakeEvent::NetworkStateChanged { online, transport });
                if !woke {
                    state.apply_network_state_immediate(self, online, transport);
                }
                Ok(ManagementResponse::SchedulerAcknowledged)
            }
            ManagementRequest::SetAppForeground { foreground } => {
                let state = self.scheduler_state();
                let woke = state.notify_wake(SchedulerWakeEvent::AppForegroundChanged { foreground });
                if !woke {
                    state.apply_app_foreground_immediate(foreground);
                }
                Ok(ManagementResponse::SchedulerAcknowledged)
            }
            ManagementRequest::NotifySourceHint {
                collection_id,
                tree_uri,
            } => {
                let mut matched_collections = BTreeSet::<CollectionId>::new();
                if let Some(cid) = collection_id {
                    matched_collections.insert(cid);
                }
                let raw_uri = tree_uri.as_deref().map(str::trim).unwrap_or("");
                if !raw_uri.is_empty() && raw_uri != "media_store" {
                    let target_key = normalize_location_key(raw_uri);
                    let paths = self.local_source_paths.read().await;
                    for (cid, stored_path) in paths.iter() {
                        let stored_key = normalize_location_key(stored_path);
                        if stored_key == target_key
                            || roots_overlap(stored_path, raw_uri) != OverlapKind::None
                        {
                            matched_collections.insert(cid.clone());
                        }
                    }
                }
                // Broad Android MediaStore hint (or empty hint): wake all active outgoing source collections.
                if matched_collections.is_empty()
                    && (raw_uri.is_empty() || raw_uri == "media_store")
                {
                    let local_id = self.current_identity().await.metadata.device_id;
                    let active = self.store.list_all_active_contracts().await?;
                    for rev in active {
                        if rev.source_device_id != local_id {
                            continue;
                        }
                        let Ok(doc) = ContractManager::parse_stored_document(&rev) else {
                            continue;
                        };
                        for mapping in &doc.source_mappings {
                            if let Ok(Some((Some(cid), _))) = self
                                .store
                                .get_contract_mapping_binding(&rev.contract_id, &mapping.mapping_id)
                                .await
                            {
                                matched_collections.insert(cid);
                            }
                        }
                    }
                }

                let state = self.scheduler_state();
                for cid in matched_collections {
                    self.observation.invalidate_enumeration_cache(&cid).await;
                    state.notify_wake(SchedulerWakeEvent::DirtyCollection {
                        collection_id: cid,
                        dirty_paths: Vec::new(),
                        full_scan: true,
                    });
                }
                Ok(ManagementResponse::SchedulerAcknowledged)
            }
            _ => unreachable!("non-scheduler request routed to dispatch_scheduler"),
        }
    }
}
