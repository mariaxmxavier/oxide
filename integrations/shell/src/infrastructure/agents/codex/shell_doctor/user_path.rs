//! User PATH access for the Codex shell doctor: reads and writes the `User` scope through
//! PowerShell, and expands `%NAME%` entries when they are compared.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Reads and writes the user PATH value. Implemented over the registry in production and by
/// an in-memory store in tests.
pub trait PathStore {
    /// Returns the raw user PATH, or `None` when it cannot be read.
    fn read(&self) -> Option<String>;
    /// Replaces the user PATH; returns `false` when the write failed.
    fn write(&self, value: &str) -> bool;
}

/// The Windows user PATH, read and written through `powershell.exe`.
pub struct UserEnvironmentPath;

const READ_SCRIPT: &str = "[Environment]::GetEnvironmentVariable('Path','User')";
const WRITE_SCRIPT: &str =
    "[Environment]::SetEnvironmentVariable('Path',$env:OXIDE_DOCTOR_PATH,'User')";
/// Variable that carries the new PATH value, so no quoting is needed on the command line.
const VALUE_VARIABLE: &str = "OXIDE_DOCTOR_PATH";

impl PathStore for UserEnvironmentPath {
    fn read(&self) -> Option<String> {
        let output = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", READ_SCRIPT])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        Some(
            String::from_utf8_lossy(&output.stdout)
                .trim_end_matches(['\r', '\n'])
                .to_owned(),
        )
    }

    fn write(&self, value: &str) -> bool {
        Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", WRITE_SCRIPT])
            .env(VALUE_VARIABLE, value)
            .stdin(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }
}

/// Reads and writes the user `CODEX_HOME` value. Implemented over the registry in production
/// and by an in-memory store in tests.
pub trait CodexHomeStore {
    /// Returns the raw user `CODEX_HOME`, or `None` when it is unset or cannot be read.
    fn read(&self) -> Option<String>;
    /// Replaces the user `CODEX_HOME`; returns `false` when the write failed.
    fn write(&self, value: &str) -> bool;
}

/// The Windows user `CODEX_HOME`, read and written through `powershell.exe`.
pub struct UserCodexHome;

const CODEX_HOME_READ_SCRIPT: &str = "[Environment]::GetEnvironmentVariable('CODEX_HOME','User')";
const CODEX_HOME_WRITE_SCRIPT: &str =
    "[Environment]::SetEnvironmentVariable('CODEX_HOME',$env:OXIDE_DOCTOR_CODEX_HOME,'User')";
/// Variable that carries the new `CODEX_HOME` value, so no quoting is needed on the command line.
const CODEX_HOME_VARIABLE: &str = "OXIDE_DOCTOR_CODEX_HOME";

impl CodexHomeStore for UserCodexHome {
    fn read(&self) -> Option<String> {
        let output = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                CODEX_HOME_READ_SCRIPT,
            ])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let value = String::from_utf8_lossy(&output.stdout)
            .trim_end_matches(['\r', '\n'])
            .to_owned();
        (!value.is_empty()).then_some(value)
    }

    fn write(&self, value: &str) -> bool {
        Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                CODEX_HOME_WRITE_SCRIPT,
            ])
            .env(CODEX_HOME_VARIABLE, value)
            .stdin(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }
}

/// Splits a PATH value into entries, keeping the separator-free raw text of each.
#[must_use]
pub fn entries(path_value: &str) -> Vec<String> {
    path_value
        .split(';')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Expands `%NAME%` references in one PATH entry from the process environment. Unknown names
/// are kept as written.
#[must_use]
pub fn expand(entry: &str) -> PathBuf {
    let mut out = String::new();
    let mut rest = entry;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find('%') else {
            out.push_str(&rest[start..]);
            rest = "";
            break;
        };
        let name = &after[..end];
        if let Ok(value) = std::env::var(name)
            && !name.is_empty()
        {
            out.push_str(&value);
        } else {
            out.push('%');
            out.push_str(name);
            out.push('%');
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    PathBuf::from(out)
}

/// Compares two Windows paths: separators and case are ignored, trailing separators too.
#[must_use]
pub fn same_path(left: &Path, right: &Path) -> bool {
    normalize(left) == normalize(right)
}

/// Normalizes a Windows path for comparison.
#[must_use]
pub fn normalize(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

/// Returns the PATH value with `front` moved to the first position and later duplicates
/// removed. Entries are kept as written, so `%NAME%` references survive.
#[must_use]
pub fn with_front(path_value: &str, front: &Path) -> String {
    let mut out = vec![front.to_string_lossy().into_owned()];
    out.extend(
        entries(path_value)
            .into_iter()
            .filter(|entry| !same_path(&expand(entry), front)),
    );
    out.join(";")
}
