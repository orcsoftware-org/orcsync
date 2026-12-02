#![allow(dead_code)]

//! Shared integration-test helpers for `orcsync-core`.
//!
//! Policy: Do not add new unrelated feature tests to `lan_and_app_enablers.rs`.
//! Create feature-named integration test files under `tests/` and import `mod common;`.

use orcsync_core::domain::{
    ContractId, MigrationJobStatus, MissingMetadataPolicy, NaiveTimestampPolicy,
};
use orcsync_core::management::{
    AuthenticatedManagementEnvelope, ManagementRequest, ManagementResponse, OrcsyncAgent,
};
use orcsync_core::persistence::PersistenceStore;
use orcsync_core::platform::{
    CancellationFlag, LocalFilesystemTargetAdapter, MemoryCredentialStore,
};
use orcsync_core::routing::{RoutingRule, CURRENT_ROUTING_TEMPLATE_VERSION};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

pub async fn setup_agent(
    dir: &Path,
    display_name: &str,
) -> (Arc<OrcsyncAgent>, Arc<LocalFilesystemTargetAdapter>, String) {
    let db_path = dir.join("orcsync.db");
    let spool_dir = dir.join("spool");
    let archive_dir = dir.join("archive");
    tokio::fs::create_dir_all(&archive_dir).await.unwrap();

    let store = PersistenceStore::open(&db_path).await.unwrap();
    let creds = Arc::new(MemoryCredentialStore::default());
    let target_adapter = Arc::new(
        LocalFilesystemTargetAdapter::with_default_desktop_capabilities(&archive_dir),
    );
    let agent = OrcsyncAgent::initialize(
        store,
        creds,
        target_adapter.clone(),
        spool_dir,
        None,
        display_name,
    )
    .await
    .unwrap();
    let token = "test_mgmt_token_shared";
    let _ = agent
        .create_management_token("test", token, &["*".to_string()])
        .await
        .unwrap();
    (agent, target_adapter, token.to_string())
}

pub async fn exec_cmd(
    agent: &OrcsyncAgent,
    token: &str,
    request: ManagementRequest,
) -> ManagementResponse {
    agent
        .execute_authenticated(
            AuthenticatedManagementEnvelope {
                auth_token: token.to_string(),
                request,
            },
            &CancellationFlag::new(),
        )
        .await
}

pub fn keep_folders_rule() -> RoutingRule {
    RoutingRule {
        template_version: CURRENT_ROUTING_TEMPLATE_VERSION,
        template: "{rel_dir}/{filename}".to_string(),
        primary_timestamp_field: "exif.capture_time".to_string(),
        fallback_timestamp_fields: vec!["fs.mtime".to_string(), "fs.created".to_string()],
        naive_timestamp_policy: NaiveTimestampPolicy::AssumeUtc,
        calendar_timezone: "UTC".to_string(),
        missing_metadata_policy: MissingMetadataPolicy::RouteToFallbackDir(
            "UNSORTED/{filename}".to_string(),
        ),
        category_overrides: BTreeMap::new(),
    }
}

pub fn by_category_rule() -> RoutingRule {
    RoutingRule {
        template_version: CURRENT_ROUTING_TEMPLATE_VERSION,
        template: "{category}/reorg/{filename}".to_string(),
        primary_timestamp_field: "exif.capture_time".to_string(),
        fallback_timestamp_fields: vec!["fs.mtime".to_string(), "fs.created".to_string()],
        naive_timestamp_policy: NaiveTimestampPolicy::AssumeUtc,
        calendar_timezone: "UTC".to_string(),
        missing_metadata_policy: MissingMetadataPolicy::RouteToFallbackDir(
            "UNSORTED/{filename}".to_string(),
        ),
        category_overrides: BTreeMap::new(),
    }
}

