use crate::archive::{CommitAcknowledgement, DeliveryManifestOffer, ManifestAdmissionOutcome};
use crate::contracts::{ContractDocument, ReceivingCapabilityManifest, TargetOperationalStatus};
use crate::domain::{
    ArchiveEntryId, ContentDigest, ContractId, ContractState, CoreError, DeliveryId, DeviceId,
    ErrorCode, MappingId, RefreshRequestId, SessionId,
};
use crate::identity::PendingPairingStatus;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub const MAX_PROTOCOL_FRAME_BYTES: usize = 4 * 1024 * 1024; // 4 MiB bounded frame payload
pub const DEFAULT_TRANSFER_CHUNK_BYTES: usize = 64 * 1024; // 64 KiB legacy JSON chunk size
pub const STREAM_IO_BUFFER_BYTES: usize = 256 * 1024; // 256 KiB raw binary stream buffer

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContractStateSummary {
    pub contract_id: ContractId,
    pub revision: u64,
    pub state: ContractState,
    pub document_digest: ContentDigest,
}

/// Identifies a previously committed delivery whose local copy is missing on the receiver (ADR-0002 D5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefreshItemDescriptor {
    pub original_delivery_id: DeliveryId,
    pub mapping_id: MappingId,
    pub archive_entry_id: ArchiveEntryId,
    pub expected_content_digest: ContentDigest,
    pub expected_byte_len: u64,
}

/// Sender's per-item availability assessment in response to `PeerRequest::RequestContractRefresh`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefreshItemPlanStatus {
    pub archive_entry_id: ArchiveEntryId,
    pub original_delivery_id: DeliveryId,
    /// One of `"available"`, `"missing_on_sender"`, `"modified_on_sender"`, `"rejected"`.
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// Queued refresh notice returned during `ReconcileContracts` so offline/Android senders pick up
/// pending receiver refresh requests automatically on Wi-Fi reconnect (ADR-0002 D5.2 Step 4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingRefreshNotice {
    pub refresh_request_id: RefreshRequestId,
    pub contract_id: ContractId,
    pub contract_revision: u64,
    pub contract_digest: ContentDigest,
    pub missing_items: Vec<RefreshItemDescriptor>,
}

