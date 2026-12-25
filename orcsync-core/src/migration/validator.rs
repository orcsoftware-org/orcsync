use super::types::ContractMigrationStatusSummary;
use super::{
    build_v2_recovery_record, digest_suffixed_variant, non_empty, MigrationEngine,
    MAX_FALLBACK_SCAN_ENTRIES_PER_ROOT,
};
use crate::contracts::ContractManager;
use crate::domain::{
    ContentDigest, ContractId, CoreError, ErrorCode, MappingId, MigrationItemClassification,
    MigrationItemState, MigrationJobId, MigrationJobStatus, TargetNamingPolicy,
};
use crate::persistence::{MigrationItemRecord, MigrationJobRecord};
use crate::platform::{
    stream_verify_file_digest, LocalFilesystemTargetAdapter, TargetAdapter,
    RESERVED_INTERNAL_NAMESPACE,
};
use crate::routing::{
    allocate_collision_safe_path, evaluate_routing, paths_equivalent_under_policy, RoutingContext,
    RoutingDecision, RoutingInput, RoutingRule,
};
use chrono::Utc;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct MigrationCollisionIndex {
    by_lower: HashMap<String, Vec<(String, ContentDigest)>>,
}

impl MigrationCollisionIndex {
    fn from_entries(entries: Vec<(String, ContentDigest)>) -> Self {
        let mut by_lower: HashMap<String, Vec<(String, ContentDigest)>> =
            HashMap::with_capacity(entries.len());
        for (path, digest) in entries {
            by_lower
                .entry(path.to_lowercase())
                .or_default()
                .push((path, digest));
        }
        Self { by_lower }
    }

    fn has_conflict(
        &self,
        candidate_path: &str,
        entry_digest: &ContentDigest,
        policy: &TargetNamingPolicy,
    ) -> bool {
        let key = candidate_path.to_lowercase();
        let Some(entries) = self.by_lower.get(&key) else {
            return false;
        };
        entries.iter().any(|(existing_path, existing_digest)| {
            paths_equivalent_under_policy(existing_path, candidate_path, policy)
                && existing_digest != entry_digest
        })
    }

    fn record_planned(&mut self, path: String, digest: ContentDigest) {
        self.by_lower
            .entry(path.to_lowercase())
            .or_default()
            .push((path, digest));
    }
}

// -----------------------------------------------------------------------------
// Bounded Fallback File Index for Tier-2 Discovery
// -----------------------------------------------------------------------------

struct RootFallbackIndex {
    /// Indexed by byte_len -> list of relative paths inside this root.
    by_len: HashMap<u64, Vec<String>>,
}

impl RootFallbackIndex {
    async fn scan(root: &Path) -> Self {
        let mut by_len: HashMap<u64, Vec<String>> = HashMap::new();
        if !root.is_dir() {
            return Self { by_len };
        }
        let mut stack: Vec<(PathBuf, String)> = vec![(root.to_path_buf(), String::new())];
        let mut visited = 0usize;

        while let Some((dir, prefix)) = stack.pop() {
            if visited >= MAX_FALLBACK_SCAN_ENTRIES_PER_ROOT {
                break;
            }
            let Ok(mut rd) = tokio::fs::read_dir(&dir).await else {
                continue;
            };
            while let Ok(Some(ent)) = rd.next_entry().await {
                if visited >= MAX_FALLBACK_SCAN_ENTRIES_PER_ROOT {
                    break;
                }
                visited += 1;
                let name = ent.file_name().to_string_lossy().to_string();
                if name == RESERVED_INTERNAL_NAMESPACE {
                    continue;
                }
                let path = ent.path();
                let Ok(meta) = tokio::fs::symlink_metadata(&path).await else {
                    continue;
                };
                let ft = meta.file_type();
                if ft.is_symlink() {
                    continue;
                }
                let rel = if prefix.is_empty() {
                    name
                } else {
                    format!("{prefix}/{name}")
                };
                if ft.is_dir() {
                    stack.push((path, rel));
                } else if ft.is_file() {
                    by_len.entry(meta.len()).or_default().push(rel);
                }
            }
        }
        for paths in by_len.values_mut() {
            paths.sort();
        }
        Self { by_len }
    }
}

