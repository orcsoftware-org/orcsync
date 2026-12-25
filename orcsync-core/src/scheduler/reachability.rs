//! Verified-mTLS peer reachability state machine and exponential backoff tracker (ADR-0008 Phase 3).
//!
//! **Strict invariant**: UDP 42024 LAN discovery packets NEVER promote a peer to `OnlineWifi`
//! or `OnlineDirect`. Only verified mTLS sessions (`ReconcileContracts`, `QueryPeerCapabilities`,
//! `RunRemoteIngestion`, or authenticated inbound `PeerTargetServer` TLS sessions) may mark a
//! peer online.

use crate::domain::{DeviceId, PeerReachabilityState};
use crate::management::{CoreEventPayload, EventHub};
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock as StdRwLock};
use std::time::Duration;

/// Proven exponential backoff ladder for unreachable peers (seconds).
pub const PEER_BACKOFF_STEPS_SECS: &[u64] = &[45, 90, 180, 300, 600];

/// Snapshot of a single trusted peer's live reachability and retry backoff state.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct PeerReachabilitySnapshot {
    pub peer_device_id: DeviceId,
    pub reachability: PeerReachabilityState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint_addr: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_verified_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub consecutive_failures: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_retry_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone)]
struct PeerEntry {
    reachability: PeerReachabilityState,
    endpoint_addr: Option<String>,
    last_verified_at: Option<DateTime<Utc>>,
    consecutive_failures: u32,
    next_retry_at: Option<DateTime<Utc>>,
}

impl Default for PeerEntry {
    fn default() -> Self {
        Self {
            reachability: PeerReachabilityState::Unknown,
            endpoint_addr: None,
            last_verified_at: None,
            consecutive_failures: 0,
            next_retry_at: None,
        }
    }
}

/// Thread-safe live reachability & backoff tracker publishing typed `PeerReachabilityChanged` events.
pub struct PeerReachabilityTracker {
    event_hub: Arc<EventHub>,
    entries: StdRwLock<BTreeMap<DeviceId, PeerEntry>>,
}

impl PeerReachabilityTracker {
    pub fn new(event_hub: Arc<EventHub>) -> Self {
        Self {
            event_hub,
            entries: StdRwLock::new(BTreeMap::new()),
        }
    }

    /// Marks a peer online after a **verified mTLS** contact (outbound or inbound).
    /// Resets failure counters and retry backoff immediately.
    pub fn record_verified_online(
        &self,
        peer_id: &DeviceId,
        reachability: PeerReachabilityState,
        endpoint_addr: Option<String>,
    ) {
        debug_assert!(
            matches!(
                reachability,
                PeerReachabilityState::OnlineWifi | PeerReachabilityState::OnlineDirect
            ),
            "record_verified_online must use OnlineWifi or OnlineDirect"
        );
        let now = Utc::now();
        let should_emit;
        let final_ep;
        {
            let mut map = self.entries.write().unwrap_or_else(|e| e.into_inner());
            let entry = map.entry(peer_id.clone()).or_default();
            let state_changed = entry.reachability != reachability;
            let ep_changed = endpoint_addr.is_some() && entry.endpoint_addr != endpoint_addr;
            entry.reachability = reachability;
            if let Some(ep) = endpoint_addr {
                entry.endpoint_addr = Some(ep);
            }
            entry.last_verified_at = Some(now);
            entry.consecutive_failures = 0;
            entry.next_retry_at = None;
            final_ep = entry.endpoint_addr.clone();
            should_emit = state_changed || ep_changed;
        }
        if should_emit {
            self.event_hub.emit(
                "peer",
                "peer_verified_online",
                CoreEventPayload::PeerReachabilityChanged {
                    peer_device_id: peer_id.clone(),
                    reachability,
                    endpoint_addr: final_ep,
                    last_verified_at: Some(now),
                },
            );
        }
    }

    /// Records a failed reachability/transfer attempt and computes the next exponential backoff window.
    pub fn record_failure(
        &self,
        peer_id: &DeviceId,
        is_auth_failure: bool,
    ) -> Duration {
        let now = Utc::now();
        let next_state = if is_auth_failure {
            PeerReachabilityState::AuthFailed
        } else {
            PeerReachabilityState::Offline
        };
        let (should_emit, delay, ep, last_verified) = {
            let mut map = self.entries.write().unwrap_or_else(|e| e.into_inner());
            let entry = map.entry(peer_id.clone()).or_default();
            let prev_state = entry.reachability;
            entry.reachability = next_state;
            let idx = (entry.consecutive_failures as usize).min(PEER_BACKOFF_STEPS_SECS.len() - 1);
            let secs = PEER_BACKOFF_STEPS_SECS[idx];
            entry.consecutive_failures = entry.consecutive_failures.saturating_add(1);
            entry.next_retry_at = Some(now + ChronoDuration::seconds(secs as i64));
            (
                prev_state != next_state,
                Duration::from_secs(secs),
                entry.endpoint_addr.clone(),
                entry.last_verified_at,
            )
        };
        if should_emit {
            self.event_hub.emit(
                "peer",
                if is_auth_failure {
                    "peer_auth_failed"
                } else {
                    "peer_offline"
                },
                CoreEventPayload::PeerReachabilityChanged {
                    peer_device_id: peer_id.clone(),
                    reachability: next_state,
                    endpoint_addr: ep,
                    last_verified_at: last_verified,
                },
            );
        }
        delay
    }

