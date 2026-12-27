use super::handlers_peers::{direct_peer_cred_key, CRED_KEY_DIRECT_LINK_LOCAL};
use super::{
    ManagementRequest, ManagementResponse, OrcsyncAgent, SETTING_KEY_DEFAULT_DESTINATION_ROOT,
    SETTING_KEY_LOCAL_SOURCE_PATHS,
};
use crate::domain::{CollectionId, ContractId, CoreError, DeviceId, ErrorCode};
use crate::identity::{
    certificate_pem_fingerprint_blake3, parse_private_key_from_pem, DeviceIdentity,
    NodeIdentityMetadata,
};
use crate::persistence::BackupDatabaseSnapshot;
use crate::platform::{
    AndroidSafSourceAdapter, LocalFilesystemSourceAdapter, LocalFilesystemTargetAdapter,
    SourceAdapter,
};
use base64::Engine as _;
use chrono::{DateTime, Utc};
use rand::RngCore;
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use ring::pbkdf2;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;
use std::sync::Arc;

const BACKUP_FORMAT_VERSION: u32 = 1;
const BACKUP_AAD: &[u8] = b"orcsync-backup-v1";
const BACKUP_KDF_NAME: &str = "pbkdf2-hmac-sha256";
/// OWASP 2023+ PBKDF2-HMAC-SHA256 work factor for new encrypted backups (ADR-0010 D9).
/// Existing backups created with 100,000 iterations remain importable via `envelope.kdf_iterations`.
pub const BACKUP_KDF_ITERATIONS: u32 = 600_000;
/// Minimum required passphrase length for backup export (ADR-0010 D9).
pub const MIN_BACKUP_PASSPHRASE_CHARS: usize = 8;
const MAX_BACKUP_JSON_BYTES: usize = 60 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct BackupEnvelope {
    pub format_version: u32,
    pub exported_at: DateTime<Utc>,
    pub core_version: String,
    pub include_history: bool,
    pub encrypted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_display_name: Option<String>,
    #[serde(default)]
    pub trusted_peers_count: usize,
    #[serde(default)]
    pub contracts_count: usize,
    #[serde(default)]
    pub history_entries_count: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kdf: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kdf_iterations: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub salt_b64: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nonce_b64: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ciphertext_b64: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload: Option<BackupPayload>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct BackupPayload {
    pub device_cert_pem: String,
    pub device_key_pem: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direct_link_local_json: Option<String>,
    #[serde(default)]
    pub direct_link_peers_json: BTreeMap<String, String>,
    pub database: BackupDatabaseSnapshot,
}

fn encrypt_payload(payload_bytes: &[u8], passphrase: &str) -> Result<(String, String, String), CoreError> {
    let mut salt = [0u8; 16];
    let mut nonce_bytes = [0u8; 12];
    rand::rngs::OsRng.fill_bytes(&mut salt);
    rand::rngs::OsRng.fill_bytes(&mut nonce_bytes);

    let mut key = [0u8; 32];
    let iterations = NonZeroU32::new(BACKUP_KDF_ITERATIONS).unwrap();
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        iterations,
        &salt,
        passphrase.as_bytes(),
        &mut key,
    );

    let unbound = UnboundKey::new(&AES_256_GCM, &key).map_err(|_| {
        CoreError::new(ErrorCode::InternalFailure, "Failed to initialize backup encryption key")
    })?;
    let sealing_key = LessSafeKey::new(unbound);
    let nonce = Nonce::assume_unique_for_key(nonce_bytes);
    let mut in_out = payload_bytes.to_vec();
    sealing_key
        .seal_in_place_append_tag(nonce, Aad::from(BACKUP_AAD), &mut in_out)
        .map_err(|_| CoreError::new(ErrorCode::InternalFailure, "Failed to encrypt backup"))?;

    Ok((
        base64::engine::general_purpose::STANDARD.encode(salt),
        base64::engine::general_purpose::STANDARD.encode(nonce_bytes),
        base64::engine::general_purpose::STANDARD.encode(in_out),
    ))
}

