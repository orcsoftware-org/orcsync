//! Pinned-files `SourceAdapter` backing one-time file sends (Desktop local paths and Android SAF `content://` URIs).

use super::traits::{
    AndroidStorageProviderBridge, EnumerationResult, ProviderEntryRef, SourceAdapter,
    SourceCapabilities, SourceEntryDescriptor,
};
use super::CancellationFlag;
use crate::domain::{
    AvailabilityState, CoreError, ErrorCode, MetadataFieldValue, MetadataProvenance,
    PreservedTimestamp, ScanOutcome, TargetPlatform,
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncSeekExt};

/// Input descriptor supplied by callers when proposing a one-time file send.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct PinnedSourceFileInput {
    /// Local filesystem path (Desktop) or Android SAF `content://` document URI (Android).
    pub source_uri_or_path: String,
    /// Optional display filename (used when picking SAF `content://` URIs whose URI tail is opaque).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
}

/// Persisted entry inside a `pinned_files` source collection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct PinnedSourceFile {
    /// Unique logical filename presented to the receiving peer (e.g. `slides.pdf` or `photo (2).jpg`).
    pub relative_path: String,
    /// Local filesystem path (Desktop) or Android SAF `content://` document URI (Android).
    pub source_uri_or_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
}

/// Normalizes and deduplicates a list of picked files into portable logical filenames.
pub fn build_pinned_source_files(
    inputs: &[PinnedSourceFileInput],
) -> Result<Vec<PinnedSourceFile>, CoreError> {
    if inputs.is_empty() {
        return Err(CoreError::new(
            ErrorCode::ValidationError,
            "Select at least one file to send",
        ));
    }

    let mut used_lower: HashSet<String> = HashSet::new();
    let mut out = Vec::with_capacity(inputs.len());

    for (idx, item) in inputs.iter().enumerate() {
        let raw_source = item.source_uri_or_path.trim();
        if raw_source.is_empty() {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                "Selected file path or URI must not be empty",
            ));
        }

        let fallback_name = if raw_source.starts_with("content://") {
            format!("file_{}", idx + 1)
        } else {
            Path::new(raw_source)
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("file_{}", idx + 1))
        };

        let raw_name = item
            .display_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&fallback_name);

        let sanitized = sanitize_pinned_filename(raw_name, idx + 1);
        let unique = deduplicate_filename(&sanitized, &mut used_lower);

        out.push(PinnedSourceFile {
            relative_path: unique,
            source_uri_or_path: raw_source.to_string(),
            display_name: item.display_name.clone(),
        });
    }

    Ok(out)
}

fn sanitize_pinned_filename(raw: &str, index: usize) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| match c {
            '/' | '\\' | '\0' | '\r' | '\n' | '<' | '>' | ':' | '"' | '|' | '?' | '*' => '_',
            _ => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        format!("file_{index}")
    } else {
        trimmed.to_string()
    }
}

fn deduplicate_filename(base: &str, used_lower: &mut HashSet<String>) -> String {
    let lower = base.to_ascii_lowercase();
    if used_lower.insert(lower) {
        return base.to_string();
    }
    let (stem, ext) = match base.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() && !e.is_empty() => (s, Some(e)),
        _ => (base, None),
    };
    let mut n = 2usize;
    loop {
        let candidate = match ext {
            Some(e) => format!("{stem} ({n}).{e}"),
            None => format!("{stem} ({n})"),
        };
        if used_lower.insert(candidate.to_ascii_lowercase()) {
            return candidate;
        }
        n += 1;
    }
}

/// Read-only `SourceAdapter` serving an explicit pinned list of local paths or Android SAF `content://` URIs.
pub struct PinnedFilesSourceAdapter {
    entries: Vec<PinnedSourceFile>,
    saf_bridge: Option<Arc<dyn AndroidStorageProviderBridge>>,
    platform: TargetPlatform,
}

impl PinnedFilesSourceAdapter {
    pub fn new(
        entries: Vec<PinnedSourceFile>,
        saf_bridge: Option<Arc<dyn AndroidStorageProviderBridge>>,
    ) -> Self {
        Self {
            entries,
            saf_bridge,
            platform: TargetPlatform::current(),
        }
    }

    pub fn entries(&self) -> &[PinnedSourceFile] {
        &self.entries
    }

    fn find_entry(&self, entry_ref: &ProviderEntryRef) -> Option<&PinnedSourceFile> {
        self.entries
            .iter()
            .find(|e| e.source_uri_or_path == entry_ref.0 || e.relative_path == entry_ref.0)
    }

