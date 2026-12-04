//! Port for terminal output. Implementations decide color and indentation.

use crate::domain::outcome::{RunSummary, StepOutcome};
use crate::domain::step::StepLabel;

/// Header block printed before the first step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    /// Title, for example `Oxide 0.1.0: install`.
    pub title: String,
    /// Label and value rows, aligned by the reporter.
    pub rows: Vec<(String, String)>,
}

/// Terminal output for a run.
pub trait Reporter {
    /// Prints the header.
    fn header(&self, header: &Header);
    /// Prints `[n/N] name ...` (verbose mode only, before child output).
    fn step_started(&self, label: &StepLabel);
    /// Prints one child output line, indented under the step.
    fn child_line(&self, line: &str);
    /// Prints the result line for a step.
    fn step_finished(&self, label: &StepLabel, outcome: &StepOutcome);
    /// Prints the summary counts and the failure, if any.
    fn summary(&self, summary: &RunSummary);
    /// Prints a free-text line (status details and next steps).
    fn message(&self, text: &str);
}
