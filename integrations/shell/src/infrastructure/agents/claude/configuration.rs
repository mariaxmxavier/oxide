//! Claude Code configuration.
//!
//! Two parts. The environment value `CLAUDE_CODE_GIT_BASH_PATH` is validated
//! here and written by the PowerShell installer. The `PreToolUse` hook that
//! tags subagent Bash calls is merged into `~/.claude/settings.json` by
//! [`AgentConfigurator::apply`]. The merge keeps other hooks and settings; the
//! previous file is copied to `settings.json.oxide-bak-<timestamp>` first.
//!
//! When the installed native executable does not contain the variable name,
//! the plan is `unsupported`: nothing is read, written, or backed up.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::capability::{GitBashPathSupport, locate_native_executable, support_in_executable};
use crate::application::ports::configuration::{
    AgentConfigurator, Clock, ConfigurationError, ConfigurationPlan, ConfigurationStatus, FileStore,
};
use crate::application::ports::discovery::ShellProbe;
use crate::domain::commands::Agent;
use crate::domain::environment::{EnvironmentVariable, ShellPath};
use crate::infrastructure::agents::run_agent_probe;

/// Environment variable that Claude Code reads to find its Bash.
pub const GIT_BASH_PATH_VARIABLE: &str = "CLAUDE_CODE_GIT_BASH_PATH";
/// Settings file inside `~/.claude`.
pub const SETTINGS_FILE: &str = "settings.json";
/// Hook subcommand that `oxide-shell` runs for `PreToolUse`.
pub const HOOK_SUBCOMMAND: &str = "hook claude-pre-tool-use";
/// Command registered in `hooks.PreToolUse`. `~` is expanded by the hook shell,
/// so the entry is portable across user profiles.
pub const HOOK_COMMAND: &str = "~/.oxide/bin/oxide-shell.exe hook claude-pre-tool-use";
/// Tool the hook applies to.
const HOOK_MATCHER: &str = "Bash";
const CLAUDE_PROGRAMS: &[&str] = &["claude", "claude.cmd"];

/// Identity of the installed Claude Code CLI, from `claude --version`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaudeCliIdentity {
    /// The command exited 0 and its output names Claude Code.
    ClaudeCode,
    /// No `claude` executable was found on `PATH`.
    Absent,
    /// An executable ran, but it did not report success or name Claude Code.
    Unexpected(Option<i32>),
}

/// Reports whether the installed `claude` executable is Claude Code.
pub trait ClaudeCliProbe {
    /// Runs the version probe.
    ///
    /// # Errors
    /// Returns [`ConfigurationError::AgentProbe`] when the executable exists
    /// but cannot be started.
    fn identity(&self) -> Result<ClaudeCliIdentity, ConfigurationError>;

    /// Reports whether the installed executable reads `CLAUDE_CODE_GIT_BASH_PATH`.
    ///
    /// # Errors
    /// Returns [`ConfigurationError::AgentProbe`] when the native executable
    /// exists but cannot be read.
    fn git_bash_path_support(&self) -> Result<GitBashPathSupport, ConfigurationError>;
}

/// Runs `claude --version` from the temporary directory and inspects the native
/// executable on `PATH` without starting it again.
pub struct InstalledClaudeCli;

impl ClaudeCliProbe for InstalledClaudeCli {
    fn identity(&self) -> Result<ClaudeCliIdentity, ConfigurationError> {
        let cwd = std::env::temp_dir();
        let Some(output) = run_agent_probe(
            Agent::Claude,
            CLAUDE_PROGRAMS,
            &["--version".to_owned()],
            &cwd,
            &[],
        )?
        else {
            return Ok(ClaudeCliIdentity::Absent);
        };
        Ok(classify_version_output(output.code, &output.stdout))
    }

    fn git_bash_path_support(&self) -> Result<GitBashPathSupport, ConfigurationError> {
        let path_var = std::env::var_os("PATH").unwrap_or_default();
        let Some(executable) = locate_native_executable(&path_var) else {
            return Ok(GitBashPathSupport::Undetermined);
        };
        support_in_executable(&executable).map_err(|error| ConfigurationError::AgentProbe {
            agent: Agent::Claude.name(),
            reason: format!("cannot read {}: {error}", executable.display()),
        })
    }
}

