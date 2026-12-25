use crate::domain::{ContractId, DeviceId};
use crate::management::{CoreEventPayload, EventHub};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex as StdMutex, RwLock as StdRwLock};
use std::time::{Duration, Instant};

const PROGRESS_EVENT_THROTTLE: Duration = Duration::from_millis(250);

/// Real-time in-memory progress snapshot for an active upload or download batch.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct ActiveTransferSnapshot {
    pub contract_id: ContractId,
    pub contract_revision: u64,
    pub peer_device_id: DeviceId,
    /// `"uploading"` (source sending) or `"downloading"` (target receiving).
    pub direction: String,
    /// `"offering"`, `"transferring"`, or `"finalizing"`.
    pub phase: String,
    pub batch_files_total: u64,
    pub batch_files_done: u64,
    pub batch_bytes_total: u64,
    pub batch_bytes_transferred: u64,
    pub current_file_name: Option<String>,
    pub current_file_bytes_transferred: u64,
    pub current_file_byte_len: u64,
    pub bytes_per_sec: u64,
    pub started_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

struct ActiveTransferEntry {
    snapshot: ActiveTransferSnapshot,
    started_instant: Instant,
}

/// Lightweight shared registry of active in-flight upload and download batches.
#[derive(Default)]
pub struct ActiveTransferTracker {
    entries: StdRwLock<BTreeMap<String, ActiveTransferEntry>>,
    event_hub: Option<Arc<EventHub>>,
    last_progress_emit: StdMutex<Option<Instant>>,
}

impl ActiveTransferTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_event_hub(event_hub: Arc<EventHub>) -> Self {
        Self {
            entries: StdRwLock::new(BTreeMap::new()),
            event_hub: Some(event_hub),
            last_progress_emit: StdMutex::new(None),
        }
    }

    fn emit_progress_snapshot(&self, force: bool) {
        let Some(ref hub) = self.event_hub else {
            return;
        };
        if !force {
            let mut last = self
                .last_progress_emit
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if let Some(prev) = *last {
                if prev.elapsed() < PROGRESS_EVENT_THROTTLE {
                    return;
                }
            }
            *last = Some(Instant::now());
        } else {
            let mut last = self
                .last_progress_emit
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            *last = Some(Instant::now());
        }
        let transfers = self.list_snapshots();
        let _ = hub.emit(
            "transfer",
            "transfer_progress",
            CoreEventPayload::TransferProgress { transfers },
        );
    }

    pub fn begin(
        self: &Arc<Self>,
        direction: &str,
        contract_id: ContractId,
        contract_revision: u64,
        peer_device_id: DeviceId,
        batch_files_total: u64,
        batch_bytes_total: u64,
    ) -> ActiveTransferGuard {
        let key = format!("{direction}:{contract_id}:{contract_revision}");
        let now = Utc::now();
        let entry = ActiveTransferEntry {
            snapshot: ActiveTransferSnapshot {
                contract_id,
                contract_revision,
                peer_device_id,
                direction: direction.to_string(),
                phase: "offering".to_string(),
                batch_files_total,
                batch_files_done: 0,
                batch_bytes_total,
                batch_bytes_transferred: 0,
                current_file_name: None,
                current_file_bytes_transferred: 0,
                current_file_byte_len: 0,
                bytes_per_sec: 0,
                started_at: now,
                updated_at: now,
            },
            started_instant: Instant::now(),
        };
        if let Ok(mut guard) = self.entries.write() {
            guard.insert(key.clone(), entry);
        }
        self.emit_progress_snapshot(true);
        ActiveTransferGuard {
            tracker: Arc::clone(self),
            key,
        }
    }

    pub fn list_snapshots(&self) -> Vec<ActiveTransferSnapshot> {
        let Ok(guard) = self.entries.read() else {
            return Vec::new();
        };
        guard.values().map(|e| e.snapshot.clone()).collect()
    }
}

pub struct ActiveTransferGuard {
    tracker: Arc<ActiveTransferTracker>,
    key: String,
}

