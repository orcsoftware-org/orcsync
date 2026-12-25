mod credentials;
mod discovery;
mod local_source;
mod local_target;
mod pinned_source;
mod saf_source;
mod saf_target;
mod traits;

pub use credentials::{CredentialStore, FileCredentialStore, MemoryCredentialStore};
pub use discovery::{
    compute_directed_broadcast, detect_primary_lan_ipv4, enumerate_local_ipv4_interfaces,
    resolve_advertised_peer_addr, DiscoveryAdapter, LanAndManualDiscoveryAdapter,
    LocalIpv4Interface, PeerDiscoveryBeacon,
};
pub use local_source::LocalFilesystemSourceAdapter;
pub use local_target::{
    os_available_space_bytes, prune_empty_ancestors_under_root, publish_staged_noreplace_path,
    stat_regular_file_no_follow, stream_verify_file_digest, sync_directory_if_supported,
    try_same_fs_noreplace_link_or_move, two_step_case_only_rename, LocalFilesystemTargetAdapter,
};
pub use pinned_source::{
    build_pinned_source_files, PinnedFilesSourceAdapter, PinnedSourceFile, PinnedSourceFileInput,
};
pub use saf_source::AndroidSafSourceAdapter;
pub use saf_target::AndroidSafTargetAdapter;
pub use traits::{
    AndroidStorageProviderBridge, DurableRecoveryRecord, EnumerationResult, ProviderEntryRef,
    PublicationFaultPoint, PublishedFileStat, SameFsMoveOutcome, SourceAdapter,
    SourceCapabilities, SourceEntryDescriptor, SourceNotification, TargetAdapter,
    TargetCapabilities, TargetMigrationCapabilities,
};

use crate::domain::{CoreError, ErrorCode};
use std::path::{Component, Path};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Reserved namespace inside target roots for staging and durable recovery records (Section 14).
pub const RESERVED_INTERNAL_NAMESPACE: &str = ".orcsync_internal";

/// Cooperative cancellation token for bounded execution sessions (e.g., Android WorkManager or scan cancellation).
#[derive(Debug, Clone, Default)]
pub struct CancellationFlag {
    cancelled: Arc<AtomicBool>,
    notify: Arc<tokio::sync::Notify>,
}

impl CancellationFlag {
    pub fn new() -> Self {
        Self {
            cancelled: Arc::new(AtomicBool::new(false)),
            notify: Arc::new(tokio::sync::Notify::new()),
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.notify.notify_waiters();
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    /// Asynchronously waits until this flag is cancelled, with zero polling wakeups.
    /// Registers the waiter before re-checking `is_cancelled()` to avoid missed wakeups.
    pub async fn cancelled(&self) {
        loop {
            let notified = self.notify.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if self.is_cancelled() {
                return;
            }
            notified.await;
            if self.is_cancelled() {
                return;
            }
        }
    }

    pub fn check(&self) -> Result<(), CoreError> {
        if self.is_cancelled() {
            Err(CoreError::new(
                ErrorCode::Cancelled,
                "Operation was cooperatively cancelled",
            ))
        } else {
            Ok(())
        }
    }
}

/// Validates a portable logical relative path using `/` separators without traversal or empty components.
pub fn validate_relative_logical_path(path: &str) -> Result<(), CoreError> {
    if path.is_empty() {
        return Err(CoreError::new(
            ErrorCode::ValidationError,
            "Relative path must not be empty",
        ));
    }
    if path.starts_with('/') || path.starts_with('\\') || path.contains('\\') {
        return Err(CoreError::new(
            ErrorCode::ValidationError,
            "Relative path must not be absolute or contain backslashes",
        ));
    }
    if path.contains('\0') {
        return Err(CoreError::new(
            ErrorCode::ValidationError,
            "Relative path contains null byte",
        ));
    }
    for segment in path.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                "Relative path contains invalid or traversal segment",
            ));
        }
        // Reject Windows drive prefixes such as `C:`
        if segment.contains(':') {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                "Relative path segment must not contain drive separator ':'",
            ));
        }
    }
    let std_path = Path::new(path);
    for comp in std_path.components() {
        if !matches!(comp, Component::Normal(_)) {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                "Path contains non-normal component",
            ));
        }
    }
    Ok(())
}
