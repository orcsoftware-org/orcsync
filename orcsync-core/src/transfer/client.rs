use super::progress::short_file_name;
use super::{
    await_bounded_cancellable, configure_tcp_socket_keepalive, TransferEngine,
    TransferRunSummary, DEFAULT_PEER_REQUEST_TIMEOUT, REMOTE_CONNECT_TIMEOUT,
    REMOTE_STREAM_IO_TIMEOUT,
};
use crate::archive::{ArchiveManager, DeliveryManifestOffer, ManifestAdmissionOutcome};
use crate::contracts::ContractManager;
use crate::domain::{
    AvailabilityState, ContractId, ContractState, CoreError, DeliveryId, DeliveryState, DeviceId,
    ErrorCode, MappingId, RenameHandlingPolicy,
};
use crate::identity::{
    extract_peer_cert_fingerprint, extract_peer_cert_pem, DeviceIdentity, IdentityManager,
};
use crate::persistence::DeliveryRecord;
use crate::platform::CancellationFlag;
use crate::protocol::{
    read_frame, write_frame, PeerRequest, PeerResponse, DEFAULT_TRANSFER_CHUNK_BYTES,
    STREAM_IO_BUFFER_BYTES,
};
use chrono::Utc;
use rustls::pki_types::ServerName;
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;

fn annotate_remote_peer_error(mut err: CoreError) -> CoreError {
    if matches!(
        err.code,
        ErrorCode::MissingPermission | ErrorCode::UnavailableSource | ErrorCode::InternalFailure
    ) && !err.message.starts_with("Remote peer")
    {
        err.message = format!("Remote peer: {}", err.message);
    }
    err
}

impl TransferEngine {
    async fn resolve_rename_from_delivery_id(
        &self,
        rename_policy: RenameHandlingPolicy,
        delivery: &DeliveryRecord,
        known_file_id: Option<&crate::domain::FileId>,
    ) -> Result<Option<DeliveryId>, CoreError> {
        if rename_policy != RenameHandlingPolicy::RenameExisting {
            return Ok(None);
        }
        let file_id = match known_file_id {
            Some(fid) => fid.clone(),
            None => match self.store.get_captured_version(&delivery.version_id).await? {
                Some(ver) => ver.file_id,
                None => return Ok(None),
            },
        };
        if let Some((prev_dlv_id, prev_rel_path)) = self
            .store
            .find_latest_committed_delivery_for_file(
                &delivery.contract_id,
                &delivery.mapping_id,
                &file_id,
                &delivery.content_digest,
                &delivery.delivery_id,
            )
            .await?
        {
            if prev_rel_path != delivery.source_relative_path {
                return Ok(Some(prev_dlv_id));
            }
        }
        Ok(None)
    }

