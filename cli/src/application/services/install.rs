//! `InstallService`: runs install, uninstall and status over the steps in order.
//!
//! For each step it runs `check()`, then `apply()` unless the step is satisfied and `--force`
//! is absent. Install and uninstall hold the installation lock for the whole run, so two
//! operations cannot interleave. When an install fails, its transaction journal is rolled
//! back before the summary is printed. The run stops at the first `Failed`, and one JSONL
//! record is appended per executed step.

use crate::application::ports::Ports;
use crate::application::ports::log::LogRecord;
use crate::application::ports::reporter::Header;
use crate::application::steps::{self, Context, env, transaction};
use crate::domain::options::Options;
use crate::domain::outcome::{RunSummary, StepOutcome};
use crate::domain::plan::StepCheck;
use crate::domain::step::{StepId, StepLabel};

/// Version printed in the header.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Which command is running; selects the step order and the messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flow {
    Install,
    Uninstall,
    Status,
}

impl Flow {
    /// Steps of this flow in execution order.
    fn order(self) -> &'static [StepId] {
        match self {
            Flow::Install | Flow::Status => &StepId::INSTALL_ORDER,
            Flow::Uninstall => &StepId::UNINSTALL_ORDER,
        }
    }

    /// Word after `Oxide 0.1.0:` in the header.
    fn title(self) -> &'static str {
        match self {
            Flow::Install => "install",
            Flow::Uninstall => "uninstall",
            Flow::Status => "status",
        }
    }
}

/// Runs the install, uninstall and status flows over the injected ports.
pub struct InstallService<'a> {
    /// Ports used by every step.
    pub ports: Ports<'a>,
}

impl<'a> InstallService<'a> {
    /// Wraps the ports bundle built by the composition root.
    #[must_use]
    pub fn new(ports: Ports<'a>) -> Self {
        Self { ports }
    }

    /// Runs `oxide install`.
    #[must_use]
    pub fn install(&self, options: &Options) -> RunSummary {
        self.run(Flow::Install, options)
    }

    /// Runs `oxide uninstall`.
    #[must_use]
    pub fn uninstall(&self, options: &Options) -> RunSummary {
        self.run(Flow::Uninstall, options)
    }

    /// Runs `oxide status`: `check()` only. A missing step is counted as `planned`.
    #[must_use]
    pub fn status(&self, options: &Options) -> RunSummary {
        self.run(Flow::Status, options)
    }

    /// Shared loop for all three flows.
    fn run(&self, flow: Flow, options: &Options) -> RunSummary {
        let reporter = self.ports.reporter;
        let order = flow.order();
        let total = order.len();
        let first = StepLabel {
            number: 1,
            total,
            id: order[0],
        };

        let cx = match Context::new(&self.ports, options) {
            Ok(cx) => cx,
            Err(message) => return self.fail_early(first, message),
        };

        // Status and dry runs never write, so they never create the lock file.
        let mutating = flow != Flow::Status && !options.dry_run;
        let _lock = if mutating {
            match self.ports.state.lock(&cx.layout.oxide_dir()) {
                Ok(lock) => Some(lock),
                Err(error) => {
                    return self.fail_early(
                        first,
                        format!(
                            "cannot take the installation lock ({error}); another oxide install or uninstall may be running"
                        ),
                    );
                }
            }
        } else {
            None
        };

        reporter.header(&Header {
            title: format!("Oxide {VERSION}: {}", flow.title()),
            rows: vec![
                ("home".to_owned(), cx.layout.home.display().to_string()),
                (
                    "local data".to_owned(),
                    cx.layout.local_app_data.display().to_string(),
                ),
            ],
        });

        let mut summary = RunSummary::default();
        for (index, &id) in order.iter().enumerate() {
            let label = StepLabel {
                number: index + 1,
                total,
                id,
            };
            if options.verbose {
                reporter.step_started(&label);
            }
            let outcome = match flow {
                _ if env::is_user_env(id) && options.has_overrides() => {
                    StepOutcome::Skipped(env::OVERRIDES_REASON.to_owned())
                }
                Flow::Status => status_outcome(&cx, id),
                _ if options.dry_run => Self::dry_run_outcome(&cx, id),
                _ => Self::execute(&cx, id),
            };
            count(&mut summary, &outcome);
            reporter.step_finished(&label, &outcome);

            if flow != Flow::Status && !options.dry_run {
                self.record(&cx, id, &outcome);
            }
            if matches!(outcome, StepOutcome::Failed(_)) {
                summary.failure = Some((label, outcome.text().to_owned()));
                break;
            }
        }

        if summary.failure.is_some() && flow == Flow::Install && mutating {
            self.roll_back(&cx, &mut summary);
        }
        // The reporter prints the failure line ("Stopped at step ...") from the summary.
        reporter.summary(&summary);
        if summary.failure.is_none() {
            self.finish(flow, options, &cx);
        }
        summary
    }

