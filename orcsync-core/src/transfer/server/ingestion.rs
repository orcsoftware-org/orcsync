use super::{FrameAction, PeerTargetServer};
use crate::archive::{DeliveryManifestOffer, ManifestAdmissionOutcome};
use crate::contracts::validate_protocol_version;
use crate::domain::{
    ContractId, ContractState, CoreError, DeliveryId, DeviceId, ErrorCode, SessionId,
};
use crate::management::CoreEventPayload;
use crate::migration::IncomingSessionGuard;
use crate::platform::CancellationFlag;
use crate::protocol::{
    write_frame, PeerResponse, DEFAULT_TRANSFER_CHUNK_BYTES, STREAM_IO_BUFFER_BYTES,
};
use crate::transfer::progress::{short_file_name, ActiveTransferGuard};
use crate::transfer::TransferFaultInjection;
use chrono::Utc;
use std::collections::{BTreeSet, HashMap};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// Maximum number of manifest offers permitted in a single `OfferManifests` RPC (ADR-0010 D5).
pub const MAX_OFFER_MANIFESTS_PER_RPC: usize = 256;

/// Per-connection mutable state for an active source-initiated ingestion session.
pub(super) struct IngestionSessionState {
    active_session: Option<(SessionId, ContractId)>,
    incoming_session_guard: Option<IncomingSessionGuard>,
    session_cancel: Option<CancellationFlag>,
    offered_deliveries: BTreeSet<DeliveryId>,
    offered_meta: HashMap<DeliveryId, (String, u64)>,
    download_guard: Option<ActiveTransferGuard>,
    committed_files: u64,
    committed_bytes: u64,
    sample_files: Vec<String>,
    session_recorded: bool,
    stream_buf: Vec<u8>,
}

impl IngestionSessionState {
    pub(super) fn new() -> Self {
        Self {
            active_session: None,
            incoming_session_guard: None,
            session_cancel: None,
            offered_deliveries: BTreeSet::new(),
            offered_meta: HashMap::new(),
            download_guard: None,
            committed_files: 0,
            committed_bytes: 0,
            sample_files: Vec::new(),
            session_recorded: false,
            stream_buf: vec![0u8; STREAM_IO_BUFFER_BYTES],
        }
    }
}

impl PeerTargetServer {
    pub(super) async fn handle_begin_ingestion_session(
        &self,
        stream: &mut tokio_rustls::server::TlsStream<TcpStream>,
        authenticated_peer_id: &DeviceId,
        session: &mut IngestionSessionState,
        protocol_version: u32,
        contract_id: ContractId,
    ) -> Result<(), CoreError> {
        if let Err(error) = validate_protocol_version(protocol_version) {
            return write_frame(stream, &PeerResponse::Error { error }).await;
        }
        match self
            .validate_session_admission(authenticated_peer_id, &contract_id)
            .await
        {
            Ok(()) => {
                let session_id = SessionId::generate();
                let new_session_cancel = CancellationFlag::new();
                // Release previous session guard first if switching contracts on same socket.
                let _ = session.incoming_session_guard.take();
                match self
                    .migration_coordinator
                    .register_incoming_session(
                        contract_id.clone(),
                        session_id.clone(),
                        new_session_cancel.clone(),
                    )
                    .await
                {
                    Ok(guard) => {
                        if let Some((_, prev_cid)) = session.active_session.take() {
                            if !session.session_recorded {
                                let _ = self
                                    .store
                                    .record_receive_session_progress(&prev_cid, 0, Utc::now())
                                    .await;
                            }
                        }
                        session.incoming_session_guard = Some(guard);
                        session.session_cancel = Some(new_session_cancel);
                        session.active_session = Some((session_id.clone(), contract_id));
                        session.offered_deliveries.clear();
                        session.offered_meta.clear();
                        session.download_guard = None;
                        session.committed_files = 0;
                        session.committed_bytes = 0;
                        session.sample_files.clear();
                        session.session_recorded = false;
                        write_frame(stream, &PeerResponse::IngestionSessionAdmitted { session_id })
                            .await
                    }
                    Err(error) => write_frame(stream, &PeerResponse::Error { error }).await,
                }
            }
            Err(error) => write_frame(stream, &PeerResponse::Error { error }).await,
        }
    }

