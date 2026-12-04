//! Plan entries: what `check()` reported for each step before apply or dry-run.

/// Result of a read-only `check()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepCheck {
    /// The desired state already holds.
    Satisfied,
    /// The desired state does not hold; the text says why.
    Missing(String),
}