/// Classifies the result of `claude --version`.
#[must_use]
pub fn classify_version_output(code: Option<i32>, stdout: &[u8]) -> ClaudeCliIdentity {
    if code == Some(0) && String::from_utf8_lossy(stdout).contains("(Claude Code)") {
        ClaudeCliIdentity::ClaudeCode
    } else {
        ClaudeCliIdentity::Unexpected(code)
    }
}

/// Validates a Brush shell for Claude Code, produces the environment value, and
/// merges the subagent hook into the user settings.
pub struct ClaudeConfigurator<'a> {
    probe: &'a dyn ShellProbe,
    cli: &'a dyn ClaudeCliProbe,
    files: &'a dyn FileStore,
    clock: &'a dyn Clock,
}

impl<'a> ClaudeConfigurator<'a> {
    /// Creates the configurator. `probe` verifies that the shell is the pinned Brush build.
    #[must_use]
    pub fn new(probe: &'a dyn ShellProbe, files: &'a dyn FileStore, clock: &'a dyn Clock) -> Self {
        static CLI: InstalledClaudeCli = InstalledClaudeCli;
        Self::with_cli(probe, &CLI, files, clock)
    }

    /// Creates the configurator with an injected CLI probe.
    #[must_use]
    pub const fn with_cli(
        probe: &'a dyn ShellProbe,
        cli: &'a dyn ClaudeCliProbe,
        files: &'a dyn FileStore,
        clock: &'a dyn Clock,
    ) -> Self {
        Self {
            probe,
            cli,
            files,
            clock,
        }
    }
}

