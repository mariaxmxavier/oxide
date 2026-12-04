//! Steps 10, 12, 13 and 14: `oxide-shell` validates the shell for Claude, configures Codex,
//! registers the Claude `PreToolUse` hook and verifies the installation. Each runs on every
//! install, so their checks are never cached.

use crate::application::steps::context::{Context, command};
use crate::domain::outcome::StepOutcome;

/// Runs `oxide-shell` with `args` and returns its exit code and output lines.
fn run_oxide_shell(
    cx: &Context<'_>,
    args: Vec<String>,
    on_line: &mut dyn FnMut(&str),
) -> Result<(i32, Vec<String>), String> {
    run_oxide_shell_with_env(cx, args, Vec::new(), on_line)
}

fn run_oxide_shell_with_env(
    cx: &Context<'_>,
    args: Vec<String>,
    env: Vec<(String, String)>,
    on_line: &mut dyn FnMut(&str),
) -> Result<(i32, Vec<String>), String> {
    let program = cx.oxide_shell().display().to_string();
    let mut spec = command(&program, args, None);
    spec.env = env;
    cx.run(&spec, on_line)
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
    Ok(outcome_from_warnings(
        &lines,
        "set Codex [windows] shell_path",
    ))
}

/// Step 13: `oxide-shell configure claude --shell <bash> --log-dir <logs>`. Registers the
/// subagent `PreToolUse` hook in `~/.claude/settings.json`; the command backs up the file first
/// and is idempotent. Lines starting with `warning:` become a warning.
pub fn configure_claude_hook(
    cx: &Context<'_>,
    on_line: &mut dyn FnMut(&str),
) -> Result<StepOutcome, String> {
    let args = vec![
        "configure".to_owned(),
        "claude".to_owned(),
        "--shell".to_owned(),
        bash_arg(cx)?,
        "--log-dir".to_owned(),
        logs_arg(cx),
    ];
    let (code, lines) = run_oxide_shell(cx, args, on_line)?;
    if code != 0 {
        return Err(exit_message(code, &lines));
    }
    Ok(outcome_from_warnings(
        &lines,
        "registered the Claude PreToolUse hook",
    ))
}

/// `Warn` with the joined `warning:` lines when there are any, otherwise `Ok(ok_text)`.
fn outcome_from_warnings(lines: &[String], ok_text: &str) -> StepOutcome {
    let warnings: Vec<String> = lines
        .iter()
        .filter_map(|line| line.strip_prefix("warning:"))
        .map(|warning| warning.trim().to_owned())
        .collect();
    if warnings.is_empty() {
        StepOutcome::Ok(ok_text.to_owned())
    } else {
        StepOutcome::Warn(warnings.join("; "))
    }
}

/// Step 14: `oxide-shell verify --shell <bash> --log-dir <logs>`.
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

/// Builds the Codex configuration probe command; `--dry-run` keeps it read-only.
fn codex_check_args(shell: &str, codex_home: &str, log_dir: &str) -> Vec<String> {
    vec![
        "configure".to_owned(),
        "codex".to_owned(),
        "--shell".to_owned(),
        shell.to_owned(),
        "--codex-home".to_owned(),
        codex_home.to_owned(),
        "--log-dir".to_owned(),
        log_dir.to_owned(),
        "--dry-run".to_owned(),
        "--no-log".to_owned(),
    ]
}

fn claude_check_args(shell: &str) -> Vec<String> {
    vec![
        "configure".to_owned(),
        "claude".to_owned(),
        "--shell".to_owned(),
        shell.to_owned(),
        "--dry-run".to_owned(),
        "--no-log".to_owned(),
    ]
}

fn verify_check_args(shell: &str, log_dir: &str) -> Vec<String> {
    vec![
        "verify".to_owned(),
        "--shell".to_owned(),
        shell.to_owned(),
        "--log-dir".to_owned(),
        log_dir.to_owned(),
        "--no-log".to_owned(),
    ]
}

fn check_outcome(code: i32, lines: &[String]) -> crate::domain::plan::StepCheck {
    use crate::domain::plan::StepCheck;
    if code == 0 {
        StepCheck::Satisfied
    } else {
        StepCheck::Missing(exit_message(code, lines))
    }
}

/// Reads the `changed` flag of a dry-run `configure` report: satisfied when it is `false`.
fn changed_check_outcome(
    code: i32,
    lines: &[String],
    stale: &str,
    invalid: &str,
) -> crate::domain::plan::StepCheck {
    use crate::domain::plan::StepCheck;
    if code != 0 {
        return check_outcome(code, lines);
    }
    let changed = lines.iter().find_map(|line| {
        serde_json::from_str::<serde_json::Value>(line)
            .ok()
            .and_then(|value| value.get("changed")?.as_bool())
    });
    match changed {
        Some(false) => StepCheck::Satisfied,
        Some(true) => StepCheck::Missing(stale.to_owned()),
        None => StepCheck::Missing(invalid.to_owned()),
    }
}

fn codex_check_outcome(code: i32, lines: &[String]) -> crate::domain::plan::StepCheck {
    changed_check_outcome(
        code,
        lines,
        "Codex shell configuration is missing or stale",
        "oxide-shell returned invalid Codex status",
    )
}

