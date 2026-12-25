//! Core-owned batched sync runner with single-flight locking, zero-work short-circuiting,
//! and RAII `PowerRequirementChanged` drop guards (ADR-0008 Phase 3).

use crate::contracts::ContractManager;
use crate::discovery::{is_wifi_direct_ipv4, ORCSYNC_DISCOVERY_PORT};
use crate::domain::{
    CollectionId, ContractId, ContractState, CoreError, DeviceId, ErrorCode,
    PeerReachabilityState, RenameHandlingPolicy, ScanOutcome, SyncRunPhase,
};
use crate::management::{CoreEventPayload, OrcsyncAgent};
use crate::observation::ScanAndCaptureOptions;
use crate::platform::CancellationFlag;
use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

const BATCH_1_MAX_ENTRIES: u64 = 5;
const BATCH_1_MAX_BYTES: u64 = 16 * 1024 * 1024;
const BATCH_N_MAX_ENTRIES: u64 = 50;
const BATCH_N_MAX_BYTES: u64 = 256 * 1024 * 1024;
const MAX_BATCHES_PER_RUN: usize = 500;
const DEFAULT_MAX_SPOOL_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// Summary of a completed batched contract sync execution.
#[derive(Debug, Clone, Default)]
pub struct SyncRunResult {
    pub scanned_files: u64,
    pub newly_captured: u64,
    pub deliveries_committed: u64,
    pub bytes_sent: u64,
    pub performed_remote_transfer: bool,
}

/// Parameters for a single contract sync run.
#[derive(Debug, Clone)]
pub struct SyncRunRequest {
    pub contract_id: ContractId,
    pub revision: u64,
    pub is_background_auto_sync: bool,
    /// Optional targeted dirty paths supplied by OS filesystem watchers (Phase 4).
    pub dirty_paths: Option<Vec<String>>,
}

struct ContractSingleFlightGuard {
    in_flight: Arc<StdMutex<HashSet<(ContractId, u64)>>>,
    key: (ContractId, u64),
}

impl Drop for ContractSingleFlightGuard {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.in_flight.lock() {
            guard.remove(&self.key);
        }
    }
}

struct HighPowerGuard {
    agent: Arc<OrcsyncAgent>,
    counter: Arc<AtomicUsize>,
}

impl HighPowerGuard {
    fn acquire(agent: Arc<OrcsyncAgent>, counter: Arc<AtomicUsize>, status_text: String) -> Self {
        let prev = counter.fetch_add(1, Ordering::SeqCst);
        if prev == 0 {
            agent.event_hub().emit(
                "power",
                "power_requirement_high",
                CoreEventPayload::PowerRequirementChanged {
                    keep_alive: true,
                    high_power: true,
                    status_text,
                },
            );
        }
        Self { agent, counter }
    }
}

impl Drop for HighPowerGuard {
    fn drop(&mut self) {
        let prev = self.counter.fetch_sub(1, Ordering::SeqCst);
        if prev == 1 {
            self.agent.scheduler_state().emit_idle_power_requirement();
        }
    }
}

/// Manages single-flight contract sync execution and clean-contract caches.
pub struct SyncRunner {
    in_flight: Arc<StdMutex<HashSet<(ContractId, u64)>>>,
    synced_clean: Arc<StdMutex<HashSet<(ContractId, u64)>>>,
    active_high_power: Arc<AtomicUsize>,
}

impl SyncRunner {
    pub fn new() -> Self {
        Self {
            in_flight: Arc::new(StdMutex::new(HashSet::new())),
            synced_clean: Arc::new(StdMutex::new(HashSet::new())),
            active_high_power: Arc::new(AtomicUsize::new(0)),
        }
    }

    pub fn is_contract_syncing(&self, contract_id: &ContractId, revision: u64) -> bool {
        self.in_flight
            .lock()
            .map(|g| g.contains(&(contract_id.clone(), revision)))
            .unwrap_or(false)
    }

    pub fn active_sync_count(&self) -> usize {
        self.in_flight.lock().map(|g| g.len()).unwrap_or(0)
    }

