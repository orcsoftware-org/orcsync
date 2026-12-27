use crate::domain::{ContentDigest, CoreError, DeviceId, ErrorCode};
use crate::persistence::{PersistenceStore, TrustedPeerRecord};
use crate::platform::CredentialStore;
use base64::Engine;
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use rand::RngCore;
use rcgen::{CertificateParams, DistinguishedName, DnType, KeyPair, SanType};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{verify_tls12_signature, verify_tls13_signature, CryptoProvider};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::{DigitallySignedStruct, DistinguishedName as RustlsDn, Error as TlsError, SignatureScheme};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::BufReader;
use std::sync::{Arc, Mutex, RwLock as StdRwLock};

const CRED_KEY_DEVICE_CERT_PEM: &str = "device_identity_cert_pem";
const CRED_KEY_DEVICE_KEY_PEM: &str = "device_identity_key_pem";
const SETTING_KEY_NODE_IDENTITY: &str = "node_identity";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct NodeIdentityMetadata {
    pub device_id: DeviceId,
    pub display_name: String,
    pub cert_fingerprint_blake3: String,
    pub key_generation: u64,
}

#[derive(Debug, Clone)]
pub struct DeviceIdentity {
    pub metadata: NodeIdentityMetadata,
    pub cert_pem: String,
    pub private_key_pem: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct PairingOffer {
    pub device_id: DeviceId,
    pub display_name: String,
    pub cert_pem: String,
    pub cert_fingerprint_blake3: String,
    pub endpoint_addr: Option<String>,
}

/// Compact PEM-less pairing v2 offer (ADR-0001 D2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct PairingOfferV2 {
    pub version: u32,
    pub device_id: DeviceId,
    pub display_name: String,
    pub endpoint_addr: String,
    pub cert_fingerprint_blake3: String,
    pub pairing_token: String,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum PendingPairingMode {
    QrToken,
    LanSas,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum PendingPairingStatus {
    Pending,
    Approved,
    Rejected,
    Expired,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct PendingPairingRequest {
    pub request_id: String,
    pub mode: PendingPairingMode,
    pub peer_device_id: DeviceId,
    pub peer_display_name: String,
    pub peer_cert_pem: String,
    pub peer_cert_fingerprint_blake3: String,
    pub peer_endpoint_addr: Option<String>,
    pub sas_code: String,
    pub status: PendingPairingStatus,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

pub const MAX_QR_FAILED_ATTEMPTS: u32 = 10;
pub const MAX_PENDING_PAIRING_REQUESTS: usize = 16;
pub const MAX_TOTAL_PAIRING_RECORDS: usize = 64;
pub const PENDING_PAIRING_TTL_SECS: i64 = 120;
pub const MAX_PAIRING_CERT_DER_BYTES: usize = 8 * 1024;
pub const MAX_PAIRING_DISPLAY_NAME_CHARS: usize = 64;

/// Validates and trims a peer display name received over untrusted pairing endpoints (ADR-0010 D2).
pub fn validate_pairing_display_name(raw: &str) -> Result<String, CoreError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CoreError::new(
            ErrorCode::ValidationError,
            "Device display name cannot be empty",
        ));
    }
    if trimmed.chars().count() > MAX_PAIRING_DISPLAY_NAME_CHARS {
        return Err(CoreError::new(
            ErrorCode::ValidationError,
            format!(
                "Device display name exceeds maximum length ({MAX_PAIRING_DISPLAY_NAME_CHARS} characters)"
            ),
        ));
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err(CoreError::new(
            ErrorCode::ValidationError,
            "Device display name contains control characters",
        ));
    }
    Ok(trimmed.to_string())
}

struct ActiveQrSession {
    token_b64: String,
    expires_at: DateTime<Utc>,
    consumed: bool,
    failed_attempts: u32,
}

struct PairingSessionState {
    active_qr: Option<ActiveQrSession>,
    pairing_window_expires_at: Option<DateTime<Utc>>,
    pending_requests: HashMap<String, PendingPairingRequest>,
}

/// Ephemeral in-memory manager for single-use QR pairing tokens and pending pairing approvals (ADR-0001 D2, ADR-0010 D2).
#[derive(Default)]
pub struct PairingSessionManager {
    inner: Mutex<Option<PairingSessionState>>,
}

impl PairingSessionManager {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(Some(PairingSessionState {
                active_qr: None,
                pairing_window_expires_at: None,
                pending_requests: HashMap::new(),
            })),
        }
    }

    fn with_state<F, R>(&self, f: F) -> R
    where
        F: FnOnce(&mut PairingSessionState) -> R,
    {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let state = guard.get_or_insert_with(|| PairingSessionState {
            active_qr: None,
            pairing_window_expires_at: None,
            pending_requests: HashMap::new(),
        });
        f(state)
    }

    pub fn start_qr_session(
        &self,
        identity: &DeviceIdentity,
        endpoint_addr: String,
        ttl_secs: u64,
    ) -> PairingOfferV2 {
        let mut raw_token = [0u8; 16];
        rand::rngs::OsRng.fill_bytes(&mut raw_token);
        let token_b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(raw_token);
        let ttl = ttl_secs.clamp(30, 1800) as i64;
        let expires_at = Utc::now() + ChronoDuration::seconds(ttl);

        self.with_state(|st| {
            st.active_qr = Some(ActiveQrSession {
                token_b64: token_b64.clone(),
                expires_at,
                consumed: false,
                failed_attempts: 0,
            });
            st.pairing_window_expires_at = Some(expires_at);
        });

        PairingOfferV2 {
            version: 2,
            device_id: identity.metadata.device_id.clone(),
            display_name: identity.metadata.display_name.clone(),
            endpoint_addr,
            cert_fingerprint_blake3: identity.metadata.cert_fingerprint_blake3.clone(),
            pairing_token: token_b64,
            expires_at,
        }
    }

    pub fn cancel_qr_session(&self) {
        self.with_state(|st| {
            st.active_qr = None;
            st.pairing_window_expires_at = None;
        });
    }

    /// Returns true while an explicit pairing window is open on this device (ADR-0010 D2).
    pub fn is_pairing_window_open(&self) -> bool {
        self.with_state(|st| match st.pairing_window_expires_at {
            Some(exp) if Utc::now() <= exp => true,
            Some(_) => {
                st.pairing_window_expires_at = None;
                false
            }
            None => false,
        })
    }

    /// Verifies a scanner's channel-bound QR proof in constant time and burns the single-use token
    /// ONLY after verification succeeds (ADR-0010 D2). Invalid attempts do not burn a valid session
    /// until `MAX_QR_FAILED_ATTEMPTS` is reached.
    pub fn consume_and_verify_qr_token(
        &self,
        host_fp: &str,
        scanner_fp: &str,
        proof_hex: &str,
    ) -> Result<(), CoreError> {
        self.with_state(|st| {
            let Some(session) = st.active_qr.as_mut() else {
                return Err(CoreError::new(
                    ErrorCode::Unauthorized,
                    "No active pairing QR session on this device",
                ));
            };
            if session.consumed || Utc::now() > session.expires_at {
                st.active_qr = None;
                return Err(CoreError::new(
                    ErrorCode::Unauthorized,
                    "Pairing QR code has expired or was already used",
                ));
            }
            if !verify_pairing_v2_proof(&session.token_b64, host_fp, scanner_fp, proof_hex) {
                session.failed_attempts = session.failed_attempts.saturating_add(1);
                if session.failed_attempts >= MAX_QR_FAILED_ATTEMPTS {
                    st.active_qr = None;
                }
                return Err(CoreError::new(
                    ErrorCode::Unauthorized,
                    "Invalid pairing proof",
                ));
            }
            session.consumed = true;
            st.active_qr = None;
            Ok(())
        })
    }

    pub fn register_pending_request(
        &self,
        mut req: PendingPairingRequest,
    ) -> Result<PendingPairingRequest, CoreError> {
        self.with_state(|st| {
            let now = Utc::now();
            st.pending_requests.retain(|_, v| v.expires_at > now);

            // Deduplicate: a peer may hold at most 1 active Pending slot per certificate fingerprint.
            st.pending_requests.retain(|_, v| {
                !(v.status == PendingPairingStatus::Pending
                    && v.peer_cert_fingerprint_blake3
                        .eq_ignore_ascii_case(&req.peer_cert_fingerprint_blake3))
            });

            let active_pending = st
                .pending_requests
                .values()
                .filter(|v| v.status == PendingPairingStatus::Pending)
                .count();
            if active_pending >= MAX_PENDING_PAIRING_REQUESTS {
                return Err(CoreError::new(
                    ErrorCode::ValidationError,
                    "Too many pending pairing requests; please approve or decline existing requests first",
                ));
            }

            // Cap total map size (including recently approved/rejected entries) to prevent unbounded growth.
            while st.pending_requests.len() >= MAX_TOTAL_PAIRING_RECORDS {
                let oldest_non_pending = st
                    .pending_requests
                    .iter()
                    .filter(|(_, v)| v.status != PendingPairingStatus::Pending)
                    .min_by_key(|(_, v)| v.created_at)
                    .map(|(k, _)| k.clone());
                if let Some(k) = oldest_non_pending {
                    st.pending_requests.remove(&k);
                } else {
                    break;
                }
            }

            let max_expiry = now + ChronoDuration::seconds(PENDING_PAIRING_TTL_SECS);
            if req.expires_at > max_expiry {
                req.expires_at = max_expiry;
            }
            st.pending_requests
                .insert(req.request_id.clone(), req.clone());
            Ok(req)
        })
    }

    pub fn list_pending_requests(&self) -> Vec<PendingPairingRequest> {
        self.with_state(|st| {
            let now = Utc::now();
            for v in st.pending_requests.values_mut() {
                if v.status == PendingPairingStatus::Pending && v.expires_at <= now {
                    v.status = PendingPairingStatus::Expired;
                }
            }
            let mut items: Vec<_> = st
                .pending_requests
                .values()
                .filter(|v| v.status == PendingPairingStatus::Pending)
                .cloned()
                .collect();
            items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
            items
        })
    }

    pub fn get_request_status(&self, request_id: &str) -> Option<PendingPairingStatus> {
        self.with_state(|st| {
            let req = st.pending_requests.get_mut(request_id)?;
            if req.status == PendingPairingStatus::Pending && req.expires_at <= Utc::now() {
                req.status = PendingPairingStatus::Expired;
            }
            Some(req.status)
        })
    }

    /// Returns the pairing request status only if `peer_fp` matches the certificate fingerprint
    /// of the peer that initiated the request (ADR-0010 D2).
    pub fn get_request_status_for_peer(
        &self,
        request_id: &str,
        peer_fp: &str,
    ) -> Option<PendingPairingStatus> {
        self.with_state(|st| {
            let req = st.pending_requests.get_mut(request_id)?;
            if !req
                .peer_cert_fingerprint_blake3
                .eq_ignore_ascii_case(peer_fp)
            {
                return None;
            }
            if req.status == PendingPairingStatus::Pending && req.expires_at <= Utc::now() {
                req.status = PendingPairingStatus::Expired;
            }
            Some(req.status)
        })
    }

    pub fn get_pending_request(&self, request_id: &str) -> Option<PendingPairingRequest> {
        self.with_state(|st| st.pending_requests.get(request_id).cloned())
    }

    pub fn mark_approved(&self, request_id: &str) -> Result<PendingPairingRequest, CoreError> {
        self.with_state(|st| {
            let req = st.pending_requests.get_mut(request_id).ok_or_else(|| {
                CoreError::new(ErrorCode::NotFound, "Pairing request not found or expired")
            })?;
            if req.status == PendingPairingStatus::Pending && req.expires_at <= Utc::now() {
                req.status = PendingPairingStatus::Expired;
            }
            if req.status != PendingPairingStatus::Pending {
                return Err(CoreError::new(
                    ErrorCode::ValidationError,
                    format!("Pairing request is no longer pending ({:?})", req.status),
                ));
            }
            req.status = PendingPairingStatus::Approved;
            Ok(req.clone())
        })
    }

    pub fn mark_rejected(&self, request_id: &str) -> Result<(), CoreError> {
        self.with_state(|st| {
            let req = st.pending_requests.get_mut(request_id).ok_or_else(|| {
                CoreError::new(ErrorCode::NotFound, "Pairing request not found or expired")
            })?;
            req.status = PendingPairingStatus::Rejected;
            Ok(())
        })
    }
}

