use super::traits::{
    DurableRecoveryRecord, PublicationFaultPoint, PublishedFileStat, SameFsMoveOutcome,
    TargetAdapter, TargetCapabilities, TargetMigrationCapabilities,
};
use super::{validate_relative_logical_path, RESERVED_INTERNAL_NAMESPACE};
use crate::domain::{
    ContentDigest, CoreError, ErrorCode, StreamingHasher, TargetNamingPolicy, TargetPlatform,
};
use async_trait::async_trait;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::sync::RwLock;

/// Ordinary filesystem target adapter supporting staging, atomic visibility, fsync durability, and sidecar recovery records.
pub struct LocalFilesystemTargetAdapter {
    root: PathBuf,
    capabilities: TargetCapabilities,
    capacity_override: Arc<RwLock<Option<u64>>>,
    fault_point: Arc<RwLock<Option<PublicationFaultPoint>>>,
}

impl LocalFilesystemTargetAdapter {
    pub fn new(root: impl Into<PathBuf>, capabilities: TargetCapabilities) -> Self {
        Self {
            root: root.into(),
            capabilities,
            capacity_override: Arc::new(RwLock::new(None)),
            fault_point: Arc::new(RwLock::new(None)),
        }
    }

    pub fn with_default_desktop_capabilities(root: impl Into<PathBuf>) -> Self {
        Self::new(
            root,
            TargetCapabilities {
                supports_atomic_visibility: true,
                supports_durable_sync: true,
                naming_policy: TargetNamingPolicy::default(),
                supports_resumable_staging: true,
                platform: TargetPlatform::current(),
                migration: TargetMigrationCapabilities {
                    supports_same_fs_hardlink_move: cfg!(unix),
                    supports_atomic_noreplace_rename: cfg!(target_os = "linux"),
                    supports_empty_dir_prune: true,
                },
            },
        )
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub async fn set_capacity_override(&self, bytes: Option<u64>) {
        *self.capacity_override.write().await = bytes;
    }

    pub async fn set_fault_point(&self, fault: Option<PublicationFaultPoint>) {
        *self.fault_point.write().await = fault;
    }

    pub fn staging_dir(&self) -> PathBuf {
        self.root.join(RESERVED_INTERNAL_NAMESPACE).join("staging")
    }

    pub fn recovery_dir(&self) -> PathBuf {
        self.root.join(RESERVED_INTERNAL_NAMESPACE).join("recovery")
    }

    pub fn staging_file_path(&self, staging_id: &str) -> Result<PathBuf, CoreError> {
        crate::domain::validate_identifier(staging_id, "staging_id")?;
        Ok(self.staging_dir().join(format!("{staging_id}.part")))
    }

    pub fn recovery_file_path(&self, archive_entry_id: &str) -> Result<PathBuf, CoreError> {
        crate::domain::validate_identifier(archive_entry_id, "archive_entry_id")?;
        Ok(self.recovery_dir().join(format!("{archive_entry_id}.json")))
    }

    pub fn resolve_publish_path(&self, routed_relative_path: &str) -> Result<PathBuf, CoreError> {
        validate_relative_logical_path(routed_relative_path)?;
        if routed_relative_path == RESERVED_INTERNAL_NAMESPACE
            || routed_relative_path.starts_with(&format!("{RESERVED_INTERNAL_NAMESPACE}/"))
        {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                "Target routed path cannot target reserved internal namespace",
            ));
        }
        let mut full = self.root.clone();
        for seg in routed_relative_path.split('/') {
            if seg == RESERVED_INTERNAL_NAMESPACE {
                return Err(CoreError::new(
                    ErrorCode::ValidationError,
                    "Target routed path segment collides with reserved internal namespace",
                ));
            }
            full.push(seg);
        }
        Ok(full)
    }

    /// Walks every existing path component from `self.root` down through `routed_relative_path`
    /// using `symlink_metadata`, rejecting any symbolic link so received files can never escape
    /// the destination folder (ADR-0010 D6).
    async fn ensure_no_symlink_components(&self, routed_relative_path: &str) -> Result<(), CoreError> {
        if let Ok(root_meta) = tokio::fs::symlink_metadata(&self.root).await {
            if root_meta.file_type().is_symlink() {
                return Err(CoreError::new(
                    ErrorCode::ValidationError,
                    "Destination root cannot be a symbolic link",
                ));
            }
        }
        let mut cursor = self.root.clone();
        let segments: Vec<&str> = routed_relative_path.split('/').collect();
        for (idx, seg) in segments.iter().enumerate() {
            cursor.push(seg);
            match tokio::fs::symlink_metadata(&cursor).await {
                Ok(meta) => {
                    if meta.file_type().is_symlink() {
                        return Err(CoreError::new(
                            ErrorCode::ValidationError,
                            "Destination path contains a symbolic link and cannot be used to save received files",
                        ));
                    }
                    if idx + 1 < segments.len() && !meta.is_dir() {
                        return Err(CoreError::new(
                            ErrorCode::Conflict,
                            "Destination parent path component is not a directory",
                        ));
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
                Err(e) => return Err(CoreError::from(e)),
            }
        }
        Ok(())
    }
}

pub async fn sync_directory_if_supported(dir: &Path) -> Result<(), CoreError> {
    #[cfg(unix)]
    {
        let f = tokio::fs::File::open(dir).await?;
        f.sync_all().await?;
    }
    #[cfg(not(unix))]
    {
        let _ = dir;
    }
    Ok(())
}

/// Queries actual OS available space (in bytes) for the filesystem containing `path`
/// (walking up to the nearest existing ancestor if `path` does not exist yet).
pub fn os_available_space_bytes(path: &Path) -> Option<u64> {
    #[cfg(unix)]
    {
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt;
        let mut probe = path.to_path_buf();
        while !probe.exists() {
            if !probe.pop() {
                break;
            }
        }
        let target = if probe.as_os_str().is_empty() {
            Path::new("/")
        } else {
            probe.as_path()
        };
        let c_path = CString::new(target.as_os_str().as_bytes()).ok()?;
        let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
        let rc = unsafe { libc::statvfs(c_path.as_ptr(), &mut st) };
        if rc != 0 {
            return None;
        }
        let block_size = if st.f_frsize > 0 {
            st.f_frsize as u128
        } else {
            st.f_bsize as u128
        };
        let avail = (st.f_bavail as u128).saturating_mul(block_size);
        Some(avail.min(u64::MAX as u128) as u64)
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

        let mut probe = path.to_path_buf();
        while !probe.exists() {
            if !probe.pop() {
                break;
            }
        }
        if probe.as_os_str().is_empty() {
            return None;
        }
        let mut wide: Vec<u16> = probe.as_os_str().encode_wide().collect();
        wide.push(0);
        let mut free_bytes_available: u64 = 0;
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                wide.as_ptr(),
                &mut free_bytes_available,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if ok != 0 {
            Some(free_bytes_available)
        } else {
            None
        }
    }
    #[cfg(all(not(unix), not(windows)))]
    {
        let _ = path;
        None
    }
}

/// Non-following stat of a local path returning regular-file info and Unix `(dev, ino)`.
pub async fn stat_regular_file_no_follow(path: &Path) -> Result<Option<PublishedFileStat>, CoreError> {
    let meta = match tokio::fs::symlink_metadata(path).await {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(CoreError::from(e)),
    };
    let ft = meta.file_type();
    #[cfg(unix)]
    let dev_ino = {
        use std::os::unix::fs::MetadataExt;
        Some((meta.dev(), meta.ino()))
    };
    #[cfg(not(unix))]
    let dev_ino = None;
    Ok(Some(PublishedFileStat {
        byte_len: meta.len(),
        is_symlink: ft.is_symlink(),
        is_regular_file: ft.is_file(),
        dev_ino,
    }))
}

/// Verifies that `path` is a non-symlink regular file matching `expected_len` and streaming BLAKE3 digest.
pub async fn stream_verify_file_digest(
    path: &Path,
    expected_len: u64,
    expected_digest: &ContentDigest,
) -> Result<bool, CoreError> {
    let Some(st) = stat_regular_file_no_follow(path).await? else {
        return Ok(false);
    };
    if st.is_symlink || !st.is_regular_file || st.byte_len != expected_len {
        return Ok(false);
    }
    let mut file = match tokio::fs::File::open(path).await {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(CoreError::from(e)),
    };
    let mut hasher = StreamingHasher::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = file.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let (digest, total) = hasher.finalize();
    Ok(total == expected_len && &digest == expected_digest)
}

#[cfg(target_os = "linux")]
fn try_linux_renameat2_noreplace(src: &Path, dst: &Path) -> std::io::Result<()> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let c_src = CString::new(src.as_os_str().as_bytes())
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "NUL in src path"))?;
    let c_dst = CString::new(dst.as_os_str().as_bytes())
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "NUL in dst path"))?;
    const RENAME_NOREPLACE: libc::c_uint = 1;
    let rc = unsafe {
        libc::syscall(
            libc::SYS_renameat2,
            libc::AT_FDCWD,
            c_src.as_ptr(),
            libc::AT_FDCWD,
            c_dst.as_ptr(),
            RENAME_NOREPLACE,
        )
    };
    if rc == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

