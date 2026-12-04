//! Claude Code configuration: validates the shell and returns the environment value to set.
//!
//! Oxide never writes the user environment itself; the installer (PowerShell)
//! sets `CLAUDE_CODE_GIT_BASH_PATH` from the value printed here.

use std::path::{Path, PathBuf};

use crate::application::ports::configuration::{
    AgentConfigurator, ConfigurationError, ConfigurationPlan,
};
use crate::application::ports::discovery::ShellProbe;
use crate::domain::commands::Agent;
use crate::domain::environment::{EnvironmentVariable, ShellPath};

/// Environment variable that Claude Code reads to find its Bash.
pub const GIT_BASH_PATH_VARIABLE: &str = "CLAUDE_CODE_GIT_BASH_PATH";

/// Validates a Sill shell for Claude Code and produces the environment value.
pub struct ClaudeConfigurator<'a> {
    probe: &'a dyn ShellProbe,
}

impl<'a> ClaudeConfigurator<'a> {
    /// Creates the configurator; `probe` verifies that the shell is the pinned Sill build.
    #[must_use]
    pub const fn new(probe: &'a dyn ShellProbe) -> Self {
        Self { probe }
    }
}

impl AgentConfigurator for ClaudeConfigurator<'_> {
    fn plan(
        &self,
        shell: &ShellPath,
        _home: &Path,
    ) -> Result<ConfigurationPlan, ConfigurationError> {
        if !shell.as_path().is_file() {
            return Err(ConfigurationError::InvalidShell(format!(
                "shell does not exist: {}",
                shell.display()
            )));
        }
        self.probe.version(shell)?;
        Ok(ConfigurationPlan {
            agent: Agent::Claude,
            target: None,
            changed: true,
            content: None,
            env: vec![EnvironmentVariable::new(
                GIT_BASH_PATH_VARIABLE,
                shell.display(),
            )],
            summary: format!("set {GIT_BASH_PATH_VARIABLE} to the Sill shell"),
        })
    }

    fn apply(&self, _plan: &ConfigurationPlan) -> Result<Option<PathBuf>, ConfigurationError> {
        // Claude Code takes its shell from the environment; there is no file to write.
        Ok(None)
    }
}
