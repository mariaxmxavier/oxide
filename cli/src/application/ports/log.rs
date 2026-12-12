//! Ports for the JSONL installation log and timestamps.

use std::path::PathBuf;

use thiserror::Error;

/// One record appended to a JSONL installation log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogRecord {
    /// Log file to append to: `<logs>/oxide/installation.jsonl` for install steps.
    /// Carried per record because the log location depends on `--home`.
    pub path: PathBuf,
    /// Install step identifier, for example `oxide-binaries`.
    pub command: &'static str,
    /// `ok`, `skipped`, `warn`, `failed` or `planned`.
    pub outcome: &'static str,
    /// Short detail; never secrets or environment dumps.
    pub detail: String,
}

/// The installation log could not be written.
#[derive(Debug, Error)]
#[error("installation log: {0}")]
pub struct LogError(pub String);

/// Appends installation records.
pub trait InstallLog {
    /// Appends one record. The adapter adds `ts` and `component`.
    ///
    /// # Errors
    /// Returns [`LogError`] when the file cannot be written.
    fn append(&self, record: &LogRecord) -> Result<(), LogError>;
}

/// Source of UTC timestamps.
pub trait Clock {
    /// Returns the current UTC time as `yyyy-MM-ddTHH:mm:ss.fffZ`.
    fn now_rfc3339_millis(&self) -> String;
}
