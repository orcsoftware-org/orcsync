//! Loopback HTTP bridge client connecting `AndroidSafSourceAdapter` in Rust to Android's
//! Kotlin `ContentResolver` / `DocumentsContract` SAF bridge (`SafBridgeServer`).

use crate::domain::{
    AvailabilityState, CoreError, ErrorCode, PreservedTimestamp, ScanOutcome,
};
use crate::logging::RuntimeLogBuffer;
use crate::platform::{
    AndroidStorageProviderBridge, CancellationFlag, EnumerationResult, ProviderEntryRef,
    SourceEntryDescriptor,
};
use async_trait::async_trait;
use chrono::{TimeZone, Utc};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt, ReadBuf};
use tokio::net::TcpStream;
use tokio::sync::RwLock;

#[derive(Debug, Deserialize)]
struct CheckResponse {
    state: String,
    detail: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SafEntryJson {
    document_uri: String,
    relative_path: String,
    filename: String,
    size_bytes: u64,
    modified_ms: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct ListResponse {
    outcome: String,
    entries: Vec<SafEntryJson>,
    diagnostic_message: Option<String>,
}

/// AsyncRead adapter that yields already-buffered response body bytes first, then streams from TcpStream.
struct PrefixedTcpReader {
    prefix: Vec<u8>,
    prefix_pos: usize,
    stream: TcpStream,
}

impl AsyncRead for PrefixedTcpReader {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        if self.prefix_pos < self.prefix.len() {
            let remaining = &self.prefix[self.prefix_pos..];
            let to_copy = remaining.len().min(buf.remaining());
            buf.put_slice(&remaining[..to_copy]);
            self.prefix_pos += to_copy;
            return Poll::Ready(Ok(()));
        }
        Pin::new(&mut self.stream).poll_read(cx, buf)
    }
}

/// Connects to the host Android Kotlin loopback SAF server (`127.0.0.1:<port>`).
pub struct LoopbackSafBridge {
    addr: String,
    token: String,
    known_rel_paths: RwLock<HashMap<String, String>>,
    log_buffer: Option<Arc<RuntimeLogBuffer>>,
}

impl LoopbackSafBridge {
    pub fn new(addr: impl Into<String>, token: impl Into<String>) -> Self {
        Self {
            addr: addr.into(),
            token: token.into(),
            known_rel_paths: RwLock::new(HashMap::new()),
            log_buffer: None,
        }
    }

    pub fn with_logger(
        addr: impl Into<String>,
        token: impl Into<String>,
        log_buffer: Arc<RuntimeLogBuffer>,
    ) -> Self {
        Self {
            addr: addr.into(),
            token: token.into(),
            known_rel_paths: RwLock::new(HashMap::new()),
            log_buffer: Some(log_buffer),
        }
    }

    fn log(&self, level: &str, msg: impl Into<String>) {
        if let Some(ref buf) = self.log_buffer {
            buf.push(level, "saf", msg);
        }
    }

    async fn send_get(&self, path_and_query: &str) -> Result<(u16, Vec<u8>, TcpStream), CoreError> {
        let mut stream = TcpStream::connect(&self.addr).await.map_err(|e| {
            CoreError::new(
                ErrorCode::UnavailableSource,
                format!("Could not connect to Android SAF bridge ({}): {e}", self.addr),
            )
        })?;
        let _ = stream.set_nodelay(true);

        let req = format!(
            "GET {path_and_query} HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Orcsync-Saf-Token: {}\r\nConnection: close\r\n\r\n",
            self.token
        );
        stream.write_all(req.as_bytes()).await?;
        stream.flush().await?;

        let mut header_buf = Vec::with_capacity(1024);
        let mut tmp = [0u8; 4096];
        let header_end = loop {
            let n = stream.read(&mut tmp).await?;
            if n == 0 {
                return Err(CoreError::new(
                    ErrorCode::UnavailableSource,
                    "Android SAF bridge closed connection before sending headers",
                ));
            }
            header_buf.extend_from_slice(&tmp[..n]);
            if let Some(pos) = find_header_end(&header_buf) {
                break pos;
            }
            if header_buf.len() > 64 * 1024 {
                return Err(CoreError::new(
                    ErrorCode::InternalFailure,
                    "Android SAF bridge returned oversized response headers",
                ));
            }
        };

        let header_str = std::str::from_utf8(&header_buf[..header_end]).map_err(|_| {
            CoreError::new(
                ErrorCode::InternalFailure,
                "Invalid UTF-8 headers from Android SAF bridge",
            )
        })?;
        let status_code = parse_http_status(header_str)?;
        let body_prefix = header_buf[(header_end + 4)..].to_vec();
        Ok((status_code, body_prefix, stream))
    }

