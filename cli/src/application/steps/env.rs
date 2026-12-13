//! User environment ownership: `Path`, `OXIDE_TRACE_PATH`, `CLAUDE_CODE_GIT_BASH_PATH` and `OXIDE_RTK_PATH`.
//!
//! Activation writes the active release into these variables. Uninstall and rollback only
//! touch values that still point into `<home>/.oxide`, so a value the user changed after the
//! install is left alone.

use std::path::Path;

use super::context::{Context, text};
use super::payload::Payload;
use super::record::{InstallRecord, TRACKED_VARIABLES, codex_homes};
use super::transaction::{self, Transaction};
use crate::domain::env::{
    CLAUDE_CODE_GIT_BASH_PATH, CODEX_HOME, OXIDE_RTK_PATH, OXIDE_TRACE_PATH, PATH,
};
use crate::domain::layout::{Layout, is_within};
use crate::domain::outcome::StepOutcome;
use crate::domain::plan::StepCheck;
use crate::domain::step::StepId;

/// Reason printed when `--home` or `--local-app-data` keeps the user environment untouched.
pub const OVERRIDES_REASON: &str = "overrides: user environment untouched";

/// True for the two steps that read or write the user environment.
#[must_use]
pub const fn is_user_env(id: StepId) -> bool {
    matches!(id, StepId::UserEnv | StepId::UninstallEnv)
}

/// Entries of a `;`-separated search path, keeping their text exactly as written.
fn entries(path: &str) -> impl Iterator<Item = &str> {
    path.split(';').filter(|entry| !entry.trim().is_empty())
}

/// Case-insensitive comparison that ignores a trailing separator.
fn same_entry(left: &str, right: &str) -> bool {
    left.trim()
        .trim_end_matches('\\')
        .eq_ignore_ascii_case(right.trim().trim_end_matches('\\'))
}

/// `path` without the entries Oxide owns.
fn without_owned(layout: &Layout, path: &str) -> String {
    entries(path)
        .filter(|entry| !layout.owns(entry))
        .collect::<Vec<_>>()
        .join(";")
}

/// `current` with Oxide's managed entries removed and the Oxide hook directory, the active Oxide
/// and RTK bins first. The hook directory leads so the value matches what the Codex doctor writes.
#[must_use]
pub fn desired_path(layout: &Layout, current: &str, bin: &Path, rtk_bin: &Path) -> String {
    let bins = [
        layout.bin_dir().display().to_string(),
        bin.display().to_string(),
        rtk_bin.display().to_string(),
    ];
    let mut parts = bins.to_vec();
    parts.extend(
        entries(current)
            .filter(|entry| !layout.owns(entry) && !bins.iter().any(|bin| same_entry(entry, bin)))
            .map(str::to_owned),
    );
    parts.join(";")
}

