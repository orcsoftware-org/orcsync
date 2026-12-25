use super::{
    build_v2_recovery_record, ContractMigrationStatusSummary, MigrationEngine,
    MIGRATION_CANCEL_CHECK_INTERVAL_BYTES, MIGRATION_COPY_BUFFER_BYTES, SAF_MIGRATION_BATCH_SIZE,
    SAF_MIGRATION_CONCURRENCY,
};
use crate::domain::{
    ArchiveEntryId, CoreError, DurabilityGuarantee, ErrorCode, MigrationItemClassification,
    MigrationItemState, MigrationJobId, StreamingHasher, TargetNamingPolicy,
};
use crate::persistence::{
    ArchiveEntryRecord, MigratedEntryBatchCommit, MigrationItemRecord, MigrationJobRecord,
};
use crate::platform::{
    stat_regular_file_no_follow, stream_verify_file_digest, CancellationFlag,
    LocalFilesystemTargetAdapter, SameFsMoveOutcome, TargetAdapter,
};
use crate::routing::allocate_collision_safe_path;
use chrono::{DateTime, Utc};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

impl MigrationEngine {
    /// - Runs up to `SAF_MIGRATION_CONCURRENCY` workers in parallel per batch of `SAF_MIGRATION_BATCH_SIZE`
    /// - Keeps mandatory read-back BLAKE3 verification on every file
    /// - Commits SQLite ledger + syncs recovery dir ONCE per batch instead of 4 full transactions per file
    /// - Never removes old source files until after the durable batch SQLite commit succeeds
    #[allow(clippy::too_many_arguments)]
    pub(super) async fn execute_saf_items_parallel_batched(
        &self,
        job: &mut MigrationJobRecord,
        items: &[MigrationItemRecord],
        doc: &crate::contracts::ContractDocument,
        cancel: &CancellationFlag,
        removed_rel_paths_by_source_root: &mut BTreeMap<String, Vec<String>>,
        adapter_cache: &mut HashMap<String, Arc<dyn TargetAdapter>>,
    ) -> Result<bool, CoreError> {
        struct PreparedSafCommit {
            item: MigrationItemRecord,
            resolved_rel: String,
            rec_ref: String,
            migrated_at: DateTime<Utc>,
            newly_detected_conflict: bool,
            source_already_removed_by_rename: bool,
        }
        enum WorkerOutcome {
            Prepared(Box<PreparedSafCommit>),
            SkippedMissing {
                item: MigrationItemRecord,
                reason: String,
            },
            Cancelled,
            Failed {
                item: MigrationItemRecord,
                message: String,
            },
        }

        // Preload all archive_entries for this contract in 1 SQLite read instead of N per-file reads.
        let entries_by_id: HashMap<ArchiveEntryId, ArchiveEntryRecord> = self
            .store
            .list_archive_entries_for_contract(&job.contract_id)
            .await?
            .into_iter()
            .map(|e| (e.archive_entry_id.clone(), e))
            .collect();

        // 1. Finish any items that crashed previously in `LedgerUpdated` state (source cleanup only).
        let mut ledger_completed: Vec<(ArchiveEntryId, String)> = Vec::new();
        let mut pending: Vec<&MigrationItemRecord> = Vec::new();
        for item in items {
            match item.state {
                MigrationItemState::Completed
                | MigrationItemState::SkippedMissing
                | MigrationItemState::SkippedUnroutable
                | MigrationItemState::Acknowledged => continue,
                MigrationItemState::LedgerUpdated => {
                    if cancel.is_cancelled() {
                        if !ledger_completed.is_empty() {
                            self.store
                                .mark_migration_items_completed_batch(
                                    &job.job_id,
                                    &ledger_completed,
                                )
                                .await?;
                        }
                        return Ok(true);
                    }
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
                    ledger_completed
                        .push((item.archive_entry_id.clone(), resolved_rel.to_string()));
                }
                _ => pending.push(item),
            }
        }
        if !ledger_completed.is_empty() {
            self.store
                .mark_migration_items_completed_batch(&job.job_id, &ledger_completed)
                .await?;
        }

        if pending.is_empty() {
            return Ok(false);
        }

        // Pre-resolve all distinct source and target roots once (1 `/target/check` per root total).
        for item in &pending {
            let _ = self
                .resolve_cached_adapter(adapter_cache, &item.target_root)
                .await;
            if let Some(ref sr) = item.source_root {
                let _ = self.resolve_cached_adapter(adapter_cache, sr).await;
            }
        }

        let force_exdev = self.force_exdev.load(Ordering::SeqCst);
        let job_id = job.job_id.clone();
        let target_policy_seq = job.target_policy_seq;

        // Group pending items into collision-disjoint batches of up to SAF_MIGRATION_BATCH_SIZE.
        let mut idx = 0usize;
        while idx < pending.len() {
            if cancel.is_cancelled() {
                return Ok(true);
            }

            let mut batch: Vec<&MigrationItemRecord> = Vec::with_capacity(SAF_MIGRATION_BATCH_SIZE);
            let mut batch_targets: std::collections::HashSet<(String, String)> =
                std::collections::HashSet::with_capacity(SAF_MIGRATION_BATCH_SIZE);

            while idx < pending.len() && batch.len() < SAF_MIGRATION_BATCH_SIZE {
                let candidate = pending[idx];
                let tgt_rel = candidate
                    .resolved_target_rel_path
                    .as_deref()
                    .unwrap_or(&candidate.target_rel_path)
                    .to_string();
                let key = (candidate.target_root.clone(), tgt_rel);
                if !batch_targets.insert(key) {
                    // Defer duplicate target path to next batch so concurrent workers never collide.
                    break;
                }
                batch.push(candidate);
                idx += 1;
            }

            let sem = Arc::new(tokio::sync::Semaphore::new(SAF_MIGRATION_CONCURRENCY));
            let mut join_set: tokio::task::JoinSet<WorkerOutcome> = tokio::task::JoinSet::new();

            for item in batch {
                let Some(entry) = entries_by_id.get(&item.archive_entry_id).cloned() else {
                    self.store
                        .update_migration_item_state(
                            &job_id,
                            &item.archive_entry_id,
                            MigrationItemState::SkippedMissing,
                            None,
                            Some("Archive ledger entry no longer exists"),
                        )
                        .await?;
                    continue;
                };
                let Some(src_root) = item.source_root.clone() else {
                    self.store
                        .update_migration_item_state(
                            &job_id,
                            &item.archive_entry_id,
                            MigrationItemState::SkippedMissing,
                            None,
                            Some("Source root unknown"),
                        )
                        .await?;
                    continue;
                };
                let Some(src_rel) = item.source_rel_path.clone() else {
                    self.store
                        .update_migration_item_state(
                            &job_id,
                            &item.archive_entry_id,
                            MigrationItemState::SkippedMissing,
                            None,
                            Some("Source relative path unknown"),
                        )
                        .await?;
                    continue;
                };

                let src_adapter = match self.resolve_cached_adapter(adapter_cache, &src_root).await {
                    Ok(a) => a,
                    Err(e) => {
                        self.store
                            .update_migration_item_state(
                                &job_id,
                                &item.archive_entry_id,
                                MigrationItemState::Failed,
                                None,
                                Some(&e.message),
                            )
                            .await?;
                        job.failed_count += 1;
                        job.last_error = Some(e.message);
                        job.updated_at = Utc::now();
                        self.store.update_migration_job(job).await?;
                        continue;
                    }
                };
                let target_adapter = match self
                    .resolve_cached_adapter(adapter_cache, &item.target_root)
                    .await
                {
                    Ok(a) => a,
                    Err(e) => {
                        self.store
                            .update_migration_item_state(
                                &job_id,
                                &item.archive_entry_id,
                                MigrationItemState::Failed,
                                None,
                                Some(&e.message),
                            )
                            .await?;
                        job.failed_count += 1;
                        job.last_error = Some(e.message);
                        job.updated_at = Utc::now();
                        self.store.update_migration_job(job).await?;
                        continue;
                    }
                };

                let naming_policy = doc
                    .target_terms
                    .get(&entry.mapping_id)
                    .map(|t| t.naming_policy.clone())
                    .unwrap_or_default();
                let item_owned = item.clone();
                let cancel_clone = cancel.clone();
                let sem_clone = sem.clone();
                let job_id_clone = job_id.clone();

                join_set.spawn(async move {
                    let Ok(_permit) = sem_clone.acquire_owned().await else {
                        return WorkerOutcome::Cancelled;
                    };
                    if cancel_clone.is_cancelled() {
                        return WorkerOutcome::Cancelled;
                    }
                    match Self::prepare_single_saf_migration_item(
                        &job_id_clone,
                        &item_owned,
                        &entry,
                        &src_root,
                        &src_rel,
                        src_adapter,
                        target_adapter,
                        &naming_policy,
                        &cancel_clone,
                        force_exdev,
                    )
                    .await
                    {
                        Ok(Some((
                            resolved_rel,
                            rec_ref,
                            migrated_at,
                            newly_detected_conflict,
                            source_already_removed_by_rename,
                        ))) => WorkerOutcome::Prepared(Box::new(PreparedSafCommit {
                            item: item_owned,
                            resolved_rel,
                            rec_ref,
                            migrated_at,
                            newly_detected_conflict,
                            source_already_removed_by_rename,
                        })),
                        Ok(None) => WorkerOutcome::SkippedMissing {
                            item: item_owned,
                            reason: "Source file disappeared or failed verification before migration"
                                .to_string(),
                        },
                        Err(e) if e.code == ErrorCode::Cancelled => WorkerOutcome::Cancelled,
                        Err(e) => WorkerOutcome::Failed {
                            item: item_owned,
                            message: e.message,
                        },
                    }
                });
            }

            let mut prepared: Vec<PreparedSafCommit> = Vec::new();
            let mut missing: Vec<(MigrationItemRecord, String)> = Vec::new();
            let mut failed: Vec<(MigrationItemRecord, String)> = Vec::new();
            let mut saw_cancel = false;

            while let Some(res) = join_set.join_next().await {
                match res {
                    Ok(WorkerOutcome::Prepared(p)) => prepared.push(*p),
                    Ok(WorkerOutcome::SkippedMissing { item, reason }) => {
                        missing.push((item, reason))
                    }
                    Ok(WorkerOutcome::Cancelled) => saw_cancel = true,
                    Ok(WorkerOutcome::Failed { item, message }) => failed.push((item, message)),
                    Err(join_err) => {
                        return Err(CoreError::new(
                            ErrorCode::InternalFailure,
                            format!("SAF migration worker task failed: {join_err}"),
                        ));
                    }
                }
            }

            // Flush recovery sidecar dir(s) ONCE, then commit the entire prepared batch in 1 SQLite tx.
            if !prepared.is_empty() {
                let mut synced_roots: std::collections::HashSet<String> =
                    std::collections::HashSet::new();
                for p in &prepared {
                    if synced_roots.insert(p.item.target_root.clone()) {
                        if let Some(ta) = adapter_cache.get(&p.item.target_root) {
                            let _ = ta.sync_recovery_dir().await;
                        }
                    }
                }

                let last_file_name = prepared
                    .last()
                    .and_then(|p| p.resolved_rel.rsplit('/').next())
                    .map(|s| s.to_string());
                let batch_commits: Vec<MigratedEntryBatchCommit> = prepared
                    .iter()
                    .map(|p| MigratedEntryBatchCommit {
                        archive_entry_id: p.item.archive_entry_id.clone(),
                        new_storage_root: p.item.target_root.clone(),
                        new_routed_relative_path: p.resolved_rel.clone(),
                        new_policy_seq: target_policy_seq,
                        new_recovery_record_ref: p.rec_ref.clone(),
                        migrated_at: p.migrated_at,
                        increment_moved_bytes: Some(p.item.byte_len),
                        increment_conflict: p.newly_detected_conflict
                            && p.item.classification != MigrationItemClassification::Conflict,
                    })
                    .collect();

                self.store
                    .commit_migrated_entries_batch_atomically(
                        &job_id,
                        &batch_commits,
                        last_file_name.as_deref(),
                    )
                    .await?;

                // Step 5: Cleanup old source copies & old sidecars ONLY after durable batch SQLite commit.
                let mut completed_pairs: Vec<(ArchiveEntryId, String)> =
                    Vec::with_capacity(prepared.len());
                for p in &prepared {
                    if !p.source_already_removed_by_rename {
                        self.cleanup_old_source_after_commit(
                            &p.item,
                            &p.resolved_rel,
                            None,
                            removed_rel_paths_by_source_root,
                            adapter_cache,
                        )
                        .await?;
                    } else if let (Some(sr), Some(sp)) =
                        (p.item.source_root.as_deref(), p.item.source_rel_path.as_deref())
                    {
                        if sr != p.item.target_root {
                            if let Ok(sa) = self.resolve_cached_adapter(adapter_cache, sr).await {
                                let _ = sa
                                    .remove_recovery_record(p.item.archive_entry_id.as_str())
                                    .await;
                            }
                        }
                        removed_rel_paths_by_source_root
                            .entry(sr.to_string())
                            .or_default()
                            .push(sp.to_string());
                    }
                    completed_pairs
                        .push((p.item.archive_entry_id.clone(), p.resolved_rel.clone()));
                }

                self.store
                    .mark_migration_items_completed_batch(&job_id, &completed_pairs)
                    .await?;
                if let Ok(Some(fresh_job)) = self.store.get_migration_job(&job_id).await {
                    self.emit_migration_summary(
                        &ContractMigrationStatusSummary::from_job(&fresh_job),
                        false,
                    );
                }
            }

            for (item, reason) in missing {
                self.store
                    .update_migration_item_state(
                        &job_id,
                        &item.archive_entry_id,
                        MigrationItemState::SkippedMissing,
                        None,
                        Some(&reason),
                    )
                    .await?;
            }

            if !failed.is_empty() {
                for (item, message) in &failed {
                    self.store
                        .update_migration_item_state(
                            &job_id,
                            &item.archive_entry_id,
                            MigrationItemState::Failed,
                            None,
                            Some(message),
                        )
                        .await?;
                }
                *job = self
                    .store
                    .get_migration_job(&job_id)
                    .await?
                    .unwrap_or_else(|| job.clone());
                job.failed_count += failed.len() as u64;
                job.last_error = failed.last().map(|(_, m)| m.clone());
                job.updated_at = Utc::now();
                self.store.update_migration_job(job).await?;
            }

            if saw_cancel || cancel.is_cancelled() {
                return Ok(true);
            }
        }

        Ok(false)
    }

    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    async fn prepare_single_saf_migration_item(
        job_id: &MigrationJobId,
        item: &MigrationItemRecord,
        entry: &ArchiveEntryRecord,
        src_root: &str,
        src_rel: &str,
        src_adapter: Arc<dyn TargetAdapter>,
        target_adapter: Arc<dyn TargetAdapter>,
        naming_policy: &TargetNamingPolicy,
        cancel: &CancellationFlag,
        force_exdev: bool,
    ) -> Result<Option<(String, String, DateTime<Utc>, bool, bool)>, CoreError> {
        cancel.check()?;

        // Step 1: Verify source bytes (avoid redundant SAF stat if source is local POSIX).
        let local_src_full: Option<PathBuf> = if let Some(src_root_path) = src_adapter.root_path() {
            let local = LocalFilesystemTargetAdapter::with_default_desktop_capabilities(&src_root_path);
            Some(local.resolve_publish_path(src_rel)?)
        } else {
            None
        };

        let source_verified = if let Some(ref src_full) = local_src_full {
            match stat_regular_file_no_follow(src_full).await? {
                Some(st) if !st.is_symlink && st.is_regular_file && st.byte_len == item.byte_len => {
                    stream_verify_file_digest(src_full, item.byte_len, &item.content_digest).await?
                }
                _ => false,
            }
        } else {
            src_adapter
                .verify_published(src_rel, item.byte_len, &item.content_digest)
                .await
                .unwrap_or(false)
        };

        let initial_target_rel = item
            .resolved_target_rel_path
            .as_deref()
            .unwrap_or(&item.target_rel_path)
            .to_string();
        let mut resolved_rel = initial_target_rel.clone();
        let mut already_verified_at_target = false;
        let mut newly_detected_conflict = false;
        let mut source_already_removed_by_rename = false;

        // If source is missing, still check if target already holds verified bytes (crash resume).
        if !source_verified || item.state == MigrationItemState::VerifiedAtTarget {
            if target_adapter
                .verify_published(&resolved_rel, item.byte_len, &item.content_digest)
                .await
                .unwrap_or(false)
            {
                already_verified_at_target = true;
            } else if !source_verified {
                return Ok(None);
            }
        }

        // Bulk migration guarantees: preserve AtomicVisibility (when supported) + mandatory
        // ReadBackVerified, while omitting per-file FUSE `fd.sync()` (PowerLossDurable) because
        // the verified source file stays intact until after the batch SQLite commit.
        let mut bulk_guarantees = target_adapter.capabilities().guarantees;
        bulk_guarantees.remove(&DurabilityGuarantee::PowerLossDurable);

        if !already_verified_at_target {
            let can_try_same_root_move = !force_exdev
                && !item.keep_source_copy
                && src_root == item.target_root
                && src_rel != resolved_rel;

            let mut moved_in_place = false;
            if can_try_same_root_move {
                let mut attempt = 0u32;
                loop {
                    match target_adapter
                        .try_same_root_move(src_rel, &resolved_rel)
                        .await?
                    {
                        SameFsMoveOutcome::RenamedInPlace => {
                            moved_in_place = true;
                            source_already_removed_by_rename = true;
                            break;
                        }
                        SameFsMoveOutcome::HardLinked => {
                            moved_in_place = true;
                            break;
                        }
                        SameFsMoveOutcome::TargetExists => {
                            if target_adapter
                                .verify_published(
                                    &resolved_rel,
                                    item.byte_len,
                                    &item.content_digest,
                                )
                                .await
                                .unwrap_or(false)
                            {
                                moved_in_place = true;
                                break;
                            }
                            newly_detected_conflict = true;
                            attempt += 1;
                            if attempt > 32 {
                                return Err(CoreError::new(
                                    ErrorCode::Conflict,
                                    format!(
                                        "Unable to allocate conflict-free SAF destination for {initial_target_rel}"
                                    ),
                                ));
                            }
                            let disambig = if attempt == 1 {
                                item.archive_entry_id.as_str().to_string()
                            } else {
                                format!("{}_{attempt}", item.archive_entry_id.as_str())
                            };
                            resolved_rel = allocate_collision_safe_path(
                                &initial_target_rel,
                                &item.content_digest,
                                &disambig,
                                naming_policy,
                                |c| c == initial_target_rel || c == resolved_rel,
                            )?;
                        }
                        SameFsMoveOutcome::NeedsCrossFsCopy => break,
                    }
                }
            }

            if !moved_in_place {
                // Fast path: POSIX -> SAF streams directly from verified local source file without staging!
                let mut published_directly = false;
                if let Some(ref src_full) = local_src_full {
                    let mut attempt = 0u32;
                    loop {
                        cancel.check()?;
                        match target_adapter
                            .publish_local_file(
                                src_full,
                                &resolved_rel,
                                item.byte_len,
                                &item.content_digest,
                                &bulk_guarantees,
                            )
                            .await
                        {
                            Ok(true) => {
                                published_directly = true;
                                break;
                            }
                            Ok(false) => break,
                            Err(e) if e.code == ErrorCode::Conflict => {
                                newly_detected_conflict = true;
                                attempt += 1;
                                if attempt > 32 {
                                    return Err(e);
                                }
                                let disambig = if attempt == 1 {
                                    item.archive_entry_id.as_str().to_string()
                                } else {
                                    format!("{}_{attempt}", item.archive_entry_id.as_str())
                                };
                                resolved_rel = allocate_collision_safe_path(
                                    &initial_target_rel,
                                    &item.content_digest,
                                    &disambig,
                                    naming_policy,
                                    |c| c == initial_target_rel || c == resolved_rel,
                                )?;
                            }
                            Err(e) => return Err(e),
                        }
                    }
                }

                // Fallback: SAF -> SAF cross-tree copy via ephemeral local staging (no staging fsync).
                if !published_directly {
                    let staging_id =
                        format!("mig_{}_{}", job_id.as_str(), item.archive_entry_id.as_str());
                    let _ = target_adapter.remove_staging(&staging_id).await;
                    let _ = target_adapter.prepare_staging(&staging_id).await?;
                    let mut reader = src_adapter.open_published_read_stream(src_rel).await?;
                    let mut hasher = StreamingHasher::new();
                    let buf_len = (item.byte_len as usize).clamp(4096, MIGRATION_COPY_BUFFER_BYTES);
                    let mut buf = vec![0u8; buf_len];
                    let mut offset: u64 = 0;
                    let mut since_cancel_check: u64 = 0;

                    if let Some(mut writer) = target_adapter
                        .open_staging_writer(&staging_id, 0, item.byte_len)
                        .await?
                    {
                        loop {
                            let n = reader.read(&mut buf).await?;
                            if n == 0 {
                                break;
                            }
                            writer.write_all(&buf[..n]).await?;
                            hasher.update(&buf[..n]);
                            offset = offset.saturating_add(n as u64);
                            since_cancel_check = since_cancel_check.saturating_add(n as u64);
                            if since_cancel_check >= MIGRATION_CANCEL_CHECK_INTERVAL_BYTES {
                                since_cancel_check = 0;
                                cancel.check()?;
                            }
                        }
                        writer.flush().await?;
                    } else {
                        loop {
                            let n = reader.read(&mut buf).await?;
                            if n == 0 {
                                break;
                            }
                            offset = target_adapter
                                .append_staging_chunk(&staging_id, offset, &buf[..n])
                                .await?;
                            hasher.update(&buf[..n]);
                            since_cancel_check = since_cancel_check.saturating_add(n as u64);
                            if since_cancel_check >= MIGRATION_CANCEL_CHECK_INTERVAL_BYTES {
                                since_cancel_check = 0;
                                cancel.check()?;
                            }
                        }
                    }

                    let (actual_digest, hashed_len) = hasher.finalize();
                    if offset != item.byte_len
                        || hashed_len != item.byte_len
                        || actual_digest != item.content_digest
                    {
                        let _ = target_adapter.remove_staging(&staging_id).await;
                        return Err(CoreError::new(
                            ErrorCode::IntegrityFailure,
                            format!(
                                "SAF migration copy verification failed for {}: expected len={}, actual len={offset}",
                                item.archive_entry_id, item.byte_len
                            ),
                        ));
                    }

                    let mut attempt = 0u32;
                    loop {
                        cancel.check()?;
                        match target_adapter
                            .publish_staged(
                                &staging_id,
                                &resolved_rel,
                                item.byte_len,
                                &item.content_digest,
                                &bulk_guarantees,
                            )
                            .await
                        {
                            Ok(()) => break,
                            Err(e) if e.code == ErrorCode::Conflict => {
                                newly_detected_conflict = true;
                                attempt += 1;
                                if attempt > 32 {
                                    let _ = target_adapter.remove_staging(&staging_id).await;
                                    return Err(e);
                                }
                                let disambig = if attempt == 1 {
                                    item.archive_entry_id.as_str().to_string()
                                } else {
                                    format!("{}_{attempt}", item.archive_entry_id.as_str())
                                };
                                resolved_rel = allocate_collision_safe_path(
                                    &initial_target_rel,
                                    &item.content_digest,
                                    &disambig,
                                    naming_policy,
                                    |c| c == initial_target_rel || c == resolved_rel,
                                )?;
                            }
                            Err(e) => {
                                let _ = target_adapter.remove_staging(&staging_id).await;
                                return Err(e);
                            }
                        }
                    }
                }
            }
        }

        // Write v2 recovery sidecar atomically (directory is fsynced once per batch before SQLite commit).
        let migrated_at = Utc::now();
        let rec = build_v2_recovery_record(
            entry,
            &item.target_root,
            &resolved_rel,
            Some(migrated_at),
            entry.refreshed_at,
        );
        let rec_ref = target_adapter.write_recovery_record(&rec, false).await?;
        Ok(Some((
            resolved_rel,
            rec_ref,
            migrated_at,
            newly_detected_conflict,
            source_already_removed_by_rename,
        )))
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) async fn execute_saf_migration_item(
        &self,
        job: &MigrationJobRecord,
        item: &MigrationItemRecord,
        entry: &ArchiveEntryRecord,
        src_root: &str,
        src_rel: &str,
        naming_policy: &TargetNamingPolicy,
        cancel: &CancellationFlag,
        removed_rel_paths_by_source_root: &mut BTreeMap<String, Vec<String>>,
        adapter_cache: &mut HashMap<String, Arc<dyn TargetAdapter>>,
    ) -> Result<(), CoreError> {
        let src_adapter = self.resolve_cached_adapter(adapter_cache, src_root).await?;
        let target_adapter = self
            .resolve_cached_adapter(adapter_cache, &item.target_root)
            .await?;

        let staging_id = format!("mig_{}_{}", job.job_id.as_str(), item.archive_entry_id.as_str());
        if item.state == MigrationItemState::Copying {
            let _ = target_adapter.remove_staging(&staging_id).await;
        }

        // Step 1: Verify source bytes
        let source_verified = src_adapter
            .verify_published(src_rel, item.byte_len, &item.content_digest)
            .await
            .unwrap_or(false);

        // Step 2: Non-destructive target resolution
        let initial_target_rel = item
            .resolved_target_rel_path
            .as_deref()
            .unwrap_or(&item.target_rel_path)
            .to_string();
        let mut resolved_rel = initial_target_rel.clone();
        let mut already_verified_at_target = false;
        let mut newly_detected_conflict = false;

        if target_adapter.stat_published(&resolved_rel).await?.is_some() {
            if target_adapter
                .verify_published(&resolved_rel, item.byte_len, &item.content_digest)
                .await
                .unwrap_or(false)
            {
                already_verified_at_target = true;
            } else {
                newly_detected_conflict = true;
                let mut attempt = 0u32;
                loop {
                    let cand = if attempt == 0 {
                        allocate_collision_safe_path(
                            &initial_target_rel,
                            &item.content_digest,
                            item.archive_entry_id.as_str(),
                            naming_policy,
                            |c| c == initial_target_rel,
                        )?
                    } else {
                        allocate_collision_safe_path(
                            &initial_target_rel,
                            &item.content_digest,
                            &format!("{}_{attempt}", item.archive_entry_id.as_str()),
                            naming_policy,
                            |c| c == initial_target_rel || c == resolved_rel,
                        )?
                    };
                    if target_adapter.stat_published(&cand).await?.is_none() {
                        resolved_rel = cand;
                        break;
                    }
                    if target_adapter
                        .verify_published(&cand, item.byte_len, &item.content_digest)
                        .await
                        .unwrap_or(false)
                    {
                        resolved_rel = cand;
                        already_verified_at_target = true;
                        break;
                    }
                    attempt += 1;
                    if attempt > 32 {
                        return Err(CoreError::new(
                            ErrorCode::Conflict,
                            format!("Unable to allocate conflict-free SAF destination for {initial_target_rel}"),
                        ));
                    }
                }
            }
        }

        if !already_verified_at_target && !source_verified {
            self.store
                .update_migration_item_state(
                    &job.job_id,
                    &item.archive_entry_id,
                    MigrationItemState::SkippedMissing,
                    None,
                    Some("Source file disappeared or failed verification before migration"),
                )
                .await?;
            return Ok(());
        }

        // Step 3: Move in-place (same SAF tree) or verified streaming copy via local POSIX staging
        let mut source_already_removed_by_rename = false;
        if !already_verified_at_target {
            let can_try_same_root_move = !self.force_exdev.load(Ordering::SeqCst)
                && !item.keep_source_copy
                && src_root == item.target_root
                && src_rel != resolved_rel;

            let mut moved_in_place = false;
            if can_try_same_root_move {
                match target_adapter
                    .try_same_root_move(src_rel, &resolved_rel)
                    .await?
                {
                    SameFsMoveOutcome::RenamedInPlace => {
                        moved_in_place = true;
                        source_already_removed_by_rename = true;
                    }
                    SameFsMoveOutcome::HardLinked => {
                        moved_in_place = true;
                    }
                    SameFsMoveOutcome::TargetExists => {
                        newly_detected_conflict = true;
                        resolved_rel = allocate_collision_safe_path(
                            &initial_target_rel,
                            &item.content_digest,
                            item.archive_entry_id.as_str(),
                            naming_policy,
                            |c| c == initial_target_rel || c == resolved_rel,
                        )?;
                    }
                    SameFsMoveOutcome::NeedsCrossFsCopy => {}
                }
            }

            if !moved_in_place {
                self.store
                    .update_migration_item_state(
                        &job.job_id,
                        &item.archive_entry_id,
                        MigrationItemState::Copying,
                        Some(&resolved_rel),
                        None,
                    )
                    .await?;

                let _ = target_adapter.remove_staging(&staging_id).await;
                let _ = target_adapter.prepare_staging(&staging_id).await?;
                let mut reader = src_adapter.open_published_read_stream(src_rel).await?;
                let mut hasher = StreamingHasher::new();
                let mut buf = vec![0u8; MIGRATION_COPY_BUFFER_BYTES];
                let mut offset: u64 = 0;
                let mut since_cancel_check: u64 = 0;

                if let Some(mut writer) = target_adapter
                    .open_staging_writer(&staging_id, 0, item.byte_len)
                    .await?
                {
                    loop {
                        let n = reader.read(&mut buf).await?;
                        if n == 0 {
                            break;
                        }
                        writer.write_all(&buf[..n]).await?;
                        hasher.update(&buf[..n]);
                        offset = offset.saturating_add(n as u64);
                        since_cancel_check = since_cancel_check.saturating_add(n as u64);
                        if since_cancel_check >= MIGRATION_CANCEL_CHECK_INTERVAL_BYTES {
                            since_cancel_check = 0;
                            cancel.check()?;
                        }
                    }
                    writer.flush().await?;
                    writer.sync_all().await?;
                } else {
                    loop {
                        let n = reader.read(&mut buf).await?;
                        if n == 0 {
                            break;
                        }
                        offset = target_adapter
                            .append_staging_chunk(&staging_id, offset, &buf[..n])
                            .await?;
                        hasher.update(&buf[..n]);
                        since_cancel_check = since_cancel_check.saturating_add(n as u64);
                        if since_cancel_check >= MIGRATION_CANCEL_CHECK_INTERVAL_BYTES {
                            since_cancel_check = 0;
                            cancel.check()?;
                        }
                    }
                }

                let (actual_digest, hashed_len) = hasher.finalize();
                if offset != item.byte_len
                    || hashed_len != item.byte_len
                    || actual_digest != item.content_digest
                {
                    let _ = target_adapter.remove_staging(&staging_id).await;
                    return Err(CoreError::new(
                        ErrorCode::IntegrityFailure,
                        format!(
                            "SAF migration copy verification failed for {}: expected len={}, actual len={offset}",
                            item.archive_entry_id, item.byte_len
                        ),
                    ));
                }

                let target_guarantees = target_adapter.capabilities().guarantees;
                let durable = target_guarantees.contains(&DurabilityGuarantee::PowerLossDurable);
                target_adapter
                    .verify_staging(&staging_id, item.byte_len, &item.content_digest, durable)
                    .await?;
                target_adapter
                    .publish_staged(
                        &staging_id,
                        &resolved_rel,
                        item.byte_len,
                        &item.content_digest,
                        &target_guarantees,
                    )
                    .await?;
            }
        }

        // Step 4: Write durable v2 recovery record + commit SQLite ledger
        let migrated_at = Utc::now();
        let rec = build_v2_recovery_record(
            entry,
            &item.target_root,
            &resolved_rel,
            Some(migrated_at),
            entry.refreshed_at,
        );
        let rec_ref = target_adapter.write_recovery_record(&rec, true).await?;

        self.store
            .update_migration_item_state(
                &job.job_id,
                &item.archive_entry_id,
                MigrationItemState::VerifiedAtTarget,
                Some(&resolved_rel),
                None,
            )
            .await?;

        self.store
            .commit_migrated_entry_atomically(
                &job.job_id,
                &item.archive_entry_id,
                &item.target_root,
                &resolved_rel,
                job.target_policy_seq,
                &rec_ref,
                migrated_at,
                MigrationItemState::LedgerUpdated,
                Some(item.byte_len),
                newly_detected_conflict && item.classification != MigrationItemClassification::Conflict,
            )
            .await?;

        // Step 5: Cleanup old source & sidecar ONLY after SQLite commit succeeded
        if !source_already_removed_by_rename {
            self.cleanup_old_source_after_commit(
                item,
                &resolved_rel,
                None,
                removed_rel_paths_by_source_root,
                adapter_cache,
            )
            .await?;
        } else {
            if src_root != item.target_root {
                let _ = src_adapter
                    .remove_recovery_record(item.archive_entry_id.as_str())
                    .await;
            }
            removed_rel_paths_by_source_root
                .entry(src_root.to_string())
                .or_default()
                .push(src_rel.to_string());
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
}
