use chrono::{DateTime, FixedOffset, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;
use thiserror::Error;
use uuid::Uuid;

macro_rules! define_id {
    ($name:ident, $prefix:literal) => {
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
        #[serde(transparent)]
        pub struct $name(pub String);

        impl $name {
            pub fn generate() -> Self {
                Self(format!("{}_{}", $prefix, Uuid::new_v4().simple()))
            }

            pub fn new(raw: impl Into<String>) -> Result<Self, CoreError> {
                let s = raw.into();
                validate_identifier(&s, stringify!($name))?;
                Ok(Self(s))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                &self.0
            }
        }
    };
}

pub fn validate_identifier(value: &str, kind: &str) -> Result<(), CoreError> {
    if value.is_empty() || value.len() > 128 {
        return Err(CoreError::new(
            ErrorCode::ValidationError,
            format!("{kind} must be between 1 and 128 characters"),
        ));
    }
    if !value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':' | '.'))
    {
        return Err(CoreError::new(
            ErrorCode::ValidationError,
            format!("{kind} contains invalid characters"),
        ));
    }
    Ok(())
}

define_id!(DeviceId, "dev");
define_id!(CollectionId, "col");
define_id!(FileId, "fil");
define_id!(ScanRunId, "scn");
define_id!(VersionId, "ver");
define_id!(SpoolObjectId, "spl");
define_id!(ContractId, "ctr");
define_id!(MappingId, "map");
define_id!(DeliveryId, "dlv");
define_id!(ArchiveEntryId, "arc");
define_id!(SessionId, "ses");
define_id!(AuditEventId, "aud");
define_id!(TokenId, "tok");
define_id!(MigrationJobId, "mig");
define_id!(RefreshRequestId, "rfr");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum TargetPlatform {
    Ubuntu,
    Windows,
    MacOs,
    Android,
}

impl TargetPlatform {
    pub fn current() -> Self {
        #[cfg(target_os = "android")]
        {
            Self::Android
        }
        #[cfg(target_os = "windows")]
        {
            Self::Windows
        }
        #[cfg(target_os = "macos")]
        {
            Self::MacOs
        }
        #[cfg(not(any(target_os = "android", target_os = "windows", target_os = "macos")))]
        {
            Self::Ubuntu
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum DigestAlgorithm {
    Blake3,
}

impl DigestAlgorithm {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Blake3 => "blake3",
        }
    }
}

impl fmt::Display for DigestAlgorithm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct ContentDigest {
    pub algorithm: DigestAlgorithm,
    pub value: String,
}

impl ContentDigest {
    pub fn blake3_from_bytes(bytes: &[u8]) -> Self {
        let hash = blake3::hash(bytes);
        Self {
            algorithm: DigestAlgorithm::Blake3,
            value: hash.to_hex().to_string(),
        }
    }

    pub fn from_parts(algorithm: DigestAlgorithm, hex_value: impl Into<String>) -> Result<Self, CoreError> {
        let value = hex_value.into().to_ascii_lowercase();
        match algorithm {
            DigestAlgorithm::Blake3 => {
                if value.len() != 64 || !value.chars().all(|c| c.is_ascii_hexdigit()) {
                    return Err(CoreError::new(
                        ErrorCode::ValidationError,
                        "BLAKE3 digest must be exactly 64 hexadecimal characters",
                    ));
                }
            }
        }
        Ok(Self { algorithm, value })
    }

    pub fn parse_prefixed(input: &str) -> Result<Self, CoreError> {
        let (alg, hex) = input.split_once(':').ok_or_else(|| {
            CoreError::new(
                ErrorCode::ValidationError,
                "Digest must have explicit algorithm prefix '<alg>:<hex>'",
            )
        })?;
        let algorithm = match alg {
            "blake3" => DigestAlgorithm::Blake3,
            _ => {
                return Err(CoreError::new(
                    ErrorCode::UnsupportedCapability,
                    format!("Unsupported digest algorithm: {alg}"),
                ))
            }
        };
        Self::from_parts(algorithm, hex)
    }

