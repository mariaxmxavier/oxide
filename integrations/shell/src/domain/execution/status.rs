//! Exit status of a finished shell process.

/// Exit status; `code` is `None` when the process ended without one (for example, killed).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExitStatus {
    code: Option<i32>,
}

impl ExitStatus {
    /// Wraps a raw exit code.
    #[must_use]
    pub const fn new(code: Option<i32>) -> Self {
        Self { code }
    }

    /// Returns the exit code, if the process produced one.
    #[must_use]
    pub const fn code(self) -> Option<i32> {
        self.code
    }

    /// Returns `true` only for exit code 0.
    #[must_use]
    pub const fn success(self) -> bool {
        matches!(self.code, Some(0))
    }
}

#[cfg(test)]
#[path = "../../../tests/domain/execution/status/mod.rs"]
mod tests;