pub async fn wait_for_migration_done(agent: &OrcsyncAgent, contract_id: &ContractId) {
    for _ in 0..100 {
        let st = agent
            .migration_engine()
            .get_contract_status(contract_id)
            .await
            .unwrap();
        if let Some(job) = st.job {
            if !job.status.is_active() {
                return;
            }
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("Timed out waiting for migration to finish");
}

pub async fn wait_for_migration_status(
    agent: &OrcsyncAgent,
    tok: &str,
    cid: &ContractId,
) -> MigrationJobStatus {
    for _ in 0..80 {
        if let ManagementResponse::MigrationStatus { job: Some(j), .. } = exec_cmd(
            agent,
            tok,
            ManagementRequest::GetContractMigrationStatus {
                contract_id: cid.clone(),
                include_items: false,
            },
        )
        .await
        {
            if matches!(
                j.status,
                MigrationJobStatus::Completed
                    | MigrationJobStatus::CompletedWithMissing
                    | MigrationJobStatus::Failed
                    | MigrationJobStatus::Cancelled
            ) {
                return j.status;
            }
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("Timed out waiting for migration to finish");
}

/// Builds a synthetic JPEG with an APP1 EXIF header containing DateTimeOriginal, OffsetTimeOriginal, and Model.
pub fn build_test_jpeg_with_exif(
    datetime_original: &str,
    offset_original: &str,
    model: &str,
) -> Vec<u8> {
    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"II");
    tiff.extend_from_slice(&42u16.to_le_bytes());
    tiff.extend_from_slice(&8u32.to_le_bytes());

    let entry_count = 3u16;
    tiff.extend_from_slice(&entry_count.to_le_bytes());

    let values_start_offset = 8 + 2 + (3 * 12) + 4; // 50
    let mut values_blob = Vec::new();

    let model_bytes = format!("{model}\0").into_bytes();
    let model_offset = values_start_offset + values_blob.len();
    values_blob.extend_from_slice(&model_bytes);

    let dt_bytes = format!("{datetime_original}\0").into_bytes();
    let dt_offset = values_start_offset + values_blob.len();
    values_blob.extend_from_slice(&dt_bytes);

    let off_bytes = format!("{offset_original}\0").into_bytes();
    let off_offset = values_start_offset + values_blob.len();
    values_blob.extend_from_slice(&off_bytes);

    tiff.extend_from_slice(&0x0110u16.to_le_bytes());
    tiff.extend_from_slice(&2u16.to_le_bytes());
    tiff.extend_from_slice(&(model_bytes.len() as u32).to_le_bytes());
    tiff.extend_from_slice(&(model_offset as u32).to_le_bytes());

    tiff.extend_from_slice(&0x9003u16.to_le_bytes());
    tiff.extend_from_slice(&2u16.to_le_bytes());
    tiff.extend_from_slice(&(dt_bytes.len() as u32).to_le_bytes());
    tiff.extend_from_slice(&(dt_offset as u32).to_le_bytes());

    tiff.extend_from_slice(&0x9011u16.to_le_bytes());
    tiff.extend_from_slice(&2u16.to_le_bytes());
    tiff.extend_from_slice(&(off_bytes.len() as u32).to_le_bytes());
    tiff.extend_from_slice(&(off_offset as u32).to_le_bytes());

    tiff.extend_from_slice(&0u32.to_le_bytes());
    tiff.extend_from_slice(&values_blob);

    let mut app1_payload = b"Exif\0\0".to_vec();
    app1_payload.extend_from_slice(&tiff);
    let seg_len = (app1_payload.len() + 2) as u16;

    let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE1];
    jpeg.extend_from_slice(&seg_len.to_be_bytes());
    jpeg.extend_from_slice(&app1_payload);
    jpeg.extend_from_slice(&[0xFF, 0xD9]);
    jpeg
}

/// Builds a synthetic MP4 with `ftyp` and `moov`/`mvhd` creation timestamp.
pub fn build_test_mp4_with_mvhd(unix_creation_secs: u32) -> Vec<u8> {
    let mut mp4 = Vec::new();
    mp4.extend_from_slice(&16u32.to_be_bytes());
    mp4.extend_from_slice(b"ftypmp42");
    mp4.extend_from_slice(&0u32.to_be_bytes());

    let mp4_epoch_secs = unix_creation_secs.saturating_add(2_082_844_800);
    let mut mvhd = Vec::new();
    mvhd.extend_from_slice(&24u32.to_be_bytes());
    mvhd.extend_from_slice(b"mvhd");
    mvhd.extend_from_slice(&[0u8, 0, 0, 0]);
    mvhd.extend_from_slice(&mp4_epoch_secs.to_be_bytes());
    mvhd.extend_from_slice(&mp4_epoch_secs.to_be_bytes());
    mvhd.extend_from_slice(&1000u32.to_be_bytes());

    let moov_len = (8 + mvhd.len()) as u32;
    mp4.extend_from_slice(&moov_len.to_be_bytes());
    mp4.extend_from_slice(b"moov");
    mp4.extend_from_slice(&mvhd);
    mp4
}