/// The three values an active release owns, as (name, value) pairs.
fn active_values(
    cx: &Context<'_>,
    payload: &Payload,
    current_path: &str,
) -> Result<[(&'static str, String); 4], String> {
    let rtk_pin = crate::domain::rtk::RtkPin::embedded()?;
    Ok([
        (
            PATH,
            desired_path(
                &cx.layout,
                current_path,
                &payload.bin_dir(&cx.layout),
                &cx.layout.rtk_release_dir(&rtk_pin.version),
            ),
        ),
        (
            OXIDE_TRACE_PATH,
            cx.layout.trace_file().display().to_string(),
        ),
        (
            CLAUDE_CODE_GIT_BASH_PATH,
            payload.bash(&cx.layout).display().to_string(),
        ),
        (
            OXIDE_RTK_PATH,
            cx.layout.rtk_exe(&rtk_pin.version).display().to_string(),
        ),
    ])
}

/// Restores one variable after a rollback. `after` is the value the transaction set.
///
/// `Path` is merged: entries the transaction added are removed and entries it removed are
/// restored, so changes made since then survive. Other variables are restored only while they
/// still hold the value the transaction set.
///
/// # Errors
/// Returns a message when the variable cannot be read or written.
pub fn restore_variable(
    cx: &Context<'_>,
    name: &str,
    before: Option<&str>,
    after: Option<&str>,
) -> Result<(), String> {
    let now = cx.ports.env.get_user(name).map_err(text)?;
    if name != PATH {
        if now.as_deref() == after {
            cx.ports.env.set_user(name, before).map_err(text)?;
        }
        return Ok(());
    }
    let (Some(current), Some(after)) = (now.clone(), after) else {
        return cx.ports.env.set_user(name, before).map_err(text);
    };
    if now.as_deref() == Some(after) {
        return cx.ports.env.set_user(name, before).map_err(text);
    }
    let before = before.unwrap_or_default();
    let mut restored = current.clone();
    for added in entries(after).filter(|entry| !entries(before).any(|old| same_entry(old, entry))) {
        restored = {
            let kept: Vec<&str> = entries(&restored)
                .filter(|kept| !same_entry(kept, added))
                .collect();
            kept.join(";")
        };
    }
    let removed_entries: Vec<&str> = entries(before).collect();
    for removed in removed_entries
        .into_iter()
        .rev()
        .filter(|entry| !entries(after).any(|new| same_entry(new, entry)))
    {
        let present = entries(&restored).any(|kept| same_entry(kept, removed));
        if !present {
            restored = if restored.is_empty() {
                removed.to_owned()
            } else {
                format!("{removed};{restored}")
            };
        }
    }
    if restored != current {
        let value = (!restored.is_empty()).then_some(restored.as_str());
        cx.ports.env.set_user(name, value).map_err(text)?;
    }
    Ok(())
}

/// Status check for activation: every owned value already points at the active release.
///
/// # Errors
/// Returns a message when the step cannot be evaluated or applied.
pub fn check_active(cx: &Context<'_>) -> Result<StepCheck, String> {
    let Some(target) = transaction::target(cx)? else {
        return Ok(StepCheck::Missing(
            "no runtime release is staged".to_owned(),
        ));
    };
    let current_path = read(cx, PATH)?.unwrap_or_default();
    for (name, desired) in active_values(cx, &target, &current_path)? {
        if read(cx, name)?.as_deref() != Some(desired.as_str()) {
            return Ok(StepCheck::Missing(format!(
                "{name} does not name the active runtime"
            )));
        }
    }
    if codex_home_unset(cx)? {
        return Ok(StepCheck::Missing("user CODEX_HOME is not set".to_owned()));
    }
    Ok(StepCheck::Satisfied)
}

/// True when the user `CODEX_HOME` is absent or empty, so Oxide should provide it.
fn codex_home_unset(cx: &Context<'_>) -> Result<bool, String> {
    Ok(read(cx, CODEX_HOME)?.is_none_or(|value| value.is_empty()))
}

/// `%USERPROFILE%\.codex`: the value Oxide gives `CODEX_HOME` when the user has none.
fn profile_codex_home(cx: &Context<'_>) -> String {
    cx.layout.home.join(".codex").display().to_string()
}

/// Activation: points the user environment at the transaction's candidate release.
///
/// Each change is journaled. The prior value of each tracked variable is kept in the install
/// record the first time Oxide sets it, so uninstall can restore it.
///
/// # Errors
/// Returns a message when the environment or the install record cannot be written.
pub fn activate(cx: &Context<'_>, tx: &mut Transaction<'_, '_>) -> Result<StepOutcome, String> {
    let payload = tx.candidate()?.clone();
    let current_path = read(cx, PATH)?.unwrap_or_default();
    let mut record = InstallRecord::for_release(payload.clone(), InstallRecord::load(cx)?.as_ref());
    let mut changed = Vec::new();
    for (name, after) in active_values(cx, &payload, &current_path)? {
        let before = read(cx, name)?;
        if before.as_deref() == Some(after.as_str()) {
            continue;
        }
        if TRACKED_VARIABLES.contains(&name) {
            let prior = before.filter(|value| !cx.layout.owns(value));
            record.environment.entry(name.to_owned()).or_insert(prior);
        }
        tx.set_environment(name, Some(&after))?;
        changed.push(name);
    }
    if codex_home_unset(cx)? {
        tx.set_environment(CODEX_HOME, Some(&profile_codex_home(cx)))?;
        changed.push(CODEX_HOME);
    }
    if changed.is_empty() {
        return Ok(StepOutcome::Skipped("already active".to_owned()));
    }
    record.save(cx)?;
    Ok(StepOutcome::Ok(format!(
        "updated {}; restart terminals to pick up the change",
        changed.join(", ")
    )))
}

/// Uninstall check: no Oxide-owned `Path` entry and no tracked variable names Oxide.
///
/// # Errors
/// Returns a message when the step cannot be evaluated or applied.
pub fn check_uninstall(cx: &Context<'_>) -> Result<StepCheck, String> {
    let path = read(cx, PATH)?.unwrap_or_default();
    if entries(&path).any(|entry| cx.layout.owns(entry)) {
        return Ok(StepCheck::Missing(
            "user Path still names ~/.oxide".to_owned(),
        ));
    }
    for name in TRACKED_VARIABLES {
        if read(cx, name)?.is_some_and(|value| cx.layout.owns(&value)) {
            return Ok(StepCheck::Missing(format!("{name} still names ~/.oxide")));
        }
    }
    Ok(StepCheck::Satisfied)
}

/// Uninstall: removes Oxide's `Path` entries and restores or clears the tracked variables.
///
/// Values the user has changed to point elsewhere are not touched. Running it again after an
/// interruption converges to the same state.
///
/// # Errors
/// Returns a message when the environment cannot be read or written.
pub fn uninstall(cx: &Context<'_>) -> Result<StepOutcome, String> {
    let record = InstallRecord::load(cx)?;
    let mut changed = Vec::new();
    if let Some(path) = read(cx, PATH)? {
        // Rewrite only when an owned entry exists, so a user's separators stay as written.
        let cleaned = without_owned(&cx.layout, &path);
        if entries(&path).any(|entry| cx.layout.owns(entry)) {
            let value = (!cleaned.is_empty()).then_some(cleaned.as_str());
            cx.ports.env.set_user(PATH, value).map_err(text)?;
            changed.push(PATH);
        }
    }
    for name in TRACKED_VARIABLES {
        if !read(cx, name)?.is_some_and(|value| cx.layout.owns(&value)) {
            continue;
        }
        let prior = record
            .as_ref()
            .and_then(|record| record.environment.get(name).cloned())
            .flatten()
            .filter(|prior| !cx.layout.owns(prior));
        cx.ports
            .env
            .set_user(name, prior.as_deref())
            .map_err(text)?;
        changed.push(name);
    }
    if changed.is_empty() {
        return Ok(StepOutcome::Skipped("already restored".to_owned()));
    }
    Ok(StepOutcome::Ok(format!(
        "restored {}; restart terminals to pick up the change",
        changed.join(", ")
    )))
}

/// True when the user environment or any Codex configuration Oxide knows about still names
/// `target` or something below it. Deleting such a path would break the user's shell, so a value
/// that cannot be read also counts as a reference.
#[must_use]
pub fn referenced(cx: &Context<'_>, target: &Path) -> bool {
    let named = |value: &str| is_within(value, target);
    let in_path = match read(cx, PATH) {
        Ok(path) => path.is_some_and(|path| entries(&path).any(named)),
        Err(_) => true,
    };
    let in_variable = TRACKED_VARIABLES.iter().any(|name| match read(cx, name) {
        Ok(value) => value.is_some_and(|value| named(&value)),
        Err(_) => true,
    });
    let homes = match InstallRecord::load(cx) {
        Ok(record) => codex_homes(cx, record.as_ref()),
        Err(_) => return true,
    };
    let in_codex = homes.iter().any(|home| {
        let config = home.join("config.toml");
        match cx.ports.state.read(&config) {
            Ok(None) => false,
            Ok(Some(content)) => content
                .parse::<toml_edit::DocumentMut>()
                .ok()
                .and_then(|doc| {
                    doc.get("windows")?
                        .get("shell_path")?
                        .as_str()
                        .map(str::to_owned)
                })
                .is_some_and(|value| named(&value)),
            Err(_) => true,
        }
    });
    in_path || in_variable || in_codex
}

/// Reads a user variable through the environment port.
fn read(cx: &Context<'_>, name: &str) -> Result<Option<String>, String> {
    cx.ports.env.get_user(name).map_err(text)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{desired_path, without_owned};
    use crate::domain::layout::Layout;

    fn layout() -> Layout {
        Layout {
            home: PathBuf::from(r"C:\Users\tester"),
            local_app_data: PathBuf::from(r"C:\Users\tester\AppData\Local"),
        }
    }

    #[test]
    fn desired_path_puts_the_hook_dir_then_release_first_and_drops_old_oxide_entries() {
        let current = r"C:\tools;C:\Users\tester\.oxide\releases\oxide-old\bin;C:\Users\tester\.oxide\bin;C:\Users\tester\AppData\Local\Oxide\rtk\1.2.0;C:\git";
        let bin = Path::new(r"C:\Users\tester\.oxide\releases\oxide-new\bin");
        let rtk_bin = Path::new(r"C:\Users\tester\AppData\Local\Oxide\rtk\1.3.0");
        assert_eq!(
            desired_path(&layout(), current, bin, rtk_bin),
            r"C:\Users\tester\.oxide\bin;C:\Users\tester\.oxide\releases\oxide-new\bin;C:\Users\tester\AppData\Local\Oxide\rtk\1.3.0;C:\tools;C:\git"
        );
    }

    #[test]
    fn desired_path_is_stable_when_applied_twice() {
        let bin = Path::new(r"C:\Users\tester\.oxide\releases\oxide-new\bin");
        let rtk_bin = Path::new(r"C:\Users\tester\AppData\Local\Oxide\rtk\1.3.0");
        let once = desired_path(&layout(), r"C:\tools", bin, rtk_bin);
        assert_eq!(desired_path(&layout(), &once, bin, rtk_bin), once);
    }

    #[test]
    fn without_owned_keeps_unrelated_entries_in_order() {
        assert_eq!(
            without_owned(&layout(), r"C:\a;C:\Users\tester\.oxide\bin;;C:\b"),
            r"C:\a;C:\b"
        );
    }
}
