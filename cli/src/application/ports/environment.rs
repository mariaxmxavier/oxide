//! Port for process and user-scope environment variables.

use thiserror::Error;

/// Reading or writing a user environment variable failed.
#[derive(Debug, Error)]
#[error("cannot {action} user environment variable {name}: {reason}")]
pub struct EnvError {
    /// `read` or `write`.
    pub action: &'static str,
    /// Variable name.
    pub name: String,
    /// Underlying message.
    pub reason: String,
}

/// Environment variables.
pub trait Environment {
    /// Reads a variable from the current process environment.
    fn process_var(&self, name: &str) -> Option<String>;
    /// Reads a user-scope variable.
    ///
    /// # Errors
    /// Returns [`EnvError`] when the store cannot be read.
    fn get_user(&self, name: &str) -> Result<Option<String>, EnvError>;
    /// Sets a user-scope variable; `None` removes it. Values are never shell-interpolated.
    ///
    /// # Errors
    /// Returns [`EnvError`] when the store cannot be written.
    fn set_user(&self, name: &str, value: Option<&str>) -> Result<(), EnvError>;
    /// True when standard input and standard output are both terminals, so a child process can
    /// ask the user a question.
    fn interactive_terminal(&self) -> bool {
        use std::io::IsTerminal;
        std::io::stdin().is_terminal() && std::io::stdout().is_terminal()
    }
}