/// Direct Link Wi-Fi Direct group credentials exchanged strictly over pinned mTLS between
/// trusted Android devices so either device can become Host with 1-tap reconnect (ADR-0005).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectLinkCredentialPair {
    pub ssid: String,
    pub passphrase: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PeerRequest {
    GetCapabilities,
    SubmitContractProposal {
        proposal: ContractDocument,
    },
    FetchContractRevision {
        contract_id: ContractId,
        revision: u64,
    },
    ConfirmContractRevision {
        contract_id: ContractId,
        revision: u64,
        confirmed_digest: ContentDigest,
    },
    /// Target pushes its completed approval directly back to the source for automatic
    /// single-step validation and machine-to-machine `ActivateAck` (ADR-0001 D3).
    PushTargetApproval {
        completed_document: ContractDocument,
        target_digest: ContentDigest,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        shared_layout_preview: Option<String>,
    },
    /// Pushes an authoritative terminal contract state change (e.g., `revoked` or `rejected`) to the peer.
    NotifyContractState {
        contract_id: ContractId,
        revision: u64,
        state: ContractState,
    },
    /// Bilaterally reconciles contract states (including tombstones of deleted disabled contracts)
    /// between two paired peers in a single round trip, and optionally advertises the sender's
    /// live listening TCP port for passive mTLS address learning.
    ReconcileContracts {
        contracts: Vec<ContractStateSummary>,
        #[serde(default)]
        sender_peer_port: Option<u16>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        direct_link_credentials: Option<DirectLinkCredentialPair>,
    },
    BeginIngestionSession {
        contract_id: ContractId,
        contract_revision: u64,
        contract_digest: ContentDigest,
    },
    OfferManifests {
        session_id: SessionId,
        manifests: Vec<DeliveryManifestOffer>,
    },
    /// High-throughput raw binary streaming frame: immediately followed on the TCP/mTLS stream
    /// by exactly `byte_len` unencoded raw file bytes, then finalized and acknowledged with a single
    /// `PeerResponse::DeliveryCommitted` (zero base64 overhead, zero per-chunk round-trip stalls).
    StreamDelivery {
        session_id: SessionId,
        delivery_id: DeliveryId,
        offset: u64,
        byte_len: u64,
    },
    /// Legacy chunked JSON+base64 transfer frame kept for backward compatibility.
    TransferChunk {
        session_id: SessionId,
        delivery_id: DeliveryId,
        offset: u64,
        #[serde(with = "base64_bytes")]
        data: Vec<u8>,
    },
    FinalizeDelivery {
        session_id: SessionId,
        delivery_id: DeliveryId,
    },
    /// Pairing v2: scanner presents channel-bound keyed-BLAKE3 proof of single-use QR token (ADR-0001 D2).
    PairV2Submit {
        device_id: DeviceId,
        display_name: String,
        proof_hex: String,
        #[serde(default)]
        sender_peer_port: Option<u16>,
    },
    /// Pairing v2: LAN-discovered peer initiates ephemeral TLS + 6-digit SAS verification.
    PairV2SasHello {
        device_id: DeviceId,
        display_name: String,
        #[serde(default)]
        sender_peer_port: Option<u16>,
    },
    /// Pairing v2: scanner polls host's 1-click approval decision for a pending pairing request.
    PairV2PollStatus {
        request_id: String,
    },
    /// Receiver requests targeted re-transfer of previously committed files missing locally (ADR-0002 D5).
    /// Strictly gated on `SelectionStartMode::IncludeExisting` and sender-verified delivery ownership.
    RequestContractRefresh {
        refresh_request_id: RefreshRequestId,
        contract_id: ContractId,
        contract_revision: u64,
        contract_digest: ContentDigest,
        missing_items: Vec<RefreshItemDescriptor>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PeerResponse {
    Capabilities {
        target_device_id: DeviceId,
        manifest: ReceivingCapabilityManifest,
        operational_status: TargetOperationalStatus,
    },
    ContractProposalRecorded {
        contract_id: ContractId,
        revision: u64,
        digest: ContentDigest,
    },
    ContractRevisionState {
        contract_id: ContractId,
        revision: u64,
        state: ContractState,
        document: ContractDocument,
        digest: ContentDigest,
        /// Optional non-binding preview string shared ONLY if receiver explicitly opted in (default None).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        shared_layout_preview: Option<String>,
    },
    ContractRevisionActivated {
        contract_id: ContractId,
        revision: u64,
        digest: ContentDigest,
    },
    TargetApprovalOutcome {
        contract_id: ContractId,
        revision: u64,
        activated: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        confirmed_digest: Option<ContentDigest>,
        state: ContractState,
    },
    ContractStateAcknowledged {
        contract_id: ContractId,
        revision: u64,
        state: ContractState,
    },
    ReconcileContractsResult {
        contracts: Vec<ContractStateSummary>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pending_refresh_requests: Vec<PendingRefreshNotice>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        direct_link_credentials: Option<DirectLinkCredentialPair>,
    },
    IngestionSessionAdmitted {
        session_id: SessionId,
    },
    ManifestAdmissionReport {
        outcomes: Vec<(DeliveryId, ManifestAdmissionOutcome)>,
    },
    ChunkReceived {
        delivery_id: DeliveryId,
        bytes_received: u64,
    },
    DeliveryCommitted {
        acknowledgement: CommitAcknowledgement,
    },
    PairV2Pending {
        request_id: String,
        sas_code: String,
        host_device_id: DeviceId,
        host_display_name: String,
    },
    PairV2Status {
        request_id: String,
        status: PendingPairingStatus,
    },
    RefreshPlanReport {
        refresh_request_id: RefreshRequestId,
        contract_id: ContractId,
        available_count: u64,
        unavailable_on_sender_count: u64,
        modified_on_sender_count: u64,
        items: Vec<RefreshItemPlanStatus>,
    },
    Error {
        error: CoreError,
    },
}

mod base64_bytes {
    use base64::Engine;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(bytes: &Vec<u8>, serializer: S) -> Result<S::Ok, S::Error> {
        let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
        serializer.serialize_str(&encoded)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
        let s = String::deserialize(deserializer)?;
        base64::engine::general_purpose::STANDARD
            .decode(s.as_bytes())
            .map_err(serde::de::Error::custom)
    }
}

/// Writes a length-prefixed JSON protocol frame with strict size bounds.
pub async fn write_frame<W, T>(writer: &mut W, msg: &T) -> Result<(), CoreError>
where
    W: AsyncWrite + Unpin,
    T: Serialize,
{
    let payload = serde_json::to_vec(msg).map_err(|e| {
        CoreError::new(
            ErrorCode::ValidationError,
            format!("Protocol frame serialization failed: {e}"),
        )
    })?;
    if payload.len() > MAX_PROTOCOL_FRAME_BYTES {
        return Err(CoreError::new(
            ErrorCode::ValidationError,
            format!(
                "Protocol frame size ({}) exceeds maximum ({MAX_PROTOCOL_FRAME_BYTES})",
                payload.len()
            ),
        ));
    }
    let len_u32 = payload.len() as u32;
    writer.write_all(&len_u32.to_be_bytes()).await?;
    writer.write_all(&payload).await?;
    writer.flush().await?;
    Ok(())
}

/// Reads a length-prefixed JSON protocol frame, rejecting oversized or malformed payloads.
pub async fn read_frame<R, T>(reader: &mut R) -> Result<Option<T>, CoreError>
where
    R: AsyncRead + Unpin,
    T: for<'de> Deserialize<'de>,
{
    let mut len_buf = [0u8; 4];
    match reader.read_exact(&mut len_buf).await {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(CoreError::from(e)),
    }
    let len = u32::from_be_bytes(len_buf) as usize;
    if len == 0 || len > MAX_PROTOCOL_FRAME_BYTES {
        return Err(CoreError::new(
            ErrorCode::ValidationError,
            format!("Malformed or oversized protocol frame length: {len}"),
        ));
    }
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf).await?;
    let parsed = serde_json::from_slice(&buf).map_err(|e| {
        CoreError::new(
            ErrorCode::ValidationError,
            format!("Malformed protocol JSON payload: {e}"),
        )
    })?;
    Ok(Some(parsed))
}

/// Writes a length-prefixed JSON protocol frame bounded by `timeout`.
pub async fn write_frame_with_timeout<W, T>(
    writer: &mut W,
    msg: &T,
    timeout: std::time::Duration,
) -> Result<(), CoreError>
where
    W: AsyncWrite + Unpin,
    T: Serialize,
{
    tokio::time::timeout(timeout, write_frame(writer, msg))
        .await
        .map_err(|_| {
            CoreError::new(
                ErrorCode::PeerUnavailable,
                "Timed out writing protocol frame to peer",
            )
        })?
}

/// Reads a length-prefixed JSON protocol frame bounded by `timeout`.
pub async fn read_frame_with_timeout<R, T>(
    reader: &mut R,
    timeout: std::time::Duration,
) -> Result<Option<T>, CoreError>
where
    R: AsyncRead + Unpin,
    T: for<'de> Deserialize<'de>,
{
    tokio::time::timeout(timeout, read_frame(reader))
        .await
        .map_err(|_| {
            CoreError::new(
                ErrorCode::PeerUnavailable,
                "Timed out reading protocol frame from peer",
            )
        })?
}