    async fn stat_pinned_entry(
        &self,
        entry: &PinnedSourceFile,
    ) -> Result<SourceEntryDescriptor, CoreError> {
        if entry.source_uri_or_path.starts_with("content://") {
            let Some(ref bridge) = self.saf_bridge else {
                return Err(CoreError::new(
                    ErrorCode::UnavailableSource,
                    "Android SAF bridge is not attached for pinned document",
                ));
            };
            let mut desc = bridge.stat_document(&entry.source_uri_or_path).await?;
            desc.entry_ref = ProviderEntryRef(entry.source_uri_or_path.clone());
            desc.relative_path = entry.relative_path.clone();
            desc.file_name = entry.relative_path.clone();
            return Ok(desc);
        }

        let path = Path::new(&entry.source_uri_or_path);
        let meta = tokio::fs::metadata(path).await.map_err(|e| {
            let code = if e.kind() == std::io::ErrorKind::NotFound {
                ErrorCode::UnavailableSource
            } else if e.kind() == std::io::ErrorKind::PermissionDenied {
                ErrorCode::MissingPermission
            } else {
                ErrorCode::UnavailableSource
            };
            CoreError::new(
                code,
                format!("Could not read selected file '{}': {e}", entry.relative_path),
            )
        })?;
        if !meta.is_file() {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                format!("Selected item '{}' is not a regular file", entry.relative_path),
            ));
        }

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
        let mtime_nanos = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let change_indicator = Some(format!("len:{byte_len}:mtime:{mtime_nanos}"));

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
            entry_ref: ProviderEntryRef(entry.source_uri_or_path.clone()),
            provider_identity: Some(entry.source_uri_or_path.clone()),
            relative_path: entry.relative_path.clone(),
            file_name: entry.relative_path.clone(),
            byte_len,
            modified_at: modified_dt,
            created_at: created_dt,
            change_indicator,
            provider_metadata,
        })
    }
}

#[async_trait]
impl SourceAdapter for PinnedFilesSourceAdapter {
    fn adapter_kind(&self) -> &'static str {
        "pinned_files"
    }

    fn capabilities(&self) -> SourceCapabilities {
        SourceCapabilities {
            supports_seek_reopen: true,
            reliable_change_detection: true,
            supports_change_notifications: false,
            platform: self.platform,
        }
    }

    async fn check_availability(&self) -> AvailabilityState {
        if self.entries.is_empty() {
            return AvailabilityState::Unavailable;
        }
        for entry in &self.entries {
            if self.stat_pinned_entry(entry).await.is_ok() {
                return AvailabilityState::Available;
            }
        }
        AvailabilityState::Unavailable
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
                diagnostic_message: Some("Scan cancelled".to_string()),
            });
        }
        let mut descriptors = Vec::with_capacity(self.entries.len());
        let mut missing_count = 0usize;
        for entry in &self.entries {
            cancel.check()?;
            match self.stat_pinned_entry(entry).await {
                Ok(desc) => descriptors.push(desc),
                Err(_) => {
                    missing_count += 1;
                }
            }
        }
        let diagnostic_message = if missing_count > 0 {
            Some(format!("{missing_count} selected file(s) could not be read"))
        } else {
            None
        };
        Ok(EnumerationResult {
            outcome: ScanOutcome::Complete,
            entries: descriptors,
            skipped_symlinks: 0,
            skipped_special_files: 0,
            diagnostic_message,
        })
    }

    async fn stat_entry(
        &self,
        entry_ref: &ProviderEntryRef,
    ) -> Result<SourceEntryDescriptor, CoreError> {
        let entry = self.find_entry(entry_ref).ok_or_else(|| {
            CoreError::new(
                ErrorCode::NotFound,
                format!("Pinned file '{}' not found", entry_ref.0),
            )
        })?;
        self.stat_pinned_entry(entry).await
    }

    async fn open_read_stream(
        &self,
        entry_ref: &ProviderEntryRef,
        offset: u64,
    ) -> Result<Box<dyn AsyncRead + Unpin + Send>, CoreError> {
        let entry = self.find_entry(entry_ref).ok_or_else(|| {
            CoreError::new(
                ErrorCode::NotFound,
                format!("Pinned file '{}' not found", entry_ref.0),
            )
        })?;
        if entry.source_uri_or_path.starts_with("content://") {
            let Some(ref bridge) = self.saf_bridge else {
                return Err(CoreError::new(
                    ErrorCode::UnavailableSource,
                    "Android SAF bridge is not attached for pinned document",
                ));
            };
            return bridge
                .open_document_stream(&entry.source_uri_or_path, offset)
                .await;
        }
        let mut file = tokio::fs::File::open(&entry.source_uri_or_path)
            .await
            .map_err(|e| {
                CoreError::new(
                    ErrorCode::UnavailableSource,
                    format!("Could not open selected file '{}': {e}", entry.relative_path),
                )
            })?;
        if offset > 0 {
            file.seek(std::io::SeekFrom::Start(offset)).await?;
        }
        Ok(Box::new(file))
    }
}
