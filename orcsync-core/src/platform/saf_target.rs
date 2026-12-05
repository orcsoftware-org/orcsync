use super::local_target::sync_directory_if_supported;
use super::traits::{
    DurableRecoveryRecord, PublishedFileStat, SameFsMoveOutcome, TargetAdapter, TargetCapabilities,
    TargetMigrationCapabilities,
};
use super::{validate_relative_logical_path, RESERVED_INTERNAL_NAMESPACE};
use crate::domain::{
    ContentDigest, CoreError, DurabilityGuarantee, ErrorCode, StreamingHasher, TargetNamingPolicy,
    TargetPlatform,
};
use crate::saf_bridge::SafTargetMoveOutcome;
use async_trait::async_trait;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncSeekExt, AsyncWriteExt};

/// Android Storage Access Framework (SAF) receiver target adapter (ADR-0003 D2).
///
/// Stages incoming bytes and durable recovery sidecars in fast app-private POSIX storage
/// (`local_staging_root`, `local_recovery_root`) and publishes verified files into the user's
/// chosen SAF `content://` folder via `AndroidSafTargetBridge`, with mandatory read-back BLAKE3
/// verification before commit.
pub struct AndroidSafTargetAdapter {
    root_uri: String,
    root_hash: String,
    bridge: Arc<dyn crate::saf_bridge::AndroidSafTargetBridge>,
    local_staging_root: PathBuf,
    local_recovery_root: PathBuf,
    capabilities: TargetCapabilities,
}

impl AndroidSafTargetAdapter {
    pub fn new(
        root_uri: impl Into<String>,
        bridge: Arc<dyn crate::saf_bridge::AndroidSafTargetBridge>,
        local_staging_root: impl Into<PathBuf>,
        local_recovery_root: impl Into<PathBuf>,
        check: &crate::saf_bridge::SafTargetCheckResult,
    ) -> Self {
        let root_uri = root_uri.into();
        let root_hash = blake3::hash(root_uri.as_bytes()).to_hex()[..16].to_string();
        let mut guarantees = BTreeSet::new();
        guarantees.insert(DurabilityGuarantee::ReadBackVerified);
        if check.writable {
            guarantees.insert(DurabilityGuarantee::PowerLossDurable);
        }
        if check.supports_rename {
            guarantees.insert(DurabilityGuarantee::AtomicVisibility);
        }
        let capabilities = TargetCapabilities {
            guarantees,
            naming_policy: TargetNamingPolicy::default(),
            supports_resumable_staging: true,
            platform: TargetPlatform::Android,
            migration: TargetMigrationCapabilities {
                supports_same_fs_hardlink_move: false,
                supports_atomic_noreplace_rename: check.supports_move,
                supports_empty_dir_prune: true,
            },
        };
        Self {
            root_uri,
            root_hash,
            bridge,
            local_staging_root: local_staging_root.into(),
            local_recovery_root: local_recovery_root.into(),
            capabilities,
        }
    }

    fn staging_dir(&self) -> PathBuf {
        self.local_staging_root.join(&self.root_hash)
    }

    fn recovery_dir(&self) -> PathBuf {
        self.local_recovery_root.join(&self.root_hash)
    }

    fn staging_path(&self, staging_id: &str) -> Result<PathBuf, CoreError> {
        validate_relative_logical_path(staging_id)?;
        Ok(self.staging_dir().join(format!("{staging_id}.part")))
    }

    async fn read_back_and_verify_saf(
        &self,
        routed_relative_path: &str,
        expected_len: u64,
        expected_digest: &ContentDigest,
    ) -> Result<bool, CoreError> {
        let reader = match self
            .bridge
            .target_read_stream(&self.root_uri, routed_relative_path, 0)
            .await
        {
            Ok(r) => r,
            Err(e) if e.code == ErrorCode::NotFound => return Ok(false),
            Err(e) => return Err(e),
        };
        Self::verify_reader_digest(reader, expected_len, expected_digest).await
    }

