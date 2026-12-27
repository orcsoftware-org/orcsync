//! LAN peer discovery over UDP port 42024 (broadcast + multicast + unicast probe/reply).
//!
//! Security model (Section 10):
//! - Discovery packets carry ONLY minimal identification (`device_id`, `display_name`,
//!   `protocol_version`, `peer_port`, `cert_fingerprint_blake3`) — never contracts or file paths.
//! - Network addresses discovered via UDP are strictly untrusted transport hints.
//! - A trusted peer's saved `endpoint_addr` is updated ONLY when BOTH `device_id` AND
//!   `cert_fingerprint_blake3` match a non-revoked trusted peer, and every subsequent connection
//!   is still authenticated by pinned mTLS.
//! - Battery-friendly operation:
//!   * Desktop daemons run a passive UDP 42024 responder (`spawn_lan_discovery_responder`).
//!   * Mobile/Android devices run bounded on-demand bursts (`run_bounded_lan_discovery_burst`)
//!     triggered only on startup, Wi-Fi connect, manual scan, or peer-unreachable recovery.

use crate::contracts::CURRENT_PROTOCOL_VERSION;
use crate::domain::{CoreError, DeviceId, ErrorCode};
use crate::logging::RuntimeLogBuffer;
use crate::persistence::PersistenceStore;
use crate::platform::{
    enumerate_local_ipv4_interfaces, CancellationFlag, DiscoveryAdapter, LocalIpv4Interface,
    PeerDiscoveryBeacon,
};
use async_trait::async_trait;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use socket2::{Domain, Protocol, SockRef, Socket, Type};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::UdpSocket;
use tokio::sync::{RwLock, Semaphore};

/// Verifies via pinned mTLS (e.g. `Ping`/`Pong`) that a trusted peer genuinely controls the
/// private key behind a candidate LAN/Direct Link socket address announced over untrusted UDP
/// before Orcsync overwrites its saved or ephemeral endpoint (ADR-0010 D4).
#[async_trait]
pub trait TrustedEndpointVerifier: Send + Sync {
    async fn verify_peer_endpoint(
        &self,
        peer_device_id: &DeviceId,
        candidate_addr: SocketAddr,
    ) -> bool;
}

const PROBE_REPLY_PER_IP_COOLDOWN: Duration = Duration::from_secs(2);
const PROBE_REPLY_GLOBAL_WINDOW: Duration = Duration::from_secs(1);
const PROBE_REPLY_GLOBAL_MAX_PER_SEC: usize = 5;
const PROBE_REPLY_MAX_TRACKED_IPS: usize = 256;
const MAX_CONCURRENT_ENDPOINT_VERIFICATIONS: usize = 4;

struct ProbeReplyRateLimiter {
    per_ip_last: HashMap<IpAddr, Instant>,
    global_recent: VecDeque<Instant>,
}

impl ProbeReplyRateLimiter {
    fn new() -> Self {
        Self {
            per_ip_last: HashMap::new(),
            global_recent: VecDeque::new(),
        }
    }

    fn allow(&mut self, ip: IpAddr) -> bool {
        let now = Instant::now();
        while let Some(front) = self.global_recent.front() {
            if now.duration_since(*front) >= PROBE_REPLY_GLOBAL_WINDOW {
                self.global_recent.pop_front();
            } else {
                break;
            }
        }
        if self.global_recent.len() >= PROBE_REPLY_GLOBAL_MAX_PER_SEC {
            return false;
        }
        if let Some(last) = self.per_ip_last.get(&ip) {
            if now.duration_since(*last) < PROBE_REPLY_PER_IP_COOLDOWN {
                return false;
            }
        }
        if self.per_ip_last.len() >= PROBE_REPLY_MAX_TRACKED_IPS {
            self.per_ip_last
                .retain(|_, ts| now.duration_since(*ts) < PROBE_REPLY_PER_IP_COOLDOWN * 10);
            if self.per_ip_last.len() >= PROBE_REPLY_MAX_TRACKED_IPS {
                return false;
            }
        }
        self.per_ip_last.insert(ip, now);
        self.global_recent.push_back(now);
        true
    }
}

/// Shared in-memory map of ephemeral peer endpoints (e.g. Android Wi-Fi Direct `192.168.49.x`)
/// that override persisted SQLite `trusted_peers.endpoint_addr` without mutating SQLite.
pub type EphemeralPeerEndpoints = Arc<RwLock<HashMap<DeviceId, SocketAddr>>>;

