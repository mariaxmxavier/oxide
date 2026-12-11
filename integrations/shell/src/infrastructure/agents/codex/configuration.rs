//! Codex configuration: merges `[windows] shell_path` into `config.toml`.
//!
//! The merge keeps comments, unrelated keys, and tables. Before a write, the
//! existing file is copied to `config.toml.oxide-bak-<timestamp>`.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::application::ports::configuration::{
    AgentConfigurator, Clock, ConfigurationError, ConfigurationPlan, FileStore,
};
use crate::domain::commands::Agent;
use crate::domain::environment::ShellPath;

/// Codex configuration file name inside the Codex home.
pub const CONFIG_FILE: &str = "config.toml";
const CODEX_PROGRAMS: &[&str] = &["codex", "codex.cmd"];

/// Result of checking whether the installed Codex actually recognizes `windows.shell_path`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellPathSupport {
    /// Codex loaded the key and rejected only the deliberately missing test executable.
    Supported,
    /// Codex explicitly rejected the key as unknown.
    Unsupported,
    /// The probe could not establish whether Codex recognizes the key.
    Inconclusive,
}

/// Probes the behavior of the installed Codex CLI without contacting a model provider.
pub trait CodexCapabilityProbe {
    /// Checks support for `[windows] shell_path`.
    fn shell_path_support(&self) -> ShellPathSupport;
}

/// Writes `[windows] shell_path` for Codex.
pub struct CodexConfigurator<'a> {
    files: &'a dyn FileStore,
    clock: &'a dyn Clock,
    capability: &'a dyn CodexCapabilityProbe,
}

impl<'a> CodexConfigurator<'a> {
    /// Creates the configurator with its file and clock ports.
    #[must_use]
    pub fn new(files: &'a dyn FileStore, clock: &'a dyn Clock) -> Self {
        static CAPABILITY: InstalledCodexCapability = InstalledCodexCapability;
        Self::with_capability(files, clock, &CAPABILITY)
    }

    /// Creates the configurator with an injected capability probe.
    #[must_use]
    pub const fn with_capability(
        files: &'a dyn FileStore,
        clock: &'a dyn Clock,
        capability: &'a dyn CodexCapabilityProbe,
    ) -> Self {
        Self {
            files,
            clock,
            capability,
        }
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

    fn warnings(&self) -> Vec<String> {
        match self.capability.shell_path_support() {
            ShellPathSupport::Supported => Vec::new(),
            ShellPathSupport::Unsupported => vec![
                "warning: installed Codex does not support [windows] shell_path; the setting will be written but ignored".to_owned(),
            ],
            ShellPathSupport::Inconclusive => vec![
                "warning: review needed: could not confirm whether installed Codex supports [windows] shell_path; the setting will be written".to_owned(),
            ],
        }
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

/// Classifies output from the isolated Codex configuration-load probe.
#[must_use]
pub fn classify_capability_output(code: i32, stdout: &[u8], stderr: &[u8]) -> ShellPathSupport {
    if code == 0 {
        // The isolated command loaded the config successfully, so the invalid
        // path was ignored rather than validated as `windows.shell_path`.
        return ShellPathSupport::Unsupported;
    }
    if code != 1 {
        return ShellPathSupport::Inconclusive;
    }
    let output = format!(
        "{}\n{}",
        String::from_utf8_lossy(stdout),
        String::from_utf8_lossy(stderr)
    )
    .to_ascii_lowercase();
    if output.contains("windows.shell_path")
        && (output.contains("does not name an existing file")
            || output.contains("must name an existing file"))
    {
        return ShellPathSupport::Supported;
    }
    if output.contains("unknown field") && output.contains("shell_path")
        || output.contains("unknown config key") && output.contains("windows.shell_path")
    {
        return ShellPathSupport::Unsupported;
    }
    ShellPathSupport::Inconclusive
}

/// Runs a local config-load probe against an isolated Codex home.
pub struct InstalledCodexCapability;

impl CodexCapabilityProbe for InstalledCodexCapability {
    fn shell_path_support(&self) -> ShellPathSupport {
        probe_program(CODEX_PROGRAMS[0])
            .or_else(|| probe_program(CODEX_PROGRAMS[1]))
            .unwrap_or(ShellPathSupport::Inconclusive)
    }
}

fn probe_program(program: &str) -> Option<ShellPathSupport> {
    let Ok(home) = ProbeHome::create() else {
        return Some(ShellPathSupport::Inconclusive);
    };
    let missing_shell = home.path().join("__oxide_missing__").join("bash.exe");
    let mut document = toml_edit::DocumentMut::new();
    document["windows"] = toml_edit::table();
    document["windows"]["shell_path"] = toml_edit::value(missing_shell.to_string_lossy().as_ref());
    if fs::write(home.path().join(CONFIG_FILE), document.to_string()).is_err() {
        return Some(ShellPathSupport::Inconclusive);
    }
    let Ok(output) = crate::infrastructure::platform::windows::processes::run(
        Path::new(program),
        &["debug".to_owned(), "prompt-input".to_owned()],
        home.path(),
        &[(
            "CODEX_HOME".to_owned(),
            home.path().to_string_lossy().into_owned(),
        )],
        &[],
        &[],
    ) else {
        return None;
    };
    Some(classify_capability_output(
        output.code.unwrap_or(-1),
        &output.stdout,
        &output.stderr,
    ))
}

struct ProbeHome(PathBuf);

impl ProbeHome {
    fn create() -> std::io::Result<Self> {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);
        for _ in 0..16 {
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("oxide-codex-probe-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "could not allocate a unique Codex probe directory",
        ))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for ProbeHome {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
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
