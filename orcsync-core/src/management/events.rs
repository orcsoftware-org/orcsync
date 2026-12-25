//! Typed core event payloads and bounded replay `EventHub` (ADR-0008 Phase 1).

use super::SequencedManagementEvent;
use crate::domain::{
    CollectionId, ContractId, CoreError, DeviceId, PeerReachabilityState, SchedulerStatusSummary,
    SyncRunPhase,
};
use crate::migration::ContractMigrationStatusSummary;
use crate::transfer::ActiveTransferSnapshot;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Mutex as StdMutex;
use tokio::sync::broadcast;

pub const DEFAULT_EVENT_BROADCAST_CAPACITY: usize = 512;
pub const DEFAULT_EVENT_REPLAY_CAPACITY: usize = 256;

/// Strongly typed payload carried by [`SequencedManagementEvent`] for reactive push subscribers.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CoreEventPayload {
    TransferProgress {
        transfers: Vec<ActiveTransferSnapshot>,
    },
    ContractSyncStateChanged {
        contract_id: ContractId,
        revision: u64,
        phase: SyncRunPhase,
        status_text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<CoreError>,
    },
    ContractsChanged {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        contract_id: Option<ContractId>,
        reason: String,
    },
    PeersChanged {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        peer_device_id: Option<DeviceId>,
        reason: String,
    },
    PeerReachabilityChanged {
        peer_device_id: DeviceId,
        reachability: PeerReachabilityState,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        endpoint_addr: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        last_verified_at: Option<DateTime<Utc>>,
    },
    SyncFeedUpdated {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        latest_seq: Option<i64>,
        open_attention_count: u64,
    },
    MigrationProgress {
        contract_id: ContractId,
        summary: ContractMigrationStatusSummary,
    },
    PairingRequestsChanged {
        pending_count: usize,
    },
    CollectionsChanged {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        collection_id: Option<CollectionId>,
        reason: String,
    },
    SchedulerStateChanged {
        status: SchedulerStatusSummary,
    },
    PowerRequirementChanged {
        keep_alive: bool,
        high_power: bool,
        status_text: String,
    },
    ResyncRequired {
        reason: String,
    },
    Generic {
        detail: String,
    },
}

/// Result of attempting to catch up missed events strictly after `after_seq`.
#[derive(Debug, Clone)]
pub enum EventReplayResult {
    Events(Vec<SequencedManagementEvent>),
    Lagged {
        current_seq: i64,
        oldest_available_seq: i64,
    },
}

/// Thread-safe event hub distributing sequenced typed core events with bounded replay.
pub struct EventHub {
    seq: AtomicI64,
    replay_capacity: usize,
    replay: StdMutex<VecDeque<SequencedManagementEvent>>,
    tx: broadcast::Sender<SequencedManagementEvent>,
}

impl EventHub {
    pub fn new() -> Self {
        Self::with_capacities(
            DEFAULT_EVENT_BROADCAST_CAPACITY,
            DEFAULT_EVENT_REPLAY_CAPACITY,
        )
    }

    pub fn with_capacities(broadcast_capacity: usize, replay_capacity: usize) -> Self {
        let (tx, _) = broadcast::channel(broadcast_capacity.max(16));
        Self {
            seq: AtomicI64::new(0),
            replay_capacity: replay_capacity.max(1),
            replay: StdMutex::new(VecDeque::with_capacity(replay_capacity.max(1))),
            tx,
        }
    }

    pub fn current_seq(&self) -> i64 {
        self.seq.load(Ordering::SeqCst)
    }

    pub fn subscribe(&self) -> broadcast::Receiver<SequencedManagementEvent> {
        self.tx.subscribe()
    }