fn decrypt_payload(
    salt_b64: &str,
    nonce_b64: &str,
    ciphertext_b64: &str,
    passphrase: &str,
    iterations: u32,
) -> Result<Vec<u8>, CoreError> {
    if iterations < 10_000 || iterations > 2_000_000 {
        return Err(CoreError::new(
            ErrorCode::ValidationError,
            "Unsupported backup KDF iteration count",
        ));
    }
    let salt = base64::engine::general_purpose::STANDARD
        .decode(salt_b64.trim())
        .map_err(|_| CoreError::new(ErrorCode::ValidationError, "Corrupt backup salt encoding"))?;
    let nonce_vec = base64::engine::general_purpose::STANDARD
        .decode(nonce_b64.trim())
        .map_err(|_| CoreError::new(ErrorCode::ValidationError, "Corrupt backup nonce encoding"))?;
    let mut ciphertext = base64::engine::general_purpose::STANDARD
        .decode(ciphertext_b64.trim())
        .map_err(|_| CoreError::new(ErrorCode::ValidationError, "Corrupt backup ciphertext encoding"))?;

    let nonce_arr: [u8; 12] = nonce_vec
        .try_into()
        .map_err(|_| CoreError::new(ErrorCode::ValidationError, "Invalid backup nonce length"))?;

    let mut key = [0u8; 32];
    let iter_nz = NonZeroU32::new(iterations).unwrap();
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        iter_nz,
        &salt,
        passphrase.as_bytes(),
        &mut key,
    );

    let unbound = UnboundKey::new(&AES_256_GCM, &key).map_err(|_| {
        CoreError::new(ErrorCode::InternalFailure, "Failed to initialize backup decryption key")
    })?;
    let opening_key = LessSafeKey::new(unbound);
    let nonce = Nonce::assume_unique_for_key(nonce_arr);
    let plaintext = opening_key
        .open_in_place(nonce, Aad::from(BACKUP_AAD), &mut ciphertext)
        .map_err(|_| {
            CoreError::new(
                ErrorCode::Unauthorized,
                "Incorrect backup passphrase or corrupted backup file",
            )
        })?;
    Ok(plaintext.to_vec())
}

fn count_distinct_contracts(db: &BackupDatabaseSnapshot) -> usize {
    if !db.contracts.is_empty() {
        return db.contracts.len();
    }
    let mut ids = BTreeSet::new();
    for r in &db.contract_revisions {
        ids.insert(r.contract_id.as_str());
    }
    ids.len()
}