/// Converts a DER-encoded X.509 certificate into standard PEM text.
pub fn cert_der_to_pem(der: &[u8]) -> String {
    let b64 = base64::engine::general_purpose::STANDARD.encode(der);
    let mut pem = String::from("-----BEGIN CERTIFICATE-----\n");
    for chunk in b64.as_bytes().chunks(64) {
        if let Ok(line) = std::str::from_utf8(chunk) {
            pem.push_str(line);
            pem.push('\n');
        }
    }
    pem.push_str("-----END CERTIFICATE-----\n");
    pem
}

/// Computes the channel-bound keyed-BLAKE3 proof for pairing v2 QR handshakes (ADR-0001 D2).
pub fn compute_pairing_v2_proof(token_b64: &str, host_fp: &str, scanner_fp: &str) -> String {
    let mut key_hasher = blake3::Hasher::new();
    key_hasher.update(b"orcsync-pair-v2-key:");
    key_hasher.update(token_b64.as_bytes());
    let key: [u8; 32] = *key_hasher.finalize().as_bytes();

    let mut mac_hasher = blake3::Hasher::new_keyed(&key);
    mac_hasher.update(b"orcsync-pair-v2:");
    mac_hasher.update(host_fp.to_ascii_lowercase().as_bytes());
    mac_hasher.update(b":");
    mac_hasher.update(scanner_fp.to_ascii_lowercase().as_bytes());
    mac_hasher.finalize().to_hex().to_string()
}