    pub fn to_prefixed_string(&self) -> String {
        format!("{}:{}", self.algorithm.as_str(), self.value)
    }

    pub fn short_suffix(&self, len: usize) -> &str {
        let bounded = len.clamp(6, self.value.len());
        &self.value[..bounded]
    }
}

impl fmt::Display for ContentDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.algorithm.as_str(), self.value)
    }
}

pub struct StreamingHasher {
    inner: blake3::Hasher,
    bytes_hashed: u64,
}

impl StreamingHasher {
    pub fn new() -> Self {
        Self {
            inner: blake3::Hasher::new(),
            bytes_hashed: 0,
        }
    }

    pub fn update(&mut self, chunk: &[u8]) {
        self.inner.update(chunk);
        self.bytes_hashed += chunk.len() as u64;
    }

    pub fn bytes_hashed(&self) -> u64 {
        self.bytes_hashed
    }

    pub fn finalize(self) -> (ContentDigest, u64) {
        let hash = self.inner.finalize();
        (
            ContentDigest {
                algorithm: DigestAlgorithm::Blake3,
                value: hash.to_hex().to_string(),
            },
            self.bytes_hashed,
        )
    }
}

impl Default for StreamingHasher {
    fn default() -> Self {
        Self::new()
    }
}

/// Structured, stable error codes required by Section 16.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    Unauthorized,
    UnsupportedCapability,
    MissingPermission,
    UnavailableSource,
    InvalidMetadata,
    SourceChanged,
    InsufficientSpace,
    ContractMismatch,
    PeerUnavailable,
    IntegrityFailure,
    ValidationError,
    NotFound,
    Conflict,
    Revoked,
    Cancelled,
    InternalFailure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ErrorDisposition {
    /// Transient failure eligible for bounded exponential backoff with jitter.
    Retryable,
    /// User-action error; remains visible instead of retrying indefinitely.
    UserActionRequired,
    /// Permanent protocol or validation error for the attempted operation.
    Terminal,
}

impl ErrorCode {
    pub fn default_disposition(&self) -> ErrorDisposition {
        match self {
            Self::UnavailableSource | Self::SourceChanged | Self::PeerUnavailable => {
                ErrorDisposition::Retryable
            }
            Self::Unauthorized
            | Self::UnsupportedCapability
            | Self::MissingPermission
            | Self::InsufficientSpace
            | Self::ContractMismatch
            | Self::Revoked => ErrorDisposition::UserActionRequired,
            Self::InvalidMetadata
            | Self::IntegrityFailure
            | Self::ValidationError
            | Self::NotFound
            | Self::Conflict
            | Self::Cancelled
            | Self::InternalFailure => ErrorDisposition::Terminal,
        }
    }
}

#[derive(Debug, Clone, Error, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[error("[{code:?}] {message}")]
pub struct CoreError {
    pub code: ErrorCode,
    pub disposition: ErrorDisposition,
    pub message: String,
}

impl CoreError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            disposition: code.default_disposition(),
            message: message.into(),
        }
    }

    pub fn with_disposition(
        code: ErrorCode,
        disposition: ErrorDisposition,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code,
            disposition,
            message: message.into(),
        }
    }

    pub fn is_retryable(&self) -> bool {
        self.disposition == ErrorDisposition::Retryable
    }
}

impl From<sqlx::Error> for CoreError {
    fn from(err: sqlx::Error) -> Self {
        Self::new(
            ErrorCode::InternalFailure,
            format!("Database operation failed: {err}"),
        )
    }
}

