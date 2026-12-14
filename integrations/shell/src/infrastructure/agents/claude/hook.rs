//! Claude Code `PreToolUse` hook for Bash calls.
//!
//! Every Bash call is passed through a [`CommandRewriter`] (RTK in production), so the
//! rewrite always runs. A Bash call with a non-empty `agent_id` also exports
//! `OXIDE_AGENT_PATH` as the inherited chain plus that id. The hook never blocks a tool call.
//! Input it cannot use, and a call that needs no change, produce no output and exit code 0.

use std::io::Read;
use std::path::PathBuf;

use serde_json::{Map, Value, json};

use crate::domain::agent_path::{chain, export_prefixed};
use crate::domain::tool_path::resolvable_prefix;

/// Largest hook payload read; anything beyond is ignored.
const MAX_INPUT_BYTES: u64 = 1 << 20;

/// Longest command text shown in the `systemMessage` for each side of a rewrite.
const MESSAGE_CHARS: usize = 120;

/// Rewrites one Bash command. `None` keeps the command unchanged.
pub trait CommandRewriter {
    /// Returns the rewritten command, or `None` to keep `command`.
    fn rewrite(&self, command: &str) -> Option<String>;

    /// Directory of the executable that `rewrite` runs, when it is named by an absolute path.
    /// The shell that runs a rewritten command must find its tools there, so the hook puts it
    /// on `PATH` first when the running shell does not have it.
    fn tool_dir(&self) -> Option<PathBuf> {
        None
    }
}

impl<F> CommandRewriter for F
where
    F: Fn(&str) -> Option<String>,
{
    fn rewrite(&self, command: &str) -> Option<String> {
        self(command)
    }
}

/// Returns the JSON response for one hook payload, or `None` for no output.
///
/// The command is first rewritten by `rewriter`; when `agent_id` is non-empty the result is
/// prefixed with the `OXIDE_AGENT_PATH` export. A rewrite is announced with a `systemMessage`.
/// The `PATH` of this process decides whether the rewrite needs a `PATH` prefix.
#[must_use]
pub fn respond(
    input: impl Read,
    inherited: Option<&str>,
    rewriter: &dyn CommandRewriter,
) -> Option<String> {
    let path_env = std::env::var("PATH").ok();
    respond_with_path(input, inherited, rewriter, path_env.as_deref())
}

/// [`respond`] with the `PATH` the shell that runs the command is assumed to have.
fn respond_with_path(
    input: impl Read,
    inherited: Option<&str>,
    rewriter: &dyn CommandRewriter,
    path_env: Option<&str>,
) -> Option<String> {
    let mut text = String::new();
    input.take(MAX_INPUT_BYTES).read_to_string(&mut text).ok()?;
    let payload: Value = serde_json::from_str(&text).ok()?;
    if payload.get("tool_name")?.as_str()? != "Bash" {
        return None;
    }
    let tool_input = payload.get("tool_input")?.as_object()?;
    let original = tool_input.get("command")?.as_str()?;
    // `rtk <name>` runs `<name>` as a program found on PATH, which an in-process builtin is not.
    let shown = if runs_builtin(original) {
        None
    } else {
        rewriter.rewrite(original).filter(|text| text != original)
    };
    // A rewrite runs only when its tool directory can be made resolvable (fail open otherwise).
    let prefix = resolvable_prefix(rewriter.tool_dir().as_deref(), path_env);
    let rewritten = shown.filter(|_| prefix.is_some());
    let base = match (&rewritten, &prefix) {
        (Some(text), Some(prefix)) => format!("{prefix}{text}"),
        _ => original.to_owned(),
    };
    let agent_id = payload
        .get("agent_id")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let command = match chain(inherited, agent_id) {
        Some(path) if !agent_id.is_empty() => export_prefixed(&path, &base),
        _ => base,
    };
    if command == original {
        return None;
    }
    let mut updated: Map<String, Value> = tool_input.clone();
    updated.insert("command".to_owned(), Value::String(command));
    let mut response = json!({
        "hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "updatedInput": updated,
        }
    });
    if let Some(rewritten) = &rewritten {
        response["systemMessage"] =
            Value::String(format!("RTK: {} -> {}", clip(original), clip(rewritten)));
    }
    serde_json::to_string(&response).ok()
}

/// Utilities Oxide shell bundles and runs in process, so no program of that name exists on `PATH`.
/// Kept in step with `enable -a` of the bundled coreutils (`runtime/tests/posix_paths.rs`).
const BUILTIN_UTILITIES: &[&str] = &[
    "arch",
    "b2sum",
    "base32",
    "base64",
    "basename",
    "basenc",
    "cat",
    "cksum",
    "comm",
    "cp",
    "csplit",
    "cut",
    "date",
    "dd",
    "df",
    "dir",
    "dircolors",
    "dirname",
    "du",
    "env",
    "expand",
    "expr",
    "factor",
    "find",
    "fmt",
    "fold",
    "head",
    "hostname",
    "join",
    "link",
    "ln",
    "ls",
    "md5sum",
    "mkdir",
    "mktemp",
    "more",
    "mv",
    "nl",
    "nproc",
    "numfmt",
    "od",
    "paste",
    "pr",
    "printenv",
    "ptx",
    "readlink",
    "realpath",
    "rm",
    "rmdir",
    "seq",
    "sha1sum",
    "sha224sum",
    "sha256sum",
    "sha384sum",
    "sha512sum",
    "shred",
    "shuf",
    "sleep",
    "sort",
    "split",
    "sum",
    "sync",
    "tac",
    "tail",
    "tee",
    "touch",
    "tr",
    "truncate",
    "tsort",
    "uname",
    "unexpand",
    "uniq",
    "unlink",
    "vdir",
    "wc",
    "whoami",
    "xargs",
    "yes",
];

/// Whether any command of the pipeline or list `command` is a bundled in-process utility.
fn runs_builtin(command: &str) -> bool {
    command
        .split(['|', '&', ';', '\n', '(', ')', '{', '}'])
        .filter_map(|segment| segment.split_whitespace().find(|word| !is_assignment(word)))
        .map(|word| word.trim_matches(['"', '\'']))
        .any(|word| BUILTIN_UTILITIES.contains(&word))
}

/// Whether `word` is a `NAME=value` prefix assignment.
fn is_assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// Shortens `text` to [`MESSAGE_CHARS`] characters, marking the cut with `...`.
fn clip(text: &str) -> String {
    if text.chars().count() <= MESSAGE_CHARS {
        return text.to_owned();
    }
    let head: String = text.chars().take(MESSAGE_CHARS).collect();
    format!("{head}...")
}

#[cfg(test)]
#[path = "../../../../tests/infrastructure/agents/claude/hook.rs"]
mod tests;
