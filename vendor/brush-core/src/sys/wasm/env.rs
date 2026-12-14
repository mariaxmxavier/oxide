//! Environment variable retrieval for wasm platforms.

/// Retrieves environment variables from the host process.
///
/// A direct passthrough to [`std::env::vars()`]: WASI hosts supply the
/// environment, while targets without one (e.g., `wasm32-unknown-unknown`)
/// yield no variables.
pub(crate) fn get_host_env_vars() -> impl Iterator<Item = (String, String)> {
    std::env::vars()
}

/// A PATH-style list as the shell sees it; the host form is already the shell form.
pub(crate) fn shell_path_list(value: &str) -> String {
    value.to_string()
}

/// A PATH-style list as a spawned program expects it; identical to the shell form.
pub(crate) fn native_path_list(value: &str) -> String {
    value.to_string()
}