/// Attempts a non-overwriting same-filesystem move (`hard_link` preferred, with Linux
/// `renameat2(RENAME_NOREPLACE)` fallback when hard links are unsupported on the mount).
/// Never silently overwrites an existing target file.
pub async fn try_same_fs_noreplace_link_or_move(
    src: &Path,
    dst: &Path,
    force_exdev: bool,
) -> Result<SameFsMoveOutcome, CoreError> {
    if force_exdev {
        return Ok(SameFsMoveOutcome::NeedsCrossFsCopy);
    }
    let dst_parent = dst.parent().ok_or_else(|| {
        CoreError::new(
            ErrorCode::ValidationError,
            "Destination path has no parent directory",
        )
    })?;
    tokio::fs::create_dir_all(dst_parent).await?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let src_meta = tokio::fs::symlink_metadata(src).await?;
        let parent_meta = tokio::fs::symlink_metadata(dst_parent).await?;
        if src_meta.dev() != parent_meta.dev() {
            return Ok(SameFsMoveOutcome::NeedsCrossFsCopy);
        }
    }

    match tokio::fs::hard_link(src, dst).await {
        Ok(()) => {
            sync_directory_if_supported(dst_parent).await?;
            Ok(SameFsMoveOutcome::HardLinked)
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            Ok(SameFsMoveOutcome::TargetExists)
        }
        Err(e) => {
            #[cfg(unix)]
            {
                let code = e.raw_os_error();
                if code == Some(libc::EXDEV) {
                    return Ok(SameFsMoveOutcome::NeedsCrossFsCopy);
                }
                if matches!(
                    code,
                    Some(libc::EPERM)
                        | Some(libc::EOPNOTSUPP)
                        | Some(libc::ENOSYS)
                        | Some(libc::EMLINK)
                        | Some(libc::EACCES)
                ) {
                    #[cfg(target_os = "linux")]
                    {
                        let src_buf = src.to_path_buf();
                        let dst_buf = dst.to_path_buf();
                        let res = tokio::task::spawn_blocking(move || {
                            try_linux_renameat2_noreplace(&src_buf, &dst_buf)
                        })
                        .await
                        .map_err(|je| {
                            CoreError::new(
                                ErrorCode::InternalFailure,
                                format!("renameat2 join error: {je}"),
                            )
                        })?;
                        match res {
                            Ok(()) => {
                                sync_directory_if_supported(dst_parent).await?;
                                return Ok(SameFsMoveOutcome::RenamedInPlace);
                            }
                            Err(re) if re.kind() == std::io::ErrorKind::AlreadyExists => {
                                return Ok(SameFsMoveOutcome::TargetExists);
                            }
                            Err(_) => {
                                return Ok(SameFsMoveOutcome::NeedsCrossFsCopy);
                            }
                        }
                    }
                    #[cfg(not(target_os = "linux"))]
                    {
                        return Ok(SameFsMoveOutcome::NeedsCrossFsCopy);
                    }
                }
            }
            #[cfg(windows)]
            {
                // ERROR_INVALID_FUNCTION (1), ERROR_ACCESS_DENIED (5),
                // ERROR_NOT_SAME_DEVICE (17), ERROR_NOT_SUPPORTED (50)
                if e.kind() == std::io::ErrorKind::CrossesDevices
                    || matches!(e.raw_os_error(), Some(1) | Some(5) | Some(17) | Some(50))
                {
                    return Ok(SameFsMoveOutcome::NeedsCrossFsCopy);
                }
            }
            Err(CoreError::from(e))
        }
    }
}

