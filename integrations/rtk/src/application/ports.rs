//! Traits that infrastructure adapters implement.

use std::path::Path;

use thiserror::Error;

/// Failure reported by an adapter, with a message for the user.
#[derive(Debug, Error)]
#[error("{0}")]
pub struct PortError(pub String);

/// Captured result of a finished process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunOutput {
    /// Process exit code; -1 when the process ended without one.
    pub code: i32,
    /// Captured stdout lines followed by stderr lines.
    pub lines: Vec<String>,
}

/// Runs executables directly, without a shell.
pub trait Runner {
    /// Runs `program` with `args` and returns its exit code and captured lines.
    ///
    /// # Errors
    /// Returns [`PortError`] only when the process cannot be started. A non-zero
    /// exit code is not an error; it is part of the output.
    fn run(&self, program: &Path, args: &[&str]) -> Result<RunOutput, PortError>;
}

/// Downloads files and computes their SHA-256.
pub trait Downloader {
    /// Downloads `url` to `dest`.
    ///
    /// # Errors
    /// Returns [`PortError`] when the transfer fails.
    fn download(&self, url: &str, dest: &Path) -> Result<(), PortError>;

    /// Returns the lowercase hex SHA-256 of the file at `path`.
    ///
    /// # Errors
    /// Returns [`PortError`] when the file cannot be read or hashed.
    fn sha256(&self, path: &Path) -> Result<String, PortError>;
}

/// Extracts zip archives.
pub trait Archive {
    /// Extracts `zip` into the existing directory `dest`.
    ///
    /// # Errors
    /// Returns [`PortError`] when extraction fails.
    fn extract(&self, zip: &Path, dest: &Path) -> Result<(), PortError>;
}

/// File operations the install needs.
pub trait FileSystem {
    /// Returns true when `path` exists.
    fn exists(&self, path: &Path) -> bool;

    /// Creates `path` and any missing parents.
    ///
    /// # Errors
    /// Returns [`PortError`] when the directory cannot be created.
    fn create_dir_all(&self, path: &Path) -> Result<(), PortError>;

    /// Copies the file `from` to `to`, replacing `to`.
    ///
    /// # Errors
    /// Returns [`PortError`] when the copy fails.
    fn copy(&self, from: &Path, to: &Path) -> Result<(), PortError>;
}

/// Adapters the install service depends on, borrowed from the composition root.
#[derive(Clone, Copy)]
pub struct Ports<'a> {
    /// Process runner.
    pub runner: &'a dyn Runner,
    /// Download and hashing adapter.
    pub downloader: &'a dyn Downloader,
    /// Zip extraction adapter.
    pub archive: &'a dyn Archive,
    /// File operations adapter.
    pub fs: &'a dyn FileSystem,
}