    /// Executes a local vertical-slice ingestion pass directly into a local `ArchiveManager` without networking (Milestone B).
    pub async fn run_local_ingestion(
        &self,
        contract_id: &ContractId,
        revision: u64,
        archive: &ArchiveManager,
        min_free_bytes: u64,
        cancel: &CancellationFlag,
    ) -> Result<TransferRunSummary, CoreError> {
        let stored = self
            .store
            .get_contract_revision(contract_id, revision)
            .await?
            .ok_or_else(|| CoreError::new(ErrorCode::NotFound, "Contract revision not found"))?;
        let doc = ContractManager::parse_stored_document(&stored)?;
        let rename_policy_by_mapping: BTreeMap<MappingId, RenameHandlingPolicy> = doc
            .source_mappings
            .iter()
            .map(|m| (m.mapping_id.clone(), m.rename_policy))
            .collect();
        let planned = self
            .plan_deliveries_for_contract(contract_id, revision)
            .await?;

        let mut committed = 0u64;
        let mut deferred = 0u64;
        let mut rejected = 0u64;
        let mut bytes_sent = 0u64;
        let mut newly_committed_in_run = 0u64;

        for d in &planned {
            cancel.check()?;
            if d.state == DeliveryState::Committed {
                committed += 1;
                continue;
            }
            let ver = self
                .store
                .get_captured_version(&d.version_id)
                .await?
                .ok_or_else(|| {
                    CoreError::new(ErrorCode::NotFound, "Captured version missing")
                })?;
            let rename_policy = rename_policy_by_mapping
                .get(&d.mapping_id)
                .copied()
                .unwrap_or_default();
            let rename_from_delivery_id = self
                .resolve_rename_from_delivery_id(rename_policy, d, Some(&ver.file_id))
                .await?;

            let offer = DeliveryManifestOffer {
                delivery_id: d.delivery_id.clone(),
                captured_version_id: d.version_id.clone(),
                source_device_id: stored.source_device_id.clone(),
                contract_id: d.contract_id.clone(),
                contract_revision: d.contract_revision,
                contract_digest: d.contract_digest.clone(),
                mapping_id: d.mapping_id.clone(),
                source_relative_path: d.source_relative_path.clone(),
                byte_len: d.byte_len,
                content_digest: d.content_digest.clone(),
                metadata: d.metadata.clone(),
                refresh_request_id: None,
                replaces_archive_entry_id: None,
                provenance_hops: d.provenance_hops.clone(),
                rename_from_delivery_id,
            };

            let outcome = match archive.admit_delivery_offer(&offer, min_free_bytes).await {
                Ok(o) => o,
                Err(e) => {
                    let next_state = if e.is_retryable() {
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
                            Some(e.code),
                            Some(&e.message),
                            None,
                        )
                        .await?;
                    return Err(e);
                }
            };

            match outcome {
                ManifestAdmissionOutcome::AlreadyCommitted {
                    archive_entry_id, ..
                } => {
                    self.store
                        .update_delivery_progress(
                            &d.delivery_id,
                            DeliveryState::Committed,
                            d.byte_len,
                            d.attempt_count + 1,
                            None,
                            None,
                            Some(&archive_entry_id),
                        )
                        .await?;
                    if let Some(ref spool_id) = ver.spool_object_id {
                        let _ = self
                            .observation
                            .evict_spool_object_if_unreferenced(spool_id)
                            .await;
                    }
                    committed += 1;
                }
                ManifestAdmissionOutcome::Deferred { reason } => {
                    self.store
                        .update_delivery_progress(
                            &d.delivery_id,
                            DeliveryState::DeferredMetadata,
                            0,
                            d.attempt_count + 1,
                            Some(ErrorCode::InvalidMetadata),
                            Some(&reason),
                            None,
                        )
                        .await?;
                    deferred += 1;
                }
                ManifestAdmissionOutcome::Rejected { reason } => {
                    self.store
                        .update_delivery_progress(
                            &d.delivery_id,
                            DeliveryState::FailedTerminal,
                            0,
                            d.attempt_count + 1,
                            Some(ErrorCode::ValidationError),
                            Some(&reason),
                            None,
                        )
                        .await?;
                    rejected += 1;
                }
                ManifestAdmissionOutcome::AcceptedForTransfer { resume_offset, .. } => {
                    let mut reader = self.open_version_read_stream(&ver, resume_offset).await?;
                    let mut offset = resume_offset;
                    let mut buf = vec![0u8; DEFAULT_TRANSFER_CHUNK_BYTES];
                    loop {
                        cancel.check()?;
                        let n = reader.read(&mut buf).await?;
                        if n == 0 {
                            break;
                        }
                        let new_pos = archive
                            .receive_delivery_chunk(&d.delivery_id, offset, &buf[..n])
                            .await?;
                        bytes_sent += n as u64;
                        self.store
                            .update_delivery_progress(
                                &d.delivery_id,
                                DeliveryState::Transferring,
                                new_pos,
                                d.attempt_count + 1,
                                None,
                                None,
                                None,
                            )
                            .await?;
                        offset += n as u64;
                    }

                    let ack = archive.finalize_and_publish_delivery(&d.delivery_id).await?;
                    // Source advances durable delivery progress ONLY after processing commit acknowledgement (Section 3.6)
                    self.store
                        .update_delivery_progress(
                            &d.delivery_id,
                            DeliveryState::Committed,
                            d.byte_len,
                            d.attempt_count + 1,
                            None,
                            None,
                            Some(&ack.archive_entry_id),
                        )
                        .await?;
                    if let Some(ref spool_id) = ver.spool_object_id {
                        let _ = self
                            .observation
                            .evict_spool_object_if_unreferenced(spool_id)
                            .await;
                    }
                    committed += 1;
                    newly_committed_in_run += 1;
                }
            }
        }

        let _ = self
            .store
            .record_receive_session_progress(contract_id, newly_committed_in_run, Utc::now())
            .await;

        Ok(TransferRunSummary {
            contract_id: contract_id.clone(),
            contract_revision: revision,
            deliveries_planned: planned.len() as u64,
            deliveries_committed: committed,
            deliveries_deferred: deferred,
            deliveries_rejected: rejected,
            bytes_sent_in_session: bytes_sent,
        })
    }