    pub(super) async fn handle_offer_manifests(
        &self,
        stream: &mut tokio_rustls::server::TlsStream<TcpStream>,
        authenticated_peer_id: &DeviceId,
        session: &mut IngestionSessionState,
        session_id: SessionId,
        manifests: Vec<DeliveryManifestOffer>,
    ) -> Result<FrameAction, CoreError> {
        let Some((ref active_sid, ref active_cid)) = session.active_session else {
            write_frame(
                stream,
                &PeerResponse::Error {
                    error: CoreError::new(ErrorCode::ValidationError, "No active ingestion session"),
                },
            )
            .await?;
            return Ok(FrameAction::Continue);
        };
        if &session_id != active_sid {
            write_frame(
                stream,
                &PeerResponse::Error {
                    error: CoreError::new(ErrorCode::ValidationError, "Session ID mismatch"),
                },
            )
            .await?;
            return Ok(FrameAction::Continue);
        }

        if session
            .session_cancel
            .as_ref()
            .is_some_and(|c| c.is_cancelled())
        {
            write_frame(
                stream,
                &PeerResponse::Error {
                    error: CoreError::new(
                        ErrorCode::UnavailableSource,
                        "Target destination migration in progress; retry shortly",
                    ),
                },
            )
            .await?;
            return Ok(FrameAction::Break);
        }
        if manifests.len() > MAX_OFFER_MANIFESTS_PER_RPC {
            write_frame(
                stream,
                &PeerResponse::Error {
                    error: CoreError::new(
                        ErrorCode::ValidationError,
                        format!(
                            "OfferManifests batch size ({}) exceeds maximum ({MAX_OFFER_MANIFESTS_PER_RPC})",
                            manifests.len()
                        ),
                    ),
                },
            )
            .await?;
            return Ok(FrameAction::Continue);
        }
        let mut fatal_err = None;
        for m in &manifests {
            if m.source_device_id != *authenticated_peer_id || &m.contract_id != active_cid {
                fatal_err = Some(CoreError::new(
                    ErrorCode::ContractMismatch,
                    "Manifest contract/device identity does not match admitted session",
                ));
                break;
            }
        }

        if let Some(error) = fatal_err {
            write_frame(stream, &PeerResponse::Error { error }).await?;
            return Ok(FrameAction::Continue);
        }

        match self
            .archive
            .admit_delivery_offers_batch(&manifests, self.min_free_bytes)
            .await
        {
            Ok(outcomes) => {
                let mut added_files = 0u64;
                let mut added_bytes = 0u64;
                for (m, (_, outcome)) in manifests.iter().zip(outcomes.iter()) {
                    if let ManifestAdmissionOutcome::AcceptedForTransfer { resume_offset, .. } =
                        outcome
                    {
                        session.offered_deliveries.insert(m.delivery_id.clone());
                        session.offered_meta.insert(
                            m.delivery_id.clone(),
                            (short_file_name(&m.source_relative_path), m.byte_len),
                        );
                        added_files += 1;
                        added_bytes =
                            added_bytes.saturating_add(m.byte_len.saturating_sub(*resume_offset));
                    }
                }
                if added_files > 0 {
                    if let Some(ref g) = session.download_guard {
                        g.add_batch_totals(added_files, added_bytes);
                    } else {
                        session.download_guard = Some(self.active_transfers.begin(
                            "downloading",
                            active_cid.clone(),
                            authenticated_peer_id.clone(),
                            added_files,
                            added_bytes,
                        ));
                    }
                }
                write_frame(stream, &PeerResponse::ManifestAdmissionReport { outcomes }).await?;
            }
            Err(error) => {
                tracing::warn!(
                    code = ?error.code,
                    message = %error.message,
                    "Incoming OfferManifests failed"
                );
                write_frame(stream, &PeerResponse::Error { error }).await?;
            }
        }
        Ok(FrameAction::Continue)
    }