impl OrcsyncAgent {
    pub(super) async fn dispatch_backup(
        &self,
        req: ManagementRequest,
        actor: &str,
    ) -> Result<ManagementResponse, CoreError> {
        match req {
            ManagementRequest::ExportDatabaseBackup {
                include_history,
                passphrase,
                output_path,
            } => {
                let db_snapshot = self.store.export_database_snapshot(include_history).await?;
                let cur_id = self.identity.read().await.clone();

                let direct_link_local_json = self
                    .credentials
                    .get_secret(CRED_KEY_DIRECT_LINK_LOCAL)
                    .await?
                    .and_then(|b| String::from_utf8(b).ok());

                let mut direct_link_peers_json = BTreeMap::new();
                for peer in &db_snapshot.trusted_peers {
                    if let Ok(pid) = DeviceId::new(peer.device_id.clone()) {
                        if let Some(raw) = self
                            .credentials
                            .get_secret(&direct_peer_cred_key(&pid))
                            .await?
                        {
                            if let Ok(s) = String::from_utf8(raw) {
                                direct_link_peers_json.insert(peer.device_id.clone(), s);
                            }
                        }
                    }
                }

                let trusted_peers_count = db_snapshot.trusted_peers.len();
                let contracts_count = count_distinct_contracts(&db_snapshot);
                let history_entries_count = db_snapshot
                    .history
                    .as_ref()
                    .map(|h| h.archive_entries.len() + h.deliveries.len())
                    .unwrap_or(0);

                let payload = BackupPayload {
                    device_cert_pem: cur_id.cert_pem,
                    device_key_pem: cur_id.private_key_pem,
                    direct_link_local_json,
                    direct_link_peers_json,
                    database: db_snapshot,
                };

                let clean_passphrase = passphrase
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| {
                        CoreError::new(
                            ErrorCode::ValidationError,
                            format!(
                                "A backup passphrase of at least {MIN_BACKUP_PASSPHRASE_CHARS} characters is required to protect your device identity key"
                            ),
                        )
                    })?;
                if clean_passphrase.chars().count() < MIN_BACKUP_PASSPHRASE_CHARS {
                    return Err(CoreError::new(
                        ErrorCode::ValidationError,
                        format!(
                            "Backup passphrase must be at least {MIN_BACKUP_PASSPHRASE_CHARS} characters"
                        ),
                    ));
                }

                let payload_bytes = serde_json::to_vec(&payload).map_err(|e| {
                    CoreError::new(
                        ErrorCode::InternalFailure,
                        format!("Failed to serialize backup payload: {e}"),
                    )
                })?;
                let (salt, nonce, ct) = encrypt_payload(&payload_bytes, clean_passphrase)?;
                let (encrypted, kdf, kdf_iterations, salt_b64, nonce_b64, ciphertext_b64, plain_payload) = (
                    true,
                    Some(BACKUP_KDF_NAME.to_string()),
                    Some(BACKUP_KDF_ITERATIONS),
                    Some(salt),
                    Some(nonce),
                    Some(ct),
                    None,
                );

                let envelope = BackupEnvelope {
                    format_version: BACKUP_FORMAT_VERSION,
                    exported_at: Utc::now(),
                    core_version: crate::CORE_VERSION.to_string(),
                    include_history,
                    encrypted,
                    device_display_name: Some(cur_id.metadata.display_name),
                    trusted_peers_count,
                    contracts_count,
                    history_entries_count,
                    kdf,
                    kdf_iterations,
                    salt_b64,
                    nonce_b64,
                    ciphertext_b64,
                    payload: plain_payload,
                };

                let backup_json = serde_json::to_string_pretty(&envelope).map_err(|e| {
                    CoreError::new(
                        ErrorCode::InternalFailure,
                        format!("Failed to serialize backup bundle: {e}"),
                    )
                })?;

                let clean_output_path = output_path
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);

                let returned_json = if let Some(ref dest_path) = clean_output_path {
                    let dest = std::path::PathBuf::from(dest_path);
                    if let Some(parent) = dest.parent() {
                        if !parent.as_os_str().is_empty() {
                            tokio::fs::create_dir_all(parent).await?;
                        }
                    }
                    let tmp = dest.with_extension(format!(
                        "orcsync.tmp.{}",
                        uuid::Uuid::new_v4().simple()
                    ));
                    {
                        use tokio::io::AsyncWriteExt;
                        let mut opts = tokio::fs::OpenOptions::new();
                        opts.create_new(true).write(true);
                        #[cfg(unix)]
                        {
                            opts.mode(0o600);
                        }
                        let mut f = opts.open(&tmp).await?;
                        #[cfg(unix)]
                        {
                            use std::os::unix::fs::PermissionsExt;
                            let _ = std::fs::set_permissions(
                                &tmp,
                                std::fs::Permissions::from_mode(0o600),
                            );
                        }
                        f.write_all(backup_json.as_bytes()).await?;
                        f.flush().await?;
                        f.sync_all().await?;
                    }
                    tokio::fs::rename(&tmp, &dest).await?;
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        let _ = std::fs::set_permissions(
                            &dest,
                            std::fs::Permissions::from_mode(0o600),
                        );
                    }
                    String::new()
                } else {
                    backup_json
                };