/// Two-step safe rename for case-only path changes on case-insensitive filesystems
/// (e.g. `Photo/a.jpg` -> `PHOTO/a.jpg` where both resolve to the same `(dev, ino)`).
pub async fn two_step_case_only_rename(
    src: &Path,
    dst: &Path,
    entry_id: &str,
) -> Result<(), CoreError> {
    let parent = dst.parent().ok_or_else(|| {
        CoreError::new(
            ErrorCode::ValidationError,
            "Destination path has no parent directory",
        )
    })?;
    tokio::fs::create_dir_all(parent).await?;
    let tmp_name = format!(
        ".orcsync_case_{}_{}.tmp",
        entry_id,
        uuid::Uuid::new_v4().simple()
    );
    let tmp_path = parent.join(tmp_name);
    tokio::fs::rename(src, &tmp_path).await?;
    if let Err(e) = tokio::fs::rename(&tmp_path, dst).await {
        // Best-effort rollback so file is never stranded under a temp name.
        let _ = tokio::fs::rename(&tmp_path, src).await;
        return Err(CoreError::from(e));
    }
    sync_directory_if_supported(parent).await?;
    Ok(())
}

/// Publishes a verified staging file into `final_path` without overwriting an unrelated file.
/// Returns `Ok(true)` if published, `Ok(false)` if `final_path` already exists.
pub async fn publish_staged_noreplace_path(
    staging_path: &Path,
    final_path: &Path,
    durable: bool,
) -> Result<bool, CoreError> {
    let parent_dir = final_path.parent().ok_or_else(|| {
        CoreError::new(
            ErrorCode::ValidationError,
            "Final path has no parent directory",
        )
    })?;
    tokio::fs::create_dir_all(parent_dir).await?;

    match try_same_fs_noreplace_link_or_move(staging_path, final_path, false).await? {
        SameFsMoveOutcome::HardLinked => {
            let _ = tokio::fs::remove_file(staging_path).await;
            if durable {
                sync_directory_if_supported(parent_dir).await?;
            }
            Ok(true)
        }
        SameFsMoveOutcome::RenamedInPlace => {
            if durable {
                sync_directory_if_supported(parent_dir).await?;
            }
            Ok(true)
        }
        SameFsMoveOutcome::TargetExists => Ok(false),
        SameFsMoveOutcome::NeedsCrossFsCopy => {
            // Fallback when hardlink + renameat2 are both unsupported on the mount:
            // re-check non-existence right before rename.
            if tokio::fs::symlink_metadata(final_path).await.is_ok() {
                return Ok(false);
            }
            tokio::fs::rename(staging_path, final_path).await?;
            if durable {
                sync_directory_if_supported(parent_dir).await?;
            }
            Ok(true)
        }
    }
}

