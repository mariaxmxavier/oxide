//! Capability evidence for `CLAUDE_CODE_GIT_BASH_PATH`, read without a model call.
//!
//! The native `claude.exe` found on `PATH` is read as bytes and searched for the
//! variable name. Finding it is [`GitBashPathSupport::Supported`]. A Claude Code
//! build that never contains the name cannot read it, so the result is
//! [`GitBashPathSupport::Unsupported`]. An executable counts as a Claude Code
//! build only when it names [`BUILD_MARKER`]; a package-manager launcher that is
//! also called `claude.exe` names neither variable. For such a launcher, and when
//! no native executable is on `PATH` (for example an npm `.cmd` shim), there is
//! nothing to judge: the result is [`GitBashPathSupport::Undetermined`], and
//! configuration proceeds as it did before this probe existed.

use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use super::configuration::GIT_BASH_PATH_VARIABLE;

/// File name of the native Claude Code executable on Windows.
const NATIVE_EXECUTABLE: &str = "claude.exe";
/// Variable every Claude Code build names, used to tell a build from a launcher.
const BUILD_MARKER: &str = "CLAUDE_CONFIG_DIR";
/// Read size for the streaming search. The executable is hundreds of megabytes.
const CHUNK_SIZE: usize = 1 << 20;

/// What the installed Claude Code executable shows about `CLAUDE_CODE_GIT_BASH_PATH`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitBashPathSupport {
    /// The native executable contains the variable name.
    Supported,
    /// The native executable is a Claude Code build without the variable name.
    Unsupported,
    /// No Claude Code build was found to inspect: there is no native executable on
    /// `PATH`, or it is a launcher.
    Undetermined,
}

/// Returns the first `claude.exe` in the `PATH` directories, in search order.
#[must_use]
pub fn locate_native_executable(path_var: &OsStr) -> Option<PathBuf> {
    std::env::split_paths(path_var)
        .map(|directory| directory.join(NATIVE_EXECUTABLE))
        .find(|candidate| candidate.is_file())
}

/// Classifies one native executable by searching its bytes for the variable name.
///
/// # Errors
/// Returns the I/O error when the file cannot be opened or read.
pub fn support_in_executable(path: &Path) -> io::Result<GitBashPathSupport> {
    let names =
        |needle: &str| contains_bytes(&mut File::open(path)?, needle.as_bytes(), CHUNK_SIZE);
    Ok(if names(GIT_BASH_PATH_VARIABLE)? {
        GitBashPathSupport::Supported
    } else if names(BUILD_MARKER)? {
        GitBashPathSupport::Unsupported
    } else {
        GitBashPathSupport::Undetermined
    })
}

/// Streams `reader` in reads of `chunk_size` bytes and reports whether `needle` occurs.
///
/// The last `needle.len() - 1` bytes of each window are kept for the next read,
/// so a match that straddles two reads is still found.
fn contains_bytes<R: Read>(reader: &mut R, needle: &[u8], chunk_size: usize) -> io::Result<bool> {
    if needle.is_empty() {
        return Ok(true);
    }
    let keep = needle.len() - 1;
    let mut window: Vec<u8> = Vec::new();
    let mut chunk = vec![0_u8; chunk_size.max(1)];
    loop {
        let read = match reader.read(&mut chunk) {
            Ok(0) => return Ok(false),
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        window.extend_from_slice(&chunk[..read]);
        if window
            .windows(needle.len())
            .any(|candidate| candidate == needle)
        {
            return Ok(true);
        }
        let excess = window.len().saturating_sub(keep);
        window.drain(..excess);
    }
}

#[cfg(test)]
#[path = "../../../../tests/infrastructure/agents/claude/capability.rs"]
mod tests;
