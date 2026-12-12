use std::cell::Cell;
use std::path::{Path, PathBuf};

use crate::application::ports::configuration::{
    AgentConfigurator, ConfigurationError, ConfigurationPlan, ConfigurationStatus,
};
use crate::domain::commands::Agent;
use crate::domain::environment::ShellPath;

pub(super) struct FakeConfigurator {
    pub(super) changed: bool,
    pub(super) fail_apply: bool,
    pub(super) applied: Cell<u32>,
}

impl FakeConfigurator {
    pub(super) fn new(changed: bool) -> Self {
        Self {
            changed,
            fail_apply: false,
            applied: Cell::new(0),
        }
    }
}

impl AgentConfigurator for FakeConfigurator {
    fn plan(
        &self,
        shell: &ShellPath,
        home: &Path,
    ) -> Result<ConfigurationPlan, ConfigurationError> {
        if !shell.is_bash() {
            return Err(ConfigurationError::InvalidShell(
                "codex needs bash.exe".to_owned(),
            ));
        }
        Ok(ConfigurationPlan {
            agent: Agent::Codex,
            target: Some(home.join("config.toml")),
            status: if self.changed {
                ConfigurationStatus::Configured
            } else {
                ConfigurationStatus::Unchanged
            },
            previous_content: None,
            content: Some(format!("[windows]\nshell_path = '{}'\n", shell.display())),
            env: Vec::new(),
            summary: "set [windows] shell_path".to_owned(),
        })
    }

    fn apply(&self, plan: &ConfigurationPlan) -> Result<Option<PathBuf>, ConfigurationError> {
        self.applied.set(self.applied.get() + 1);
        if self.fail_apply {
            return Err(ConfigurationError::Io {
                path: "config.toml".to_owned(),
                reason: "read-only".to_owned(),
            });
        }
        Ok(plan
            .target
            .as_ref()
            .map(|target| target.with_extension("toml.oxide-bak-20261204T000000Z")))
    }
}

pub(super) fn shell(name: &str) -> ShellPath {
    ShellPath::new(std::env::temp_dir().join(name)).unwrap_or_else(|error| unreachable!("{error}"))
}
