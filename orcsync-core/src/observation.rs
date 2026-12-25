use crate::contracts::ContractManager;
use crate::domain::{
    AvailabilityState, CollectionId, ContractId, CoreError, ErrorCode, FileId,
    ObservationEventType, RenameHandlingPolicy, ScanOutcome, ScanRunId, SelectionStartMode,
    SpoolObjectId, StreamingHasher, VersionId,
};
use crate::metadata::{extract_metadata_bounded, MAX_METADATA_INSPECTION_BYTES};
use crate::persistence::{
    ActivationBaselineEntry, CapturedVersionRecord, IndexedFileRecord, PersistenceStore,
    SpoolObjectRecord,
};
use crate::platform::{
    CancellationFlag, EnumerationResult, ProviderEntryRef, SourceAdapter, SourceEntryDescriptor,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::RwLock;

const ENUMERATION_CACHE_TTL: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct ScanAndCaptureOptions {
    /// Optional full content verification scan even when size/mtime heuristics match (Section 7).
    pub force_content_verification: bool,
    /// Maximum spool quota in bytes; if exceeded, capture pauses with `ErrorCode::InsufficientSpace` (Section 8).
    pub max_spool_bytes: u64,
    /// Whether to capture new/modified versions into the local spool during this scan pass.
    pub capture_enabled: bool,
    /// How to handle renames/moves when provider_identity or content digest indicates unchanged bytes (Section 18).
    pub rename_policy: RenameHandlingPolicy,
    /// When true, reaching the spool quota ends the current batch cleanly as `ScanOutcome::Partial`
    /// so the caller can transfer & evict spooled files before resuming the next batch.
    #[serde(default)]
    pub pause_capture_when_spool_full: bool,
    /// When true, hashes and extracts metadata directly from the source stream without duplicating
    /// bytes into the local spool (ideal for mobile devices with limited free storage).
    #[serde(default)]
    pub direct_stream_no_spool: bool,
    /// Optional cap on newly captured files per scan pass so large folders can stream in fast batches.
    #[serde(default)]
    pub max_capture_entries: Option<u64>,
    /// Optional soft cap on captured bytes per scan pass (at least 1 file is always captured per pass).
    #[serde(default)]
    pub max_capture_bytes: Option<u64>,
    /// When true, reuses a recently cached directory enumeration from an immediately preceding
    /// partial batch pass instead of re-walking the entire source folder tree (major win on Android SAF).
    #[serde(default)]
    pub reuse_cached_enumeration: bool,
}

impl Default for ScanAndCaptureOptions {
    fn default() -> Self {
        Self {
            force_content_verification: false,
            max_spool_bytes: 2 * 1024 * 1024 * 1024,
            capture_enabled: true,
            rename_policy: RenameHandlingPolicy::CreateNewEntry,
            pause_capture_when_spool_full: false,
            direct_stream_no_spool: false,
            max_capture_entries: None,
            max_capture_bytes: None,
            reuse_cached_enumeration: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct ScanSummary {
    pub scan_run_id: ScanRunId,
    pub collection_id: CollectionId,
    pub generation: u64,
    pub outcome: ScanOutcome,
    pub entries_enumerated: u64,
    pub newly_discovered: u64,
    pub modified_detected: u64,
    pub renamed_detected: u64,
    pub disappeared_detected: u64,
    pub versions_captured: u64,
    pub captures_missed: u64,
    pub skipped_symlinks: u64,
    pub skipped_special_files: u64,
}

/// Result of a watcher-driven targeted dirty-path scan (ADR-0008 Phase 4).
#[derive(Debug, Clone)]
pub struct TargetedScanResult {
    pub summary: ScanSummary,
    pub escalated_to_full_scan: bool,
    pub deferred_retry_paths: Vec<String>,
}

/// Manages local spool files and incremental source observation/capture (Sections 7 & 8).
pub struct ObservationEngine {
    store: PersistenceStore,
    spool_root: PathBuf,
    enumeration_cache: RwLock<BTreeMap<CollectionId, (Instant, EnumerationResult)>>,
}

impl ObservationEngine {
    pub fn new(store: PersistenceStore, spool_root: impl Into<PathBuf>) -> Self {
        Self {
            store,
            spool_root: spool_root.into(),
            enumeration_cache: RwLock::new(BTreeMap::new()),
        }
    }

    pub fn spool_root(&self) -> &Path {
        &self.spool_root
    }

    /// Invalidates any cached directory enumeration for `collection_id` (e.g. on OS watcher or
    /// Android `ContentObserver` source change hint).
    pub async fn invalidate_enumeration_cache(&self, collection_id: &CollectionId) {
        self.enumeration_cache.write().await.remove(collection_id);
    }

    /// Returns `true` if any active `FromActivation` contract bound to `collection_id` still
    /// has an uncaptured (`"pending"`) activation baseline, requiring one complete scan first.
    async fn has_pending_from_activation_baseline(
        &self,
        collection_id: &CollectionId,
    ) -> Result<bool, CoreError> {
        let active_contracts = self.store.list_all_active_contracts().await?;
        for rev in active_contracts {
            let Ok(doc) = ContractManager::parse_stored_document(&rev) else {
                continue;
            };
            for mapping in &doc.source_mappings {
                if mapping.selection_start_mode != SelectionStartMode::FromActivation {
                    continue;
                }
                let bound = self
                    .store
                    .get_contract_mapping_binding(&rev.contract_id, &mapping.mapping_id)
                    .await?;
                if !matches!(bound, Some((Some(ref bound_col), _)) if bound_col == collection_id) {
                    continue;
                }
                let status = self
                    .store
                    .get_activation_baseline_status(
                        &rev.contract_id,
                        rev.revision,
                        &mapping.mapping_id,
                    )
                    .await?;
                if status.as_deref() == Some("pending") {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// Loads already-captured `FromActivation` suppression baselines when every active contract
    /// bound to `collection_id` uses `FromActivation` and has a captured baseline.
    async fn load_captured_from_activation_baselines(
        &self,
        collection_id: &CollectionId,
    ) -> Result<Option<Vec<HashMap<String, (u64, Option<String>)>>>, CoreError> {
        let active_contracts = self.store.list_all_active_contracts().await?;
        let mut found_any_bound = false;
        let mut has_include_existing = false;
        let mut has_unbaselined = false;
        let mut baselines = Vec::new();

        for rev in active_contracts {
            let Ok(doc) = ContractManager::parse_stored_document(&rev) else {
                continue;
            };
            for mapping in &doc.source_mappings {
                let bound = self
                    .store
                    .get_contract_mapping_binding(&rev.contract_id, &mapping.mapping_id)
                    .await?;
                if !matches!(bound, Some((Some(ref bound_col), _)) if bound_col == collection_id) {
                    continue;
                }
                found_any_bound = true;
                if mapping.selection_start_mode != SelectionStartMode::FromActivation {
                    has_include_existing = true;
                    continue;
                }
                let status = self
                    .store
                    .get_activation_baseline_status(
                        &rev.contract_id,
                        rev.revision,
                        &mapping.mapping_id,
                    )
                    .await?;
                if status.as_deref() == Some("captured") {
                    let entries = self
                        .store
                        .list_activation_baseline_entries(
                            &rev.contract_id,
                            rev.revision,
                            &mapping.mapping_id,
                        )
                        .await?;
                    baselines.push(entries);
                } else {
                    has_unbaselined = true;
                }
            }
        }

        if found_any_bound && !has_include_existing && !has_unbaselined && !baselines.is_empty() {
            Ok(Some(baselines))
        } else {
            Ok(None)
        }
    }

    /// Runs a targeted observation & capture pass over only `dirty_relative_paths` reported by an
    /// OS filesystem watcher, avoiding O(N) full directory walks on large folders (ADR-0008 Phase 4).
    ///
    /// Automatically escalates to a complete `run_scan_and_capture` if `dirty_relative_paths` is
    /// empty or if any bound `FromActivation` contract still has a pending baseline.
    pub async fn run_targeted_scan_and_capture(
        &self,
        collection_id: &CollectionId,
        adapter: &dyn SourceAdapter,
        dirty_relative_paths: &[String],
        options: &ScanAndCaptureOptions,
        cancel: &CancellationFlag,
    ) -> Result<TargetedScanResult, CoreError> {
        self.invalidate_enumeration_cache(collection_id).await;

        let normalized_paths: BTreeSet<String> = dirty_relative_paths
            .iter()
            .map(|p| p.replace('\\', "/").trim_matches('/').to_string())
            .filter(|p| !p.is_empty() && !crate::watcher::should_ignore_rel_path(p))
            .collect();

        if normalized_paths.is_empty()
            || self.has_pending_from_activation_baseline(collection_id).await?
        {
            let summary = self
                .run_scan_and_capture(collection_id, adapter, options, cancel)
                .await?;
            return Ok(TargetedScanResult {
                summary,
                escalated_to_full_scan: true,
                deferred_retry_paths: Vec::new(),
            });
        }

        let started_at = Utc::now();
        let generation = self.store.next_scan_generation(collection_id).await?;
        let scan_run_id = ScanRunId::generate();

        let suppression_baselines = self
            .load_captured_from_activation_baselines(collection_id)
            .await?;
        let is_baseline_suppressed = |desc: &SourceEntryDescriptor| -> bool {
            let Some(ref baselines) = suppression_baselines else {
                return false;
            };
            baselines.iter().all(|b| {
                b.get(&desc.relative_path)
                    .is_some_and(|(len, ci)| *len == desc.byte_len && *ci == desc.change_indicator)
            })
        };

        let existing_files = self.store.list_indexed_files(collection_id).await?;
        let mut by_rel_path: BTreeMap<String, IndexedFileRecord> = existing_files
            .iter()
            .cloned()
            .map(|f| (f.relative_path.clone(), f))
            .collect();
        let mut by_provider_identity: BTreeMap<String, IndexedFileRecord> = existing_files
            .iter()
            .filter_map(|f| {
                f.provider_identity
                    .as_ref()
                    .map(|id| (id.clone(), f.clone()))
            })
            .collect();

        let mut entries_examined = 0u64;
        let mut newly_discovered = 0u64;
        let mut modified_detected = 0u64;
        let mut renamed_detected = 0u64;
        let mut disappeared_detected = 0u64;
        let mut versions_captured = 0u64;
        let mut captures_missed = 0u64;
        let mut deferred_retry_paths: Vec<String> = Vec::new();
        let mut missing_by_contract: BTreeMap<ContractId, Vec<String>> = BTreeMap::new();

        for rel in &normalized_paths {
            if cancel.is_cancelled() {
                break;
            }
            entries_examined += 1;

            match adapter.stat_entry(&ProviderEntryRef(rel.clone())).await {
                Ok(desc) => {
                    if let Some(existing) = by_rel_path.get(rel).cloned() {
                        let suppressed = is_baseline_suppressed(&desc);
                        let needs_initial_capture =
                            options.capture_enabled && existing.content_digest.is_none() && !suppressed;
                        let heuristic_changed = existing.byte_len != desc.byte_len
                            || existing.change_indicator != desc.change_indicator
                            || existing.availability_state != AvailabilityState::Available
                            || needs_initial_capture;

                        if heuristic_changed || options.force_content_verification {
                            let updated_file = IndexedFileRecord {
                                file_id: existing.file_id.clone(),
                                collection_id: collection_id.clone(),
                                provider_ref: desc.entry_ref.0.clone(),
                                provider_identity: desc.provider_identity.clone(),
                                relative_path: desc.relative_path.clone(),
                                file_name: desc.file_name.clone(),
                                byte_len: desc.byte_len,
                                change_indicator: desc.change_indicator.clone(),
                                metadata: existing.metadata.clone(),
                                content_digest: existing.content_digest.clone(),
                                last_observed_generation: generation,
                                availability_state: AvailabilityState::Available,
                                updated_at: Utc::now(),
                            };

                            if options.capture_enabled {
                                match self
                                    .capture_entry(
                                        collection_id,
                                        &updated_file,
                                        &desc,
                                        adapter,
                                        generation,
                                        options.max_spool_bytes,
                                        options.direct_stream_no_spool,
                                        cancel,
                                    )
                                    .await
                                {
                                    Ok(ver) => {
                                        let _ = self
                                            .store
                                            .retire_unspooled_pending_deliveries_for_file(
                                                &updated_file.file_id,
                                                Some(&ver.version_id),
                                                "Superseded by newer file version",
                                            )
                                            .await;
                                        modified_detected += 1;
                                        versions_captured += 1;
                                    }
                                    Err(e) if is_transient_lock_error(&e) => {
                                        deferred_retry_paths.push(rel.clone());
                                    }
                                    Err(e) if e.code == ErrorCode::InsufficientSpace => {
                                        if options.pause_capture_when_spool_full {
                                            captures_missed += 1;
                                        } else {
                                            return Err(e);
                                        }
                                    }
                                    Err(_) => {
                                        captures_missed += 1;
                                        let mut missed = updated_file;
                                        missed.availability_state = AvailabilityState::Missed;
                                        self.store
                                            .upsert_indexed_file_with_journal(
                                                &missed,
                                                ObservationEventType::CaptureMissed,
                                                None,
                                                generation,
                                                None,
                                            )
                                            .await?;
                                    }
                                }
                            } else {
                                modified_detected += 1;
                                self.store
                                    .upsert_indexed_file_with_journal(
                                        &updated_file,
                                        ObservationEventType::Modified,
                                        None,
                                        generation,
                                        None,
                                    )
                                    .await?;
                            }
                        }
                        continue;
                    }

                    // Check rename via provider_identity when old path no longer exists.
                    let renamed_from = if let Some(ref pid) = desc.provider_identity {
                        if let Some(old) = by_provider_identity.get(pid).cloned() {
                            if old.relative_path != desc.relative_path
                                && adapter
                                    .stat_entry(&ProviderEntryRef(old.relative_path.clone()))
                                    .await
                                    .is_err()
                            {
                                Some(old)
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    } else {
                        None
                    };

                    if let Some(old_record) = renamed_from {
                        by_rel_path.remove(&old_record.relative_path);
                        if let Some(ref pid) = old_record.provider_identity {
                            by_provider_identity.remove(pid);
                        }
                        renamed_detected += 1;

                        let mut moved_record = old_record.clone();
                        moved_record.provider_ref = desc.entry_ref.0.clone();
                        moved_record.relative_path = desc.relative_path.clone();
                        moved_record.file_name = desc.file_name.clone();
                        moved_record.byte_len = desc.byte_len;
                        moved_record.change_indicator = desc.change_indicator.clone();
                        moved_record.last_observed_generation = generation;
                        moved_record.availability_state = AvailabilityState::Available;
                        moved_record.updated_at = Utc::now();

                        self.store
                            .upsert_indexed_file_with_journal(
                                &moved_record,
                                ObservationEventType::PathChanged,
                                Some(&old_record.relative_path),
                                generation,
                                None,
                            )
                            .await?;

                        let content_possibly_changed = old_record.byte_len != desc.byte_len;
                        if options.capture_enabled
                            && (options.rename_policy != RenameHandlingPolicy::ProvenanceEventOnly
                                || content_possibly_changed)
                        {
                            match self
                                .capture_entry(
                                    collection_id,
                                    &moved_record,
                                    &desc,
                                    adapter,
                                    generation,
                                    options.max_spool_bytes,
                                    options.direct_stream_no_spool,
                                    cancel,
                                )
                                .await
                            {
                                Ok(ver) => {
                                    let _ = self
                                        .store
                                        .retire_unspooled_pending_deliveries_for_file(
                                            &moved_record.file_id,
                                            Some(&ver.version_id),
                                            "Superseded by newer file version",
                                        )
                                        .await;
                                    versions_captured += 1;
                                }
                                Err(e) if is_transient_lock_error(&e) => {
                                    deferred_retry_paths.push(rel.clone());
                                }
                                Err(_) => {
                                    captures_missed += 1;
                                }
                            }
                        }
                        by_rel_path.insert(moved_record.relative_path.clone(), moved_record);
                        continue;
                    }

                    // Brand new file discovery
                    if is_baseline_suppressed(&desc) {
                        continue;
                    }
                    let new_file = IndexedFileRecord {
                        file_id: FileId::generate(),
                        collection_id: collection_id.clone(),
                        provider_ref: desc.entry_ref.0.clone(),
                        provider_identity: desc.provider_identity.clone(),
                        relative_path: desc.relative_path.clone(),
                        file_name: desc.file_name.clone(),
                        byte_len: desc.byte_len,
                        change_indicator: desc.change_indicator.clone(),
                        metadata: Default::default(),
                        content_digest: None,
                        last_observed_generation: generation,
                        availability_state: AvailabilityState::Available,
                        updated_at: Utc::now(),
                    };
                    newly_discovered += 1;
                    self.store
                        .upsert_indexed_file_with_journal(
                            &new_file,
                            ObservationEventType::Discovered,
                            None,
                            generation,
                            None,
                        )
                        .await?;

                    if options.capture_enabled {
                        match self
                            .capture_entry(
                                collection_id,
                                &new_file,
                                &desc,
                                adapter,
                                generation,
                                options.max_spool_bytes,
                                options.direct_stream_no_spool,
                                cancel,
                            )
                            .await
                        {
                            Ok(_) => {
                                versions_captured += 1;
                            }
                            Err(e) if is_transient_lock_error(&e) => {
                                deferred_retry_paths.push(rel.clone());
                            }
                            Err(e) if e.code == ErrorCode::InsufficientSpace => {
                                if options.pause_capture_when_spool_full {
                                    captures_missed += 1;
                                } else {
                                    return Err(e);
                                }
                            }
                            Err(_) => {
                                captures_missed += 1;
                                let mut missed = new_file.clone();
                                missed.availability_state = AvailabilityState::Missed;
                                self.store
                                    .upsert_indexed_file_with_journal(
                                        &missed,
                                        ObservationEventType::CaptureMissed,
                                        None,
                                        generation,
                                        None,
                                    )
                                    .await?;
                            }
                        }
                    }
                    by_rel_path.insert(new_file.relative_path.clone(), new_file);
                }
                Err(e) if e.code == ErrorCode::UnavailableSource || e.code == ErrorCode::NotFound => {
                    // File (or directory prefix) disappeared on disk: mark matching indexed entries
                    // Disappeared and retire unspooled pending deliveries (NEVER deleting saved copies!).
                    let dir_prefix = format!("{rel}/");
                    let matching_keys: Vec<String> = by_rel_path
                        .keys()
                        .filter(|k| *k == rel || k.starts_with(&dir_prefix))
                        .cloned()
                        .collect();
                    for key in matching_keys {
                        if let Some(mut unvisited) = by_rel_path.remove(&key) {
                            if unvisited.availability_state != AvailabilityState::Disappeared {
                                disappeared_detected += 1;
                                unvisited.availability_state = AvailabilityState::Disappeared;
                                unvisited.last_observed_generation = generation;
                                unvisited.updated_at = Utc::now();
                                self.store
                                    .upsert_indexed_file_with_journal(
                                        &unvisited,
                                        ObservationEventType::Disappeared,
                                        None,
                                        generation,
                                        None,
                                    )
                                    .await?;
                                let retired = self
                                    .store
                                    .retire_unspooled_pending_deliveries_for_file(
                                        &unvisited.file_id,
                                        None,
                                        "Source file disappeared before transfer",
                                    )
                                    .await?;
                                for (cid, rpath) in retired {
                                    missing_by_contract.entry(cid).or_default().push(rpath);
                                }
                            }
                        }
                    }
                }
                Err(e) if is_transient_lock_error(&e) => {
                    deferred_retry_paths.push(rel.clone());
                }
                Err(_) => {
                    // Symlink / directory / special file rejected by stat_entry -> safely ignore.
                }
            }
        }

        for (cid, paths) in missing_by_contract {
            let _ = self
                .store
                .record_source_files_missing_warning(&cid, &paths)
                .await;
        }

        let final_outcome = if cancel.is_cancelled() {
            ScanOutcome::Cancelled
        } else {
            ScanOutcome::Complete
        };
        let completed_at = Utc::now();
        self.store
            .record_scan_run(
                &scan_run_id,
                collection_id,
                generation,
                final_outcome,
                entries_examined,
                0,
                0,
                Some("targeted_watcher_scan"),
                started_at,
                completed_at,
            )
            .await?;

        Ok(TargetedScanResult {
            summary: ScanSummary {
                scan_run_id,
                collection_id: collection_id.clone(),
                generation,
                outcome: final_outcome,
                entries_enumerated: entries_examined,
                newly_discovered,
                modified_detected,
                renamed_detected,
                disappeared_detected,
                versions_captured,
                captures_missed,
                skipped_symlinks: 0,
                skipped_special_files: 0,
            },
            escalated_to_full_scan: false,
            deferred_retry_paths,
        })
    }

    pub async fn read_spool_bytes(
        &self,
        spool_object_id: &SpoolObjectId,
    ) -> Result<Vec<u8>, CoreError> {
        let obj = self
            .store
            .get_spool_object(spool_object_id)
            .await?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::NotFound,
                    format!("Spool object {spool_object_id} not found"),
                )
            })?;
        let full_path = self.spool_root.join(&obj.spool_rel_path);
        let bytes = tokio::fs::read(&full_path).await?;
        Ok(bytes)
    }

    /// Opens a spool file for bounded streaming reads without loading large videos into RAM.
    pub async fn open_spool_file(
        &self,
        spool_object_id: &SpoolObjectId,
    ) -> Result<(tokio::fs::File, u64), CoreError> {
        let obj = self
            .store
            .get_spool_object(spool_object_id)
            .await?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::NotFound,
                    format!("Spool object {spool_object_id} not found"),
                )
            })?;
        let full_path = self.spool_root.join(&obj.spool_rel_path);
        let file = tokio::fs::File::open(&full_path).await?;
        Ok((file, obj.byte_len))
    }

    /// Evicts a spool object from SQLite and disk if no uncommitted deliveries still reference it.
    pub async fn evict_spool_object_if_unreferenced(
        &self,
        spool_object_id: &SpoolObjectId,
    ) -> bool {
        match self.store.try_evict_spool_object(spool_object_id).await {
            Ok(Some(rel_path)) => {
                let full_path = self.spool_root.join(rel_path);
                let _ = tokio::fs::remove_file(full_path).await;
                true
            }
            _ => false,
        }
    }

    /// Resolves any pending `FromActivation` baselines for active contracts bound to `collection_id`
    /// and returns per-mapping baseline maps when EVERY active contract on `collection_id` is a
    /// baselined `FromActivation` contract (allowing pre-existing unchanged files to skip hashing).
    async fn resolve_from_activation_suppression(
        &self,
        collection_id: &CollectionId,
        enum_res: &EnumerationResult,
    ) -> Result<Option<Vec<HashMap<String, (u64, Option<String>)>>>, CoreError> {
        let active_contracts = self.store.list_all_active_contracts().await?;
        let mut found_any_bound = false;
        let mut has_include_existing = false;
        let mut has_unbaselined = false;
        let mut baselines = Vec::new();

        for rev in active_contracts {
            let Ok(doc) = ContractManager::parse_stored_document(&rev) else {
                continue;
            };
            for mapping in &doc.source_mappings {
                let bound = self
                    .store
                    .get_contract_mapping_binding(&rev.contract_id, &mapping.mapping_id)
                    .await?;
                if !matches!(bound, Some((Some(ref bound_col), _)) if bound_col == collection_id) {
                    continue;
                }
                found_any_bound = true;
                if mapping.selection_start_mode != SelectionStartMode::FromActivation {
                    has_include_existing = true;
                    continue;
                }
                let mut status = self
                    .store
                    .get_activation_baseline_status(&rev.contract_id, rev.revision, &mapping.mapping_id)
                    .await?;
                if status.as_deref() == Some("pending") && enum_res.outcome == ScanOutcome::Complete
                {
                    let entries: Vec<ActivationBaselineEntry> = enum_res
                        .entries
                        .iter()
                        .map(|d| ActivationBaselineEntry {
                            relative_path: d.relative_path.clone(),
                            byte_len: d.byte_len,
                            change_indicator: d.change_indicator.clone(),
                        })
                        .collect();
                    self.store
                        .save_activation_baseline(
                            &rev.contract_id,
                            rev.revision,
                            &mapping.mapping_id,
                            &entries,
                        )
                        .await?;
                    status = Some("captured".to_string());
                }
                if status.as_deref() == Some("captured") {
                    let entries = self
                        .store
                        .list_activation_baseline_entries(
                            &rev.contract_id,
                            rev.revision,
                            &mapping.mapping_id,
                        )
                        .await?;
                    baselines.push(entries);
                } else {
                    has_unbaselined = true;
                }
            }
        }

        if found_any_bound && !has_include_existing && !has_unbaselined && !baselines.is_empty() {
            Ok(Some(baselines))
        } else {
            Ok(None)
        }
    }

    /// Runs an enumeration, reconciles against the local index, records observation journal events,
    /// and optionally captures eligible versions into the local spool (Sections 7 & 8).
    pub async fn run_scan_and_capture(
        &self,
        collection_id: &CollectionId,
        adapter: &dyn SourceAdapter,
        options: &ScanAndCaptureOptions,
        cancel: &CancellationFlag,
    ) -> Result<ScanSummary, CoreError> {
        let started_at = Utc::now();
        let generation = self.store.next_scan_generation(collection_id).await?;
        let scan_run_id = ScanRunId::generate();

        let cached_enum = if options.reuse_cached_enumeration {
            let guard = self.enumeration_cache.read().await;
            guard.get(collection_id).and_then(|(ts, res)| {
                if ts.elapsed() <= ENUMERATION_CACHE_TTL {
                    Some(res.clone())
                } else {
                    None
                }
            })
        } else {
            None
        };
        let enum_res = match cached_enum {
            Some(res) => res,
            None => adapter.enumerate(cancel).await?,
        };

        let suppression_baselines = self
            .resolve_from_activation_suppression(collection_id, &enum_res)
            .await?;
        let is_baseline_suppressed = |desc: &SourceEntryDescriptor| -> bool {
            let Some(ref baselines) = suppression_baselines else {
                return false;
            };
            baselines.iter().all(|b| {
                b.get(&desc.relative_path)
                    .is_some_and(|(len, ci)| *len == desc.byte_len && *ci == desc.change_indicator)
            })
        };

        let existing_files = self.store.list_indexed_files(collection_id).await?;
        let mut by_rel_path: BTreeMap<String, IndexedFileRecord> = existing_files
            .iter()
            .cloned()
            .map(|f| (f.relative_path.clone(), f))
            .collect();
        let mut by_provider_identity: BTreeMap<String, IndexedFileRecord> = existing_files
            .iter()
            .filter_map(|f| {
                f.provider_identity
                    .as_ref()
                    .map(|id| (id.clone(), f.clone()))
            })
            .collect();

        let mut seen_file_ids = BTreeSet::new();
        let mut baseline_indexed_batch: Vec<IndexedFileRecord> = Vec::new();
        let mut newly_discovered = 0u64;
        let mut modified_detected = 0u64;
        let mut renamed_detected = 0u64;
        let mut disappeared_detected = 0u64;
        let mut versions_captured = 0u64;
        let mut bytes_captured_in_batch = 0u64;
        let mut captures_missed = 0u64;
        let mut paused_for_batch_limit = false;

        for desc in &enum_res.entries {
            if cancel.is_cancelled() {
                break;
            }
            if versions_captured > 0 {
                let hit_count = options
                    .max_capture_entries
                    .is_some_and(|max| versions_captured >= max);
                let hit_bytes = options
                    .max_capture_bytes
                    .is_some_and(|max| bytes_captured_in_batch >= max);
                if hit_count || hit_bytes {
                    paused_for_batch_limit = true;
                    break;
                }
            }

            if let Some(existing) = by_rel_path.remove(&desc.relative_path) {
                seen_file_ids.insert(existing.file_id.clone());
                let suppressed = is_baseline_suppressed(desc);
                let needs_initial_capture =
                    options.capture_enabled && existing.content_digest.is_none() && !suppressed;
                let heuristic_changed = existing.byte_len != desc.byte_len
                    || existing.change_indicator != desc.change_indicator
                    || existing.availability_state != AvailabilityState::Available
                    || needs_initial_capture;

                if heuristic_changed || options.force_content_verification {
                    let prev_digest = existing.content_digest.clone();
                    let updated_file = IndexedFileRecord {
                        file_id: existing.file_id.clone(),
                        collection_id: collection_id.clone(),
                        provider_ref: desc.entry_ref.0.clone(),
                        provider_identity: desc.provider_identity.clone(),
                        relative_path: desc.relative_path.clone(),
                        file_name: desc.file_name.clone(),
                        byte_len: desc.byte_len,
                        change_indicator: desc.change_indicator.clone(),
                        metadata: existing.metadata.clone(),
                        content_digest: existing.content_digest.clone(),
                        last_observed_generation: generation,
                        availability_state: AvailabilityState::Available,
                        updated_at: Utc::now(),
                    };

                    if options.capture_enabled {
                        match self
                            .capture_entry(
                                collection_id,
                                &updated_file,
                                desc,
                                adapter,
                                generation,
                                options.max_spool_bytes,
                                options.direct_stream_no_spool,
                                cancel,
                            )
                            .await
                        {
                            Ok(ver) => {
                                let _ = self
                                    .store
                                    .retire_unspooled_pending_deliveries_for_file(
                                        &updated_file.file_id,
                                        Some(&ver.version_id),
                                        "Superseded by newer file version",
                                    )
                                    .await;
                                let content_changed = prev_digest.as_ref() != Some(&ver.content_digest);
                                if content_changed || prev_digest.is_none() {
                                    modified_detected += 1;
                                    versions_captured += 1;
                                    bytes_captured_in_batch = bytes_captured_in_batch.saturating_add(ver.byte_len);
                                } else if !options.force_content_verification {
                                    // Metadata-only modification creates a new logical version reusing content (Section 8)
                                    modified_detected += 1;
                                    versions_captured += 1;
                                    bytes_captured_in_batch = bytes_captured_in_batch.saturating_add(ver.byte_len);
                                }
                            }
                            Err(e) if e.code == ErrorCode::InsufficientSpace => {
                                if options.pause_capture_when_spool_full {
                                    let current_spool = self.store.total_spool_bytes().await.unwrap_or(0);
                                    if versions_captured > 0 || current_spool > 0 {
                                        paused_for_batch_limit = true;
                                        break;
                                    }
                                    // Single file exceeds entire spool budget; skip it so smaller files can still sync
                                    captures_missed += 1;
                                    continue;
                                }
                                return Err(e);
                            }
                            Err(_) => {
                                // Pending observation became unreadable before capture: record as missed (Section 8)
                                captures_missed += 1;
                                let mut missed = updated_file.clone();
                                missed.availability_state = AvailabilityState::Missed;
                                self.store
                                    .upsert_indexed_file_with_journal(
                                        &missed,
                                        ObservationEventType::CaptureMissed,
                                        None,
                                        generation,
                                        None,
                                    )
                                    .await?;
                            }
                        }
                    } else {
                        modified_detected += 1;
                        self.store
                            .upsert_indexed_file_with_journal(
                                &updated_file,
                                ObservationEventType::Modified,
                                None,
                                generation,
                                None,
                            )
                            .await?;
                    }
                } else {
                    // Heuristic unchanged and already available — skip redundant per-file fsync
                    // so multi-thousand-file folders resume in milliseconds.
                }
                continue;
            }

            // Check if this is a rename/move of an existing file via provider_identity
            let renamed_from = desc
                .provider_identity
                .as_ref()
                .and_then(|pid| by_provider_identity.remove(pid))
                .filter(|old| !seen_file_ids.contains(&old.file_id));

            if let Some(old_record) = renamed_from {
                by_rel_path.remove(&old_record.relative_path);
                seen_file_ids.insert(old_record.file_id.clone());
                renamed_detected += 1;

                let mut moved_record = old_record.clone();
                moved_record.provider_ref = desc.entry_ref.0.clone();
                moved_record.relative_path = desc.relative_path.clone();
                moved_record.file_name = desc.file_name.clone();
                moved_record.byte_len = desc.byte_len;
                moved_record.change_indicator = desc.change_indicator.clone();
                moved_record.last_observed_generation = generation;
                moved_record.availability_state = AvailabilityState::Available;
                moved_record.updated_at = Utc::now();

                self.store
                    .upsert_indexed_file_with_journal(
                        &moved_record,
                        ObservationEventType::PathChanged,
                        Some(&old_record.relative_path),
                        generation,
                        None,
                    )
                    .await?;

                let content_possibly_changed = old_record.byte_len != desc.byte_len;
                if options.capture_enabled
                    && (options.rename_policy != RenameHandlingPolicy::ProvenanceEventOnly
                        || content_possibly_changed)
                {
                    match self
                        .capture_entry(
                            collection_id,
                            &moved_record,
                            desc,
                            adapter,
                            generation,
                            options.max_spool_bytes,
                            options.direct_stream_no_spool,
                            cancel,
                        )
                        .await
                    {
                        Ok(ver) => {
                            let _ = self
                                .store
                                .retire_unspooled_pending_deliveries_for_file(
                                    &moved_record.file_id,
                                    Some(&ver.version_id),
                                    "Superseded by newer file version",
                                )
                                .await;
                            versions_captured += 1;
                            bytes_captured_in_batch = bytes_captured_in_batch.saturating_add(ver.byte_len);
                        }
                        Err(e) if e.code == ErrorCode::InsufficientSpace => {
                            if options.pause_capture_when_spool_full {
                                let current_spool = self.store.total_spool_bytes().await.unwrap_or(0);
                                if versions_captured > 0 || current_spool > 0 {
                                    paused_for_batch_limit = true;
                                    break;
                                }
                                captures_missed += 1;
                                continue;
                            }
                            return Err(e);
                        }
                        Err(_) => {
                            captures_missed += 1;
                            moved_record.availability_state = AvailabilityState::Missed;
                            self.store
                                .upsert_indexed_file_with_journal(
                                    &moved_record,
                                    ObservationEventType::CaptureMissed,
                                    None,
                                    generation,
                                    None,
                                )
                                .await?;
                        }
                    }
                }
                continue;
            }

            // Brand new file discovery
            let file_id = FileId::generate();
            seen_file_ids.insert(file_id.clone());
            let new_file = IndexedFileRecord {
                file_id,
                collection_id: collection_id.clone(),
                provider_ref: desc.entry_ref.0.clone(),
                provider_identity: desc.provider_identity.clone(),
                relative_path: desc.relative_path.clone(),
                file_name: desc.file_name.clone(),
                byte_len: desc.byte_len,
                change_indicator: desc.change_indicator.clone(),
                metadata: Default::default(),
                content_digest: None,
                last_observed_generation: generation,
                availability_state: AvailabilityState::Available,
                updated_at: Utc::now(),
            };

            if is_baseline_suppressed(desc) {
                baseline_indexed_batch.push(new_file);
                continue;
            }

            newly_discovered += 1;
            self.store
                .upsert_indexed_file_with_journal(
                    &new_file,
                    ObservationEventType::Discovered,
                    None,
                    generation,
                    None,
                )
                .await?;

            if options.capture_enabled {
                match self
                    .capture_entry(
                        collection_id,
                        &new_file,
                        desc,
                        adapter,
                        generation,
                        options.max_spool_bytes,
                        options.direct_stream_no_spool,
                        cancel,
                    )
                    .await
                {
                    Ok(ver) => {
                        versions_captured += 1;
                        bytes_captured_in_batch = bytes_captured_in_batch.saturating_add(ver.byte_len);
                    }
                    Err(e) if e.code == ErrorCode::InsufficientSpace => {
                        if options.pause_capture_when_spool_full {
                            let current_spool = self.store.total_spool_bytes().await.unwrap_or(0);
                            if versions_captured > 0 || current_spool > 0 {
                                paused_for_batch_limit = true;
                                break;
                            }
                            captures_missed += 1;
                            continue;
                        }
                        return Err(e);
                    }
                    Err(_) => {
                        captures_missed += 1;
                        let mut missed = new_file.clone();
                        missed.availability_state = AvailabilityState::Missed;
                        self.store
                            .upsert_indexed_file_with_journal(
                                &missed,
                                ObservationEventType::CaptureMissed,
                                None,
                                generation,
                                None,
                            )
                            .await?;
                    }
                }
            }
        }

        if !baseline_indexed_batch.is_empty() {
            self.store
                .upsert_indexed_files_baseline_batch(&baseline_indexed_batch, generation)
                .await?;
        }

        // Section 7: "A partial scan MUST NOT mark unvisited entries as confirmed absent."
        // Only mark unvisited entries as Disappeared when outcome == ScanOutcome::Complete and not paused mid-batch!
        if enum_res.outcome == ScanOutcome::Complete && !cancel.is_cancelled() && !paused_for_batch_limit {
            let mut missing_by_contract: BTreeMap<ContractId, Vec<String>> = BTreeMap::new();
            for (_, mut unvisited) in by_rel_path {
                if !seen_file_ids.contains(&unvisited.file_id)
                    && unvisited.availability_state != AvailabilityState::Disappeared
                {
                    disappeared_detected += 1;
                    unvisited.availability_state = AvailabilityState::Disappeared;
                    unvisited.last_observed_generation = generation;
                    unvisited.updated_at = Utc::now();
                    self.store
                        .upsert_indexed_file_with_journal(
                            &unvisited,
                            ObservationEventType::Disappeared,
                            None,
                            generation,
                            None,
                        )
                        .await?;
                    let retired = self
                        .store
                        .retire_unspooled_pending_deliveries_for_file(
                            &unvisited.file_id,
                            None,
                            "Source file disappeared before transfer",
                        )
                        .await?;
                    if !retired.is_empty() {
                        for (cid, rel) in retired {
                            missing_by_contract.entry(cid).or_default().push(rel);
                        }
                    } else if let Some((col_id, rel, seq_no, byte_len)) = self
                        .store
                        .latest_unplanned_unspooled_version_for_file(&unvisited.file_id)
                        .await?
                    {
                        for rev in self.store.list_all_active_contracts().await? {
                            let Ok(doc) = ContractManager::parse_stored_document(&rev) else {
                                continue;
                            };
                            for mapping in &doc.source_mappings {
                                let bound = self
                                    .store
                                    .get_contract_mapping_binding(
                                        &rev.contract_id,
                                        &mapping.mapping_id,
                                    )
                                    .await?;
                                if !matches!(
                                    bound,
                                    Some((Some(ref bound_col), _)) if *bound_col == col_id
                                ) {
                                    continue;
                                }
                                if mapping.selection_start_mode
                                    == SelectionStartMode::FromActivation
                                    && seq_no <= rev.activated_at_seq_no
                                {
                                    continue;
                                }
                                if mapping.matches_file(&rel, byte_len) {
                                    missing_by_contract
                                        .entry(rev.contract_id.clone())
                                        .or_default()
                                        .push(rel.clone());
                                }
                            }
                        }
                    }
                }
            }
            for (cid, paths) in missing_by_contract {
                let _ = self
                    .store
                    .record_source_files_missing_warning(&cid, &paths)
                    .await;
            }
        }

        let final_outcome = if cancel.is_cancelled() {
            self.enumeration_cache.write().await.remove(collection_id);
            ScanOutcome::Cancelled
        } else if paused_for_batch_limit {
            self.enumeration_cache
                .write()
                .await
                .insert(collection_id.clone(), (Instant::now(), enum_res.clone()));
            ScanOutcome::Partial
        } else {
            self.enumeration_cache.write().await.remove(collection_id);
            enum_res.outcome
        };

        let completed_at = Utc::now();
        self.store
            .record_scan_run(
                &scan_run_id,
                collection_id,
                generation,
                final_outcome,
                enum_res.entries.len() as u64,
                enum_res.skipped_symlinks,
                enum_res.skipped_special_files,
                enum_res.diagnostic_message.as_deref(),
                started_at,
                completed_at,
            )
            .await?;

        Ok(ScanSummary {
            scan_run_id,
            collection_id: collection_id.clone(),
            generation,
            outcome: final_outcome,
            entries_enumerated: enum_res.entries.len() as u64,
            newly_discovered,
            modified_detected,
            renamed_detected,
            disappeared_detected,
            versions_captured,
            captures_missed,
            skipped_symlinks: enum_res.skipped_symlinks,
            skipped_special_files: enum_res.skipped_special_files,
        })
    }

    /// Streams a source entry while hashing and extracting metadata, optionally duplicating into
    /// the local spool or recording a zero-copy direct-stream version (`direct_stream_no_spool`).
    #[allow(clippy::too_many_arguments)]
    async fn capture_entry(
        &self,
        collection_id: &CollectionId,
        file_record: &IndexedFileRecord,
        initial_desc: &SourceEntryDescriptor,
        adapter: &dyn SourceAdapter,
        generation: u64,
        max_spool_bytes: u64,
        direct_stream_no_spool: bool,
        cancel: &CancellationFlag,
    ) -> Result<CapturedVersionRecord, CoreError> {
        cancel.check()?;
        if !direct_stream_no_spool {
            let current_spool = self.store.total_spool_bytes().await?;
            if current_spool.saturating_add(initial_desc.byte_len) > max_spool_bytes {
                return Err(CoreError::new(
                    ErrorCode::InsufficientSpace,
                    format!(
                        "Spool quota exhausted: current={current_spool} bytes, needed={}, quota={max_spool_bytes}",
                        initial_desc.byte_len
                    ),
                ));
            }
            tokio::fs::create_dir_all(&self.spool_root).await?;
        }

        let entry_ref = ProviderEntryRef(file_record.provider_ref.clone());
        let pre_stat = adapter.stat_entry(&entry_ref).await?;

        let (spool_object_id, spool_rel_path, spool_full_path, mut spool_file) =
            if direct_stream_no_spool {
                (None, None, None, None)
            } else {
                let id = SpoolObjectId::generate();
                let rel = format!("{}.spool", id.as_str());
                let full = self.spool_root.join(&rel);
                let f = tokio::fs::File::create(&full).await?;
                (Some(id), Some(rel), Some(full), Some(f))
            };

        let mut reader = adapter.open_read_stream(&entry_ref, 0).await?;
        let mut hasher = StreamingHasher::new();
        let mut header_buf = Vec::with_capacity(MAX_METADATA_INSPECTION_BYTES.min(65536));
        let mut chunk = vec![0u8; 256 * 1024];

        loop {
            if cancel.is_cancelled() {
                if let Some(ref p) = spool_full_path {
                    let _ = tokio::fs::remove_file(p).await;
                }
                return Err(CoreError::new(
                    ErrorCode::Cancelled,
                    "Capture cancelled while reading source entry",
                ));
            }
            let n = match reader.read(&mut chunk).await {
                Ok(n) => n,
                Err(e) => {
                    if let Some(ref p) = spool_full_path {
                        let _ = tokio::fs::remove_file(p).await;
                    }
                    return Err(CoreError::from(e));
                }
            };
            if n == 0 {
                break;
            }
            hasher.update(&chunk[..n]);
            if header_buf.len() < MAX_METADATA_INSPECTION_BYTES {
                let take = (MAX_METADATA_INSPECTION_BYTES - header_buf.len()).min(n);
                header_buf.extend_from_slice(&chunk[..take]);
            }
            if let Some(ref mut sf) = spool_file {
                if let Err(e) = sf.write_all(&chunk[..n]).await {
                    if let Some(ref p) = spool_full_path {
                        let _ = tokio::fs::remove_file(p).await;
                    }
                    return Err(CoreError::from(e));
                }
            }
        }
        if let Some(ref mut sf) = spool_file {
            sf.flush().await?;
            sf.sync_all().await?;
        }

        // Validate post-read change indicators to detect concurrent file mutation during read (Section 8).
        let post_stat = match adapter.stat_entry(&entry_ref).await {
            Ok(s) => s,
            Err(e) => {
                if let Some(ref p) = spool_full_path {
                    let _ = tokio::fs::remove_file(p).await;
                }
                return Err(e);
            }
        };

        let (content_digest, bytes_hashed) = hasher.finalize();
        if bytes_hashed != pre_stat.byte_len
            || pre_stat.byte_len != post_stat.byte_len
            || pre_stat.change_indicator != post_stat.change_indicator
        {
            if let Some(ref p) = spool_full_path {
                let _ = tokio::fs::remove_file(p).await;
            }
            return Err(CoreError::new(
                ErrorCode::SourceChanged,
                "Source file changed while reading; capture aborted",
            ));
        }

        let extracted_metadata = extract_metadata_bounded(&post_stat, &header_buf, cancel)?;
        let coherent_read_verified = adapter.capabilities().reliable_change_detection;
        let now = Utc::now();

        let version_id = VersionId::generate();
        let mut version_rec = CapturedVersionRecord {
            version_id,
            collection_id: collection_id.clone(),
            file_id: file_record.file_id.clone(),
            relative_path: file_record.relative_path.clone(),
            byte_len: bytes_hashed,
            content_digest: content_digest.clone(),
            metadata: extracted_metadata,
            spool_object_id: spool_object_id.clone(),
            journal_seq_no: 0,
            coherent_read_verified,
            captured_at: now,
            source_change_indicator: post_stat.change_indicator.clone(),
        };

        let seq_no = if let (Some(id), Some(rel)) = (spool_object_id, spool_rel_path) {
            let spool_rec = SpoolObjectRecord {
                spool_object_id: id,
                content_digest,
                byte_len: bytes_hashed,
                spool_rel_path: rel,
                created_at: now,
            };
            self.store
                .insert_captured_version_and_spool(&spool_rec, &version_rec, generation)
                .await?
        } else {
            self.store
                .insert_captured_version_without_spool(&version_rec, generation)
                .await?
        };
        version_rec.journal_seq_no = seq_no;
        Ok(version_rec)
    }
}

fn is_transient_lock_error(err: &CoreError) -> bool {
    if matches!(
        err.code,
        ErrorCode::SourceChanged
            | ErrorCode::MissingPermission
            | ErrorCode::UnavailableSource
            | ErrorCode::InternalFailure
    ) {
        let lower = err.message.to_lowercase();
        return err.code == ErrorCode::SourceChanged
            || lower.contains("sharing violation")
            || lower.contains("used by another process")
            || lower.contains("os error 32")
            || lower.contains("os error 33")
            || lower.contains("permission denied")
            || lower.contains("text file busy");
    }
    false
}