    pub fn is_high_power_active(&self) -> bool {
        self.active_high_power.load(Ordering::SeqCst) > 0
    }

    pub fn mark_contract_dirty(&self, contract_id: &ContractId, revision: u64) {
        if let Ok(mut g) = self.synced_clean.lock() {
            g.remove(&(contract_id.clone(), revision));
        }
    }

    pub fn mark_all_dirty(&self) {
        if let Ok(mut g) = self.synced_clean.lock() {
            g.clear();
        }
    }

    /// Attempts to acquire the single-flight slot for `(contract_id, revision)`.
    /// Returns `None` if a sync for this exact contract revision is already running.
    fn try_acquire_single_flight(
        &self,
        contract_id: &ContractId,
        revision: u64,
    ) -> Option<ContractSingleFlightGuard> {
        let key = (contract_id.clone(), revision);
        let mut guard = self.in_flight.lock().unwrap_or_else(|e| e.into_inner());
        if !guard.insert(key.clone()) {
            return None;
        }
        Some(ContractSingleFlightGuard {
            in_flight: Arc::clone(&self.in_flight),
            key,
        })
    }

    /// Executes the full batched scan -> zero-work check -> mTLS upload pipeline for a single
    /// active outgoing contract. Emits typed `ContractSyncStateChanged` and `PowerRequirementChanged`
    /// events directly on `agent.event_hub()`.
    pub async fn run_contract_sync(
        &self,
        agent: &Arc<OrcsyncAgent>,
        req: SyncRunRequest,
        cancel: &CancellationFlag,
    ) -> Result<Option<SyncRunResult>, CoreError> {
        let Some(_flight_guard) = self.try_acquire_single_flight(&req.contract_id, req.revision)
        else {
            return Ok(None);
        };
        agent.scheduler_state().emit_scheduler_status();

        let result = self.run_contract_sync_inner(agent, &req, cancel).await;

        match &result {
            Ok(summary) => {
                let status_text = if summary.bytes_sent > 0 || summary.newly_captured > 0 {
                    format!("Synced ({} files backed up)", summary.deliveries_committed)
                } else {
                    "Up to date".to_string()
                };
                agent.event_hub().emit(
                    "sync",
                    "contract_sync_completed",
                    CoreEventPayload::ContractSyncStateChanged {
                        contract_id: req.contract_id.clone(),
                        revision: req.revision,
                        phase: SyncRunPhase::Completed,
                        status_text,
                        error: None,
                    },
                );
            }
            Err(err) => {
                let phase = if err.code == ErrorCode::Cancelled {
                    SyncRunPhase::Idle
                } else {
                    SyncRunPhase::Failed
                };
                agent.event_hub().emit(
                    "sync",
                    "contract_sync_failed",
                    CoreEventPayload::ContractSyncStateChanged {
                        contract_id: req.contract_id.clone(),
                        revision: req.revision,
                        phase,
                        status_text: err.message.clone(),
                        error: if err.code == ErrorCode::Cancelled {
                            None
                        } else {
                            Some(err.clone())
                        },
                    },
                );
            }
        }

        drop(_flight_guard);
        agent.scheduler_state().emit_scheduler_status();
        result.map(Some)
    }

