use super::traits::{
    EnumerationResult, ProviderEntryRef, SourceAdapter, SourceCapabilities, SourceEntryDescriptor,
    SourceNotification,
};
use super::{validate_relative_logical_path, CancellationFlag, RESERVED_INTERNAL_NAMESPACE};
use crate::domain::{
    AvailabilityState, CoreError, ErrorCode, MetadataFieldValue, MetadataProvenance,
    PreservedTimestamp, ScanOutcome, TargetPlatform,
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncSeekExt};
use tokio::sync::{broadcast, RwLock};

/// Ordinary filesystem source adapter for Ubuntu, Windows, macOS, and app-owned Android directories.
pub struct LocalFilesystemSourceAdapter {
    root: PathBuf,
    platform: TargetPlatform,
    available_override: Arc<RwLock<Option<AvailabilityState>>>,
    notifier: broadcast::Sender<SourceNotification>,
}

impl LocalFilesystemSourceAdapter {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let (notifier, _) = broadcast::channel(128);
        Self {
            root: root.into(),
            platform: TargetPlatform::current(),
            available_override: Arc::new(RwLock::new(None)),
            notifier,
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub async fn set_availability_override(&self, state: Option<AvailabilityState>) {
        *self.available_override.write().await = state;
    }

    pub fn notify_change(&self, relative_path_hint: Option<String>) {
        let _ = self.notifier.send(SourceNotification {
            relative_path_hint,
            occurred_at: Utc::now(),
        });
    }

    fn resolve_safe_path(&self, rel: &str) -> Result<PathBuf, CoreError> {
        validate_relative_logical_path(rel)?;
        let mut full = self.root.clone();
        for part in rel.split('/') {
            full.push(part);
        }
        Ok(full)
    }

    fn build_descriptor(
        &self,
        full_path: &Path,
        rel_path: String,
        meta: &std::fs::Metadata,
    ) -> Result<SourceEntryDescriptor, CoreError> {
        let file_name = rel_path
            .rsplit('/')
            .next()
            .unwrap_or(&rel_path)
            .to_string();
        let byte_len = meta.len();
        let modified_dt = meta
            .modified()
            .ok()
            .map(DateTime::<Utc>::from)
            .map(PreservedTimestamp::from_utc);
        let created_dt = meta
            .created()
            .ok()
            .map(DateTime::<Utc>::from)
            .map(PreservedTimestamp::from_utc);

        let provider_identity = extract_platform_file_identity(full_path, meta);
        let mtime_nanos = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let change_indicator = Some(format!(
            "len:{byte_len}:mtime:{mtime_nanos}:id:{}",
            provider_identity.as_deref().unwrap_or("none")
        ));

        let mut provider_metadata = BTreeMap::new();
        if let Some(ref ts) = modified_dt {
            provider_metadata.insert(
                "fs.mtime".to_string(),
                MetadataFieldValue {
                    provenance: MetadataProvenance::FilesystemMtime,
                    extractor_version: 1,
                    timestamp: Some(ts.clone()),
                    text: None,
                },
            );
        }
        if let Some(ref ts) = created_dt {
            provider_metadata.insert(
                "fs.created".to_string(),
                MetadataFieldValue {
                    provenance: MetadataProvenance::FilesystemCreated,
                    extractor_version: 1,
                    timestamp: Some(ts.clone()),
                    text: None,
                },
            );
        }

        Ok(SourceEntryDescriptor {
            entry_ref: ProviderEntryRef(rel_path.clone()),
            provider_identity,
            relative_path: rel_path,
            file_name,
            byte_len,
            modified_at: modified_dt,
            created_at: created_dt,
            change_indicator,
            provider_metadata,
        })
    }
}

#[cfg(unix)]
fn extract_platform_file_identity(_path: &Path, meta: &std::fs::Metadata) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    Some(format!("dev:{}:ino:{}", meta.dev(), meta.ino()))
}

#[cfg(windows)]
fn extract_platform_file_identity(path: &Path, _meta: &std::fs::Metadata) -> Option<String> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::HANDLE;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
        FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, GetFileInformationByHandle,
    };

    let file = std::fs::OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .ok()?;
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    let ok = unsafe { GetFileInformationByHandle(file.as_raw_handle() as HANDLE, &mut info) };
    if ok == 0 {
        return None;
    }
    let file_index = ((info.nFileIndexHigh as u64) << 32) | (info.nFileIndexLow as u64);
    if info.dwVolumeSerialNumber == 0 && file_index == 0 {
        return None;
    }
    Some(format!("vol:{}:idx:{file_index}", info.dwVolumeSerialNumber))
}

