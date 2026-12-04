//! Step 11 (user environment) and U1 (restore it). Changes are recorded in a backup before
//! any value is written, and skipped entirely when `--home` or `--local-app-data` is given.

use std::path::PathBuf;

use crate::application::steps::context::{Context, text};
use crate::domain::env::{CLAUDE_CODE_GIT_BASH_PATH, PATH, PriorValue, SILL_TRACE};
use crate::domain::outcome::StepOutcome;
use crate::domain::plan::StepCheck;
use crate::domain::step::StepId;

/// Reason printed for the user-environment steps when `--home` or `--local-app-data` is
/// given. The service reports it without reading or writing the user environment.
pub const OVERRIDES_REASON: &str = "overrides: user environment untouched";

/// True for the two steps that read or write the user environment (install and uninstall).
#[must_use]
pub const fn is_user_env(id: StepId) -> bool {
    matches!(id, StepId::UserEnv | StepId::UninstallEnv)
}

/// Values Oxide sets, as strings.
struct Desired {
    /// `<logs>/shell/sill/invocations.jsonl`.
    trace: String,
    /// Installed Sill `bash.exe`; `None` when the pins cannot be read (uninstall outside the repo).
    bash: Option<String>,
    /// `~/.oxide/bin`.
    bin: String,
}

fn desired(cx: &Context<'_>) -> Desired {
    Desired {
        trace: cx.layout.trace_file().display().to_string(),
        bash: cx
            .installed_bash()
            .ok()
            .map(|path| path.display().to_string()),
        bin: cx.layout.bin_dir().display().to_string(),
    }
}

/// Reads one user variable through the environment port.
fn user_var(cx: &Context<'_>, name: &str) -> Result<Option<String>, String> {
    cx.ports.env.get_user(name).map_err(text)
}

/// Lowercase form of a PATH segment with trailing backslashes removed.
fn norm(segment: &str) -> String {
    segment.trim().trim_end_matches('\\').to_ascii_lowercase()
}

/// True when the PATH string already contains `bin` (case-insensitive, trailing `\` ignored).
fn path_has_entry(path: Option<&str>, bin: &str) -> bool {
    let bin = norm(bin);
    path.is_some_and(|value| value.split(';').any(|segment| norm(segment) == bin))
}

/// PATH with every `bin` segment removed; other segments are kept in order.
fn path_without_entry(path: &str, bin: &str) -> String {
    let bin = norm(bin);
    path.split(';')
        .filter(|segment| norm(segment) != bin)
        .collect::<Vec<_>>()
        .join(";")
}

/// Directory name for a backup: the UTC timestamp with `:` and `.` replaced by `-`.
fn backup_dir(cx: &Context<'_>) -> PathBuf {
    let stamp = cx.ports.clock.now_rfc3339_millis().replace([':', '.'], "-");
    cx.layout.backups_dir().join(stamp)
}

/// Newest backup directory, if any.
fn newest_backup(cx: &Context<'_>) -> Result<Option<PathBuf>, String> {
    let dirs = cx
        .ports
        .fs
        .list_dirs(&cx.layout.backups_dir())
        .map_err(text)?;
    Ok(dirs.into_iter().max())
}

/// Step 11 check: both variables and the PATH entry match the desired values.
pub fn user_env_check(cx: &Context<'_>) -> Result<StepCheck, String> {
    if cx.options.has_overrides() {
        return Ok(StepCheck::Satisfied);
    }
    let want = desired(cx);
    let Some(bash) = want.bash.as_deref() else {
        return Err("bash.exe path unknown".to_owned());
    };
    if user_var(cx, SILL_TRACE)?.as_deref() != Some(want.trace.as_str()) {
        return Ok(StepCheck::Missing(format!("{SILL_TRACE} is not set")));
    }
    if user_var(cx, CLAUDE_CODE_GIT_BASH_PATH)?.as_deref() != Some(bash) {
        return Ok(StepCheck::Missing(format!(
            "{CLAUDE_CODE_GIT_BASH_PATH} is not set"
        )));
    }
    let path = user_var(cx, PATH)?;
    if !path_has_entry(path.as_deref(), &want.bin) {
        return Ok(StepCheck::Missing(
            "~/.oxide/bin is not on the user PATH".to_owned(),
        ));
    }
    Ok(StepCheck::Satisfied)
}