    pub(super) async fn handle_stream_delivery(
        &self,
        stream: &mut tokio_rustls::server::TlsStream<TcpStream>,
        session: &mut IngestionSessionState,
        session_id: SessionId,
        delivery_id: DeliveryId,
        offset: u64,
        byte_len: u64,
    ) -> Result<FrameAction, CoreError> {
        let Some((ref active_sid, _)) = session.active_session else {
            write_frame(
                stream,
                &PeerResponse::Error {
                    error: CoreError::new(ErrorCode::ValidationError, "No active ingestion session"),
                },
            )
            .await?;
            return Ok(FrameAction::Break);
        };
        if &session_id != active_sid || !session.offered_deliveries.contains(&delivery_id) {
            write_frame(
                stream,
                &PeerResponse::Error {
                    error: CoreError::new(
                        ErrorCode::ValidationError,
                        "StreamDelivery delivery_id was not offered in this session",
                    ),
                },
            )
            .await?;
            return Ok(FrameAction::Break);
        }

        let (target_adapter, mut staging_rec, mut open_file) = match self
            .archive
            .prepare_staging_stream(&delivery_id, offset, byte_len)
            .await
        {
            Ok(res) => res,
            Err(error) => {
                tracing::warn!(
                    code = ?error.code,
                    message = %error.message,
                    "Incoming StreamDelivery staging setup failed"
                );
                write_frame(stream, &PeerResponse::Error { error }).await?;
                // Stream position is now desynchronized because raw bytes follow; close cleanly.
                return Ok(FrameAction::Break);
            }
        };

        let file_name = session
            .offered_meta
            .get(&delivery_id)
            .map(|(n, _)| n.clone())
            .unwrap_or_else(|| short_file_name(&staging_rec.source_relative_path));
        if let Some(ref g) = session.download_guard {
            g.start_file(file_name, staging_rec.byte_len, offset);
        }

        let mut remaining = byte_len;
        let mut write_offset = offset;
        let drop_after_first = *self.fault_injection.read().await
            == Some(TransferFaultInjection::DropConnectionAfterFirstChunk);
        let mut stream_err: Option<CoreError> = None;

        while remaining > 0 {
            let max_read = if drop_after_first {
                let to_drop_boundary = (DEFAULT_TRANSFER_CHUNK_BYTES as u64)
                    .saturating_sub(write_offset.saturating_sub(offset));
                (remaining.min(to_drop_boundary.max(1)) as usize).min(session.stream_buf.len())
            } else {
                (remaining as usize).min(session.stream_buf.len())
            };
            let read_res = tokio::time::timeout(
                std::time::Duration::from_secs(60),
                stream.read(&mut session.stream_buf[..max_read]),
            )
            .await;
            let n = match read_res {
                Ok(Ok(0)) => {
                    stream_err = Some(CoreError::new(
                        ErrorCode::PeerUnavailable,
                        "Source closed connection mid-stream",
                    ));
                    break;
                }
                Ok(Ok(n)) => n,
                Ok(Err(e)) => {
                    stream_err = Some(CoreError::from(e));
                    break;
                }
                Err(_) => {
                    stream_err = Some(CoreError::new(
                        ErrorCode::PeerUnavailable,
                        "Timed out waiting for stream data from peer",
                    ));
                    break;
                }
            };

            let write_res = if let Some(ref mut f) = open_file {
                f.write_all(&session.stream_buf[..n])
                    .await
                    .map_err(CoreError::from)
            } else {
                target_adapter
                    .append_staging_chunk(
                        &staging_rec.staging_id,
                        write_offset,
                        &session.stream_buf[..n],
                    )
                    .await
                    .map(|_| ())
            };

            if let Err(e) = write_res {
                stream_err = Some(e);
                break;
            }

            write_offset += n as u64;
            remaining -= n as u64;
            if let Some(ref g) = session.download_guard {
                g.record_bytes(n as u64);
            }

            if drop_after_first
                && write_offset.saturating_sub(offset) >= DEFAULT_TRANSFER_CHUNK_BYTES as u64
            {
                if let Some(ref mut f) = open_file {
                    let _ = f.flush().await;
                }
                let _ = self
                    .archive
                    .record_staging_bytes_received(&mut staging_rec, write_offset)
                    .await;
                *self.fault_injection.write().await = None;
                return Ok(FrameAction::ReturnOk);
            }
        }

        if let Some(ref mut f) = open_file {
            if let Err(e) = f.flush().await {
                if stream_err.is_none() {
                    stream_err = Some(CoreError::from(e));
                }
            }
        }
        drop(open_file);

        if let Some(error) = stream_err {
            tracing::warn!(
                code = ?error.code,
                message = %error.message,
                "Incoming StreamDelivery interrupted"
            );
            let _ = self
                .archive
                .record_staging_bytes_received(&mut staging_rec, write_offset)
                .await;
            let _ = write_frame(stream, &PeerResponse::Error { error }).await;
            return Ok(FrameAction::Break);
        }

        if let Err(error) = self
            .archive
            .record_staging_bytes_received(&mut staging_rec, write_offset)
            .await
        {
            write_frame(stream, &PeerResponse::Error { error }).await?;
            return Ok(FrameAction::Continue);
        }

        if let Some(ref g) = session.download_guard {
            g.set_phase("finalizing");
        }

        self.finalize_delivery_and_ack(stream, session, &delivery_id, true)
            .await
    }

