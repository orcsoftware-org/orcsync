use crate::domain::{ContractId, CoreError, ErrorCode, SessionId};
use crate::platform::CancellationFlag;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Mutex, Notify};

#[derive(Default)]
struct ContractGateState {
    migrating: bool,
    active_job_cancel: Option<CancellationFlag>,
    active_incoming_sessions: HashMap<SessionId, CancellationFlag>,
    session_drained_notify: Arc<Notify>,
    job_done_notify: Arc<Notify>,
}

/// Coordinates per-contract incoming ingestion sessions against receiver-local migration jobs
/// so migrating one sync never blocks unrelated syncs and never races on routing/staging/publication.
#[derive(Clone, Default)]
pub struct MigrationCoordinator {
    contracts: Arc<Mutex<HashMap<ContractId, ContractGateState>>>,
}

/// RAII guard tracking an active incoming ingestion session for a contract.
pub struct IncomingSessionGuard {
    coordinator: MigrationCoordinator,
    contract_id: ContractId,
    session_id: SessionId,
}

impl Drop for IncomingSessionGuard {
    fn drop(&mut self) {
        let coord = self.coordinator.clone();
        let contract_id = self.contract_id.clone();
        let session_id = self.session_id.clone();
        if let Ok(mut map) = coord.contracts.try_lock() {
            if let Some(st) = map.get_mut(&contract_id) {
                st.active_incoming_sessions.remove(&session_id);
                if st.active_incoming_sessions.is_empty() {
                    st.session_drained_notify.notify_waiters();
                }
            }
        } else {
            tokio::spawn(async move {
                let mut map = coord.contracts.lock().await;
                if let Some(st) = map.get_mut(&contract_id) {
                    st.active_incoming_sessions.remove(&session_id);
                    if st.active_incoming_sessions.is_empty() {
                        st.session_drained_notify.notify_waiters();
                    }
                }
            });
        }
    }
}

/// RAII guard holding the per-contract migration gate.
pub struct MigrationGateGuard {
    coordinator: MigrationCoordinator,
    contract_id: ContractId,
}

impl Drop for MigrationGateGuard {
    fn drop(&mut self) {
        let coord = self.coordinator.clone();
        let contract_id = self.contract_id.clone();
        if let Ok(mut map) = coord.contracts.try_lock() {
            if let Some(st) = map.get_mut(&contract_id) {
                st.migrating = false;
                st.active_job_cancel = None;
                st.job_done_notify.notify_waiters();
            }
        } else {
            tokio::spawn(async move {
                let mut map = coord.contracts.lock().await;
                if let Some(st) = map.get_mut(&contract_id) {
                    st.migrating = false;
                    st.active_job_cancel = None;
                    st.job_done_notify.notify_waiters();
                }
            });
        }
    }
}

impl MigrationCoordinator {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn is_contract_migrating(&self, contract_id: &ContractId) -> bool {
        let map = self.contracts.lock().await;
        map.get(contract_id).is_some_and(|st| st.migrating)
    }

    pub async fn is_any_migrating(&self) -> bool {
        let map = self.contracts.lock().await;
        map.values().any(|st| st.migrating)
    }

    /// Rejects incoming transfer activity for `contract_id` with a retryable `UnavailableSource`
    /// error (ADR-0002 D6) while a destination migration is in progress for that contract.
    pub async fn check_incoming_allowed(&self, contract_id: &ContractId) -> Result<(), CoreError> {
        if self.is_contract_migrating(contract_id).await {
            return Err(CoreError::new(
                ErrorCode::UnavailableSource,
                "Target destination migration in progress; retry shortly",
            ));
        }
        Ok(())
    }

    /// Registers an active incoming ingestion session if the contract is not migrating.
    pub async fn register_incoming_session(
        &self,
        contract_id: ContractId,
        session_id: SessionId,
        session_cancel: CancellationFlag,
    ) -> Result<IncomingSessionGuard, CoreError> {
        let mut map = self.contracts.lock().await;
        let entry = map.entry(contract_id.clone()).or_default();
        if entry.migrating {
            return Err(CoreError::new(
                ErrorCode::UnavailableSource,
                "Target destination migration in progress; retry shortly",
            ));
        }
        entry
            .active_incoming_sessions
            .insert(session_id.clone(), session_cancel);
        Ok(IncomingSessionGuard {
            coordinator: self.clone(),
            contract_id,
            session_id,
        })
    }

