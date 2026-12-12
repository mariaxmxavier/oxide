//! Reports the installed Codex CLI version by running `codex --version`.
//!
//! On Windows the npm install provides `codex.cmd` rather than `codex.exe`,
//! so both names are tried; no shell is involved in the lookup.

use std::path::Path;

use crate::application::ports::discovery::AgentLocator;
use crate::domain::commands::Agent;
use crate::infrastructure::platform::windows::processes;

/// Program names tried in order when looking up the Codex CLI on `PATH`.
pub(super) const CODEX_PROGRAMS: &[&str] = &["codex", "codex.cmd"];

/// Looks up the Codex CLI on `PATH`.
pub struct CodexCli;

impl AgentLocator for CodexCli {
    fn installed_version(&self, agent: Agent) -> Option<String> {
        if agent != Agent::Codex {
            return None;
        }
        CODEX_PROGRAMS
            .iter()
            .find_map(|program| version_of(program))
    }
}

fn version_of(program: &str) -> Option<String> {
    let output = processes::run(
        Path::new(program),
        &["--version".to_owned()],
        &std::env::temp_dir(),
        &[],
        &[],
        &[],
    )
    .ok()?;
    if output.code != Some(0) {
        return None;
    }
    first_line(&output.stdout)
}

/// First non-empty trimmed line of `stdout`.
fn first_line(stdout: &[u8]) -> Option<String> {
    String::from_utf8_lossy(stdout)
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
#[path = "../../../../tests/infrastructure/agents/codex/discovery/mod.rs"]
mod tests;