    async fn run_contract_sync_inner(
        &self,
        agent: &Arc<OrcsyncAgent>,
        req: &SyncRunRequest,
        cancel: &CancellationFlag,
    ) -> Result<SyncRunResult, CoreError> {
        cancel.check()?;
        let stored = agent
            .store()
            .get_contract_revision(&req.contract_id, req.revision)
            .await?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::NotFound,
                    format!(
                        "Contract {} revision {} not found",
                        req.contract_id, req.revision
                    ),
                )
            })?;

        if stored.state != ContractState::Active {
            return Err(CoreError::new(
                ErrorCode::ContractMismatch,
                format!("Contract {} is not active (state={})", req.contract_id, stored.state.as_str()),
            ));
        }

        let local_id = agent.current_identity().await;
        if stored.source_device_id != local_id.metadata.device_id {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                "Only the sending device can run outgoing contract sync",
            ));
        }

        let doc = ContractManager::parse_stored_document(&stored)?;
        let rename_policy = doc
            .source_mappings
            .first()
            .map(|m| m.rename_policy)
            .unwrap_or(RenameHandlingPolicy::RenameExisting);
        let bindings = agent
            .store()
            .list_contract_local_bindings(&req.contract_id)
            .await?;
        let mut collections_to_scan: Vec<CollectionId> = Vec::new();
        for (_, src_col, _) in bindings {
            if let Some(cid) = src_col {
                if !collections_to_scan.contains(&cid) {
                    collections_to_scan.push(cid);
                }
            }
        }
        if collections_to_scan.is_empty() {
            return Err(CoreError::new(
                ErrorCode::NotFound,
                format!("No local source folder bound for contract {}", req.contract_id),
            ));
        }

        let target_peer_id = stored.target_device_id.clone();
        let target_peer_name = agent
            .store()
            .get_trusted_peer(&target_peer_id)
            .await
            .ok()
            .flatten()
            .map(|p| {
                p.local_alias
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(p.display_name.as_str())
                    .to_string()
            })
            .unwrap_or_else(|| target_peer_id.as_str().to_string());

        let mut total_scanned = 0u64;
        let mut total_captured = 0u64;
        let mut latest_committed = 0u64;
        let mut total_bytes_sent = 0u64;
        let mut performed_remote_transfer = false;
        let contract_key = (req.contract_id.clone(), req.revision);

        for batch_num in 1..=MAX_BATCHES_PER_RUN {
            cancel.check()?;
            let batch_max_entries = if batch_num == 1 {
                BATCH_1_MAX_ENTRIES
            } else {
                BATCH_N_MAX_ENTRIES
            };
            let batch_max_bytes = if batch_num == 1 {
                BATCH_1_MAX_BYTES
            } else {
                BATCH_N_MAX_BYTES
            };

            let scan_status = if batch_num == 1 {
                "Scanning folder for changes…".to_string()
            } else {
                format!(
                    "Scanning batch {batch_num}… ({latest_committed} backed up)"
                )
            };
            agent.event_hub().emit(
                "sync",
                "contract_sync_scanning",
                CoreEventPayload::ContractSyncStateChanged {
                    contract_id: req.contract_id.clone(),
                    revision: req.revision,
                    phase: SyncRunPhase::Scanning,
                    status_text: scan_status,
                    error: None,
                },
            );

            let mut batch_captured = 0u64;
            let mut batch_has_more = false;
            let scan_opts = ScanAndCaptureOptions {
                force_content_verification: false,
                max_spool_bytes: DEFAULT_MAX_SPOOL_BYTES,
                capture_enabled: true,
                rename_policy,
                pause_capture_when_spool_full: true,
                direct_stream_no_spool: true,
                max_capture_entries: Some(batch_max_entries),
                max_capture_bytes: Some(batch_max_bytes),
                reuse_cached_enumeration: batch_num > 1,
            };

            for col_id in &collections_to_scan {
                cancel.check()?;
                let Some(adapter) = agent.source_adapter_for_collection(col_id).await else {
                    return Err(CoreError::new(
                        ErrorCode::NotFound,
                        format!("Source collection {col_id} has no registered adapter"),
                    ));
                };
                let summary = if batch_num == 1 {
                    if let Some(ref dirty_paths) = req.dirty_paths {
                        if !dirty_paths.is_empty() {
                            let targeted = agent
                                .observation_engine()
                                .run_targeted_scan_and_capture(
                                    col_id,
                                    adapter.as_ref(),
                                    dirty_paths,
                                    &scan_opts,
                                    cancel,
                                )
                                .await?;
                            if !targeted.deferred_retry_paths.is_empty() {
                                agent.watcher_manager().schedule_deferred_retry(
                                    col_id.clone(),
                                    targeted.deferred_retry_paths,
                                );
                            } else {
                                agent
                                    .watcher_manager()
                                    .clear_deferred_retries(col_id, dirty_paths);
                            }
                            targeted.summary
                        } else {
                            agent
                                .observation_engine()
                                .run_scan_and_capture(col_id, adapter.as_ref(), &scan_opts, cancel)
                                .await?
                        }
                    } else {
                        agent
                            .observation_engine()
                            .run_scan_and_capture(col_id, adapter.as_ref(), &scan_opts, cancel)
                            .await?
                    }
                } else {
                    agent
                        .observation_engine()
                        .run_scan_and_capture(col_id, adapter.as_ref(), &scan_opts, cancel)
                        .await?
                };
                total_scanned = summary.entries_enumerated;
                batch_captured += summary.versions_captured;
                total_captured += summary.versions_captured;
                if summary.outcome == ScanOutcome::Partial {
                    batch_has_more = true;
                }
            }

            // Zero-work short-circuit: avoid acquiring high_power or opening an mTLS TCP socket
            // when there is genuinely nothing new or pending to send.
            let mut has_pending_work = batch_captured > 0 || batch_has_more;
            if !has_pending_work {
                match agent
                    .store()
                    .compute_contract_progress(&req.contract_id, req.revision)
                    .await
                {
                    Ok(prog) => {
                        latest_committed = prog.committed_count;
                        if prog.pending_count + prog.in_flight_count > 0 {
                            has_pending_work = true;
                        } else if prog.committed_count == 0
                            && !self
                                .synced_clean
                                .lock()
                                .map(|g| g.contains(&contract_key))
                                .unwrap_or(false)
                        {
                            let mut captured_in_cols = 0usize;
                            for col_id in &collections_to_scan {
                                captured_in_cols += agent
                                    .store()
                                    .count_captured_versions_for_collection(col_id)
                                    .await
                                    .unwrap_or(0);
                            }
                            has_pending_work = captured_in_cols > 0;
                        }
                    }
                    Err(_) => {
                        has_pending_work = !req.is_background_auto_sync;
                    }
                }
            }

            if !has_pending_work {
                if let Ok(mut g) = self.synced_clean.lock() {
                    g.insert(contract_key.clone());
                }
                break;
            }

            if let Ok(mut g) = self.synced_clean.lock() {
                g.remove(&contract_key);
            }

            let upload_status = if batch_num == 1 {
                format!("Uploading batch 1 to {target_peer_name}…")
            } else {
                format!(
                    "Uploading batch {batch_num} to {target_peer_name}… ({latest_committed} backed up)"
                )
            };
            agent.event_hub().emit(
                "sync",
                "contract_sync_uploading",
                CoreEventPayload::ContractSyncStateChanged {
                    contract_id: req.contract_id.clone(),
                    revision: req.revision,
                    phase: SyncRunPhase::Uploading,
                    status_text: upload_status.clone(),
                    error: None,
                },
            );

            // Acquire high-power WakeLock/WifiLock ONLY right before mTLS upload;
            // RAII drop guard guarantees release on success, error, or cancellation.
            let _high_power_guard = HighPowerGuard::acquire(
                Arc::clone(agent),
                Arc::clone(&self.active_high_power),
                upload_status,
            );

            let allow_discovery_retry = !req.is_background_auto_sync
                && (agent.scheduler_state().is_app_foreground() || !cfg!(target_os = "android"));
            let (xfer_summary, peer_sock_addr) = self
                .run_remote_ingestion_with_retry(
                    agent,
                    &req.contract_id,
                    req.revision,
                    &target_peer_id,
                    &target_peer_name,
                    allow_discovery_retry,
                    cancel,
                )
                .await?;
            performed_remote_transfer = true;

            let reachability_kind = if is_wifi_direct_ipv4(peer_sock_addr.ip()) {
                PeerReachabilityState::OnlineDirect
            } else {
                PeerReachabilityState::OnlineWifi
            };
            agent.scheduler_state().reachability().record_verified_online(
                &target_peer_id,
                reachability_kind,
                Some(peer_sock_addr.to_string()),
            );

            latest_committed = xfer_summary.deliveries_committed;
            let batch_bytes = xfer_summary.bytes_sent_in_session;
            total_bytes_sent += batch_bytes;

            if !batch_has_more || (batch_captured == 0 && batch_bytes == 0) {
                if batch_captured == 0 && batch_bytes == 0 {
                    if let Ok(mut g) = self.synced_clean.lock() {
                        g.insert(contract_key.clone());
                    }
                }
                break;
            }
        }

        Ok(SyncRunResult {
            scanned_files: total_scanned,
            newly_captured: total_captured,
            deliveries_committed: latest_committed,
            bytes_sent: total_bytes_sent,
            performed_remote_transfer,
        })
    }

    async fn run_remote_ingestion_with_retry(
        &self,
        agent: &Arc<OrcsyncAgent>,
        contract_id: &ContractId,
        revision: u64,
        target_peer_id: &DeviceId,
        target_peer_name: &str,
        allow_discovery_retry: bool,
        cancel: &CancellationFlag,
    ) -> Result<(crate::transfer::TransferRunSummary, std::net::SocketAddr), CoreError> {
        let retry_delays_secs: &[u64] = if allow_discovery_retry {
            &[1, 2, 4]
        } else {
            &[]
        };

        let mut attempt = 0usize;
        loop {
            cancel.check()?;
            match agent
                .run_remote_ingestion_internal("", contract_id, revision, cancel)
                .await
            {
                Ok(res) => return Ok(res),
                Err(err) => {
                    let is_auth = matches!(
                        err.code,
                        ErrorCode::Unauthorized | ErrorCode::Revoked
                    );
                    let is_retryable_net = err.is_retryable()
                        || err.code == ErrorCode::PeerUnavailable
                        || is_transient_network_message(&err.message);

                    if err.code == ErrorCode::Cancelled {
                        return Err(err);
                    }

                    if !is_retryable_net || attempt >= retry_delays_secs.len() {
                        if is_retryable_net || is_auth {
                            agent
                                .scheduler_state()
                                .reachability()
                                .record_failure(target_peer_id, is_auth);
                        }
                        return Err(err);
                    }

                    let wait_secs = retry_delays_secs[attempt];
                    let retry_msg = if attempt == 0 {
                        format!(
                            "Could not reach {target_peer_name} — rediscovering address on Wi-Fi…"
                        )
                    } else {
                        format!(
                            "Connection to {target_peer_name} interrupted — reconnecting in {wait_secs}s ({}/{})…",
                            attempt + 1,
                            retry_delays_secs.len()
                        )
                    };
                    agent.event_hub().emit(
                        "sync",
                        "contract_sync_retrying",
                        CoreEventPayload::ContractSyncStateChanged {
                            contract_id: contract_id.clone(),
                            revision,
                            phase: SyncRunPhase::Retrying,
                            status_text: retry_msg,
                            error: None,
                        },
                    );

                    if attempt == 0 && allow_discovery_retry {
                        let _ = agent
                            .run_lan_discovery_burst_internal(1200, ORCSYNC_DISCOVERY_PORT)
                            .await;
                    } else {
                        tokio::select! {
                            biased;
                            _ = cancel.cancelled() => return Err(CoreError::new(ErrorCode::Cancelled, "Operation cancelled")),
                            _ = tokio::time::sleep(Duration::from_secs(wait_secs)) => {}
                        }
                    }
                    attempt += 1;
                }
            }
        }
    }
}

impl Default for SyncRunner {
    fn default() -> Self {
        Self::new()
    }
}

fn is_transient_network_message(msg: &str) -> bool {
    let lower = msg.to_lowercase();
    lower.contains("broken pipe")
        || lower.contains("connection reset")
        || lower.contains("connection closed")
        || lower.contains("unexpected eof")
        || lower.contains("timed out")
        || lower.contains("connection refused")
}