/// Returns `true` if `ip` belongs to the Android Wi-Fi Direct subnet (`192.168.49.0/24`).
pub fn is_wifi_direct_ipv4(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, c, _] = v4.octets();
            a == 192 && b == 168 && c == 49
        }
        IpAddr::V6(_) => false,
    }
}

/// Default Orcsync LAN discovery UDP port.
pub const ORCSYNC_DISCOVERY_PORT: u16 = 42024;

/// Link-local scoped IPv4 multicast group for Orcsync LAN discovery.
pub const ORCSYNC_DISCOVERY_MULTICAST_V4: Ipv4Addr = Ipv4Addr::new(239, 255, 42, 24);

pub const DISCOVERY_PACKET_MAGIC: &str = "orcsync-disc-v1";
const MAX_DISCOVERY_PACKET_BYTES: usize = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum DiscoveryPacketKind {
    /// Active discovery query requesting peers to reply with their live listening port.
    Probe,
    /// Announcement / reply carrying this device's identity fingerprint and live listening port.
    Announce,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct DiscoveryPacket {
    pub magic: String,
    pub kind: DiscoveryPacketKind,
    pub device_id: DeviceId,
    pub display_name: String,
    pub protocol_version: u32,
    pub peer_port: u16,
    pub cert_fingerprint_blake3: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub direct_link: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct DiscoveryRunSummary {
    pub discovery_port: u16,
    pub peers_discovered: Vec<PeerDiscoveryBeacon>,
    pub trusted_endpoints_updated: usize,
}

/// Snapshot of local identity + listening port needed to compose outgoing discovery packets.
#[derive(Debug, Clone)]
pub struct LocalDiscoveryInfo {
    pub device_id: DeviceId,
    pub display_name: String,
    pub cert_fingerprint_blake3: String,
    pub peer_port: u16,
}

impl LocalDiscoveryInfo {
    pub fn to_packet(&self, kind: DiscoveryPacketKind) -> DiscoveryPacket {
        self.to_packet_with_direct_link(kind, false)
    }

    pub fn to_packet_with_direct_link(
        &self,
        kind: DiscoveryPacketKind,
        direct_link: bool,
    ) -> DiscoveryPacket {
        DiscoveryPacket {
            magic: DISCOVERY_PACKET_MAGIC.to_string(),
            kind,
            device_id: self.device_id.clone(),
            display_name: self.display_name.clone(),
            protocol_version: CURRENT_PROTOCOL_VERSION,
            peer_port: self.peer_port,
            cert_fingerprint_blake3: self.cert_fingerprint_blake3.clone(),
            direct_link,
        }
    }
}

/// Sends a single unicast `orcsync-disc-v1` UDP announcement packet to `target` (used by Android
/// Direct Link joiners so the Host immediately learns the Joiner's ephemeral `192.168.49.x:<port>`).
pub async fn send_unicast_discovery_beacon(
    target: SocketAddr,
    local_info: &LocalDiscoveryInfo,
    direct_link: bool,
) -> Result<(), CoreError> {
    if local_info.peer_port == 0 {
        return Err(CoreError::new(
            ErrorCode::ValidationError,
            "Local peer listening port is not initialized",
        ));
    }
    let socket = bind_discovery_udp_socket(0, false)?;
    let payload = serde_json::to_vec(
        &local_info.to_packet_with_direct_link(DiscoveryPacketKind::Announce, direct_link),
    )
    .map_err(|e| {
        CoreError::new(
            ErrorCode::InternalFailure,
            format!("Failed to serialize unicast discovery beacon: {e}"),
        )
    })?;
    socket.send_to(&payload, target).await.map_err(|e| {
        CoreError::new(
            ErrorCode::PeerUnavailable,
            format!("Failed to send unicast discovery beacon to {target}: {e}"),
        )
    })?;
    Ok(())
}

/// Binds a reusable IPv4 UDP socket with broadcast enabled and optional multicast join.
pub fn bind_discovery_udp_socket(bind_port: u16, join_multicast: bool) -> Result<UdpSocket, CoreError> {
    let sock = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP)).map_err(|e| {
        CoreError::new(
            ErrorCode::InternalFailure,
            format!("Failed to create discovery UDP socket: {e}"),
        )
    })?;
    let _ = sock.set_reuse_address(true);
    #[cfg(unix)]
    {
        let _ = sock.set_reuse_port(true);
    }
    let _ = sock.set_broadcast(true);
    let _ = sock.set_nonblocking(true);

    let bind_addr = SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, bind_port);
    sock.bind(&bind_addr.into()).map_err(|e| {
        CoreError::new(
            ErrorCode::PeerUnavailable,
            format!("Failed to bind discovery UDP port {bind_port}: {e}"),
        )
    })?;

    if join_multicast {
        let interfaces = enumerate_local_ipv4_interfaces();
        let mut joined_any = false;
        for iface in &interfaces {
            if sock
                .join_multicast_v4(&ORCSYNC_DISCOVERY_MULTICAST_V4, &iface.ip)
                .is_ok()
            {
                joined_any = true;
            }
        }
        if !joined_any {
            let _ = sock.join_multicast_v4(&ORCSYNC_DISCOVERY_MULTICAST_V4, &Ipv4Addr::UNSPECIFIED);
        }
        let _ = sock.set_multicast_ttl_v4(1);
        let _ = sock.set_multicast_loop_v4(true);
    }

    let std_sock: std::net::UdpSocket = sock.into();
    UdpSocket::from_std(std_sock).map_err(|e| {
        CoreError::new(
            ErrorCode::InternalFailure,
            format!("Failed to register discovery UDP socket with Tokio: {e}"),
        )
    })
}