    /// Signals any currently running migration job for `contract_id` to stop cleanly.
    pub async fn cancel_running_migration(&self, contract_id: &ContractId) -> bool {
        let map = self.contracts.lock().await;
        if let Some(st) = map.get(contract_id) {
            if let Some(ref flag) = st.active_job_cancel {
                flag.cancel();
                return true;
            }
        }
        false
    }

    /// Signals any currently running migration job for `contract_id` to cancel and waits up to
    /// `timeout` for its in-flight item checkpoint to release the migration gate.
    pub async fn cancel_and_wait_for_idle(&self, contract_id: &ContractId, timeout: Duration) {
        let deadline = tokio::time::Instant::now() + timeout;
        loop {
            let wait_notify = {
                let map = self.contracts.lock().await;
                if let Some(st) = map.get(contract_id) {
                    if st.migrating {
                        if let Some(ref flag) = st.active_job_cancel {
                            flag.cancel();
                        }
                        Some(st.job_done_notify.clone())
                    } else {
                        None
                    }
                } else {
                    None
                }
            };
            let Some(notify) = wait_notify else {
                return;
            };
            let now = tokio::time::Instant::now();
            if now >= deadline {
                return;
            }
            let _ = tokio::time::timeout(deadline.saturating_duration_since(now), notify.notified())
                .await;
        }
    }

    /// Acquires exclusive migration control for `contract_id`:
    /// 1. Cancels and awaits any prior migration job on the same contract (`A -> B -> C`).
    /// 2. Rejects new incoming sessions for this contract.
    /// 3. Waits up to `drain_timeout` for active incoming sessions to finish their current file;
    ///    cancels any remaining active sessions if still busy.
    pub async fn acquire_migration_gate(
        &self,
        contract_id: &ContractId,
        job_cancel: CancellationFlag,
        drain_timeout: Duration,
    ) -> MigrationGateGuard {
        // 1. Wait for any existing migration job on THIS contract to exit after cancelling it.
        loop {
            let wait_notify = {
                let mut map = self.contracts.lock().await;
                let st = map.entry(contract_id.clone()).or_default();
                if !st.migrating {
                    st.migrating = true;
                    st.active_job_cancel = Some(job_cancel.clone());
                    None
                } else {
                    if let Some(ref prev_cancel) = st.active_job_cancel {
                        prev_cancel.cancel();
                    }
                    Some(st.job_done_notify.clone())
                }
            };
            match wait_notify {
                None => break,
                Some(notify) => {
                    let _ = tokio::time::timeout(Duration::from_secs(10), notify.notified()).await;
                }
            }
        }

        // 2. Drain active incoming sessions on THIS contract (up to `drain_timeout`).
        let deadline = tokio::time::Instant::now() + drain_timeout;
        loop {
            let drain_notify = {
                let map = self.contracts.lock().await;
                let st = map.get(contract_id);
                if st.is_none_or(|s| s.active_incoming_sessions.is_empty()) {
                    None
                } else {
                    st.map(|s| s.session_drained_notify.clone())
                }
            };
            let Some(notify) = drain_notify else {
                break;
            };
            let now = tokio::time::Instant::now();
            if now >= deadline {
                // Cancel any remaining active sessions on this contract and wait briefly.
                let flags: Vec<CancellationFlag> = {
                    let map = self.contracts.lock().await;
                    map.get(contract_id)
                        .map(|s| s.active_incoming_sessions.values().cloned().collect())
                        .unwrap_or_default()
                };
                for f in flags {
                    f.cancel();
                }
                let _ = tokio::time::timeout(Duration::from_millis(500), notify.notified()).await;
                break;
            }
            let remaining = deadline.saturating_duration_since(now);
            let _ = tokio::time::timeout(remaining, notify.notified()).await;
        }

        MigrationGateGuard {
            coordinator: self.clone(),
            contract_id: contract_id.clone(),
        }
    }
}
