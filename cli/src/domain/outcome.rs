//! Result of applying a step and the run-level summary.

/// Result of one step. Rendered as `ok`, `skipped (...)`, `warn: ...`, `FAILED: ...`, `planned: ...`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepOutcome {
    /// The step changed something; the text is a short detail.
    Ok(String),
    /// The step was already satisfied or intentionally not applicable; the text is the reason.
    Skipped(String),
    /// The step completed with a non-fatal problem.
    Warn(String),
    /// The step failed; the run stops after it.
    Failed(String),
    /// Dry-run: what would change.
    Planned(String),
}

impl StepOutcome {
    /// The detail text carried by any variant.
    #[must_use]
    pub fn text(&self) -> &str {
        match self {
            StepOutcome::Ok(t)
            | StepOutcome::Skipped(t)
            | StepOutcome::Warn(t)
            | StepOutcome::Failed(t)
            | StepOutcome::Planned(t) => t.as_str(),
        }
    }

    /// Stable lowercase kind used in JSONL records.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            StepOutcome::Ok(_) => "ok",
            StepOutcome::Skipped(_) => "skipped",
            StepOutcome::Warn(_) => "warn",
            StepOutcome::Failed(_) => "failed",
            StepOutcome::Planned(_) => "planned",
        }
    }
}

/// Counts and the first failure for the final summary line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunSummary {
    /// Steps that changed something.
    pub ok: usize,
    /// Steps skipped because they were already satisfied or not applicable.
    pub skipped: usize,
    /// Steps that completed with a warning.
    pub warnings: usize,
    /// Steps that failed (at most one, because the run stops).
    pub failed: usize,
    /// Dry-run steps that would run.
    pub planned: usize,
    /// Step that failed, with its message, when `failed > 0`.
    pub failure: Option<(super::step::StepLabel, String)>,
}
