//! `InstallService`: runs install, uninstall and status over the steps in order.
//!
//! For each step it runs `check()`, then `apply()` unless the step is satisfied and `--force`
//! is absent. It stops at the first `Failed`, appends one JSONL record per executed step and
//! prints the header, the step lines and the summary through the reporter.

use std::path::Path;

use crate::application::ports::Ports;
use crate::application::ports::log::LogRecord;
use crate::application::ports::reporter::Header;
use crate::application::steps::{self, Context, env};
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
    pub fn new(ports: Ports<'a>) -> Self {
        Self { ports }
    }

    /// Runs `oxide install`.
    pub fn install(&self, options: &Options) -> RunSummary {
        self.run(Flow::Install, options)
    }

    /// Runs `oxide uninstall`.
    pub fn uninstall(&self, options: &Options) -> RunSummary {
        self.run(Flow::Uninstall, options)
    }

    /// Runs `oxide status`: `check()` only. A missing step is counted as `planned`.
    pub fn status(&self, options: &Options) -> RunSummary {
        self.run(Flow::Status, options)
    }

    /// Shared loop for all three flows.
    fn run(&self, flow: Flow, options: &Options) -> RunSummary {
        let reporter = self.ports.reporter;
        let order = flow.order();
        let total = order.len();

        let cx = match Context::new(&self.ports, options, flow != Flow::Install) {
            Ok(cx) => cx,
            Err(message) => {
                let label = StepLabel {
                    number: 1,
                    total,
                    id: order[0],
                };
                let outcome = StepOutcome::Failed(message.clone());
                reporter.step_finished(&label, &outcome);
                let mut summary = RunSummary::default();
                count(&mut summary, &outcome);
                summary.failure = Some((label, message));
                reporter.summary(&summary);
                return summary;
            }
        };

        reporter.header(&Header {
            title: format!("Oxide {VERSION}: {}", flow.title()),
            rows: vec![
                ("home".to_owned(), cx.layout.home.display().to_string()),
                (
                    "local data".to_owned(),
                    cx.layout.local_app_data.display().to_string(),
                ),
                ("source".to_owned(), cx.source_dir().display().to_string()),
            ],
        });

        // Resolve the uninstall target before U2 or U3 can change user configuration or shims.
        // Dry runs keep their ordinary per-step, check-only reporting.
        if flow == Flow::Uninstall && !options.dry_run {
            if let Err(message) = cx.sill_version_dir() {
                let label = StepLabel {
                    number: total,
                    total,
                    id: StepId::UninstallSill,
                };
                if options.verbose {
                    reporter.step_started(&label);
                }
                let outcome = StepOutcome::Failed(format!("uninstall preflight: {message}"));
                reporter.step_finished(&label, &outcome);
                let mut summary = RunSummary::default();
                count(&mut summary, &outcome);
                summary.failure = Some((label, outcome.text().to_owned()));
                self.record(&cx, label.id, &outcome);
                reporter.summary(&summary);
                return summary;
            }
        }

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
                _ => self.execute(&cx, id),
            };
            count(&mut summary, &outcome);
            reporter.step_finished(&label, &outcome);

            let writes_log = flow != Flow::Status && !options.dry_run;
            if writes_log {
                self.record(&cx, id, &outcome);
            }
            if options.dry_run && id == StepId::SillSource && fork_unpinned(&cx) {
                reporter.message(
                    "warning: a real run stops at this step until the fork commit is pinned",
                );
            }
            if matches!(outcome, StepOutcome::Failed(_)) {
                summary.failure = Some((label, outcome.text().to_owned()));
                break;
            }
        }

        // The reporter prints the failure line ("Stopped at step ...") from the summary.
        if flow == Flow::Install && !options.dry_run && summary.failure.is_none() {
            if let Err(error) = cx.persist_pins() {
                summary.warnings += 1;
                reporter.message(&format!("warn: could not save installed pins: {error}"));
            }
        }
        reporter.summary(&summary);
        if summary.failure.is_none() {
            self.finish(flow, options, &cx);
        }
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
                reporter.message("Next: restart your terminal so PATH and SILL_TRACE take effect.");
                reporter.message("Next: run oxide status to re-check.");
            }
            Flow::Uninstall => {
                let bin_dir = cx.layout.bin_dir();
                if let Some(message) =
                    uninstall_manual_step(&bin_dir, cx.ports.fs.exists(&bin_dir.join("oxide.exe")))
                {
                    reporter.message(&message);
                }
                reporter.message(
                    "Codex [windows] shell_path is left in place; remove it by hand if no longer needed.",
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
    fn execute(&self, cx: &Context<'_>, id: StepId) -> StepOutcome {
        let options = cx.options;
        if !options.force
            && !steps::always_applies(id)
            && matches!(steps::check(cx, id), StepCheck::Satisfied)
        {
            return StepOutcome::Skipped("already done".to_owned());
        }
        let reporter = self.ports.reporter;
        let mut on_line = |line: &str| {
            if options.verbose {
                reporter.child_line(line);
            }
        };
        steps::apply(cx, id, &mut on_line)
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

/// Manual cleanup reminder for the final uninstall summary when `oxide.exe` remains installed.
fn uninstall_manual_step(bin_dir: &Path, oxide_exe_remains: bool) -> Option<String> {
    oxide_exe_remains.then(|| {
        format!(
            "Manual step: remove {} after this process exits; oxide.exe cannot remove itself.",
            bin_dir.display()
        )
    })
}

/// Status outcome: `ok` when satisfied, `planned` (missing) otherwise. Changes nothing.
fn status_outcome(cx: &Context<'_>, id: StepId) -> StepOutcome {
    match steps::check(cx, id) {
        StepCheck::Satisfied => StepOutcome::Ok("satisfied".to_owned()),
        StepCheck::Missing(reason) => StepOutcome::Planned(format!("missing: {reason}")),
    }
}

/// True when the fork commit is still the `TBD-*` placeholder (decision D4).
fn fork_unpinned(cx: &Context<'_>) -> bool {
    cx.pins()
        .is_ok_and(|pins| pins.sill.fork_commit.starts_with("TBD"))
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

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::uninstall_manual_step;

    #[test]
    fn uninstall_summary_mentions_bin_cleanup_when_oxide_exe_remains() {
        assert_eq!(
            uninstall_manual_step(Path::new("home/.oxide/bin"), true),
            Some(
                "Manual step: remove home/.oxide/bin after this process exits; oxide.exe cannot remove itself."
                    .to_owned()
            )
        );
    }

    #[test]
    fn uninstall_summary_omits_bin_cleanup_when_oxide_exe_is_absent() {
        assert_eq!(
            uninstall_manual_step(Path::new("home/.oxide/bin"), false),
            None
        );
    }
}