#[cfg(not(any(unix, windows)))]
fn extract_platform_file_identity(_path: &Path, _meta: &std::fs::Metadata) -> Option<String> {
    None
}

#[cfg(unix)]
fn is_special_file(file_type: &std::fs::FileType) -> bool {
    use std::os::unix::fs::FileTypeExt;
    file_type.is_block_device()
        || file_type.is_char_device()
        || file_type.is_fifo()
        || file_type.is_socket()
}

#[cfg(not(unix))]
fn is_special_file(_file_type: &std::fs::FileType) -> bool {
    false
}

#[async_trait]
impl SourceAdapter for LocalFilesystemSourceAdapter {
    fn adapter_kind(&self) -> &'static str {
        "local_filesystem_source"
    }

    fn root_identifier(&self) -> Option<String> {
        Some(self.root.to_string_lossy().to_string())
    }

    fn capabilities(&self) -> SourceCapabilities {
        SourceCapabilities {
            supports_seek_reopen: true,
            reliable_change_detection: true,
            supports_change_notifications: true,
            platform: self.platform,
        }
    }

    async fn check_availability(&self) -> AvailabilityState {
        if let Some(ov) = *self.available_override.read().await {
            return ov;
        }
        match tokio::fs::symlink_metadata(&self.root).await {
            Ok(meta) if meta.is_dir() => AvailabilityState::Available,
            Ok(_) => AvailabilityState::Unavailable,
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                AvailabilityState::PermissionDenied
            }
            Err(_) => AvailabilityState::Unavailable,
        }
    }

    async fn enumerate(
        &self,
        cancel: &CancellationFlag,
    ) -> Result<EnumerationResult, CoreError> {
        if cancel.is_cancelled() {
            return Ok(EnumerationResult {
                outcome: ScanOutcome::Cancelled,
                entries: Vec::new(),
                skipped_symlinks: 0,
                skipped_special_files: 0,
                diagnostic_message: Some("Cancelled before enumeration started".to_string()),
            });
        }

        let avail = self.check_availability().await;
        match avail {
            AvailabilityState::PermissionDenied => {
                return Ok(EnumerationResult {
                    outcome: ScanOutcome::PermissionDenied,
                    entries: Vec::new(),
                    skipped_symlinks: 0,
                    skipped_special_files: 0,
                    diagnostic_message: Some("Source root permission denied".to_string()),
                });
            }
            AvailabilityState::Unavailable | AvailabilityState::Disappeared | AvailabilityState::Missed => {
                return Ok(EnumerationResult {
                    outcome: ScanOutcome::Unavailable,
                    entries: Vec::new(),
                    skipped_symlinks: 0,
                    skipped_special_files: 0,
                    diagnostic_message: Some("Source root unavailable".to_string()),
                });
            }
            AvailabilityState::Available => {}
        }

        let mut entries = Vec::new();
        let mut skipped_symlinks = 0u64;
        let mut skipped_special_files = 0u64;
        let mut had_partial_error = false;
        let mut diagnostic_message = None;

        // Iterative DFS using symlink_metadata so symlinks are never followed (Section 6).
        let mut stack: Vec<(PathBuf, String)> = vec![(self.root.clone(), String::new())];

        while let Some((dir_path, rel_prefix)) = stack.pop() {
            if cancel.is_cancelled() {
                return Ok(EnumerationResult {
                    outcome: ScanOutcome::Cancelled,
                    entries,
                    skipped_symlinks,
                    skipped_special_files,
                    diagnostic_message: Some("Scan cancelled during directory walk".to_string()),
                });
            }

            let mut read_dir = match tokio::fs::read_dir(&dir_path).await {
                Ok(rd) => rd,
                Err(e) => {
                    if dir_path == self.root {
                        let outcome = if e.kind() == std::io::ErrorKind::PermissionDenied {
                            ScanOutcome::PermissionDenied
                        } else {
                            ScanOutcome::Unavailable
                        };
                        return Ok(EnumerationResult {
                            outcome,
                            entries: Vec::new(),
                            skipped_symlinks,
                            skipped_special_files,
                            diagnostic_message: Some(format!("Failed reading root dir: {e}")),
                        });
                    }
                    had_partial_error = true;
                    diagnostic_message = Some(format!("Subdirectory unreadable: {}", e.kind()));
                    continue;
                }
            };

            let mut child_items = Vec::new();
            loop {
                match read_dir.next_entry().await {
                    Ok(Some(entry)) => child_items.push(entry),
                    Ok(None) => break,
                    Err(e) => {
                        had_partial_error = true;
                        diagnostic_message = Some(format!("Directory entry error: {}", e.kind()));
                        break;
                    }
                }
            }

            child_items.sort_by_key(|e| e.file_name());

            for entry in child_items {
                if cancel.is_cancelled() {
                    return Ok(EnumerationResult {
                        outcome: ScanOutcome::Cancelled,
                        entries,
                        skipped_symlinks,
                        skipped_special_files,
                        diagnostic_message: Some("Scan cancelled".to_string()),
                    });
                }

                let os_name = entry.file_name();
                let Some(name_str) = os_name.to_str() else {
                    had_partial_error = true;
                    diagnostic_message = Some("Skipped non-UTF8 filename".to_string());
                    continue;
                };

                if name_str == RESERVED_INTERNAL_NAMESPACE {
                    continue;
                }

                let rel_path = if rel_prefix.is_empty() {
                    name_str.to_string()
                } else {
                    format!("{rel_prefix}/{name_str}")
                };

                let entry_path = entry.path();
                let meta = match tokio::fs::symlink_metadata(&entry_path).await {
                    Ok(m) => m,
                    Err(e) => {
                        had_partial_error = true;
                        diagnostic_message = Some(format!("Metadata read error: {}", e.kind()));
                        continue;
                    }
                };

                let ft = meta.file_type();
                if ft.is_symlink() {
                    skipped_symlinks += 1;
                    continue;
                }
                if is_special_file(&ft) {
                    skipped_special_files += 1;
                    continue;
                }
                if ft.is_dir() {
                    stack.push((entry_path, rel_path));
                } else if ft.is_file() {
                    let desc = self.build_descriptor(&entry_path, rel_path, &meta)?;
                    entries.push(desc);
                }
            }
        }

        entries.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));

        let outcome = if had_partial_error {
            ScanOutcome::Partial
        } else {
            ScanOutcome::Complete
        };

        Ok(EnumerationResult {
            outcome,
            entries,
            skipped_symlinks,
            skipped_special_files,
            diagnostic_message,
        })
    }

    async fn stat_entry(
        &self,
        entry_ref: &ProviderEntryRef,
    ) -> Result<SourceEntryDescriptor, CoreError> {
        let avail = self.check_availability().await;
        if avail == AvailabilityState::PermissionDenied {
            return Err(CoreError::new(
                ErrorCode::MissingPermission,
                "Source collection permission denied",
            ));
        }
        if avail != AvailabilityState::Available {
            return Err(CoreError::new(
                ErrorCode::UnavailableSource,
                "Source collection unavailable",
            ));
        }
        let path = self.resolve_safe_path(&entry_ref.0)?;
        let meta = tokio::fs::symlink_metadata(&path).await.map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                CoreError::new(ErrorCode::UnavailableSource, "Source entry disappeared")
            } else if e.kind() == std::io::ErrorKind::PermissionDenied {
                CoreError::new(ErrorCode::MissingPermission, "Source entry permission denied")
            } else {
                CoreError::from(e)
            }
        })?;
        if meta.file_type().is_symlink() || !meta.file_type().is_file() {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                "Source entry is not a regular file",
            ));
        }
        self.build_descriptor(&path, entry_ref.0.clone(), &meta)
    }

    async fn open_read_stream(
        &self,
        entry_ref: &ProviderEntryRef,
        offset: u64,
    ) -> Result<Box<dyn AsyncRead + Unpin + Send>, CoreError> {
        let _ = self.stat_entry(entry_ref).await?;
        let path = self.resolve_safe_path(&entry_ref.0)?;
        let mut file = tokio::fs::File::open(&path).await.map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                CoreError::new(ErrorCode::UnavailableSource, "Source entry disappeared")
            } else if e.kind() == std::io::ErrorKind::PermissionDenied {
                CoreError::new(ErrorCode::MissingPermission, "Source entry permission denied")
            } else {
                CoreError::from(e)
            }
        })?;
        if offset > 0 {
            file.seek(std::io::SeekFrom::Start(offset)).await?;
        }
        Ok(Box::new(file))
    }

    fn subscribe_notifications(&self) -> Option<broadcast::Receiver<SourceNotification>> {
        Some(self.notifier.subscribe())
    }
}