/// Builds broadcast, per-interface directed subnet-broadcast, multicast, and known-peer unicast
/// targets on `discovery_port`.
pub fn build_probe_targets(discovery_port: u16, known_peer_addrs: &[SocketAddr]) -> Vec<SocketAddr> {
    let interfaces = enumerate_local_ipv4_interfaces();
    build_probe_targets_for_interfaces(discovery_port, known_peer_addrs, &interfaces)
}

/// Builds probe targets for an explicit set of local IPv4 interfaces (useful for deterministic tests).
pub fn build_probe_targets_for_interfaces(
    discovery_port: u16,
    known_peer_addrs: &[SocketAddr],
    interfaces: &[LocalIpv4Interface],
) -> Vec<SocketAddr> {
    let mut targets: BTreeSet<SocketAddrV4> = BTreeSet::new();
    targets.insert(SocketAddrV4::new(Ipv4Addr::BROADCAST, discovery_port));
    targets.insert(SocketAddrV4::new(
        ORCSYNC_DISCOVERY_MULTICAST_V4,
        discovery_port,
    ));

    for iface in interfaces {
        if let Some(bcast) = iface.broadcast {
            targets.insert(SocketAddrV4::new(bcast, discovery_port));
        }
    }

    for addr in known_peer_addrs {
        if let IpAddr::V4(v4) = addr.ip() {
            if !v4.is_unspecified() {
                targets.insert(SocketAddrV4::new(v4, discovery_port));
            }
        }
    }

    targets.into_iter().map(SocketAddr::V4).collect()
}

/// Sends discovery `payload` to every target in `targets`. For the multicast target, transmits
/// separately over each enumerated local IPv4 interface via `IP_MULTICAST_IF` so wired Ethernet
/// and secondary adapters are always probed alongside the OS default route.
async fn send_probe_on_all_interfaces(
    socket: &UdpSocket,
    payload: &[u8],
    discovery_port: u16,
    targets: &[SocketAddr],
    interfaces: &[LocalIpv4Interface],
) {
    let multicast_target = SocketAddr::V4(SocketAddrV4::new(
        ORCSYNC_DISCOVERY_MULTICAST_V4,
        discovery_port,
    ));
    for target in targets {
        if *target == multicast_target && !interfaces.is_empty() {
            for iface in interfaces {
                let _ = SockRef::from(socket).set_multicast_if_v4(&iface.ip);
                let _ = socket.send_to(payload, multicast_target).await;
            }
            let _ = SockRef::from(socket).set_multicast_if_v4(&Ipv4Addr::UNSPECIFIED);
        } else {
            let _ = socket.send_to(payload, target).await;
        }
    }
}

