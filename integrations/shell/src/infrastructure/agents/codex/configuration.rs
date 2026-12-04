//! Codex configuration: merges `[windows] shell_path` into `config.toml`.
//!
//! The merge keeps comments, unrelated keys, and tables. Before a write, the
//! existing file is copied to `config.toml.oxide-bak-<timestamp>`.

use std::path::{Path, PathBuf};

use crate::application::ports::configuration::{
    AgentConfigurator, Clock, ConfigurationError, ConfigurationPlan, FileStore,
};
use crate::domain::commands::Agent;
use crate::domain::environment::ShellPath;

/// Codex configuration file name inside the Codex home.
pub const CONFIG_FILE: &str = "config.toml";

/// Writes `[windows] shell_path` for Codex.
pub struct CodexConfigurator<'a> {
    files: &'a dyn FileStore,
    clock: &'a dyn Clock,
}

impl<'a> CodexConfigurator<'a> {
    /// Creates the configurator with its file and clock ports.
    #[must_use]
    pub const fn new(files: &'a dyn FileStore, clock: &'a dyn Clock) -> Self {
        Self { files, clock }
    }
}

impl AgentConfigurator for CodexConfigurator<'_> {
    fn plan(
        &self,
        shell: &ShellPath,
        home: &Path,
    ) -> Result<ConfigurationPlan, ConfigurationError> {
        if !shell.is_bash() {
            return Err(ConfigurationError::InvalidShell(format!(
                "Codex requires bash.exe, got '{}'",
                shell.display()
            )));
        }
        if !self.files.is_file(shell.as_path()) {
            return Err(ConfigurationError::InvalidShell(format!(
                "shell does not exist: {}",
                shell.display()
            )));
        }
        let target = home.join(CONFIG_FILE);
        let existing = self.read_existing(&target)?;
        let content = merge_shell_path(&existing, &shell.display())?;
        Ok(ConfigurationPlan {
            agent: Agent::Codex,
            target: Some(target),
            changed: content != existing,
            content: Some(content),
            env: Vec::new(),
            summary: "set [windows] shell_path in config.toml".to_owned(),
        })
    }

    fn apply(&self, plan: &ConfigurationPlan) -> Result<Option<PathBuf>, ConfigurationError> {
        let (Some(target), Some(content)) = (plan.target.as_ref(), plan.content.as_ref()) else {
            return Ok(None);
        };
        let mut backup = None;
        if self.files.is_file(target) {
            let copy = self.free_backup_path(target);
            self.files
                .copy(target, &copy)
                .map_err(|error| io_error(&copy, &error))?;
            backup = Some(copy);
        }
        self.files
            .write(target, content)
            .map_err(|error| io_error(target, &error))?;
        Ok(backup)
    }
}

impl CodexConfigurator<'_> {
    /// `config.toml.oxide-bak-<ts>`, or `...-<ts>-<n>` when that name is taken,
    /// so a second change within the same second never overwrites a backup.
    fn free_backup_path(&self, target: &Path) -> PathBuf {
        let base = format!("{CONFIG_FILE}.oxide-bak-{}", self.clock.compact_timestamp());
        let mut candidate = target.with_file_name(&base);
        let mut counter = 1_u32;
        while self.files.is_file(&candidate) {
            candidate = target.with_file_name(format!("{base}-{counter}"));
            counter += 1;
        }
        candidate
    }

    fn read_existing(&self, target: &Path) -> Result<String, ConfigurationError> {
        self.files
            .read(target)
            .map(Option::unwrap_or_default)
            .map_err(|error| io_error(target, &error))
    }
}

/// Returns `existing` with `[windows] shell_path = shell_path` set.
///
/// Existing comments, keys, and tables are preserved. Calling it twice with the
/// same input yields the same output.
///
/// # Errors
/// Returns [`ConfigurationError::Toml`] when `existing` is not valid TOML or
/// `windows` exists but is not a table.
pub fn merge_shell_path(existing: &str, shell_path: &str) -> Result<String, ConfigurationError> {
    let mut document: toml_edit::DocumentMut = existing
        .parse()
        .map_err(|error: toml_edit::TomlError| ConfigurationError::Toml(error.to_string()))?;
    let windows = document
        .as_table_mut()
        .entry("windows")
        .or_insert(toml_edit::table())
        .as_table_mut()
        .ok_or_else(|| {
            ConfigurationError::Toml("[windows] exists but is not a table".to_owned())
        })?;
    windows["shell_path"] = toml_edit::value(shell_path);
    Ok(document.to_string())
}

fn io_error(path: &Path, error: &std::io::Error) -> ConfigurationError {
    ConfigurationError::Io {
        path: path.display().to_string(),
        reason: error.to_string(),
    }
}

#[cfg(test)]
#[path = "../../../../tests/infrastructure/agents/codex/configuration/mod.rs"]
mod tests;