    /// Rolls back the journaled changes of a failed install and reports the result.
    fn roll_back(&self, cx: &Context<'_>, summary: &mut RunSummary) {
        match transaction::rollback(cx) {
            Ok(None | Some(0)) => {}
            Ok(Some(undone)) => self.ports.reporter.message(&format!(
                "Rolled back {undone} change(s); the previously active runtime is unchanged."
            )),
            Err(error) => {
                self.ports
                    .reporter
                    .message(&format!("Rollback failed: {error}"));
                self.ports
                    .reporter
                    .message("Run oxide install again to retry the rollback before anything else.");
                summary.warnings += 1;
            }
        }
    }

    /// Reports a run that stopped before its first step.
    fn fail_early(&self, label: StepLabel, message: String) -> RunSummary {
        let outcome = StepOutcome::Failed(message.clone());
        self.ports.reporter.step_finished(&label, &outcome);
        let mut summary = RunSummary::default();
        count(&mut summary, &outcome);
        summary.failure = Some((label, message));
        self.ports.reporter.summary(&summary);
        summary
    }

    /// Closing messages after a run that did not fail.
    fn finish(&self, flow: Flow, options: &Options, cx: &Context<'_>) {
        let reporter = self.ports.reporter;
        if options.dry_run {
            reporter.message("Dry run: nothing was changed.");
            return;
        }
        match flow {
            Flow::Install => {
                reporter.message(
                    "Next: restart your terminal so PATH and OXIDE_TRACE_PATH take effect.",
                );
                reporter.message("Next: run oxide status to re-check.");
            }
            Flow::Uninstall => {
                let bin_dir = cx.layout.bin_dir();
                let running_inside = self
                    .ports
                    .running_exe
                    .as_ref()
                    .is_some_and(|exe| exe.starts_with(&bin_dir));
                if running_inside {
                    reporter.message(&format!(
                        "Manual step: remove {} after this process exits; oxide.exe cannot remove itself.",
                        bin_dir.display()
                    ));
                }
                reporter.message(
                    "Logs under ~/.oxide/logs and unrelated agent settings were preserved.",
                );
            }
            Flow::Status => {}
        }
    }

    /// Dry-run outcome: `check()` only, never `apply()`.
    fn dry_run_outcome(cx: &Context<'_>, id: StepId) -> StepOutcome {
        if steps::always_applies(id) {
            return StepOutcome::Planned("runs on every install".to_owned());
        }
        match steps::check(cx, id) {
            StepCheck::Satisfied => StepOutcome::Skipped("already done".to_owned()),
            StepCheck::Missing(reason) => StepOutcome::Planned(reason),
        }
    }

    /// Install or uninstall: skip when satisfied (unless `--force`), else apply.
    fn execute(cx: &Context<'_>, id: StepId) -> StepOutcome {
        if !cx.options.force
            && !steps::always_applies(id)
            && matches!(steps::check(cx, id), StepCheck::Satisfied)
        {
            return StepOutcome::Skipped("already done".to_owned());
        }
        steps::apply(cx, id)
    }

    /// Appends one JSONL record. A write failure is a warning and never changes the result.
    fn record(&self, cx: &Context<'_>, id: StepId, outcome: &StepOutcome) {
        let record = LogRecord {
            path: cx.layout.installation_log(),
            command: id.id(),
            outcome: outcome.kind(),
            detail: outcome.text().to_owned(),
        };
        if let Err(error) = self.ports.log.append(&record) {
            self.ports.reporter.message(&format!("warn: {error}"));
        }
    }
}

/// Status outcome: `ok` when satisfied, `planned` (missing) otherwise. Changes nothing.
fn status_outcome(cx: &Context<'_>, id: StepId) -> StepOutcome {
    match steps::check(cx, id) {
        StepCheck::Satisfied => StepOutcome::Ok("satisfied".to_owned()),
        StepCheck::Missing(reason) => StepOutcome::Planned(format!("missing: {reason}")),
    }
}

/// Adds one outcome to the counters.
fn count(summary: &mut RunSummary, outcome: &StepOutcome) {
    match outcome {
        StepOutcome::Ok(_) => summary.ok += 1,
        StepOutcome::Skipped(_) => summary.skipped += 1,
        StepOutcome::Warn(_) => summary.warnings += 1,
        StepOutcome::Failed(_) => summary.failed += 1,
        StepOutcome::Planned(_) => summary.planned += 1,
    }
}
