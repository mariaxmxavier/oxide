//! Discovery of the pinned Brush shell and installed agent versions.

use crate::application::ports::discovery::{
    AgentLocator, DiscoveredShell, DiscoveryError, ShellLocator,
};
use crate::domain::commands::Agent;

/// Result of the `discover` command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryReport {
    /// The located Brush shell.
    pub shell: DiscoveredShell,
    /// Installed Codex CLI version, if it could be determined.
    pub codex_version: Option<String>,
}

/// Coordinates shell discovery with agent version detection.
pub struct InstallationService<'a> {
    locator: &'a dyn ShellLocator,
    agents: &'a dyn AgentLocator,
}

impl<'a> InstallationService<'a> {
    /// Creates the service from its ports.
    #[must_use]
    pub const fn new(locator: &'a dyn ShellLocator, agents: &'a dyn AgentLocator) -> Self {
        Self { locator, agents }
    }

    /// Locates the pinned shell and reports the Codex version alongside it.
    ///
    /// # Errors
    /// Returns the [`DiscoveryError`] from the shell locator unchanged.
    pub fn discover(&self) -> Result<DiscoveryReport, DiscoveryError> {
        let shell = self.locator.locate()?;
        Ok(DiscoveryReport {
            shell,
            codex_version: self.agents.installed_version(Agent::Codex),
        })
    }
}

#[cfg(test)]
#[path = "../../../tests/application/services/installation/mod.rs"]
mod tests;
