//! Input describing one command run through a shell.

use std::path::PathBuf;

use crate::domain::environment::EnvironmentVariable;

/// One shell invocation: arguments, working directory, extra environment and stdin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionRequest {
    /// Arguments passed to the shell executable, excluding the program name.
    pub argv: Vec<String>,
    /// Working directory of the child process.
    pub cwd: PathBuf,
    /// Variables added on top of the inherited environment.
    pub env: Vec<EnvironmentVariable>,
    /// Names of inherited variables removed from the child's environment.
    ///
    /// Applied after `env`, so a name listed here is absent even when inherited.
    pub env_remove: Vec<String>,
    /// Bytes written to the child's stdin before it is closed.
    pub stdin: Vec<u8>,
}

impl ExecutionRequest {
    /// Creates a request with no extra environment, no removed variables and empty stdin.
    #[must_use]
    pub const fn new(argv: Vec<String>, cwd: PathBuf) -> Self {
        Self {
            argv,
            cwd,
            env: Vec::new(),
            env_remove: Vec::new(),
            stdin: Vec::new(),
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/domain/execution/input/mod.rs"]
mod tests;