// -----------------------------------------------------------------------------

impl MigrationEngine {
    /// Records a storage policy change into `contract_storage_policy_history` if the effective
    /// `(concrete_destination_root, routing_rule, effective_peer_name)` changed. Returns `(policy_seq, changed)`.
    pub async fn record_policy_change(
        &self,
        contract_id: &ContractId,
        mapping_id: &MappingId,
        raw_destination_root: Option<&str>,
        preset_id: Option<&str>,
        routing_rule: &RoutingRule,
    ) -> Result<(i64, bool), CoreError> {
        let concrete_root = self.resolve_concrete_root_str(raw_destination_root);
        let effective_peer_name = if let Some(stored) = self
            .store
            .get_latest_contract_revision(contract_id)
            .await?
        {
            self.store
                .get_trusted_peer(&stored.source_device_id)
                .await?
                .map(|p| p.effective_display_name().to_string())
        } else {
            None
        };
        self.store
            .record_storage_policy_history_with_peer_if_changed(
                contract_id,
                mapping_id,
                &concrete_root,
                preset_id,
                routing_rule,
                effective_peer_name.as_deref(),
            )
            .await
    }

    /// Permanently acknowledges locally missing saved files for `contract_id` (ADR-0006 D2).
    pub async fn acknowledge_missing_entries(
        &self,
        contract_id: &ContractId,
        archive_entry_ids: Option<&[crate::domain::ArchiveEntryId]>,
    ) -> Result<(u64, ContractMigrationStatusSummary), CoreError> {
        let (acked, updated_job) = self
            .store
            .acknowledge_missing_entries_atomically(contract_id, archive_entry_ids)
            .await?;
        let summary = match updated_job {
            Some(job) => ContractMigrationStatusSummary::from_job(&job),
            None => self.get_contract_status(contract_id).await?,
        };
        Ok((acked, summary))
    }

    /// Returns the current migration status summary for `contract_id`.
    pub async fn get_contract_status(
        &self,
        contract_id: &ContractId,
    ) -> Result<ContractMigrationStatusSummary, CoreError> {
        if let Some(job) = self
            .store
            .get_latest_migration_job_for_contract(contract_id)
            .await?
        {
            return Ok(ContractMigrationStatusSummary::from_job(&job));
        }
        Ok(ContractMigrationStatusSummary::in_sync(
            contract_id.clone(),
            None,
        ))
    }

    pub async fn list_all_contract_statuses(
        &self,
    ) -> Result<Vec<ContractMigrationStatusSummary>, CoreError> {
        let jobs = self.store.list_latest_migration_jobs_by_contract().await?;
        Ok(jobs
            .iter()
            .map(ContractMigrationStatusSummary::from_job)
            .collect())
    }

