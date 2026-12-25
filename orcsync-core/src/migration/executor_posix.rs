use super::coordinator::MigrationGateGuard;
use super::types::{ContractMigrationStatusSummary, MigrationFaultPoint};
use super::{
    build_v2_recovery_record, same_filesystem_roots, MigrationEngine,
    DEFAULT_INCOMING_DRAIN_TIMEOUT, MIGRATION_CANCEL_CHECK_INTERVAL_BYTES,
    MIGRATION_COPY_BUFFER_BYTES,
};
use crate::contracts::ContractManager;
use crate::domain::{
    ContentDigest, ContractId, CoreError, ErrorCode, MigrationItemClassification,
    MigrationItemState, MigrationJobId, MigrationJobStatus, StreamingHasher, TargetNamingPolicy,
};
use crate::persistence::{ArchiveEntryRecord, MigrationItemRecord, MigrationJobRecord};
use crate::platform::{
    os_available_space_bytes, publish_staged_noreplace_path, stat_regular_file_no_follow,
    stream_verify_file_digest, sync_directory_if_supported, try_same_fs_noreplace_link_or_move,
    two_step_case_only_rename, CancellationFlag, LocalFilesystemTargetAdapter, SameFsMoveOutcome,
    TargetAdapter,
};
use crate::routing::allocate_collision_safe_path;
use chrono::Utc;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

