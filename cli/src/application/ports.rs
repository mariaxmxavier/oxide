//! Ports: the traits adapters implement, and the bundle passed to services.

pub mod download;
pub mod environment;
pub mod filesystem;
pub mod log;
pub mod manifest;
pub mod reporter;
pub mod runner;
pub mod state;

use std::path::PathBuf;

use self::download::{Archive, Downloader};
use self::environment::Environment;
use self::filesystem::FileSystem;
use self::log::{Clock, InstallLog};
use self::manifest::ManifestSource;
use self::reporter::Reporter;
use self::runner::Runner;
use self::state::StateStore;

/// Every port a service may use, borrowed from the composition root.
pub struct Ports<'a> {
    /// Child process runner.
    pub runner: &'a dyn Runner,
    /// File system and links.
    pub fs: &'a dyn FileSystem,
    /// User environment variables.
    pub env: &'a dyn Environment,
    /// Downloads and hashes.
    pub downloader: &'a dyn Downloader,
    /// Archive extraction.
    pub archive: &'a dyn Archive,
    /// Terminal output.
    pub reporter: &'a dyn Reporter,
    /// JSONL installation log.
    pub log: &'a dyn InstallLog,
    /// Timestamps.
    pub clock: &'a dyn Clock,
    /// Dependency manifests and repository root.
    pub manifests: &'a dyn ManifestSource,
    /// Backup and overlay records.
    pub state: &'a dyn StateStore,
    /// Path of the running `oxide.exe`, copied into `~/.oxide/bin` when they differ.
    /// `None` when the platform cannot report it; the copy is then skipped.
    pub running_exe: Option<PathBuf>,
}