    /// Runs two-tier validation for all committed entries of `contract_id` against the contract's
    /// active receiver-local storage policy, persisting a durable `migration_jobs` + `migration_items`
    /// plan when entries exist (ADR-0002 D2).
    pub async fn validate_contract(
        &self,
        contract_id: &ContractId,
        deep_verify: bool,
    ) -> Result<ContractMigrationStatusSummary, CoreError> {
        let stored = self
            .store
            .get_latest_contract_revision(contract_id)
            .await?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorCode::NotFound,
                    format!("Contract {contract_id} not found"),
                )
            })?;
        let doc = ContractManager::parse_stored_document(&stored)?;
        let peer_name = self
            .store
            .get_trusted_peer(&stored.source_device_id)
            .await?
            .map(|p| p.effective_display_name().to_string());
        let file_types = self.store.list_file_type_mappings().await?;
        let entries = self
            .store
            .list_active_archive_entries_for_contract(contract_id)
            .await?;

        // Resolve active policy for each mapping in this contract (seeding history if missing).
        struct ActiveMappingPolicy {
            target_root: String,
            policy_seq: i64,
            routing_rule: RoutingRule,
            naming_policy: TargetNamingPolicy,
            sync_name: Option<String>,
        }

        let mut active_policies: HashMap<MappingId, ActiveMappingPolicy> = HashMap::new();
        let mut primary_target_root = self.default_archive_root_string();
        let mut primary_policy_seq = 0i64;

        for m in &doc.source_mappings {
            let target_root = self
                .resolve_active_destination_root(contract_id, &m.mapping_id)
                .await?;
            let local_pol = self
                .store
                .get_contract_local_routing_policy(contract_id, &m.mapping_id)
                .await?;
            let terms = doc.target_terms.get(&m.mapping_id);
            let routing_rule = local_pol
                .as_ref()
                .map(|p| p.routing_rule.clone())
                .or_else(|| terms.and_then(|t| t.routing_rule.clone()))
                .unwrap_or_default();
            let preset_id = local_pol.as_ref().and_then(|p| p.preset_id.clone());
            let (policy_seq, _) = self
                .store
                .record_storage_policy_history_with_peer_if_changed(
                    contract_id,
                    &m.mapping_id,
                    &target_root,
                    preset_id.as_deref(),
                    &routing_rule,
                    peer_name.as_deref(),
                )
                .await?;
            let naming_policy = terms
                .map(|t| t.naming_policy.clone())
                .unwrap_or_default();
            if primary_policy_seq == 0 {
                primary_target_root = target_root.clone();
                primary_policy_seq = policy_seq;
            }
            active_policies.insert(
                m.mapping_id.clone(),
                ActiveMappingPolicy {
                    target_root,
                    policy_seq,
                    routing_rule,
                    naming_policy,
                    sync_name: Some(m.label.clone()),
                },
            );
        }

        // If 0 committed entries, mark any previous open jobs superseded and return clean in_sync.
        if entries.is_empty() {
            let _ = self
                .store
                .mark_open_migration_jobs_superseded(contract_id, None)
                .await?;
            let now = Utc::now();
            let job = MigrationJobRecord {
                job_id: MigrationJobId::generate(),
                contract_id: contract_id.clone(),
                target_policy_seq: primary_policy_seq,
                target_destination_root: primary_target_root,
                status: MigrationJobStatus::Completed,
                total_entries: 0,
                already_in_place_count: 0,
                movable_count: 0,
                moved_count: 0,
                missing_count: 0,
                conflict_count: 0,
                unroutable_count: 0,
                failed_count: 0,
                acknowledged_count: 0,
                bytes_total: 0,
                bytes_migrated: 0,
                current_file_name: None,
                last_error: None,
                started_at: now,
                updated_at: now,
                completed_at: Some(now),
            };
            self.store.create_migration_job_with_items(&job, &[]).await?;
            return Ok(ContractMigrationStatusSummary::from_job(&job));
        }

        // Preload collision indexes per distinct target root (excluding this contract's own relocating rows).
        let mut collision_indexes: HashMap<String, MigrationCollisionIndex> = HashMap::new();
        for pol in active_policies.values() {
            if !collision_indexes.contains_key(&pol.target_root) {
                let existing = self
                    .store
                    .list_archive_path_digests_for_root_excluding_contract(
                        &pol.target_root,
                        contract_id,
                    )
                    .await?;
                collision_indexes.insert(
                    pol.target_root.clone(),
                    MigrationCollisionIndex::from_entries(existing),
                );
            }
        }

        // Cache policy histories per mapping, lazy fallback indexes, and resolved TargetAdapters
        // so validating thousands of entries doesn't repeat SAF `/target/check` HTTP calls per file.
        let mut histories_by_mapping: HashMap<
            MappingId,
            Vec<crate::persistence::StoragePolicyHistoryRecord>,
        > = HashMap::new();
        let mut fallback_indexes: HashMap<String, RootFallbackIndex> = HashMap::new();
        let mut adapter_cache: HashMap<String, Arc<dyn TargetAdapter>> = HashMap::new();

        let job_id = MigrationJobId::generate();
        let now = Utc::now();
        let mut items: Vec<MigrationItemRecord> = Vec::with_capacity(entries.len());

        let mut already_in_place_count = 0u64;
        let mut movable_count = 0u64;
        let mut missing_count = 0u64;
        let mut conflict_count = 0u64;
        let mut unroutable_count = 0u64;
        let mut bytes_total = 0u64;

        for entry in &entries {
            let Some(pol) = active_policies.get(&entry.mapping_id) else {
                unroutable_count += 1;
                items.push(MigrationItemRecord {
                    job_id: job_id.clone(),
                    archive_entry_id: entry.archive_entry_id.clone(),
                    classification: MigrationItemClassification::Unroutable,
                    state: MigrationItemState::SkippedUnroutable,
                    source_root: non_empty(&entry.storage_root),
                    source_rel_path: non_empty(&entry.routed_relative_path),
                    target_root: primary_target_root.clone(),
                    target_rel_path: entry.routed_relative_path.clone(),
                    resolved_target_rel_path: None,
                    byte_len: entry.byte_len,
                    content_digest: entry.content_digest.clone(),
                    keep_source_copy: false,
                    error_message: Some("Mapping no longer present in active contract".to_string()),
                    updated_at: now,
                });
                continue;
            };

            let routing_decision = evaluate_routing(
                &pol.routing_rule,
                &pol.naming_policy,
                &RoutingInput {
                    source_relative_path: &entry.source_relative_path,
                    content_digest: &entry.content_digest,
                    metadata: &entry.metadata,
                    stable_entry_disambiguator: Some(entry.archive_entry_id.as_str()),
                    context: RoutingContext {
                        peer_name: peer_name.as_deref(),
                        peer_id: Some(entry.source_device_id.as_str()),
                        sync_name: pol.sync_name.as_deref(),
                        sync_id: Some(entry.contract_id.as_str()),
                    },
                    file_type_mappings: &file_types,
                },
            )?;

            let base_expected_rel = match routing_decision {
                RoutingDecision::Routed {
                    routed_relative_path,
                    ..
                } => routed_relative_path,
                RoutingDecision::Deferred { reason } | RoutingDecision::Rejected { reason } => {
                    unroutable_count += 1;
                    items.push(MigrationItemRecord {
                        job_id: job_id.clone(),
                        archive_entry_id: entry.archive_entry_id.clone(),
                        classification: MigrationItemClassification::Unroutable,
                        state: MigrationItemState::SkippedUnroutable,
                        source_root: non_empty(&entry.storage_root),
                        source_rel_path: non_empty(&entry.routed_relative_path),
                        target_root: pol.target_root.clone(),
                        target_rel_path: entry.routed_relative_path.clone(),
                        resolved_target_rel_path: None,
                        byte_len: entry.byte_len,
                        content_digest: entry.content_digest.clone(),
                        keep_source_copy: false,
                        error_message: Some(reason),
                        updated_at: now,
                    });
                    continue;
                }
            };

            let cidx = collision_indexes
                .get_mut(&pol.target_root)
                .expect("preloaded collision index");
            let expected_rel = allocate_collision_safe_path(
                &base_expected_rel,
                &entry.content_digest,
                entry.archive_entry_id.as_str(),
                &pol.naming_policy,
                |cand| cidx.has_conflict(cand, &entry.content_digest, &pol.naming_policy),
            )?;
            cidx.record_planned(expected_rel.clone(), entry.content_digest.clone());

            let target_adapter = self
                .resolve_cached_adapter(&mut adapter_cache, &pol.target_root)
                .await?;

            // Tier 1: fast check at expected target path (works for both POSIX and Android SAF)
            let mut is_in_place = false;
            let mut target_occupied_by_unrelated = false;
            let mut needs_case_only_rename = false;

            if let Some(st) = target_adapter.stat_published(&expected_rel).await? {
                if !st.is_symlink && st.is_regular_file && st.byte_len == entry.byte_len {
                    let ledger_same_root = entry.storage_root == pol.target_root;
                    let ledger_equiv_path = paths_equivalent_under_policy(
                        &entry.routed_relative_path,
                        &expected_rel,
                        &pol.naming_policy,
                    );
                    if ledger_same_root && ledger_equiv_path && entry.routed_relative_path != expected_rel {
                        // Case-only change (e.g., Photo/a.jpg -> PHOTO/a.jpg on case-insensitive FS)
                        needs_case_only_rename = true;
                    } else if ledger_same_root && ledger_equiv_path && !deep_verify {
                        is_in_place = true;
                    } else if target_adapter
                        .verify_published(&expected_rel, entry.byte_len, &entry.content_digest)
                        .await?
                    {
                        is_in_place = true;
                        // Reconcile ledger & v2 sidecar if ledger pointed elsewhere or lacked policy_seq.
                        if !ledger_same_root
                            || entry.routed_relative_path != expected_rel
                            || entry.policy_seq != Some(pol.policy_seq)
                        {
                            let rec = build_v2_recovery_record(
                                entry,
                                &pol.target_root,
                                &expected_rel,
                                entry.migrated_at,
                                entry.refreshed_at,
                            );
                            if let Ok(rec_ref) = target_adapter.write_recovery_record(&rec, true).await {
                                let _ = self
                                    .store
                                    .reconcile_in_place_entry_ledger(
                                        &entry.archive_entry_id,
                                        &pol.target_root,
                                        &expected_rel,
                                        pol.policy_seq,
                                        &rec_ref,
                                    )
                                    .await;
                            }
                        }
                    } else {
                        target_occupied_by_unrelated = true;
                    }
                } else {
                    target_occupied_by_unrelated = true;
                }
            }

            if is_in_place {
                already_in_place_count += 1;
                items.push(MigrationItemRecord {
                    job_id: job_id.clone(),
                    archive_entry_id: entry.archive_entry_id.clone(),
                    classification: MigrationItemClassification::AlreadyInPlace,
                    state: MigrationItemState::Completed,
                    source_root: Some(pol.target_root.clone()),
                    source_rel_path: Some(expected_rel.clone()),
                    target_root: pol.target_root.clone(),
                    target_rel_path: expected_rel.clone(),
                    resolved_target_rel_path: Some(expected_rel),
                    byte_len: entry.byte_len,
                    content_digest: entry.content_digest.clone(),
                    keep_source_copy: false,
                    error_message: None,
                    updated_at: now,
                });
                continue;
            }

            // Tier 2: locate verified source copy across ledger -> policy history -> bounded fallback
            let history = if let Some(h) = histories_by_mapping.get(&entry.mapping_id) {
                h
            } else {
                let loaded = self
                    .store
                    .list_storage_policy_history(contract_id, &entry.mapping_id)
                    .await?;
                histories_by_mapping.insert(entry.mapping_id.clone(), loaded);
                histories_by_mapping
                    .get(&entry.mapping_id)
                    .expect("inserted")
            };

            let mut candidates: Vec<(String, String)> = Vec::new();
            let mut seen_candidates: BTreeSet<(String, String)> = BTreeSet::new();
            let mut push_candidate = |root: String, rel: String| {
                if !root.is_empty() && !rel.is_empty() && seen_candidates.insert((root.clone(), rel.clone())) {
                    candidates.push((root, rel));
                }
            };

            // 1. Ledger location
            if !entry.storage_root.is_empty() && !entry.routed_relative_path.is_empty() {
                push_candidate(entry.storage_root.clone(), entry.routed_relative_path.clone());
            } else if !entry.routed_relative_path.is_empty() {
                push_candidate(
                    self.default_archive_root_string(),
                    entry.routed_relative_path.clone(),
                );
            }

            // 2. Historical policy locations (reverse chronological)
            let mut historical_roots: BTreeSet<String> = BTreeSet::new();
            if !entry.storage_root.is_empty() {
                historical_roots.insert(entry.storage_root.clone());
            }
            for h in history {
                historical_roots.insert(h.destination_root.clone());
                if let Ok(RoutingDecision::Routed {
                    routed_relative_path: h_rel,
                    ..
                }) = evaluate_routing(
                    &h.routing_rule,
                    &pol.naming_policy,
                    &RoutingInput {
                        source_relative_path: &entry.source_relative_path,
                        content_digest: &entry.content_digest,
                        metadata: &entry.metadata,
                        stable_entry_disambiguator: Some(entry.archive_entry_id.as_str()),
                        context: RoutingContext {
                            peer_name: h
                                .effective_peer_name
                                .as_deref()
                                .or(peer_name.as_deref()),
                            peer_id: Some(entry.source_device_id.as_str()),
                            sync_name: pol.sync_name.as_deref(),
                            sync_id: Some(entry.contract_id.as_str()),
                        },
                        file_type_mappings: &file_types,
                    },
                ) {
                    push_candidate(h.destination_root.clone(), h_rel.clone());
                    // Also check collision-suffixed historical variant (`stem__<digest8>.ext`)
                    if let Some(suffixed) = digest_suffixed_variant(&h_rel, &entry.content_digest) {
                        push_candidate(h.destination_root.clone(), suffixed);
                    }
                }
            }

            let mut found_source: Option<(String, String)> = None;
            for (cand_root, cand_rel) in &candidates {
                if let Ok(cand_adapter) = self
                    .resolve_cached_adapter(&mut adapter_cache, cand_root)
                    .await
                {
                    if cand_adapter
                        .verify_published(cand_rel, entry.byte_len, &entry.content_digest)
                        .await
                        .unwrap_or(false)
                    {
                        found_source = Some((cand_root.clone(), cand_rel.clone()));
                        break;
                    }
                }
            }

            // 3. Bounded fallback scan across distinct POSIX historical roots when 1 & 2 miss
            if found_source.is_none() {
                let target_filename = entry
                    .source_relative_path
                    .rsplit('/')
                    .next()
                    .unwrap_or(&entry.source_relative_path);
                for h_root in &historical_roots {
                    if h_root.starts_with("content://") {
                        continue;
                    }
                    if !fallback_indexes.contains_key(h_root) {
                        let idx = RootFallbackIndex::scan(Path::new(h_root)).await;
                        fallback_indexes.insert(h_root.clone(), idx);
                    }
                    if let Some(idx) = fallback_indexes.get(h_root) {
                        if let Some(matching_len_paths) = idx.by_len.get(&entry.byte_len) {
                            // Prioritize matching filename first, then any matching-size file in the root.
                            let mut prioritized: Vec<&String> = Vec::new();
                            let mut others: Vec<&String> = Vec::new();
                            for p in matching_len_paths {
                                let fname = p.rsplit('/').next().unwrap_or(p);
                                if fname.eq_ignore_ascii_case(target_filename) {
                                    prioritized.push(p);
                                } else {
                                    others.push(p);
                                }
                            }
                            prioritized.extend(others);

                            let h_adapter =
                                LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
                                    h_root,
                                );
                            for cand_rel in prioritized {
                                if seen_candidates.contains(&(h_root.clone(), cand_rel.clone())) {
                                    continue;
                                }
                                if let Ok(full) = h_adapter.resolve_publish_path(cand_rel) {
                                    if stream_verify_file_digest(
                                        &full,
                                        entry.byte_len,
                                        &entry.content_digest,
                                    )
                                    .await
                                    .unwrap_or(false)
                                    {
                                        found_source = Some((h_root.clone(), cand_rel.clone()));
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    if found_source.is_some() {
                        break;
                    }
                }
            }

            if let Some((src_root, src_rel)) = found_source {
                let other_refs = self
                    .store
                    .count_other_archive_entries_sharing_physical_file(
                        &src_root,
                        &src_rel,
                        contract_id,
                    )
                    .await?;
                let keep_source_copy = other_refs > 0;
                let classification = if target_occupied_by_unrelated && !needs_case_only_rename {
                    conflict_count += 1;
                    MigrationItemClassification::Conflict
                } else {
                    MigrationItemClassification::Movable
                };
                movable_count += 1;
                bytes_total = bytes_total.saturating_add(entry.byte_len);
                items.push(MigrationItemRecord {
                    job_id: job_id.clone(),
                    archive_entry_id: entry.archive_entry_id.clone(),
                    classification,
                    state: MigrationItemState::Planned,
                    source_root: Some(src_root),
                    source_rel_path: Some(src_rel),
                    target_root: pol.target_root.clone(),
                    target_rel_path: expected_rel,
                    resolved_target_rel_path: None,
                    byte_len: entry.byte_len,
                    content_digest: entry.content_digest.clone(),
                    keep_source_copy,
                    error_message: None,
                    updated_at: now,
                });
            } else {
                missing_count += 1;
                items.push(MigrationItemRecord {
                    job_id: job_id.clone(),
                    archive_entry_id: entry.archive_entry_id.clone(),
                    classification: MigrationItemClassification::Missing,
                    state: MigrationItemState::SkippedMissing,
                    source_root: non_empty(&entry.storage_root),
                    source_rel_path: non_empty(&entry.routed_relative_path),
                    target_root: pol.target_root.clone(),
                    target_rel_path: expected_rel,
                    resolved_target_rel_path: None,
                    byte_len: entry.byte_len,
                    content_digest: entry.content_digest.clone(),
                    keep_source_copy: false,
                    error_message: Some("File not found in known previous folders".to_string()),
                    updated_at: now,
                });
            }
        }

        // Protect same-contract shared source files: if multiple items point to the exact same
        // (source_root, source_rel_path) and any of them is staying put (or another movable item
        // also needs it), mark `keep_source_copy = true` on all earlier copies (and on all if any
        // non-moving item references that source).
        let mut source_usage: HashMap<(String, String), Vec<usize>> = HashMap::new();
        for (idx, item) in items.iter().enumerate() {
            if let (Some(sr), Some(sp)) = (&item.source_root, &item.source_rel_path) {
                source_usage
                    .entry((sr.clone(), sp.clone()))
                    .or_default()
                    .push(idx);
            }
        }
        for indices in source_usage.values() {
            if indices.len() > 1 {
                let any_staying = indices.iter().any(|&i| {
                    matches!(
                        items[i].classification,
                        MigrationItemClassification::AlreadyInPlace
                            | MigrationItemClassification::Unroutable
                    )
                });
                for (pos, &i) in indices.iter().enumerate() {
                    if any_staying || pos + 1 < indices.len() {
                        items[i].keep_source_copy = true;
                    }
                }
            }
        }

        let status = if movable_count > 0 {
            MigrationJobStatus::OutOfSync
        } else if missing_count > 0 {
            MigrationJobStatus::CompletedWithMissing
        } else {
            MigrationJobStatus::Completed
        };
        let completed_at = match status {
            MigrationJobStatus::Completed | MigrationJobStatus::CompletedWithMissing => Some(now),
            _ => None,
        };

        let job = MigrationJobRecord {
            job_id,
            contract_id: contract_id.clone(),
            target_policy_seq: primary_policy_seq,
            target_destination_root: primary_target_root,
            status,
            total_entries: entries.len() as u64,
            already_in_place_count,
            movable_count,
            moved_count: 0,
            missing_count,
            conflict_count,
            unroutable_count,
            failed_count: 0,
            acknowledged_count: 0,
            bytes_total,
            bytes_migrated: 0,
            current_file_name: None,
            last_error: None,
            started_at: now,
            updated_at: now,
            completed_at,
        };

        let _ = self
            .store
            .mark_open_migration_jobs_superseded(contract_id, None)
            .await?;
        self.store
            .create_migration_job_with_items(&job, &items)
            .await?;

        let summary = ContractMigrationStatusSummary::from_job(&job);
        self.emit_migration_summary(&summary, true);
        Ok(summary)
    }
}