    async fn get_json<T: for<'de> Deserialize<'de>>(&self, path_and_query: &str) -> Result<T, CoreError> {
        let (status, mut body, mut stream) = self.send_get(path_and_query).await?;
        stream.read_to_end(&mut body).await?;
        if status == 403 {
            return Err(CoreError::new(
                ErrorCode::MissingPermission,
                "Android folder permission denied",
            ));
        }
        if status == 404 {
            return Err(CoreError::new(
                ErrorCode::UnavailableSource,
                "Android document no longer exists",
            ));
        }
        if status != 200 {
            let text = String::from_utf8_lossy(&body);
            return Err(CoreError::new(
                ErrorCode::UnavailableSource,
                format!("Android SAF bridge error (HTTP {status}): {text}"),
            ));
        }
        serde_json::from_slice(&body).map_err(|e| {
            CoreError::new(
                ErrorCode::InternalFailure,
                format!("Invalid JSON from Android SAF bridge: {e}"),
            )
        })
    }

    fn entry_to_descriptor(entry: SafEntryJson) -> SourceEntryDescriptor {
        let modified_at = entry
            .modified_ms
            .filter(|&ms| ms > 0)
            .and_then(|ms| Utc.timestamp_millis_opt(ms).single())
            .map(|dt| PreservedTimestamp::WithOffset(dt.fixed_offset()));
        let change_indicator = Some(format!(
            "{}:{}",
            entry.size_bytes,
            entry.modified_ms.unwrap_or(0)
        ));
        SourceEntryDescriptor {
            entry_ref: ProviderEntryRef(entry.document_uri.clone()),
            provider_identity: Some(entry.document_uri),
            relative_path: entry.relative_path,
            file_name: entry.filename,
            byte_len: entry.size_bytes,
            modified_at,
            created_at: None,
            change_indicator,
            provider_metadata: BTreeMap::new(),
        }
    }
}

#[async_trait]
impl AndroidStorageProviderBridge for LoopbackSafBridge {
    async fn check_uri_permission(&self, tree_uri: &str) -> AvailabilityState {
        let q = format!("/check?tree_uri={}", percent_encode(tree_uri));
        match self.get_json::<CheckResponse>(&q).await {
            Ok(resp) => {
                if let Some(ref d) = resp.detail {
                    self.log("WARN", format!("SAF /check state={} detail={d}", resp.state));
                } else {
                    self.log("INFO", format!("SAF /check state={}", resp.state));
                }
                match resp.state.as_str() {
                    "available" => AvailabilityState::Available,
                    "permission_denied" => AvailabilityState::PermissionDenied,
                    _ => AvailabilityState::Unavailable,
                }
            }
            Err(e) if e.code == ErrorCode::MissingPermission => {
                self.log("WARN", format!("SAF /check permission denied: {}", e.message));
                AvailabilityState::PermissionDenied
            }
            Err(e) => {
                self.log("ERROR", format!("SAF /check failed ({}): {}", self.addr, e.message));
                AvailabilityState::Unavailable
            }
        }
    }

    async fn query_children(
        &self,
        tree_uri: &str,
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
        let q = format!("/list?tree_uri={}", percent_encode(tree_uri));
        let resp: ListResponse = self.get_json(&q).await?;

        let outcome = match resp.outcome.as_str() {
            "complete" => ScanOutcome::Complete,
            "partial" => ScanOutcome::Partial,
            "permission_denied" => ScanOutcome::PermissionDenied,
            "cancelled" => ScanOutcome::Cancelled,
            _ => ScanOutcome::Unavailable,
        };

        let mut map_guard = self.known_rel_paths.write().await;
        let mut entries = Vec::with_capacity(resp.entries.len());
        for item in resp.entries {
            map_guard.insert(item.document_uri.clone(), item.relative_path.clone());
            entries.push(Self::entry_to_descriptor(item));
        }

        Ok(EnumerationResult {
            outcome,
            entries,
            skipped_symlinks: 0,
            skipped_special_files: 0,
            diagnostic_message: resp.diagnostic_message,
        })
    }

