use crate::domain::{CoreError, DeviceId};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use tokio::sync::RwLock;

/// Detects the primary non-loopback LAN IPv4 address using the OS routing table without sending packets.
/// Probes the default internet route first so virtual/VPN `10.x` adapters (e.g. WSL/Tailscale on Windows)
/// do not shadow the primary Wi-Fi/Ethernet LAN adapter, falling back to private-subnet probes for offline LANs.
pub fn detect_primary_lan_ipv4() -> Option<Ipv4Addr> {
    for probe in ["1.1.1.1:80", "192.168.0.1:80", "10.255.255.255:1"] {
        if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
            if sock.connect(probe).is_ok() {
                if let Ok(SocketAddr::V4(v4)) = sock.local_addr() {
                    let ip = *v4.ip();
                    if !ip.is_loopback() && !ip.is_unspecified() && !ip.is_link_local() {
                        return Some(ip);
                    }
                }
            }
        }
    }
    None
}

/// Resolves a peer-reachable address string for a bound listener socket.
/// When bound to `0.0.0.0:<port>`, advertises `<lan_ipv4>:<port>` (or `127.0.0.1:<port>` if offline).
pub fn resolve_advertised_peer_addr(bound: SocketAddr) -> String {
    if bound.ip().is_unspecified() {
        let ip = detect_primary_lan_ipv4().unwrap_or(Ipv4Addr::LOCALHOST);
        format!("{ip}:{}", bound.port())
    } else {
        bound.to_string()
    }
}

/// Minimal peer discovery advertisement containing only identification and protocol version (Section 10).
/// Never exposes contracts, source selections, or private paths.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct PeerDiscoveryBeacon {
    pub device_id: DeviceId,
    pub display_name: String,
    pub protocol_version: u32,
    pub endpoint_addr: String,
    pub cert_fingerprint_blake3: String,
    pub observed_at: DateTime<Utc>,
}

/// LAN discovery and manual peer-address registry (Section 10).
#[async_trait]
pub trait DiscoveryAdapter: Send + Sync {
    async fn advertise_self(&self, beacon: PeerDiscoveryBeacon) -> Result<(), CoreError>;
    async fn register_manual_peer(&self, beacon: PeerDiscoveryBeacon) -> Result<(), CoreError>;
    async fn remove_peer(&self, device_id: &DeviceId) -> Result<(), CoreError>;
    async fn list_discovered_peers(&self) -> Result<Vec<PeerDiscoveryBeacon>, CoreError>;
    async fn resolve_peer(&self, device_id: &DeviceId)
        -> Result<Option<PeerDiscoveryBeacon>, CoreError>;
}

#[derive(Default)]
pub struct LanAndManualDiscoveryAdapter {
    peers: RwLock<BTreeMap<DeviceId, PeerDiscoveryBeacon>>,
    self_beacon: RwLock<Option<PeerDiscoveryBeacon>>,
}

impl LanAndManualDiscoveryAdapter {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl DiscoveryAdapter for LanAndManualDiscoveryAdapter {
    async fn advertise_self(&self, beacon: PeerDiscoveryBeacon) -> Result<(), CoreError> {
        *self.self_beacon.write().await = Some(beacon);
        Ok(())
    }

    async fn register_manual_peer(&self, beacon: PeerDiscoveryBeacon) -> Result<(), CoreError> {
        self.peers
            .write()
            .await
            .insert(beacon.device_id.clone(), beacon);
        Ok(())
    }

    async fn remove_peer(&self, device_id: &DeviceId) -> Result<(), CoreError> {
        self.peers.write().await.remove(device_id);
        Ok(())
    }

    async fn list_discovered_peers(&self) -> Result<Vec<PeerDiscoveryBeacon>, CoreError> {
        Ok(self.peers.read().await.values().cloned().collect())
    }

    async fn resolve_peer(
        &self,
        device_id: &DeviceId,
    ) -> Result<Option<PeerDiscoveryBeacon>, CoreError> {
        Ok(self.peers.read().await.get(device_id).cloned())
    }
}
