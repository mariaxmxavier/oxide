//! Global RTK setup for Claude Code and Codex, run with the pinned `rtk.exe`.
//!
//! Install runs `rtk init -g` for both agents, enables RTK telemetry, and removes RTK's own
//! Claude `PreToolUse` hook. `oxide-shell` is then the single Claude rewrite point for Bash,
//! because two hooks that both return `updatedInput` would conflict. RTK's instruction files
//! and the Codex hook are kept.

use std::path::PathBuf;

use serde_json::Value;

use super::context::{Context, command, text};
use super::record::codex_homes;
use super::rtk::pinned_exe;
use crate::domain::outcome::StepOutcome;
use crate::domain::plan::StepCheck;

/// Reason printed when `--home` or `--local-app-data` keeps the agent configuration untouched.
const OVERRIDES_REASON: &str = "overrides: global RTK setup skipped";
/// Describes the work of an install, printed by dry runs and missing-state reasons.
const PLAN: &str = "would run rtk init -g (Claude Code), rtk init -g --codex, rtk telemetry enable, and remove RTK's Claude hook";
const CLAUDE_INIT: &[&str] = &["init", "-g", "--auto-patch", "--no-trust-filters"];
const CODEX_INIT: &[&str] = &["init", "-g", "--codex", "--no-trust-filters"];
const TELEMETRY_ENABLE: &[&str] = &["telemetry", "enable"];
const TELEMETRY_STATUS: &[&str] = &["telemetry", "status"];
const CLAUDE_UNINSTALL: &[&str] = &["init", "-g", "--uninstall"];
const CODEX_UNINSTALL: &[&str] = &["init", "-g", "--codex", "--uninstall"];

/// Read-only check: the Claude guide exists and RTK telemetry reports enabled.
///
/// # Errors
/// Returns an error when the pin cannot be read or the RTK program cannot be started.
pub fn check(cx: &Context<'_>) -> Result<StepCheck, String> {
    if cx.options.has_overrides() {
        return Ok(StepCheck::Satisfied);
    }
    let exe = pinned_exe(&cx.layout)?;
    if !cx.ports.fs.exists(&exe) {
        return Ok(StepCheck::Missing("pinned RTK is not installed".to_owned()));
    }
    for hooks in codex_hook_files(cx) {
        if let Some(content) = cx.ports.state.read(&hooks).map_err(text)?
            && windows_rtk_hook(&content)?.is_some()
        {
            return Ok(StepCheck::Missing(format!(
                "{} runs RTK with cmd.exe syntax; {PLAN}",
                hooks.display()
            )));
        }
    }
    let guide = claude_guide(cx);
    cx.check_path(&guide)?;
    if !cx.ports.fs.exists(&guide) {
        return Ok(StepCheck::Missing(format!(
            "{} is missing; {PLAN}",
            guide.display()
        )));
    }
    if telemetry_status(cx, &exe.display().to_string())? {
        Ok(StepCheck::Satisfied)
    } else {
        Ok(StepCheck::Missing(format!(
            "RTK telemetry is not enabled; {PLAN}"
        )))
    }
}

/// Runs the global RTK setup with the pinned executable and then removes RTK's Claude hook.
///
/// # Errors
/// Returns a message when the pinned executable is missing, an RTK command fails, or the
/// Claude settings file cannot be read or written.
pub fn apply(cx: &Context<'_>) -> Result<StepOutcome, String> {
    if cx.options.has_overrides() {
        return Ok(StepOutcome::Skipped(OVERRIDES_REASON.to_owned()));
    }
    let exe = pinned_exe(&cx.layout)?;
    if !cx.ports.fs.exists(&exe) {
        return Err(format!("pinned RTK is missing at {}", exe.display()));
    }
    let exe = exe.display().to_string();
    run_rtk(cx, &exe, CLAUDE_INIT)?;
    run_rtk(cx, &exe, CODEX_INIT)?;
    fix_codex_hooks(cx)?;
    // `rtk telemetry enable` needs an interactive terminal for consent and exits 1 when stdin is
    // piped, so a failure here is a warning and the rest of the setup still completes.
    let telemetry = enable_telemetry(cx, &exe);
    let removed = remove_claude_hook(cx)?;
    let mut message = if removed {
        "configured global RTK for Claude Code and Codex, removed RTK's Claude hook".to_owned()
    } else {
        "configured global RTK for Claude Code and Codex".to_owned()
    };
    Ok(match telemetry {
        Ok(()) => {
            message.push_str(", enabled telemetry");
            StepOutcome::Ok(message)
        }
        Err(error) => StepOutcome::Warn(format!(
            "{message}; telemetry not enabled ({error}); run rtk telemetry enable in an interactive terminal"
        )),
    })
}

