//! Ports for locating the installed Brush shell and agent CLIs.

use thiserror::Error;

use crate::application::ports::execution::ExecutionError;
use crate::domain::commands::Agent;
use crate::domain::environment::ShellPath;

/// A located and version-checked shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredShell {
    /// Validated absolute path to `bash.exe`.
    pub path: ShellPath,
    /// First line reported by `--version`.
    pub version: String,
    /// Where the shell was found (for example, `installed`).
    pub source: String,
}

/// Failures while locating or probing a shell.
#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum DiscoveryError {
    /// No `bash.exe` exists at the expected install location.
    #[error("Oxide shell runtime {version} not found at '{path}'")]
    NotInstalled {
        /// Pinned Brush version that was searched for.
        version: String,
        /// Location that was checked.
        path: String,
    },
    /// The shell reports a different version than the pin.
    #[error("shell at '{path}' reports '{actual}', expected Brush {expected}")]
    VersionMismatch {
        /// Shell that was probed.
        path: String,
        /// Pinned version.
        expected: String,
        /// First line of `--version` output.
        actual: String,
    },
    /// The shell could not be run or exited unsuccessfully when probed.
    #[error("shell probe failed: {0}")]
    Probe(String),
}

impl From<ExecutionError> for DiscoveryError {
    fn from(error: ExecutionError) -> Self {
        Self::Probe(error.to_string())
    }
}

/// Finds the pinned Brush installation.
pub trait ShellLocator {
    /// Locates the pinned shell and verifies its version.
    ///
    /// # Errors
    /// Returns [`DiscoveryError::NotInstalled`] when no executable exists,
    /// or a probe / version error when it does not match the pin.
    fn locate(&self) -> Result<DiscoveredShell, DiscoveryError>;
}

/// Checks that a given shell path is the pinned Brush build.
pub trait ShellProbe {
    /// Returns the first `--version` line of `shell` after verifying the pin.
    ///
    /// # Errors
    /// Returns [`DiscoveryError::Probe`] when the shell cannot run, or
    /// [`DiscoveryError::VersionMismatch`] when it is not the pinned version.
    fn version(&self, shell: &ShellPath) -> Result<String, DiscoveryError>;
}

/// Reports the installed version of an agent CLI, if any.
pub trait AgentLocator {
    /// Returns the version string, or `None` when the CLI is not found.
    fn installed_version(&self, agent: Agent) -> Option<String>;
}

#[cfg(test)]
#[path = "../../../tests/application/ports/discovery/mod.rs"]
mod tests;
