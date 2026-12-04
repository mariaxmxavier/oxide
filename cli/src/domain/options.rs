//! Parsed command options shared by install, uninstall and status.

use std::path::PathBuf;

/// Options for `oxide install`, `oxide uninstall` and `oxide status`.
///
/// `home` and `local_app_data` are `None` when the flag was not given; the application
/// then reads `%USERPROFILE%` and `%LOCALAPPDATA%`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Options {
    /// Stream child command output under each step.
    pub verbose: bool,
    /// Run `apply()` even when `check()` is satisfied.
    pub force: bool,
    /// Run `check()` only; write nothing.
    pub dry_run: bool,
    /// Base for `~/.oxide`, from `--home`.
    pub home: Option<PathBuf>,
    /// Base for `Oxide/` install and backups, from `--local-app-data`.
    pub local_app_data: Option<PathBuf>,
    /// Existing Sill fork checkout, from `--source`.
    pub source: Option<PathBuf>,
}

impl Options {
    /// True when either path override is present; the user environment is then not touched.
    #[must_use]
    pub const fn has_overrides(&self) -> bool {
        self.home.is_some() || self.local_app_data.is_some()
    }
}
