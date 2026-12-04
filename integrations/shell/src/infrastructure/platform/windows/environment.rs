//! Environment adapter backed by the current process environment.

use crate::application::ports::configuration::EnvironmentReader;

/// Reads variables from the current process.
pub struct ProcessEnvironment;

impl EnvironmentReader for ProcessEnvironment {
    fn get(&self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }
}