impl From<std::io::Error> for CoreError {
    fn from(err: std::io::Error) -> Self {
        use std::io::ErrorKind;
        let code = match err.kind() {
            ErrorKind::PermissionDenied => ErrorCode::MissingPermission,
            ErrorKind::NotFound => ErrorCode::NotFound,
            ErrorKind::AlreadyExists => ErrorCode::Conflict,
            ErrorKind::StorageFull => ErrorCode::InsufficientSpace,
            ErrorKind::TimedOut
            | ErrorKind::ConnectionRefused
            | ErrorKind::ConnectionReset
            | ErrorKind::ConnectionAborted
            | ErrorKind::NotConnected => ErrorCode::PeerUnavailable,
            _ => ErrorCode::InternalFailure,
        };
        Self::new(code, format!("I/O error ({:?})", err.kind()))
    }
}

/// Bounded exponential backoff with jitter for retryable errors (Section 16).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct BackoffPolicy {
    pub initial_delay_ms: u64,
    pub max_delay_ms: u64,
    pub max_attempts: u32,
    pub multiplier: f64,
}

impl Default for BackoffPolicy {
    fn default() -> Self {
        Self {
            initial_delay_ms: 250,
            max_delay_ms: 30_000,
            max_attempts: 8,
            multiplier: 2.0,
        }
    }
}

