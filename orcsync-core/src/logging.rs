use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use tracing::field::{Field, Visit};
use tracing::{Event, Subscriber};
use tracing_subscriber::layer::Context;
use tracing_subscriber::Layer;

const DEFAULT_MAX_LOG_ENTRIES: usize = 4000;
const MAX_LOG_FILE_BYTES: u64 = 2 * 1024 * 1024; // 2 MiB per rolling file

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
pub struct RuntimeLogEntry {
    pub seq_no: i64,
    pub timestamp: DateTime<Utc>,
    pub level: String,
    pub target: String,
    pub message: String,
}

impl RuntimeLogEntry {
    pub fn format_line(&self) -> String {
        format!(
            "{} [{}] [{}] {}",
            self.timestamp.to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
            self.level,
            self.target,
            self.message
        )
    }
}

struct RollingLogFileSink {
    path: PathBuf,
    writer: Option<BufWriter<File>>,
    bytes_written: u64,
}

impl RollingLogFileSink {
    fn new(path: PathBuf) -> Self {
        let mut sink = Self {
            path,
            writer: None,
            bytes_written: 0,
        };
        sink.ensure_open();
        sink
    }

    fn ensure_open(&mut self) {
        if self.writer.is_some() {
            return;
        }
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(file) = OpenOptions::new().create(true).append(true).open(&self.path) {
            self.bytes_written = file.metadata().map(|m| m.len()).unwrap_or(0);
            self.writer = Some(BufWriter::with_capacity(8 * 1024, file));
        }
    }

    fn rotate_if_needed(&mut self) {
        if self.bytes_written < MAX_LOG_FILE_BYTES {
            return;
        }
        if let Some(mut w) = self.writer.take() {
            let _ = w.flush();
        }
        let rotated = self.path.with_extension("log.1");
        let _ = fs::rename(&self.path, rotated);
        self.bytes_written = 0;
        self.ensure_open();
    }

    fn write_line(&mut self, line: &str) {
        self.rotate_if_needed();
        self.ensure_open();
        if let Some(ref mut w) = self.writer {
            if writeln!(w, "{line}").is_ok() && w.flush().is_ok() {
                self.bytes_written = self.bytes_written.saturating_add(line.len() as u64 + 1);
            } else {
                // Handle was invalidated (e.g. external log removal); drop so next write reopens.
                self.writer = None;
            }
        }
    }

    fn flush(&mut self) {
        if let Some(ref mut w) = self.writer {
            let _ = w.flush();
        }
    }
}

impl Drop for RollingLogFileSink {
    fn drop(&mut self) {
        self.flush();
    }
}

/// Bounded in-memory log ring buffer with optional rolling plain-text log file sink.
pub struct RuntimeLogBuffer {
    max_entries: usize,
    seq: AtomicI64,
    entries: Mutex<VecDeque<RuntimeLogEntry>>,
    file_sink: Mutex<Option<RollingLogFileSink>>,
}

impl Default for RuntimeLogBuffer {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_LOG_ENTRIES, None)
    }
}

impl RuntimeLogBuffer {
    pub fn new(max_entries: usize, log_file_path: Option<PathBuf>) -> Self {
        let sink = log_file_path.map(RollingLogFileSink::new);
        Self {
            max_entries: max_entries.max(64),
            seq: AtomicI64::new(0),
            entries: Mutex::new(VecDeque::with_capacity(max_entries.min(4096))),
            file_sink: Mutex::new(sink),
        }
    }

    pub fn set_log_file(&self, path: impl AsRef<Path>) {
        let sink = RollingLogFileSink::new(path.as_ref().to_path_buf());
        if let Ok(mut guard) = self.file_sink.lock() {
            *guard = Some(sink);
        }
    }

    pub fn flush(&self) {
        if let Ok(mut guard) = self.file_sink.lock() {
            if let Some(ref mut sink) = *guard {
                sink.flush();
            }
        }
    }

    pub fn push(&self, level: &str, target: &str, message: impl Into<String>) -> RuntimeLogEntry {
        let sanitized = redact_sensitive_tokens(&message.into());
        let seq_no = self.seq.fetch_add(1, Ordering::SeqCst) + 1;
        let entry = RuntimeLogEntry {
            seq_no,
            timestamp: Utc::now(),
            level: level.to_ascii_uppercase(),
            target: target.to_string(),
            message: sanitized,
        };

        if let Ok(mut guard) = self.entries.lock() {
            if guard.len() >= self.max_entries {
                guard.pop_front();
            }
            guard.push_back(entry.clone());
        }

        if let Ok(mut sink_guard) = self.file_sink.lock() {
            if let Some(ref mut sink) = *sink_guard {
                sink.write_line(&entry.format_line());
            }
        }

        entry
    }

    pub fn list_after(&self, after_seq_no: i64, limit: Option<usize>) -> Vec<RuntimeLogEntry> {
        let max_items = limit.unwrap_or(500).clamp(1, self.max_entries);
        let guard = match self.entries.lock() {
            Ok(g) => g,
            Err(_) => return Vec::new(),
        };
        guard
            .iter()
            .filter(|e| e.seq_no > after_seq_no)
            .take(max_items)
            .cloned()
            .collect()
    }
}

fn redact_sensitive_tokens(raw: &str) -> String {
    if !raw.contains("orc_mgmt_") && !raw.contains("BEGIN PRIVATE KEY") {
        return raw.to_string();
    }
    let mut out = raw.to_string();
    while let Some(idx) = out.find("orc_mgmt_") {
        let end = out[idx..]
            .find(|c: char| c.is_whitespace() || c == '"' || c == '\'' || c == ',' || c == '}')
            .map(|o| idx + o)
            .unwrap_or(out.len());
        out.replace_range(idx..end, "[REDACTED_TOKEN]");
    }
    if out.contains("BEGIN PRIVATE KEY") {
        return "[REDACTED_PRIVATE_KEY]".to_string();
    }
    out
}

/// `tracing_subscriber` layer forwarding events into a shared [`RuntimeLogBuffer`].
pub struct LogBufferLayer {
    buffer: Arc<RuntimeLogBuffer>,
}

impl LogBufferLayer {
    pub fn new(buffer: Arc<RuntimeLogBuffer>) -> Self {
        Self { buffer }
    }
}

struct MessageVisitor {
    message: String,
    fields: Vec<String>,
}

impl Visit for MessageVisitor {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            self.message = format!("{value:?}");
            if self.message.starts_with('"') && self.message.ends_with('"') && self.message.len() >= 2 {
                self.message = self.message[1..self.message.len() - 1].to_string();
            }
        } else {
            self.fields.push(format!("{}={value:?}", field.name()));
        }
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "message" {
            self.message = value.to_string();
        } else {
            self.fields.push(format!("{}={value}", field.name()));
        }
    }
}

impl<S: Subscriber> Layer<S> for LogBufferLayer {
    fn on_event(&self, event: &Event<'_>, _ctx: Context<'_, S>) {
        let meta = event.metadata();
        let mut visitor = MessageVisitor {
            message: String::new(),
            fields: Vec::new(),
        };
        event.record(&mut visitor);

        let full_msg = if visitor.fields.is_empty() {
            visitor.message
        } else if visitor.message.is_empty() {
            visitor.fields.join(" ")
        } else {
            format!("{} ({})", visitor.message, visitor.fields.join(", "))
        };

        let short_target = meta
            .target()
            .rsplit("::")
            .next()
            .unwrap_or(meta.target());

        self.buffer
            .push(meta.level().as_str(), short_target, full_msg);
    }
}
