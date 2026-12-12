//! Optional agents: Claude Code and Codex are configured only when they are installed and
//! support shell selection. Oxide never writes an absent or unsupported agent, and uninstall
//! removes only the registrations it created.

use std::path::{Path, PathBuf};

use serde_json::Value;
use toml_edit::{DocumentMut, Item};

use super::context::{Context, command, text};
use super::payload::{Payload, last_line};
use super::transaction::{self, Transaction};
use crate::domain::layout::Layout;
use crate::domain::outcome::StepOutcome;
use crate::domain::plan::StepCheck;

/// Command registered as the Claude Code `PreToolUse` hook for Bash.
pub const HOOK: &str = "~/.oxide/bin/oxide-shell.exe hook claude-pre-tool-use";

/// An optional client that runs Oxide's shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Agent {
    /// Claude Code, configured through `settings.json`.
    Claude,
    /// Codex, configured through `[windows] shell_path` in `config.toml`.
    Codex,
}

impl Agent {
    /// Name used on the command line and in messages.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Agent::Claude => "claude",
            Agent::Codex => "codex",
        }
    }

    /// The settings file of this agent beneath a profile directory.
    #[must_use]
    pub fn config_path(self, home: &Path) -> PathBuf {
        match self {
            Agent::Claude => home.join(".claude").join("settings.json"),
            Agent::Codex => home.join(".codex").join("config.toml"),
        }
    }
}

const AGENTS: [Agent; 2] = [Agent::Claude, Agent::Codex];

/// Runs `oxide-shell configure <agent> --shell <bash>` with `--dry-run` when `dry` is set.
/// The profile is `profile`, so a staging directory can receive the write instead.
fn report(
    cx: &Context<'_>,
    bin: &Path,
    agent: Agent,
    profile: &Path,
    dry: bool,
) -> Result<Value, String> {
    let mut args = vec![
        "configure".to_owned(),
        agent.name().to_owned(),
        "--shell".to_owned(),
        bin.join("bash.exe").display().to_string(),
        "--no-log".to_owned(),
    ];
    if agent == Agent::Codex {
        args.push("--codex-home".to_owned());
        args.push(profile.join(".codex").display().to_string());
    }
    if dry {
        args.push("--dry-run".to_owned());
    }
    let mut spec = command(
        &bin.join("oxide-shell.exe").display().to_string(),
        args,
        None,
    );
    let home = profile.display().to_string();
    spec.env = vec![
        ("USERPROFILE".to_owned(), home.clone()),
        ("HOME".to_owned(), home),
        ("OXIDE_TRACE_PATH".to_owned(), String::new()),
    ];
    let (code, lines) = cx.run(&spec, &mut |_| {})?;
    if code != 0 {
        return Err(format!(
            "{} probe exited {code}: {}",
            agent.name(),
            last_line(&lines)
        ));
    }
    lines
        .iter()
        .find_map(|line| {
            serde_json::from_str::<Value>(line)
                .ok()
                .filter(|doc| doc.get("status").is_some())
        })
        .ok_or_else(|| format!("invalid {} configuration response", agent.name()))
}

/// True when the agent accepts the shell, false when it is absent or unsupported. Any other
/// status, or an `applied` flag on a skipped agent, is an error.
fn supported(doc: &Value) -> Result<bool, String> {
    match doc["status"].as_str() {
        Some("configured" | "unchanged") => Ok(true),
        Some("agent-absent" | "unsupported") if doc["applied"] == false => Ok(false),
        _ => Err("invalid configuration status or applied flag".to_owned()),
    }
}

/// Status check: the agent already has the active shell, or it is not installed.
///
/// # Errors
/// Returns a message when the step cannot be evaluated or applied.
pub fn check(cx: &Context<'_>, agent: Agent) -> Result<StepCheck, String> {
    let Some(target) = transaction::target(cx)? else {
        return Ok(StepCheck::Missing(
            "no runtime release is staged".to_owned(),
        ));
    };
    let bin = target.bin_dir(&cx.layout);
    let doc = report(cx, &bin, agent, &cx.layout.home, true)?;
    if supported(&doc)? && doc["changed"] == true {
        return Ok(StepCheck::Missing(format!(
            "{} configuration requires an update",
            agent.name()
        )));
    }
    Ok(StepCheck::Satisfied)
}