    pub(super) async fn handle_transfer_chunk(
        &self,
        stream: &mut tokio_rustls::server::TlsStream<TcpStream>,
        session: &mut IngestionSessionState,
        session_id: SessionId,
        delivery_id: DeliveryId,
        offset: u64,
        data: Vec<u8>,
    ) -> Result<FrameAction, CoreError> {
        let Some((ref active_sid, _)) = session.active_session else {
            write_frame(
                stream,
                &PeerResponse::Error {
                    error: CoreError::new(ErrorCode::ValidationError, "No active ingestion session"),
                },
            )
            .await?;
            return Ok(FrameAction::Continue);
        };
        if &session_id != active_sid || !session.offered_deliveries.contains(&delivery_id) {
            write_frame(
                stream,
                &PeerResponse::Error {
                    error: CoreError::new(
                        ErrorCode::ValidationError,
                        "Chunk delivery_id was not offered in this session",
                    ),
                },
            )
            .await?;
            return Ok(FrameAction::Continue);
        }

        match self
            .archive
            .receive_delivery_chunk(&delivery_id, offset, &data)
            .await
        {
            Ok(bytes_received) => {
                if *self.fault_injection.read().await
                    == Some(TransferFaultInjection::DropConnectionAfterFirstChunk)
                {
                    // Clear one-shot fault and drop connection to test resumability
                    *self.fault_injection.write().await = None;
                    return Ok(FrameAction::ReturnOk);
                }
                write_frame(
                    stream,
                    &PeerResponse::ChunkReceived {
                        delivery_id,
                        bytes_received,
                    },
                )
                .await?;
            }
            Err(error) => {
                write_frame(stream, &PeerResponse::Error { error }).await?;
            }
        }
        Ok(FrameAction::Continue)
    }

