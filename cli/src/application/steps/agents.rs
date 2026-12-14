//! Optional agents: Claude Code and Codex are configured only when they are installed and
//! support shell selection. Oxide never writes an absent or unsupported agent, and uninstall
//! removes only the registrations it created.

use std::path::{Path, PathBuf};

use serde_json::Value;
use toml_edit::{DocumentMut, Item};

use super::context::{Context, command, text};
use super::payload::{Payload, last_line};
use super::record::{InstallRecord, codex_homes};
use super::transaction::{self, Transaction};
use crate::domain::layout::Layout;
use crate::domain::outcome::StepOutcome;
use crate::domain::plan::StepCheck;

/// Command registered as the Claude Code `PreToolUse` hook for Bash.
pub const HOOK: &str = "~/.oxide/bin/oxide-shell.exe hook claude-pre-tool-use";

/// Name of the Codex MCP server table, `[mcp_servers.oxide-bash]`, registered by the doctor.
const MCP_SERVER: &str = "oxide";

/// The server name earlier releases registered.
const LEGACY_MCP_SERVER: &str = "oxide-bash";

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

    /// The settings file of this agent. Claude reads `<home>/.claude`; Codex reads
    /// `config.toml` in `codex_home`.
    #[must_use]
    pub fn config_path(self, home: &Path, codex_home: &Path) -> PathBuf {
        match self {
            Agent::Claude => home.join(".claude").join("settings.json"),
            Agent::Codex => codex_home.join("config.toml"),
        }
    }
}

/// Every agent settings file Oxide may have written, as (agent, root, file). The root is the
/// directory the file lives under, which bounds the reparse-point check for that file: the
/// profile for Claude, and each known Codex directory for Codex.
fn registration_files(
    cx: &Context<'_>,
    record: Option<&InstallRecord>,
) -> Vec<(Agent, PathBuf, PathBuf)> {
    let mut files = vec![(
        Agent::Claude,
        cx.layout.home.clone(),
        Agent::Claude.config_path(&cx.layout.home, &cx.codex_home),
    )];
    for dir in codex_homes(cx, record) {
        let file = Agent::Codex.config_path(&cx.layout.home, &dir);
        files.push((Agent::Codex, dir, file));
    }
    files
}

/// Runs `oxide-shell configure <agent> --shell <bash>` with `--dry-run` when `dry` is set.
/// The profile is `profile` and the Codex directory is `codex_home`, so a staging directory can
/// receive the write instead of the real files.
fn report(
    cx: &Context<'_>,
    bin: &Path,
    agent: Agent,
    profile: &Path,
    codex_home: &Path,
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
        args.push(codex_home.display().to_string());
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
    let doc = report(cx, &bin, agent, &cx.layout.home, &cx.codex_home, true)?;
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
    if agent == Agent::Codex {
        // Codex runs Oxide shell through the PATH shim and the `oxide-bash` MCP server
        // (ConfigureCodexBash), never through `[windows] shell_path`, so nothing is written here.
        return Ok(StepOutcome::Skipped(
            "codex: [windows] shell_path not used; PATH shim and MCP oxide used".to_owned(),
        ));
    }
    let payload: Payload = tx.candidate()?.clone();
    let bin = payload.bin_dir(&cx.layout);
    let home = cx.layout.home.clone();
    let codex_home = cx.codex_home.clone();
    let doc = report(cx, &bin, agent, &home, &codex_home, true)?;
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
    let target = agent.config_path(&home, &codex_home);
    cx.check_path(&target)?;
    let before = cx.digest_if_exists(&target)?;
    let scratch = cx.scratch()?;
    let staged_codex = scratch.path().join("codex-home");
    let staged = agent.config_path(scratch.path(), &staged_codex);
    if cx.ports.fs.exists(&target) {
        cx.ports.state.copy(&target, &staged, false).map_err(text)?;
    }
    let applied = report(cx, &bin, agent, scratch.path(), &staged_codex, false)?;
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
    let record = InstallRecord::load(cx)?;
    for (agent, _, target) in registration_files(cx, record.as_ref()) {
        if read_registration(cx, agent, &target)?.is_some() {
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
/// Codex is cleaned in every Codex directory an install recorded, even when `CODEX_HOME` has
/// changed since. Other keys and hooks are not changed. A Codex file keeps its formatting; a
/// Claude settings file is written back as indented JSON with its key order kept.
///
/// # Errors
/// Returns a message when a settings file cannot be parsed or written.
pub fn uninstall(cx: &Context<'_>) -> Result<StepOutcome, String> {
    let record = InstallRecord::load(cx)?;
    let mut removed: Vec<&str> = Vec::new();
    for (agent, root, target) in registration_files(cx, record.as_ref()) {
        if let Some(content) = read_registration(cx, agent, &target)? {
            // A file under the profile is checked from the profile, so a reparse point at
            // `~/.codex` itself is refused, as it is during install.
            let root = if target.starts_with(&cx.layout.home) {
                &cx.layout.home
            } else {
                &root
            };
            cx.ports.state.check_path(root, &target).map_err(text)?;
            cx.ports.state.write(&target, &content).map_err(text)?;
            if !removed.contains(&agent.name()) {
                removed.push(agent.name());
            }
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
fn read_registration(
    cx: &Context<'_>,
    agent: Agent,
    target: &Path,
) -> Result<Option<String>, String> {
    let Some(content) = cx.ports.state.read(target).map_err(text)? else {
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

/// Removes the Codex registrations Oxide made: `[windows] shell_path` when it names an
/// Oxide-owned shell, and `[mcp_servers.oxide-bash]` when its command lives under `~/.oxide`.
/// Tables left empty by the removal are dropped too.
///
/// # Errors
/// Returns a message when the document is not TOML.
pub fn unmerge_codex(layout: &Layout, content: &str) -> Result<Option<String>, String> {
    let mut doc = content
        .parse::<DocumentMut>()
        .map_err(|error| format!("config.toml is not valid TOML: {error}"))?;
    let mut changed = false;

    let mut windows_empty = false;
    if let Some(windows) = doc.get_mut("windows").and_then(Item::as_table_like_mut) {
        let owned = windows
            .get("shell_path")
            .and_then(Item::as_str)
            .is_some_and(|path| layout.owns(path));
        if owned {
            windows.remove("shell_path");
            windows_empty = windows.is_empty();
            changed = true;
        }
    }
    if windows_empty {
        doc.remove("windows");
    }

    let mut servers_empty = false;
    if let Some(servers) = doc.get_mut("mcp_servers").and_then(Item::as_table_like_mut) {
        for name in [MCP_SERVER, LEGACY_MCP_SERVER] {
            let owned = servers
                .get(name)
                .and_then(Item::as_table_like)
                .and_then(|server| server.get("command"))
                .and_then(Item::as_str)
                .is_some_and(|command| layout.owns(command));
            if owned {
                servers.remove(name);
                changed = true;
            }
        }
        servers_empty = servers.is_empty();
    }
    if servers_empty {
        doc.remove("mcp_servers");
    }

    Ok(changed.then(|| doc.to_string()))
}