/// Constant-time verification of a pairing v2 channel-bound proof.
pub fn verify_pairing_v2_proof(
    token_b64: &str,
    host_fp: &str,
    scanner_fp: &str,
    candidate_hex: &str,
) -> bool {
    let expected_hex = compute_pairing_v2_proof(token_b64, host_fp, scanner_fp);
    let Ok(expected) = blake3::Hash::from_hex(&expected_hex) else {
        return false;
    };
    let Ok(candidate) = blake3::Hash::from_hex(candidate_hex.trim()) else {
        return false;
    };
    // blake3::Hash::eq uses constant-time comparison
    expected == candidate
}

/// Derives a symmetric 6-digit Short Authentication String (SAS) from two peer certificate fingerprints.
/// Both peers always derive the exact same `NNN • NNN` string regardless of connection direction.
pub fn compute_sas_code(fp_a: &str, fp_b: &str) -> String {
    let a = fp_a.trim().to_ascii_lowercase();
    let b = fp_b.trim().to_ascii_lowercase();
    let (first, second) = if a <= b { (a, b) } else { (b, a) };
    let mut h = blake3::Hasher::new();
    h.update(b"orcsync-sas-v2:");
    h.update(first.as_bytes());
    h.update(b":");
    h.update(second.as_bytes());
    let digest = h.finalize();
    let bytes = digest.as_bytes();
    let num = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) % 1_000_000;
    format!("{:03} • {:03}", num / 1000, num % 1000)
}

