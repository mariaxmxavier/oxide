//! Ports for downloading, hashing and extracting archives.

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

/// Downloads files and computes SHA-256.
pub trait Downloader {
    /// Downloads `url` to `dest` over HTTPS only. Progress is not streamed.
    ///
    /// # Errors
    /// Returns [`ToolError`] when the transfer fails.
    fn download(
        &self,
        url: &str,
        dest: &Path,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<(), ToolError>;
    /// Returns the lowercase hex SHA-256 of `path`.
    ///
    /// # Errors
    /// Returns [`ToolError`] when hashing fails.
    fn sha256(&self, path: &Path) -> Result<String, ToolError>;
}

/// Extracts archives.
pub trait Archive {
    /// Extracts `archive` into `dest`, creating it if needed.
    ///
    /// # Errors
    /// Returns [`ToolError`] when extraction fails.
    fn extract(
        &self,
        archive: &Path,
        dest: &Path,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<(), ToolError>;
}
