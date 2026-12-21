use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::Mutex;
use uuid::Uuid;

const MAX_LOG_ENTRIES: usize = 500;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticLogEntry {
    pub id: String,
    pub timestamp: DateTime<Utc>,
    pub level: LogLevel,
    pub category: String,
    pub message: String,
    pub correlation_id: Option<String>,
}

pub struct LogRingBuffer {
    entries: Mutex<VecDeque<DiagnosticLogEntry>>,
}

impl Default for LogRingBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl LogRingBuffer {
    pub fn new() -> Self {
        Self {
            entries: Mutex::new(VecDeque::with_capacity(MAX_LOG_ENTRIES)),
        }
    }

    pub fn push(
        &self,
        level: LogLevel,
        category: impl Into<String>,
        message: impl Into<String>,
        correlation_id: Option<String>,
    ) {
        let redacted = redact_sensitive(&message.into());
        let entry = DiagnosticLogEntry {
            id: Uuid::new_v4().to_string(),
            timestamp: Utc::now(),
            level,
            category: category.into(),
            message: redacted,
            correlation_id,
        };

        if let Ok(mut guard) = self.entries.lock() {
            if guard.len() >= MAX_LOG_ENTRIES {
                guard.pop_front();
            }
            guard.push_back(entry);
        }
    }

    pub fn snapshot(&self, limit: usize) -> Vec<DiagnosticLogEntry> {
        let clamped = limit.min(MAX_LOG_ENTRIES);
        if let Ok(guard) = self.entries.lock() {
            let skip = guard.len().saturating_sub(clamped);
            guard.iter().skip(skip).cloned().collect()
        } else {
            Vec::new()
        }
    }
}

/// Redacts common credential patterns so sensitive strings never enter diagnostic logs.
pub fn redact_sensitive(input: &str) -> String {
    let mut output = input.to_string();
    for marker in ["Bearer ", "token=", "password=", "secret=", "api_key="] {
        if let Some(idx) = output.find(marker) {
            let start = idx + marker.len();
            let end = output[start..]
                .find(|c: char| c.is_whitespace() || c == '&' || c == ';' || c == '"' || c == '\'')
                .map(|offset| start + offset)
                .unwrap_or(output.len());
            output.replace_range(start..end, "[REDACTED]");
        }
    }
    output
}

pub fn init_tracing() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .try_init();
}

/// Installs a global Rust panic hook that writes redacted crash diagnostics to
/// `<data_dir>/logs/crash_<timestamp>.log` so unexpected failures are always diagnosable
/// without ever leaking secrets or destroying user projects.
pub fn install_panic_hook(logs_dir: std::path::PathBuf) {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown location".to_string());
        let raw_payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "non-string panic payload".to_string()
        };
        let sanitized = redact_sensitive(&raw_payload);
        let ts = Utc::now();
        let report = format!(
            "Antibits Crash Diagnostic Report\nTimestamp: {}\nVersion: {}\nOS/Arch: {}/{}\nLocation: {}\nMessage: {}\n",
            ts.to_rfc3339(),
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH,
            location,
            sanitized
        );
        if std::fs::create_dir_all(&logs_dir).is_ok() {
            let file_name = format!("crash_{}.log", ts.format("%Y%m%dT%H%M%SZ"));
            let _ = std::fs::write(logs_dir.join(file_name), report);
        }
        prev(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_tokens_and_secrets() {
        let msg = "Auth failed with Bearer eyJhbGciOiJIUzI1NiJ9 next";
        assert_eq!(
            redact_sensitive(msg),
            "Auth failed with Bearer [REDACTED] next"
        );

        let kv = "url?token=abc12345&ok=1";
        assert_eq!(redact_sensitive(kv), "url?token=[REDACTED]&ok=1");
    }

    #[test]
    fn ring_buffer_respects_bound() {
        let buf = LogRingBuffer::new();
        for i in 0..(MAX_LOG_ENTRIES + 25) {
            buf.push(LogLevel::Info, "test", format!("entry {i}"), None);
        }
        let all = buf.snapshot(MAX_LOG_ENTRIES + 50);
        assert_eq!(all.len(), MAX_LOG_ENTRIES);
        assert!(all.first().unwrap().message.contains("entry 25"));
    }
}