/// Computes the canonical BLAKE3 hex fingerprint of the first X.509 certificate in `cert_pem`.
pub fn certificate_pem_fingerprint_blake3(cert_pem: &str) -> Result<String, CoreError> {
    let certs = parse_certs_from_pem(cert_pem)?;
    let first = certs.first().ok_or_else(|| {
        CoreError::new(ErrorCode::ValidationError, "No certificate found in PEM")
    })?;
    Ok(ContentDigest::blake3_from_bytes(first.as_ref()).value)
}

pub fn parse_certs_from_pem(cert_pem: &str) -> Result<Vec<CertificateDer<'static>>, CoreError> {
    let mut reader = BufReader::new(cert_pem.as_bytes());
    let certs: Result<Vec<CertificateDer<'static>>, _> =
        rustls_pemfile::certs(&mut reader).collect();
    let list = certs.map_err(|e| {
        CoreError::new(
            ErrorCode::ValidationError,
            format!("Invalid certificate PEM: {e}"),
        )
    })?;
    if list.is_empty() {
        return Err(CoreError::new(
            ErrorCode::ValidationError,
            "PEM contained zero certificates",
        ));
    }
    Ok(list)
}

pub fn parse_private_key_from_pem(key_pem: &str) -> Result<PrivateKeyDer<'static>, CoreError> {
    let mut reader = BufReader::new(key_pem.as_bytes());
    rustls_pemfile::private_key(&mut reader)
        .map_err(|e| {
            CoreError::new(
                ErrorCode::ValidationError,
                format!("Invalid private key PEM: {e}"),
            )
        })?
        .ok_or_else(|| CoreError::new(ErrorCode::ValidationError, "No private key found in PEM"))
}

