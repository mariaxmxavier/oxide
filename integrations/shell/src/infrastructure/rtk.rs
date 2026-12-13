//! RTK command rewriting for the Claude Code Bash hook.
//!
//! Runs `rtk rewrite -- <command>` with a short timeout and reads its stdout. Only an answer
//! that changes the command is used. Every other outcome keeps the original command, so a
//! missing, slow or failing RTK never blocks a Bash call.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use crate::infrastructure::agents::claude::hook::CommandRewriter;

/// Longest time `rtk rewrite` may take before its answer is ignored.
const TIMEOUT: Duration = Duration::from_secs(2);
/// Interval between checks of the child process.
const POLL: Duration = Duration::from_millis(10);
/// Environment variable naming the pinned RTK executable.
const RTK_PATH_VARIABLE: &str = "OXIDE_RTK_PATH";
/// Environment variable that turns RTK rewriting off when truthy.
const RTK_DISABLED_VARIABLE: &str = "RTK_DISABLED";
/// Environment variable that turns RTK rewriting off when false.
const OXIDE_RTK_VARIABLE: &str = "OXIDE_RTK";

/// Rewrites Bash commands with the RTK executable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtkRewriter {
    program: PathBuf,
    enabled: bool,
}

impl RtkRewriter {
    /// Builds the rewriter from the environment. The program is `OXIDE_RTK_PATH` when that
    /// names an existing file, otherwise `rtk` on `PATH`. Rewriting is off when `RTK_DISABLED`
    /// is truthy or `OXIDE_RTK` is false.
    #[must_use]
    pub fn from_environment(env: impl Fn(&str) -> Option<String>) -> Self {
        let enabled = !env(RTK_DISABLED_VARIABLE).is_some_and(|value| is_truthy(&value))
            && !env(OXIDE_RTK_VARIABLE).is_some_and(|value| is_false(&value));
        let program = env(RTK_PATH_VARIABLE)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .filter(|path| path.is_file())
            .unwrap_or_else(|| PathBuf::from("rtk"));
        Self { program, enabled }
    }
}

impl CommandRewriter for RtkRewriter {
    fn tool_dir(&self) -> Option<PathBuf> {
        if self.program.is_absolute() {
            self.program.parent().map(Path::to_path_buf)
        } else {
            None
        }
    }

    fn rewrite(&self, command: &str) -> Option<String> {
        if !self.enabled {
            return None;
        }
        let mut child = Command::new(&self.program)
            .args(["rewrite", "--", command])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let mut stdout = child.stdout.take()?;
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            let mut text = String::new();
            let result = stdout.read_to_string(&mut text).map(|_| text);
            let _ = sender.send(result);
        });
        let deadline = Instant::now() + TIMEOUT;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if Instant::now() < deadline => thread::sleep(POLL),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
            }
        };
        // The drain is bounded too: a grandchild that keeps stdout open must not stall the hook.
        let remaining = deadline.saturating_duration_since(Instant::now()).max(POLL);
        let text = receiver.recv_timeout(remaining).ok()?.ok()?;
        interpret(status.code(), &text, command)
    }
}

/// Decides whether an `rtk rewrite` answer is used. Exit code 0 or 3 with non-empty stdout
/// that differs from `original` is used, without its trailing line ending. Any other exit
/// code, or an empty or unchanged answer, yields `None`.
#[must_use]
pub fn interpret(code: Option<i32>, stdout: &str, original: &str) -> Option<String> {
    if !matches!(code, Some(0 | 3)) {
        return None;
    }
    let rewritten = stdout.trim_end_matches(['\r', '\n']);
    if rewritten.trim().is_empty() || rewritten == original {
        None
    } else {
        Some(rewritten.to_owned())
    }
}

fn is_truthy(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

fn is_false(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "0" | "false" | "off" | "no"
    )
}

#[cfg(test)]
#[path = "../../tests/infrastructure/rtk/mod.rs"]
mod tests;