    /// Emits a new sequenced event, records it in the replay ring, and broadcasts to live listeners.
    pub fn emit(
        &self,
        kind: impl Into<String>,
        summary: impl Into<String>,
        payload: CoreEventPayload,
    ) -> SequencedManagementEvent {
        let mut replay_guard = self.replay.lock().unwrap_or_else(|e| e.into_inner());
        let seq_no = self.seq.fetch_add(1, Ordering::SeqCst) + 1;
        let event = SequencedManagementEvent {
            seq_no,
            event_kind: kind.into(),
            summary: summary.into(),
            occurred_at: Utc::now(),
            payload: Some(payload),
        };
        if replay_guard.len() >= self.replay_capacity {
            replay_guard.pop_front();
        }
        replay_guard.push_back(event.clone());
        let _ = self.tx.send(event.clone());
        event
    }

    /// Returns buffered events strictly newer than `after_seq`, or signals lag if the caller
    /// fell behind the bounded replay window.
    pub fn replay_after(&self, after_seq: i64) -> EventReplayResult {
        let guard = self.replay.lock().unwrap_or_else(|e| e.into_inner());
        let current_seq = self.seq.load(Ordering::SeqCst);
        if after_seq >= current_seq || guard.is_empty() {
            return EventReplayResult::Events(Vec::new());
        }
        let oldest_available_seq = guard.front().map(|e| e.seq_no).unwrap_or(current_seq);
        if after_seq > 0 && after_seq < oldest_available_seq.saturating_sub(1) {
            return EventReplayResult::Lagged {
                current_seq,
                oldest_available_seq,
            };
        }
        if after_seq == 0 && oldest_available_seq > 1 {
            return EventReplayResult::Lagged {
                current_seq,
                oldest_available_seq,
            };
        }
        let missed = guard
            .iter()
            .filter(|e| e.seq_no > after_seq)
            .cloned()
            .collect();
        EventReplayResult::Events(missed)
    }

    /// Synthesizes a `ResyncRequired` notification anchored at `current_seq` without mutating
    /// the global event sequence for other subscribers.
    pub fn make_resync_event(&self, reason: impl Into<String>) -> SequencedManagementEvent {
        let reason_str = reason.into();
        SequencedManagementEvent {
            seq_no: self.current_seq(),
            event_kind: "system".to_string(),
            summary: "resync_required".to_string(),
            occurred_at: Utc::now(),
            payload: Some(CoreEventPayload::ResyncRequired { reason: reason_str }),
        }
    }
}

impl Default for EventHub {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_hub_replays_missed_and_detects_lag() {
        let hub = EventHub::with_capacities(16, 4);
        for i in 1..=3 {
            hub.emit(
                "contract",
                format!("ev_{i}"),
                CoreEventPayload::ContractsChanged {
                    contract_id: None,
                    reason: format!("ev_{i}"),
                },
            );
        }

        match hub.replay_after(1) {
            EventReplayResult::Events(items) => {
                assert_eq!(items.len(), 2);
                assert_eq!(items[0].seq_no, 2);
                assert_eq!(items[1].seq_no, 3);
            }
            other => panic!("Expected Events, got {other:?}"),
        }

        // Push 3 more so oldest retained becomes 3 (window = [3, 4, 5, 6]).
        for i in 4..=6 {
            hub.emit(
                "contract",
                format!("ev_{i}"),
                CoreEventPayload::ContractsChanged {
                    contract_id: None,
                    reason: format!("ev_{i}"),
                },
            );
        }

        // after_seq=2 is still contiguous with oldest=3
        match hub.replay_after(2) {
            EventReplayResult::Events(items) => {
                assert_eq!(items.len(), 4);
                assert_eq!(items[0].seq_no, 3);
                assert_eq!(items[3].seq_no, 6);
            }
            other => panic!("Expected Events, got {other:?}"),
        }

        // after_seq=1 missed seq 2 -> Lagged
        match hub.replay_after(1) {
            EventReplayResult::Lagged {
                current_seq,
                oldest_available_seq,
            } => {
                assert_eq!(current_seq, 6);
                assert_eq!(oldest_available_seq, 3);
            }
            other => panic!("Expected Lagged, got {other:?}"),
        }
    }
}
