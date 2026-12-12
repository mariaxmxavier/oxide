//! Validated values describing the shell executable and environment variables.

use std::error::Error;
use std::fmt;
use std::path::{Path, PathBuf};

/// Reasons a candidate shell path is rejected by the domain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellPathError {
    /// The path is not absolute, so it could be resolved through `PATH` or the working directory.
    NotAbsolute(PathBuf),
    /// The file name is neither `bash.exe` nor `sh.exe`.
    UnsupportedName(PathBuf),
}

impl fmt::Display for ShellPathError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAbsolute(path) => write!(
                formatter,
                "shell path must be absolute, got '{}'",
                path.display()
            ),
            Self::UnsupportedName(path) => write!(
                formatter,
                "shell executable must be named bash.exe or sh.exe, got '{}'",
                path.display()
            ),
        }
    }
}

impl Error for ShellPathError {}

/// An absolute path to a Brush-compatible `bash.exe` or `sh.exe`.
///
/// The domain checks only the syntactic rules; existence and version are
/// verified by application ports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellPath(PathBuf);

impl ShellPath {
    /// Validates a candidate shell path.
    ///
    /// # Errors
    /// Returns [`ShellPathError::NotAbsolute`] for relative paths and
    /// [`ShellPathError::UnsupportedName`] when the file name is not
    /// `bash.exe` or `sh.exe` (compared case-insensitively).
    pub fn new(path: impl Into<PathBuf>) -> Result<Self, ShellPathError> {
        let path = path.into();
        if !path.is_absolute() {
            return Err(ShellPathError::NotAbsolute(path));
        }
        let name = file_name_lowercase(&path);
        if name != "bash.exe" && name != "sh.exe" {
            return Err(ShellPathError::UnsupportedName(path));
        }
        Ok(Self(path))
    }

    /// Returns the validated path.
    #[must_use]
    pub fn as_path(&self) -> &Path {
        &self.0
    }

    /// Returns the path as text for logs and TOML values.
    #[must_use]
    pub fn display(&self) -> String {
        self.0.display().to_string()
    }

    /// Returns `true` when the file name is `bash.exe`; Codex rejects `sh.exe`.
    #[must_use]
    pub fn is_bash(&self) -> bool {
        file_name_lowercase(&self.0) == "bash.exe"
    }
}

fn file_name_lowercase(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// A single `NAME=value` pair added to a child process environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvironmentVariable {
    name: String,
    value: String,
}

impl EnvironmentVariable {
    /// Creates a variable pair.
    #[must_use]
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
        }
    }

    /// Returns the variable name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the variable value.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }
}

#[cfg(test)]
#[path = "../../tests/domain/environment/mod.rs"]
mod tests;
