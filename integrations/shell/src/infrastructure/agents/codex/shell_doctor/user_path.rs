//! PATH string helpers for the Codex shell doctor: splits the user PATH into entries, expands
//! `%NAME%` references, and compares Windows paths. Reading and writing the user PATH goes
//! through the shared user-environment store.

use std::path::{Path, PathBuf};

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
