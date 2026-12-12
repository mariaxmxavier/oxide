//! Plan-then-apply sequencing for agent configuration.

use std::path::{Path, PathBuf};

use crate::application::ports::configuration::{
    AgentConfigurator, ConfigurationError, ConfigurationPlan,
};
use crate::domain::commands::DryRun;
use crate::domain::environment::ShellPath;

/// Outcome of a configuration command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigurationOutcome {
    /// The plan that was computed.
    pub plan: ConfigurationPlan,
    /// Backup of the previous file, when one was written.
    pub backup: Option<PathBuf>,
}

/// Runs one agent configurator in plan or apply mode.
pub struct ConfigurationService<'a> {
    configurator: &'a dyn AgentConfigurator,
}

impl<'a> ConfigurationService<'a> {
    /// Creates the service around one agent configurator.
    #[must_use]
    pub const fn new(configurator: &'a dyn AgentConfigurator) -> Self {
        Self { configurator }
    }

    /// Plans the change and applies it unless `dry_run` is set or nothing changes.
    ///
    /// # Errors
    /// Returns the [`ConfigurationError`] from planning or applying.
    pub fn run(
        &self,
        shell: &ShellPath,
        home: &Path,
        dry_run: DryRun,
    ) -> Result<ConfigurationOutcome, ConfigurationError> {
        let plan = self.configurator.plan(shell, home)?;
        if dry_run.is_enabled() || !plan.status.changed() {
            return Ok(ConfigurationOutcome { plan, backup: None });
        }
        let backup = self.configurator.apply(&plan)?;
        Ok(ConfigurationOutcome { plan, backup })
    }
}

#[cfg(test)]
#[path = "../../../tests/application/services/configuration/mod.rs"]
mod tests;