    async fn stat_document(&self, document_uri: &str) -> Result<SourceEntryDescriptor, CoreError> {
        let rel_hint = self.known_rel_paths.read().await.get(document_uri).cloned();
        let q = match rel_hint {
            Some(rel) => format!(
                "/stat?doc_uri={}&rel_path={}",
                percent_encode(document_uri),
                percent_encode(&rel)
            ),
            None => format!("/stat?doc_uri={}", percent_encode(document_uri)),
        };
        let entry: SafEntryJson = self.get_json(&q).await?;
        Ok(Self::entry_to_descriptor(entry))
    }

    async fn open_document_bytes(
        &self,
        document_uri: &str,
        offset: u64,
    ) -> Result<Vec<u8>, CoreError> {
        let mut reader = self.open_document_stream(document_uri, offset).await?;
        let mut out = Vec::new();
        reader.read_to_end(&mut out).await?;
        Ok(out)
    }

    async fn open_document_stream(
        &self,
        document_uri: &str,
        offset: u64,
    ) -> Result<Box<dyn AsyncRead + Unpin + Send>, CoreError> {
        let q = format!(
            "/read?doc_uri={}&offset={offset}",
            percent_encode(document_uri)
        );
        let (status, prefix, mut stream) = self.send_get(&q).await?;
        if status == 403 {
            return Err(CoreError::new(
                ErrorCode::MissingPermission,
                "Android folder permission denied while reading file",
            ));
        }
        if status == 404 {
            return Err(CoreError::new(
                ErrorCode::UnavailableSource,
                "Android document disappeared before reading",
            ));
        }
        if status != 200 {
            let mut body = prefix;
            let _ = stream.read_to_end(&mut body).await;
            return Err(CoreError::new(
                ErrorCode::UnavailableSource,
                format!(
                    "Android SAF read failed (HTTP {status}): {}",
                    String::from_utf8_lossy(&body)
                ),
            ));
        }
        Ok(Box::new(PrefixedTcpReader {
            prefix,
            prefix_pos: 0,
            stream,
        }))
    }

    fn supports_reliable_change_generation(&self) -> bool {
        false
    }
}

/// Capability and permission status reported by Android's SAF target bridge (`GET /target/check`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafTargetCheckResult {
    pub state: AvailabilityState,
    pub writable: bool,
    pub supports_rename: bool,
    pub supports_move: bool,
    pub available_bytes: Option<u64>,
    pub detail: Option<String>,
}

/// Stat metadata for a document inside an Android SAF receiver tree (`GET /target/stat`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafTargetStatResult {
    pub is_dir: bool,
    pub byte_len: u64,
    pub document_uri: String,
    pub flags: i32,
}

/// Outcome of attempting an in-place SAF move (`POST /target/move`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SafTargetMoveOutcome {
    Moved,
    TargetExists,
    Unsupported,
}