                self.store
                    .append_audit_event(
                        "backup",
                        "export_database_backup",
                        actor,
                        &serde_json::json!({
                            "include_history": include_history,
                            "encrypted": encrypted,
                            "trusted_peers_count": trusted_peers_count,
                            "contracts_count": contracts_count,
                            "history_entries_count": history_entries_count,
                            "wrote_to_file": clean_output_path.is_some(),
                        }),
                    )
                    .await?;
                self.record_runtime_log(
                    "INFO",
                    "backup",
                    format!(
                        "Exported backup (peers={trusted_peers_count}, contracts={contracts_count}, history={include_history}, encrypted={encrypted})"
                    ),
                );

                Ok(ManagementResponse::DatabaseBackupExported {
                    backup_json: returned_json,
                    output_path: clean_output_path,
                    include_history,
                    encrypted,
                    trusted_peers_count,
                    contracts_count,
                    history_entries_count,
                })
            }
            ManagementRequest::ImportDatabaseBackup {
                backup_json,
                input_path,
                passphrase,
            } => {
                let resolved_json = if let Some(path) = input_path
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    let meta = tokio::fs::metadata(path).await.map_err(|e| {
                        CoreError::new(
                            ErrorCode::NotFound,
                            format!("Cannot access backup file: {e}"),
                        )
                    })?;
                    if meta.len() as usize > MAX_BACKUP_JSON_BYTES {
                        return Err(CoreError::new(
                            ErrorCode::ValidationError,
                            "Backup file exceeds maximum supported size (60 MiB)",
                        ));
                    }
                    tokio::fs::read_to_string(path).await.map_err(|e| {
                        CoreError::new(
                            ErrorCode::ValidationError,
                            format!("Failed to read backup file as UTF-8: {e}"),
                        )
                    })?
                } else {
                    backup_json.ok_or_else(|| {
                        CoreError::new(
                            ErrorCode::ValidationError,
                            "Provide either backup_json or input_path to import a backup",
                        )
                    })?
                };
                if resolved_json.len() > MAX_BACKUP_JSON_BYTES {
                    return Err(CoreError::new(
                        ErrorCode::ValidationError,
                        "Backup file exceeds maximum supported size (60 MiB)",
                    ));
                }
                let envelope: BackupEnvelope = serde_json::from_str(&resolved_json).map_err(|e| {
                    CoreError::new(
                        ErrorCode::ValidationError,
                        format!("Invalid ORCSync backup file: {e}"),
                    )
                })?;
                if envelope.format_version != BACKUP_FORMAT_VERSION {
                    return Err(CoreError::new(
                        ErrorCode::ValidationError,
                        format!(
                            "Unsupported backup format version {}",
                            envelope.format_version
                        ),
                    ));
                }

                let payload: BackupPayload = if envelope.encrypted {
                    let pass = passphrase
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .ok_or_else(|| {
                            CoreError::new(
                                ErrorCode::Unauthorized,
                                "This backup is encrypted — please enter the backup passphrase",
                            )
                        })?;
                    let salt = envelope.salt_b64.as_deref().ok_or_else(|| {
                        CoreError::new(ErrorCode::ValidationError, "Encrypted backup missing salt")
                    })?;
                    let nonce = envelope.nonce_b64.as_deref().ok_or_else(|| {
                        CoreError::new(ErrorCode::ValidationError, "Encrypted backup missing nonce")
                    })?;
                    let ct = envelope.ciphertext_b64.as_deref().ok_or_else(|| {
                        CoreError::new(
                            ErrorCode::ValidationError,
                            "Encrypted backup missing ciphertext",
                        )
                    })?;
                    let iterations = envelope.kdf_iterations.unwrap_or(BACKUP_KDF_ITERATIONS);
                    let plain_bytes = decrypt_payload(salt, nonce, ct, pass, iterations)?;
                    serde_json::from_slice(&plain_bytes).map_err(|e| {
                        CoreError::new(
                            ErrorCode::ValidationError,
                            format!("Corrupt decrypted backup payload: {e}"),
                        )
                    })?
                } else {
                    envelope.payload.ok_or_else(|| {
                        CoreError::new(
                            ErrorCode::ValidationError,
                            "Unencrypted backup file is missing payload",
                        )
                    })?
                };

                // Validate node identity & keypair before modifying local state.
                let node_identity_row = payload
                    .database
                    .node_settings
                    .iter()
                    .find(|s| s.key == "node_identity")
                    .ok_or_else(|| {
                        CoreError::new(
                            ErrorCode::ValidationError,
                            "Backup is missing local device identity metadata",
                        )
                    })?;
                let meta: NodeIdentityMetadata = serde_json::from_str(&node_identity_row.value_json)
                    .map_err(|e| {
                        CoreError::new(
                            ErrorCode::ValidationError,
                            format!("Invalid device identity metadata in backup: {e}"),
                        )
                    })?;
                let computed_fp = certificate_pem_fingerprint_blake3(&payload.device_cert_pem)?;
                if !computed_fp.eq_ignore_ascii_case(&meta.cert_fingerprint_blake3) {
                    return Err(CoreError::new(
                        ErrorCode::ValidationError,
                        "Backup device certificate does not match identity fingerprint",
                    ));
                }
                let _ = parse_private_key_from_pem(&payload.device_key_pem)?;

                for peer in &payload.database.trusted_peers {
                    let _ = DeviceId::new(peer.device_id.clone())?;
                    let peer_fp = certificate_pem_fingerprint_blake3(&peer.cert_pem)?;
                    if !peer_fp.eq_ignore_ascii_case(&peer.cert_fingerprint_blake3) {
                        return Err(CoreError::new(
                            ErrorCode::ValidationError,
                            format!(
                                "Peer {} certificate fingerprint mismatch in backup",
                                peer.display_name
                            ),
                        ));
                    }
                }
                for rec in &payload.database.contracts {
                    let _ = ContractId::new(rec.contract_id.clone())?;
                    let _ = DeviceId::new(rec.source_device_id.clone())?;
                    let _ = DeviceId::new(rec.target_device_id.clone())?;
                }
                for rev in &payload.database.contract_revisions {
                    let _ = ContractId::new(rev.contract_id.clone())?;
                    let _ = DeviceId::new(rev.source_device_id.clone())?;
                    let _ = DeviceId::new(rev.target_device_id.clone())?;
                }

                if self.migration_coordinator.is_any_migrating().await {
                    return Err(CoreError::new(
                        ErrorCode::Conflict,
                        "Cannot import backup while a folder reorganization is in progress",
                    ));
                }

                // Stop active transfers and serialize against target commits.
                self.cancel_active_transfers();
                let _gate = self.archive.commit_revocation_gate().lock().await;

                let prev_peers = self.store.list_trusted_peers().await.unwrap_or_default();

                // Restore SQLite state atomically.
                let history_entries_count = self
                    .store
                    .restore_database_snapshot(&payload.database)
                    .await?;

                // Restore device credentials + Direct Link credentials.
                self.identity_mgr
                    .restore_identity_credentials(&payload.device_cert_pem, &payload.device_key_pem)
                    .await?;

                if let Some(ref dl_local) = payload.direct_link_local_json {
                    self.credentials
                        .put_secret(CRED_KEY_DIRECT_LINK_LOCAL, dl_local.as_bytes())
                        .await?;
                } else {
                    let _ = self.credentials.delete_secret(CRED_KEY_DIRECT_LINK_LOCAL).await;
                }

                for old_peer in prev_peers {
                    let _ = self
                        .credentials
                        .delete_secret(&direct_peer_cred_key(&old_peer.device_id))
                        .await;
                }
                for (pid_str, raw_json) in &payload.direct_link_peers_json {
                    if let Ok(pid) = DeviceId::new(pid_str.clone()) {
                        self.credentials
                            .put_secret(&direct_peer_cred_key(&pid), raw_json.as_bytes())
                            .await?;
                    }
                }

                // Refresh in-memory OrcsyncAgent state to match restored identity & settings.
                let new_identity = DeviceIdentity {
                    metadata: meta.clone(),
                    cert_pem: payload.device_cert_pem,
                    private_key_pem: payload.device_key_pem,
                };
                *self.identity.write().await = new_identity;
                self.ephemeral_peer_endpoints.write().await.clear();

                // Rebuild local_source_paths & source_adapters from restored node_settings.
                let persisted_paths: BTreeMap<CollectionId, String> = self
                    .store
                    .get_node_setting(SETTING_KEY_LOCAL_SOURCE_PATHS)
                    .await?
                    .unwrap_or_default();
                let saf_bridge = self.saf_bridge.read().await.clone();
                let mut new_adapters: BTreeMap<CollectionId, Arc<dyn SourceAdapter>> = BTreeMap::new();
                for (col_id, path_str) in &persisted_paths {
                    if path_str.starts_with("content://") {
                        if let Some(ref bridge) = saf_bridge {
                            new_adapters.insert(
                                col_id.clone(),
                                Arc::new(AndroidSafSourceAdapter::new(path_str.clone(), bridge.clone())),
                            );
                        }
                    } else {
                        new_adapters.insert(
                            col_id.clone(),
                            Arc::new(LocalFilesystemSourceAdapter::new(path_str)),
                        );
                    }
                }
                *self.source_adapters.write().await = new_adapters;
                *self.local_source_paths.write().await = persisted_paths;

                // Refresh default destination adapter (clear incompatible cross-platform default on Android SAF-only).
                let restored_default: Option<String> = self
                    .store
                    .get_node_setting::<Option<String>>(SETTING_KEY_DEFAULT_DESTINATION_ROOT)
                    .await?
                    .flatten();
                match restored_default
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    Some(root) if self.require_saf_targets_only && !root.starts_with("content://") => {
                        let _ = self
                            .store
                            .set_node_setting(
                                SETTING_KEY_DEFAULT_DESTINATION_ROOT,
                                &Option::<String>::None,
                            )
                            .await;
                        self.archive.set_default_target_adapter(Arc::new(
                            LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
                                &self.fallback_archive_dir,
                            ),
                        ));
                    }
                    Some(root) => {
                        if let Ok(adapter) = self.archive.adapter_for_root(root).await {
                            self.archive.set_default_target_adapter(adapter);
                        }
                    }
                    None => {
                        self.archive.set_default_target_adapter(Arc::new(
                            LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
                                &self.fallback_archive_dir,
                            ),
                        ));
                    }
                }

                let _ = self
                    .store
                    .backfill_open_sync_feed_items(&meta.device_id)
                    .await;

                let trusted_peers_count = payload.database.trusted_peers.len();
                let contracts_count = count_distinct_contracts(&payload.database);
                let include_history = payload.database.history.is_some();

                self.store
                    .append_audit_event(
                        "backup",
                        "import_database_backup",
                        actor,
                        &serde_json::json!({
                            "device_id": meta.device_id.as_str(),
                            "include_history": include_history,
                            "trusted_peers_count": trusted_peers_count,
                            "contracts_count": contracts_count,
                            "history_entries_count": history_entries_count,
                        }),
                    )
                    .await?;
                self.record_runtime_log(
                    "INFO",
                    "backup",
                    format!(
                        "Imported backup for {} (peers={trusted_peers_count}, contracts={contracts_count}, history={include_history})",
                        meta.display_name
                    ),
                );
                self.emit_event("backup", "database_backup_imported");

                Ok(ManagementResponse::DatabaseBackupImported {
                    device_id: meta.device_id,
                    display_name: meta.display_name,
                    include_history,
                    trusted_peers_count,
                    contracts_count,
                    history_entries_count,
                })
            }
            _ => unreachable!("non-backup request routed to dispatch_backup"),
        }
    }
}