impl BackoffPolicy {
    pub fn delay_for_attempt(&self, attempt: u32, jitter_seed: u64) -> Option<Duration> {
        if attempt == 0 || attempt > self.max_attempts {
            return None;
        }
        let exp = (attempt - 1).min(16) as i32;
        let base = (self.initial_delay_ms as f64 * self.multiplier.powi(exp))
            .min(self.max_delay_ms as f64) as u64;
        // Deterministic bounded jitter in [75%, 100%] of base delay
        let quarter = (base / 4).max(1);
        let jitter = jitter_seed % (quarter + 1);
        let millis = base.saturating_sub(quarter).saturating_add(jitter);
        Some(Duration::from_millis(millis.max(1)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum DurabilityGuarantee {
    /// No final path exposes partially received bytes.
    AtomicVisibility,
    /// Content and recovery records are fsynced/durable across power loss before commit ack.
    PowerLossDurable,
    /// Target supports post-write read-back verification before commit.
    ReadBackVerified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum CaseSensitivity {
    CaseSensitive,
    CaseInsensitivePreserving,
    CaseInsensitive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum UnicodeNormalizationPolicy {
    Preserve,
    Nfc,
    Nfd,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct TargetNamingPolicy {
    pub case_sensitivity: CaseSensitivity,
    pub unicode_normalization: UnicodeNormalizationPolicy,
    pub max_component_bytes: usize,
    pub max_relative_path_bytes: usize,
    pub reject_windows_reserved_names: bool,
    pub reject_trailing_dots_and_spaces: bool,
}

impl Default for TargetNamingPolicy {
    /// Portable cross-platform safe policy suitable for Linux, Windows, macOS, and Android.
    fn default() -> Self {
        Self {
            case_sensitivity: CaseSensitivity::CaseInsensitivePreserving,
            unicode_normalization: UnicodeNormalizationPolicy::Nfc,
            max_component_bytes: 200,
            max_relative_path_bytes: 1024,
            reject_windows_reserved_names: true,
            reject_trailing_dots_and_spaces: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ScanOutcome {
    Complete,
    Partial,
    Unavailable,
    PermissionDenied,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum AvailabilityState {
    Available,
    Unavailable,
    PermissionDenied,
    Disappeared,
    Missed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ObservationEventType {
    Discovered,
    Modified,
    PathChanged,
    Disappeared,
    AccessStateChanged,
    Captured,
    CaptureMissed,
}

/// Configurable per-contract mapping behavior when a file is renamed/moved with unchanged content (Section 18).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum RenameHandlingPolicy {
    /// Renames or moves the previously synced file on the receiver when content is unchanged.
    #[default]
    RenameExisting,
    /// Creates a new logical archive entry (reusing stored content bytes where applicable).
    CreateNewEntry,
    /// Records a provenance event only without creating a duplicate logical archive entry.
    ProvenanceEventOnly,
}

/// Explicit contract option for whether existing source files or only post-activation changes are included (Section 18).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SelectionStartMode {
    #[default]
    IncludeExisting,
    FromActivation,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(tag = "policy", content = "value", rename_all = "snake_case")]
pub enum MissingMetadataPolicy {
    UseFallbackField(String),
    RouteToFallbackDir(String),
    DeferWithReason(String),
    RejectWithReason(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(tag = "policy", content = "zone", rename_all = "snake_case")]
pub enum NaiveTimestampPolicy {
    AssumeUtc,
    AssumeTimezone(String),
    TreatAsMissing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum PublicationState {
    Receiving,
    Verified,
    Publishing,
    Committed,
    Failed,
}

impl PublicationState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Receiving => "receiving",
            Self::Verified => "verified",
            Self::Publishing => "publishing",
            Self::Committed => "committed",
            Self::Failed => "failed",
        }
    }

    pub fn parse(s: &str) -> Result<Self, CoreError> {
        match s {
            "receiving" => Ok(Self::Receiving),
            "verified" => Ok(Self::Verified),
            "publishing" => Ok(Self::Publishing),
            "committed" => Ok(Self::Committed),
            "failed" => Ok(Self::Failed),
            other => Err(CoreError::new(
                ErrorCode::ValidationError,
                format!("Unknown publication state: {other}"),
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ContractState {
    Proposed,
    TargetApproved,
    NeedsConfirmation,
    Active,
    Rejected,
    Expired,
    Paused,
    Revoked,
    SuspendedCapabilityLoss,
}

impl ContractState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Proposed => "proposed",
            Self::TargetApproved => "target_approved",
            Self::NeedsConfirmation => "needs_confirmation",
            Self::Active => "active",
            Self::Rejected => "rejected",
            Self::Expired => "expired",
            Self::Paused => "paused",
            Self::Revoked => "revoked",
            Self::SuspendedCapabilityLoss => "suspended_capability_loss",
        }
    }

    pub fn parse(s: &str) -> Result<Self, CoreError> {
        match s {
            "proposed" => Ok(Self::Proposed),
            "target_approved" => Ok(Self::TargetApproved),
            "needs_confirmation" => Ok(Self::NeedsConfirmation),
            "active" => Ok(Self::Active),
            "rejected" => Ok(Self::Rejected),
            "expired" => Ok(Self::Expired),
            "paused" => Ok(Self::Paused),
            "revoked" => Ok(Self::Revoked),
            "suspended_capability_loss" => Ok(Self::SuspendedCapabilityLoss),
            other => Err(CoreError::new(
                ErrorCode::ValidationError,
                format!("Unknown contract state: {other}"),
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum DeliveryState {
    Pending,
    Offered,
    Transferring,
    Committed,
    DeferredMetadata,
    SuspendedUserAction,
    FailedTerminal,
    SkippedMissing,
}

impl DeliveryState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Offered => "offered",
            Self::Transferring => "transferring",
            Self::Committed => "committed",
            Self::DeferredMetadata => "deferred_metadata",
            Self::SuspendedUserAction => "suspended_user_action",
            Self::FailedTerminal => "failed_terminal",
            Self::SkippedMissing => "skipped_missing",
        }
    }

    pub fn parse(s: &str) -> Result<Self, CoreError> {
        match s {
            "pending" => Ok(Self::Pending),
            "offered" => Ok(Self::Offered),
            "transferring" => Ok(Self::Transferring),
            "committed" => Ok(Self::Committed),
            "deferred_metadata" => Ok(Self::DeferredMetadata),
            "suspended_user_action" => Ok(Self::SuspendedUserAction),
            "failed_terminal" => Ok(Self::FailedTerminal),
            "skipped_missing" => Ok(Self::SkippedMissing),
            other => Err(CoreError::new(
                ErrorCode::ValidationError,
                format!("Unknown delivery state: {other}"),
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct SchedulePolicy {
    pub scan_interval_secs: u64,
    pub max_spool_bytes: u64,
    pub min_archive_free_bytes: u64,
    pub capture_enabled: bool,
    pub delivery_enabled: bool,
}

impl Default for SchedulePolicy {
    fn default() -> Self {
        Self {
            scan_interval_secs: 300,
            max_spool_bytes: 2 * 1024 * 1024 * 1024, // 2 GiB default spool quota
            min_archive_free_bytes: 512 * 1024 * 1024, // 512 MiB minimum free target space
            capture_enabled: true,
            delivery_enabled: true,
        }
    }
}

/// Verified live reachability state of a trusted peer tracked by `orcsync-core` (ADR-0008).
/// UDP 42024 beacons MUST NOT promote a peer to `OnlineWifi`; only verified mTLS contacts do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum PeerReachabilityState {
    #[default]
    Unknown,
    OnlineWifi,
    OnlineDirect,
    Offline,
    AuthFailed,
}

/// Phase of an outgoing contract sync run managed by the core scheduler (ADR-0008).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SyncRunPhase {
    #[default]
    Idle,
    Scanning,
    Uploading,
    Retrying,
    WaitingForWifi,
    Completed,
    Failed,
}

/// Host network transport reported to `orcsync-core` (ADR-0008).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum NetworkTransportKind {
    #[default]
    None,
    Wifi,
    Ethernet,
    DirectLink,
}

/// Persistent configuration for the core-owned background sync scheduler and watchers (ADR-0008).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct SchedulerConfig {
    pub auto_sync_enabled: bool,
    pub full_reconcile_interval_secs: u64,
    pub watcher_debounce_ms: u64,
    #[serde(default)]
    pub allow_background_lan_discovery: bool,
}

impl Default for SchedulerConfig {
    fn default() -> Self {
        Self {
            auto_sync_enabled: true,
            full_reconcile_interval_secs: 900,
            watcher_debounce_ms: 1500,
            allow_background_lan_discovery: false,
        }
    }
}

/// Live snapshot of the core-owned background sync scheduler (ADR-0008).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct SchedulerStatusSummary {
    pub auto_sync_enabled: bool,
    pub active_sync_count: usize,
    pub watcher_active_collections: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_reconcile_at: Option<DateTime<Utc>>,
}

/// Timestamp value preserving whether an explicit timezone offset was present (Section 9).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum PreservedTimestamp {
    /// RFC 3339 timestamp with explicit offset (e.g. `2026-11-15T19:33:25+01:00`).
    WithOffset(DateTime<FixedOffset>),
    /// Naive ISO 8601 local timestamp without offset (`YYYY-MM-DDTHH:MM:SS`).
    NaiveIso(String),
}

impl PreservedTimestamp {
    pub fn from_utc(dt: DateTime<Utc>) -> Self {
        Self::WithOffset(dt.into())
    }
}

/// Provenance of an extracted metadata value (Section 6, 7, 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum MetadataProvenance {
    FilesystemMtime,
    FilesystemCreated,
    ExifCaptureTime,
    ExifCameraModel,
    MediaContainerCreationTime,
    ProviderSupplied,
    ConfiguredFallback,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct MetadataFieldValue {
    pub provenance: MetadataProvenance,
    pub extractor_version: u32,
    pub timestamp: Option<PreservedTimestamp>,
    pub text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct ExtractedMetadata {
    pub extractor_version: u32,
    pub detected_mime: Option<String>,
    pub container_format: Option<String>,
    pub fields: BTreeMap<String, MetadataFieldValue>,
    pub extraction_warnings: Vec<String>,
}

/// Lifecycle status of a receiver-local destination/structure migration job (ADR-0002).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum MigrationJobStatus {
    Validating,
    OutOfSync,
    Migrating,
    Completed,
    CompletedWithMissing,
    Failed,
    Cancelled,
    Superseded,
}

impl MigrationJobStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Validating => "validating",
            Self::OutOfSync => "out_of_sync",
            Self::Migrating => "migrating",
            Self::Completed => "completed",
            Self::CompletedWithMissing => "completed_with_missing",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::Superseded => "superseded",
        }
    }

    pub fn parse(s: &str) -> Result<Self, CoreError> {
        match s {
            "validating" => Ok(Self::Validating),
            "out_of_sync" => Ok(Self::OutOfSync),
            "migrating" => Ok(Self::Migrating),
            "completed" => Ok(Self::Completed),
            "completed_with_missing" => Ok(Self::CompletedWithMissing),
            "failed" => Ok(Self::Failed),
            "cancelled" => Ok(Self::Cancelled),
            "superseded" => Ok(Self::Superseded),
            other => Err(CoreError::new(
                ErrorCode::ValidationError,
                format!("Unknown migration job status: {other}"),
            )),
        }
    }

    pub fn is_active(&self) -> bool {
        matches!(self, Self::Validating | Self::Migrating)
    }
}

/// Classification assigned to a saved file entry during out-of-sync validation (ADR-0002 D2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum MigrationItemClassification {
    AlreadyInPlace,
    Movable,
    Missing,
    Conflict,
    Unroutable,
}

impl MigrationItemClassification {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::AlreadyInPlace => "already_in_place",
            Self::Movable => "movable",
            Self::Missing => "missing",
            Self::Conflict => "conflict",
            Self::Unroutable => "unroutable",
        }
    }

    pub fn parse(s: &str) -> Result<Self, CoreError> {
        match s {
            "already_in_place" => Ok(Self::AlreadyInPlace),
            "movable" => Ok(Self::Movable),
            "missing" => Ok(Self::Missing),
            "conflict" => Ok(Self::Conflict),
            "unroutable" => Ok(Self::Unroutable),
            other => Err(CoreError::new(
                ErrorCode::ValidationError,
                format!("Unknown migration item classification: {other}"),
            )),
        }
    }
}

/// Durable execution state of a single item in a migration job (ADR-0002 D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum MigrationItemState {
    Planned,
    Copying,
    VerifiedAtTarget,
    LedgerUpdated,
    Completed,
    SkippedMissing,
    SkippedUnroutable,
    Failed,
    Acknowledged,
}

impl MigrationItemState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Copying => "copying",
            Self::VerifiedAtTarget => "verified_at_target",
            Self::LedgerUpdated => "ledger_updated",
            Self::Completed => "completed",
            Self::SkippedMissing => "skipped_missing",
            Self::SkippedUnroutable => "skipped_unroutable",
            Self::Failed => "failed",
            Self::Acknowledged => "acknowledged",
        }
    }

    pub fn parse(s: &str) -> Result<Self, CoreError> {
        match s {
            "planned" => Ok(Self::Planned),
            "copying" => Ok(Self::Copying),
            "verified_at_target" => Ok(Self::VerifiedAtTarget),
            "ledger_updated" => Ok(Self::LedgerUpdated),
            "completed" => Ok(Self::Completed),
            "skipped_missing" => Ok(Self::SkippedMissing),
            "skipped_unroutable" => Ok(Self::SkippedUnroutable),
            "failed" => Ok(Self::Failed),
            "acknowledged" => Ok(Self::Acknowledged),
            other => Err(CoreError::new(
                ErrorCode::ValidationError,
                format!("Unknown migration item state: {other}"),
            )),
        }
    }
}

/// Receiver-local file collision & version update policy (ADR-0006 D1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum CollisionPolicy {
    /// Leave existing file untouched; save incoming file with sortable `_YYYYMMDDHHMMSS` suffix.
    AddTimestamp,
    /// Archive previous tracked file with `_YYYYMMDDHHMMSS` suffix and publish incoming file at canonical path.
    RenameAndReplace,
    /// Replace existing tracked file from the same contract in place (falls back to `AddTimestamp` for unrelated files).
    #[default]
    Replace,
}

impl CollisionPolicy {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::AddTimestamp => "add_timestamp",
            Self::RenameAndReplace => "rename_and_replace",
            Self::Replace => "replace",
        }
    }

    pub fn parse(s: &str) -> Result<Self, CoreError> {
        match s {
            "add_timestamp" => Ok(Self::AddTimestamp),
            "rename_and_replace" => Ok(Self::RenameAndReplace),
            "replace" => Ok(Self::Replace),
            other => Err(CoreError::new(
                ErrorCode::ValidationError,
                format!("Unknown collision policy: {other}"),
            )),
        }
    }
}

