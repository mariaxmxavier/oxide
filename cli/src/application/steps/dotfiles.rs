//! Step 1: `dotfiles install`, from the separate dot-cli checkout, before any Oxide step. It copies
//! `~/.claude/settings.json` and the Codex config from the harness image, so Oxide and rtk add
//! their hooks afterwards. The command is idempotent and runs on every install. `dotfiles` is
//! expected on PATH; when the command fails, the install stops here.

use crate::application::steps::context::{Context, command};
use crate::domain::outcome::StepOutcome;
use crate::domain::plan::StepCheck;

/// Shell that runs the `dotfiles` command (a PowerShell function or script on PATH).
const PWSH: &str = "pwsh.exe";

/// Step 1 check: always satisfied, because `dotfiles` is always on PATH. Install still applies it
/// on every run (see `steps::always_applies`), and `oxide status` reports it as ok.
#[must_use]
pub const fn check() -> StepCheck {
    StepCheck::Satisfied
}

/// Step 1: runs `dotfiles install`, with `--force` when requested. Skipped with a warning when
/// `--home` or `--local-app-data` is given. A non-zero exit fails the step with its last output line.
pub fn apply(cx: &Context<'_>, on_line: &mut dyn FnMut(&str)) -> Result<StepOutcome, String> {
    if cx.options.has_overrides() {
        return Ok(StepOutcome::Warn(
            "dotfiles install skipped: --home or --local-app-data was given".to_owned(),
        ));
    }
    let mut script = "dotfiles install".to_owned();
    if cx.options.force {
        script.push_str(" --force");
    }
    let args = vec![
        "-NoLogo".to_owned(),
        "-NoProfile".to_owned(),
        "-NonInteractive".to_owned(),
        "-Command".to_owned(),
        script,
    ];
    let (code, lines) = cx.run(&command(PWSH, args, None), on_line)?;
    if code != 0 {
        let last = lines
            .iter()
            .map(|line| line.trim())
            .rfind(|line| !line.is_empty())
            .unwrap_or("no output");
        return Err(format!("dotfiles install exited with code {code}: {last}"));
    }
    Ok(StepOutcome::Ok("ran dotfiles install".to_owned()))
}
