//! Runs requests through the Brush `bash.exe` process.

use crate::application::ports::execution::{ExecutionError, ShellRunner};
use crate::domain::environment::ShellPath;
use crate::domain::execution::input::ExecutionRequest;
use crate::domain::execution::output::ExecutionOutput;
use crate::domain::execution::status::ExitStatus;
use crate::infrastructure::platform::windows::processes;

/// `ShellRunner` that spawns the shell executable directly.
pub struct BrushRunner;

impl ShellRunner for BrushRunner {
    fn run(
        &self,
        shell: &ShellPath,
        request: &ExecutionRequest,
    ) -> Result<ExecutionOutput, ExecutionError> {
        let env: Vec<(String, String)> = request
            .env
            .iter()
            .map(|variable| (variable.name().to_owned(), variable.value().to_owned()))
            .collect();
        let output = processes::run(
            shell.as_path(),
            &request.argv,
            &request.cwd,
            &env,
            &request.env_remove,
            &request.stdin,
        )
        .map_err(|error| ExecutionError::Spawn {
            shell: shell.display(),
            reason: error.to_string(),
        })?;
        Ok(ExecutionOutput {
            stdout: output.stdout,
            stderr: output.stderr,
            status: ExitStatus::new(output.code),
            pid: Some(output.pid),
        })
    }
}