/// Promotes a **cryptographically verified** trusted peer endpoint into either `ephemeral_endpoints`
/// (for Wi-Fi Direct / Direct Link) or SQLite `trusted_peers.endpoint_addr` (ADR-0010 D4).
pub async fn promote_verified_trusted_endpoint(
    peer_device_id: &DeviceId,
    observed_sock: SocketAddr,
    is_ephemeral: bool,
    store: &PersistenceStore,
    log_buffer: &Arc<RuntimeLogBuffer>,
    ephemeral_endpoints: Option<&EphemeralPeerEndpoints>,
) -> bool {
    let Ok(Some(mut trusted)) = store.get_trusted_peer(peer_device_id).await else {
        return false;
    };
    if trusted.revoked {
        return false;
    }
    let observed_endpoint = observed_sock.to_string();
    if is_ephemeral {
        if let Some(ephemeral) = ephemeral_endpoints {
            let mut map = ephemeral.write().await;
            let changed = map.get(peer_device_id) != Some(&observed_sock);
            map.insert(peer_device_id.clone(), observed_sock);
            if changed {
                log_buffer.push(
                    "INFO",
                    "discovery",
                    format!(
                        "Updated verified trusted peer '{}' ({}) ephemeral Direct Link address: {}",
                        trusted.display_name, trusted.device_id, observed_endpoint
                    ),
                );
                return true;
            }
        }
        return false;
    }
    if trusted.endpoint_addr.as_deref() != Some(observed_endpoint.as_str()) {
        let prev = trusted
            .endpoint_addr
            .clone()
            .unwrap_or_else(|| "none".to_string());
        trusted.endpoint_addr = Some(observed_endpoint.clone());
        if store.upsert_trusted_peer(&trusted).await.is_ok() {
            log_buffer.push(
                "INFO",
                "discovery",
                format!(
                    "Updated verified trusted peer '{}' ({}) LAN address: {} -> {}",
                    trusted.display_name, trusted.device_id, prev, observed_endpoint
                ),
            );
            return true;
        }
    }
    false
}

/// Parses and validates an incoming UDP discovery datagram and registers the peer beacon.
/// Without a [`TrustedEndpointVerifier`], this NEVER overwrites trusted peer endpoints (ADR-0010 D4).
pub async fn process_incoming_discovery_datagram(
    datagram: &[u8],
    src_addr: SocketAddr,
    local_device_id: &DeviceId,
    store: &PersistenceStore,
    discovery_adapter: &Arc<dyn DiscoveryAdapter>,
    log_buffer: &Arc<RuntimeLogBuffer>,
) -> Option<(DiscoveryPacket, PeerDiscoveryBeacon, bool)> {
    process_incoming_discovery_datagram_verified(
        datagram,
        src_addr,
        local_device_id,
        store,
        discovery_adapter,
        log_buffer,
        None,
        None,
    )
    .await
}

/// Variant of [`process_incoming_discovery_datagram`] that accepts `ephemeral_endpoints`.
/// Without a [`TrustedEndpointVerifier`], unauthenticated UDP packets are never promoted into
/// SQLite or `ephemeral_endpoints` (ADR-0010 D4).
pub async fn process_incoming_discovery_datagram_with_ephemeral(
    datagram: &[u8],
    src_addr: SocketAddr,
    local_device_id: &DeviceId,
    store: &PersistenceStore,
    discovery_adapter: &Arc<dyn DiscoveryAdapter>,
    log_buffer: &Arc<RuntimeLogBuffer>,
    ephemeral_endpoints: Option<&EphemeralPeerEndpoints>,
) -> Option<(DiscoveryPacket, PeerDiscoveryBeacon, bool)> {
    process_incoming_discovery_datagram_verified(
        datagram,
        src_addr,
        local_device_id,
        store,
        discovery_adapter,
        log_buffer,
        ephemeral_endpoints,
        None,
    )
    .await
}

