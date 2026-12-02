use super::{ManagementRequest, ManagementResponse, OrcsyncAgent};
use crate::domain::{CoreError, ErrorCode, SyncFeedActionState, SyncFeedFilter};

impl OrcsyncAgent {
    pub(super) async fn dispatch_feed(
        &self,
        req: ManagementRequest,
        actor: &str,
    ) -> Result<ManagementResponse, CoreError> {
        match req {
            ManagementRequest::QuerySyncFeed {
                before_seq,
                limit,
                filter,
                peer_device_id,
                contract_id,
            } => {
                let eff_limit = limit.unwrap_or(30) as usize;
                let eff_filter = filter.unwrap_or(SyncFeedFilter::All);
                let (items, next_before_seq, has_more, open_attention_count) = self
                    .store
                    .query_sync_feed(
                        before_seq,
                        eff_limit,
                        eff_filter,
                        peer_device_id.as_ref(),
                        contract_id.as_ref(),
                    )
                    .await?;
                Ok(ManagementResponse::SyncFeedPage {
                    items,
                    next_before_seq,
                    has_more,
                    open_attention_count,
                })
            }
            ManagementRequest::DismissFeedEvent { event_id } => {
                let existing = self
                    .store
                    .get_sync_feed_event(&event_id)
                    .await?
                    .ok_or_else(|| {
                        CoreError::new(
                            ErrorCode::NotFound,
                            format!("Sync feed event '{event_id}' not found"),
                        )
                    })?;

                // Atomically delegate `missing_files_detected` dismissal to `AcknowledgeMissingEntries`
                // so the migration ledger and Sync Feed never drift out of sync (ADR-0006 D5.3).
                if existing.event_kind == "missing_files_detected" {
                    if let Some(ref cid) = existing.contract_id {
                        let (acked, _) =
                            self.migration.acknowledge_missing_entries(cid, None).await?;
                        let _ = self
                            .store
                            .append_audit_event(
                                "migration",
                                "missing_entries_acknowledged",
                                actor,
                                &serde_json::json!({
                                    "contract_id": cid.as_str(),
                                    "acknowledged_count": acked,
                                    "via_feed_event_id": event_id,
                                }),
                            )
                            .await;
                    }
                    let updated = self
                        .store
                        .update_sync_feed_action_state(&event_id, SyncFeedActionState::Resolved)
                        .await?;
                    self.emit_event("feed", "sync_feed_event_resolved");
                    return Ok(ManagementResponse::SyncFeedEventUpdated(updated));
                }

                let updated = self
                    .store
                    .update_sync_feed_action_state(&event_id, SyncFeedActionState::Dismissed)
                    .await?;
                self.emit_event("feed", "sync_feed_event_dismissed");
                Ok(ManagementResponse::SyncFeedEventUpdated(updated))
            }
            _ => unreachable!("non-feed request routed to dispatch_feed"),
        }
    }
}
