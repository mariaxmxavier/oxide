//! Environment adapter backed by the current process environment.

use crate::application::ports::configuration::EnvironmentReader;

/// Reads variables from the current process.
pub struct ProcessEnvironment;

impl EnvironmentReader for ProcessEnvironment {
    fn get(&self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }
}

/// Returns the user's home directory, from `USERPROFILE` or `HOME`.
#[must_use]
pub fn home_dir() -> std::path::PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map_or_default(std::path::PathBuf::from)
}