    pub(super) async fn handle_finalize_delivery(
        &self,
        stream: &mut tokio_rustls::server::TlsStream<TcpStream>,
        session: &mut IngestionSessionState,
        session_id: SessionId,
        delivery_id: DeliveryId,
    ) -> Result<FrameAction, CoreError> {
        let Some((ref active_sid, _)) = session.active_session else {
            write_frame(
                stream,
                &PeerResponse::Error {
                    error: CoreError::new(ErrorCode::ValidationError, "No active ingestion session"),
                },
            )
            .await?;
            return Ok(FrameAction::Continue);
        };
        if &session_id != active_sid || !session.offered_deliveries.contains(&delivery_id) {
            write_frame(
                stream,
                &PeerResponse::Error {
                    error: CoreError::new(
                        ErrorCode::ValidationError,
                        "FinalizeDelivery refers to unoffered delivery_id",
                    ),
                },
            )
            .await?;
            return Ok(FrameAction::Continue);
        }

        self.finalize_delivery_and_ack(stream, session, &delivery_id, false)
            .await
    }

    async fn finalize_delivery_and_ack(
        &self,
        stream: &mut tokio_rustls::server::TlsStream<TcpStream>,
        session: &mut IngestionSessionState,
        delivery_id: &DeliveryId,
        finish_download_guard_file: bool,
    ) -> Result<FrameAction, CoreError> {
        match self.archive.finalize_and_publish_delivery(delivery_id).await {
            Ok(acknowledgement) => {
                session.committed_files += 1;
                if let Some((fname, blen)) = session.offered_meta.get(delivery_id) {
                    session.committed_bytes = session.committed_bytes.saturating_add(*blen);
                    if session.sample_files.len() < 3 {
                        session.sample_files.push(fname.clone());
                    }
                }
                session.session_recorded = true;
                let _ = self
                    .store
                    .record_receive_session_progress(
                        &acknowledgement.contract_id,
                        session.committed_files,
                        Utc::now(),
                    )
                    .await;
                if *self.fault_injection.read().await
                    == Some(TransferFaultInjection::DropAcknowledgementAfterCommit)
                {
                    // Clear one-shot fault and drop connection BEFORE sending ack (Section 14 & 17)
                    *self.fault_injection.write().await = None;
                    return Ok(FrameAction::ReturnOk);
                }
                if finish_download_guard_file {
                    if let Some(ref g) = session.download_guard {
                        g.finish_file();
                    }
                }
                write_frame(
                    stream,
                    &PeerResponse::DeliveryCommitted { acknowledgement },
                )
                .await?;
            }
            Err(error) => {
                tracing::warn!(
                    code = ?error.code,
                    message = %error.message,
                    "Incoming delivery finalization failed"
                );
                write_frame(stream, &PeerResponse::Error { error }).await?;
            }
        }
        Ok(FrameAction::Continue)
    }