/// Abstract bridge for Android SAF receiver target operations (ADR-0003 D1–D2).
/// Implemented by `LoopbackSafBridge` on Android and mockable in Linux CI integration tests.
#[async_trait]
pub trait AndroidSafTargetBridge: Send + Sync {
    async fn target_check(&self, root_uri: &str) -> Result<SafTargetCheckResult, CoreError>;
    async fn target_resolve_subfolder(
        &self,
        root_uri: &str,
        name: &str,
    ) -> Result<String, CoreError>;
    async fn target_stat(
        &self,
        root_uri: &str,
        rel_path: &str,
    ) -> Result<Option<SafTargetStatResult>, CoreError>;
    async fn target_read_stream(
        &self,
        root_uri: &str,
        rel_path: &str,
        offset: u64,
    ) -> Result<Box<dyn AsyncRead + Unpin + Send>, CoreError>;
    /// Optional fast-path read directly by `document_uri` returned from `target_write_from_file`,
    /// avoiding redundant directory/child lookups during read-back BLAKE3 verification.
    async fn target_read_doc_stream(
        &self,
        root_uri: &str,
        rel_path: &str,
        _doc_uri: &str,
    ) -> Result<Box<dyn AsyncRead + Unpin + Send>, CoreError> {
        self.target_read_stream(root_uri, rel_path, 0).await
    }
    #[allow(clippy::too_many_arguments)]
    async fn target_write_from_file(
        &self,
        root_uri: &str,
        rel_path: &str,
        src_file: &Path,
        byte_len: u64,
        mime: &str,
        atomic: bool,
        fsync: bool,
    ) -> Result<String, CoreError>;
    #[allow(clippy::too_many_arguments)]
    async fn target_write_replace_from_file(
        &self,
        _root_uri: &str,
        _rel_path: &str,
        _src_file: &Path,
        _byte_len: u64,
        _mime: &str,
        _fsync: bool,
    ) -> Result<String, CoreError> {
        Err(CoreError::new(
            ErrorCode::UnsupportedCapability,
            "SAF bridge does not support atomic replace",
        ))
    }
    async fn target_move(
        &self,
        root_uri: &str,
        src_rel: &str,
        dst_rel: &str,
    ) -> Result<SafTargetMoveOutcome, CoreError>;
    async fn target_delete_file(
        &self,
        root_uri: &str,
        rel_path: &str,
    ) -> Result<bool, CoreError>;
    async fn target_delete_empty_dir(
        &self,
        root_uri: &str,
        rel_path: &str,
    ) -> Result<bool, CoreError>;
}

#[derive(Debug, Deserialize)]
struct TargetCheckJson {
    state: String,
    writable: bool,
    supports_rename: bool,
    supports_move: bool,
    available_bytes: Option<u64>,
    detail: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TargetResolveSubfolderJson {
    document_uri: String,
}

#[derive(Debug, Deserialize)]
struct TargetStatJson {
    is_dir: bool,
    byte_len: u64,
    document_uri: String,
    #[serde(default)]
    flags: i32,
}

#[derive(Debug, Deserialize)]
struct TargetWriteJson {
    document_uri: String,
}

#[derive(Debug, Deserialize)]
struct TargetDeleteJson {
    deleted: bool,
}

impl LoopbackSafBridge {
    async fn send_request_no_body(
        &self,
        method: &str,
        path_and_query: &str,
    ) -> Result<(u16, Vec<u8>, TcpStream), CoreError> {
        let mut stream = TcpStream::connect(&self.addr).await.map_err(|e| {
            CoreError::new(
                ErrorCode::UnavailableSource,
                format!("Could not connect to Android SAF bridge ({}): {e}", self.addr),
            )
        })?;
        let _ = stream.set_nodelay(true);

        let req = format!(
            "{method} {path_and_query} HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Orcsync-Saf-Token: {}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            self.token
        );
        stream.write_all(req.as_bytes()).await?;
        stream.flush().await?;
        Self::read_response_headers(stream).await
    }

    async fn read_response_headers(
        mut stream: TcpStream,
    ) -> Result<(u16, Vec<u8>, TcpStream), CoreError> {
        let mut header_buf = Vec::with_capacity(1024);
        let mut tmp = [0u8; 4096];
        let header_end = loop {
            let n = stream.read(&mut tmp).await?;
            if n == 0 {
                return Err(CoreError::new(
                    ErrorCode::UnavailableSource,
                    "Android SAF bridge closed connection before sending headers",
                ));
            }
            header_buf.extend_from_slice(&tmp[..n]);
            if let Some(pos) = find_header_end(&header_buf) {
                break pos;
            }
            if header_buf.len() > 64 * 1024 {
                return Err(CoreError::new(
                    ErrorCode::InternalFailure,
                    "Android SAF bridge returned oversized response headers",
                ));
            }
        };

        let header_str = std::str::from_utf8(&header_buf[..header_end]).map_err(|_| {
            CoreError::new(
                ErrorCode::InternalFailure,
                "Invalid UTF-8 headers from Android SAF bridge",
            )
        })?;
        let status_code = parse_http_status(header_str)?;
        let body_prefix = header_buf[(header_end + 4)..].to_vec();
        Ok((status_code, body_prefix, stream))
    }

