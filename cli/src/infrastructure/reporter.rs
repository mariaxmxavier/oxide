//! `TerminalReporter`: step lines, indented child output, color when stdout is a terminal.
//!
//! Output format follows `docs/architecture/oxide-install.md` section 3. Color is ANSI
//! and only used when stdout is a terminal and `NO_COLOR` is unset.

use std::cell::{Cell, RefCell};
use std::io::{self, IsTerminal, Write};

use crate::application::ports::reporter::{Header, Reporter};
use crate::domain::outcome::{RunSummary, StepOutcome};
use crate::domain::step::{StepId, StepLabel};

/// Indent used for child output lines, before the `|` marker.
const CHILD_INDENT: &str = "      ";
/// ANSI code for dimmed text (child lines).
const DIM: &str = "2";
/// ANSI code for bold text (headers and summary).
const BOLD: &str = "1";
/// ANSI code for green text (`ok`).
const GREEN: &str = "32";
/// ANSI code for cyan text (`skipped`).
const CYAN: &str = "36";
/// ANSI code for yellow text (`warn`).
const YELLOW: &str = "33";
/// ANSI code for bold red text (`FAILED`).
const RED: &str = "1;31";
/// ANSI code for blue text (`planned`).
const BLUE: &str = "34";

/// Writes the run's output to stdout.
///
/// On a terminal the start line `[n/N] name ...` is written without a newline and the result
/// completes it in place. Otherwise the start line is held back and written only when child
/// output follows it, so a plain run prints each step once.
#[derive(Debug)]
pub struct TerminalReporter {
    color: bool,
    /// Stdout is a terminal: start lines can be completed in place.
    interactive: bool,
    /// Non-terminal start line waiting for child output to decide whether to print it.
    pending: RefCell<Option<String>>,
    /// Terminal start line written without a newline, waiting for its result.
    inline: Cell<bool>,
}

impl TerminalReporter {
    /// Creates a reporter with color on or off, writing to a non-terminal.
    #[must_use]
    pub const fn new(color: bool) -> Self {
        Self {
            color,
            interactive: false,
            pending: RefCell::new(None),
            inline: Cell::new(false),
        }
    }

    /// Creates a reporter that uses color only when stdout is a terminal and `NO_COLOR`
    /// is unset.
    #[must_use]
    pub fn for_stdout() -> Self {
        let interactive = io::stdout().is_terminal();
        let color = interactive && std::env::var_os("NO_COLOR").is_none();
        Self {
            interactive,
            ..Self::new(color)
        }
    }

    /// Wraps `text` in an ANSI sequence when color is on.
    fn paint(&self, code: &str, text: &str) -> String {
        if self.color {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }

    /// Writes one line to stdout. Write errors are ignored: output is best effort.
    fn line(text: &str) {
        let mut out = io::stdout().lock();
        let _ = writeln!(out, "{text}");
        let _ = out.flush();
    }

    /// Writes raw text to stdout without a newline. Write errors are ignored.
    fn raw(text: &str) {
        let mut out = io::stdout().lock();
        let _ = write!(out, "{text}");
        let _ = out.flush();
    }

    /// Renders the result text of a step, colored by kind.
    fn outcome_text(&self, outcome: &StepOutcome) -> String {
        match outcome {
            StepOutcome::Ok(detail) if detail.is_empty() => self.paint(GREEN, "ok"),
            StepOutcome::Ok(detail) => format!("{} ({detail})", self.paint(GREEN, "ok")),
            StepOutcome::Skipped(reason) => self.paint(CYAN, &format!("skipped ({reason})")),
            StepOutcome::Warn(message) => self.paint(YELLOW, &format!("warn: {message}")),
            StepOutcome::Failed(message) => self.paint(RED, &format!("FAILED: {message}")),
            StepOutcome::Planned(what) => self.paint(BLUE, &format!("planned: {what}")),
        }
    }

    /// Renders `[n/N] name ... <result>` for a step.
    fn step_result_line(&self, label: &StepLabel, outcome: &StepOutcome) -> String {
        format!(
            "[{}/{}] {} ... {}",
            label.number,
            label.total,
            label.id.name(),
            self.outcome_text(outcome)
        )
    }
}

impl Reporter for TerminalReporter {
    fn header(&self, header: &Header) {
        Self::line(&self.paint(BOLD, &header.title));
        let width = header
            .rows
            .iter()
            .map(|(label, _)| label.chars().count())
            .max()
            .unwrap_or(0);
        for (label, value) in &header.rows {
            Self::line(&format!("  {label:<width$}  {value}"));
        }
    }

    fn step_started(&self, label: &StepLabel) {
        let start = format!("[{}/{}] {} ...", label.number, label.total, label.id.name());
        if self.interactive {
            Self::raw(&start);
            self.inline.set(true);
        } else {
            *self.pending.borrow_mut() = Some(start);
        }
    }

    fn child_line(&self, line: &str) {
        if let Some(start) = self.pending.borrow_mut().take() {
            Self::line(&start);
        }
        if self.inline.replace(false) {
            Self::line("");
        }
        Self::line(&self.paint(DIM, &format!("{CHILD_INDENT}| {line}")));
    }

    fn step_finished(&self, label: &StepLabel, outcome: &StepOutcome) {
        self.pending.borrow_mut().take();
        if self.inline.replace(false) {
            // Complete the start line in place.
            Self::raw("\r\x1b[2K");
        }
        Self::line(&self.step_result_line(label, outcome));
    }

    fn summary(&self, summary: &RunSummary) {
        Self::line("");
        let warning_word = if summary.warnings == 1 {
            "warning"
        } else {
            "warnings"
        };
        let planned = if summary.planned > 0 {
            format!(", {} planned", summary.planned)
        } else {
            String::new()
        };
        let counts = format!(
            "{} ok, {} skipped, {} {warning_word}, {} failed{planned}",
            summary.ok, summary.skipped, summary.warnings, summary.failed
        );
        Self::line(&self.paint(BOLD, &format!("Done: {counts}.")));
        if let Some((label, message)) = &summary.failure {
            let command = if matches!(
                label.id,
                StepId::UninstallEnv | StepId::UninstallAgents | StepId::UninstallRelease
            ) {
                "oxide uninstall --verbose"
            } else {
                "oxide install --verbose"
            };
            Self::line(&self.paint(
                RED,
                &format!(
                    "Stopped at step {} ({}): {message}. Fix the cause and rerun {command}; completed steps are skipped.",
                    label.number,
                    label.id.name()
                ),
            ));
        }
    }

    fn message(&self, text: &str) {
        Self::line(text);
    }
}