/// Lifecycle state of an `archive_entries` ledger record (ADR-0006 D1/D2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ArchiveEntryState {
    #[default]
    Active,
    Superseded,
    MissingAcknowledged,
}

impl ArchiveEntryState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Superseded => "superseded",
            Self::MissingAcknowledged => "missing_acknowledged",
        }
    }

    pub fn parse(s: &str) -> Result<Self, CoreError> {
        match s {
            "active" => Ok(Self::Active),
            "superseded" => Ok(Self::Superseded),
            "missing_acknowledged" => Ok(Self::MissingAcknowledged),
            other => Err(CoreError::new(
                ErrorCode::ValidationError,
                format!("Unknown archive entry state: {other}"),
            )),
        }
    }
}

/// Spatial direction of an item in the persistent Sync Feed (ADR-0006 D5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SyncFeedDirection {
    Incoming,
    Outgoing,
    System,
}

impl SyncFeedDirection {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Incoming => "incoming",
            Self::Outgoing => "outgoing",
            Self::System => "system",
        }
    }

    pub fn parse(s: &str) -> Result<Self, CoreError> {
        match s {
            "incoming" => Ok(Self::Incoming),
            "outgoing" => Ok(Self::Outgoing),
            "system" => Ok(Self::System),
            other => Err(CoreError::new(
                ErrorCode::ValidationError,
                format!("Unknown sync feed direction: {other}"),
            )),
        }
    }
}