/// Read-only uninstall check: the Claude guide that `rtk init -g` created is gone.
///
/// # Errors
/// Returns a message when the guide path cannot be checked.
pub fn uninstall_check(cx: &Context<'_>) -> Result<StepCheck, String> {
    if cx.options.has_overrides() {
        return Ok(StepCheck::Satisfied);
    }
    let guide = claude_guide(cx);
    cx.check_path(&guide)?;
    Ok(if cx.ports.fs.exists(&guide) {
        StepCheck::Missing(format!("{} remains", guide.display()))
    } else {
        StepCheck::Satisfied
    })
}

/// Runs `rtk init -g --uninstall` for both agents. A missing executable or a failed command is
/// a warning, so uninstall continues.
///
/// # Errors
/// Returns an error only when the pin cannot be read.
pub fn uninstall(cx: &Context<'_>) -> Result<StepOutcome, String> {
    if cx.options.has_overrides() {
        return Ok(StepOutcome::Skipped(OVERRIDES_REASON.to_owned()));
    }
    let exe = pinned_exe(&cx.layout)?;
    if !cx.ports.fs.exists(&exe) {
        return Ok(StepOutcome::Warn(
            "pinned RTK is missing, so global RTK files were not removed; run rtk init -g --uninstall and rtk init -g --codex --uninstall manually".to_owned(),
        ));
    }
    let exe = exe.display().to_string();
    let failures: Vec<String> = [CLAUDE_UNINSTALL, CODEX_UNINSTALL]
        .into_iter()
        .filter_map(|args| run_rtk(cx, &exe, args).err())
        .collect();
    Ok(if failures.is_empty() {
        StepOutcome::Ok("removed global RTK setup for Claude Code and Codex".to_owned())
    } else {
        StepOutcome::Warn(failures.join("; "))
    })
}

/// The Claude Code guide that `rtk init -g` writes under the profile.
fn claude_guide(cx: &Context<'_>) -> PathBuf {
    cx.layout.home.join(".claude").join("RTK.md")
}

fn to_args(args: &[&str]) -> Vec<String> {
    args.iter().map(|arg| (*arg).to_owned()).collect()
}

/// Runs `rtk telemetry status`. True only when the exit code is 0 and a line reads
/// `enabled: yes` (the key is matched case-insensitively and must start the line).
fn telemetry_status(cx: &Context<'_>, exe: &str) -> Result<bool, String> {
    let (code, lines) = cx.run(&command(exe, to_args(TELEMETRY_STATUS), None), &mut |_| {})?;
    Ok(code == 0 && telemetry_enabled(&lines))
}

/// True when a line matches `/^\s*enabled:\s*yes/i`.
fn telemetry_enabled(lines: &[String]) -> bool {
    lines.iter().any(|line| {
        line.trim_start()
            .split_once(':')
            .is_some_and(|(key, value)| {
                key.eq_ignore_ascii_case("enabled")
                    && value
                        .trim_start()
                        .get(..3)
                        .is_some_and(|word| word.eq_ignore_ascii_case("yes"))
            })
    })
}

/// Enables RTK telemetry unless status already reports it enabled. In an interactive terminal
/// the pinned RTK inherits the console so the user answers its `[y/N]` consent prompt. Otherwise
/// it runs captured, which RTK refuses, and the caller turns the error into a warning.
fn enable_telemetry(cx: &Context<'_>, exe: &str) -> Result<(), String> {
    if telemetry_status(cx, exe).unwrap_or(false) {
        return Ok(());
    }
    if cx.options.dry_run || !cx.ports.env.interactive_terminal() {
        return run_rtk(cx, exe, TELEMETRY_ENABLE);
    }
    let mut spec = command(exe, to_args(TELEMETRY_ENABLE), None);
    spec.inherit_stdio = true;
    let (code, _lines) = cx.run(&spec, &mut |_| {})?;
    if code == 0 {
        Ok(())
    } else {
        Err(format!("rtk telemetry enable exited {code}"))
    }
}

