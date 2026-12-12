//! Captured result of one shell execution.

use crate::domain::execution::status::ExitStatus;

/// Bytes captured from a finished shell process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionOutput {
    /// Raw bytes written to stdout.
    pub stdout: Vec<u8>,
    /// Raw bytes written to stderr.
    pub stderr: Vec<u8>,
    /// Exit status reported by the operating system.
    pub status: ExitStatus,
    /// Process id of the spawned shell, when the runner can report it.
    pub pid: Option<u32>,
}
