use crate::domain::{ContentDigest, CoreError, ErrorCode};
use crate::persistence::PersistenceStore;
use chrono::Utc;
use sqlx::Row;

pub struct MigrationStep {
    pub version: i64,
    pub name: &'static str,
    pub sql: &'static str,
}

pub const MIGRATIONS: &[MigrationStep] = &[
    MigrationStep {
        version: 1,
        name: "0001_initial_core_schema",
        sql: r#"
CREATE TABLE IF NOT EXISTS node_settings (
    key TEXT PRIMARY KEY NOT NULL,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS trusted_peers (
    device_id TEXT PRIMARY KEY NOT NULL,
    display_name TEXT NOT NULL,
    cert_pem TEXT NOT NULL,
    cert_fingerprint_blake3 TEXT NOT NULL,
    endpoint_addr TEXT,
    paired_at TEXT NOT NULL,
    revoked INTEGER NOT NULL DEFAULT 0,
    capabilities_json TEXT,
    capabilities_generation INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS management_tokens (
    token_id TEXT PRIMARY KEY NOT NULL,
    label TEXT NOT NULL,
    verifier_hash_blake3 TEXT NOT NULL UNIQUE,
    scopes_json TEXT NOT NULL,
    created_at TEXT NOT NULL,
    revoked INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS source_collections (
    collection_id TEXT PRIMARY KEY NOT NULL,
    label TEXT NOT NULL,
    adapter_kind TEXT NOT NULL,
    latest_generation INTEGER NOT NULL DEFAULT 0,
    availability_state TEXT NOT NULL DEFAULT 'available',
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS scan_runs (
    scan_run_id TEXT PRIMARY KEY NOT NULL,
    collection_id TEXT NOT NULL REFERENCES source_collections(collection_id) ON DELETE CASCADE,
    generation INTEGER NOT NULL,
    outcome TEXT NOT NULL,
    entries_seen INTEGER NOT NULL DEFAULT 0,
    skipped_symlinks INTEGER NOT NULL DEFAULT 0,
    skipped_special_files INTEGER NOT NULL DEFAULT 0,
    diagnostic_message TEXT,
    started_at TEXT NOT NULL,
    completed_at TEXT NOT NULL,
    UNIQUE(collection_id, generation)
);

CREATE TABLE IF NOT EXISTS indexed_files (
    file_id TEXT PRIMARY KEY NOT NULL,
    collection_id TEXT NOT NULL REFERENCES source_collections(collection_id) ON DELETE CASCADE,
    provider_ref TEXT NOT NULL,
    provider_identity TEXT,
    relative_path TEXT NOT NULL,
    file_name TEXT NOT NULL,
    byte_len INTEGER NOT NULL,
    change_indicator TEXT,
    metadata_json TEXT NOT NULL,
    extractor_version INTEGER NOT NULL,
    content_digest TEXT,
    last_observed_generation INTEGER NOT NULL,
    availability_state TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(collection_id, relative_path)
);

CREATE TABLE IF NOT EXISTS observation_journal (
    seq_no INTEGER PRIMARY KEY AUTOINCREMENT,
    collection_id TEXT NOT NULL REFERENCES source_collections(collection_id) ON DELETE CASCADE,
    file_id TEXT NOT NULL REFERENCES indexed_files(file_id) ON DELETE CASCADE,
    event_type TEXT NOT NULL,
    relative_path TEXT NOT NULL,
    previous_relative_path TEXT,
    generation INTEGER NOT NULL,
    version_id TEXT,
    details_json TEXT,
    occurred_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS spool_objects (
    spool_object_id TEXT PRIMARY KEY NOT NULL,
    content_digest TEXT NOT NULL,
    byte_len INTEGER NOT NULL,
    spool_rel_path TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS captured_versions (
    version_id TEXT PRIMARY KEY NOT NULL,
    collection_id TEXT NOT NULL REFERENCES source_collections(collection_id) ON DELETE CASCADE,
    file_id TEXT NOT NULL REFERENCES indexed_files(file_id) ON DELETE CASCADE,
    relative_path TEXT NOT NULL,
    byte_len INTEGER NOT NULL,
    content_digest TEXT NOT NULL,
    metadata_json TEXT NOT NULL,
    spool_object_id TEXT REFERENCES spool_objects(spool_object_id) ON DELETE SET NULL,
    journal_seq_no INTEGER NOT NULL,
    coherent_read_verified INTEGER NOT NULL,
    captured_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS contract_revisions (
    contract_id TEXT NOT NULL,
    revision INTEGER NOT NULL,
    source_device_id TEXT NOT NULL,
    target_device_id TEXT NOT NULL,
    document_json TEXT NOT NULL,
    document_digest TEXT NOT NULL,
    state TEXT NOT NULL,
    source_approved_at TEXT,
    target_approved_at TEXT,
    source_confirmed_at TEXT,
    activated_at_seq_no INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (contract_id, revision)
);

CREATE TABLE IF NOT EXISTS contract_local_bindings (
    contract_id TEXT NOT NULL,
    mapping_id TEXT NOT NULL,
    source_collection_id TEXT,
    target_endpoint_id TEXT,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (contract_id, mapping_id)
);

CREATE TABLE IF NOT EXISTS deliveries (
    delivery_id TEXT PRIMARY KEY NOT NULL,
    contract_id TEXT NOT NULL,
    contract_revision INTEGER NOT NULL,
    contract_digest TEXT NOT NULL,
    mapping_id TEXT NOT NULL,
    version_id TEXT NOT NULL REFERENCES captured_versions(version_id),
    source_relative_path TEXT NOT NULL,
    byte_len INTEGER NOT NULL,
    content_digest TEXT NOT NULL,
    metadata_json TEXT NOT NULL,
    journal_seq_no INTEGER NOT NULL,
    state TEXT NOT NULL,
    bytes_transferred INTEGER NOT NULL DEFAULT 0,
    attempt_count INTEGER NOT NULL DEFAULT 0,
    last_error_code TEXT,
    last_error_message TEXT,
    committed_archive_entry_id TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(contract_id, contract_revision, mapping_id, version_id)
);

CREATE TABLE IF NOT EXISTS target_staging_publications (
    delivery_id TEXT PRIMARY KEY NOT NULL,
    source_device_id TEXT NOT NULL,
    contract_id TEXT NOT NULL,
    contract_revision INTEGER NOT NULL,
    contract_digest TEXT NOT NULL,
    mapping_id TEXT NOT NULL,
    captured_version_id TEXT NOT NULL,
    source_relative_path TEXT NOT NULL,
    routed_relative_path TEXT NOT NULL,
    staging_id TEXT NOT NULL,
    archive_entry_id TEXT NOT NULL UNIQUE,
    byte_len INTEGER NOT NULL,
    bytes_received INTEGER NOT NULL DEFAULT 0,
    content_digest TEXT NOT NULL,
    metadata_json TEXT NOT NULL,
    publication_state TEXT NOT NULL,
    recovery_record_ref TEXT,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS archive_entries (
    archive_entry_id TEXT PRIMARY KEY NOT NULL,
    delivery_id TEXT NOT NULL UNIQUE,
    source_device_id TEXT NOT NULL,
    contract_id TEXT NOT NULL,
    contract_revision INTEGER NOT NULL,
    contract_digest TEXT NOT NULL,
    mapping_id TEXT NOT NULL,
    source_relative_path TEXT NOT NULL,
    captured_version_id TEXT NOT NULL,
    routed_relative_path TEXT NOT NULL,
    byte_len INTEGER NOT NULL,
    content_digest TEXT NOT NULL,
    metadata_json TEXT NOT NULL,
    recovery_record_ref TEXT NOT NULL,
    committed_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS audit_events (
    seq_no INTEGER PRIMARY KEY AUTOINCREMENT,
    audit_event_id TEXT NOT NULL UNIQUE,
    category TEXT NOT NULL,
    action TEXT NOT NULL,
    actor TEXT NOT NULL,
    details_json TEXT NOT NULL,
    occurred_at TEXT NOT NULL
);
"#,
    },
    MigrationStep {
        version: 2,
        name: "0002_indexes_and_provenance_constraints",
        sql: r#"
CREATE INDEX IF NOT EXISTS idx_indexed_files_collection ON indexed_files(collection_id);
CREATE INDEX IF NOT EXISTS idx_journal_collection_seq ON observation_journal(collection_id, seq_no);
CREATE INDEX IF NOT EXISTS idx_deliveries_contract_state ON deliveries(contract_id, contract_revision, state, journal_seq_no);
CREATE INDEX IF NOT EXISTS idx_archive_entries_routed_path ON archive_entries(routed_relative_path);
CREATE INDEX IF NOT EXISTS idx_archive_entries_digest ON archive_entries(content_digest);
"#,
    },
    MigrationStep {
        version: 3,
        name: "0003_contract_tombstones_and_perf_indexes",
        sql: r#"
CREATE TABLE IF NOT EXISTS contract_tombstones (
    contract_id TEXT NOT NULL,
    revision INTEGER NOT NULL,
    source_device_id TEXT NOT NULL,
    target_device_id TEXT NOT NULL,
    terminal_state TEXT NOT NULL,
    document_digest TEXT NOT NULL,
    recorded_at TEXT NOT NULL,
    PRIMARY KEY (contract_id, revision)
);
CREATE INDEX IF NOT EXISTS idx_contract_tombstones_peers ON contract_tombstones(source_device_id, target_device_id);
CREATE INDEX IF NOT EXISTS idx_captured_versions_col_seq ON captured_versions(collection_id, journal_seq_no);
CREATE INDEX IF NOT EXISTS idx_target_staging_pub_state ON target_staging_publications(publication_state);
"#,
    },
    MigrationStep {
        version: 4,
        name: "0004_received_sync_session_metrics",
        sql: r#"
CREATE TABLE IF NOT EXISTS contract_receive_sessions (
    contract_id TEXT PRIMARY KEY NOT NULL,
    last_sync_added_files INTEGER NOT NULL DEFAULT 0,
    last_sync_at TEXT
);
CREATE INDEX IF NOT EXISTS idx_archive_entries_contract ON archive_entries(contract_id);
"#,
    },
    MigrationStep {
        version: 5,
        name: "0005_file_type_mappings",
        sql: r#"
CREATE TABLE IF NOT EXISTS file_type_mappings (
    category_name TEXT PRIMARY KEY NOT NULL,
    extensions_json TEXT NOT NULL,
    mime_types_json TEXT NOT NULL,
    is_system_fallback INTEGER NOT NULL DEFAULT 0,
    sort_order INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL
);

INSERT OR IGNORE INTO file_type_mappings (category_name, extensions_json, mime_types_json, is_system_fallback, sort_order, updated_at) VALUES
('PHOTO', '["jpg","jpeg","png","heic","heif","webp","gif","dng","raw","cr2","cr3","nef","arw"]', '["image/*"]', 0, 10, '2026-11-28T00:00:00Z'),
('VIDEO', '["mp4","mov","mkv","avi","webm","m4v","3gp"]', '["video/*"]', 0, 20, '2026-11-28T00:00:00Z'),
('AUDIO', '["mp3","flac","wav","aac","m4a","ogg","opus"]', '["audio/*"]', 0, 30, '2026-11-28T00:00:00Z'),
('DOCUMENT', '["pdf","doc","docx","txt","md","xls","xlsx","csv","ppt","pptx","odt"]', '["application/pdf","text/*"]', 0, 40, '2026-11-28T00:00:00Z'),
('OTHER', '[]', '[]', 1, 999, '2026-11-28T00:00:00Z');
"#,
    },
    MigrationStep {
        version: 6,
        name: "0006_organization_presets_and_local_routing",
        sql: r#"
CREATE TABLE IF NOT EXISTS organization_presets (
    preset_id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    subtitle TEXT NOT NULL,
    icon_key TEXT NOT NULL,
    default_destination_root TEXT,
    routing_rule_json TEXT NOT NULL,
    max_accepted_file_bytes INTEGER,
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS contract_local_routing_policies (
    contract_id TEXT NOT NULL,
    mapping_id TEXT NOT NULL,
    preset_id TEXT,
    routing_rule_json TEXT NOT NULL,
    share_layout_preview_with_sender INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (contract_id, mapping_id)
);

INSERT OR IGNORE INTO organization_presets (
    preset_id, name, subtitle, icon_key, default_destination_root, routing_rule_json, max_accepted_file_bytes, sort_order, created_at, updated_at
) VALUES
(
    'preset_keep_folders',
    'Keep Folders',
    'Original folders',
    'folder_copy',
    NULL,
    '{"template_version":2,"template":"{rel_dir}/{filename}","primary_timestamp_field":"exif.capture_time","fallback_timestamp_fields":["media.creation_time","fs.mtime","fs.created"],"naive_timestamp_policy":{"policy":"assume_utc"},"calendar_timezone":"UTC","missing_metadata_policy":{"policy":"route_to_fallback_dir","value":"UNSORTED/{rel_dir}/{filename}"},"category_overrides":{}}',
    NULL,
    10,
    '2026-11-28T00:00:00Z',
    '2026-11-28T00:00:00Z'
),
(
    'preset_by_date',
    'By Date',
    'Year / Month',
    'calendar_month',
    NULL,
    '{"template_version":2,"template":"{yyyy}/{yyyy}-{mm}/{filename}","primary_timestamp_field":"exif.capture_time","fallback_timestamp_fields":["media.creation_time","fs.mtime","fs.created"],"naive_timestamp_policy":{"policy":"assume_utc"},"calendar_timezone":"UTC","missing_metadata_policy":{"policy":"route_to_fallback_dir","value":"UNSORTED/{filename}"},"category_overrides":{}}',
    NULL,
    20,
    '2026-11-28T00:00:00Z',
    '2026-11-28T00:00:00Z'
),
(
    'preset_type_date',
    'Type & Date',
    'PHOTO / 2026-11',
    'perm_media',
    NULL,
    '{"template_version":2,"template":"{category}/{yyyy}-{mm}/{filename}","primary_timestamp_field":"exif.capture_time","fallback_timestamp_fields":["media.creation_time","fs.mtime","fs.created"],"naive_timestamp_policy":{"policy":"assume_utc"},"calendar_timezone":"UTC","missing_metadata_policy":{"policy":"route_to_fallback_dir","value":"{category}/UNSORTED/{filename}"},"category_overrides":{}}',
    NULL,
    30,
    '2026-11-28T00:00:00Z',
    '2026-11-28T00:00:00Z'
),
(
    'preset_sender_date',
    'By Sender & Date',
    'Device / Month',
    'group',
    NULL,
    '{"template_version":2,"template":"{peer_name}/{yyyy}-{mm}/{filename}","primary_timestamp_field":"exif.capture_time","fallback_timestamp_fields":["media.creation_time","fs.mtime","fs.created"],"naive_timestamp_policy":{"policy":"assume_utc"},"calendar_timezone":"UTC","missing_metadata_policy":{"policy":"route_to_fallback_dir","value":"{peer_name}/UNSORTED/{filename}"},"category_overrides":{}}',
    NULL,
    40,
    '2026-11-28T00:00:00Z',
    '2026-11-28T00:00:00Z'
);
"#,
    },
    MigrationStep {
        version: 7,
        name: "0007_storage_policy_history_and_migration",
        sql: r#"
CREATE TABLE IF NOT EXISTS contract_storage_policy_history (
    policy_seq INTEGER PRIMARY KEY AUTOINCREMENT,
    contract_id TEXT NOT NULL,
    mapping_id TEXT NOT NULL,
    destination_root TEXT NOT NULL,
    preset_id TEXT,
    routing_rule_json TEXT NOT NULL,
    effective_from TEXT NOT NULL,
    superseded_at TEXT
);
CREATE INDEX IF NOT EXISTS idx_policy_history_contract_map
    ON contract_storage_policy_history(contract_id, mapping_id, policy_seq DESC);

ALTER TABLE archive_entries ADD COLUMN storage_root TEXT NOT NULL DEFAULT '';
ALTER TABLE archive_entries ADD COLUMN policy_seq INTEGER;
ALTER TABLE archive_entries ADD COLUMN migrated_at TEXT;
ALTER TABLE archive_entries ADD COLUMN refreshed_at TEXT;
CREATE INDEX IF NOT EXISTS idx_archive_entries_root_path
    ON archive_entries(storage_root, routed_relative_path);

CREATE TABLE IF NOT EXISTS migration_jobs (
    job_id TEXT PRIMARY KEY NOT NULL,
    contract_id TEXT NOT NULL,
    target_policy_seq INTEGER NOT NULL,
    target_destination_root TEXT NOT NULL,
    status TEXT NOT NULL,
    total_entries INTEGER NOT NULL DEFAULT 0,
    already_in_place_count INTEGER NOT NULL DEFAULT 0,
    movable_count INTEGER NOT NULL DEFAULT 0,
    moved_count INTEGER NOT NULL DEFAULT 0,
    missing_count INTEGER NOT NULL DEFAULT 0,
    conflict_count INTEGER NOT NULL DEFAULT 0,
    unroutable_count INTEGER NOT NULL DEFAULT 0,
    failed_count INTEGER NOT NULL DEFAULT 0,
    bytes_total INTEGER NOT NULL DEFAULT 0,
    bytes_migrated INTEGER NOT NULL DEFAULT 0,
    current_file_name TEXT,
    last_error TEXT,
    started_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    completed_at TEXT
);
CREATE INDEX IF NOT EXISTS idx_migration_jobs_contract_updated
    ON migration_jobs(contract_id, updated_at DESC);

CREATE TABLE IF NOT EXISTS migration_items (
    job_id TEXT NOT NULL REFERENCES migration_jobs(job_id) ON DELETE CASCADE,
    archive_entry_id TEXT NOT NULL,
    classification TEXT NOT NULL,
    state TEXT NOT NULL,
    source_root TEXT,
    source_rel_path TEXT,
    target_root TEXT NOT NULL,
    target_rel_path TEXT NOT NULL,
    resolved_target_rel_path TEXT,
    byte_len INTEGER NOT NULL,
    content_digest TEXT NOT NULL,
    keep_source_copy INTEGER NOT NULL DEFAULT 0,
    error_message TEXT,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (job_id, archive_entry_id)
);
CREATE INDEX IF NOT EXISTS idx_migration_items_job_state
    ON migration_items(job_id, state);
"#,
    },
    MigrationStep {
        version: 8,
        name: "0008_contract_refresh_requests",
        sql: r#"
CREATE TABLE IF NOT EXISTS contract_refresh_requests (
    refresh_request_id TEXT PRIMARY KEY NOT NULL,
    contract_id TEXT NOT NULL,
    contract_revision INTEGER NOT NULL,
    peer_device_id TEXT NOT NULL,
    direction TEXT NOT NULL,
    status TEXT NOT NULL,
    total_requested INTEGER NOT NULL DEFAULT 0,
    available_on_sender INTEGER NOT NULL DEFAULT 0,
    refreshed_count INTEGER NOT NULL DEFAULT 0,
    unavailable_on_sender INTEGER NOT NULL DEFAULT 0,
    modified_on_sender INTEGER NOT NULL DEFAULT 0,
    last_error TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    completed_at TEXT
);
CREATE INDEX IF NOT EXISTS idx_refresh_requests_contract
    ON contract_refresh_requests(contract_id, updated_at DESC);

CREATE TABLE IF NOT EXISTS contract_refresh_items (
    refresh_request_id TEXT NOT NULL REFERENCES contract_refresh_requests(refresh_request_id) ON DELETE CASCADE,
    archive_entry_id TEXT NOT NULL,
    original_delivery_id TEXT NOT NULL,
    mapping_id TEXT NOT NULL,
    expected_content_digest TEXT NOT NULL,
    expected_byte_len INTEGER NOT NULL,
    refresh_delivery_id TEXT,
    state TEXT NOT NULL,
    error_message TEXT,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (refresh_request_id, archive_entry_id)
);

ALTER TABLE deliveries ADD COLUMN refresh_request_id TEXT;
ALTER TABLE target_staging_publications ADD COLUMN refresh_request_id TEXT;
"#,
    },
    MigrationStep {
        version: 9,
        name: "0009_from_activation_baselines",
        sql: r#"
CREATE TABLE IF NOT EXISTS contract_activation_baseline_state (
    contract_id TEXT NOT NULL,
    contract_revision INTEGER NOT NULL,
    mapping_id TEXT NOT NULL,
    status TEXT NOT NULL,
    captured_at TEXT NOT NULL,
    PRIMARY KEY (contract_id, contract_revision, mapping_id)
);

CREATE TABLE IF NOT EXISTS contract_activation_baselines (
    contract_id TEXT NOT NULL,
    contract_revision INTEGER NOT NULL,
    mapping_id TEXT NOT NULL,
    relative_path TEXT NOT NULL,
    byte_len INTEGER NOT NULL,
    change_indicator TEXT,
    PRIMARY KEY (contract_id, contract_revision, mapping_id, relative_path)
);

CREATE INDEX IF NOT EXISTS idx_activation_baselines_lookup
    ON contract_activation_baselines(contract_id, contract_revision, mapping_id);

ALTER TABLE captured_versions ADD COLUMN source_change_indicator TEXT;
"#,
    },
    MigrationStep {
        version: 10,
        name: "0010_collision_aliases_provenance_and_feed",
        sql: r#"
ALTER TABLE contract_local_routing_policies
    ADD COLUMN collision_policy TEXT NOT NULL DEFAULT 'add_timestamp';

ALTER TABLE contract_storage_policy_history
    ADD COLUMN effective_peer_name TEXT;

ALTER TABLE archive_entries
    ADD COLUMN entry_state TEXT NOT NULL DEFAULT 'active';
ALTER TABLE archive_entries
    ADD COLUMN superseded_by_entry_id TEXT;
ALTER TABLE archive_entries
    ADD COLUMN missing_acknowledged_at TEXT;
ALTER TABLE archive_entries
    ADD COLUMN provenance_hops_json TEXT NOT NULL DEFAULT '[]';

CREATE INDEX IF NOT EXISTS idx_archive_entries_state_contract
    ON archive_entries(contract_id, entry_state);

ALTER TABLE deliveries
    ADD COLUMN provenance_hops_json TEXT NOT NULL DEFAULT '[]';

ALTER TABLE target_staging_publications
    ADD COLUMN provenance_hops_json TEXT NOT NULL DEFAULT '[]';

ALTER TABLE migration_jobs
    ADD COLUMN acknowledged_count INTEGER NOT NULL DEFAULT 0;

ALTER TABLE trusted_peers
    ADD COLUMN local_alias TEXT;

CREATE TABLE IF NOT EXISTS sync_feed_events (
    seq_no INTEGER PRIMARY KEY AUTOINCREMENT,
    event_id TEXT NOT NULL UNIQUE,
    event_kind TEXT NOT NULL,
    direction TEXT NOT NULL,
    severity TEXT NOT NULL,
    action_state TEXT NOT NULL DEFAULT 'none',
    dedup_key TEXT,
    peer_device_id TEXT,
    contract_id TEXT,
    mapping_label TEXT,
    title TEXT NOT NULL,
    detail TEXT,
    payload_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_sync_feed_cursor
    ON sync_feed_events(seq_no DESC);
CREATE INDEX IF NOT EXISTS idx_sync_feed_action_state
    ON sync_feed_events(action_state, seq_no DESC);
CREATE UNIQUE INDEX IF NOT EXISTS idx_sync_feed_open_dedup
    ON sync_feed_events(dedup_key)
    WHERE dedup_key IS NOT NULL AND action_state = 'open';
"#,
    },
    MigrationStep {
        version: 11,
        name: "0011_contract_local_alias",
        sql: r#"
CREATE TABLE IF NOT EXISTS contract_aliases (
    contract_id TEXT PRIMARY KEY,
    local_alias TEXT,
    updated_at TEXT NOT NULL
);
"#,
    },
    MigrationStep {
        version: 12,
        name: "0012_protocol_v2_flat_contracts",
        sql: r#"
CREATE TABLE IF NOT EXISTS contracts (
    contract_id TEXT PRIMARY KEY NOT NULL,
    protocol_version INTEGER NOT NULL DEFAULT 2,
    source_device_id TEXT NOT NULL,
    target_device_id TEXT NOT NULL,
    label TEXT NOT NULL,
    selection_start_mode TEXT NOT NULL DEFAULT 'include_existing',
    rename_policy TEXT NOT NULL DEFAULT 'rename_existing',
    include_extensions_json TEXT NOT NULL DEFAULT '[]',
    max_file_bytes INTEGER,
    expires_at TEXT,
    state TEXT NOT NULL,
    source_approved_at TEXT,
    target_approved_at TEXT,
    activated_at_seq_no INTEGER NOT NULL DEFAULT 0,
    shared_layout_preview TEXT,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_contracts_state
    ON contracts(state);
CREATE INDEX IF NOT EXISTS idx_contracts_peers
    ON contracts(source_device_id, target_device_id);
CREATE INDEX IF NOT EXISTS idx_deliveries_contract_version
    ON deliveries(contract_id, version_id);

INSERT OR IGNORE INTO contracts (
    contract_id, protocol_version, source_device_id, target_device_id,
    label, selection_start_mode, rename_policy, include_extensions_json,
    max_file_bytes, expires_at, state, source_approved_at, target_approved_at,
    activated_at_seq_no, shared_layout_preview, updated_at
)
SELECT
    cr.contract_id,
    2,
    cr.source_device_id,
    cr.target_device_id,
    COALESCE(NULLIF(json_extract(cr.document_json, '$.source_mappings[0].label'), ''), 'Sync'),
    COALESCE(NULLIF(json_extract(cr.document_json, '$.source_mappings[0].selection_start_mode'), ''), 'include_existing'),
    COALESCE(NULLIF(json_extract(cr.document_json, '$.source_mappings[0].rename_policy'), ''), 'rename_existing'),
    COALESCE(json_extract(cr.document_json, '$.source_mappings[0].include_extensions'), '[]'),
    json_extract(cr.document_json, '$.source_mappings[0].max_file_bytes'),
    CASE
        WHEN cr.state = 'expired' THEN COALESCE(json_extract(cr.document_json, '$.expires_at'), cr.updated_at)
        ELSE json_extract(cr.document_json, '$.expires_at')
    END,
    CASE cr.state
        WHEN 'target_approved' THEN 'active'
        WHEN 'needs_confirmation' THEN 'proposed'
        WHEN 'suspended_capability_loss' THEN 'paused'
        WHEN 'expired' THEN 'proposed'
        ELSE cr.state
    END,
    cr.source_approved_at,
    cr.target_approved_at,
    cr.activated_at_seq_no,
    NULL,
    cr.updated_at
FROM contract_revisions cr
INNER JOIN (
    SELECT contract_id, MAX(revision) AS max_rev
    FROM contract_revisions
    GROUP BY contract_id
) latest ON cr.contract_id = latest.contract_id AND cr.revision = latest.max_rev;

CREATE TABLE IF NOT EXISTS contract_bindings (
    contract_id TEXT PRIMARY KEY NOT NULL,
    source_collection_id TEXT,
    target_endpoint_id TEXT,
    updated_at TEXT NOT NULL
);

INSERT OR IGNORE INTO contract_bindings (
    contract_id, source_collection_id, target_endpoint_id, updated_at
)
SELECT
    contract_id,
    MAX(source_collection_id),
    MAX(target_endpoint_id),
    MAX(updated_at)
FROM contract_local_bindings
GROUP BY contract_id;

CREATE TABLE IF NOT EXISTS contract_local_policies (
    contract_id TEXT PRIMARY KEY NOT NULL,
    preset_id TEXT,
    routing_rule_json TEXT NOT NULL,
    share_layout_preview_with_sender INTEGER NOT NULL DEFAULT 0,
    collision_policy TEXT NOT NULL DEFAULT 'add_timestamp',
    max_accepted_file_bytes INTEGER,
    updated_at TEXT NOT NULL
);

INSERT OR IGNORE INTO contract_local_policies (
    contract_id, preset_id, routing_rule_json, share_layout_preview_with_sender,
    collision_policy, max_accepted_file_bytes, updated_at
)
SELECT
    p.contract_id,
    p.preset_id,
    p.routing_rule_json,
    p.share_layout_preview_with_sender,
    p.collision_policy,
    (
        SELECT json_extract(je.value, '$.max_accepted_file_bytes')
        FROM contract_revisions cr, json_each(json_extract(cr.document_json, '$.target_terms')) je
        WHERE cr.contract_id = p.contract_id
        ORDER BY cr.revision DESC
        LIMIT 1
    ),
    p.updated_at
FROM contract_local_routing_policies p
GROUP BY p.contract_id;

CREATE TABLE IF NOT EXISTS contract_tombstones_v2 (
    contract_id TEXT PRIMARY KEY NOT NULL,
    source_device_id TEXT NOT NULL,
    target_device_id TEXT NOT NULL,
    terminal_state TEXT NOT NULL,
    recorded_at TEXT NOT NULL
);

INSERT OR IGNORE INTO contract_tombstones_v2 (
    contract_id, source_device_id, target_device_id, terminal_state, recorded_at
)
SELECT
    t.contract_id,
    t.source_device_id,
    t.target_device_id,
    CASE t.terminal_state
        WHEN 'expired' THEN 'rejected'
        ELSE t.terminal_state
    END,
    t.recorded_at
FROM contract_tombstones t
INNER JOIN (
    SELECT contract_id, MAX(revision) AS max_rev
    FROM contract_tombstones
    GROUP BY contract_id
) latest ON t.contract_id = latest.contract_id AND t.revision = latest.max_rev;
"#,
    },
    MigrationStep {
        version: 13,
        name: "0013_one_time_contracts",
        sql: r#"
ALTER TABLE contracts ADD COLUMN one_time INTEGER NOT NULL DEFAULT 0;
ALTER TABLE contracts ADD COLUMN one_time_file_count INTEGER;
ALTER TABLE contracts ADD COLUMN one_time_total_bytes INTEGER;
"#,
    },
];

impl PersistenceStore {
    /// Runs explicit versioned migrations; verifies checksums of already-applied migrations.
    /// Any migration mismatch or SQL failure prevents startup without corrupting existing tables (Section 15).
    pub async fn run_migrations(&self) -> Result<(), CoreError> {
        self.run_custom_migrations(MIGRATIONS).await
    }

    pub async fn run_custom_migrations(&self, steps: &[MigrationStep]) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS _orcsync_migrations (
                version INTEGER PRIMARY KEY NOT NULL,
                name TEXT NOT NULL,
                checksum_blake3 TEXT NOT NULL,
                applied_at TEXT NOT NULL
            );
            "#,
        )
        .execute(&self.pool)
        .await?;

        let applied_rows = sqlx::query(
            "SELECT version, name, checksum_blake3 FROM _orcsync_migrations ORDER BY version ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        for row in &applied_rows {
            let ver: i64 = row.get("version");
            let applied_checksum: String = row.get("checksum_blake3");
            if let Some(step) = steps.iter().find(|s| s.version == ver) {
                let expected = ContentDigest::blake3_from_bytes(step.sql.as_bytes()).value;
                if applied_checksum != expected {
                    return Err(CoreError::new(
                        ErrorCode::IntegrityFailure,
                        format!(
                            "Migration version {ver} ({}) checksum mismatch; refusing startup to preserve data",
                            step.name
                        ),
                    ));
                }
            }
        }

        let max_applied = applied_rows
            .last()
            .map(|r| r.get::<i64, _>("version"))
            .unwrap_or(0);

        for step in steps.iter().filter(|s| s.version > max_applied) {
            let mut tx = self.pool.begin().await?;
            sqlx::raw_sql(step.sql).execute(&mut *tx).await.map_err(|e| {
                CoreError::new(
                    ErrorCode::InternalFailure,
                    format!("Migration {} ({}) failed: {e}", step.version, step.name),
                )
            })?;
            let checksum = ContentDigest::blake3_from_bytes(step.sql.as_bytes()).value;
            sqlx::query(
                "INSERT INTO _orcsync_migrations (version, name, checksum_blake3, applied_at) VALUES (?, ?, ?, ?)",
            )
            .bind(step.version)
            .bind(step.name)
            .bind(checksum)
            .bind(Utc::now().to_rfc3339())
            .execute(&mut *tx)
            .await?;
            tx.commit().await?;
        }
        Ok(())
    }
}