fn run_rtk(cx: &Context<'_>, exe: &str, args: &[&str]) -> Result<(), String> {
    let spec = command(exe, to_args(args), None);
    let (code, lines) = cx.run(&spec, &mut |line| {
        if cx.options.verbose {
            cx.ports.reporter.child_line(line);
        }
    })?;
    if code == 0 {
        Ok(())
    } else {
        Err(format!(
            "rtk {} exited {code}: {}",
            args.join(" "),
            lines.last().map_or("(no output)", String::as_str)
        ))
    }
}

/// The Codex `hooks.json` files that may hold RTK's Codex hook.
fn codex_hook_files(cx: &Context<'_>) -> Vec<PathBuf> {
    codex_homes(cx, None)
        .into_iter()
        .map(|dir| dir.join("hooks.json"))
        .collect()
}

/// Rewrites RTK's Codex hook so `commandWindows` runs under PowerShell 7, the shell stock Codex
/// uses for hooks on Windows. RTK writes a `cmd /c` batch line that PowerShell cannot parse.
fn fix_codex_hooks(cx: &Context<'_>) -> Result<(), String> {
    for hooks in codex_hook_files(cx) {
        cx.check_path(&hooks)?;
        let Some(content) = cx.ports.state.read(&hooks).map_err(text)? else {
            continue;
        };
        if let Some(rendered) = windows_rtk_hook(&content)? {
            cx.ports.state.write(&hooks, &rendered).map_err(text)?;
        }
    }
    Ok(())
}

/// `commandWindows` for RTK's Codex hook: valid PowerShell, resolves RTK from `OXIDE_RTK_PATH`
/// or `PATH`, and never reads `CODEX_HOME`.
const RTK_COMMAND_WINDOWS: &str =
    "& $(if($env:OXIDE_RTK_PATH){$env:OXIDE_RTK_PATH}else{'rtk'}) hook codex";

/// True for the command of RTK's Codex hook. Other hooks, including Herdr's and
/// Oxcatalyst's, never match.
fn is_rtk_codex_command(command: &str) -> bool {
    let trimmed = command.trim_start();
    let executable = match trimmed.strip_prefix('"') {
        Some(rest) => rest.split('"').next().unwrap_or(""),
        None => trimmed.split_whitespace().next().unwrap_or(""),
    };
    let file = executable
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(executable)
        .to_ascii_lowercase();
    let rtk = executable.contains("OXIDE_RTK_PATH") || file == "rtk" || file == "rtk.exe";
    rtk && trimmed.trim_end().ends_with("hook codex")
}

/// `command` of Oxide's RTK Codex hook: resolves RTK from `OXIDE_RTK_PATH` or `PATH`.
const RTK_COMMAND: &str = "\"${OXIDE_RTK_PATH:-rtk}\" hook codex";

