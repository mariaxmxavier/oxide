//! Process adapter: runs executables directly, without a shell, and captures their output.

use std::path::Path;
use std::process::Command;

use crate::application::ports::{PortError, RunOutput, Runner};

/// `Runner` backed by `std::process::Command`.
pub struct StdRunner;

impl Runner for StdRunner {
    fn run(&self, program: &Path, args: &[&str]) -> Result<RunOutput, PortError> {
        let output = Command::new(program)
            .args(args)
            .output()
            .map_err(|error| PortError(format!("cannot start {}: {error}", program.display())))?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let lines = stdout
            .lines()
            .chain(stderr.lines())
            .map(str::to_owned)
            .collect();
        Ok(RunOutput {
            code: output.status.code().unwrap_or(-1),
            lines,
        })
    }
}