fn generate_self_signed_device_cert(
    device_id: &DeviceId,
    display_name: &str,
) -> Result<(String, String, String), CoreError> {
    let key_pair = KeyPair::generate().map_err(|e| {
        CoreError::new(
            ErrorCode::InternalFailure,
            format!("Failed to generate key pair: {e}"),
        )
    })?;
    let mut params = CertificateParams::default();
    let mut dn = DistinguishedName::new();
    dn.push(DnType::CommonName, device_id.as_str());
    dn.push(DnType::OrganizationName, display_name);
    params.distinguished_name = dn;
    params.subject_alt_names = vec![SanType::DnsName(
        format!("{}.orcsync.local", device_id.as_str())
            .try_into()
            .map_err(|e| {
                CoreError::new(ErrorCode::ValidationError, format!("Invalid SAN DNS: {e}"))
            })?,
    )];

    let cert = params.self_signed(&key_pair).map_err(|e| {
        CoreError::new(
            ErrorCode::InternalFailure,
            format!("Failed to sign device certificate: {e}"),
        )
    })?;
    let cert_pem = cert.pem();
    let key_pem = key_pair.serialize_pem();
    let fp = ContentDigest::blake3_from_bytes(cert.der().as_ref()).value;
    Ok((cert_pem, key_pem, fp))
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct ClientConfigCacheKey {
    local_cert_fingerprint: String,
    local_key_generation: u64,
    peer_device_id: String,
    peer_cert_fingerprint: String,
}

pub struct IdentityManager {
    store: PersistenceStore,
    credentials: Arc<dyn CredentialStore>,
    client_config_cache: StdRwLock<HashMap<ClientConfigCacheKey, Arc<rustls::ClientConfig>>>,
    pairing_server_config_cache: StdRwLock<Option<(String, u64, Arc<rustls::ServerConfig>)>>,
}

impl IdentityManager {
    pub fn new(store: PersistenceStore, credentials: Arc<dyn CredentialStore>) -> Self {
        Self {
            store,
            credentials,
            client_config_cache: StdRwLock::new(HashMap::new()),
            pairing_server_config_cache: StdRwLock::new(None),
        }
    }

    pub fn credentials(&self) -> &Arc<dyn CredentialStore> {
        &self.credentials
    }

    fn invalidate_all_tls_caches(&self) {
        if let Ok(mut cache) = self.client_config_cache.write() {
            cache.clear();
        }
        if let Ok(mut srv_cache) = self.pairing_server_config_cache.write() {
            *srv_cache = None;
        }
    }

    fn invalidate_peer_client_cache(&self, peer_device_id: &DeviceId) {
        if let Ok(mut cache) = self.client_config_cache.write() {
            cache.retain(|k, _| k.peer_device_id != peer_device_id.as_str());
        }
    }

    /// Loads or initializes the node's device identity and mTLS keypair (Section 10).
    pub async fn ensure_identity(
        &self,
        preferred_device_id: Option<DeviceId>,
        display_name: &str,
    ) -> Result<DeviceIdentity, CoreError> {
        if let Some(meta) = self
            .store
            .get_node_setting::<NodeIdentityMetadata>(SETTING_KEY_NODE_IDENTITY)
            .await?
        {
            if let (Some(cert_bytes), Some(key_bytes)) = (
                self.credentials.get_secret(CRED_KEY_DEVICE_CERT_PEM).await?,
                self.credentials.get_secret(CRED_KEY_DEVICE_KEY_PEM).await?,
            ) {
                let cert_pem = String::from_utf8(cert_bytes).map_err(|_| {
                    CoreError::new(ErrorCode::InternalFailure, "Corrupt stored cert PEM")
                })?;
                let private_key_pem = String::from_utf8(key_bytes).map_err(|_| {
                    CoreError::new(ErrorCode::InternalFailure, "Corrupt stored key PEM")
                })?;
                return Ok(DeviceIdentity {
                    metadata: meta,
                    cert_pem,
                    private_key_pem,
                });
            }
        }

        let device_id = preferred_device_id.unwrap_or_else(DeviceId::generate);
        let (cert_pem, private_key_pem, fp) =
            generate_self_signed_device_cert(&device_id, display_name)?;

        self.credentials
            .put_secret(CRED_KEY_DEVICE_CERT_PEM, cert_pem.as_bytes())
            .await?;
        self.credentials
            .put_secret(CRED_KEY_DEVICE_KEY_PEM, private_key_pem.as_bytes())
            .await?;

        let metadata = NodeIdentityMetadata {
            device_id,
            display_name: display_name.to_string(),
            cert_fingerprint_blake3: fp,
            key_generation: 1,
        };
        self.store
            .set_node_setting(SETTING_KEY_NODE_IDENTITY, &metadata)
            .await?;

        Ok(DeviceIdentity {
            metadata,
            cert_pem,
            private_key_pem,
        })
    }

    /// Updates the local device's human-friendly display name without rotating its TLS keypair.
    pub async fn update_display_name(&self, new_name: &str) -> Result<DeviceIdentity, CoreError> {
        let trimmed = new_name.trim();
        if trimmed.is_empty() || trimmed.len() > 100 {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                "Display name must be between 1 and 100 characters",
            ));
        }
        let mut current = self.ensure_identity(None, trimmed).await?;
        current.metadata.display_name = trimmed.to_string();
        self.store
            .set_node_setting(SETTING_KEY_NODE_IDENTITY, &current.metadata)
            .await?;
        self.store
            .append_audit_event(
                "identity",
                "update_display_name",
                "local_admin",
                &serde_json::json!({ "display_name": trimmed }),
            )
            .await?;
        Ok(current)
    }

    /// Rotates the local device TLS keypair and increments `key_generation` (Section 5 & 10).
    pub async fn rotate_device_credentials(&self) -> Result<DeviceIdentity, CoreError> {
        let current = self.ensure_identity(None, "orcsync-node").await?;
        let (cert_pem, private_key_pem, fp) = generate_self_signed_device_cert(
            &current.metadata.device_id,
            &current.metadata.display_name,
        )?;
        self.credentials
            .put_secret(CRED_KEY_DEVICE_CERT_PEM, cert_pem.as_bytes())
            .await?;
        self.credentials
            .put_secret(CRED_KEY_DEVICE_KEY_PEM, private_key_pem.as_bytes())
            .await?;
        let metadata = NodeIdentityMetadata {
            device_id: current.metadata.device_id,
            display_name: current.metadata.display_name,
            cert_fingerprint_blake3: fp.clone(),
            key_generation: current.metadata.key_generation + 1,
        };
        self.store
            .set_node_setting(SETTING_KEY_NODE_IDENTITY, &metadata)
            .await?;
        self.store
            .append_audit_event(
                "identity",
                "rotate_device_credentials",
                "local_admin",
                &serde_json::json!({
                    "key_generation": metadata.key_generation,
                    "new_fingerprint": fp,
                }),
            )
            .await?;
        self.invalidate_all_tls_caches();
        Ok(DeviceIdentity {
            metadata,
            cert_pem,
            private_key_pem,
        })
    }

    /// Replaces the stored device TLS certificate & private key from a validated backup
    /// and invalidates all cached TLS configurations.
    pub async fn restore_identity_credentials(
        &self,
        cert_pem: &str,
        key_pem: &str,
    ) -> Result<(), CoreError> {
        let _ = certificate_pem_fingerprint_blake3(cert_pem)?;
        let _ = parse_private_key_from_pem(key_pem)?;
        self.credentials
            .put_secret(CRED_KEY_DEVICE_CERT_PEM, cert_pem.as_bytes())
            .await?;
        self.credentials
            .put_secret(CRED_KEY_DEVICE_KEY_PEM, key_pem.as_bytes())
            .await?;
        self.invalidate_all_tls_caches();
        Ok(())
    }

    pub fn create_pairing_offer(
        &self,
        identity: &DeviceIdentity,
        endpoint_addr: Option<String>,
    ) -> PairingOffer {
        PairingOffer {
            device_id: identity.metadata.device_id.clone(),
            display_name: identity.metadata.display_name.clone(),
            cert_pem: identity.cert_pem.clone(),
            cert_fingerprint_blake3: identity.metadata.cert_fingerprint_blake3.clone(),
            endpoint_addr,
        }
    }

    /// Explicitly pairs a peer after verifying the out-of-band BLAKE3 certificate fingerprint (Section 10, ADR-0010 D1).
    pub async fn approve_and_pair_peer(
        &self,
        offer: &PairingOffer,
        expected_fingerprint_blake3: &str,
        actor: &str,
    ) -> Result<TrustedPeerRecord, CoreError> {
        let computed_fp = certificate_pem_fingerprint_blake3(&offer.cert_pem)?;
        if !computed_fp.eq_ignore_ascii_case(expected_fingerprint_blake3)
            || !computed_fp.eq_ignore_ascii_case(&offer.cert_fingerprint_blake3)
        {
            return Err(CoreError::new(
                ErrorCode::Unauthorized,
                "Peer certificate fingerprint does not match out-of-band verification fingerprint",
            ));
        }
        if let Ok(Some(local)) = self
            .store
            .get_node_setting::<NodeIdentityMetadata>(SETTING_KEY_NODE_IDENTITY)
            .await
        {
            if local.device_id == offer.device_id {
                return Err(CoreError::new(
                    ErrorCode::ValidationError,
                    "Cannot pair a device claiming this device's own ID",
                ));
            }
        }
        if let Some(existing) = self.store.get_trusted_peer(&offer.device_id).await? {
            if !existing.revoked
                && !existing
                    .cert_fingerprint_blake3
                    .eq_ignore_ascii_case(&computed_fp)
            {
                return Err(CoreError::new(
                    ErrorCode::Unauthorized,
                    "A trusted device with this ID already exists using a different security key. Remove the existing device first before pairing again.",
                ));
            }
        }

        let record = TrustedPeerRecord {
            device_id: offer.device_id.clone(),
            display_name: offer.display_name.clone(),
            local_alias: None,
            cert_pem: offer.cert_pem.clone(),
            cert_fingerprint_blake3: computed_fp.clone(),
            endpoint_addr: offer.endpoint_addr.clone(),
            paired_at: Utc::now(),
            revoked: false,
            capabilities_json: None,
            capabilities_generation: 0,
        };
        self.store.upsert_trusted_peer(&record).await?;
        self.invalidate_peer_client_cache(&record.device_id);
        self.store
            .append_audit_event(
                "trust",
                "pair_peer",
                actor,
                &serde_json::json!({
                    "peer_device_id": record.device_id,
                    "fingerprint_blake3": computed_fp,
                }),
            )
            .await?;
        Ok(record)
    }

    pub async fn revoke_peer_trust(
        &self,
        peer_device_id: &DeviceId,
        actor: &str,
    ) -> Result<(), CoreError> {
        let mut peer = self
            .store
            .get_trusted_peer(peer_device_id)
            .await?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::NotFound,
                    format!("Trusted peer {peer_device_id} not found"),
                )
            })?;
        peer.revoked = true;
        self.store.upsert_trusted_peer(&peer).await?;
        self.invalidate_peer_client_cache(peer_device_id);
        self.store
            .append_audit_event(
                "trust",
                "revoke_peer",
                actor,
                &serde_json::json!({ "peer_device_id": peer_device_id }),
            )
            .await?;
        Ok(())
    }

    /// Permanently removes a peer record whose trust has already been revoked.
    /// Does not touch committed archive entries or files on disk.
    pub async fn delete_revoked_peer(
        &self,
        peer_device_id: &DeviceId,
        actor: &str,
    ) -> Result<(), CoreError> {
        let peer = self
            .store
            .get_trusted_peer(peer_device_id)
            .await?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::NotFound,
                    format!("Trusted peer {peer_device_id} not found"),
                )
            })?;
        if !peer.revoked {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                "Remove trust for this device before deleting it",
            ));
        }
        self.store.delete_trusted_peer(peer_device_id).await?;
        self.invalidate_peer_client_cache(peer_device_id);
        self.store
            .append_audit_event(
                "trust",
                "delete_revoked_peer",
                actor,
                &serde_json::json!({
                    "peer_device_id": peer_device_id,
                    "display_name": peer.display_name,
                }),
            )
            .await?;
        Ok(())
    }

    /// Builds a `rustls::ServerConfig` that enforces mutual TLS against non-revoked paired peers.
    pub async fn build_mtls_server_config(
        &self,
        identity: &DeviceIdentity,
    ) -> Result<Arc<rustls::ServerConfig>, CoreError> {
        let peers = self
            .store
            .list_trusted_peers()
            .await?
            .into_iter()
            .filter(|p| !p.revoked)
            .collect::<Vec<_>>();
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let verifier = Arc::new(PinnedPeerClientVerifier {
            trusted_peers: peers,
            provider: provider.clone(),
        });
        let cert_chain = parse_certs_from_pem(&identity.cert_pem)?;
        let priv_key = parse_private_key_from_pem(&identity.private_key_pem)?;

        let config = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|e| CoreError::new(ErrorCode::InternalFailure, format!("TLS error: {e}")))?
            .with_client_cert_verifier(verifier)
            .with_single_cert(cert_chain, priv_key)
            .map_err(|e| {
                CoreError::new(
                    ErrorCode::InternalFailure,
                    format!("Invalid server TLS cert/key: {e}"),
                )
            })?;
        Ok(Arc::new(config))
    }

    /// Builds a `rustls::ServerConfig` that requires a valid TLS client certificate (proving key possession)
    /// and accepts both trusted peers and unpaired clients (strictly partitioned to pairing-only frames post-handshake).
    pub async fn build_pairing_aware_server_config(
        &self,
        identity: &DeviceIdentity,
    ) -> Result<Arc<rustls::ServerConfig>, CoreError> {
        if let Ok(cache) = self.pairing_server_config_cache.read() {
            if let Some((fp, key_gen, cfg)) = cache.as_ref() {
                if *fp == identity.metadata.cert_fingerprint_blake3
                    && *key_gen == identity.metadata.key_generation
                {
                    return Ok(Arc::clone(cfg));
                }
            }
        }

        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let verifier = Arc::new(AnyKeyPossessionClientVerifier {
            provider: provider.clone(),
        });
        let cert_chain = parse_certs_from_pem(&identity.cert_pem)?;
        let priv_key = parse_private_key_from_pem(&identity.private_key_pem)?;

        let config = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|e| CoreError::new(ErrorCode::InternalFailure, format!("TLS error: {e}")))?
            .with_client_cert_verifier(verifier)
            .with_single_cert(cert_chain, priv_key)
            .map_err(|e| {
                CoreError::new(
                    ErrorCode::InternalFailure,
                    format!("Invalid server TLS cert/key: {e}"),
                )
            })?;
        let arc_cfg = Arc::new(config);
        if let Ok(mut cache) = self.pairing_server_config_cache.write() {
            *cache = Some((
                identity.metadata.cert_fingerprint_blake3.clone(),
                identity.metadata.key_generation,
                Arc::clone(&arc_cfg),
            ));
        }
        Ok(arc_cfg)
    }

    /// Builds a `rustls::ClientConfig` pinned directly to an expected server certificate BLAKE3 fingerprint
    /// (used for pairing v2 QR handshakes and status polling before the peer is stored in `trusted_peers`).
    pub fn build_pinned_fingerprint_client_config(
        &self,
        identity: &DeviceIdentity,
        expected_server_fingerprint_blake3: &str,
    ) -> Result<Arc<rustls::ClientConfig>, CoreError> {
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let verifier = Arc::new(PinnedPeerServerVerifier {
            expected_fingerprint_blake3: expected_server_fingerprint_blake3.to_string(),
            provider: provider.clone(),
        });
        let cert_chain = parse_certs_from_pem(&identity.cert_pem)?;
        let priv_key = parse_private_key_from_pem(&identity.private_key_pem)?;

        let config = rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|e| CoreError::new(ErrorCode::InternalFailure, format!("TLS error: {e}")))?
            .dangerous()
            .with_custom_certificate_verifier(verifier)
            .with_client_auth_cert(cert_chain, priv_key)
            .map_err(|e| {
                CoreError::new(
                    ErrorCode::InternalFailure,
                    format!("Invalid client TLS cert/key: {e}"),
                )
            })?;
        Ok(Arc::new(config))
    }

    /// Builds an ephemeral TLS `ClientConfig` for LAN discovery SAS pairing (authenticity verified out-of-band via 6-digit SAS).
    pub fn build_ephemeral_pairing_client_config(
        &self,
        identity: &DeviceIdentity,
    ) -> Result<Arc<rustls::ClientConfig>, CoreError> {
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let verifier = Arc::new(EphemeralPairingServerVerifier {
            provider: provider.clone(),
        });
        let cert_chain = parse_certs_from_pem(&identity.cert_pem)?;
        let priv_key = parse_private_key_from_pem(&identity.private_key_pem)?;

        let config = rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|e| CoreError::new(ErrorCode::InternalFailure, format!("TLS error: {e}")))?
            .dangerous()
            .with_custom_certificate_verifier(verifier)
            .with_client_auth_cert(cert_chain, priv_key)
            .map_err(|e| {
                CoreError::new(
                    ErrorCode::InternalFailure,
                    format!("Invalid client TLS cert/key: {e}"),
                )
            })?;
        Ok(Arc::new(config))
    }

    /// Builds a `rustls::ClientConfig` that presents our client certificate and pins the target peer's certificate.
    pub async fn build_mtls_client_config(
        &self,
        identity: &DeviceIdentity,
        target_peer_id: &DeviceId,
    ) -> Result<Arc<rustls::ClientConfig>, CoreError> {
        let peer = self
            .store
            .get_trusted_peer(target_peer_id)
            .await?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::Unauthorized,
                    format!("Target peer {target_peer_id} is not paired"),
                )
            })?;
        if peer.revoked {
            return Err(CoreError::new(
                ErrorCode::Revoked,
                format!("Target peer {target_peer_id} trust is revoked"),
            ));
        }

        let cache_key = ClientConfigCacheKey {
            local_cert_fingerprint: identity.metadata.cert_fingerprint_blake3.clone(),
            local_key_generation: identity.metadata.key_generation,
            peer_device_id: target_peer_id.as_str().to_string(),
            peer_cert_fingerprint: peer.cert_fingerprint_blake3.clone(),
        };
        if let Ok(cache) = self.client_config_cache.read() {
            if let Some(cfg) = cache.get(&cache_key) {
                return Ok(Arc::clone(cfg));
            }
        }

        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let verifier = Arc::new(PinnedPeerServerVerifier {
            expected_fingerprint_blake3: peer.cert_fingerprint_blake3,
            provider: provider.clone(),
        });
        let cert_chain = parse_certs_from_pem(&identity.cert_pem)?;
        let priv_key = parse_private_key_from_pem(&identity.private_key_pem)?;

        let config = rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|e| CoreError::new(ErrorCode::InternalFailure, format!("TLS error: {e}")))?
            .dangerous()
            .with_custom_certificate_verifier(verifier)
            .with_client_auth_cert(cert_chain, priv_key)
            .map_err(|e| {
                CoreError::new(
                    ErrorCode::InternalFailure,
                    format!("Invalid client TLS cert/key: {e}"),
                )
            })?;
        let arc_cfg = Arc::new(config);
        if let Ok(mut cache) = self.client_config_cache.write() {
            if cache.len() >= 64 {
                cache.clear();
            }
            cache.insert(cache_key, Arc::clone(&arc_cfg));
        }
        Ok(arc_cfg)
    }
}