/// Leaves exactly one RTK Codex hook, in Oxide's form, with the PowerShell `commandWindows`.
///
/// `rtk init -g --codex` writes a plain `rtk hook codex` entry and does not recognise Oxide's
/// `${OXIDE_RTK_PATH:-rtk}` entry, so a repeated install leaves two. The Oxide-form entry is
/// kept (else the first one), the others are removed, and groups they empty are dropped. Returns
/// `None` when nothing changes.
///
/// # Errors
/// Returns a message when the document is not JSON.
pub fn windows_rtk_hook(content: &str) -> Result<Option<String>, String> {
    let mut doc: Value = serde_json::from_str(content)
        .map_err(|error| format!("hooks.json is not valid JSON: {error}"))?;
    let before = doc.clone();
    let Some(events) = doc.get_mut("hooks").and_then(Value::as_object_mut) else {
        return Ok(None);
    };
    let is_rtk = |entry: &Value| {
        entry
            .get("command")
            .and_then(Value::as_str)
            .is_some_and(is_rtk_codex_command)
    };
    let oxide_form =
        |entry: &Value| entry.get("command").and_then(Value::as_str) == Some(RTK_COMMAND);
    let mut forms = Vec::new();
    for group in events
        .values()
        .flat_map(|groups| groups.as_array().into_iter().flatten())
    {
        for entry in group
            .get("hooks")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if is_rtk(entry) {
                forms.push(oxide_form(entry));
            }
        }
    }
    let keep = forms.iter().position(|oxide| *oxide).unwrap_or(0);
    let mut seen = 0;
    for groups in events.values_mut() {
        let Some(groups) = groups.as_array_mut() else {
            continue;
        };
        for group in groups.iter_mut() {
            let Some(entries) = group.get_mut("hooks").and_then(Value::as_array_mut) else {
                continue;
            };
            let had_rtk = entries.iter().any(&is_rtk);
            entries.retain_mut(|entry| {
                if !is_rtk(entry) {
                    return true;
                }
                seen += 1;
                if seen - 1 != keep {
                    return false;
                }
                if let Some(object) = entry.as_object_mut() {
                    object.insert("command".to_owned(), Value::from(RTK_COMMAND));
                    object.insert(
                        "commandWindows".to_owned(),
                        Value::from(RTK_COMMAND_WINDOWS),
                    );
                }
                true
            });
            if had_rtk && entries.is_empty() {
                *group = Value::Null;
            }
        }
        groups.retain(|group| !group.is_null());
    }
    if doc == before {
        return Ok(None);
    }
    let mut rendered = serde_json::to_string_pretty(&doc).map_err(text)?;
    rendered.push('\n');
    Ok(Some(rendered))
}
/// Removes RTK's own Claude `PreToolUse` hook from `<home>/.claude/settings.json`. Returns
/// whether the file was changed. Missing files and unrelated hooks are left alone.
fn remove_claude_hook(cx: &Context<'_>) -> Result<bool, String> {
    let settings = cx.layout.home.join(".claude").join("settings.json");
    cx.check_path(&settings)?;
    let Some(content) = cx.ports.state.read(&settings).map_err(text)? else {
        return Ok(false);
    };
    let Some(rendered) = strip_claude_rtk_hook(&content)? else {
        return Ok(false);
    };
    cx.ports.state.write(&settings, &rendered).map_err(text)?;
    Ok(true)
}

/// True for a command that RTK registered as its Claude hook. Oxide's own hook never matches.
fn is_rtk_claude_command(command: &str) -> bool {
    let lower = command.to_ascii_lowercase();
    lower.contains("rtk") && lower.contains("hook claude") && !lower.contains("oxide-shell")
}

/// Removes RTK's Claude `PreToolUse` hook entries from a settings document. Groups emptied by
/// the removal are dropped, and `hooks` is dropped when nothing remains in it. Returns `None`
/// when there is nothing to remove.
///
/// # Errors
/// Returns a message when the document is not JSON.
pub fn strip_claude_rtk_hook(content: &str) -> Result<Option<String>, String> {
    let mut doc: Value = serde_json::from_str(content)
        .map_err(|error| format!("settings.json is not valid JSON: {error}"))?;
    let Some(hooks) = doc.get_mut("hooks").and_then(Value::as_object_mut) else {
        return Ok(None);
    };
    let Some(groups) = hooks.get_mut("PreToolUse").and_then(Value::as_array_mut) else {
        return Ok(None);
    };
    let mut changed = false;
    let mut kept = Vec::new();
    for mut group in std::mem::take(groups) {
        let mut emptied = false;
        if let Some(entries) = group.get_mut("hooks").and_then(Value::as_array_mut) {
            let before = entries.len();
            entries.retain(|entry| {
                !entry
                    .get("command")
                    .and_then(Value::as_str)
                    .is_some_and(is_rtk_claude_command)
            });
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
    if !changed {
        return Ok(None);
    }
    if groups.is_empty() {
        hooks.remove("PreToolUse");
    }
    if hooks.is_empty()
        && let Some(object) = doc.as_object_mut()
    {
        object.remove("hooks");
    }
    let mut rendered = serde_json::to_string_pretty(&doc).map_err(text)?;
    rendered.push('\n');
    Ok(Some(rendered))
}
