//! The `bash` MCP tool: runs one command with the active Oxide `bash.exe -c`, after the RTK
//! rewrite, with a timeout that kills the whole process tree.

use std::io::{self, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use crate::domain::tool_path::{on_path, path_with};
use crate::infrastructure::agents::claude::hook::CommandRewriter;

/// Default and maximum tool timeout, in milliseconds.
pub const MAX_TIMEOUT_MS: u64 = 600_000;
/// Longest output kept in the tool result, in characters. The tail is kept.
const OUTPUT_CAP: usize = 30_000;
/// Bytes of each stream kept while reading (see `read_tail`).
const TAIL_BYTES: usize = OUTPUT_CAP * 4;
/// Interval between checks of the child process.
const POLL: Duration = Duration::from_millis(20);
/// How long to wait for captured output after the process ended.
const DRAIN: Duration = Duration::from_secs(2);

/// Result of one `bash` tool call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BashOutcome {
    /// Header line, combined output and the exit line.
    pub text: String,
    /// True for a non-zero exit, a timeout, or a spawn failure.
    pub is_error: bool,
}

/// Runs `command` with `bash` and returns the formatted outcome.
#[must_use]
pub fn execute(
    bash: &Path,
    command: &str,
    workdir: Option<&Path>,
    timeout: Duration,
    rewriter: &dyn CommandRewriter,
) -> BashOutcome {
    let rewritten = rewriter.rewrite(command);
    // A rewritten command names its tools by bare name, so the child gets their directory on
    // PATH when this process does not already have it.
    let path_env = std::env::var("PATH").ok();
    let child_path = rewritten
        .as_ref()
        .and_then(|_| rewriter.tool_dir())
        .filter(|dir| !on_path(dir, path_env.as_deref()))
        .map(|dir| path_with(&dir, path_env.as_deref()));
    let executed = rewritten.unwrap_or_else(|| command.to_owned());
    let header = format!("[oxide {}] $ {executed}", bash.display());

    if let Some(dir) = workdir.filter(|dir| !dir.is_dir()) {
        return BashOutcome {
            text: format!(
                "{header}\nworkdir not found: {}\nexit workdir-missing",
                dir.display()
            ),
            is_error: true,
        };
    }
    let mut process = Command::new(bash);
    process
        .arg("-c")
        .arg(&executed)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(path) = &child_path {
        process.env("PATH", path);
    }
    if let Some(dir) = workdir {
        process.current_dir(dir);
    }
    let mut child = match process.spawn() {
        Ok(child) => child,
        Err(error) => {
            return BashOutcome {
                text: format!("{header}\ncannot start the Oxide shell: {error}\nexit spawn-failed"),
                is_error: true,
            };
        }
    };

    let stdout = capture(child.stdout.take());
    let stderr = capture(child.stderr.take());
    let deadline = Instant::now() + timeout;
    let ended = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ended::Exited(status.code()),
            Ok(None) if Instant::now() < deadline => thread::sleep(POLL),
            Ok(None) => {
                kill_tree(&mut child);
                break Ended::TimedOut;
            }
            Err(error) => {
                kill_tree(&mut child);
                break Ended::WaitFailed(error.to_string());
            }
        }
    };
    let body = combine(
        &stdout.recv_timeout(DRAIN).unwrap_or_default(),
        &stderr.recv_timeout(DRAIN).unwrap_or_default(),
    );
    let (status, is_error) = match ended {
        Ended::Exited(code) => (
            code.map_or_else(|| "terminated".to_owned(), |c| c.to_string()),
            code != Some(0),
        ),
        Ended::TimedOut => (format!("timeout after {} ms", timeout.as_millis()), true),
        Ended::WaitFailed(message) => (format!("wait failed: {message}"), true),
    };
    let mut text = header;
    if !body.is_empty() {
        text.push('\n');
        text.push_str(body.trim_end_matches(['\r', '\n']));
    }
    text.push_str("\nexit ");
    text.push_str(&status);
    BashOutcome { text, is_error }
}

/// How the child process ended.
enum Ended {
    Exited(Option<i32>),
    TimedOut,
    WaitFailed(String),
}

/// Reads a pipe on a helper thread and sends the decoded tail once it closes.
fn capture<R: Read + Send + 'static>(pipe: Option<R>) -> mpsc::Receiver<String> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let text = pipe.map_or_else(String::new, read_tail);
        let _ = sender.send(text);
    });
    receiver
}

/// Reads a pipe to its end while keeping only the last `TAIL_BYTES` bytes. Four bytes hold
/// at least one character, so the kept tail always has at least `OUTPUT_CAP` characters.
fn read_tail<R: Read>(mut pipe: R) -> String {
    let mut tail: Vec<u8> = Vec::new();
    let mut chunk = [0_u8; 8192];
    loop {
        match pipe.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                tail.extend_from_slice(&chunk[..n]);
                if tail.len() > 2 * TAIL_BYTES {
                    let cut = tail.len() - TAIL_BYTES;
                    tail.drain(..cut);
                }
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
    if tail.len() > TAIL_BYTES {
        let cut = tail.len() - TAIL_BYTES;
        tail.drain(..cut);
    }
    String::from_utf8_lossy(&tail).into_owned()
}

/// Joins stdout and stderr, then keeps only the last `OUTPUT_CAP` characters.
fn combine(stdout: &str, stderr: &str) -> String {
    let mut out = stdout.to_owned();
    if !stdout.is_empty() && !stderr.is_empty() && !stdout.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(stderr);
    let chars: Vec<char> = out.chars().collect();
    if chars.len() <= OUTPUT_CAP {
        return out;
    }
    let tail: String = chars[chars.len() - OUTPUT_CAP..].iter().collect();
    format!("[... output truncated ...]\n{tail}")
}

/// Kills the child and, on Windows, every process it started.
fn kill_tree(child: &mut std::process::Child) {
    #[cfg(windows)]
    {
        let _ = Command::new("taskkill")
            .args(["/PID", &child.id().to_string(), "/T", "/F"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(test)]
#[path = "../../../tests/infrastructure/mcp_server/bash.rs"]
mod tests;
