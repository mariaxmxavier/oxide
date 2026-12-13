//! User environment variable names that Oxide owns.

/// Variable pointing Oxide's Brush trace file.
pub const OXIDE_TRACE_PATH: &str = "OXIDE_TRACE_PATH";
/// Variable pointing at Oxide's version-pinned RTK executable.
pub const OXIDE_RTK_PATH: &str = "OXIDE_RTK_PATH";
/// Variable telling Claude Code which `bash.exe` to use.
pub const CLAUDE_CODE_GIT_BASH_PATH: &str = "CLAUDE_CODE_GIT_BASH_PATH";
/// Variable telling Codex where its configuration lives; Oxide provides it when unset.
pub const CODEX_HOME: &str = "CODEX_HOME";
/// User PATH variable; Windows names it `Path`.
pub const PATH: &str = "Path";