impl AgentConfigurator for ClaudeConfigurator<'_> {
    fn plan(
        &self,
        shell: &ShellPath,
        home: &Path,
    ) -> Result<ConfigurationPlan, ConfigurationError> {
        match self.cli.identity()? {
            ClaudeCliIdentity::ClaudeCode => {}
            ClaudeCliIdentity::Absent => {
                return Ok(ConfigurationPlan::skipped(
                    Agent::Claude,
                    ConfigurationStatus::AgentAbsent,
                    "Claude Code is not installed; configuration was skipped",
                ));
            }
            ClaudeCliIdentity::Unexpected(code) => {
                return Err(ConfigurationError::AgentProbe {
                    agent: Agent::Claude.name(),
                    reason: format!("unexpected --version result (exit {code:?})"),
                });
            }
        }
        if self.cli.git_bash_path_support()? == GitBashPathSupport::Unsupported {
            return Ok(ConfigurationPlan::skipped(
                Agent::Claude,
                ConfigurationStatus::Unsupported,
                "installed Claude Code does not read CLAUDE_CODE_GIT_BASH_PATH; configuration was skipped",
            ));
        }
        if !self.files.is_file(shell.as_path()) {
            return Err(ConfigurationError::InvalidShell(format!(
                "shell does not exist: {}",
                shell.display()
            )));
        }
        self.probe.version(shell)?;
        let target = home.join(".claude").join(SETTINGS_FILE);
        let existing = self
            .files
            .read(&target)
            .map_err(|error| io_error(&target, &error))?
            .unwrap_or_default();
        let merged = merge_pre_tool_use_hook(&existing, HOOK_COMMAND)?;
        let status = if merged.is_some() {
            ConfigurationStatus::Configured
        } else {
            ConfigurationStatus::Unchanged
        };
        Ok(ConfigurationPlan {
            agent: Agent::Claude,
            target: Some(target),
            status,
            previous_content: None,
            content: merged,
            env: vec![EnvironmentVariable::new(
                GIT_BASH_PATH_VARIABLE,
                shell.display(),
            )],
            summary: format!(
                "set {GIT_BASH_PATH_VARIABLE} to the Brush shell; register the subagent PreToolUse hook"
            ),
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

impl ClaudeConfigurator<'_> {
    /// `settings.json.oxide-bak-<ts>`, with a counter when the name is taken.
    fn free_backup_path(&self, target: &Path) -> PathBuf {
        let base = format!(
            "{SETTINGS_FILE}.oxide-bak-{}",
            self.clock.compact_timestamp()
        );
        let mut candidate = target.with_file_name(&base);
        let mut counter = 1_u32;
        while self.files.is_file(&candidate) {
            candidate = target.with_file_name(format!("{base}-{counter}"));
            counter += 1;
        }
        candidate
    }
}

/// Returns `existing` with the Oxide `PreToolUse` hook for `Bash` registered,
/// or `None` when that hook is already present with this exact command.
///
/// An older Oxide entry with a different command is updated in place. Other
/// hooks, matchers, and settings are left as they are. Calling it on its own
/// output returns `None`.
///
/// # Errors
/// Returns [`ConfigurationError::Json`] when `existing` is not a JSON object or
/// `hooks` / `hooks.PreToolUse` has an unexpected shape.
pub fn merge_pre_tool_use_hook(
    existing: &str,
    command: &str,
) -> Result<Option<String>, ConfigurationError> {
    let mut root: Value = if existing.trim().is_empty() {
        json!({})
    } else {
        serde_json::from_str(existing)
            .map_err(|error| ConfigurationError::Json(error.to_string()))?
    };
    let groups = pre_tool_use_groups(&mut root)?;
    let present = groups.iter().any(|group| {
        hook_entries(group).any(|hook| hook.get("command").and_then(Value::as_str) == Some(command))
    });
    if present {
        return Ok(None);
    }
    let mut stale = false;
    for group in groups.iter_mut() {
        let Some(hooks) = group.get_mut("hooks").and_then(Value::as_array_mut) else {
            continue;
        };
        for hook in hooks.iter_mut() {
            let is_oxide = hook
                .get("command")
                .and_then(Value::as_str)
                .is_some_and(is_oxide_command);
            if is_oxide {
                hook["command"] = Value::String(command.to_owned());
                stale = true;
            }
        }
    }
    if !stale {
        let entry = json!({ "type": "command", "command": command });
        let slot = groups.iter().position(|group| {
            group.get("matcher").and_then(Value::as_str) == Some(HOOK_MATCHER)
                && group.get("hooks").is_some_and(Value::is_array)
        });
        match slot {
            Some(index) => {
                if let Some(hooks) = groups[index].get_mut("hooks").and_then(Value::as_array_mut) {
                    hooks.push(entry);
                }
            }
            None => groups.push(json!({ "matcher": HOOK_MATCHER, "hooks": [entry] })),
        }
    }
    let mut text = serde_json::to_string_pretty(&root)
        .map_err(|error| ConfigurationError::Json(error.to_string()))?;
    text.push('\n');
    Ok(Some(text))
}

/// Returns the `hooks.PreToolUse` array, creating the path when absent.
fn pre_tool_use_groups(root: &mut Value) -> Result<&mut Vec<Value>, ConfigurationError> {
    let object = root
        .as_object_mut()
        .ok_or_else(|| json_error("settings.json must contain a JSON object"))?;
    let hooks = object
        .entry("hooks")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or_else(|| json_error("settings.json `hooks` must be an object"))?;
    hooks
        .entry("PreToolUse")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .ok_or_else(|| json_error("settings.json `hooks.PreToolUse` must be an array"))
}

fn hook_entries(group: &Value) -> impl Iterator<Item = &Value> {
    group
        .get("hooks")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

/// True for commands that `oxide-shell` registered for the subagent hook.
fn is_oxide_command(command: &str) -> bool {
    command.contains("oxide-shell") && command.contains(HOOK_SUBCOMMAND)
}

fn json_error(message: &str) -> ConfigurationError {
    ConfigurationError::Json(message.to_owned())
}

fn io_error(path: &Path, error: &std::io::Error) -> ConfigurationError {
    ConfigurationError::Io {
        path: path.display().to_string(),
        reason: error.to_string(),
    }
}

#[cfg(test)]
#[path = "../../../../tests/infrastructure/agents/claude/configuration/mod.rs"]
mod tests;