/// Safely prunes strictly empty subdirectories strictly beneath `root` for the given removed
/// relative paths. Never deletes `root` itself, never touches `.orcsync_internal`, never follows
/// symlinks, and uses non-recursive `remove_dir` (`rmdir`) so any remaining file stops ascension.
pub async fn prune_empty_ancestors_under_root(
    root: &Path,
    removed_relative_paths: &[String],
) -> u64 {
    let mut candidate_dirs: BTreeSet<PathBuf> = BTreeSet::new();
    for rel in removed_relative_paths {
        let mut current = PathBuf::new();
        let parts: Vec<&str> = rel.split('/').filter(|s| !s.is_empty()).collect();
        if parts.len() <= 1 {
            continue;
        }
        for dir_part in &parts[..parts.len() - 1] {
            if *dir_part == RESERVED_INTERNAL_NAMESPACE {
                break;
            }
            current.push(dir_part);
            candidate_dirs.insert(current.clone());
        }
    }

    // Sort deepest-first by component count descending, then lexicographically.
    let mut sorted: Vec<PathBuf> = candidate_dirs.into_iter().collect();
    sorted.sort_by(|a, b| {
        b.components()
            .count()
            .cmp(&a.components().count())
            .then_with(|| a.cmp(b))
    });

    let mut pruned = 0u64;
    for rel_dir in sorted {
        let full = root.join(&rel_dir);
        if full == root {
            continue;
        }
        // Verify no component on the path under root is a symlink.
        let mut check = root.to_path_buf();
        let mut has_symlink = false;
        for comp in rel_dir.components() {
            check.push(comp);
            match tokio::fs::symlink_metadata(&check).await {
                Ok(m) if m.file_type().is_symlink() || !m.file_type().is_dir() => {
                    has_symlink = true;
                    break;
                }
                Ok(_) => {}
                Err(_) => {
                    has_symlink = true;
                    break;
                }
            }
        }
        if has_symlink {
            continue;
        }
        if tokio::fs::remove_dir(&full).await.is_ok() {
            pruned += 1;
        }
    }
    pruned
}

