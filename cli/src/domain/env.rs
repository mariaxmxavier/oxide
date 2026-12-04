//! User environment variable names and the prior-value record used for backups.

/// Variable pointing Sill at its trace file.
pub const SILL_TRACE: &str = "SILL_TRACE";
/// Variable telling Claude Code which `bash.exe` to use.
pub const CLAUDE_CODE_GIT_BASH_PATH: &str = "CLAUDE_CODE_GIT_BASH_PATH";
/// User PATH variable; Windows names it `Path`.
pub const PATH: &str = "Path";

/// Value of one user environment variable before Oxide changed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PriorValue {
    /// Variable name.
    pub name: String,
    /// Prior value, or `None` when the variable was absent.
    pub value: Option<String>,
}
