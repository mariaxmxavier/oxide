//! Configure Codex bash: runs `oxide-shell doctor codex --fix --no-log` from the installed hook
//! helper. The doctor keeps `~/.oxide/bin` first on the user PATH and registers the
//! `oxide-bash` MCP server in the Codex `config.toml`, so stock Codex needs no fork.
//!
//! The doctor runs on every install so that its status line is always printed. An unchanged
//! result is a skipped outcome, so a repeated install still reports no change. The step is
//! skipped under `--home` or `--local-app-data`, because the doctor works on the real user PATH
//! and the real Codex home.

use serde_json::Value;

use super::context::{Context, command};
use super::payload::last_line;
use crate::domain::outcome::StepOutcome;
use crate::domain::plan::StepCheck;

/// Outcome text when the step is skipped under path overrides.
const OVERRIDE_REASON: &str = "skipped: --home or --local-app-data redirects the profile, \
     so the Codex doctor (user PATH and real Codex home) is not run";

/// Result of one doctor run.
struct Doctor {
    /// Process exit code: 0 ok or fixed, 1 drift remains, 2 usage error.
    code: i32,
    /// `status` from the doctor JSON: `ok`, `fixed` or `drift`.
    status: String,
    /// The doctor's human line, `oxide: codex shell -> ...`.
    line: String,
}

/// Runs `oxide-shell doctor codex [--fix] --no-log` from the hook helper path.
fn run_doctor(cx: &Context<'_>, fix: bool) -> Result<Doctor, String> {
    let mut args = vec!["doctor".to_owned(), "codex".to_owned()];
    if fix {
        args.push("--fix".to_owned());
    }
    args.push("--no-log".to_owned());
    let mut spec = command(&cx.layout.hook_helper().display().to_string(), args, None);
    spec.env
        .push(("OXIDE_TRACE_PATH".to_owned(), String::new()));
    let (code, lines) = cx.run(&spec, &mut |_| {})?;
    let report = lines.iter().find_map(|line| {
        serde_json::from_str::<Value>(line)
            .ok()
            .filter(|doc| doc.get("checks").is_some())
    });
    let Some(report) = report else {
        return Err(format!(
            "codex doctor exited {code} without a report: {}",
            last_line(&lines)
        ));
    };
    Ok(Doctor {
        code,
        status: report["status"].as_str().unwrap_or_default().to_owned(),
        line: report["line"].as_str().unwrap_or_default().to_owned(),
    })
}

/// Status check: the doctor finds no drift. Changes nothing.
///
/// # Errors
/// Returns a message when the doctor cannot run.
pub fn check(cx: &Context<'_>) -> Result<StepCheck, String> {
    if cx.options.has_overrides() {
        return Ok(StepCheck::Satisfied);
    }
    let doctor = run_doctor(cx, false)?;
    Ok(if doctor.code == 0 {
        StepCheck::Satisfied
    } else {
        StepCheck::Missing(doctor.line)
    })
}

/// Runs the doctor with `--fix`. A repaired state is `Ok`, an unchanged one `Skipped`, and
/// remaining drift a `Warn`; each carries the doctor's line.
///
/// # Errors
/// Returns a message when the doctor cannot run or does not answer with a report.
pub fn apply(cx: &Context<'_>) -> Result<StepOutcome, String> {
    if cx.options.has_overrides() {
        return Ok(StepOutcome::Skipped(OVERRIDE_REASON.to_owned()));
    }
    let doctor = run_doctor(cx, true)?;
    Ok(match (doctor.code, doctor.status.as_str()) {
        (0, "fixed") => StepOutcome::Ok(doctor.line),
        (0, _) => StepOutcome::Skipped(doctor.line),
        (1, _) => StepOutcome::Warn(doctor.line),
        (code, _) => StepOutcome::Failed(format!("codex doctor exited {code}: {}", doctor.line)),
    })
}

/// Dry-run outcome: the doctor is run without `--fix`, so nothing changes.
#[must_use]
pub fn preview(cx: &Context<'_>) -> StepOutcome {
    if cx.options.has_overrides() {
        return StepOutcome::Skipped(OVERRIDE_REASON.to_owned());
    }
    if !cx.ports.fs.exists(&cx.layout.hook_helper()) {
        return StepOutcome::Planned(
            "runs after install: oxide-shell doctor codex --fix".to_owned(),
        );
    }
    match run_doctor(cx, false) {
        Ok(doctor) if doctor.code == 0 => StepOutcome::Skipped(doctor.line),
        Ok(doctor) => StepOutcome::Planned(doctor.line),
        Err(message) => StepOutcome::Planned(message),
    }
}
