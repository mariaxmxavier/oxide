//! Agent CLI version policy: Oxide tracks the latest Codex, patched against one base.

/// Codex release that the Oxide Codex patch is based on. Every other Codex
/// version is reported for review until the patch is rebased onto it.
pub const CODEX_PATCH_BASE: &str = "0.173.0";

/// Extracts the bare version number from a `--version` line such as `codex-cli 0.173.0`.
#[must_use]
pub fn codex_version_number(reported: &str) -> &str {
    reported.split_whitespace().last().unwrap_or(reported)
}

/// Warnings for a reported Codex version that differs from [`CODEX_PATCH_BASE`].
///
/// Returns no warnings when Codex is not installed (`None`) or matches the base.
/// The warning is non-blocking: callers keep exit code 0.
#[must_use]
pub fn codex_review_warnings(reported: Option<&str>) -> Vec<String> {
    let Some(reported) = reported else {
        return Vec::new();
    };
    let found = codex_version_number(reported);
    if found == CODEX_PATCH_BASE {
        return Vec::new();
    }
    vec![format!(
        "warning: review needed: Codex {found} differs from patch base {CODEX_PATCH_BASE}; patch rebase pending"
    )]
}