#[async_trait]
impl TargetAdapter for LocalFilesystemTargetAdapter {
    fn adapter_kind(&self) -> &'static str {
        "local_filesystem_target"
    }

    fn capabilities(&self) -> TargetCapabilities {
        self.capabilities.clone()
    }

    fn root_path(&self) -> Option<PathBuf> {
        Some(self.root.clone())
    }

    async fn available_space_bytes(&self) -> Result<Option<u64>, CoreError> {
        if let Some(cap) = *self.capacity_override.read().await {
            return Ok(Some(cap));
        }
        Ok(os_available_space_bytes(&self.root))
    }

    async fn prepare_staging(&self, staging_id: &str) -> Result<u64, CoreError> {
        let dir = self.staging_dir();
        tokio::fs::create_dir_all(&dir).await?;
        let path = self.staging_file_path(staging_id)?;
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
        if *self.fault_point.read().await == Some(PublicationFaultPoint::DiskFullOnStaging) {
            return Err(CoreError::new(
                ErrorCode::InsufficientSpace,
                "Simulated disk full while writing to staging object",
            ));
        }
        if let Some(avail) = self.available_space_bytes().await? {
            if (bytes.len() as u64) > avail {
                return Err(CoreError::new(
                    ErrorCode::InsufficientSpace,
                    "Insufficient target free space for chunk",
                ));
            }
        }
        let dir = self.staging_dir();
        tokio::fs::create_dir_all(&dir).await?;
        let path = self.staging_file_path(staging_id)?;
        let mut file = tokio::fs::OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .open(&path)
            .await?;
        let current_len = file.metadata().await?.len();
        if current_len < expected_offset {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                format!(
                    "Staging offset gap: current_len={current_len}, expected_offset={expected_offset}"
                ),
            ));
        }
        if current_len > expected_offset {
            file.set_len(expected_offset).await?;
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
        incoming_len: u64,
    ) -> Result<Option<tokio::fs::File>, CoreError> {
        if *self.fault_point.read().await == Some(PublicationFaultPoint::DiskFullOnStaging) {
            return Err(CoreError::new(
                ErrorCode::InsufficientSpace,
                "Simulated disk full while writing to staging object",
            ));
        }
        if let Some(avail) = self.available_space_bytes().await? {
            if incoming_len > avail {
                return Err(CoreError::new(
                    ErrorCode::InsufficientSpace,
                    "Insufficient target free space for delivery",
                ));
            }
        }
        let dir = self.staging_dir();
        tokio::fs::create_dir_all(&dir).await?;
        let path = self.staging_file_path(staging_id)?;
        let mut file = tokio::fs::OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .open(&path)
            .await?;
        let current_len = file.metadata().await?.len();
        if current_len < expected_offset {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                format!(
                    "Staging offset gap: current_len={current_len}, expected_offset={expected_offset}"
                ),
            ));
        }
        if current_len > expected_offset {
            file.set_len(expected_offset).await?;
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
        let path = self.staging_file_path(staging_id)?;
        if *self.fault_point.read().await
            == Some(PublicationFaultPoint::CorruptStagedBytesBeforeVerify)
        {
            tokio::fs::write(&path, b"corrupted").await?;
        }
        // Windows `FlushFileBuffers` (`sync_all`) requires GENERIC_WRITE on the handle;
        // opening read-only with `File::open` fails with ERROR_ACCESS_DENIED (PermissionDenied).
        let mut file = tokio::fs::OpenOptions::new()
            .read(true)
            .write(durable)
            .open(&path)
            .await?;
        let meta = file.metadata().await?;
        if meta.len() != expected_len {
            return Err(CoreError::new(
                ErrorCode::IntegrityFailure,
                format!(
                    "Staging byte length mismatch: actual={}, expected={expected_len}",
                    meta.len()
                ),
            ));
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
        let (actual_digest, _) = hasher.finalize();
        if &actual_digest != expected_digest {
            return Err(CoreError::new(
                ErrorCode::IntegrityFailure,
                format!(
                    "Staging digest mismatch: actual={actual_digest}, expected={expected_digest}"
                ),
            ));
        }
        if durable {
            file.sync_all().await?;
        }
        Ok(())
    }

    async fn write_recovery_record(
        &self,
        record: &DurableRecoveryRecord,
        durable: bool,
    ) -> Result<String, CoreError> {
        if *self.fault_point.read().await
            == Some(PublicationFaultPoint::FailAfterVerifyBeforeRecoveryRecord)
        {
            return Err(CoreError::new(
                ErrorCode::InternalFailure,
                "Simulated crash after staging verify before recovery record",
            ));
        }
        let dir = self.recovery_dir();
        tokio::fs::create_dir_all(&dir).await?;
        let final_path = self.recovery_file_path(&record.archive_entry_id)?;
        let tmp_path = dir.join(format!("{}.tmp", record.archive_entry_id));
        let json_bytes = serde_json::to_vec_pretty(record).map_err(|e| {
            CoreError::new(
                ErrorCode::InternalFailure,
                format!("Failed to serialize recovery record: {e}"),
            )
        })?;
        {
            let mut f = tokio::fs::File::create(&tmp_path).await?;
            f.write_all(&json_bytes).await?;
            f.flush().await?;
            if durable {
                f.sync_all().await?;
            }
        }
        tokio::fs::rename(&tmp_path, &final_path).await?;
        if durable {
            sync_directory_if_supported(&dir).await?;
        }
        Ok(format!(
            "{RESERVED_INTERNAL_NAMESPACE}/recovery/{}.json",
            record.archive_entry_id
        ))
    }

    async fn publish_staged(
        &self,
        staging_id: &str,
        routed_relative_path: &str,
        expected_len: u64,
        expected_digest: &ContentDigest,
        durable: bool,
    ) -> Result<(), CoreError> {
        if *self.fault_point.read().await
            == Some(PublicationFaultPoint::FailAfterRecoveryRecordBeforeRename)
        {
            return Err(CoreError::new(
                ErrorCode::InternalFailure,
                "Simulated crash after recovery record write before file publication",
            ));
        }
        let final_path = self.resolve_publish_path(routed_relative_path)?;
        self.ensure_no_symlink_components(routed_relative_path)
            .await?;
        let parent_dir = final_path.parent().ok_or_else(|| {
            CoreError::new(
                ErrorCode::ValidationError,
                "Target routed path has no parent directory",
            )
        })?;
        tokio::fs::create_dir_all(parent_dir).await?;
        // Re-verify after create_dir_all in case a symlink raced into existence.
        self.ensure_no_symlink_components(routed_relative_path)
            .await?;

        // Check if destination already exists without following symlinks (ADR-0010 D6).
        if let Ok(existing_meta) = tokio::fs::symlink_metadata(&final_path).await {
            if existing_meta.file_type().is_symlink() {
                return Err(CoreError::new(
                    ErrorCode::ValidationError,
                    "Destination path contains a symbolic link and cannot be used to save received files",
                ));
            }
            if self
                .verify_published(routed_relative_path, expected_len, expected_digest)
                .await?
            {
                let _ = self.remove_staging(staging_id).await;
                return Ok(());
            } else {
                return Err(CoreError::new(
                    ErrorCode::Conflict,
                    "Destination path already exists with different content",
                ));
            }
        }

        let staging_path = self.staging_file_path(staging_id)?;
        // `verify_staging` (including fsync when durable) already ran in state transition 1
        // before entering `Publishing`; check exact length here to avoid hashing the file twice.
        let staged_len = tokio::fs::metadata(&staging_path).await?.len();
        if staged_len != expected_len {
            return Err(CoreError::new(
                ErrorCode::IntegrityFailure,
                format!(
                    "Staging byte length mismatch before publish: actual={staged_len}, expected={expected_len}"
                ),
            ));
        }

        // Atomic rename from staging into target path on the same filesystem.
        tokio::fs::rename(&staging_path, &final_path).await?;

        if durable {
            sync_directory_if_supported(parent_dir).await?;
        }

        if !self
            .verify_published(routed_relative_path, expected_len, expected_digest)
            .await?
        {
            return Err(CoreError::new(
                ErrorCode::IntegrityFailure,
                "Post-publication read-back verification failed",
            ));
        }

        if *self.fault_point.read().await
            == Some(PublicationFaultPoint::FailAfterRenameBeforeCatalogCommit)
        {
            return Err(CoreError::new(
                ErrorCode::InternalFailure,
                "Simulated crash after file rename before SQLite catalog commit",
            ));
        }

        Ok(())
    }

    async fn publish_staged_replace(
        &self,
        staging_id: &str,
        routed_relative_path: &str,
        expected_len: u64,
        expected_digest: &ContentDigest,
        durable: bool,
    ) -> Result<(), CoreError> {
        let final_path = self.resolve_publish_path(routed_relative_path)?;
        self.ensure_no_symlink_components(routed_relative_path)
            .await?;
        let parent_dir = final_path.parent().ok_or_else(|| {
            CoreError::new(
                ErrorCode::ValidationError,
                "Target routed path has no parent directory",
            )
        })?;
        tokio::fs::create_dir_all(parent_dir).await?;
        self.ensure_no_symlink_components(routed_relative_path)
            .await?;

        let staging_path = self.staging_file_path(staging_id)?;
        let staged_len = tokio::fs::metadata(&staging_path).await?.len();
        if staged_len != expected_len {
            return Err(CoreError::new(
                ErrorCode::IntegrityFailure,
                format!(
                    "Staging byte length mismatch before replace: actual={staged_len}, expected={expected_len}"
                ),
            ));
        }

        tokio::fs::rename(&staging_path, &final_path).await?;
        if durable {
            sync_directory_if_supported(parent_dir).await?;
        }
        if !self
            .verify_published(routed_relative_path, expected_len, expected_digest)
            .await?
        {
            return Err(CoreError::new(
                ErrorCode::IntegrityFailure,
                "Post-replacement read-back verification failed",
            ));
        }
        Ok(())
    }

    async fn rename_published_noreplace(
        &self,
        src_relative_path: &str,
        dst_relative_path: &str,
        durable: bool,
    ) -> Result<(), CoreError> {
        let src_path = self.resolve_publish_path(src_relative_path)?;
        let dst_path = self.resolve_publish_path(dst_relative_path)?;
        self.ensure_no_symlink_components(src_relative_path).await?;
        self.ensure_no_symlink_components(dst_relative_path).await?;
        let outcome = try_same_fs_noreplace_link_or_move(&src_path, &dst_path, false).await?;
        match outcome {
            SameFsMoveOutcome::HardLinked => {
                tokio::fs::remove_file(&src_path).await?;
                if durable {
                    if let Some(parent) = dst_path.parent() {
                        sync_directory_if_supported(parent).await?;
                    }
                    if let Some(src_parent) = src_path.parent() {
                        sync_directory_if_supported(src_parent).await?;
                    }
                }
                Ok(())
            }
            SameFsMoveOutcome::RenamedInPlace => {
                if durable {
                    if let Some(parent) = dst_path.parent() {
                        sync_directory_if_supported(parent).await?;
                    }
                    if let Some(src_parent) = src_path.parent() {
                        sync_directory_if_supported(src_parent).await?;
                    }
                }
                Ok(())
            }
            SameFsMoveOutcome::TargetExists => Err(CoreError::new(
                ErrorCode::Conflict,
                format!("Archive path '{dst_relative_path}' already exists"),
            )),
            SameFsMoveOutcome::NeedsCrossFsCopy => Err(CoreError::new(
                ErrorCode::UnsupportedCapability,
                "Filesystem does not support non-overwriting in-place rename",
            )),
        }
    }

    async fn read_published_bytes(&self, routed_relative_path: &str) -> Result<Vec<u8>, CoreError> {
        let path = self.resolve_publish_path(routed_relative_path)?;
        let bytes = tokio::fs::read(&path).await?;
        Ok(bytes)
    }

    async fn verify_published(
        &self,
        routed_relative_path: &str,
        expected_len: u64,
        expected_digest: &ContentDigest,
    ) -> Result<bool, CoreError> {
        let path = self.resolve_publish_path(routed_relative_path)?;
        stream_verify_file_digest(&path, expected_len, expected_digest).await
    }

    async fn list_recovery_records(&self) -> Result<Vec<DurableRecoveryRecord>, CoreError> {
        self.list_recovery_records_excluding(&std::collections::HashSet::new())
            .await
    }

    async fn list_recovery_records_excluding(
        &self,
        existing_ids: &std::collections::HashSet<String>,
    ) -> Result<Vec<DurableRecoveryRecord>, CoreError> {
        let dir = self.recovery_dir();
        let mut read_dir = match tokio::fs::read_dir(&dir).await {
            Ok(rd) => rd,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(CoreError::from(e)),
        };
        let mut records = Vec::new();
        while let Some(entry) = read_dir.next_entry().await? {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                if existing_ids.contains(stem) {
                    continue;
                }
            }
            let raw = tokio::fs::read(&path).await?;
            let rec: DurableRecoveryRecord = serde_json::from_slice(&raw).map_err(|e| {
                CoreError::new(
                    ErrorCode::IntegrityFailure,
                    format!("Corrupted recovery record: {e}"),
                )
            })?;
            if !existing_ids.contains(&rec.archive_entry_id) {
                records.push(rec);
            }
        }
        records.sort_by(|a, b| a.archive_entry_id.cmp(&b.archive_entry_id));
        Ok(records)
    }

    async fn remove_staging(&self, staging_id: &str) -> Result<(), CoreError> {
        let path = self.staging_file_path(staging_id)?;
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
        let path = self.resolve_publish_path(routed_relative_path)?;
        stat_regular_file_no_follow(&path).await
    }

    async fn remove_recovery_record(&self, archive_entry_id: &str) -> Result<(), CoreError> {
        let path = self.recovery_file_path(archive_entry_id)?;
        match tokio::fs::remove_file(&path).await {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(CoreError::from(e)),
        }
    }

    async fn remove_verified_published(
        &self,
        routed_relative_path: &str,
        expected_len: u64,
        expected_dev_ino: Option<(u64, u64)>,
    ) -> Result<bool, CoreError> {
        let path = self.resolve_publish_path(routed_relative_path)?;
        let Some(st) = stat_regular_file_no_follow(&path).await? else {
            return Ok(false);
        };
        if st.is_symlink || !st.is_regular_file || st.byte_len != expected_len {
            return Ok(false);
        }
        if let (Some(exp), Some(actual)) = (expected_dev_ino, st.dev_ino) {
            if exp != actual {
                return Ok(false);
            }
        }
        match tokio::fs::remove_file(&path).await {
            Ok(()) => {
                if let Some(parent) = path.parent() {
                    let _ = sync_directory_if_supported(parent).await;
                }
                Ok(true)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(CoreError::from(e)),
        }
    }

    async fn open_published_read_stream(
        &self,
        routed_relative_path: &str,
    ) -> Result<Box<dyn AsyncRead + Unpin + Send>, CoreError> {
        let full = self.resolve_publish_path(routed_relative_path)?;
        let file = tokio::fs::File::open(&full).await?;
        Ok(Box::new(file))
    }

    async fn prune_empty_parents(&self, removed_relative_paths: &[String]) -> Result<u64, CoreError> {
        Ok(prune_empty_ancestors_under_root(&self.root, removed_relative_paths).await)
    }
}