/// Parses and validates an incoming UDP discovery datagram, registers the peer beacon, and
/// promotes a trusted peer's endpoint ONLY when `verifier` cryptographically proves via pinned
/// mTLS that the trusted peer owns `src_addr.ip():pkt.peer_port` (ADR-0010 D4).
#[allow(clippy::too_many_arguments)]
pub async fn process_incoming_discovery_datagram_verified(
    datagram: &[u8],
    src_addr: SocketAddr,
    local_device_id: &DeviceId,
    store: &PersistenceStore,
    discovery_adapter: &Arc<dyn DiscoveryAdapter>,
    log_buffer: &Arc<RuntimeLogBuffer>,
    ephemeral_endpoints: Option<&EphemeralPeerEndpoints>,
    verifier: Option<&dyn TrustedEndpointVerifier>,
) -> Option<(DiscoveryPacket, PeerDiscoveryBeacon, bool)> {
    if datagram.is_empty() || datagram.len() > MAX_DISCOVERY_PACKET_BYTES {
        return None;
    }
    let pkt: DiscoveryPacket = serde_json::from_slice(datagram).ok()?;
    if pkt.magic != DISCOVERY_PACKET_MAGIC
        || pkt.peer_port == 0
        || pkt.device_id == *local_device_id
        || pkt.display_name.chars().count() > 128
        || pkt.cert_fingerprint_blake3.len() != 64
        || !pkt
            .cert_fingerprint_blake3
            .bytes()
            .all(|b| b.is_ascii_hexdigit())
    {
        return None;
    }

    let observed_sock = SocketAddr::new(src_addr.ip(), pkt.peer_port);
    let observed_endpoint = observed_sock.to_string();
    let beacon = PeerDiscoveryBeacon {
        device_id: pkt.device_id.clone(),
        display_name: pkt.display_name.clone(),
        protocol_version: pkt.protocol_version,
        endpoint_addr: observed_endpoint.clone(),
        cert_fingerprint_blake3: pkt.cert_fingerprint_blake3.clone(),
        observed_at: Utc::now(),
    };

    let _ = discovery_adapter.register_manual_peer(beacon.clone()).await;

    let mut endpoint_updated = false;
    if let Some(v) = verifier {
        if let Ok(Some(trusted)) = store.get_trusted_peer(&pkt.device_id).await {
            if !trusted.revoked
                && trusted
                    .cert_fingerprint_blake3
                    .eq_ignore_ascii_case(&pkt.cert_fingerprint_blake3)
            {
                let is_ephemeral = is_wifi_direct_ipv4(src_addr.ip()) || pkt.direct_link;
                let needs_update = if is_ephemeral {
                    ephemeral_endpoints.is_some_and(|eph| {
                        eph.try_read()
                            .map(|m| m.get(&pkt.device_id) != Some(&observed_sock))
                            .unwrap_or(true)
                    })
                } else {
                    trusted.endpoint_addr.as_deref() != Some(observed_endpoint.as_str())
                };
                if needs_update && v.verify_peer_endpoint(&pkt.device_id, observed_sock).await {
                    endpoint_updated = promote_verified_trusted_endpoint(
                        &pkt.device_id,
                        observed_sock,
                        is_ephemeral,
                        store,
                        log_buffer,
                        ephemeral_endpoints,
                    )
                    .await;
                }
            }
        }
    }

    Some((pkt, beacon, endpoint_updated))
}

/// Spawns a passive UDP responder on `discovery_port` (default `42024`) for desktop daemons.
/// Listens for incoming `Probe`/`Announce` datagrams and replies (rate-limited) via unicast to `Probe`.
pub async fn spawn_lan_discovery_responder<F, Fut>(
    discovery_port: u16,
    store: PersistenceStore,
    discovery_adapter: Arc<dyn DiscoveryAdapter>,
    log_buffer: Arc<RuntimeLogBuffer>,
    local_info_provider: F,
    cancel: CancellationFlag,
) -> Result<tokio::task::JoinHandle<()>, CoreError>
where
    F: Fn() -> Fut + Send + Sync + 'static,
    Fut: std::future::Future<Output = Option<LocalDiscoveryInfo>> + Send + 'static,
{
    spawn_lan_discovery_responder_verified(
        discovery_port,
        store,
        discovery_adapter,
        log_buffer,
        None,
        None,
        local_info_provider,
        cancel,
    )
    .await
}

/// Variant of [`spawn_lan_discovery_responder`] that keeps Direct Link beacons in `ephemeral_endpoints`.
pub async fn spawn_lan_discovery_responder_with_ephemeral<F, Fut>(
    discovery_port: u16,
    store: PersistenceStore,
    discovery_adapter: Arc<dyn DiscoveryAdapter>,
    log_buffer: Arc<RuntimeLogBuffer>,
    ephemeral_endpoints: Option<EphemeralPeerEndpoints>,
    local_info_provider: F,
    cancel: CancellationFlag,
) -> Result<tokio::task::JoinHandle<()>, CoreError>
where
    F: Fn() -> Fut + Send + Sync + 'static,
    Fut: std::future::Future<Output = Option<LocalDiscoveryInfo>> + Send + 'static,
{
    spawn_lan_discovery_responder_verified(
        discovery_port,
        store,
        discovery_adapter,
        log_buffer,
        ephemeral_endpoints,
        None,
        local_info_provider,
        cancel,
    )
    .await
}