/// Step 11: backs up prior values of every variable it changes, then sets them. The PATH
/// entry is prepended only when absent.
pub fn user_env(cx: &Context<'_>) -> Result<StepOutcome, String> {
    if cx.options.has_overrides() {
        return Ok(StepOutcome::Skipped(OVERRIDES_REASON.to_owned()));
    }
    let want = desired(cx);
    let bash = cx.installed_bash()?.display().to_string();

    let mut prior: Vec<PriorValue> = Vec::new();
    let mut updates: Vec<(&'static str, String)> = Vec::new();

    let trace_now = user_var(cx, SILL_TRACE)?;
    if trace_now.as_deref() != Some(want.trace.as_str()) {
        prior.push(PriorValue {
            name: SILL_TRACE.to_owned(),
            value: trace_now,
        });
        updates.push((SILL_TRACE, want.trace.clone()));
    }
    let claude_now = user_var(cx, CLAUDE_CODE_GIT_BASH_PATH)?;
    if claude_now.as_deref() != Some(bash.as_str()) {
        prior.push(PriorValue {
            name: CLAUDE_CODE_GIT_BASH_PATH.to_owned(),
            value: claude_now,
        });
        updates.push((CLAUDE_CODE_GIT_BASH_PATH, bash.clone()));
    }
    let path_now = user_var(cx, PATH)?;
    if !path_has_entry(path_now.as_deref(), &want.bin) {
        let value = match path_now.as_deref() {
            Some(existing) if !existing.trim().is_empty() => format!("{};{existing}", want.bin),
            _ => want.bin.clone(),
        };
        prior.push(PriorValue {
            name: PATH.to_owned(),
            value: path_now,
        });
        updates.push((PATH, value));
    }

    if updates.is_empty() {
        return Ok(StepOutcome::Skipped("values already set".to_owned()));
    }
    let dir = backup_dir(cx);
    cx.ports.state.write_backup(&dir, &prior).map_err(text)?;
    for (name, value) in &updates {
        cx.ports
            .env
            .set_user(name, Some(value.as_str()))
            .map_err(text)?;
    }
    let names: Vec<&str> = updates.iter().map(|(name, _)| *name).collect();
    Ok(StepOutcome::Ok(format!(
        "set {}; backup in {}",
        names.join(", "),
        dir.display()
    )))
}

/// U1 check: nothing to restore (no backup, no Oxide values left in the user environment).
pub fn uninstall_env_check(cx: &Context<'_>) -> Result<StepCheck, String> {
    if cx.options.has_overrides() {
        return Ok(StepCheck::Satisfied);
    }
    if newest_backup(cx)?.is_some() {
        return Ok(StepCheck::Missing(
            "a backup is waiting to be restored".to_owned(),
        ));
    }
    let want = desired(cx);
    if user_var(cx, SILL_TRACE)?.as_deref() == Some(want.trace.as_str()) {
        return Ok(StepCheck::Missing(format!(
            "{SILL_TRACE} still points to Oxide"
        )));
    }
    if let Some(bash) = want.bash.as_deref() {
        if user_var(cx, CLAUDE_CODE_GIT_BASH_PATH)?.as_deref() == Some(bash) {
            return Ok(StepCheck::Missing(format!(
                "{CLAUDE_CODE_GIT_BASH_PATH} still points to Oxide"
            )));
        }
    }
    let path = user_var(cx, PATH)?;
    if path_has_entry(path.as_deref(), &want.bin) {
        return Ok(StepCheck::Missing(
            "~/.oxide/bin is still on the user PATH".to_owned(),
        ));
    }
    Ok(StepCheck::Satisfied)
}

/// U1: restores the newest backup, or removes Oxide's values when no backup exists. Always
/// removes the `~/.oxide/bin` PATH entry, then deletes the backup.
pub fn uninstall_env(cx: &Context<'_>) -> Result<StepOutcome, String> {
    if cx.options.has_overrides() {
        return Ok(StepOutcome::Skipped(OVERRIDES_REASON.to_owned()));
    }
    let want = desired(cx);
    let backup = newest_backup(cx)?;
    let prior = match &backup {
        Some(dir) => cx.ports.state.read_backup(dir).map_err(text)?,
        None => Vec::new(),
    };

    let mut changed: Vec<&'static str> = Vec::new();
    restore_var(
        cx,
        SILL_TRACE,
        &prior,
        Some(want.trace.as_str()),
        &mut changed,
    )?;
    restore_var(
        cx,
        CLAUDE_CODE_GIT_BASH_PATH,
        &prior,
        want.bash.as_deref(),
        &mut changed,
    )?;

    let path = user_var(cx, PATH)?;
    if path_has_entry(path.as_deref(), &want.bin) {
        let remaining = path_without_entry(path.as_deref().unwrap_or(""), &want.bin);
        let value = if remaining.is_empty() {
            None
        } else {
            Some(remaining.as_str())
        };
        cx.ports.env.set_user(PATH, value).map_err(text)?;
        changed.push(PATH);
    }

    if let Some(dir) = &backup {
        cx.ports.fs.remove_dir_all(dir).map_err(text)?;
    }
    if changed.is_empty() {
        Ok(StepOutcome::Skipped("nothing to restore".to_owned()))
    } else {
        Ok(StepOutcome::Ok(format!("restored {}", changed.join(", "))))
    }
}

/// Restores one variable from the backup. Without a backup entry, removes it only when it
/// still equals Oxide's value.
fn restore_var(
    cx: &Context<'_>,
    name: &'static str,
    prior: &[PriorValue],
    oxide_value: Option<&str>,
    changed: &mut Vec<&'static str>,
) -> Result<(), String> {
    if let Some(entry) = prior.iter().find(|entry| entry.name == name) {
        cx.ports
            .env
            .set_user(name, entry.value.as_deref())
            .map_err(text)?;
        changed.push(name);
    } else if let Some(oxide) = oxide_value {
        if user_var(cx, name)?.as_deref() == Some(oxide) {
            cx.ports.env.set_user(name, None).map_err(text)?;
            changed.push(name);
        }
    }
    Ok(())
}
