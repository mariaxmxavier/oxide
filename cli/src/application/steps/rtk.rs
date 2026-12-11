//! Step 15: `oxide-rtk install` installs rtk (`~/.oxide/bin/rtk.exe`) and, unless `--home` or
//! `--local-app-data` is given, its Claude Code and Codex hooks. `oxide-rtk` skips the agent hooks
//! by itself when those overrides are present.
//!
//! This step runs on every install, not only when its check fails (`steps::always_applies`).
//! `dotfiles install` (step 1) re-copies the agent config from the harness image each run, which
//! removes the rtk hooks, and the check above does not see that. `oxide-rtk install` is
//! idempotent: it skips the download when the cached zip hash matches and `rtk init -g` re-adds
//! the hooks.

use crate::application::steps::context::{Context, command};
use crate::domain::outcome::StepOutcome;
use crate::domain::plan::StepCheck;

/// The `--home` and `--local-app-data` flags the user passed, forwarded to `oxide-rtk`.
fn override_args(cx: &Context<'_>) -> Vec<String> {
    let mut args = Vec::new();
    if let Some(home) = &cx.options.home {
        args.push("--home".to_owned());
        args.push(home.display().to_string());
    }
    if let Some(dir) = &cx.options.local_app_data {
        args.push("--local-app-data".to_owned());
        args.push(dir.display().to_string());
    }
    args
}

/// Step 15 check: `oxide-rtk status` exits 0. Read-only; a missing helper is not satisfied.
pub fn check(cx: &Context<'_>) -> StepCheck {
    let exe = cx.layout.oxide_rtk();
    if !cx.ports.fs.exists(&exe) {
        return StepCheck::Missing("oxide-rtk.exe is not installed".to_owned());
    }
    let mut args = vec!["status".to_owned()];
    args.extend(override_args(cx));
    match cx.run(
        &command(&exe.display().to_string(), args, None),
        &mut |_| {},
    ) {
        Ok((0, _)) => StepCheck::Satisfied,
        Ok((code, _)) => StepCheck::Missing(format!("oxide-rtk status exited with code {code}")),
        Err(reason) => StepCheck::Missing(reason),
    }
}

/// Step 15: runs `oxide-rtk install`, streaming its output. A non-zero exit fails the step with
/// the last output line.
pub fn apply(cx: &Context<'_>, on_line: &mut dyn FnMut(&str)) -> Result<StepOutcome, String> {
    let exe = cx.layout.oxide_rtk();
    if !cx.ports.fs.exists(&exe) {
        return Err(format!(
            "{} is missing; the oxide binaries step must build it first",
            exe.display()
        ));
    }
    let mut args = vec!["install".to_owned()];
    args.extend(override_args(cx));
    let (code, lines) = cx.run(&command(&exe.display().to_string(), args, None), on_line)?;
    if code != 0 {
        let last = lines
            .iter()
            .map(|line| line.trim())
            .rfind(|line| !line.is_empty())
            .unwrap_or("no output");
        return Err(format!("oxide-rtk install exited with code {code}: {last}"));
    }
    Ok(StepOutcome::Ok("installed rtk".to_owned()))
}
