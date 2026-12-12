//! Agent-specific adapters.

use std::io::ErrorKind;
use std::path::Path;

use crate::application::ports::configuration::ConfigurationError;
use crate::domain::commands::Agent;
use crate::infrastructure::platform::windows::processes::{self, ProcessOutput};

pub mod claude;
pub mod codex;

fn run_agent_probe(
    agent: Agent,
    programs: &[&str],
    args: &[String],
    cwd: &Path,
    env: &[(String, String)],
) -> Result<Option<ProcessOutput>, ConfigurationError> {
    for program in programs {
        match processes::run(Path::new(program), args, cwd, env, &[], &[]) {
            Ok(output) => return Ok(Some(output)),
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => {
                return Err(ConfigurationError::AgentProbe {
                    agent: agent.name(),
                    reason: format!("cannot run {program}: {error}"),
                });
            }
        }
    }
    Ok(None)
}