/// Visual severity of a persistent Sync Feed event (ADR-0006 D5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SyncFeedSeverity {
    Info,
    Success,
    Warning,
    Error,
}

impl SyncFeedSeverity {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Success => "success",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }

    pub fn parse(s: &str) -> Result<Self, CoreError> {
        match s {
            "info" => Ok(Self::Info),
            "success" => Ok(Self::Success),
            "warning" => Ok(Self::Warning),
            "error" => Ok(Self::Error),
            other => Err(CoreError::new(
                ErrorCode::ValidationError,
                format!("Unknown sync feed severity: {other}"),
            )),
        }
    }
}

/// Action lifecycle state of a persistent Sync Feed event (ADR-0006 D5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SyncFeedActionState {
    #[default]
    None,
    Open,
    Resolved,
    Dismissed,
}

impl SyncFeedActionState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Open => "open",
            Self::Resolved => "resolved",
            Self::Dismissed => "dismissed",
        }
    }

    pub fn parse(s: &str) -> Result<Self, CoreError> {
        match s {
            "none" => Ok(Self::None),
            "open" => Ok(Self::Open),
            "resolved" => Ok(Self::Resolved),
            "dismissed" => Ok(Self::Dismissed),
            other => Err(CoreError::new(
                ErrorCode::ValidationError,
                format!("Unknown sync feed action state: {other}"),
            )),
        }
    }
}

