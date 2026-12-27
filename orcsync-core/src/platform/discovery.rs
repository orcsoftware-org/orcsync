use crate::domain::{CoreError, DeviceId};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use tokio::sync::RwLock;

/// A local non-loopback IPv4 network interface available for LAN discovery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalIpv4Interface {
    pub ip: Ipv4Addr,
    pub netmask: Ipv4Addr,
    /// Directed subnet broadcast address (e.g. `192.168.1.255` or `10.0.255.255`), when applicable.
    pub broadcast: Option<Ipv4Addr>,
}

/// Computes the directed IPv4 broadcast address for `(ip, netmask)`.
/// Returns `None` for degenerate masks (`0.0.0.0` or `/32`).
pub fn compute_directed_broadcast(ip: Ipv4Addr, netmask: Ipv4Addr) -> Option<Ipv4Addr> {
    let mask_bits = u32::from(netmask);
    if mask_bits == 0 || mask_bits == u32::MAX {
        return None;
    }
    let bcast = Ipv4Addr::from(u32::from(ip) | !mask_bits);
    if bcast == Ipv4Addr::BROADCAST || bcast == ip {
        return None;
    }
    Some(bcast)
}

/// Enumerates active, non-loopback, non-point-to-point IPv4 interfaces across Ethernet, Wi-Fi,
/// USB LAN, and secondary adapters so discovery probes and multicast joins reach wired peers
/// even on multi-homed hosts or hosts with VPN/Docker/virtual adapters.
pub fn enumerate_local_ipv4_interfaces() -> Vec<LocalIpv4Interface> {
    let mut results = Vec::new();
    let mut seen = std::collections::BTreeSet::new();

    #[cfg(unix)]
    {
        let mut ifap: *mut libc::ifaddrs = std::ptr::null_mut();
        // SAFETY: `getifaddrs` allocates a linked list of `ifaddrs` entries freed by `freeifaddrs`.
        if unsafe { libc::getifaddrs(&mut ifap) } == 0 && !ifap.is_null() {
            let mut cur = ifap;
            while !cur.is_null() {
                // SAFETY: `cur` is guaranteed valid while walking `ifa_next` until null.
                let ifa = unsafe { &*cur };
                cur = ifa.ifa_next;

                let flags = ifa.ifa_flags as i32;
                let is_up = (flags & libc::IFF_UP) != 0;
                let is_loopback = (flags & libc::IFF_LOOPBACK) != 0;
                let is_p2p = (flags & libc::IFF_POINTOPOINT) != 0;
                if !is_up || is_loopback || is_p2p || ifa.ifa_addr.is_null() {
                    continue;
                }

                // SAFETY: Checked `ifa_addr` is non-null; reading `sa_family` before casting.
                let family = unsafe { (*ifa.ifa_addr).sa_family } as i32;
                if family != libc::AF_INET {
                    continue;
                }

                // SAFETY: Verified `sa_family == AF_INET`.
                let addr_in = unsafe { &*(ifa.ifa_addr as *const libc::sockaddr_in) };
                let ip = Ipv4Addr::from(addr_in.sin_addr.s_addr.to_ne_bytes());
                if ip.is_loopback() || ip.is_unspecified() {
                    continue;
                }
                if !seen.insert(ip) {
                    continue;
                }

                let netmask = if !ifa.ifa_netmask.is_null()
                    // SAFETY: Verified `ifa_netmask` is non-null before reading `sa_family`.
                    && unsafe { (*ifa.ifa_netmask).sa_family } as i32 == libc::AF_INET
                {
                    // SAFETY: Verified `sa_family == AF_INET`.
                    let mask_in = unsafe { &*(ifa.ifa_netmask as *const libc::sockaddr_in) };
                    Ipv4Addr::from(mask_in.sin_addr.s_addr.to_ne_bytes())
                } else {
                    Ipv4Addr::new(255, 255, 255, 0)
                };

                let broadcast = compute_directed_broadcast(ip, netmask);
                results.push(LocalIpv4Interface {
                    ip,
                    netmask,
                    broadcast,
                });
            }
            // SAFETY: Frees the list allocated by `getifaddrs`.
            unsafe { libc::freeifaddrs(ifap) };
        }
    }

    // Fallback (and non-Unix platforms): probe OS routing table for common LAN prefixes.
    if results.is_empty() {
        for probe in ["1.1.1.1:80", "192.168.0.1:80", "172.16.0.1:80", "10.255.255.255:1"] {
            if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
                if sock.connect(probe).is_ok() {
                    if let Ok(SocketAddr::V4(v4)) = sock.local_addr() {
                        let ip = *v4.ip();
                        if !ip.is_loopback() && !ip.is_unspecified() && seen.insert(ip) {
                            let netmask = Ipv4Addr::new(255, 255, 255, 0);
                            let broadcast = compute_directed_broadcast(ip, netmask);
                            results.push(LocalIpv4Interface {
                                ip,
                                netmask,
                                broadcast,
                            });
                        }
                    }
                }
            }
        }
    }

    results
}

/// Detects the primary non-loopback LAN IPv4 address using the OS routing table without sending packets.
/// Probes the default internet route first so virtual/VPN `10.x` adapters (e.g. WSL/Tailscale on Windows)
/// do not shadow the primary Wi-Fi/Ethernet LAN adapter, falling back to private-subnet probes for offline LANs.
pub fn detect_primary_lan_ipv4() -> Option<Ipv4Addr> {
    for probe in ["1.1.1.1:80", "192.168.0.1:80", "172.16.0.1:80", "10.255.255.255:1"] {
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

const MAX_DISCOVERED_PEERS: usize = 128;
const DISCOVERED_PEER_TTL_SECS: i64 = 300;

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
        if beacon.display_name.chars().count() > 128
            || beacon.cert_fingerprint_blake3.len() > 128
            || beacon.endpoint_addr.len() > 128
        {
            return Ok(());
        }
        let mut map = self.peers.write().await;
        let cutoff = chrono::Utc::now() - chrono::Duration::seconds(DISCOVERED_PEER_TTL_SECS);
        map.retain(|_, v| v.observed_at >= cutoff);
        if !map.contains_key(&beacon.device_id) && map.len() >= MAX_DISCOVERED_PEERS {
            if let Some(oldest_key) = map
                .iter()
                .min_by_key(|(_, v)| v.observed_at)
                .map(|(k, _)| k.clone())
            {
                map.remove(&oldest_key);
            }
        }
        map.insert(beacon.device_id.clone(), beacon);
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
