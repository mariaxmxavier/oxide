//! Computes executable hashes with `certutil.exe`.
//!
//! Both tools run through the injected [`Runner`], so no shell is involved and every
//! output line reaches the caller's `on_line` callback as it arrives.

use std::path::Path;

use crate::application::ports::download::{Downloader, ToolError};
use crate::application::ports::runner::{CommandSpec, Runner};

/// Name of the hashing tool, as it appears in errors.
const CERTUTIL: &str = "certutil.exe";

/// Computes SHA-256 with `certutil.exe`.
pub struct CurlDownloader<'a> {
    runner: &'a dyn Runner,
}

impl<'a> CurlDownloader<'a> {
    /// Creates a hasher that runs tools through `runner`.
    #[must_use]
    pub const fn new(runner: &'a dyn Runner) -> Self {
        Self { runner }
    }
}

impl Downloader for CurlDownloader<'_> {
    fn sha256(&self, path: &Path) -> Result<String, ToolError> {
        let args = vec![
            "-hashfile".to_string(),
            path.to_string_lossy().into_owned(),
            "SHA256".to_string(),
        ];
        let lines = run_tool(self.runner, CERTUTIL, args, &mut |_: &str| {})?;
        lines
            .iter()
            .find_map(|line| hex_digest(line))
            .ok_or_else(|| ToolError {
                tool: CERTUTIL,
                reason: "no SHA-256 digest in the output".to_string(),
            })
    }
}

/// Runs one tool and returns its output lines.
///
/// A spawn failure or a non-zero exit becomes a [`ToolError`]; the error names the exit
/// code and the last non-empty output line.
pub(super) fn run_tool(
    runner: &dyn Runner,
    tool: &'static str,
    args: Vec<String>,
    on_line: &mut dyn FnMut(&str),
) -> Result<Vec<String>, ToolError> {
    let spec = CommandSpec {
        program: tool.to_string(),
        args,
        cwd: None,
        env: Vec::new(),
        inherit_stdio: false,
    };
    let mut lines = Vec::new();
    let code = runner
        .run(&spec, &mut |line: &str| {
            lines.push(line.to_string());
            on_line(line);
        })
        .map_err(|err| ToolError {
            tool,
            reason: err.to_string(),
        })?;
    if code == 0 {
        return Ok(lines);
    }
    let last = lines
        .iter()
        .rev()
        .find(|line| !line.trim().is_empty())
        .map(|line| line.trim().to_string());
    let reason = match last {
        Some(text) => format!("exit code {code}: {text}"),
        None => format!("exit code {code}"),
    };
    Err(ToolError { tool, reason })
}

/// Returns the lowercase digest when `line` is 64 hex digits once spaces are removed.
///
/// `certutil` prints the digest either plain or with spaces between byte pairs.
fn hex_digest(line: &str) -> Option<String> {
    let compact: String = line.chars().filter(|c| !c.is_whitespace()).collect();
    (compact.len() == 64 && compact.chars().all(|c| c.is_ascii_hexdigit()))
        .then(|| compact.to_ascii_lowercase())
}
