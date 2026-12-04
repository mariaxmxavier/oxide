//! Steps 10, 12 and 13: `oxide-shell` validates the shell for Claude, configures Codex and
//! verifies the installation. Each runs on every install, so their checks are never cached.

use crate::application::steps::context::{Context, command};
use crate::domain::outcome::StepOutcome;

/// Runs `oxide-shell` with `args` and returns its exit code and output lines.
fn run_oxide_shell(
    cx: &Context<'_>,
    args: Vec<String>,
    on_line: &mut dyn FnMut(&str),
) -> Result<(i32, Vec<String>), String> {
    let program = cx.oxide_shell().display().to_string();
    cx.run(&command(&program, args, None), on_line)
}

/// First non-empty output line, used as the failure reason.
fn exit_message(code: i32, lines: &[String]) -> String {
    let first = lines
        .iter()
        .map(|line| line.trim())
        .find(|line| !line.is_empty())
        .unwrap_or("no output");
    format!("oxide-shell exited with code {code}: {first}")
}

/// Bash path as a string argument.
fn bash_arg(cx: &Context<'_>) -> Result<String, String> {
    Ok(cx.installed_bash()?.display().to_string())
}

/// Log directory as a string argument.
fn logs_arg(cx: &Context<'_>) -> String {
    cx.layout.logs_dir().display().to_string()
}

/// Step 10: `oxide-shell configure claude --shell <bash> --dry-run`. Runs before any env change.
pub fn configure_claude(
    cx: &Context<'_>,
    on_line: &mut dyn FnMut(&str),
) -> Result<StepOutcome, String> {
    let args = vec![
        "configure".to_owned(),
        "claude".to_owned(),
        "--shell".to_owned(),
        bash_arg(cx)?,
        "--dry-run".to_owned(),
    ];
    let (code, lines) = run_oxide_shell(cx, args, on_line)?;
    if code != 0 {
        return Err(exit_message(code, &lines));
    }
    Ok(StepOutcome::Ok(
        "validated the Sill shell for Claude Code".to_owned(),
    ))
}

/// Step 12: `oxide-shell configure codex`. Lines starting with `warning:` become a warning.
pub fn configure_codex(
    cx: &Context<'_>,
    on_line: &mut dyn FnMut(&str),
) -> Result<StepOutcome, String> {
    let codex_home = cx.layout.home.join(".codex").display().to_string();
    let args = vec![
        "configure".to_owned(),
        "codex".to_owned(),
        "--shell".to_owned(),
        bash_arg(cx)?,
        "--codex-home".to_owned(),
        codex_home,
        "--log-dir".to_owned(),
        logs_arg(cx),
    ];
    let (code, lines) = run_oxide_shell(cx, args, on_line)?;
    if code != 0 {
        return Err(exit_message(code, &lines));
    }
    let warnings: Vec<String> = lines
        .iter()
        .filter_map(|line| line.strip_prefix("warning:"))
        .map(|warning| warning.trim().to_owned())
        .collect();
    if warnings.is_empty() {
        Ok(StepOutcome::Ok("set Codex [windows] shell_path".to_owned()))
    } else {
        Ok(StepOutcome::Warn(warnings.join("; ")))
    }
}

/// Step 13: `oxide-shell verify --shell <bash> --log-dir <logs>`.
pub fn verify(cx: &Context<'_>, on_line: &mut dyn FnMut(&str)) -> Result<StepOutcome, String> {
    let args = vec![
        "verify".to_owned(),
        "--shell".to_owned(),
        bash_arg(cx)?,
        "--log-dir".to_owned(),
        logs_arg(cx),
    ];
    let (code, lines) = run_oxide_shell(cx, args, on_line)?;
    if code != 0 {
        return Err(exit_message(code, &lines));
    }
    Ok(StepOutcome::Ok("verified the Sill shell".to_owned()))
}