/// Activation step: writes the shell selection into the agent settings when supported.
///
/// The change is first made in a scratch profile, so the real file is replaced only with a
/// complete, verified result. The replacement is journaled with its backup.
///
/// # Errors
/// Returns a message when the probe fails, the staged result is inconsistent or the file
/// cannot be replaced.
pub fn configure(
    cx: &Context<'_>,
    tx: &mut Transaction<'_, '_>,
    agent: Agent,
) -> Result<StepOutcome, String> {
    let payload: Payload = tx.candidate()?.clone();
    let bin = payload.bin_dir(&cx.layout);
    let home = cx.layout.home.clone();
    let doc = report(cx, &bin, agent, &home, true)?;
    let status = doc["status"].as_str().unwrap_or_default().to_owned();
    if !supported(&doc)? {
        return Ok(StepOutcome::Skipped(format!(
            "{}: {status}; not configured",
            agent.name()
        )));
    }
    if doc["changed"] != true {
        return Ok(StepOutcome::Skipped(format!(
            "{}: {status}; unchanged",
            agent.name()
        )));
    }
    let target = agent.config_path(&home);
    cx.check_path(&target)?;
    let before = cx.digest_if_exists(&target)?;
    let scratch = cx.scratch()?;
    let staged = agent.config_path(scratch.path());
    if cx.ports.fs.exists(&target) {
        cx.ports.state.copy(&target, &staged, false).map_err(text)?;
    }
    let applied = report(cx, &bin, agent, scratch.path(), false)?;
    if !supported(&applied)? || applied["applied"] != true {
        return Err(format!("{} support changed during staging", agent.name()));
    }
    if cx.digest_if_exists(&target)? != before {
        return Err(format!(
            "{} settings changed while Oxide was preparing them; run install again",
            agent.name()
        ));
    }
    tx.replace_file(&target, &staged)?;
    Ok(StepOutcome::Ok(format!("{}: {status}", agent.name())))
}

/// Verification check: the active runtime passes `oxide-shell verify`.
///
/// # Errors
/// Returns a message when the step cannot be evaluated or applied.
pub fn verify_check(cx: &Context<'_>) -> Result<StepCheck, String> {
    let Some(target) = transaction::target(cx)? else {
        return Ok(StepCheck::Missing(
            "no runtime release is staged".to_owned(),
        ));
    };
    match target.verify_in(cx, &target.dir(&cx.layout)) {
        Ok(()) => Ok(StepCheck::Satisfied),
        Err(reason) => Ok(StepCheck::Missing(reason)),
    }
}

/// Activation step: verifies the candidate release in place before the commit point.
///
/// # Errors
/// Returns a message when the candidate fails its checksums or its shell verification.
pub fn verify(cx: &Context<'_>, tx: &Transaction<'_, '_>) -> Result<StepOutcome, String> {
    let payload = tx.candidate()?;
    payload.verify_in(cx, &payload.dir(&cx.layout))?;
    Ok(StepOutcome::Ok(format!(
        "{} passed shell verification",
        payload.id
    )))
}

/// Uninstall check: no Oxide-owned shell selection or hook remains in the agent settings.
///
/// # Errors
/// Returns a message when the step cannot be evaluated or applied.
pub fn uninstall_check(cx: &Context<'_>) -> Result<StepCheck, String> {
    for agent in AGENTS {
        if read_registration(cx, agent)?.is_some() {
            return Ok(StepCheck::Missing(format!(
                "{} still registers Oxide",
                agent.name()
            )));
        }
    }
    Ok(StepCheck::Satisfied)
}

/// Uninstall: removes only Oxide's shell selection and hook from each agent's settings.
///
/// Other keys, hooks and formatting of the user's file are not changed.
///
/// # Errors
/// Returns a message when a settings file cannot be parsed or written.
pub fn uninstall(cx: &Context<'_>) -> Result<StepOutcome, String> {
    let mut removed = Vec::new();
    for agent in AGENTS {
        let target = agent.config_path(&cx.layout.home);
        if let Some(content) = read_registration(cx, agent)? {
            cx.check_path(&target)?;
            cx.ports.state.write(&target, &content).map_err(text)?;
            removed.push(agent.name());
        }
    }
    if removed.is_empty() {
        return Ok(StepOutcome::Skipped("no Oxide registrations".to_owned()));
    }
    Ok(StepOutcome::Ok(format!(
        "removed Oxide registrations from {}",
        removed.join(", ")
    )))
}

/// Reads an agent settings file and returns its content with Oxide's registration removed,
/// or `None` when there is nothing to remove.
fn read_registration(cx: &Context<'_>, agent: Agent) -> Result<Option<String>, String> {
    let target = agent.config_path(&cx.layout.home);
    let Some(content) = cx.ports.state.read(&target).map_err(text)? else {
        return Ok(None);
    };
    match agent {
        Agent::Claude => unmerge_claude(&content),
        Agent::Codex => unmerge_codex(&cx.layout, &content),
    }
}

/// Removes the Oxide `PreToolUse` hook from a Claude settings document.
///
/// # Errors
/// Returns a message when the document is not JSON.
pub fn unmerge_claude(content: &str) -> Result<Option<String>, String> {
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
            entries.retain(|entry| entry.get("command").and_then(Value::as_str) != Some(HOOK));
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

/// Removes `[windows] shell_path` from a Codex document when it names an Oxide-owned shell.
///
/// # Errors
/// Returns a message when the document is not TOML.
pub fn unmerge_codex(layout: &Layout, content: &str) -> Result<Option<String>, String> {
    let mut doc = content
        .parse::<DocumentMut>()
        .map_err(|error| format!("config.toml is not valid TOML: {error}"))?;
    let Some(windows) = doc.get_mut("windows").and_then(Item::as_table_like_mut) else {
        return Ok(None);
    };
    let owned = windows
        .get("shell_path")
        .and_then(Item::as_str)
        .is_some_and(|path| layout.owns(path));
    if !owned {
        return Ok(None);
    }
    windows.remove("shell_path");
    let now_empty = windows.is_empty();
    if now_empty {
        doc.remove("windows");
    }
    Ok(Some(doc.to_string()))
}