    /// Executes a source-initiated remote ingestion session over mTLS to `target_addr` (Section 13 & Milestone D).
    pub async fn run_remote_mtls_ingestion(
        &self,
        identity_mgr: &IdentityManager,
        local_identity: &DeviceIdentity,
        target_addr: SocketAddr,
        contract_id: &ContractId,
        revision: u64,
        cancel: &CancellationFlag,
    ) -> Result<TransferRunSummary, CoreError> {
        cancel.check()?;
        let stored = self
            .store
            .get_contract_revision(contract_id, revision)
            .await?
            .ok_or_else(|| CoreError::new(ErrorCode::NotFound, "Contract revision not found"))?;
        if stored.state != ContractState::Active {
            return Err(CoreError::new(
                ErrorCode::ContractMismatch,
                format!("Contract is not active on source (state={:?})", stored.state),
            ));
        }

        let planned = self
            .plan_deliveries_for_contract(contract_id, revision)
            .await?;
        let pending_deliveries: Vec<DeliveryRecord> = planned
            .iter()
            .filter(|d| {
                !matches!(
                    d.state,
                    DeliveryState::Committed
                        | DeliveryState::FailedTerminal
                        | DeliveryState::SkippedMissing
                )
            })
            .cloned()
            .collect();

        // Pre-connect short-circuit: avoid waking Wi-Fi, opening TCP sockets, or running mTLS
        // handshakes when zero deliveries are pending.
        if pending_deliveries.is_empty() {
            let committed_already = planned
                .iter()
                .filter(|d| d.state == DeliveryState::Committed)
                .count() as u64;
            return Ok(TransferRunSummary {
                contract_id: contract_id.clone(),
                contract_revision: revision,
                deliveries_planned: planned.len() as u64,
                deliveries_committed: committed_already,
                deliveries_deferred: 0,
                deliveries_rejected: 0,
                bytes_sent_in_session: 0,
            });
        }

        let client_cfg = identity_mgr
            .build_mtls_client_config(local_identity, &stored.target_device_id)
            .await?;
        let connector = TlsConnector::from(client_cfg);
        let server_name = ServerName::try_from(format!(
            "{}.orcsync.local",
            stored.target_device_id.as_str()
        ))
        .map_err(|e| CoreError::new(ErrorCode::ValidationError, format!("Invalid SNI: {e}")))?;

        let mut tls_stream = await_bounded_cancellable(
            async {
                let tcp = TcpStream::connect(target_addr).await?;
                configure_tcp_socket_keepalive(&tcp);
                connector.connect(server_name, tcp).await.map_err(|e| {
                    CoreError::new(
                        ErrorCode::Unauthorized,
                        format!("mTLS handshake with target peer failed: {e}"),
                    )
                })
            },
            REMOTE_CONNECT_TIMEOUT,
            cancel,
            || format!("Timed out connecting to target peer at {target_addr}"),
        )
        .await?;

        // Step 1: Begin ingestion session for active contract
        await_bounded_cancellable(
            write_frame(
                &mut tls_stream,
                &PeerRequest::BeginIngestionSession {
                    contract_id: contract_id.clone(),
                    contract_revision: revision,
                    contract_digest: stored.document_digest.clone(),
                },
            ),
            REMOTE_STREAM_IO_TIMEOUT,
            cancel,
            || format!("Timed out sending BeginIngestionSession to {target_addr}"),
        )
        .await?;

        let begin_resp = await_bounded_cancellable(
            read_frame::<_, PeerResponse>(&mut tls_stream),
            REMOTE_STREAM_IO_TIMEOUT,
            cancel,
            || format!("Timed out awaiting IngestionSessionAdmitted from {target_addr}"),
        )
        .await?;

        let session_id = match begin_resp {
            Some(PeerResponse::IngestionSessionAdmitted { session_id }) => session_id,
            Some(PeerResponse::Error { error }) => {
                if error.code == ErrorCode::Revoked {
                    let cm = ContractManager::new(self.store.clone());
                    let _ = cm
                        .apply_remote_terminal_state(
                            contract_id,
                            revision,
                            &stored.target_device_id,
                            ContractState::Revoked,
                            "remote_session_revoked",
                        )
                        .await;
                }
                return Err(annotate_remote_peer_error(error));
            }
            _ => {
                return Err(CoreError::new(
                    ErrorCode::PeerUnavailable,
                    "Unexpected response to BeginIngestionSession",
                ))
            }
        };

        // Step 2: Offer immutable delivery manifests in bounded batches (<= 100 per frame)
        // so large collections never exceed `MAX_PROTOCOL_FRAME_BYTES`.
        let doc = ContractManager::parse_stored_document(&stored)?;
        let rename_policy_by_mapping: BTreeMap<MappingId, RenameHandlingPolicy> = doc
            .source_mappings
            .iter()
            .map(|m| (m.mapping_id.clone(), m.rename_policy))
            .collect();
        let mut outcome_map: BTreeMap<DeliveryId, ManifestAdmissionOutcome> = BTreeMap::new();
        for batch in pending_deliveries.chunks(100) {
            let mut manifests = Vec::with_capacity(batch.len());
            for d in batch {
                let rename_policy = rename_policy_by_mapping
                    .get(&d.mapping_id)
                    .copied()
                    .unwrap_or_default();
                let rename_from_delivery_id = self
                    .resolve_rename_from_delivery_id(rename_policy, d, None)
                    .await?;
                manifests.push(DeliveryManifestOffer {
                    delivery_id: d.delivery_id.clone(),
                    captured_version_id: d.version_id.clone(),
                    source_device_id: stored.source_device_id.clone(),
                    contract_id: d.contract_id.clone(),
                    contract_revision: d.contract_revision,
                    contract_digest: d.contract_digest.clone(),
                    mapping_id: d.mapping_id.clone(),
                    source_relative_path: d.source_relative_path.clone(),
                    byte_len: d.byte_len,
                    content_digest: d.content_digest.clone(),
                    metadata: d.metadata.clone(),
                    refresh_request_id: None,
                    replaces_archive_entry_id: None,
                    provenance_hops: d.provenance_hops.clone(),
                    rename_from_delivery_id,
                });
            }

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
                || format!("Timed out sending OfferManifests to {target_addr}"),
            )
            .await?;

            let offer_resp = await_bounded_cancellable(
                read_frame::<_, PeerResponse>(&mut tls_stream),
                REMOTE_STREAM_IO_TIMEOUT,
                cancel,
                || format!("Timed out awaiting ManifestAdmissionReport from {target_addr}"),
            )
            .await?;

            let outcomes = match offer_resp {
                Some(PeerResponse::ManifestAdmissionReport { outcomes }) => outcomes,
                Some(PeerResponse::Error { error }) => {
                    return Err(annotate_remote_peer_error(error));
                }
                _ => {
                    return Err(CoreError::new(
                        ErrorCode::PeerUnavailable,
                        "Unexpected response to OfferManifests",
                    ))
                }
            };
            outcome_map.extend(outcomes);
        }