    #[allow(clippy::too_many_arguments)]
    async fn send_target_write_file(
        &self,
        root_uri: &str,
        rel_path: &str,
        src_file: &Path,
        byte_len: u64,
        mime: &str,
        atomic: bool,
        fsync: bool,
        replace: bool,
    ) -> Result<String, CoreError> {
        let mut file = tokio::fs::File::open(src_file).await?;
        let q = format!(
            "/target/write?root_uri={}&rel_path={}&mime={}&atomic={}&fsync={}{}",
            percent_encode(root_uri),
            percent_encode(rel_path),
            percent_encode(mime),
            if atomic { "true" } else { "false" },
            if fsync { "true" } else { "false" },
            if replace { "&replace=1" } else { "" }
        );
        let mut stream = TcpStream::connect(&self.addr).await.map_err(|e| {
            CoreError::new(
                ErrorCode::UnavailableSource,
                format!("Could not connect to Android SAF bridge ({}): {e}", self.addr),
            )
        })?;
        let _ = stream.set_nodelay(true);

        let headers = format!(
            "POST {q} HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Orcsync-Saf-Token: {}\r\nContent-Type: application/octet-stream\r\nContent-Length: {byte_len}\r\nConnection: close\r\n\r\n",
            self.token
        );
        stream.write_all(headers.as_bytes()).await?;

        let mut buf = vec![0u8; 256 * 1024];
        let mut remaining = byte_len;
        while remaining > 0 {
            let to_read = (remaining as usize).min(buf.len());
            let n = file.read(&mut buf[..to_read]).await?;
            if n == 0 {
                return Err(CoreError::new(
                    ErrorCode::IntegrityFailure,
                    "Staged file ended prematurely while streaming to Android SAF bridge",
                ));
            }
            stream.write_all(&buf[..n]).await?;
            remaining -= n as u64;
        }
        stream.flush().await?;

        let (status, mut body, mut resp_stream) = Self::read_response_headers(stream).await?;
        resp_stream.read_to_end(&mut body).await?;
        if status == 409 {
            return Err(CoreError::new(
                ErrorCode::Conflict,
                "A different file already exists at the destination path",
            ));
        }
        if status == 403 {
            return Err(CoreError::new(
                ErrorCode::MissingPermission,
                "Android folder write permission denied",
            ));
        }
        if status == 501 {
            return Err(CoreError::new(
                ErrorCode::UnsupportedCapability,
                format!(
                    "Android SAF target replace unsupported: {}",
                    String::from_utf8_lossy(&body)
                ),
            ));
        }
        if status != 200 {
            return Err(CoreError::new(
                ErrorCode::UnavailableSource,
                format!(
                    "Android SAF target write failed (HTTP {status}): {}",
                    String::from_utf8_lossy(&body)
                ),
            ));
        }
        let parsed: TargetWriteJson = serde_json::from_slice(&body).map_err(|e| {
            CoreError::new(
                ErrorCode::InternalFailure,
                format!("Invalid JSON from SAF target write: {e}"),
            )
        })?;
        Ok(parsed.document_uri)
    }
}

#[async_trait]
impl AndroidSafTargetBridge for LoopbackSafBridge {
    async fn target_check(&self, root_uri: &str) -> Result<SafTargetCheckResult, CoreError> {
        let q = format!("/target/check?root_uri={}", percent_encode(root_uri));
        let resp: TargetCheckJson = self.get_json(&q).await?;
        let state = match resp.state.as_str() {
            "available" => AvailabilityState::Available,
            "permission_denied" => AvailabilityState::PermissionDenied,
            _ => AvailabilityState::Unavailable,
        };
        Ok(SafTargetCheckResult {
            state,
            writable: resp.writable,
            supports_rename: resp.supports_rename,
            supports_move: resp.supports_move,
            available_bytes: resp.available_bytes,
            detail: resp.detail,
        })
    }

