//! Orcsync Rust Core — cross-platform autonomous file-archiving agent.
//!
//! Logical modules (Specification Section 5):
//! - [`domain`]: IDs, immutable records, BLAKE3 digests, RFC 8785 canonical JSON, error codes.
//! - [`persistence`]: SQLite WAL/FULL transactions, verified migrations, repositories, recovery state.
//! - [`platform`]: Storage, credentials, lifecycle cancellation, LAN/manual discovery, Android SAF bridge.
//! - [`observation`]: Enumeration, incremental reconciliation, atomic journal, bounded capture spool.
//! - [`metadata`]: Bounded EXIF/PNG/ISOBMFF extraction, provenance tracking, timezone policies.
//! - [`routing`]: Versioned templates, fallback rules, cross-platform naming validation, collision safety.
//! - [`contracts`]: Receiving capabilities, 4-step bilateral negotiation, RFC 8785 digest verification.
//! - [`identity`]: Device X.509 identity, out-of-band BLAKE3 pairing fingerprints, pinned mTLS.
//! - [`protocol`]: Framed peer session messages, manifests, transfer chunks, acknowledgements.
//! - [`transfer`]: Delivery planning, resumable mTLS streaming, revocation serialization, progress watermarks.
//! - [`archive`]: Crash-consistent staging -> verified -> publishing -> committed state machine & catalog recovery.
//! - [`management`]: Authenticated GUI/API commands, queries, sequenced event subscriptions, audit events.

pub mod archive;
pub mod contracts;
pub mod discovery;
pub mod domain;
pub mod ffi;
pub mod identity;
pub mod logging;
pub mod management;
pub mod metadata;
pub mod migration;
pub mod observation;
pub mod persistence;
pub mod platform;
pub mod protocol;
pub mod routing;
pub mod saf_bridge;
pub mod scheduler;
pub mod transfer;
pub mod watcher;

/// Semantic version of `orcsync-core` from `Cargo.toml`.
pub const CORE_VERSION: &str = env!("CARGO_PKG_VERSION");

use crate::management::{AuthenticatedManagementEnvelope, ManagementResponse, OrcsyncAgent};
use crate::platform::CancellationFlag;

/// Typed bridge helper for Flutter (`flutter_rust_bridge`) and Android JNI callers.
/// Accepts a JSON-serialized [`AuthenticatedManagementEnvelope`] and returns a JSON-serialized [`ManagementResponse`].
pub async fn bridge_execute_management_json(
    agent: &OrcsyncAgent,
    envelope_json: &str,
    cancel: &CancellationFlag,
) -> String {
    let parsed: Result<AuthenticatedManagementEnvelope, _> = serde_json::from_str(envelope_json);
    let response = match parsed {
        Ok(env) => agent.execute_authenticated(env, cancel).await,
        Err(e) => ManagementResponse::Error(crate::domain::CoreError::new(
            crate::domain::ErrorCode::ValidationError,
            format!("Invalid management envelope JSON: {e}"),
        )),
    };
    serde_json::to_string(&response).unwrap_or_else(|_| {
        r#"{"status":"error","code":"internal_failure","disposition":"terminal","message":"Serialization error"}"#.to_string()
    })
}