        let mut batch_files_total = 0u64;
        let mut batch_bytes_total = 0u64;
        for d in &pending_deliveries {
            if let Some(ManifestAdmissionOutcome::AcceptedForTransfer { resume_offset, .. }) =
                outcome_map.get(&d.delivery_id)
            {
                batch_files_total += 1;
                batch_bytes_total =
                    batch_bytes_total.saturating_add(d.byte_len.saturating_sub(*resume_offset));
            }
        }
        let transfer_guard = if batch_files_total > 0 {
            Some(self.active_transfers.begin(
                "uploading",
                contract_id.clone(),
                revision,
                stored.target_device_id.clone(),
                batch_files_total,
                batch_bytes_total,
            ))
        } else {
            None
        };

        let mut committed_count = planned
            .iter()
            .filter(|d| d.state == DeliveryState::Committed)
            .count() as u64;
        let mut deferred_count = 0u64;
        let mut rejected_count = 0u64;
        let mut bytes_sent = 0u64;
        let mut skipped_missing_paths: Vec<String> = Vec::new();
        let mut stream_buf = vec![0u8; STREAM_IO_BUFFER_BYTES];

        // Step 4-7: Stream raw unencoded binary bytes directly over mTLS and await durable CommitAcknowledgement
        for d in &pending_deliveries {
            cancel.check()?;
            let Some(outcome) = outcome_map.get(&d.delivery_id) else {
                continue;
            };
            match outcome {
                ManifestAdmissionOutcome::AlreadyCommitted {
                    archive_entry_id, ..
                } => {
                    self.store
                        .update_delivery_progress(
                            &d.delivery_id,
                            DeliveryState::Committed,
                            d.byte_len,
                            d.attempt_count + 1,
                            None,
                            None,
                            Some(archive_entry_id),
                        )
                        .await?;
                    if let Ok(Some(ver)) = self.store.get_captured_version(&d.version_id).await {
                        if let Some(ref spool_id) = ver.spool_object_id {
                            let _ = self
                                .observation
                                .evict_spool_object_if_unreferenced(spool_id)
                                .await;
                        }
                    }
                    committed_count += 1;
                }
                ManifestAdmissionOutcome::Deferred { reason } => {
                    self.store
                        .update_delivery_progress(
                            &d.delivery_id,
                            DeliveryState::DeferredMetadata,
                            0,
                            d.attempt_count + 1,
                            Some(ErrorCode::InvalidMetadata),
                            Some(reason),
                            None,
                        )
                        .await?;
                    deferred_count += 1;
                }
                ManifestAdmissionOutcome::Rejected { reason } => {
                    self.store
                        .update_delivery_progress(
                            &d.delivery_id,
                            DeliveryState::FailedTerminal,
                            0,
                            d.attempt_count + 1,
                            Some(ErrorCode::ValidationError),
                            Some(reason),
                            None,
                        )
                        .await?;
                    rejected_count += 1;
                }
                ManifestAdmissionOutcome::AcceptedForTransfer { resume_offset, .. } => {
                    let ver = self
                        .store
                        .get_captured_version(&d.version_id)
                        .await?
                        .ok_or_else(|| {
                            CoreError::new(ErrorCode::NotFound, "Captured version missing")
                        })?;
                    let remaining_len = d.byte_len.saturating_sub(*resume_offset);
                    // Open the source stream BEFORE sending `StreamDelivery` so a missing
                    // un-spooled file never desynchronizes the mTLS stream or blocks later files.
                    let mut maybe_reader = if remaining_len > 0 {
                        match self.open_version_read_stream(&ver, *resume_offset).await {
                            Ok(reader) => Some(reader),
                            Err(err)
                                if matches!(
                                    err.code,
                                    ErrorCode::UnavailableSource | ErrorCode::NotFound
                                ) && ver.spool_object_id.is_none() =>
                            {
                                let root_available = {
                                    let adapter = self
                                        .source_adapters
                                        .read()
                                        .await
                                        .get(&ver.collection_id)
                                        .cloned();
                                    match adapter {
                                        Some(a) => {
                                            a.check_availability().await
                                                == AvailabilityState::Available
                                        }
                                        None => false,
                                    }
                                };
                                if root_available {
                                    self.store
                                        .mark_delivery_skipped_missing(
                                            &d.delivery_id,
                                            d.attempt_count + 1,
                                            &err.message,
                                        )
                                        .await?;
                                    skipped_missing_paths.push(d.source_relative_path.clone());
                                    if let Some(ref g) = transfer_guard {
                                        g.skip_file(remaining_len);
                                    }
                                    continue;
                                }
                                self.record_remote_delivery_error(d, &err).await?;
                                return Err(err);
                            }
                            Err(err) => {
                                self.record_remote_delivery_error(d, &err).await?;
                                return Err(err);
                            }
                        }
                    } else {
                        None
                    };

                    if let Some(ref g) = transfer_guard {
                        g.start_file(
                            short_file_name(&d.source_relative_path),
                            d.byte_len,
                            *resume_offset,
                        );
                    }

                    await_bounded_cancellable(
                        write_frame(
                            &mut tls_stream,
                            &PeerRequest::StreamDelivery {
                                session_id: session_id.clone(),
                                delivery_id: d.delivery_id.clone(),
                                offset: *resume_offset,
                                byte_len: remaining_len,
                            },
                        ),
                        REMOTE_STREAM_IO_TIMEOUT,
                        cancel,
                        || format!("Timed out sending StreamDelivery header to {target_addr}"),
                    )
                    .await?;

                    if let Some(ref mut reader) = maybe_reader {
                        let mut left = remaining_len;
                        while left > 0 {
                            cancel.check()?;
                            let to_read = (left as usize).min(stream_buf.len());
                            let n = reader.read(&mut stream_buf[..to_read]).await?;
                            if n == 0 {
                                let err = CoreError::new(
                                    ErrorCode::SourceChanged,
                                    "Source file truncated while streaming to peer",
                                );
                                self.record_remote_delivery_error(d, &err).await?;
                                return Err(err);
                            }
                            if let Err(err) = await_bounded_cancellable(
                                async {
                                    tls_stream.write_all(&stream_buf[..n]).await.map_err(|io_err| {
                                        CoreError::new(
                                            ErrorCode::PeerUnavailable,
                                            format!("Connection interrupted during raw binary stream: {io_err}"),
                                        )
                                    })
                                },
                                REMOTE_STREAM_IO_TIMEOUT,
                                cancel,
                                || format!("Timed out writing binary stream to {target_addr}"),
                            )
                            .await
                            {
                                if err.code != ErrorCode::Cancelled {
                                    self.record_remote_delivery_error(d, &err).await?;
                                }
                                return Err(err);
                            }
                            bytes_sent += n as u64;
                            left -= n as u64;
                            if let Some(ref g) = transfer_guard {
                                g.record_bytes(n as u64);
                            }
                        }
                        if let Err(err) = await_bounded_cancellable(
                            async {
                                tls_stream.flush().await.map_err(|io_err| {
                                    CoreError::new(
                                        ErrorCode::PeerUnavailable,
                                        format!("Connection interrupted flushing binary stream: {io_err}"),
                                    )
                                })
                            },
                            REMOTE_STREAM_IO_TIMEOUT,
                            cancel,
                            || format!("Timed out flushing binary stream to {target_addr}"),
                        )
                        .await
                        {
                            if err.code != ErrorCode::Cancelled {
                                self.record_remote_delivery_error(d, &err).await?;
                            }
                            return Err(err);
                        }
                    }

                    if let Some(ref g) = transfer_guard {
                        g.set_phase("finalizing");
                    }

                    let ack_resp = match await_bounded_cancellable(
                        read_frame::<_, PeerResponse>(&mut tls_stream),
                        REMOTE_STREAM_IO_TIMEOUT,
                        cancel,
                        || format!("Timed out awaiting CommitAcknowledgement from {target_addr}"),
                    )
                    .await
                    {
                        Ok(r) => r,
                        Err(err) => {
                            if err.code != ErrorCode::Cancelled {
                                self.record_remote_delivery_error(d, &err).await?;
                            }
                            return Err(err);
                        }
                    };

                    match ack_resp {
                        Some(PeerResponse::DeliveryCommitted { acknowledgement }) => {
                            if acknowledgement.delivery_id != d.delivery_id
                                || acknowledgement.content_digest != d.content_digest
                            {
                                return Err(CoreError::new(
                                    ErrorCode::IntegrityFailure,
                                    "Commit acknowledgement did not match delivery digest/ID",
                                ));
                            }
                            // Source advances durable delivery progress ONLY after processing ack (Section 3.6)
                            self.store
                                .update_delivery_progress(
                                    &d.delivery_id,
                                    DeliveryState::Committed,
                                    d.byte_len,
                                    d.attempt_count + 1,
                                    None,
                                    None,
                                    Some(&acknowledgement.archive_entry_id),
                                )
                                .await?;
                            if let Some(ref spool_id) = ver.spool_object_id {
                                let _ = self
                                    .observation
                                    .evict_spool_object_if_unreferenced(spool_id)
                                    .await;
                            }
                            if let Some(ref g) = transfer_guard {
                                g.finish_file();
                            }
                            committed_count += 1;
                        }
                        Some(PeerResponse::Error { error }) => {
                            let annotated = annotate_remote_peer_error(error);
                            self.record_remote_delivery_error(d, &annotated).await?;
                            return Err(annotated);
                        }
                        None => {
                            let err = CoreError::new(
                                ErrorCode::PeerUnavailable,
                                "Connection dropped before receiving CommitAcknowledgement",
                            );
                            self.record_remote_delivery_error(d, &err).await?;
                            return Err(err);
                        }
                        _ => {
                            return Err(CoreError::new(
                                ErrorCode::PeerUnavailable,
                                "Unexpected response to StreamDelivery",
                            ))
                        }
                    }
                }
            }
        }

