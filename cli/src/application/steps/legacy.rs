//! Legacy migration: retires assets that earlier Oxide releases created.
//!
//! Only names Oxide itself created are removed: the `sill-bash.exe`, `oxide-bash.exe` and
//! `oxide-rtk.exe` helpers in `~/.oxide/bin`, the Sill trees under `<lad>/Oxide`, and hook
//! registrations that invoke `oxide-rtk.exe`. A plain `rtk.exe`, every other hook, every
//! other setting and every historical log is preserved. This step runs after the commit
//! point, so a failure here is a warning and never rolls back a successful activation.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::context::{Context, text};
use super::env;
use super::record::{InstallRecord, codex_homes};
use crate::domain::outcome::StepOutcome;
use crate::domain::plan::StepCheck;

/// Helpers from earlier releases, stored under `~/.oxide/bin`.
const LEGACY_FILES: [&str; 3] = ["sill-bash.exe", "oxide-bash.exe", "oxide-rtk.exe"];

/// Hook commands registered by the retired bundled RTK installer.
const LEGACY_HOOK_MARKER: &str = "oxide-rtk.exe";

/// Files and trees that exist under `~/.oxide/bin` or `<lad>/Oxide`.
fn legacy_paths(cx: &Context<'_>) -> Vec<PathBuf> {
    let bin = cx.layout.bin_dir();
    let mut paths: Vec<PathBuf> = LEGACY_FILES.iter().map(|name| bin.join(name)).collect();
    paths.extend(cx.layout.legacy_trees());
    paths
}

/// Settings files that may carry retired hook registrations: the Claude settings of the profile
/// and the Codex `hooks.json` of every known Codex directory.
fn hook_files(cx: &Context<'_>, record: Option<&InstallRecord>) -> Vec<PathBuf> {
    let mut files = vec![cx.layout.home.join(".claude").join("settings.json")];
    files.extend(
        codex_homes(cx, record)
            .into_iter()
            .map(|dir| dir.join("hooks.json")),
    );
    files
}

/// Status check: no legacy asset or registration remains.
///
/// # Errors
/// Returns a message when the step cannot be evaluated or applied.
pub fn check(cx: &Context<'_>) -> Result<StepCheck, String> {
    let fs = cx.ports.fs;
    if let Some(path) = legacy_paths(cx).into_iter().find(|path| fs.exists(path)) {
        return Ok(StepCheck::Missing(format!(
            "legacy asset {} remains",
            path.display()
        )));
    }
    let record = InstallRecord::load(cx)?;
    for file in hook_files(cx, record.as_ref()) {
        if let Some(content) = cx.ports.state.read(&file).map_err(text)?
            && strip_legacy_hooks(&content)?.is_some()
        {
            return Ok(StepCheck::Missing(format!(
                "{} registers a retired hook",
                file.display()
            )));
        }
    }
    Ok(StepCheck::Satisfied)
}

/// Removes legacy assets and retired hook registrations, reporting each failure.
///
/// # Errors
/// Never fails the install: problems are returned as a warning.
pub fn retire(cx: &Context<'_>) -> Result<StepOutcome, String> {
    let fs = cx.ports.fs;
    let mut removed = 0_usize;
    let mut problems = Vec::new();
    for path in legacy_paths(cx) {
        if !fs.exists(&path) {
            continue;
        }
        if env::referenced(cx, &path) {
            problems.push(format!("{} kept: still referenced", path.display()));
            continue;
        }
        if let Err(reason) = remove_tree(cx, &path) {
            problems.push(reason);
        } else {
            removed += 1;
        }
    }
    let record = InstallRecord::load(cx)?;
    for file in hook_files(cx, record.as_ref()) {
        let outcome = cx
            .ports
            .state
            .read(&file)
            .map_err(text)
            .and_then(|content| match content {
                Some(content) => strip_legacy_hooks(&content),
                None => Ok(None),
            })
            .and_then(|stripped| match stripped {
                Some(content) => cx
                    .ports
                    .state
                    .write(&file, &content)
                    .map(|()| true)
                    .map_err(text),
                None => Ok(false),
            });
        match outcome {
            Ok(true) => removed += 1,
            Ok(false) => {}
            Err(reason) => problems.push(format!("{}: {reason}", file.display())),
        }
    }
    let _pruned = cx.ports.state.prune(&cx.layout.legacy_root().join("src"));
    if problems.is_empty() {
        Ok(StepOutcome::Ok(format!("retired {removed} legacy item(s)")))
    } else {
        Ok(StepOutcome::Warn(format!(
            "retired {removed} legacy item(s); {}",
            problems.join("; ")
        )))
    }
}