    pub(super) async fn finish_ingestion_session_summary(
        &self,
        authenticated_peer_id: &DeviceId,
        session: IngestionSessionState,
    ) {
        let Some((_, cid)) = session.active_session else {
            return;
        };
        if !session.session_recorded {
            let _ = self
                .store
                .record_receive_session_progress(&cid, 0, Utc::now())
                .await;
        } else if session.committed_files > 0 {
            let contract_rec = self.store.get_contract(&cid).await.ok().flatten();
            let is_one_time = contract_rec.as_ref().is_some_and(|c| c.one_time);
            let mapping_label = contract_rec.as_ref().map(|c| c.label.clone());
            let target_endpoint = self
                .store
                .get_contract_binding(&cid)
                .await
                .ok()
                .flatten()
                .and_then(|(_, tgt)| tgt)
                .map(|ep| {
                    let t = ep.trim();
                    if t.is_empty() || t == "default_archive" {
                        self.archive.default_root_identifier()
                    } else {
                        t.to_string()
                    }
                })
                .unwrap_or_else(|| self.archive.default_root_identifier());
            let folder_name =
                crate::management::location::folder_name_from_location(&target_endpoint)
                    .or_else(|| mapping_label.clone());
            let mut payload = serde_json::json!({
                "files_count": session.committed_files,
                "total_bytes": session.committed_bytes,
                "sample_files": session.sample_files,
                "one_time": is_one_time,
                "destination_root": target_endpoint,
            });
            if let Some(ref fname) = folder_name {
                payload["folder_name"] = serde_json::Value::String(fname.clone());
            }
            let _ = self
                .store
                .record_sync_feed_event(&crate::persistence::NewSyncFeedEvent {
                    event_kind: "transfer_batch_received".to_string(),
                    direction: crate::domain::SyncFeedDirection::Incoming,
                    severity: crate::domain::SyncFeedSeverity::Success,
                    action_state: crate::domain::SyncFeedActionState::None,
                    dedup_key: None,
                    peer_device_id: Some(authenticated_peer_id.clone()),
                    contract_id: Some(cid.clone()),
                    mapping_label,
                    title: format!(
                        "Received {} {}",
                        session.committed_files,
                        if session.committed_files == 1 {
                            "file"
                        } else {
                            "files"
                        }
                    ),
                    detail: Some("Saved cleanly • BLAKE3 verified".to_string()),
                    payload_json: payload.to_string(),
                })
                .await;

            // Auto-complete one-time contracts on the receiver as soon as all expected files commit.
            if let Some(ref rec) = contract_rec {
                if rec.one_time && rec.state == ContractState::Active {
                    let expected = rec.one_time_file_count.unwrap_or(0);
                    if expected > 0 {
                        let total_received = self
                            .store
                            .count_archive_entries_by_contract()
                            .await
                            .ok()
                            .and_then(|m| m.get(&cid).map(|(cnt, _)| *cnt))
                            .unwrap_or(0);
                        if total_received >= expected {
                            let cm = crate::contracts::ContractManager::new(self.store.clone());
                            if let Ok(Some(_)) = cm
                                .complete_contract(&cid, "one_time_receiver_complete")
                                .await
                            {
                                self.emit_event(
                                    "contract",
                                    "one_time_contract_completed",
                                    CoreEventPayload::ContractsChanged {
                                        contract_id: Some(cid.clone()),
                                        reason: "one_time_completed".to_string(),
                                    },
                                );
                            }
                        }
                    }
                }
            }

            self.emit_event(
                "collection",
                "received_files_updated",
                CoreEventPayload::CollectionsChanged {
                    collection_id: None,
                    reason: "received_files_updated".to_string(),
                },
            );
            self.emit_feed_updated().await;
        }
    }

    async fn validate_session_admission(
        &self,
        peer_device_id: &DeviceId,
        contract_id: &ContractId,
    ) -> Result<(), CoreError> {
        let stored = match self.store.get_contract(contract_id).await? {
            Some(s) => s,
            None => {
                if let Some(tombstone) = self.store.get_contract_tombstone(contract_id).await? {
                    if tombstone.source_device_id == *peer_device_id
                        && tombstone.terminal_state == ContractState::Revoked
                    {
                        return Err(CoreError::new(
                            ErrorCode::Revoked,
                            "Contract was revoked and deleted on target",
                        ));
                    }
                }
                return Err(CoreError::new(
                    ErrorCode::ContractMismatch,
                    "Contract not found on target",
                ));
            }
        };
        if stored.source_device_id != *peer_device_id {
            return Err(CoreError::new(
                ErrorCode::Unauthorized,
                "Peer device is not the authorized source for this contract",
            ));
        }
        match stored.state {
            ContractState::Active => Ok(()),
            ContractState::Revoked => Err(CoreError::new(
                ErrorCode::Revoked,
                "Contract has been revoked",
            )),
            other => Err(CoreError::new(
                ErrorCode::ContractMismatch,
                format!("Contract is not active (state={other:?})"),
            )),
        }
    }
}
