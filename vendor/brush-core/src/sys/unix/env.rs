//! Environment variable retrieval for Unix platforms.

/// Retrieves environment variables from the host process.
///
/// On Unix, this is a direct passthrough to [`std::env::vars()`].
pub(crate) fn get_host_env_vars() -> impl Iterator<Item = (String, String)> {
    std::env::vars()
}

/// A PATH-style list as the shell sees it; on Unix the host form is already the shell form.
pub(crate) fn shell_path_list(value: &str) -> String {
    value.to_string()
}

/// A PATH-style list as a spawned program expects it; identical to the shell form on Unix.
pub(crate) fn native_path_list(value: &str) -> String {
    value.to_string()
}