/// Removes a file or an Oxide-created directory tree.
fn remove_tree(cx: &Context<'_>, path: &Path) -> Result<(), String> {
    let root = if path.starts_with(&cx.layout.home) {
        &cx.layout.home
    } else {
        &cx.layout.local_app_data
    };
    cx.ports.state.check_path(root, path).map_err(text)?;
    if cx.ports.fs.is_dir(path) {
        cx.ports.fs.remove_dir_all(path).map_err(text)
    } else {
        cx.ports.fs.remove_file(path).map_err(text)
    }
}

/// Removes every hook entry whose command invokes `oxide-rtk.exe`.
///
/// Returns the new document text, or `None` when the document has no such entry. Other
/// hooks, events and keys are preserved; a group left without hooks is removed with them.
///
/// # Errors
/// Returns a message when the document is not JSON.
pub fn strip_legacy_hooks(content: &str) -> Result<Option<String>, String> {
    let mut doc: Value = serde_json::from_str(content)
        .map_err(|error| format!("settings are not valid JSON: {error}"))?;
    let Some(events) = doc.get_mut("hooks").and_then(Value::as_object_mut) else {
        return Ok(None);
    };
    let mut changed = false;
    for groups in events.values_mut() {
        let Some(groups) = groups.as_array_mut() else {
            continue;
        };
        let mut kept = Vec::new();
        for mut group in std::mem::take(groups) {
            let mut emptied = false;
            if let Some(entries) = group.get_mut("hooks").and_then(Value::as_array_mut) {
                let before = entries.len();
                entries.retain(|entry| !is_legacy_hook(entry));
                if entries.len() != before {
                    changed = true;
                    emptied = entries.is_empty();
                }
            }
            if !emptied {
                kept.push(group);
            }
        }
        *groups = kept;
    }
    if !changed {
        return Ok(None);
    }
    events.retain(|_, groups| groups.as_array().is_none_or(|groups| !groups.is_empty()));
    if events.is_empty()
        && let Some(object) = doc.as_object_mut()
    {
        object.remove("hooks");
    }
    let mut rendered = serde_json::to_string_pretty(&doc).map_err(text)?;
    rendered.push('\n');
    Ok(Some(rendered))
}

/// True for a hook entry whose command names the retired `oxide-rtk.exe`.
fn is_legacy_hook(entry: &Value) -> bool {
    entry
        .get("command")
        .and_then(Value::as_str)
        .is_some_and(|command| command.to_ascii_lowercase().contains(LEGACY_HOOK_MARKER))
}

#[cfg(test)]
mod tests {
    use super::strip_legacy_hooks;

    #[test]
    fn strips_only_the_retired_rtk_hook() -> Result<(), String> {
        let before = r#"{
  "hooks": {
    "PreToolUse": [
      {"matcher": "Bash", "hooks": [
        {"type": "command", "command": "C:/Users/a/.oxide/bin/oxide-rtk.exe hook"},
        {"type": "command", "command": "C:/tools/user-hook.exe"}
      ]},
      {"matcher": "Bash", "hooks": [{"type": "command", "command": "C:/Users/a/.oxide/bin/oxide-rtk.exe old"}]}
    ]
  },
  "model": "keep"
}"#;
        let after = strip_legacy_hooks(before)?.ok_or("expected a change")?;
        assert!(after.contains("user-hook.exe"));
        assert!(!after.contains("oxide-rtk"));
        assert!(after.contains("\"model\": \"keep\""));
        assert_eq!(after.matches("\"matcher\"").count(), 1);
        assert!(strip_legacy_hooks(&after)?.is_none());
        Ok(())
    }

    #[test]
    fn rewriting_keeps_the_order_of_the_user_keys() -> Result<(), String> {
        let before = r#"{"zeta":1,"hooks":{"PreToolUse":[{"hooks":[{"command":"oxide-rtk.exe"}]}]},"alpha":2}"#;
        let after = strip_legacy_hooks(before)?.ok_or("expected a change")?;
        assert_eq!(after, "{\n  \"zeta\": 1,\n  \"alpha\": 2\n}\n");
        Ok(())
    }

    #[test]
    fn leaves_documents_without_the_retired_hook_untouched() -> Result<(), String> {
        let content = r#"{"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"rtk.exe"}]}]}}"#;
        assert!(strip_legacy_hooks(content)?.is_none());
        Ok(())
    }
}
