/// Severity level of a log entry.
#[derive(Debug, Clone, PartialEq)]
pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl LogLevel {
    /// Parse from the uppercase string found in the log line (e.g. "INFO").
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "TRACE" => Some(LogLevel::Trace),
            "DEBUG" => Some(LogLevel::Debug),
            "INFO"  => Some(LogLevel::Info),
            "WARN"  => Some(LogLevel::Warn),
            "ERROR" => Some(LogLevel::Error),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            LogLevel::Trace => "TRACE",
            LogLevel::Debug => "DEBUG",
            LogLevel::Info  => "INFO",
            LogLevel::Warn  => "WARN",
            LogLevel::Error => "ERROR",
        }
    }
}

impl std::fmt::Display for LogLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Zero-copy log entry. All string fields borrow from the original line buffer.
/// Used on the hot parsing path; convert to [`OwnedLogEntry`] before crossing task boundaries.
#[derive(Debug, PartialEq)]
pub struct LogEntry<'a> {
    /// Raw ISO-8601 timestamp string (e.g. "2026-03-23T14:45:01Z").
    pub timestamp: &'a str,
    pub level: LogLevel,
    /// Service / component name (content inside `[…]`).
    pub service: &'a str,
    /// Rest of the log line after the service tag.
    pub message: &'a str,
}

impl<'a> LogEntry<'a> {
    /// Allocate an owned copy suitable for sending across tokio task boundaries.
    pub fn into_owned(self) -> OwnedLogEntry {
        OwnedLogEntry {
            timestamp: self.timestamp.to_owned(),
            level: self.level,
            service: self.service.to_owned(),
            message: self.message.to_owned(),
        }
    }
}

/// Owned version of [`LogEntry`]. Used for MPSC channel transport (Milestone 3+).
#[derive(Debug, Clone)]
pub struct OwnedLogEntry {
    pub timestamp: String,
    pub level: LogLevel,
    pub service: String,
    pub message: String,
}

impl std::fmt::Display for OwnedLogEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} {} [{}] {}",
            self.timestamp, self.level, self.service, self.message
        )
    }
}
