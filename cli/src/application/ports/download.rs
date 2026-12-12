//! Port for hashing installed executables during the repair check.

use std::path::Path;

use thiserror::Error;

/// An external tool (curl, certutil, tar) failed.
#[derive(Debug, Error)]
#[error("{tool} failed: {reason}")]
pub struct ToolError {
    /// Tool name, for example `curl.exe`.
    pub tool: &'static str,
    /// Exit code or message.
    pub reason: String,
}

/// Computes SHA-256 for a file.
pub trait Downloader {
    /// Returns the lowercase hex SHA-256 of `path`.
    ///
    /// # Errors
    /// Returns [`ToolError`] when hashing fails.
    fn sha256(&self, path: &Path) -> Result<String, ToolError>;
}