/// Query filter for `QuerySyncFeed` (ADR-0006 D5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SyncFeedFilter {
    #[default]
    All,
    NeedsAttention,
    Incoming,
    Outgoing,
}

/// Lifecycle status of an optional receiver-initiated Refresh request (ADR-0002 D5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum RefreshRequestStatus {
    QueuedForPeer,
    Requested,
    InProgress,
    Completed,
    CompletedPartial,
    Failed,
    Rejected,
}

impl RefreshRequestStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::QueuedForPeer => "queued_for_peer",
            Self::Requested => "requested",
            Self::InProgress => "in_progress",
            Self::Completed => "completed",
            Self::CompletedPartial => "completed_partial",
            Self::Failed => "failed",
            Self::Rejected => "rejected",
        }
    }

    pub fn parse(s: &str) -> Result<Self, CoreError> {
        match s {
            "queued_for_peer" => Ok(Self::QueuedForPeer),
            "requested" => Ok(Self::Requested),
            "in_progress" => Ok(Self::InProgress),
            "completed" => Ok(Self::Completed),
            "completed_partial" => Ok(Self::CompletedPartial),
            "failed" => Ok(Self::Failed),
            "rejected" => Ok(Self::Rejected),
            other => Err(CoreError::new(
                ErrorCode::ValidationError,
                format!("Unknown refresh request status: {other}"),
            )),
        }
    }
}