    async fn read_back_and_verify_saf_doc_uri(
        &self,
        routed_relative_path: &str,
        doc_uri: &str,
        expected_len: u64,
        expected_digest: &ContentDigest,
    ) -> Result<bool, CoreError> {
        let reader = match self
            .bridge
            .target_read_doc_stream(&self.root_uri, routed_relative_path, doc_uri)
            .await
        {
            Ok(r) => r,
            Err(e) if e.code == ErrorCode::NotFound => return Ok(false),
            Err(e) => return Err(e),
        };
        Self::verify_reader_digest(reader, expected_len, expected_digest).await
    }

    async fn verify_reader_digest(
        mut reader: Box<dyn AsyncRead + Unpin + Send>,
        expected_len: u64,
        expected_digest: &ContentDigest,
    ) -> Result<bool, CoreError> {
        let mut hasher = StreamingHasher::new();
        let buf_len = (expected_len as usize).clamp(4096, 256 * 1024);
        let mut buf = vec![0u8; buf_len];
        let mut total = 0u64;
        loop {
            let n = reader.read(&mut buf).await?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            total = total.saturating_add(n as u64);
            if total > expected_len {
                return Ok(false);
            }
        }
        if total != expected_len {
            return Ok(false);
        }
        let (actual_digest, _) = hasher.finalize();
        Ok(&actual_digest == expected_digest)
    }
}