    async fn target_resolve_subfolder(
        &self,
        root_uri: &str,
        name: &str,
    ) -> Result<String, CoreError> {
        let q = format!(
            "/target/resolve_subfolder?root_uri={}&name={}",
            percent_encode(root_uri),
            percent_encode(name)
        );
        let (status, mut body, mut stream) = self.send_request_no_body("POST", &q).await?;
        stream.read_to_end(&mut body).await?;
        if status == 403 {
            return Err(CoreError::new(
                ErrorCode::MissingPermission,
                "Android folder write permission denied",
            ));
        }
        if status != 200 {
            return Err(CoreError::new(
                ErrorCode::UnavailableSource,
                format!(
                    "Android SAF resolve_subfolder failed (HTTP {status}): {}",
                    String::from_utf8_lossy(&body)
                ),
            ));
        }
        let parsed: TargetResolveSubfolderJson = serde_json::from_slice(&body).map_err(|e| {
            CoreError::new(
                ErrorCode::InternalFailure,
                format!("Invalid JSON from SAF resolve_subfolder: {e}"),
            )
        })?;
        Ok(parsed.document_uri)
    }

    async fn target_stat(
        &self,
        root_uri: &str,
        rel_path: &str,
    ) -> Result<Option<SafTargetStatResult>, CoreError> {
        let q = format!(
            "/target/stat?root_uri={}&rel_path={}",
            percent_encode(root_uri),
            percent_encode(rel_path)
        );
        let (status, mut body, mut stream) = self.send_get(&q).await?;
        stream.read_to_end(&mut body).await?;
        if status == 404 {
            return Ok(None);
        }
        if status == 403 {
            return Err(CoreError::new(
                ErrorCode::MissingPermission,
                "Android folder permission denied",
            ));
        }
        if status != 200 {
            return Err(CoreError::new(
                ErrorCode::UnavailableSource,
                format!(
                    "Android SAF target stat failed (HTTP {status}): {}",
                    String::from_utf8_lossy(&body)
                ),
            ));
        }
        let parsed: TargetStatJson = serde_json::from_slice(&body).map_err(|e| {
            CoreError::new(
                ErrorCode::InternalFailure,
                format!("Invalid JSON from SAF target stat: {e}"),
            )
        })?;
        Ok(Some(SafTargetStatResult {
            is_dir: parsed.is_dir,
            byte_len: parsed.byte_len,
            document_uri: parsed.document_uri,
            flags: parsed.flags,
        }))
    }

    async fn target_read_stream(
        &self,
        root_uri: &str,
        rel_path: &str,
        offset: u64,
    ) -> Result<Box<dyn AsyncRead + Unpin + Send>, CoreError> {
        let q = format!(
            "/target/read?root_uri={}&rel_path={}&offset={offset}",
            percent_encode(root_uri),
            percent_encode(rel_path)
        );
        let (status, prefix, mut stream) = self.send_get(&q).await?;
        if status == 403 {
            return Err(CoreError::new(
                ErrorCode::MissingPermission,
                "Android folder permission denied while reading saved file",
            ));
        }
        if status == 404 {
            return Err(CoreError::new(
                ErrorCode::NotFound,
                "Saved file not found in Android SAF folder",
            ));
        }
        if status != 200 {
            let mut body = prefix;
            let _ = stream.read_to_end(&mut body).await;
            return Err(CoreError::new(
                ErrorCode::UnavailableSource,
                format!(
                    "Android SAF target read failed (HTTP {status}): {}",
                    String::from_utf8_lossy(&body)
                ),
            ));
        }
        Ok(Box::new(PrefixedTcpReader {
            prefix,
            prefix_pos: 0,
            stream,
        }))
    }

    async fn target_read_doc_stream(
        &self,
        _root_uri: &str,
        _rel_path: &str,
        doc_uri: &str,
    ) -> Result<Box<dyn AsyncRead + Unpin + Send>, CoreError> {
        self.open_document_stream(doc_uri, 0).await
    }

    async fn target_write_from_file(
        &self,
        root_uri: &str,
        rel_path: &str,
        src_file: &Path,
        byte_len: u64,
        mime: &str,
        atomic: bool,
        fsync: bool,
    ) -> Result<String, CoreError> {
        self.send_target_write_file(
            root_uri, rel_path, src_file, byte_len, mime, atomic, fsync, false,
        )
        .await
    }