impl ActiveTransferGuard {
    pub fn add_batch_totals(&self, add_files: u64, add_bytes: u64) {
        if let Ok(mut guard) = self.tracker.entries.write() {
            if let Some(entry) = guard.get_mut(&self.key) {
                entry.snapshot.batch_files_total =
                    entry.snapshot.batch_files_total.saturating_add(add_files);
                entry.snapshot.batch_bytes_total =
                    entry.snapshot.batch_bytes_total.saturating_add(add_bytes);
                entry.snapshot.updated_at = Utc::now();
            }
        }
    }

    pub fn start_file(&self, file_name: String, file_byte_len: u64, resume_offset: u64) {
        if let Ok(mut guard) = self.tracker.entries.write() {
            if let Some(entry) = guard.get_mut(&self.key) {
                entry.snapshot.phase = "transferring".to_string();
                entry.snapshot.current_file_name = Some(file_name);
                entry.snapshot.current_file_byte_len = file_byte_len;
                entry.snapshot.current_file_bytes_transferred = resume_offset;
                entry.snapshot.updated_at = Utc::now();
            }
        }
        self.tracker.emit_progress_snapshot(true);
    }

    pub fn record_bytes(&self, delta: u64) {
        if delta == 0 {
            return;
        }
        if let Ok(mut guard) = self.tracker.entries.write() {
            if let Some(entry) = guard.get_mut(&self.key) {
                entry.snapshot.batch_bytes_transferred =
                    entry.snapshot.batch_bytes_transferred.saturating_add(delta);
                entry.snapshot.current_file_bytes_transferred = entry
                    .snapshot
                    .current_file_bytes_transferred
                    .saturating_add(delta);
                let elapsed_ms = entry.started_instant.elapsed().as_millis() as u64;
                if elapsed_ms > 0 {
                    entry.snapshot.bytes_per_sec =
                        entry.snapshot.batch_bytes_transferred.saturating_mul(1000) / elapsed_ms;
                }
                entry.snapshot.updated_at = Utc::now();
            }
        }
        self.tracker.emit_progress_snapshot(false);
    }

    pub fn set_phase(&self, phase: &str) {
        if let Ok(mut guard) = self.tracker.entries.write() {
            if let Some(entry) = guard.get_mut(&self.key) {
                entry.snapshot.phase = phase.to_string();
                entry.snapshot.updated_at = Utc::now();
            }
        }
        self.tracker.emit_progress_snapshot(true);
    }

    pub fn finish_file(&self) {
        if let Ok(mut guard) = self.tracker.entries.write() {
            if let Some(entry) = guard.get_mut(&self.key) {
                entry.snapshot.batch_files_done = entry.snapshot.batch_files_done.saturating_add(1);
                entry.snapshot.current_file_bytes_transferred = entry.snapshot.current_file_byte_len;
                let elapsed_ms = entry.started_instant.elapsed().as_millis() as u64;
                if elapsed_ms > 0 {
                    entry.snapshot.bytes_per_sec =
                        entry.snapshot.batch_bytes_transferred.saturating_mul(1000) / elapsed_ms;
                }
                entry.snapshot.updated_at = Utc::now();
            }
        }
        self.tracker.emit_progress_snapshot(true);
    }

    pub fn skip_file(&self, skipped_bytes: u64) {
        if let Ok(mut guard) = self.tracker.entries.write() {
            if let Some(entry) = guard.get_mut(&self.key) {
                entry.snapshot.batch_files_total =
                    entry.snapshot.batch_files_total.saturating_sub(1);
                entry.snapshot.batch_bytes_total =
                    entry.snapshot.batch_bytes_total.saturating_sub(skipped_bytes);
                entry.snapshot.updated_at = Utc::now();
            }
        }
        self.tracker.emit_progress_snapshot(true);
    }
}

impl Drop for ActiveTransferGuard {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.tracker.entries.write() {
            guard.remove(&self.key);
        }
        self.tracker.emit_progress_snapshot(true);
    }
}

pub(super) fn short_file_name(rel_path: &str) -> String {
    rel_path
        .rsplit('/')
        .next()
        .unwrap_or(rel_path)
        .to_string()
}
