//! Ports for running shell commands and supplying contract checks.

use thiserror::Error;

use crate::domain::checks::Check;
use crate::domain::environment::ShellPath;
use crate::domain::execution::input::ExecutionRequest;
use crate::domain::execution::output::ExecutionOutput;

/// Failure to run a shell process at all.
#[derive(Debug, Error)]
pub enum ExecutionError {
    /// The shell executable could not be started.
    #[error("failed to start {shell}: {reason}")]
    Spawn {
        /// Shell path that failed to start.
        shell: String,
        /// Underlying operating system message.
        reason: String,
    },
}

/// Runs a request through a specific shell executable.
pub trait ShellRunner {
    /// Runs `request` with `shell` and captures its output.
    ///
    /// # Errors
    /// Returns [`ExecutionError::Spawn`] when the process cannot be started.
    /// A non-zero exit code is not an error; it is part of the output.
    fn run(
        &self,
        shell: &ShellPath,
        request: &ExecutionRequest,
    ) -> Result<ExecutionOutput, ExecutionError>;
}

/// Source of contract checks that a shell flavour must pass.
pub trait ContractCheck {
    /// Returns the checks this contract requires, in a stable order.
    fn checks(&self) -> Vec<Check>;
}