    async fn target_write_replace_from_file(
        &self,
        root_uri: &str,
        rel_path: &str,
        src_file: &Path,
        byte_len: u64,
        mime: &str,
        fsync: bool,
    ) -> Result<String, CoreError> {
        self.send_target_write_file(
            root_uri, rel_path, src_file, byte_len, mime, true, fsync, true,
        )
        .await
    }

    async fn target_move(
        &self,
        root_uri: &str,
        src_rel: &str,
        dst_rel: &str,
    ) -> Result<SafTargetMoveOutcome, CoreError> {
        let q = format!(
            "/target/move?root_uri={}&src_rel={}&dst_rel={}",
            percent_encode(root_uri),
            percent_encode(src_rel),
            percent_encode(dst_rel)
        );
        let (status, mut body, mut stream) = self.send_request_no_body("POST", &q).await?;
        stream.read_to_end(&mut body).await?;
        match status {
            200 => Ok(SafTargetMoveOutcome::Moved),
            409 => Ok(SafTargetMoveOutcome::TargetExists),
            501 => Ok(SafTargetMoveOutcome::Unsupported),
            403 => Err(CoreError::new(
                ErrorCode::MissingPermission,
                "Android folder write permission denied during move",
            )),
            404 => Err(CoreError::new(
                ErrorCode::NotFound,
                "Source file not found in Android SAF folder",
            )),
            _ => Err(CoreError::new(
                ErrorCode::UnavailableSource,
                format!(
                    "Android SAF target move failed (HTTP {status}): {}",
                    String::from_utf8_lossy(&body)
                ),
            )),
        }
    }

    async fn target_delete_file(
        &self,
        root_uri: &str,
        rel_path: &str,
    ) -> Result<bool, CoreError> {
        let q = format!(
            "/target/file?root_uri={}&rel_path={}",
            percent_encode(root_uri),
            percent_encode(rel_path)
        );
        let (status, mut body, mut stream) = self.send_request_no_body("DELETE", &q).await?;
        stream.read_to_end(&mut body).await?;
        if status == 403 {
            return Err(CoreError::new(
                ErrorCode::MissingPermission,
                "Android folder write permission denied while deleting file",
            ));
        }
        if status != 200 {
            return Err(CoreError::new(
                ErrorCode::UnavailableSource,
                format!(
                    "Android SAF delete file failed (HTTP {status}): {}",
                    String::from_utf8_lossy(&body)
                ),
            ));
        }
        let parsed: TargetDeleteJson = serde_json::from_slice(&body).map_err(|e| {
            CoreError::new(
                ErrorCode::InternalFailure,
                format!("Invalid JSON from SAF delete file: {e}"),
            )
        })?;
        Ok(parsed.deleted)
    }

    async fn target_delete_empty_dir(
        &self,
        root_uri: &str,
        rel_path: &str,
    ) -> Result<bool, CoreError> {
        let q = format!(
            "/target/empty_dir?root_uri={}&rel_path={}",
            percent_encode(root_uri),
            percent_encode(rel_path)
        );
        let (status, mut body, mut stream) = self.send_request_no_body("DELETE", &q).await?;
        stream.read_to_end(&mut body).await?;
        if status == 409 {
            return Ok(false);
        }
        if status == 403 {
            return Err(CoreError::new(
                ErrorCode::MissingPermission,
                "Android folder write permission denied while pruning directory",
            ));
        }
        if status != 200 {
            return Ok(false);
        }
        let parsed: TargetDeleteJson = serde_json::from_slice(&body).map_err(|e| {
            CoreError::new(
                ErrorCode::InternalFailure,
                format!("Invalid JSON from SAF delete_empty_dir: {e}"),
            )
        })?;
        Ok(parsed.deleted)
    }
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

fn parse_http_status(header_str: &str) -> Result<u16, CoreError> {
    let first_line = header_str.lines().next().unwrap_or("");
    let code_str = first_line.split_whitespace().nth(1).unwrap_or("");
    code_str.parse::<u16>().map_err(|_| {
        CoreError::new(
            ErrorCode::InternalFailure,
            format!("Malformed HTTP status from Android SAF bridge: {first_line}"),
        )
    })
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
