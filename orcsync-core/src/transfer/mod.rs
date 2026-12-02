mod client;
mod planner;
mod progress;
mod refresh;
mod server;

pub use progress::{ActiveTransferGuard, ActiveTransferSnapshot, ActiveTransferTracker};
pub use refresh::PreparedRefreshDelivery;
pub use server::PeerTargetServer;

use crate::domain::{CollectionId, ContractId, CoreError, ErrorCode};
use crate::observation::ObservationEngine;
use crate::persistence::{CapturedVersionRecord, PersistenceStore};
use crate::platform::{CancellationFlag, ProviderEntryRef, SourceAdapter};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncSeekExt};
use tokio::net::TcpStream;
use tokio::sync::RwLock;

pub const REMOTE_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
pub const REMOTE_STREAM_IO_TIMEOUT: Duration = Duration::from_secs(20);
pub const DEFAULT_PEER_REQUEST_TIMEOUT: Duration = Duration::from_secs(3);

fn configure_tcp_socket_keepalive(stream: &TcpStream) {
    let _ = stream.set_nodelay(true);
    let sock_ref = socket2::SockRef::from(stream);
    let keepalive = socket2::TcpKeepalive::new()
        .with_time(Duration::from_secs(10))
        .with_interval(Duration::from_secs(3));
    #[cfg(any(
        target_os = "linux",
        target_os = "android",
        target_os = "macos",
        target_os = "ios",
        target_os = "freebsd",
        target_os = "netbsd",
    ))]
    let keepalive = keepalive.with_retries(3);
    let _ = sock_ref.set_tcp_keepalive(&keepalive);
}

async fn await_bounded_cancellable<T, F>(
    fut: F,
    timeout: Duration,
    cancel: &CancellationFlag,
    timeout_msg: impl FnOnce() -> String,
) -> Result<T, CoreError>
where
    F: std::future::Future<Output = Result<T, CoreError>>,
{
    cancel.check()?;
    tokio::select! {
        biased;
        _ = cancel.cancelled() => Err(CoreError::new(
            ErrorCode::Cancelled,
            "Operation was cooperatively cancelled",
        )),
        res = tokio::time::timeout(timeout, fut) => match res {
            Ok(inner) => inner,
            Err(_) => Err(CoreError::new(
                ErrorCode::PeerUnavailable,
                timeout_msg(),
            )),
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferFaultInjection {
    /// Closes the connection after receiving the first chunk to test resumable transfer.
    DropConnectionAfterFirstChunk,
    /// Commits the archive entry on the target but drops the connection before sending `DeliveryCommitted` ack.
    DropAcknowledgementAfterCommit,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct TransferRunSummary {
    pub contract_id: ContractId,
    pub contract_revision: u64,
    pub deliveries_planned: u64,
    pub deliveries_committed: u64,
    pub deliveries_deferred: u64,
    pub deliveries_rejected: u64,
    pub bytes_sent_in_session: u64,
}

/// Plans deliveries from captured versions and executes local or remote mTLS ingestion sessions (Section 13).
pub struct TransferEngine {
    store: PersistenceStore,
    observation: Arc<ObservationEngine>,
    source_adapters: Arc<RwLock<BTreeMap<CollectionId, Arc<dyn SourceAdapter>>>>,
    active_transfers: Arc<ActiveTransferTracker>,
}

impl TransferEngine {
    pub fn new(store: PersistenceStore, observation: Arc<ObservationEngine>) -> Self {
        Self {
            store,
            observation,
            source_adapters: Arc::new(RwLock::new(BTreeMap::new())),
            active_transfers: Arc::new(ActiveTransferTracker::new()),
        }
    }

    pub fn with_source_adapters(
        store: PersistenceStore,
        observation: Arc<ObservationEngine>,
        source_adapters: Arc<RwLock<BTreeMap<CollectionId, Arc<dyn SourceAdapter>>>>,
    ) -> Self {
        Self {
            store,
            observation,
            source_adapters,
            active_transfers: Arc::new(ActiveTransferTracker::new()),
        }
    }

    pub fn with_shared_state(
        store: PersistenceStore,
        observation: Arc<ObservationEngine>,
        source_adapters: Arc<RwLock<BTreeMap<CollectionId, Arc<dyn SourceAdapter>>>>,
        active_transfers: Arc<ActiveTransferTracker>,
    ) -> Self {
        Self {
            store,
            observation,
            source_adapters,
            active_transfers,
        }
    }

    pub fn active_transfers(&self) -> &Arc<ActiveTransferTracker> {
        &self.active_transfers
    }

    async fn open_version_read_stream(
        &self,
        ver: &CapturedVersionRecord,
        offset: u64,
    ) -> Result<Box<dyn AsyncRead + Unpin + Send>, CoreError> {
        if let Some(ref spool_id) = ver.spool_object_id {
            let (mut file, _) = self.observation.open_spool_file(spool_id).await?;
            if offset > 0 {
                file.seek(std::io::SeekFrom::Start(offset)).await?;
            }
            return Ok(Box::new(file));
        }

        // Zero-copy direct streaming from the registered source adapter
        let indexed = self
            .store
            .get_indexed_file(&ver.file_id)
            .await?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::UnavailableSource,
                    "Source file record missing for direct-stream delivery",
                )
            })?;
        let adapter = self
            .source_adapters
            .read()
            .await
            .get(&ver.collection_id)
            .cloned()
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::UnavailableSource,
                    "Source collection adapter not mounted for direct-stream delivery",
                )
            })?;
        adapter
            .open_read_stream(&ProviderEntryRef(indexed.provider_ref), offset)
            .await
    }

}