        if !skipped_missing_paths.is_empty() {
            let _ = self
                .store
                .record_source_files_missing_warning(contract_id, &skipped_missing_paths)
                .await;
        }

        Ok(TransferRunSummary {
            contract_id: contract_id.clone(),
            contract_revision: revision,
            deliveries_planned: planned.len() as u64,
            deliveries_committed: committed_count,
            deliveries_deferred: deferred_count,
            deliveries_rejected: rejected_count,
            bytes_sent_in_session: bytes_sent,
        })
    }


    /// Executes an authenticated mTLS request/response exchange with a paired peer.
    pub async fn send_peer_request(
        &self,
        identity_mgr: &IdentityManager,
        local_identity: &DeviceIdentity,
        target_peer_id: &DeviceId,
        target_addr: SocketAddr,
        request: &PeerRequest,
    ) -> Result<PeerResponse, CoreError> {
        self.send_peer_request_with_timeout(
            identity_mgr,
            local_identity,
            target_peer_id,
            target_addr,
            request,
            DEFAULT_PEER_REQUEST_TIMEOUT,
        )
        .await
    }

    /// Executes an authenticated mTLS request/response exchange with a bounded connect+exchange timeout.
    pub async fn send_peer_request_with_timeout(
        &self,
        identity_mgr: &IdentityManager,
        local_identity: &DeviceIdentity,
        target_peer_id: &DeviceId,
        target_addr: SocketAddr,
        request: &PeerRequest,
        timeout: Duration,
    ) -> Result<PeerResponse, CoreError> {
        let client_cfg = identity_mgr
            .build_mtls_client_config(local_identity, target_peer_id)
            .await?;
        let connector = TlsConnector::from(client_cfg);
        let exchange = async {
            let tcp = TcpStream::connect(target_addr).await?;
            configure_tcp_socket_keepalive(&tcp);
            let server_name = ServerName::try_from(format!(
                "{}.orcsync.local",
                target_peer_id.as_str()
            ))
            .map_err(|e| CoreError::new(ErrorCode::ValidationError, format!("Invalid SNI: {e}")))?;
            let mut tls_stream = connector.connect(server_name, tcp).await.map_err(|e| {
                CoreError::new(
                    ErrorCode::Unauthorized,
                    format!("mTLS handshake with peer failed: {e}"),
                )
            })?;
            write_frame(&mut tls_stream, request).await?;
            match read_frame::<_, PeerResponse>(&mut tls_stream).await? {
                Some(PeerResponse::Error { error }) => Err(error),
                Some(resp) => Ok(resp),
                None => Err(CoreError::new(
                    ErrorCode::PeerUnavailable,
                    "Peer closed connection without responding",
                )),
            }
        };
        tokio::time::timeout(timeout, exchange).await.map_err(|_| {
            CoreError::new(
                ErrorCode::PeerUnavailable,
                format!("Timed out connecting to peer at {target_addr}"),
            )
        })?
    }

    /// Executes a pairing v2 TLS exchange (`PairV2Submit`, `PairV2SasHello`, `PairV2PollStatus`).
    /// When `expected_server_fp` is `Some(fp)`, pins the server certificate fingerprint during the TLS handshake.
    /// Returns `(response, server_cert_pem, server_cert_fingerprint_blake3)`.
    pub async fn send_pairing_request_with_tls(
        &self,
        identity_mgr: &IdentityManager,
        local_identity: &DeviceIdentity,
        target_addr: SocketAddr,
        expected_server_fp: Option<&str>,
        request: &PeerRequest,
        timeout: Duration,
    ) -> Result<(PeerResponse, String, String), CoreError> {
        let client_cfg = match expected_server_fp {
            Some(fp) => identity_mgr.build_pinned_fingerprint_client_config(local_identity, fp)?,
            None => identity_mgr.build_ephemeral_pairing_client_config(local_identity)?,
        };
        let connector = TlsConnector::from(client_cfg);
        let exchange = async {
            let tcp = TcpStream::connect(target_addr).await?;
            let _ = tcp.set_nodelay(true);
            let server_name = ServerName::try_from("pairing.orcsync.local".to_string())
                .map_err(|e| CoreError::new(ErrorCode::ValidationError, format!("Invalid SNI: {e}")))?;
            let mut tls_stream = connector.connect(server_name, tcp).await.map_err(|e| {
                CoreError::new(
                    ErrorCode::Unauthorized,
                    format!("Pairing TLS handshake failed: {e}"),
                )
            })?;
            let (server_cert_pem, server_cert_fp) = {
                let (_, client_conn) = tls_stream.get_ref();
                let pem = extract_peer_cert_pem(client_conn).ok_or_else(|| {
                    CoreError::new(ErrorCode::Unauthorized, "Peer presented no server certificate")
                })?;
                let fp = extract_peer_cert_fingerprint(client_conn, &()).ok_or_else(|| {
                    CoreError::new(ErrorCode::Unauthorized, "Peer certificate fingerprint unavailable")
                })?;
                (pem, fp)
            };
            write_frame(&mut tls_stream, request).await?;
            match read_frame::<_, PeerResponse>(&mut tls_stream).await? {
                Some(PeerResponse::Error { error }) => Err(error),
                Some(resp) => Ok((resp, server_cert_pem, server_cert_fp)),
                None => Err(CoreError::new(
                    ErrorCode::PeerUnavailable,
                    "Peer closed pairing connection without responding",
                )),
            }
        };
        tokio::time::timeout(timeout, exchange).await.map_err(|_| {
            CoreError::new(
                ErrorCode::PeerUnavailable,
                format!("Timed out connecting to peer at {target_addr}"),
            )
        })?
    }
}

#[cfg(test)]
mod tests {
    use super::annotate_remote_peer_error;
    use crate::domain::{CoreError, ErrorCode};

    #[test]
    fn annotates_remote_permission_and_io_errors_without_double_prefixing() {
        let perm = annotate_remote_peer_error(CoreError::new(
            ErrorCode::MissingPermission,
            "I/O error (PermissionDenied)",
        ));
        assert_eq!(perm.code, ErrorCode::MissingPermission);
        assert_eq!(perm.message, "Remote peer: I/O error (PermissionDenied)");

        let already = annotate_remote_peer_error(perm.clone());
        assert_eq!(already.message, perm.message);

        let revoked = annotate_remote_peer_error(CoreError::new(
            ErrorCode::Revoked,
            "Contract revision has been revoked",
        ));
        assert_eq!(revoked.message, "Contract revision has been revoked");
    }
}