impl MigrationEngine {
    /// Executes a planned or interrupted migration job cleanly and crash-safely (ADR-0002 D3).
    pub async fn execute_migration_job(
        &self,
        job_id: &MigrationJobId,
        cancel: CancellationFlag,
    ) -> Result<ContractMigrationStatusSummary, CoreError> {
        let job = self
            .store
            .get_migration_job(job_id)
            .await?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::NotFound,
                    format!("Migration job {job_id} not found"),
                )
            })?;

        if matches!(
            job.status,
            MigrationJobStatus::Completed
                | MigrationJobStatus::CompletedWithMissing
                | MigrationJobStatus::Superseded
        ) {
            return Ok(ContractMigrationStatusSummary::from_job(&job));
        }

        let gate = self
            .coordinator
            .acquire_migration_gate(
                &job.contract_id,
                cancel.clone(),
                DEFAULT_INCOMING_DRAIN_TIMEOUT,
            )
            .await;
        self.execute_migration_job_with_gate(job_id, cancel, gate)
            .await
    }

    pub(super) async fn execute_migration_job_with_gate(
        &self,
        job_id: &MigrationJobId,
        cancel: CancellationFlag,
        _gate: MigrationGateGuard,
    ) -> Result<ContractMigrationStatusSummary, CoreError> {
        // Re-read job under the gate in case it was superseded while waiting.
        let mut job = self
            .store
            .get_migration_job(job_id)
            .await?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::NotFound,
                    format!("Migration job {job_id} not found"),
                )
            })?;
        if matches!(
            job.status,
            MigrationJobStatus::Completed
                | MigrationJobStatus::CompletedWithMissing
                | MigrationJobStatus::Superseded
        ) {
            return Ok(ContractMigrationStatusSummary::from_job(&job));
        }

        // Step [3] of D3.1: finalize Verified/Publishing stagings, discard incomplete Receiving stagings
        let incomplete_stagings = self
            .store
            .list_incomplete_target_stagings_for_contract(&job.contract_id)
            .await?;
        for st in incomplete_stagings {
            if matches!(
                st.publication_state,
                crate::domain::PublicationState::Verified
                    | crate::domain::PublicationState::Publishing
            ) {
                let _ = self
                    .archive
                    .finalize_and_publish_delivery_bypassing_migration_gate(&st.delivery_id)
                    .await;
            }
        }
        let removed_receiving = self
            .store
            .delete_receiving_target_stagings_for_contract(&job.contract_id)
            .await?;
        if !removed_receiving.is_empty() {
            self.archive
                .remove_staging_files_for_contract(&job.contract_id, &removed_receiving)
                .await;
        }

        job.status = MigrationJobStatus::Migrating;
        job.updated_at = Utc::now();
        self.store.update_migration_job(&job).await?;
        let _ = self
            .store
            .append_audit_event(
                "migration",
                "migration_started",
                "system",
                &serde_json::json!({
                    "job_id": job.job_id.as_str(),
                    "contract_id": job.contract_id.as_str(),
                    "movable_count": job.movable_count,
                    "missing_count": job.missing_count,
                }),
            )
            .await;

        let items = self.store.list_migration_items(job_id).await?;
        let stored_contract = self
            .store
            .get_latest_contract_revision(&job.contract_id)
            .await?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::NotFound,
                    format!("Contract {} not found", job.contract_id),
                )
            })?;
        let doc = ContractManager::parse_stored_document(&stored_contract)?;

        // Pre-flight real disk space check for pending items that require copy/staging.
        let mut copy_bytes_by_root: BTreeMap<String, (u64, u64)> = BTreeMap::new(); // root -> (max_single, total_keep)
        for item in &items {
            if !matches!(
                item.state,
                MigrationItemState::Planned | MigrationItemState::Copying
            ) {
                continue;
            }
            let entry = copy_bytes_by_root
                .entry(item.target_root.clone())
                .or_insert((0, 0));
            let needs_copy = item.keep_source_copy
                || self.force_exdev.load(Ordering::SeqCst)
                || !same_filesystem_roots(item.source_root.as_deref(), &item.target_root);
            if needs_copy {
                entry.0 = entry.0.max(item.byte_len);
                if item.keep_source_copy {
                    entry.1 = entry.1.saturating_add(item.byte_len);
                }
            }
        }
        for (target_root, (max_single, total_keep)) in copy_bytes_by_root {
            let required = max_single.max(total_keep);
            if required == 0 {
                continue;
            }
            if let Some(avail) = self.available_space_for_root(&target_root).await? {
                if avail < required.saturating_add(self.min_free_bytes) {
                    let msg = format!(
                        "Insufficient free space at destination ({avail} bytes available, need {} + {} reserve)",
                        required, self.min_free_bytes
                    );
                    job.status = MigrationJobStatus::Failed;
                    job.last_error = Some(msg.clone());
                    job.updated_at = Utc::now();
                    job.completed_at = Some(Utc::now());
                    self.store.update_migration_job(&job).await?;
                    let _ = self
                        .store
                        .append_audit_event(
                            "migration",
                            "migration_failed",
                            "system",
                            &serde_json::json!({
                                "job_id": job.job_id.as_str(),
                                "contract_id": job.contract_id.as_str(),
                                "reason": "insufficient_space",
                            }),
                        )
                        .await;
                    return Err(CoreError::new(ErrorCode::InsufficientSpace, msg));
                }
            }
        }

        let mut removed_rel_paths_by_source_root: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut adapter_cache: HashMap<String, Arc<dyn TargetAdapter>> = HashMap::new();
        let mut last_current_file_update: Option<tokio::time::Instant> = None;
        let mut cancelled = false;

        let use_parallel_saf = self.fault_point.read().await.is_none()
            && items.iter().any(|i| {
                !matches!(
                    i.state,
                    MigrationItemState::Completed
                        | MigrationItemState::SkippedMissing
                        | MigrationItemState::SkippedUnroutable
                        | MigrationItemState::Acknowledged
                ) && (i.target_root.starts_with("content://")
                    || i.source_root
                        .as_deref()
                        .is_some_and(|s| s.starts_with("content://")))
            });

        if use_parallel_saf {
            cancelled = self
                .execute_saf_items_parallel_batched(
                    &mut job,
                    &items,
                    &doc,
                    &cancel,
                    &mut removed_rel_paths_by_source_root,
                    &mut adapter_cache,
                )
                .await?;
        } else {
            for item in &items {
                if matches!(
                    item.state,
                    MigrationItemState::Completed
                        | MigrationItemState::SkippedMissing
                        | MigrationItemState::SkippedUnroutable
                        | MigrationItemState::Acknowledged
                ) {
                    continue;
                }
                if cancel.is_cancelled() {
                    cancelled = true;
                    break;
                }

                let now_inst = tokio::time::Instant::now();
                let should_update_current_file = last_current_file_update
                    .map(|prev| now_inst.duration_since(prev) >= Duration::from_millis(250))
                    .unwrap_or(true);
                if should_update_current_file {
                    let file_display_name = item
                        .target_rel_path
                        .rsplit('/')
                        .next()
                        .unwrap_or(&item.target_rel_path)
                        .to_string();
                    self.store
                        .update_migration_job_current_file(job_id, Some(&file_display_name))
                        .await?;
                    last_current_file_update = Some(now_inst);
                    if let Ok(Some(fresh_job)) = self.store.get_migration_job(job_id).await {
                        self.emit_migration_summary(
                            &ContractMigrationStatusSummary::from_job(&fresh_job),
                            false,
                        );
                    }
                }

                let Some(entry) = self.store.get_archive_entry(&item.archive_entry_id).await? else {
                    self.store
                        .update_migration_item_state(
                            job_id,
                            &item.archive_entry_id,
                            MigrationItemState::SkippedMissing,
                            None,
                            Some("Archive ledger entry no longer exists"),
                        )
                        .await?;
                    continue;
                };

                let naming_policy = doc
                    .target_terms
                    .get(&entry.mapping_id)
                    .map(|t| t.naming_policy.clone())
                    .unwrap_or_default();

                match self
                    .execute_single_item(
                        &job,
                        item,
                        &entry,
                        &naming_policy,
                        &cancel,
                        &mut removed_rel_paths_by_source_root,
                        &mut adapter_cache,
                    )
                    .await
                {
                    Ok(()) => {}
                    Err(e) if e.code == ErrorCode::Cancelled => {
                        cancelled = true;
                        break;
                    }
                    Err(e) => {
                        let is_fault = e.message.starts_with("Simulated migration fault");
                        if is_fault {
                            return Err(e);
                        }
                        self.store
                            .update_migration_item_state(
                                job_id,
                                &item.archive_entry_id,
                                MigrationItemState::Failed,
                                None,
                                Some(&e.message),
                            )
                            .await?;
                        job = self
                            .store
                            .get_migration_job(job_id)
                            .await?
                            .unwrap_or(job);
                        job.failed_count += 1;
                        job.last_error = Some(e.message.clone());
                        job.updated_at = Utc::now();
                        self.store.update_migration_job(&job).await?;
                    }
                }
            }
        }

        // Safely prune empty generated subdirectories beneath each source root (ADR-0002 D3.6 / ADR-0003 D5)
        for (src_root, removed_paths) in &removed_rel_paths_by_source_root {
            if !removed_paths.is_empty() {
                if let Ok(adapter) = self.archive.adapter_for_root(src_root).await {
                    let _ = adapter.prune_empty_parents(removed_paths).await;
                }
            }
        }

        // Reload latest counters committed atomically by per-item transactions
        job = self
            .store
            .get_migration_job(job_id)
            .await?
            .unwrap_or(job);
        let refreshed_items = self.store.list_migration_items(job_id).await?;
        let actual_missing = refreshed_items
            .iter()
            .filter(|i| i.state == MigrationItemState::SkippedMissing)
            .count() as u64;
        let actual_failed = refreshed_items
            .iter()
            .filter(|i| i.state == MigrationItemState::Failed)
            .count() as u64;
        job.missing_count = actual_missing;
        job.failed_count = actual_failed;
        job.current_file_name = None;
        let finished_at = Utc::now();
        job.updated_at = finished_at;

        if job.status == MigrationJobStatus::Superseded {
            // Leave superseded untouched.
        } else if cancelled {
            job.status = MigrationJobStatus::Cancelled;
            job.completed_at = Some(finished_at);
            self.store.update_migration_job(&job).await?;
            let _ = self
                .store
                .append_audit_event(
                    "migration",
                    "migration_cancelled",
                    "user",
                    &serde_json::json!({
                        "job_id": job.job_id.as_str(),
                        "contract_id": job.contract_id.as_str(),
                        "moved_count": job.moved_count,
                    }),
                )
                .await;
        } else if job.failed_count > 0 {
            job.status = MigrationJobStatus::Failed;
            job.completed_at = Some(finished_at);
            self.store.update_migration_job(&job).await?;
            let _ = self
                .store
                .append_audit_event(
                    "migration",
                    "migration_failed",
                    "system",
                    &serde_json::json!({
                        "job_id": job.job_id.as_str(),
                        "contract_id": job.contract_id.as_str(),
                        "failed_count": job.failed_count,
                        "moved_count": job.moved_count,
                    }),
                )
                .await;
        } else if job.missing_count > 0 {
            job.status = MigrationJobStatus::CompletedWithMissing;
            job.completed_at = Some(finished_at);
            self.store.update_migration_job(&job).await?;
            let _ = self
                .store
                .append_audit_event(
                    "migration",
                    "migration_completed_with_missing",
                    "system",
                    &serde_json::json!({
                        "job_id": job.job_id.as_str(),
                        "contract_id": job.contract_id.as_str(),
                        "moved_count": job.moved_count,
                        "missing_count": job.missing_count,
                        "conflict_count": job.conflict_count,
                    }),
                )
                .await;
        } else {
            job.status = MigrationJobStatus::Completed;
            job.completed_at = Some(finished_at);
            self.store.update_migration_job(&job).await?;
            let _ = self
                .store
                .append_audit_event(
                    "migration",
                    "migration_completed",
                    "system",
                    &serde_json::json!({
                        "job_id": job.job_id.as_str(),
                        "contract_id": job.contract_id.as_str(),
                        "moved_count": job.moved_count,
                        "conflict_count": job.conflict_count,
                    }),
                )
                .await;
        }

        let final_summary = ContractMigrationStatusSummary::from_job(&job);
        self.emit_migration_summary(&final_summary, true);
        Ok(final_summary)
    }

    #[allow(clippy::too_many_arguments)]
    async fn execute_single_item(
        &self,
        job: &MigrationJobRecord,
        item: &MigrationItemRecord,
        entry: &ArchiveEntryRecord,
        naming_policy: &TargetNamingPolicy,
        cancel: &CancellationFlag,
        removed_rel_paths_by_source_root: &mut BTreeMap<String, Vec<String>>,
        adapter_cache: &mut HashMap<String, Arc<dyn TargetAdapter>>,
    ) -> Result<(), CoreError> {
        // Resume fast-path: if a crash occurred AFTER SQLite ledger commit (state == LedgerUpdated),
        // jump straight to Step 5 (source cleanup + sidecar cleanup + mark Completed).
        if item.state == MigrationItemState::LedgerUpdated {
            let resolved_rel = item
                .resolved_target_rel_path
                .as_deref()
                .unwrap_or(&item.target_rel_path);
            self.cleanup_old_source_after_commit(
                item,
                resolved_rel,
                None,
                removed_rel_paths_by_source_root,
                adapter_cache,
            )
            .await?;
            self.store
                .update_migration_item_state(
                    &job.job_id,
                    &item.archive_entry_id,
                    MigrationItemState::Completed,
                    Some(resolved_rel),
                    None,
                )
                .await?;
            return Ok(());
        }

        let Some(src_root) = item.source_root.as_deref() else {
            self.store
                .update_migration_item_state(
                    &job.job_id,
                    &item.archive_entry_id,
                    MigrationItemState::SkippedMissing,
                    None,
                    Some("Source root unknown"),
                )
                .await?;
            return Ok(());
        };
        let Some(src_rel) = item.source_rel_path.as_deref() else {
            self.store
                .update_migration_item_state(
                    &job.job_id,
                    &item.archive_entry_id,
                    MigrationItemState::SkippedMissing,
                    None,
                    Some("Source relative path unknown"),
                )
                .await?;
            return Ok(());
        };

        if src_root.starts_with("content://") || item.target_root.starts_with("content://") {
            return self
                .execute_saf_migration_item(
                    job,
                    item,
                    entry,
                    src_root,
                    src_rel,
                    naming_policy,
                    cancel,
                    removed_rel_paths_by_source_root,
                    adapter_cache,
                )
                .await;
        }

        let target_adapter =
            LocalFilesystemTargetAdapter::with_default_desktop_capabilities(&item.target_root);
        let src_adapter = LocalFilesystemTargetAdapter::with_default_desktop_capabilities(src_root);
        let src_full = src_adapter.resolve_publish_path(src_rel)?;

        // Clean any leftover partial staging from an interrupted `copying` crash
        let staging_id = format!("mig_{}_{}", job.job_id.as_str(), item.archive_entry_id.as_str());
        if item.state == MigrationItemState::Copying {
            let _ = target_adapter.remove_staging(&staging_id).await;
        }

        // Step 1: Pre-move source verification (unless resuming from VerifiedAtTarget where target already has bytes)
        let mut src_dev_ino: Option<(u64, u64)> = None;
        let mut source_verified = false;
        if let Some(st) = stat_regular_file_no_follow(&src_full).await? {
            if !st.is_symlink && st.is_regular_file && st.byte_len == item.byte_len {
                if stream_verify_file_digest(&src_full, item.byte_len, &item.content_digest)
                    .await?
                {
                    src_dev_ino = st.dev_ino;
                    source_verified = true;
                }
            }
        }

        // Step 2: Non-destructive target resolution
        let initial_target_rel = item
            .resolved_target_rel_path
            .as_deref()
            .unwrap_or(&item.target_rel_path)
            .to_string();
        let initial_target_full = target_adapter.resolve_publish_path(&initial_target_rel)?;

        let mut resolved_rel = initial_target_rel.clone();
        let mut resolved_full = initial_target_full.clone();
        let mut already_verified_at_target = false;
        let mut did_case_only_rename = false;
        let mut newly_detected_conflict = false;

        if let Some(dst_st) = stat_regular_file_no_follow(&initial_target_full).await? {
            let same_physical = src_dev_ino.is_some() && src_dev_ino == dst_st.dev_ino;
            if same_physical && src_full != initial_target_full {
                // Case-only rename on a case-insensitive filesystem (E5)
                two_step_case_only_rename(
                    &src_full,
                    &initial_target_full,
                    item.archive_entry_id.as_str(),
                )
                .await?;
                did_case_only_rename = true;
                already_verified_at_target = true;
            } else if !dst_st.is_symlink
                && dst_st.is_regular_file
                && dst_st.byte_len == item.byte_len
                && stream_verify_file_digest(
                    &initial_target_full,
                    item.byte_len,
                    &item.content_digest,
                )
                .await?
            {
                // Target already holds identical verified bytes (e.g. crash recovery at VerifiedAtTarget)
                already_verified_at_target = true;
            } else {
                // Unrelated file occupies target path — NEVER overwrite (E6).
                // Allocate deterministic collision-safe sibling checking disk occupancy.
                if item.classification != MigrationItemClassification::Conflict {
                    newly_detected_conflict = true;
                }
                let disambiguated = allocate_collision_safe_path(
                    &initial_target_rel,
                    &item.content_digest,
                    item.archive_entry_id.as_str(),
                    naming_policy,
                    |cand| {
                        let Ok(p) = target_adapter.resolve_publish_path(cand) else {
                            return true;
                        };
                        std::fs::symlink_metadata(&p).is_ok()
                    },
                )?;
                resolved_rel = disambiguated;
                resolved_full = target_adapter.resolve_publish_path(&resolved_rel)?;
            }
        }

        if !already_verified_at_target && !source_verified {
            // Source vanished or changed externally before we moved it.
            self.store
                .update_migration_item_state(
                    &job.job_id,
                    &item.archive_entry_id,
                    MigrationItemState::SkippedMissing,
                    None,
                    Some("Source file disappeared or changed before migration"),
                )
                .await?;
            return Ok(());
        }

        // Step 3: Relocate bytes (same-FS non-overwriting hard_link / renameat2, or cross-FS staged copy)
        let mut source_already_removed_by_rename = did_case_only_rename;
        if !already_verified_at_target {
            let mut need_cross_fs_copy = item.keep_source_copy;
            if !need_cross_fs_copy {
                match try_same_fs_noreplace_link_or_move(
                    &src_full,
                    &resolved_full,
                    self.force_exdev.load(Ordering::SeqCst),
                )
                .await?
                {
                    SameFsMoveOutcome::HardLinked => {}
                    SameFsMoveOutcome::RenamedInPlace => {
                        source_already_removed_by_rename = true;
                    }
                    SameFsMoveOutcome::NeedsCrossFsCopy => {
                        need_cross_fs_copy = true;
                    }
                    SameFsMoveOutcome::TargetExists => {
                        // Concurrent file appeared at target — check if identical or re-disambiguate.
                        if !stream_verify_file_digest(
                            &resolved_full,
                            item.byte_len,
                            &item.content_digest,
                        )
                        .await?
                        {
                            if item.classification != MigrationItemClassification::Conflict {
                                newly_detected_conflict = true;
                            }
                            resolved_rel = allocate_collision_safe_path(
                                &resolved_rel,
                                &item.content_digest,
                                item.archive_entry_id.as_str(),
                                naming_policy,
                                |cand| {
                                    let Ok(p) = target_adapter.resolve_publish_path(cand) else {
                                        return true;
                                    };
                                    std::fs::symlink_metadata(&p).is_ok()
                                },
                            )?;
                            resolved_full = target_adapter.resolve_publish_path(&resolved_rel)?;
                            need_cross_fs_copy = true;
                        }
                    }
                }
            }

            if need_cross_fs_copy {
                self.store
                    .update_migration_item_state(
                        &job.job_id,
                        &item.archive_entry_id,
                        MigrationItemState::Copying,
                        Some(&resolved_rel),
                        None,
                    )
                    .await?;

                let staging_dir = target_adapter.staging_dir();
                tokio::fs::create_dir_all(&staging_dir).await?;
                let staging_path = target_adapter.staging_file_path(&staging_id)?;

                let copy_res = self
                    .stream_copy_and_verify(
                        &src_full,
                        &staging_path,
                        item.byte_len,
                        &item.content_digest,
                        cancel,
                    )
                    .await;
                if let Err(e) = copy_res {
                    let _ = tokio::fs::remove_file(&staging_path).await;
                    return Err(e);
                }

                if *self.fault_point.read().await == Some(MigrationFaultPoint::AfterCopyBeforePublish)
                {
                    return Err(CoreError::new(
                        ErrorCode::InternalFailure,
                        "Simulated migration fault: AfterCopyBeforePublish",
                    ));
                }

                let published = publish_staged_noreplace_path(&staging_path, &resolved_full, true)
                    .await?;
                if !published {
                    // Concurrent target appeared during copy: check if identical else disambiguate
                    if !stream_verify_file_digest(
                        &resolved_full,
                        item.byte_len,
                        &item.content_digest,
                    )
                    .await?
                    {
                        if item.classification != MigrationItemClassification::Conflict {
                            newly_detected_conflict = true;
                        }
                        resolved_rel = allocate_collision_safe_path(
                            &resolved_rel,
                            &item.content_digest,
                            item.archive_entry_id.as_str(),
                            naming_policy,
                            |cand| {
                                let Ok(p) = target_adapter.resolve_publish_path(cand) else {
                                    return true;
                                };
                                std::fs::symlink_metadata(&p).is_ok()
                            },
                        )?;
                        resolved_full = target_adapter.resolve_publish_path(&resolved_rel)?;
                        let published2 =
                            publish_staged_noreplace_path(&staging_path, &resolved_full, true)
                                .await?;
                        if !published2 {
                            let _ = tokio::fs::remove_file(&staging_path).await;
                            return Err(CoreError::new(
                                ErrorCode::Conflict,
                                "Destination path occupied concurrently during migration publish",
                            ));
                        }
                    } else {
                        let _ = tokio::fs::remove_file(&staging_path).await;
                    }
                }
            }

            self.store
                .update_migration_item_state(
                    &job.job_id,
                    &item.archive_entry_id,
                    MigrationItemState::VerifiedAtTarget,
                    Some(&resolved_rel),
                    None,
                )
                .await?;
        }

        if *self.fault_point.read().await
            == Some(MigrationFaultPoint::AfterPublishBeforeLedgerCommit)
        {
            return Err(CoreError::new(
                ErrorCode::InternalFailure,
                "Simulated migration fault: AfterPublishBeforeLedgerCommit",
            ));
        }

        // Step 4: Write v2 recovery sidecar & commit SQLite ledger atomically
        let migrated_at = Utc::now();
        let recovery_rec = build_v2_recovery_record(
            entry,
            &item.target_root,
            &resolved_rel,
            Some(migrated_at),
            entry.refreshed_at,
        );
        let new_recovery_ref = target_adapter
            .write_recovery_record(&recovery_rec, true)
            .await?;

        self.store
            .commit_migrated_entry_atomically(
                &job.job_id,
                &item.archive_entry_id,
                &item.target_root,
                &resolved_rel,
                job.target_policy_seq,
                &new_recovery_ref,
                migrated_at,
                MigrationItemState::LedgerUpdated,
                Some(item.byte_len),
                newly_detected_conflict,
            )
            .await?;

        if *self.fault_point.read().await
            == Some(MigrationFaultPoint::AfterLedgerCommitBeforeSourceUnlink)
        {
            return Err(CoreError::new(
                ErrorCode::InternalFailure,
                "Simulated migration fault: AfterLedgerCommitBeforeSourceUnlink",
            ));
        }

        // Step 5: Cleanup old source & old sidecar ONLY after SQLite commit succeeded
        if !source_already_removed_by_rename {
            self.cleanup_old_source_after_commit(
                item,
                &resolved_rel,
                src_dev_ino,
                removed_rel_paths_by_source_root,
                adapter_cache,
            )
            .await?;
        } else if let (Some(sr), Some(sp)) = (&item.source_root, &item.source_rel_path) {
            if sr != &item.target_root {
                if let Ok(sa) = self.resolve_cached_adapter(adapter_cache, sr).await {
                    let _ = sa
                        .remove_recovery_record(item.archive_entry_id.as_str())
                        .await;
                }
            }
            removed_rel_paths_by_source_root
                .entry(sr.clone())
                .or_default()
                .push(sp.clone());
        }

        self.store
            .update_migration_item_state(
                &job.job_id,
                &item.archive_entry_id,
                MigrationItemState::Completed,
                Some(&resolved_rel),
                None,
            )
            .await?;
        Ok(())
    }

    /// Adapter-based migration path used whenever the source or target root is an Android SAF
    /// `content://` tree URI (ADR-0003 D5). Supports POSIX ↔ SAF and SAF ↔ SAF migrations with
    /// same-root `moveDocument` fast path and verified copy-then-delete fallback.
    #[allow(clippy::too_many_arguments)]
    /// High-throughput crash-safe bulk SAF migration pipeline:
    /// - Streams verified local POSIX files directly to Android SAF (zero redundant staging copy)

    pub(super) async fn resolve_cached_adapter(
        &self,
        cache: &mut HashMap<String, Arc<dyn TargetAdapter>>,
        root: &str,
    ) -> Result<Arc<dyn TargetAdapter>, CoreError> {
        if let Some(existing) = cache.get(root) {
            return Ok(existing.clone());
        }
        let adapter = self.archive.adapter_for_root(root).await?;
        cache.insert(root.to_string(), adapter.clone());
        Ok(adapter)
    }

    pub(super) async fn cleanup_old_source_after_commit(
        &self,
        item: &MigrationItemRecord,
        resolved_target_rel: &str,
        expected_src_dev_ino: Option<(u64, u64)>,
        removed_rel_paths_by_source_root: &mut BTreeMap<String, Vec<String>>,
        adapter_cache: &mut HashMap<String, Arc<dyn TargetAdapter>>,
    ) -> Result<(), CoreError> {
        let Some(src_root) = item.source_root.as_deref() else {
            return Ok(());
        };
        let Some(src_rel) = item.source_rel_path.as_deref() else {
            return Ok(());
        };
        let src_adapter = self.resolve_cached_adapter(adapter_cache, src_root).await?;

        if !item.keep_source_copy && (src_root != item.target_root || src_rel != resolved_target_rel)
        {
            // Double-check live refcount across all archive_entries so shared content is NEVER unlinked.
            let remaining_refs = self
                .store
                .count_other_archive_entries_sharing_physical_file(
                    src_root,
                    src_rel,
                    &ContractId::new("__none__").expect("valid sentinel"),
                )
                .await?;
            if remaining_refs == 0 {
                let unlinked = src_adapter
                    .remove_verified_published(src_rel, item.byte_len, expected_src_dev_ino)
                    .await?;
                if unlinked {
                    removed_rel_paths_by_source_root
                        .entry(src_root.to_string())
                        .or_default()
                        .push(src_rel.to_string());
                }
            }
        }

        if src_root != item.target_root {
            let _ = src_adapter
                .remove_recovery_record(item.archive_entry_id.as_str())
                .await;
        }
        Ok(())
    }

    async fn stream_copy_and_verify(
        &self,
        src_full: &Path,
        staging_path: &Path,
        expected_len: u64,
        expected_digest: &ContentDigest,
        cancel: &CancellationFlag,
    ) -> Result<(), CoreError> {
        let mut reader = tokio::fs::File::open(src_full).await?;
        let mut writer = tokio::fs::File::create(staging_path).await?;
        let mut hasher = StreamingHasher::new();
        let mut buf = vec![0u8; MIGRATION_COPY_BUFFER_BYTES];
        let mut copied: u64 = 0;
        let mut since_cancel_check: u64 = 0;

        loop {
            let n = reader.read(&mut buf).await?;
            if n == 0 {
                break;
            }
            writer.write_all(&buf[..n]).await?;
            hasher.update(&buf[..n]);
            copied = copied.saturating_add(n as u64);
            since_cancel_check = since_cancel_check.saturating_add(n as u64);
            if since_cancel_check >= MIGRATION_CANCEL_CHECK_INTERVAL_BYTES {
                since_cancel_check = 0;
                cancel.check()?;
            }
        }
        writer.flush().await?;
        writer.sync_all().await?;
        if let Some(parent) = staging_path.parent() {
            let _ = sync_directory_if_supported(parent).await;
        }

        let (actual_digest, hashed_bytes) = hasher.finalize();
        if copied != expected_len || hashed_bytes != expected_len || &actual_digest != expected_digest
        {
            return Err(CoreError::new(
                ErrorCode::IntegrityFailure,
                format!(
                    "Cross-FS migration copy verification failed: expected len={expected_len} digest={expected_digest}, actual len={copied} digest={actual_digest}"
                ),
            ));
        }
        Ok(())
    }

    async fn available_space_for_root(&self, root: &str) -> Result<Option<u64>, CoreError> {
        let default = self.archive.target_adapter();
        if default.root_identifier() == root {
            return default.available_space_bytes().await;
        }
        if let Ok(adapter) = self.archive.adapter_for_root(root).await {
            return adapter.available_space_bytes().await;
        }
        Ok(os_available_space_bytes(Path::new(root)))
    }
}