#[derive(Debug)]
struct PinnedPeerClientVerifier {
    trusted_peers: Vec<TrustedPeerRecord>,
    provider: Arc<CryptoProvider>,
}

impl ClientCertVerifier for PinnedPeerClientVerifier {
    fn root_hint_subjects(&self) -> &[RustlsDn] {
        &[]
    }

    fn client_auth_mandatory(&self) -> bool {
        true
    }

    fn verify_client_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _now: UnixTime,
    ) -> Result<ClientCertVerified, TlsError> {
        let fp = ContentDigest::blake3_from_bytes(end_entity.as_ref()).value;
        let matched = self
            .trusted_peers
            .iter()
            .any(|p| !p.revoked && p.cert_fingerprint_blake3.eq_ignore_ascii_case(&fp));
        if matched {
            Ok(ClientCertVerified::assertion())
        } else {
            Err(TlsError::General(
                "Untrusted or revoked client peer certificate".to_string(),
            ))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

#[derive(Debug)]
struct PinnedPeerServerVerifier {
    expected_fingerprint_blake3: String,
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for PinnedPeerServerVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, TlsError> {
        let fp = ContentDigest::blake3_from_bytes(end_entity.as_ref()).value;
        if fp.eq_ignore_ascii_case(&self.expected_fingerprint_blake3) {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(TlsError::General(
                "Server certificate fingerprint mismatch".to_string(),
            ))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

/// Extracts the authenticated peer's BLAKE3 certificate fingerprint from an active rustls connection.
pub fn extract_peer_cert_fingerprint<Data>(
    conn: &rustls::CommonState,
    _data: &Data,
) -> Option<String> {
    let certs = conn.peer_certificates()?;
    let first = certs.first()?;
    Some(ContentDigest::blake3_from_bytes(first.as_ref()).value)
}

/// Extracts the peer's full leaf X.509 certificate PEM directly from an active rustls connection.
pub fn extract_peer_cert_pem(conn: &rustls::CommonState) -> Option<String> {
    let certs = conn.peer_certificates()?;
    let first = certs.first()?;
    Some(cert_der_to_pem(first.as_ref()))
}

#[derive(Debug)]
struct AnyKeyPossessionClientVerifier {
    provider: Arc<CryptoProvider>,
}

impl ClientCertVerifier for AnyKeyPossessionClientVerifier {
    fn root_hint_subjects(&self) -> &[RustlsDn] {
        &[]
    }

    fn client_auth_mandatory(&self) -> bool {
        true
    }

    fn verify_client_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _now: UnixTime,
    ) -> Result<ClientCertVerified, TlsError> {
        if end_entity.as_ref().is_empty() {
            return Err(TlsError::General("Empty client certificate".to_string()));
        }
        if end_entity.as_ref().len() > MAX_PAIRING_CERT_DER_BYTES {
            return Err(TlsError::General(
                "Client certificate exceeds maximum allowed size".to_string(),
            ));
        }
        Ok(ClientCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

#[derive(Debug)]
struct EphemeralPairingServerVerifier {
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for EphemeralPairingServerVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, TlsError> {
        if end_entity.as_ref().is_empty() {
            return Err(TlsError::General("Empty server certificate".to_string()));
        }
        if end_entity.as_ref().len() > MAX_PAIRING_CERT_DER_BYTES {
            return Err(TlsError::General(
                "Server certificate exceeds maximum allowed size".to_string(),
            ));
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}
