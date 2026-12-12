//! Agent identity chain carried to Brush in `OXIDE_AGENT_PATH` (ADR 0003).
//!
//! The chain is a `/`-separated list of agent ids below a session, for example
//! `parent/child`. Every segment is path-safe, so the value can be placed in a
//! single-quoted shell assignment without further escaping.

/// Environment variable that carries the agent chain to Brush.
pub const AGENT_PATH_VARIABLE: &str = "OXIDE_AGENT_PATH";

/// Longest segment kept; longer identifiers are truncated.
const MAX_SEGMENT_CHARS: usize = 128;

/// Maps one identifier to a path-safe segment.
///
/// Characters outside `[A-Za-z0-9._-]` become `_`. Returns `None` when the
/// result is empty or is `.` or `..`, which would escape the directory layout.
#[must_use]
pub fn sanitize_segment(raw: &str) -> Option<String> {
    let cleaned: String = raw
        .chars()
        .take(MAX_SEGMENT_CHARS)
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-') {
                character
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.chars().all(|character| character == '.') {
        None
    } else {
        Some(cleaned)
    }
}

/// Appends `next` to an inherited chain, sanitizing every segment.
///
/// Returns `None` when `next` has no usable segment, so a hook never produces
/// a chain that does not name the agent it fired in.
#[must_use]
pub fn chain(inherited: Option<&str>, next: &str) -> Option<String> {
    let last = sanitize_segment(next)?;
    let mut segments: Vec<String> = inherited
        .unwrap_or_default()
        .split('/')
        .filter_map(sanitize_segment)
        .collect();
    segments.push(last);
    Some(segments.join("/"))
}

/// Prefixes `command` with an assignment of `path` to [`AGENT_PATH_VARIABLE`].
///
/// `path` must come from [`chain`]; it is quoted without escaping.
#[must_use]
pub fn export_prefixed(path: &str, command: &str) -> String {
    format!("export {AGENT_PATH_VARIABLE}='{path}'; {command}")
}
