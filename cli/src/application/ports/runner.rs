//! Port for running child processes without a shell.

use std::path::PathBuf;

use thiserror::Error;

/// A program with argv, working directory and extra environment; never a shell string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSpec {
    /// Executable name or path.
    pub program: String,
    /// Arguments, passed as an argv array.
    pub args: Vec<String>,
    /// Working directory; inherits the current one when `None`.
    pub cwd: Option<PathBuf>,
    /// Extra environment variables for the child.
    pub env: Vec<(String, String)>,
    /// Gives the child the parent's stdin, stdout and stderr so it can prompt the user. Output
    /// is then not reported through `on_line`.
    pub inherit_stdio: bool,
}

/// The child process could not be started.
#[derive(Debug, Error)]
pub enum RunError {
    /// Spawning failed before the program ran.
    #[error("failed to start {program}: {reason}")]
    Spawn {
        /// Program that failed to start.
        program: String,
        /// Operating system message.
        reason: String,
    },
}

/// Runs child processes.
pub trait Runner {
    /// Runs `spec`, calling `on_line` for each stdout and stderr line as it arrives.
    ///
    /// # Errors
    /// Returns [`RunError::Spawn`] only when the process cannot start. A non-zero exit
    /// is `Ok(code)`; a signal kill is `Ok(-1)`.
    fn run(&self, spec: &CommandSpec, on_line: &mut dyn FnMut(&str)) -> Result<i32, RunError>;
}
