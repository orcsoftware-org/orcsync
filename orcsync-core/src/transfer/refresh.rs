use super::progress::short_file_name;
use super::{
    await_bounded_cancellable, TransferEngine, REMOTE_CONNECT_TIMEOUT, REMOTE_STREAM_IO_TIMEOUT,
};
use crate::archive::{DeliveryManifestOffer, ManifestAdmissionOutcome};
use crate::contracts::CURRENT_PROTOCOL_VERSION;
use crate::domain::{
    ArchiveEntryId, ContentDigest, ContractId, ContractState, CoreError, DeliveryId, DeliveryState,
    DeviceId, ErrorCode, RefreshRequestId, SelectionStartMode, StreamingHasher,
};
use crate::identity::{DeviceIdentity, IdentityManager};
use crate::persistence::{CapturedVersionRecord, DeliveryRecord};
use crate::platform::{CancellationFlag, ProviderEntryRef};
use crate::protocol::{
    read_frame, write_frame, PeerRequest, PeerResponse, RefreshItemDescriptor,
    RefreshItemPlanStatus, STREAM_IO_BUFFER_BYTES,
};
use rustls::pki_types::ServerName;
use std::collections::{BTreeMap, HashSet};
use std::net::SocketAddr;

/// Maximum number of missing items accepted in a single `RequestContractRefresh` RPC (ADR-0010 D5).
pub const MAX_REFRESH_ITEMS_PER_REQUEST: usize = 256;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;

#[derive(Debug, Clone)]
pub struct PreparedRefreshDelivery {
    pub refresh_request_id: RefreshRequestId,
    pub refresh_delivery_id: DeliveryId,
    pub replaces_archive_entry_id: ArchiveEntryId,
    pub contract_id: ContractId,
    pub source_device_id: DeviceId,
    pub version: CapturedVersionRecord,
    pub source_relative_path: String,
    pub byte_len: u64,
    pub content_digest: ContentDigest,
    pub metadata: crate::domain::ExtractedMetadata,
}

enum SenderByteAvailability {
    Available,
    Modified,
    Missing(String),
}

fn deterministic_refresh_delivery_id(
    refresh_request_id: &RefreshRequestId,
    original_delivery_id: &DeliveryId,
) -> DeliveryId {
    let hash = blake3::hash(
        format!(
            "orcsync-refresh-v1:{}:{}",
            refresh_request_id.as_str(),
            original_delivery_id.as_str()
        )
        .as_bytes(),
    );
    let hex = hash.to_hex();
    DeliveryId::new(format!("dlv_rfr_{}", &hex[..24])).expect("valid refresh delivery id")
}