/// Per-item status within a contract Refresh request (ADR-0002 D5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum RefreshItemState {
    Pending,
    Available,
    Transferring,
    Refreshed,
    MissingOnSender,
    ModifiedOnSender,
    Failed,
}

impl RefreshItemState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Available => "available",
            Self::Transferring => "transferring",
            Self::Refreshed => "refreshed",
            Self::MissingOnSender => "missing_on_sender",
            Self::ModifiedOnSender => "modified_on_sender",
            Self::Failed => "failed",
        }
    }

    pub fn parse(s: &str) -> Result<Self, CoreError> {
        match s {
            "pending" => Ok(Self::Pending),
            "available" => Ok(Self::Available),
            "transferring" => Ok(Self::Transferring),
            "refreshed" => Ok(Self::Refreshed),
            "missing_on_sender" => Ok(Self::MissingOnSender),
            "modified_on_sender" => Ok(Self::ModifiedOnSender),
            "failed" => Ok(Self::Failed),
            other => Err(CoreError::new(
                ErrorCode::ValidationError,
                format!("Unknown refresh item state: {other}"),
            )),
        }
    }
}

/// RFC 8785 (JCS) Canonical JSON encoding for deterministic contract & manifest digests (Section 12).
pub fn canonical_json_string<T: Serialize>(value: &T) -> Result<String, CoreError> {
    let json_val = serde_json::to_value(value).map_err(|e| {
        CoreError::new(
            ErrorCode::ValidationError,
            format!("Failed to convert value to JSON for canonicalization: {e}"),
        )
    })?;
    let mut out = String::new();
    write_canonical_value(&json_val, &mut out)?;
    Ok(out)
}

pub fn canonical_json_digest<T: Serialize>(value: &T) -> Result<ContentDigest, CoreError> {
    let canonical = canonical_json_string(value)?;
    Ok(ContentDigest::blake3_from_bytes(canonical.as_bytes()))
}

fn write_canonical_value(value: &Value, out: &mut String) -> Result<(), CoreError> {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                out.push_str(&i.to_string());
            } else if let Some(u) = n.as_u64() {
                out.push_str(&u.to_string());
            } else {
                return Err(CoreError::new(
                    ErrorCode::ValidationError,
                    "Floating point numbers are not permitted in constrained canonical schema",
                ));
            }
        }
        Value::String(s) => {
            write_canonical_string(s, out);
        }
        Value::Array(arr) => {
            out.push('[');
            for (idx, item) in arr.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                write_canonical_value(item, out)?;
            }
            out.push(']');
        }
        Value::Object(map) => {
            // RFC 8785 Section 3.2.3: Sort object properties lexicographically by UTF-16 code units.
            let mut entries: Vec<(&String, &Value)> = map.iter().collect();
            entries.sort_by(|(a, _), (b, _)| a.encode_utf16().cmp(b.encode_utf16()));
            out.push('{');
            for (idx, (k, v)) in entries.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                write_canonical_string(k, out);
                out.push(':');
                write_canonical_value(v, out)?;
            }
            out.push('}');
        }
    }
    Ok(())
}

fn write_canonical_string(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{0009}' => out.push_str("\\t"),
            '\u{000A}' => out.push_str("\\n"),
            '\u{000C}' => out.push_str("\\f"),
            '\u{000D}' => out.push_str("\\r"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}
