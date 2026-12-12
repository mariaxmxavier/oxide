//! Command kinds and value objects understood by the domain.

/// Agent whose configuration `oxide-shell` can write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Agent {
    /// `OpenAI` Codex CLI, configured through `[windows] shell_path`.
    Codex,
    /// Claude Code, configured through the `CLAUDE_CODE_GIT_BASH_PATH` variable.
    Claude,
}

impl Agent {
    /// Returns the lowercase name used on the command line and in logs.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Claude => "claude",
        }
    }
}

/// Whether a command may write files or environment values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DryRun(bool);

impl DryRun {
    /// Creates a dry-run flag.
    #[must_use]
    pub const fn new(enabled: bool) -> Self {
        Self(enabled)
    }

    /// Returns `true` when the command must only report its plan.
    #[must_use]
    pub const fn is_enabled(self) -> bool {
        self.0
    }
}

/// Top-level command accepted by `oxide-shell`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandKind {
    /// `discover`: locate the pinned Brush `bash.exe`.
    Discover,
    /// `configure codex`: write `[windows] shell_path` into Codex `config.toml`.
    ConfigureCodex,
    /// `configure claude`: validate the value for `CLAUDE_CODE_GIT_BASH_PATH`.
    ConfigureClaude,
    /// `verify`: run the shell contract checks.
    Verify,
}

impl CommandKind {
    /// Returns the command as typed on the command line and recorded in logs.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Discover => "discover",
            Self::ConfigureCodex => "configure codex",
            Self::ConfigureClaude => "configure claude",
            Self::Verify => "verify",
        }
    }

    /// Returns the agent a `configure` command targets, or `None` for other commands.
    #[must_use]
    pub const fn agent(self) -> Option<Agent> {
        match self {
            Self::ConfigureCodex => Some(Agent::Codex),
            Self::ConfigureClaude => Some(Agent::Claude),
            Self::Discover | Self::Verify => None,
        }
    }

    /// Returns `true` for commands that may write files when not in dry-run mode.
    #[must_use]
    pub const fn writes_configuration(self) -> bool {
        matches!(self, Self::ConfigureCodex)
    }
}

#[cfg(test)]
#[path = "../../tests/domain/commands/mod.rs"]
mod tests;