impl TransferEngine {
    /// Authoritatively validates a receiver-initiated Refresh request on the sender side,
    /// checks local spool / live source availability (exact BLAKE3 match vs modified vs missing),
    /// and returns `(plan_report, available_items_to_send)` (ADR-0002 D5 / E14 / E15).
    #[allow(clippy::too_many_arguments)]
    pub async fn assess_refresh_request_as_sender(
        &self,
        requester_peer_id: &DeviceId,
        refresh_request_id: &RefreshRequestId,
        contract_id: &ContractId,
        missing_items: &[RefreshItemDescriptor],
    ) -> Result<(PeerResponse, Vec<PreparedRefreshDelivery>), CoreError> {
        // 1. Validate contract ownership, state, and IncludeExisting gating (D5.1 / E14)
        let stored = self
            .store
            .get_contract(contract_id)
            .await?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::ContractMismatch,
                    format!("Contract {contract_id} not found"),
                )
            })?;
        if &stored.target_device_id != requester_peer_id {
            return Err(CoreError::new(
                ErrorCode::Unauthorized,
                "Authenticated peer is not the target device for this contract",
            ));
        }
        if stored.state != ContractState::Active {
            return Err(CoreError::new(
                ErrorCode::ContractMismatch,
                format!(
                    "Contract {contract_id} is not active (state={:?})",
                    stored.state
                ),
            ));
        }
        if stored.selection_start_mode != SelectionStartMode::IncludeExisting {
            return Err(CoreError::new(
                ErrorCode::UnsupportedCapability,
                "Refresh is only permitted for 'Existing & new files' (include_existing) syncs",
            ));
        }

        if missing_items.len() > MAX_REFRESH_ITEMS_PER_REQUEST {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                format!(
                    "Refresh request item count ({}) exceeds maximum ({MAX_REFRESH_ITEMS_PER_REQUEST})",
                    missing_items.len()
                ),
            ));
        }

        let mut available_count = 0u64;
        let mut unavailable_on_sender_count = 0u64;
        let mut modified_on_sender_count = 0u64;
        let mut plan_items = Vec::with_capacity(missing_items.len());
        let mut prepared = Vec::new();
        let mut seen_deliveries: HashSet<DeliveryId> = HashSet::with_capacity(missing_items.len());

        for item in missing_items {
            // Deduplicate repeated original_delivery_id entries within one RPC to avoid redundant hashing (ADR-0010 D5)
            if !seen_deliveries.insert(item.original_delivery_id.clone()) {
                continue;
            }
            // Verify original_delivery_id belongs to THIS exact contract
            let Some(orig_delivery) = self.store.get_delivery(&item.original_delivery_id).await?
            else {
                plan_items.push(RefreshItemPlanStatus {
                    archive_entry_id: item.archive_entry_id.clone(),
                    original_delivery_id: item.original_delivery_id.clone(),
                    status: "rejected".to_string(),
                    detail: Some("Original delivery not found on sender".to_string()),
                });
                continue;
            };
            if orig_delivery.contract_id != *contract_id
                || orig_delivery.content_digest != item.expected_content_digest
                || orig_delivery.byte_len != item.expected_byte_len
            {
                plan_items.push(RefreshItemPlanStatus {
                    archive_entry_id: item.archive_entry_id.clone(),
                    original_delivery_id: item.original_delivery_id.clone(),
                    status: "rejected".to_string(),
                    detail: Some("Original delivery does not match contract/digest".to_string()),
                });
                continue;
            }

            let Some(ver) = self
                .store
                .get_captured_version(&orig_delivery.version_id)
                .await?
            else {
                unavailable_on_sender_count += 1;
                plan_items.push(RefreshItemPlanStatus {
                    archive_entry_id: item.archive_entry_id.clone(),
                    original_delivery_id: item.original_delivery_id.clone(),
                    status: "missing_on_sender".to_string(),
                    detail: Some("Captured version record unavailable on sender".to_string()),
                });
                continue;
            };

            match self
                .verify_sender_version_bytes(&ver, item.expected_byte_len, &item.expected_content_digest)
                .await
            {
                SenderByteAvailability::Available => {
                    let refresh_delivery_id = deterministic_refresh_delivery_id(
                        refresh_request_id,
                        &item.original_delivery_id,
                    );
                    available_count += 1;
                    plan_items.push(RefreshItemPlanStatus {
                        archive_entry_id: item.archive_entry_id.clone(),
                        original_delivery_id: item.original_delivery_id.clone(),
                        status: "available".to_string(),
                        detail: None,
                    });
                    prepared.push(PreparedRefreshDelivery {
                        refresh_request_id: refresh_request_id.clone(),
                        refresh_delivery_id,
                        replaces_archive_entry_id: item.archive_entry_id.clone(),
                        contract_id: contract_id.clone(),
                        source_device_id: stored.source_device_id.clone(),
                        version: ver,
                        source_relative_path: orig_delivery.source_relative_path,
                        byte_len: orig_delivery.byte_len,
                        content_digest: orig_delivery.content_digest,
                        metadata: orig_delivery.metadata,
                    });
                }
                SenderByteAvailability::Modified => {
                    modified_on_sender_count += 1;
                    plan_items.push(RefreshItemPlanStatus {
                        archive_entry_id: item.archive_entry_id.clone(),
                        original_delivery_id: item.original_delivery_id.clone(),
                        status: "modified_on_sender".to_string(),
                        detail: Some(
                            "File was modified on sender since original sync".to_string(),
                        ),
                    });
                }
                SenderByteAvailability::Missing(reason) => {
                    unavailable_on_sender_count += 1;
                    plan_items.push(RefreshItemPlanStatus {
                        archive_entry_id: item.archive_entry_id.clone(),
                        original_delivery_id: item.original_delivery_id.clone(),
                        status: "missing_on_sender".to_string(),
                        detail: Some(reason),
                    });
                }
            }
        }

        let report = PeerResponse::RefreshPlanReport {
            refresh_request_id: refresh_request_id.clone(),
            contract_id: contract_id.clone(),
            available_count,
            unavailable_on_sender_count,
            modified_on_sender_count,
            items: plan_items,
        };
        Ok((report, prepared))
    }

    async fn open_refresh_version_read_stream(
        &self,
        ver: &CapturedVersionRecord,
        offset: u64,
    ) -> Result<Box<dyn AsyncRead + Unpin + Send>, CoreError> {
        if let Some(ref spool_id) = ver.spool_object_id {
            if let Ok((mut file, _)) = self.observation.open_spool_file(spool_id).await {
                if offset > 0 {
                    file.seek(std::io::SeekFrom::Start(offset)).await?;
                }
                return Ok(Box::new(file));
            }
        }
        // Spool object was evicted or never used; fall back to live SourceAdapter read.
        let indexed = self
            .store
            .get_indexed_file(&ver.file_id)
            .await?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::UnavailableSource,
                    "Source file record missing on sender",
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
                    "Source folder adapter not mounted on sender",
                )
            })?;
        adapter
            .open_read_stream(&ProviderEntryRef(indexed.provider_ref), offset)
            .await
    }

    async fn verify_sender_version_bytes(
        &self,
        ver: &CapturedVersionRecord,
        expected_len: u64,
        expected_digest: &ContentDigest,
    ) -> SenderByteAvailability {
        let mut reader = match self.open_refresh_version_read_stream(ver, 0).await {
            Ok(r) => r,
            Err(e) => return SenderByteAvailability::Missing(e.message),
        };
        let mut hasher = StreamingHasher::new();
        let mut buf = vec![0u8; STREAM_IO_BUFFER_BYTES];
        let mut total = 0u64;
        loop {
            match reader.read(&mut buf).await {
                Ok(0) => break,
                Ok(n) => {
                    hasher.update(&buf[..n]);
                    total = total.saturating_add(n as u64);
                    if total > expected_len {
                        return SenderByteAvailability::Modified;
                    }
                }
                Err(e) => return SenderByteAvailability::Missing(e.to_string()),
            }
        }
        if total != expected_len {
            return SenderByteAvailability::Modified;
        }
        let (actual_digest, _) = hasher.finalize();
        if &actual_digest == expected_digest {
            SenderByteAvailability::Available
        } else {
            SenderByteAvailability::Modified
        }
    }

    /// Streams verified refresh deliveries back to the receiver over a standard source-initiated
    /// pinned mTLS ingestion session reusing `StreamDelivery` and `ActiveTransferTracker` (ADR-0002 D5).
    #[allow(clippy::too_many_arguments)]
    pub async fn run_refresh_mtls_delivery_session(
        &self,
        identity_mgr: &IdentityManager,
        local_identity: &DeviceIdentity,
        target_peer_id: &DeviceId,
        target_addr: SocketAddr,
        items: &[PreparedRefreshDelivery],
        cancel: &CancellationFlag,
    ) -> Result<u64, CoreError> {
        if items.is_empty() {
            return Ok(0);
        }
        let first = &items[0];
        let client_cfg = identity_mgr
            .build_mtls_client_config(local_identity, target_peer_id)
            .await?;
        let connector = TlsConnector::from(client_cfg);
        let server_name = ServerName::try_from(format!(
            "{}.orcsync.local",
            target_peer_id.as_str()
        ))
        .map_err(|e| CoreError::new(ErrorCode::ValidationError, format!("Invalid SNI: {e}")))?;
        let mut tls_stream = await_bounded_cancellable(
            async {
                let tcp = TcpStream::connect(target_addr).await?;
                connector.connect(server_name, tcp).await.map_err(|e| {
                    CoreError::new(
                        ErrorCode::PeerUnavailable,
                        format!("mTLS handshake failed during refresh: {e}"),
                    )
                })
            },
            REMOTE_CONNECT_TIMEOUT,
            cancel,
            || format!("Timed out connecting to {target_addr} for refresh"),
        )
        .await?;

        await_bounded_cancellable(
            write_frame(
                &mut tls_stream,
                &PeerRequest::BeginIngestionSession {
                    protocol_version: CURRENT_PROTOCOL_VERSION,
                    contract_id: first.contract_id.clone(),
                },
            ),
            REMOTE_STREAM_IO_TIMEOUT,
            cancel,
            || format!("Timed out sending BeginIngestionSession to {target_addr}"),
        )
        .await?;

        let session_id = match await_bounded_cancellable(
            read_frame::<_, PeerResponse>(&mut tls_stream),
            REMOTE_STREAM_IO_TIMEOUT,
            cancel,
            || format!("Timed out reading BeginIngestionSession response from {target_addr}"),
        )
        .await?
        {
            Some(PeerResponse::IngestionSessionAdmitted { session_id }) => session_id,
            Some(PeerResponse::Error { error }) => return Err(error),
            _ => {
                return Err(CoreError::new(
                    ErrorCode::PeerUnavailable,
                    "Unexpected response to refresh BeginIngestionSession",
                ));
            }
        };

        let mut outcome_map: BTreeMap<DeliveryId, ManifestAdmissionOutcome> = BTreeMap::new();
        for batch in items.chunks(100) {
            let manifests: Vec<DeliveryManifestOffer> = batch
                .iter()
                .map(|it| DeliveryManifestOffer {
                    delivery_id: it.refresh_delivery_id.clone(),
                    captured_version_id: it.version.version_id.clone(),
                    source_device_id: it.source_device_id.clone(),
                    contract_id: it.contract_id.clone(),
                    source_relative_path: it.source_relative_path.clone(),
                    byte_len: it.byte_len,
                    content_digest: it.content_digest.clone(),
                    metadata: it.metadata.clone(),
                    refresh_request_id: Some(it.refresh_request_id.clone()),
                    replaces_archive_entry_id: Some(it.replaces_archive_entry_id.clone()),
                    provenance_hops: Vec::new(),
                    rename_from_delivery_id: None,
                })
                .collect();

            await_bounded_cancellable(
                write_frame(
                    &mut tls_stream,
                    &PeerRequest::OfferManifests {
                        session_id: session_id.clone(),
                        manifests,
                    },
                ),
                REMOTE_STREAM_IO_TIMEOUT,
                cancel,
                || format!("Timed out sending refresh OfferManifests to {target_addr}"),
            )
            .await?;

            match await_bounded_cancellable(
                read_frame::<_, PeerResponse>(&mut tls_stream),
                REMOTE_STREAM_IO_TIMEOUT,
                cancel,
                || format!("Timed out reading refresh OfferManifests response from {target_addr}"),
            )
            .await?
            {
                Some(PeerResponse::ManifestAdmissionReport { outcomes }) => {
                    for (did, out) in outcomes {
                        outcome_map.insert(did, out);
                    }
                }
                Some(PeerResponse::Error { error }) => return Err(error),
                _ => {
                    return Err(CoreError::new(
                        ErrorCode::PeerUnavailable,
                        "Unexpected response to refresh OfferManifests",
                    ));
                }
            }
        }

        let total_files = items
            .iter()
            .filter(|it| {
                matches!(
                    outcome_map.get(&it.refresh_delivery_id),
                    Some(ManifestAdmissionOutcome::AcceptedForTransfer { .. })
                )
            })
            .count() as u64;
        let total_bytes: u64 = items
            .iter()
            .filter_map(|it| match outcome_map.get(&it.refresh_delivery_id) {
                Some(ManifestAdmissionOutcome::AcceptedForTransfer { resume_offset, .. }) => {
                    Some(it.byte_len.saturating_sub(*resume_offset))
                }
                _ => None,
            })
            .sum();
        let transfer_guard = if total_files > 0 {
            Some(self.active_transfers.begin(
                "uploading",
                first.contract_id.clone(),
                target_peer_id.clone(),
                total_files,
                total_bytes,
            ))
        } else {
            None
        };

        let mut committed = 0u64;
        let mut stream_buf = vec![0u8; STREAM_IO_BUFFER_BYTES];

        for it in items {
            cancel.check()?;
            match outcome_map.get(&it.refresh_delivery_id) {
                Some(ManifestAdmissionOutcome::AlreadyCommitted { .. }) => {
                    committed += 1;
                }
                Some(ManifestAdmissionOutcome::AcceptedForTransfer { resume_offset, .. }) => {
                    let remaining_len = it.byte_len.saturating_sub(*resume_offset);
                    if let Some(ref g) = transfer_guard {
                        g.start_file(
                            short_file_name(&it.source_relative_path),
                            it.byte_len,
                            *resume_offset,
                        );
                    }
                    await_bounded_cancellable(
                        write_frame(
                            &mut tls_stream,
                            &PeerRequest::StreamDelivery {
                                session_id: session_id.clone(),
                                delivery_id: it.refresh_delivery_id.clone(),
                                offset: *resume_offset,
                                byte_len: remaining_len,
                            },
                        ),
                        REMOTE_STREAM_IO_TIMEOUT,
                        cancel,
                        || format!("Timed out sending refresh StreamDelivery to {target_addr}"),
                    )
                    .await?;

                    if remaining_len > 0 {
                        let mut reader = self
                            .open_refresh_version_read_stream(&it.version, *resume_offset)
                            .await?;
                        let mut left = remaining_len;
                        while left > 0 {
                            cancel.check()?;
                            let to_read = (left as usize).min(stream_buf.len());
                            let n = reader.read(&mut stream_buf[..to_read]).await?;
                            if n == 0 {
                                return Err(CoreError::new(
                                    ErrorCode::SourceChanged,
                                    "Source file truncated during refresh streaming",
                                ));
                            }
                            await_bounded_cancellable(
                                async {
                                    tls_stream.write_all(&stream_buf[..n]).await?;
                                    Ok(())
                                },
                                REMOTE_STREAM_IO_TIMEOUT,
                                cancel,
                                || format!("Timed out streaming refresh bytes to {target_addr}"),
                            )
                            .await?;
                            left -= n as u64;
                            if let Some(ref g) = transfer_guard {
                                g.record_bytes(n as u64);
                            }
                        }
                        await_bounded_cancellable(
                            async {
                                tls_stream.flush().await?;
                                Ok(())
                            },
                            REMOTE_STREAM_IO_TIMEOUT,
                            cancel,
                            || format!("Timed out flushing refresh stream to {target_addr}"),
                        )
                        .await?;
                    }

                    match await_bounded_cancellable(
                        read_frame::<_, PeerResponse>(&mut tls_stream),
                        REMOTE_STREAM_IO_TIMEOUT,
                        cancel,
                        || format!("Timed out waiting for refresh CommitAck from {target_addr}"),
                    )
                    .await?
                    {
                        Some(PeerResponse::DeliveryCommitted { .. }) => {
                            if let Some(ref g) = transfer_guard {
                                g.finish_file();
                            }
                            committed += 1;
                        }
                        Some(PeerResponse::Error { error }) => return Err(error),
                        _ => {
                            return Err(CoreError::new(
                                ErrorCode::PeerUnavailable,
                                "Unexpected response to refresh StreamDelivery",
                            ));
                        }
                    }
                }
                _ => {}
            }
        }

        Ok(committed)
    }

    pub(super) async fn record_remote_delivery_error(
        &self,
        d: &DeliveryRecord,
        error: &CoreError,
    ) -> Result<(), CoreError> {
        let next_state = if error.is_retryable() {
            DeliveryState::Pending
        } else {
            DeliveryState::SuspendedUserAction
        };
        self.store
            .update_delivery_progress(
                &d.delivery_id,
                next_state,
                d.bytes_transferred,
                d.attempt_count + 1,
                Some(error.code),
                Some(&error.message),
                None,
            )
            .await
    }
}
