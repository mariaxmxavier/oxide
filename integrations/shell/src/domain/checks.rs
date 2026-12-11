//! Contract checks: small shell invocations with an expected outcome.

use std::path::Path;

use crate::domain::environment::EnvironmentVariable;
use crate::domain::execution::input::ExecutionRequest;
use crate::domain::execution::output::ExecutionOutput;

/// What a passing check must observe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expectation {
    /// Required exit code.
    pub exit_code: i32,
    /// Required stdout condition.
    pub stdout: StdoutMatch,
}

/// Condition on the captured stdout bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StdoutMatch {
    /// Any stdout is accepted.
    Any,
    /// Stdout must equal these bytes exactly.
    Equals(Vec<u8>),
    /// Stdout (decoded lossily) must contain this text.
    Contains(String),
}

impl Expectation {
    /// Returns `None` when the output satisfies the expectation, or the reason it does not.
    #[must_use]
    pub fn mismatch(&self, output: &ExecutionOutput) -> Option<String> {
        if output.status.code() != Some(self.exit_code) {
            return Some(format!(
                "exit code {:?}, expected {}",
                output.status.code(),
                self.exit_code
            ));
        }
        match &self.stdout {
            StdoutMatch::Any => None,
            StdoutMatch::Equals(expected) if output.stdout == *expected => None,
            StdoutMatch::Equals(expected) => Some(format!(
                "stdout {:?}, expected {:?}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(expected)
            )),
            StdoutMatch::Contains(text)
                if String::from_utf8_lossy(&output.stdout).contains(text) =>
            {
                None
            }
            StdoutMatch::Contains(text) => Some(format!(
                "stdout {:?} does not contain {:?}",
                String::from_utf8_lossy(&output.stdout),
                text
            )),
        }
    }
}

/// One independent contract check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    /// Stable identifier used in reports.
    pub name: &'static str,
    /// Shell arguments, excluding the program name.
    pub argv: Vec<String>,
    /// Extra environment for this check only.
    pub env: Vec<EnvironmentVariable>,
    /// Bytes sent to stdin.
    pub stdin: Vec<u8>,
    /// Expected result.
    pub expectation: Expectation,
}

impl Check {
    /// Builds the execution request for this check in `workdir`.
    #[must_use]
    pub fn request(&self, workdir: &Path) -> ExecutionRequest {
        ExecutionRequest {
            argv: self.argv.clone(),
            cwd: workdir.to_path_buf(),
            env: self.env.clone(),
            env_remove: Vec::new(),
            stdin: self.stdin.clone(),
        }
    }
}

#[cfg(test)]
#[path = "../../tests/domain/checks/mod.rs"]
mod tests;