/// Full passive UDP responder with rate-limited `Probe` replies and async pinned-mTLS verification
/// before promoting any trusted peer's endpoint (ADR-0010 D4).
#[allow(clippy::too_many_arguments)]
pub async fn spawn_lan_discovery_responder_verified<F, Fut>(
    discovery_port: u16,
    store: PersistenceStore,
    discovery_adapter: Arc<dyn DiscoveryAdapter>,
    log_buffer: Arc<RuntimeLogBuffer>,
    ephemeral_endpoints: Option<EphemeralPeerEndpoints>,
    verifier: Option<Arc<dyn TrustedEndpointVerifier>>,
    local_info_provider: F,
    cancel: CancellationFlag,
) -> Result<tokio::task::JoinHandle<()>, CoreError>
where
    F: Fn() -> Fut + Send + Sync + 'static,
    Fut: std::future::Future<Output = Option<LocalDiscoveryInfo>> + Send + 'static,
{
    let socket = Arc::new(bind_discovery_udp_socket(discovery_port, true)?);
    let startup_ifaces = enumerate_local_ipv4_interfaces();
    let ifaces_summary = if startup_ifaces.is_empty() {
        "default-route".to_string()
    } else {
        startup_ifaces
            .iter()
            .map(|i| i.ip.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    };
    log_buffer.push(
        "INFO",
        "discovery",
        format!(
            "LAN discovery responder listening on UDP port {discovery_port} (multicast {ORCSYNC_DISCOVERY_MULTICAST_V4} on [{ifaces_summary}])"
        ),
    );

    let handle = tokio::spawn(async move {
        // Send one initial startup probe so desktop immediately finds already-active peers
        if let Some(info) = local_info_provider().await {
            if let Ok(payload) = serde_json::to_vec(&info.to_packet(DiscoveryPacketKind::Probe)) {
                let known_addrs = collect_known_peer_addrs(&store).await;
                let interfaces = enumerate_local_ipv4_interfaces();
                let targets =
                    build_probe_targets_for_interfaces(discovery_port, &known_addrs, &interfaces);
                send_probe_on_all_interfaces(
                    &socket,
                    &payload,
                    discovery_port,
                    &targets,
                    &interfaces,
                )
                .await;
            }
        }

        let mut buf = [0u8; MAX_DISCOVERY_PACKET_BYTES];
        let mut rate_limiter = ProbeReplyRateLimiter::new();
        let verify_sem = Arc::new(Semaphore::new(MAX_CONCURRENT_ENDPOINT_VERIFICATIONS));
        loop {
            let recv_res = tokio::select! {
                biased;
                _ = cancel.cancelled() => break,
                res = socket.recv_from(&mut buf) => res,
            };
            let Ok((n, src_addr)) = recv_res else {
                continue;
            };
            let Some(local_info) = local_info_provider().await else {
                continue;
            };

            if let Some((pkt, _beacon, _)) = process_incoming_discovery_datagram_verified(
                &buf[..n],
                src_addr,
                &local_info.device_id,
                &store,
                &discovery_adapter,
                &log_buffer,
                ephemeral_endpoints.as_ref(),
                None,
            )
            .await
            {
                if pkt.kind == DiscoveryPacketKind::Probe
                    && local_info.peer_port > 0
                    && rate_limiter.allow(src_addr.ip())
                {
                    if let Ok(reply) =
                        serde_json::to_vec(&local_info.to_packet(DiscoveryPacketKind::Announce))
                    {
                        let _ = socket.send_to(&reply, src_addr).await;
                    }
                }

                // Asynchronously verify & promote candidate endpoint via pinned mTLS without blocking UDP loop.
                if let Some(ref v) = verifier {
                    let observed_sock = SocketAddr::new(src_addr.ip(), pkt.peer_port);
                    let is_ephemeral = is_wifi_direct_ipv4(src_addr.ip()) || pkt.direct_link;
                    if let Ok(Some(trusted)) = store.get_trusted_peer(&pkt.device_id).await {
                        let fp_matches = !trusted.revoked
                            && trusted
                                .cert_fingerprint_blake3
                                .eq_ignore_ascii_case(&pkt.cert_fingerprint_blake3);
                        let needs_update = if is_ephemeral {
                            ephemeral_endpoints.as_ref().is_some_and(|eph| {
                                eph.try_read()
                                    .map(|m| m.get(&pkt.device_id) != Some(&observed_sock))
                                    .unwrap_or(true)
                            })
                        } else {
                            trusted.endpoint_addr.as_deref() != Some(&observed_sock.to_string())
                        };
                        if fp_matches && needs_update {
                            if let Ok(permit) = verify_sem.clone().try_acquire_owned() {
                                let v_clone = Arc::clone(v);
                                let store_clone = store.clone();
                                let log_clone = log_buffer.clone();
                                let eph_clone = ephemeral_endpoints.clone();
                                let peer_id = pkt.device_id.clone();
                                tokio::spawn(async move {
                                    let _permit = permit;
                                    if v_clone.verify_peer_endpoint(&peer_id, observed_sock).await {
                                        let _ = promote_verified_trusted_endpoint(
                                            &peer_id,
                                            observed_sock,
                                            is_ephemeral,
                                            &store_clone,
                                            &log_clone,
                                            eph_clone.as_ref(),
                                        )
                                        .await;
                                    }
                                });
                            }
                        }
                    }
                }
            }
        }
    });

    Ok(handle)
}

/// Runs a single bounded on-demand UDP discovery burst (ideal for Android battery life and
/// manual "Find Devices" refreshes): sends 2 probes over `timeout` and closes the socket immediately.
pub async fn run_bounded_lan_discovery_burst(
    discovery_port: u16,
    timeout: Duration,
    local_info: LocalDiscoveryInfo,
    store: &PersistenceStore,
    discovery_adapter: &Arc<dyn DiscoveryAdapter>,
    log_buffer: &Arc<RuntimeLogBuffer>,
    extra_probe_targets: &[SocketAddr],
) -> Result<DiscoveryRunSummary, CoreError> {
    run_bounded_lan_discovery_burst_verified(
        discovery_port,
        timeout,
        local_info,
        store,
        discovery_adapter,
        log_buffer,
        None,
        None,
        extra_probe_targets,
    )
    .await
}

/// Variant of [`run_bounded_lan_discovery_burst`] that keeps Direct Link (`192.168.49.0/24`)
/// updates in `ephemeral_endpoints` rather than overwriting persisted SQLite endpoints.
#[allow(clippy::too_many_arguments)]
pub async fn run_bounded_lan_discovery_burst_with_ephemeral(
    discovery_port: u16,
    timeout: Duration,
    local_info: LocalDiscoveryInfo,
    store: &PersistenceStore,
    discovery_adapter: &Arc<dyn DiscoveryAdapter>,
    log_buffer: &Arc<RuntimeLogBuffer>,
    ephemeral_endpoints: Option<&EphemeralPeerEndpoints>,
    extra_probe_targets: &[SocketAddr],
) -> Result<DiscoveryRunSummary, CoreError> {
    run_bounded_lan_discovery_burst_verified(
        discovery_port,
        timeout,
        local_info,
        store,
        discovery_adapter,
        log_buffer,
        ephemeral_endpoints,
        None,
        extra_probe_targets,
    )
    .await
}

/// Runs a bounded UDP discovery burst and verifies any changed trusted-peer endpoints over pinned
/// mTLS via `verifier` before persisting them (ADR-0010 D4).
#[allow(clippy::too_many_arguments)]
pub async fn run_bounded_lan_discovery_burst_verified(
    discovery_port: u16,
    timeout: Duration,
    local_info: LocalDiscoveryInfo,
    store: &PersistenceStore,
    discovery_adapter: &Arc<dyn DiscoveryAdapter>,
    log_buffer: &Arc<RuntimeLogBuffer>,
    ephemeral_endpoints: Option<&EphemeralPeerEndpoints>,
    verifier: Option<&dyn TrustedEndpointVerifier>,
    extra_probe_targets: &[SocketAddr],
) -> Result<DiscoveryRunSummary, CoreError> {
    // Bind ephemeral port (0) so bursts never collide with an active responder on the same host,
    // while replies arrive directly back at this socket's source port.
    let socket = bind_discovery_udp_socket(0, false)?;
    let probe_bytes = serde_json::to_vec(&local_info.to_packet(DiscoveryPacketKind::Probe))
        .map_err(|e| {
            CoreError::new(
                ErrorCode::InternalFailure,
                format!("Failed to serialize discovery probe: {e}"),
            )
        })?;

    let mut known_addrs = collect_known_peer_addrs(store).await;
    known_addrs.extend_from_slice(extra_probe_targets);
    let interfaces = enumerate_local_ipv4_interfaces();
    let targets = build_probe_targets_for_interfaces(discovery_port, &known_addrs, &interfaces);

    send_probe_on_all_interfaces(&socket, &probe_bytes, discovery_port, &targets, &interfaces)
        .await;

    let start = Instant::now();
    let deadline = start + timeout;
    let second_probe_at = start + Duration::from_millis(600);
    let mut sent_second_probe = false;

    let mut discovered_map: BTreeMap<DeviceId, PeerDiscoveryBeacon> = BTreeMap::new();
    let mut candidates: BTreeMap<DeviceId, (SocketAddr, bool)> = BTreeMap::new();
    let mut trusted_updated = 0usize;
    let mut rate_limiter = ProbeReplyRateLimiter::new();
    let mut buf = [0u8; MAX_DISCOVERY_PACKET_BYTES];

    loop {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        if !sent_second_probe && now >= second_probe_at {
            sent_second_probe = true;
            send_probe_on_all_interfaces(
                &socket,
                &probe_bytes,
                discovery_port,
                &targets,
                &interfaces,
            )
            .await;
        }

        let next_wakeup = if !sent_second_probe && second_probe_at < deadline {
            second_probe_at.saturating_duration_since(now)
        } else {
            deadline.saturating_duration_since(now)
        };

        let recv_res = tokio::time::timeout(next_wakeup, socket.recv_from(&mut buf)).await;
        let Ok(Ok((n, src_addr))) = recv_res else {
            continue;
        };

        if let Some((pkt, beacon, _)) = process_incoming_discovery_datagram_verified(
            &buf[..n],
            src_addr,
            &local_info.device_id,
            store,
            discovery_adapter,
            log_buffer,
            ephemeral_endpoints,
            None,
        )
        .await
        {
            if let Ok(Some(trusted)) = store.get_trusted_peer(&pkt.device_id).await {
                if !trusted.revoked
                    && trusted
                        .cert_fingerprint_blake3
                        .eq_ignore_ascii_case(&pkt.cert_fingerprint_blake3)
                {
                    let observed_sock = SocketAddr::new(src_addr.ip(), pkt.peer_port);
                    let is_ephemeral = is_wifi_direct_ipv4(src_addr.ip()) || pkt.direct_link;
                    candidates.insert(pkt.device_id.clone(), (observed_sock, is_ephemeral));
                }
            }
            discovered_map.insert(beacon.device_id.clone(), beacon);
            // If another peer sent a Probe during our burst window, reply cleanly (rate-limited)
            if pkt.kind == DiscoveryPacketKind::Probe
                && local_info.peer_port > 0
                && rate_limiter.allow(src_addr.ip())
            {
                if let Ok(reply) =
                    serde_json::to_vec(&local_info.to_packet(DiscoveryPacketKind::Announce))
                {
                    let _ = socket.send_to(&reply, src_addr).await;
                }
            }
        }
    }

    // Verify all candidate trusted endpoints over pinned mTLS after UDP collection finishes.
    if let Some(v) = verifier {
        for (peer_id, (candidate_sock, is_ephemeral)) in candidates {
            let needs_update = if is_ephemeral {
                ephemeral_endpoints.is_some_and(|eph| {
                    eph.try_read()
                        .map(|m| m.get(&peer_id) != Some(&candidate_sock))
                        .unwrap_or(true)
                })
            } else {
                store
                    .get_trusted_peer(&peer_id)
                    .await
                    .ok()
                    .flatten()
                    .is_some_and(|p| p.endpoint_addr.as_deref() != Some(&candidate_sock.to_string()))
            };
            if needs_update && v.verify_peer_endpoint(&peer_id, candidate_sock).await {
                if promote_verified_trusted_endpoint(
                    &peer_id,
                    candidate_sock,
                    is_ephemeral,
                    store,
                    log_buffer,
                    ephemeral_endpoints,
                )
                .await
                {
                    trusted_updated += 1;
                }
            }
        }
    }

    let ifaces_summary = if interfaces.is_empty() {
        "default-route".to_string()
    } else {
        interfaces
            .iter()
            .map(|i| i.ip.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    };
    log_buffer.push(
        "INFO",
        "discovery",
        format!(
            "LAN discovery burst on UDP {discovery_port} via [{ifaces_summary}] ({} target(s)) finished: found {} peer(s), updated {} trusted endpoint(s)",
            targets.len(),
            discovered_map.len(),
            trusted_updated
        ),
    );

    Ok(DiscoveryRunSummary {
        discovery_port,
        peers_discovered: discovered_map.into_values().collect(),
        trusted_endpoints_updated: trusted_updated,
    })
}

async fn collect_known_peer_addrs(store: &PersistenceStore) -> Vec<SocketAddr> {
    let Ok(peers) = store.list_trusted_peers().await else {
        return Vec::new();
    };
    peers
        .into_iter()
        .filter(|p| !p.revoked)
        .filter_map(|p| p.endpoint_addr)
        .filter_map(|addr| addr.parse::<SocketAddr>().ok())
        .collect()
}