fn claude_hook_check_outcome(code: i32, lines: &[String]) -> crate::domain::plan::StepCheck {
    changed_check_outcome(
        code,
        lines,
        "Claude PreToolUse hook is missing or stale",
        "oxide-shell returned invalid Claude hook status",
    )
}

/// Read-only status probe for Claude shell configuration.
pub fn check_claude(cx: &Context<'_>) -> crate::domain::plan::StepCheck {
    let shell = match bash_arg(cx) {
        Ok(shell) => shell,
        Err(error) => return crate::domain::plan::StepCheck::Missing(error),
    };
    let args = claude_check_args(&shell);
    run_check(cx, args)
}

/// Read-only status probe for Codex configuration.
pub fn check_codex(cx: &Context<'_>) -> crate::domain::plan::StepCheck {
    let shell = match bash_arg(cx) {
        Ok(shell) => shell,
        Err(error) => return crate::domain::plan::StepCheck::Missing(error),
    };
    let home = cx.layout.home.join(".codex").display().to_string();
    match run_oxide_shell(
        cx,
        codex_check_args(&shell, &home, &logs_arg(cx)),
        &mut |_| {},
    ) {
        Ok((code, lines)) => codex_check_outcome(code, &lines),
        Err(error) => crate::domain::plan::StepCheck::Missing(error),
    }
}

/// Read-only status probe for the Claude `PreToolUse` hook (dry-run `changed` flag).
pub fn check_claude_hook(cx: &Context<'_>) -> crate::domain::plan::StepCheck {
    let shell = match bash_arg(cx) {
        Ok(shell) => shell,
        Err(error) => return crate::domain::plan::StepCheck::Missing(error),
    };
    match run_oxide_shell(cx, claude_check_args(&shell), &mut |_| {}) {
        Ok((code, lines)) => claude_hook_check_outcome(code, &lines),
        Err(error) => crate::domain::plan::StepCheck::Missing(error),
    }
}

/// Read-only status probe for shell verification.
pub fn check_verify(cx: &Context<'_>) -> crate::domain::plan::StepCheck {
    let shell = match bash_arg(cx) {
        Ok(shell) => shell,
        Err(error) => return crate::domain::plan::StepCheck::Missing(error),
    };
    let args = verify_check_args(&shell, &logs_arg(cx));
    match run_oxide_shell_with_env(cx, args, verify_check_env(), &mut |_| {}) {
        Ok((code, lines)) => check_outcome(code, &lines),
        Err(error) => crate::domain::plan::StepCheck::Missing(error),
    }
}

fn verify_check_env() -> Vec<(String, String)> {
    vec![("SILL_TRACE".to_owned(), String::new())]
}

fn run_check(cx: &Context<'_>, args: Vec<String>) -> crate::domain::plan::StepCheck {
    match run_oxide_shell(cx, args, &mut |_| {}) {
        Ok((code, lines)) => check_outcome(code, &lines),
        Err(error) => crate::domain::plan::StepCheck::Missing(error),
    }
}

#[cfg(test)]
mod tests {
    use crate::domain::plan::StepCheck;

    use super::{
        check_outcome, claude_check_args, codex_check_args, codex_check_outcome, verify_check_args,
        verify_check_env,
    };

    #[test]
    fn codex_status_check_is_a_dry_run() {
        let args = codex_check_args("bash.exe", "home/.codex", "home/.oxide/logs");
        assert!(args.iter().any(|arg| arg == "--dry-run"));
        assert!(args.iter().any(|arg| arg == "--no-log"));
    }

    #[test]
    fn claude_status_check_is_a_dry_run_without_logging() {
        let args = claude_check_args("bash.exe");
        assert!(args.iter().any(|arg| arg == "--dry-run"));
        assert!(args.iter().any(|arg| arg == "--no-log"));
    }

    #[test]
    fn status_check_reports_success_or_missing() {
        assert_eq!(check_outcome(0, &[]), StepCheck::Satisfied);
        assert_eq!(
            check_outcome(1, &["validation failed".to_owned()]),
            StepCheck::Missing("oxide-shell exited with code 1: validation failed".to_owned())
        );
    }

    #[test]
    fn codex_status_requires_configuration_to_be_unchanged() {
        assert_eq!(
            codex_check_outcome(
                0,
                &[
                    r#"{"changed":false}"#.to_owned(),
                    "warning: Codex version differs from patch base".to_owned(),
                ]
            ),
            StepCheck::Satisfied
        );
        assert_eq!(
            codex_check_outcome(0, &[r#"{"changed":true}"#.to_owned()]),
            StepCheck::Missing("Codex shell configuration is missing or stale".to_owned())
        );
    }

    #[test]
    fn verify_status_disables_logging_and_inherited_trace() {
        let args = verify_check_args("bash.exe", "home/.oxide/logs");
        assert!(args.iter().any(|arg| arg == "--no-log"));
        assert_eq!(
            verify_check_env(),
            [("SILL_TRACE".to_owned(), String::new())]
        );
    }
}
