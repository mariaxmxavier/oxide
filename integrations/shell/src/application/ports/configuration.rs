//! Ports for agent configuration, files, environment, clock, and logs.

use std::io;
use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::application::ports::discovery::DiscoveryError;
use crate::domain::commands::Agent;
use crate::domain::environment::{EnvironmentVariable, ShellPath};

/// Result of checking whether an agent has a configuration change to apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigurationStatus {
    /// The agent supports the setting and the plan changes it.
    Configured,
    /// The agent already has the requested configuration.
    Unchanged,
    /// The agent executable was not found.
    AgentAbsent,
    /// The installed agent does not support the setting.
    Unsupported,
}

impl ConfigurationStatus {
    /// Value reported in the configuration command's JSON output.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Configured => "configured",
            Self::Unchanged => "unchanged",
            Self::AgentAbsent => "agent-absent",
            Self::Unsupported => "unsupported",
        }
    }

    /// Whether applying the plan would change anything.
    pub const fn changed(self) -> bool {
        matches!(self, Self::Configured)
    }
}

/// What a configurator intends to change. Produced without side effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigurationPlan {
    /// Agent being configured.
    pub agent: Agent,
    /// File that would be written, if any.
    pub target: Option<PathBuf>,
    /// Configuration or compatibility result.
    pub status: ConfigurationStatus,
    /// Existing file content when the command can report a diff.
    pub previous_content: Option<String>,
    /// Complete new file content, if the agent uses a file.
    pub content: Option<String>,
    /// Environment values the user must set for the agent.
    pub env: Vec<EnvironmentVariable>,
    /// One-line human description.
    pub summary: String,
}

impl ConfigurationPlan {
    /// Reports a compatibility skip without a file or environment change.
    pub fn skipped(agent: Agent, status: ConfigurationStatus, summary: &str) -> Self {
        Self {
            agent,
            target: None,
            status,
            previous_content: None,
            content: None,
            env: Vec::new(),
            summary: summary.to_owned(),
        }
    }
}

/// Failures while planning or applying an agent configuration.
#[derive(Debug, Error)]
pub enum ConfigurationError {
    /// The shell path is not acceptable for this agent.
    #[error("invalid shell: {0}")]
    InvalidShell(String),
    /// The shell could not be probed.
    #[error(transparent)]
    Discovery(#[from] DiscoveryError),
    /// An installed agent could not be probed for compatibility.
    #[error("{agent} configuration probe failed: {reason}")]
    AgentProbe {
        /// Agent being probed.
        agent: &'static str,
        /// Why the probe could not confirm support.
        reason: String,
    },
    /// A file could not be read, copied, or written.
    #[error("{path}: {reason}")]
    Io {
        /// File involved in the failure.
        path: String,
        /// Underlying I/O message.
        reason: String,
    },
    /// The existing JSON settings file is not valid JSON of the expected shape.
    #[error("{0}")]
    Json(String),
    /// The existing configuration file is not valid TOML of the expected shape.
    #[error("{0}")]
    Toml(String),
}

/// Plans and applies the shell setting for one agent.
pub trait AgentConfigurator {
    /// Computes the change for `shell`, reading `home` but writing nothing.
    ///
    /// # Errors
    /// Returns [`ConfigurationError::InvalidShell`] for shells the agent
    /// cannot use, [`ConfigurationError::Discovery`] when probing fails, or
    /// an I/O / TOML error when the existing configuration is unreadable.
    fn plan(&self, shell: &ShellPath, home: &Path)
    -> Result<ConfigurationPlan, ConfigurationError>;

    /// Writes `plan`, returning the backup path when an existing file was preserved.
    ///
    /// # Errors
    /// Returns [`ConfigurationError::Io`] when the backup or write fails.
    fn apply(&self, plan: &ConfigurationPlan) -> Result<Option<PathBuf>, ConfigurationError>;
}

/// File operations needed by configurators.
pub trait FileStore {
    /// Reads a UTF-8 file; `Ok(None)` when it does not exist.
    ///
    /// # Errors
    /// Returns the underlying I/O error for any failure other than "not found".
    fn read(&self, path: &Path) -> io::Result<Option<String>>;
    /// Returns `true` when `path` is an existing regular file.
    fn is_file(&self, path: &Path) -> bool;
    /// Writes `content`, creating parent directories as needed.
    ///
    /// # Errors
    /// Returns the underlying I/O error.
    fn write(&self, path: &Path, content: &str) -> io::Result<()>;
    /// Copies `from` to `to`.
    ///
    /// # Errors
    /// Returns the underlying I/O error.
    fn copy(&self, from: &Path, to: &Path) -> io::Result<()>;
}

/// Read-only access to process environment variables.
pub trait EnvironmentReader {
    /// Returns the value of `name`, if set.
    fn get(&self, name: &str) -> Option<String>;
}

/// Time source, injected so backup names and log timestamps are testable.
pub trait Clock {
    /// Current time as RFC 3339 UTC with second precision, for example `2026-12-04T10:11:12Z`.
    fn timestamp(&self) -> String;
    /// Current time as a filename-safe compact UTC stamp, for example `20261204T101112Z`.
    fn compact_timestamp(&self) -> String;
}

/// Log file within `<log-dir>/oxide/`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogStream {
    /// `installation.jsonl`: discovery and installation checks.
    Installation,
    /// `configuration.jsonl`: agent configuration commands.
    Configuration,
    /// `runtime.jsonl`: contract verification.
    Runtime,
}

impl LogStream {
    /// Returns the file name for this stream.
    #[must_use]
    pub const fn file_name(self) -> &'static str {
        match self {
            Self::Installation => "installation.jsonl",
            Self::Configuration => "configuration.jsonl",
            Self::Runtime => "runtime.jsonl",
        }
    }
}

/// Component name written in every record produced by this crate (ADR 0003).
pub const LOG_COMPONENT: &str = "oxide-shell";

/// One JSONL record in the Oxide log schema: `{ts, component, command, outcome, detail}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogRecord {
    /// RFC 3339 UTC timestamp.
    pub ts: String,
    /// Producer of the record; [`LOG_COMPONENT`] for `oxide-shell`.
    pub component: String,
    /// Command name, for example `configure codex`.
    pub command: String,
    /// `ok`, `failed`, or `error`.
    pub outcome: String,
    /// Short human detail.
    pub detail: String,
}

impl LogRecord {
    /// Creates a record attributed to [`LOG_COMPONENT`].
    #[must_use]
    pub fn new(
        ts: impl Into<String>,
        command: impl Into<String>,
        outcome: impl Into<String>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            ts: ts.into(),
            component: LOG_COMPONENT.to_owned(),
            command: command.into(),
            outcome: outcome.into(),
            detail: detail.into(),
        }
    }
}

/// Appends log records.
pub trait LogSink {
    /// Appends `record` to `<log_dir>/oxide/<stream>`.
    ///
    /// # Errors
    /// Returns the underlying I/O error when the record cannot be written.
    fn append(&self, log_dir: &Path, stream: LogStream, record: &LogRecord) -> io::Result<()>;
}

#[cfg(test)]
#[path = "../../../tests/application/ports/configuration/mod.rs"]
mod tests;