    /// Marks tracked peers offline when network connectivity drops (optionally preserving
    /// `OnlineDirect` peers if a Wi-Fi Direct link remains active).
    pub fn mark_all_offline_on_network_loss(&self, keep_direct_link: bool) {
        let mut changed_peers = Vec::new();
        {
            let mut map = self.entries.write().unwrap_or_else(|e| e.into_inner());
            for (peer_id, entry) in map.iter_mut() {
                if keep_direct_link && entry.reachability == PeerReachabilityState::OnlineDirect {
                    continue;
                }
                if entry.reachability != PeerReachabilityState::Offline
                    && entry.reachability != PeerReachabilityState::AuthFailed
                {
                    entry.reachability = PeerReachabilityState::Offline;
                    changed_peers.push((
                        peer_id.clone(),
                        entry.endpoint_addr.clone(),
                        entry.last_verified_at,
                    ));
                }
            }
        }
        for (peer_id, ep, last_verified) in changed_peers {
            self.event_hub.emit(
                "peer",
                "peer_offline_network_lost",
                CoreEventPayload::PeerReachabilityChanged {
                    peer_device_id: peer_id,
                    reachability: PeerReachabilityState::Offline,
                    endpoint_addr: ep,
                    last_verified_at: last_verified,
                },
            );
        }
    }

    /// Clears all backoff timers without flickering reachability badges to `Unknown`.
    pub fn reset_all_backoffs(&self) {
        let mut map = self.entries.write().unwrap_or_else(|e| e.into_inner());
        for entry in map.values_mut() {
            entry.consecutive_failures = 0;
            entry.next_retry_at = None;
        }
    }

    /// Clears backoff for a specific peer (e.g., on manual `TriggerSyncNow` or pairing).
    pub fn reset_peer_backoff(&self, peer_id: &DeviceId) {
        let mut map = self.entries.write().unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = map.get_mut(peer_id) {
            entry.consecutive_failures = 0;
            entry.next_retry_at = None;
        }
    }

    /// Removes a deleted/revoked peer from the tracker.
    pub fn remove_peer(&self, peer_id: &DeviceId) {
        let mut map = self.entries.write().unwrap_or_else(|e| e.into_inner());
        map.remove(peer_id);
    }

    /// Returns `true` if the peer is eligible for a background auto-sync or reconcile attempt now.
    pub fn is_peer_eligible(&self, peer_id: &DeviceId, now: DateTime<Utc>) -> bool {
        let map = self.entries.read().unwrap_or_else(|e| e.into_inner());
        let Some(entry) = map.get(peer_id) else {
            return true;
        };
        if entry.reachability == PeerReachabilityState::AuthFailed {
            return false;
        }
        entry.next_retry_at.map(|t| t <= now).unwrap_or(true)
    }

    /// Returns the snapshot for a single peer, if tracked.
    pub fn get_snapshot(&self, peer_id: &DeviceId) -> Option<PeerReachabilitySnapshot> {
        let map = self.entries.read().unwrap_or_else(|e| e.into_inner());
        map.get(peer_id).map(|e| PeerReachabilitySnapshot {
            peer_device_id: peer_id.clone(),
            reachability: e.reachability,
            endpoint_addr: e.endpoint_addr.clone(),
            last_verified_at: e.last_verified_at,
            consecutive_failures: e.consecutive_failures,
            next_retry_at: e.next_retry_at,
        })
    }

    /// Lists all tracked peer reachability snapshots ordered by `peer_device_id`.
    pub fn list_snapshots(&self) -> Vec<PeerReachabilitySnapshot> {
        let map = self.entries.read().unwrap_or_else(|e| e.into_inner());
        map.iter()
            .map(|(peer_id, e)| PeerReachabilitySnapshot {
                peer_device_id: peer_id.clone(),
                reachability: e.reachability,
                endpoint_addr: e.endpoint_addr.clone(),
                last_verified_at: e.last_verified_at,
                consecutive_failures: e.consecutive_failures,
                next_retry_at: e.next_retry_at,
            })
            .collect()
    }

    /// Returns the earliest pending backoff retry timestamp across all tracked peers, if any.
    pub fn earliest_retry_at(&self) -> Option<DateTime<Utc>> {
        let map = self.entries.read().unwrap_or_else(|e| e.into_inner());
        map.values().filter_map(|e| e.next_retry_at).min()
    }
}