#[async_trait]
impl TargetAdapter for AndroidSafTargetAdapter {
    fn adapter_kind(&self) -> &'static str {
        "android_saf_target"
    }

    fn capabilities(&self) -> TargetCapabilities {
        self.capabilities.clone()
    }

    fn root_path(&self) -> Option<PathBuf> {
        None
    }

    fn root_identifier(&self) -> String {
        self.root_uri.clone()
    }

    async fn available_space_bytes(&self) -> Result<Option<u64>, CoreError> {
        let check = self.bridge.target_check(&self.root_uri).await?;
        Ok(check.available_bytes)
    }

    async fn prepare_staging(&self, staging_id: &str) -> Result<u64, CoreError> {
        tokio::fs::create_dir_all(self.staging_dir()).await?;
        let path = self.staging_path(staging_id)?;
        match tokio::fs::metadata(&path).await {
            Ok(meta) => Ok(meta.len()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let _ = tokio::fs::File::create(&path).await?;
                Ok(0)
            }
            Err(e) => Err(CoreError::from(e)),
        }
    }

    async fn append_staging_chunk(
        &self,
        staging_id: &str,
        expected_offset: u64,
        bytes: &[u8],
    ) -> Result<u64, CoreError> {
        tokio::fs::create_dir_all(self.staging_dir()).await?;
        let path = self.staging_path(staging_id)?;
        let mut file = tokio::fs::OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .open(&path)
            .await?;
        let current_len = file.metadata().await?.len();
        if current_len != expected_offset {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                format!(
                    "Staging offset mismatch for {staging_id}: expected={expected_offset}, actual={current_len}"
                ),
            ));
        }
        file.seek(std::io::SeekFrom::Start(expected_offset)).await?;
        file.write_all(bytes).await?;
        file.flush().await?;
        Ok(expected_offset + bytes.len() as u64)
    }

    async fn open_staging_writer(
        &self,
        staging_id: &str,
        expected_offset: u64,
        _incoming_len: u64,
    ) -> Result<Option<tokio::fs::File>, CoreError> {
        tokio::fs::create_dir_all(self.staging_dir()).await?;
        let path = self.staging_path(staging_id)?;
        let mut file = tokio::fs::OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .open(&path)
            .await?;
        let current_len = file.metadata().await?.len();
        if current_len != expected_offset {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                format!(
                    "Staging offset mismatch for {staging_id}: expected={expected_offset}, actual={current_len}"
                ),
            ));
        }
        file.seek(std::io::SeekFrom::Start(expected_offset)).await?;
        Ok(Some(file))
    }

    async fn verify_staging(
        &self,
        staging_id: &str,
        expected_len: u64,
        expected_digest: &ContentDigest,
        durable: bool,
    ) -> Result<(), CoreError> {
        let path = self.staging_path(staging_id)?;
        let mut file = tokio::fs::OpenOptions::new()
            .read(true)
            .write(durable)
            .open(&path)
            .await?;
        if durable {
            file.sync_all().await?;
        }
        let mut hasher = StreamingHasher::new();
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            let n = file.read(&mut buf).await?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        let (actual_digest, actual_len) = hasher.finalize();
        if actual_len != expected_len {
            return Err(CoreError::new(
                ErrorCode::IntegrityFailure,
                format!(
                    "Staged byte length mismatch: expected={expected_len}, actual={actual_len}"
                ),
            ));
        }
        if &actual_digest != expected_digest {
            return Err(CoreError::new(
                ErrorCode::IntegrityFailure,
                format!(
                    "Staged digest mismatch: expected={expected_digest}, actual={actual_digest}"
                ),
            ));
        }
        Ok(())
    }

    async fn write_recovery_record(
        &self,
        record: &DurableRecoveryRecord,
        durable: bool,
    ) -> Result<String, CoreError> {
        let rec_dir = self.recovery_dir();
        tokio::fs::create_dir_all(&rec_dir).await?;
        let file_name = format!("{}.json", record.archive_entry_id);
        let tmp_name = format!("{}.json.tmp", record.archive_entry_id);
        let final_path = rec_dir.join(&file_name);
        let tmp_path = rec_dir.join(&tmp_name);

        let payload = serde_json::to_vec_pretty(record).map_err(|e| {
            CoreError::new(
                ErrorCode::InternalFailure,
                format!("Recovery record serialization failed: {e}"),
            )
        })?;
        let mut f = tokio::fs::File::create(&tmp_path).await?;
        f.write_all(&payload).await?;
        f.flush().await?;
        if durable {
            f.sync_all().await?;
        }
        drop(f);
        tokio::fs::rename(&tmp_path, &final_path).await?;
        if durable {
            sync_directory_if_supported(&rec_dir).await?;
        }
        Ok(format!(
            "{}/recovery/{}/{file_name}",
            RESERVED_INTERNAL_NAMESPACE, self.root_hash
        ))
    }

    async fn publish_staged(
        &self,
        staging_id: &str,
        routed_relative_path: &str,
        expected_len: u64,
        expected_digest: &ContentDigest,
        required_guarantees: &BTreeSet<DurabilityGuarantee>,
    ) -> Result<(), CoreError> {
        self.verify_guarantees(required_guarantees)?;
        validate_relative_logical_path(routed_relative_path)?;

        // Check if target already exists in SAF (idempotent match vs conflict)
        if let Some(existing) = self
            .bridge
            .target_stat(&self.root_uri, routed_relative_path)
            .await?
        {
            if !existing.is_dir
                && existing.byte_len == expected_len
                && self
                    .read_back_and_verify_saf(routed_relative_path, expected_len, expected_digest)
                    .await?
            {
                let _ = self.remove_staging(staging_id).await;
                return Ok(());
            }
            return Err(CoreError::new(
                ErrorCode::Conflict,
                format!(
                    "Target SAF path '{routed_relative_path}' already exists with different content"
                ),
            ));
        }

        let staging_path = self.staging_path(staging_id)?;
        let atomic = self
            .capabilities
            .guarantees
            .contains(&DurabilityGuarantee::AtomicVisibility);
        let durable = required_guarantees.contains(&DurabilityGuarantee::PowerLossDurable);

        let doc_uri = match self
            .bridge
            .target_write_from_file(
                &self.root_uri,
                routed_relative_path,
                &staging_path,
                expected_len,
                "application/octet-stream",
                atomic,
                durable,
            )
            .await
        {
            Ok(uri) => uri,
            Err(e) if e.code == ErrorCode::Conflict => {
                // Re-check for idempotent concurrent match
                if self
                    .read_back_and_verify_saf(routed_relative_path, expected_len, expected_digest)
                    .await?
                {
                    let _ = self.remove_staging(staging_id).await;
                    return Ok(());
                }
                return Err(e);
            }
            Err(e) => return Err(e),
        };

        // Mandatory read-back BLAKE3 verification before SQLite commit/ACK (ADR-0003 D2.2).
        // Uses the returned `doc_uri` directly to skip redundant SAF directory/child lookups.
        let verified = self
            .read_back_and_verify_saf_doc_uri(
                routed_relative_path,
                &doc_uri,
                expected_len,
                expected_digest,
            )
            .await?;
        if !verified {
            let _ = self
                .bridge
                .target_delete_file(&self.root_uri, routed_relative_path)
                .await;
            return Err(CoreError::new(
                ErrorCode::IntegrityFailure,
                format!(
                    "Published Android SAF file '{routed_relative_path}' failed read-back BLAKE3 verification"
                ),
            ));
        }

        let _ = self.remove_staging(staging_id).await;
        Ok(())
    }

    async fn publish_staged_replace(
        &self,
        staging_id: &str,
        routed_relative_path: &str,
        expected_len: u64,
        expected_digest: &ContentDigest,
        required_guarantees: &BTreeSet<DurabilityGuarantee>,
    ) -> Result<(), CoreError> {
        self.verify_guarantees(required_guarantees)?;
        validate_relative_logical_path(routed_relative_path)?;
        if !self.capabilities.migration.supports_atomic_noreplace_rename {
            return Err(CoreError::new(
                ErrorCode::UnsupportedCapability,
                "Android SAF provider does not support rename required for safe replacement",
            ));
        }

        let staging_path = self.staging_path(staging_id)?;
        let durable = required_guarantees.contains(&DurabilityGuarantee::PowerLossDurable);
        let doc_uri = self
            .bridge
            .target_write_replace_from_file(
                &self.root_uri,
                routed_relative_path,
                &staging_path,
                expected_len,
                "application/octet-stream",
                durable,
            )
            .await?;

        let verified = self
            .read_back_and_verify_saf_doc_uri(
                routed_relative_path,
                &doc_uri,
                expected_len,
                expected_digest,
            )
            .await?;
        if !verified {
            return Err(CoreError::new(
                ErrorCode::IntegrityFailure,
                format!(
                    "Replaced Android SAF file '{routed_relative_path}' failed read-back BLAKE3 verification"
                ),
            ));
        }
        let _ = self.remove_staging(staging_id).await;
        Ok(())
    }

    async fn rename_published_noreplace(
        &self,
        src_relative_path: &str,
        dst_relative_path: &str,
        _durable: bool,
    ) -> Result<(), CoreError> {
        validate_relative_logical_path(src_relative_path)?;
        validate_relative_logical_path(dst_relative_path)?;
        if !self.capabilities.migration.supports_atomic_noreplace_rename {
            return Err(CoreError::new(
                ErrorCode::UnsupportedCapability,
                "Android SAF provider does not support rename",
            ));
        }
        match self
            .bridge
            .target_move(&self.root_uri, src_relative_path, dst_relative_path)
            .await?
        {
            SafTargetMoveOutcome::Moved => Ok(()),
            SafTargetMoveOutcome::TargetExists => Err(CoreError::new(
                ErrorCode::Conflict,
                format!("Target SAF archive path '{dst_relative_path}' already exists"),
            )),
            SafTargetMoveOutcome::Unsupported => Err(CoreError::new(
                ErrorCode::UnsupportedCapability,
                "Android SAF provider rejected renameDocument",
            )),
        }
    }

    async fn publish_local_file(
        &self,
        local_src_path: &Path,
        routed_relative_path: &str,
        expected_len: u64,
        expected_digest: &ContentDigest,
        required_guarantees: &BTreeSet<DurabilityGuarantee>,
    ) -> Result<bool, CoreError> {
        self.verify_guarantees(required_guarantees)?;
        validate_relative_logical_path(routed_relative_path)?;

        let atomic = self
            .capabilities
            .guarantees
            .contains(&DurabilityGuarantee::AtomicVisibility);
        let durable = required_guarantees.contains(&DurabilityGuarantee::PowerLossDurable);

        // Stream directly from the already-verified local POSIX file to SAF without copying
        // into `staging_saf/` or issuing a redundant pre-stat HTTP round-trip (`/target/write`
        // enforces non-overwriting 409 Conflict atomically).
        let doc_uri = match self
            .bridge
            .target_write_from_file(
                &self.root_uri,
                routed_relative_path,
                local_src_path,
                expected_len,
                "application/octet-stream",
                atomic,
                durable,
            )
            .await
        {
            Ok(uri) => uri,
            Err(e) if e.code == ErrorCode::Conflict => {
                if self
                    .read_back_and_verify_saf(routed_relative_path, expected_len, expected_digest)
                    .await?
                {
                    return Ok(true);
                }
                return Err(e);
            }
            Err(e) => return Err(e),
        };

        let verified = self
            .read_back_and_verify_saf_doc_uri(
                routed_relative_path,
                &doc_uri,
                expected_len,
                expected_digest,
            )
            .await?;
        if !verified {
            let _ = self
                .bridge
                .target_delete_file(&self.root_uri, routed_relative_path)
                .await;
            return Err(CoreError::new(
                ErrorCode::IntegrityFailure,
                format!(
                    "Published Android SAF file '{routed_relative_path}' failed read-back BLAKE3 verification"
                ),
            ));
        }
        Ok(true)
    }

    async fn sync_recovery_dir(&self) -> Result<(), CoreError> {
        let rec_dir = self.recovery_dir();
        if rec_dir.exists() {
            sync_directory_if_supported(&rec_dir).await?;
        }
        Ok(())
    }

    async fn read_published_bytes(&self, routed_relative_path: &str) -> Result<Vec<u8>, CoreError> {
        validate_relative_logical_path(routed_relative_path)?;
        let mut reader = self
            .bridge
            .target_read_stream(&self.root_uri, routed_relative_path, 0)
            .await?;
        let mut out = Vec::new();
        reader.read_to_end(&mut out).await?;
        Ok(out)
    }

    async fn open_published_read_stream(
        &self,
        routed_relative_path: &str,
    ) -> Result<Box<dyn AsyncRead + Unpin + Send>, CoreError> {
        validate_relative_logical_path(routed_relative_path)?;
        self.bridge
            .target_read_stream(&self.root_uri, routed_relative_path, 0)
            .await
    }

    async fn verify_published(
        &self,
        routed_relative_path: &str,
        expected_len: u64,
        expected_digest: &ContentDigest,
    ) -> Result<bool, CoreError> {
        validate_relative_logical_path(routed_relative_path)?;
        let Some(st) = self
            .bridge
            .target_stat(&self.root_uri, routed_relative_path)
            .await?
        else {
            return Ok(false);
        };
        if st.is_dir || st.byte_len != expected_len {
            return Ok(false);
        }
        self.read_back_and_verify_saf(routed_relative_path, expected_len, expected_digest)
            .await
    }

    async fn list_recovery_records(&self) -> Result<Vec<DurableRecoveryRecord>, CoreError> {
        self.list_recovery_records_excluding(&std::collections::HashSet::new())
            .await
    }

    async fn list_recovery_records_excluding(
        &self,
        existing_ids: &std::collections::HashSet<String>,
    ) -> Result<Vec<DurableRecoveryRecord>, CoreError> {
        let rec_dir = self.recovery_dir();
        if !rec_dir.exists() {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        let mut rd = tokio::fs::read_dir(&rec_dir).await?;
        while let Some(entry) = rd.next_entry().await? {
            let p = entry.path();
            if p.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                if existing_ids.contains(stem) {
                    continue;
                }
            }
            if let Ok(bytes) = tokio::fs::read(&p).await {
                if let Ok(rec) = serde_json::from_slice::<DurableRecoveryRecord>(&bytes) {
                    if !existing_ids.contains(&rec.archive_entry_id) {
                        out.push(rec);
                    }
                }
            }
        }
        Ok(out)
    }

    async fn remove_staging(&self, staging_id: &str) -> Result<(), CoreError> {
        let path = self.staging_path(staging_id)?;
        match tokio::fs::remove_file(&path).await {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(CoreError::from(e)),
        }
    }

    async fn stat_published(
        &self,
        routed_relative_path: &str,
    ) -> Result<Option<PublishedFileStat>, CoreError> {
        validate_relative_logical_path(routed_relative_path)?;
        let Some(st) = self
            .bridge
            .target_stat(&self.root_uri, routed_relative_path)
            .await?
        else {
            return Ok(None);
        };
        Ok(Some(PublishedFileStat {
            byte_len: st.byte_len,
            is_symlink: false,
            is_regular_file: !st.is_dir,
            dev_ino: None,
        }))
    }

    async fn remove_recovery_record(&self, archive_entry_id: &str) -> Result<(), CoreError> {
        let p = self
            .recovery_dir()
            .join(format!("{archive_entry_id}.json"));
        match tokio::fs::remove_file(&p).await {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(CoreError::from(e)),
        }
    }

    async fn remove_verified_published(
        &self,
        routed_relative_path: &str,
        expected_len: u64,
        _expected_dev_ino: Option<(u64, u64)>,
    ) -> Result<bool, CoreError> {
        validate_relative_logical_path(routed_relative_path)?;
        let Some(st) = self
            .bridge
            .target_stat(&self.root_uri, routed_relative_path)
            .await?
        else {
            return Ok(false);
        };
        if st.is_dir || st.byte_len != expected_len {
            return Ok(false);
        }
        self.bridge
            .target_delete_file(&self.root_uri, routed_relative_path)
            .await
    }

    async fn try_same_root_move(
        &self,
        src_rel: &str,
        dst_rel: &str,
    ) -> Result<SameFsMoveOutcome, CoreError> {
        validate_relative_logical_path(src_rel)?;
        validate_relative_logical_path(dst_rel)?;
        match self
            .bridge
            .target_move(&self.root_uri, src_rel, dst_rel)
            .await?
        {
            crate::saf_bridge::SafTargetMoveOutcome::Moved => Ok(SameFsMoveOutcome::RenamedInPlace),
            crate::saf_bridge::SafTargetMoveOutcome::TargetExists => {
                Ok(SameFsMoveOutcome::TargetExists)
            }
            crate::saf_bridge::SafTargetMoveOutcome::Unsupported => {
                Ok(SameFsMoveOutcome::NeedsCrossFsCopy)
            }
        }
    }

    async fn prune_empty_parents(&self, removed_relative_paths: &[String]) -> Result<u64, CoreError> {
        let mut dirs: BTreeSet<String> = BTreeSet::new();
        for rel in removed_relative_paths {
            let mut cur = rel.as_str();
            while let Some((parent, _)) = cur.rsplit_once('/') {
                if parent.is_empty() {
                    break;
                }
                dirs.insert(parent.to_string());
                cur = parent;
            }
        }
        // Sort deepest directories first so child dirs are pruned before their parents
        let mut ordered: Vec<String> = dirs.into_iter().collect();
        ordered.sort_by(|a, b| {
            let da = a.matches('/').count();
            let db = b.matches('/').count();
            db.cmp(&da).then_with(|| b.cmp(a))
        });

        let mut pruned = 0u64;
        for dir_rel in ordered {
            if self
                .bridge
                .target_delete_empty_dir(&self.root_uri, &dir_rel)
                .await
                .unwrap_or(false)
            {
                pruned += 1;
            }
        }
        Ok(pruned)
    }
}
