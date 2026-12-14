//! Makes a tool's directory resolvable in the shell that runs a rewritten command.
//!
//! A host `PATH` value is `;`-separated, as Windows writes it; inside the Oxide shell it is `:`-separated with `/c/...` entries. Entries compare without regard to
//! case, separator direction or a trailing separator, because Windows accepts all of them for
//! the same location.

use std::path::Path;

/// Lowercase, backslash-separated form of one `PATH` entry without trailing separators.
fn normalize(entry: &str) -> String {
    entry
        .trim()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

/// True when `dir` is one of the entries of `path_env`.
#[must_use]
pub fn on_path(dir: &Path, path_env: Option<&str>) -> bool {
    let wanted = normalize(&dir.display().to_string());
    path_env
        .unwrap_or_default()
        .split(';')
        .any(|entry| normalize(entry) == wanted)
}

/// The POSIX spelling the Oxide shell uses for `dir`: `C:\a\b` becomes `/c/a/b`.
fn shell_form(dir: &str) -> String {
    let text = dir.replace('\\', "/");
    match text.as_bytes() {
        [letter, b':', ..] if letter.is_ascii_alphabetic() => {
            format!("/{}{}", letter.to_ascii_lowercase() as char, &text[2..])
        }
        _ => text,
    }
}

/// Statement that puts `dir` first on the colon-separated `PATH` of the Oxide shell, with a trailing space so a
/// command can follow it. `None` when `dir` contains a character that cannot sit inside
/// double quotes, so the caller must not rewrite.
#[must_use]
pub fn export_prefix(dir: &Path) -> Option<String> {
    let text = dir.display().to_string();
    if text
        .chars()
        .any(|character| matches!(character, '"' | '$' | '`') || character.is_control())
    {
        return None;
    }
    Some(format!("export PATH=\"{}:$PATH\"; ", shell_form(&text)))
}

/// Text to place before a rewritten command so that `dir` resolves. Empty when no `dir` is
/// known or it is already on `path_env`. `None` when `dir` is needed but cannot be quoted, so a
/// rewrite that depends on it must be dropped.
#[must_use]
pub fn resolvable_prefix(dir: Option<&Path>, path_env: Option<&str>) -> Option<String> {
    match dir {
        Some(dir) if !on_path(dir, path_env) => export_prefix(dir),
        _ => Some(String::new()),
    }
}

/// `PATH` value with `dir` first, followed by the entries of `path_env`.
#[must_use]
pub fn path_with(dir: &Path, path_env: Option<&str>) -> String {
    match path_env.map(str::trim).filter(|value| !value.is_empty()) {
        Some(current) => format!("{};{current}", dir.display()),
        None => dir.display().to_string(),
    }
}

#[cfg(test)]
#[path = "../../tests/domain/tool_path.rs"]
mod tests;
