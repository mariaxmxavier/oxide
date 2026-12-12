//! Runs contract checks through a shell and aggregates the results.

use std::path::PathBuf;

use crate::application::ports::configuration::{EnvironmentReader, FileStore};
use crate::application::ports::execution::{ContractCheck, ShellRunner};
use crate::domain::checks::{Check, Expectation, StdoutMatch};
use crate::domain::environment::ShellPath;
use crate::domain::execution::input::ExecutionRequest;

/// Environment variable that names the Oxide trace file.
const TRACE_VARIABLE: &str = "OXIDE_TRACE_PATH";

/// Result status of one check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckStatus {
    /// The check observed its expected outcome.
    Passed,
    /// The check failed or could not run.
    Failed,
    /// The check did not apply in this environment (for example, no trace path).
    Skipped,
}

impl CheckStatus {
    /// Returns the lowercase label used in reports.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::Skipped => "skipped",
        }
    }
}

/// Outcome of one named check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckResult {
    /// Check identifier.
    pub name: String,
    /// Pass, fail, or skip.
    pub status: CheckStatus,
    /// Reason for a failure or skip; empty when passed.
    pub detail: String,
}

/// Aggregated verification result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerificationReport {
    /// Results in execution order.
    pub results: Vec<CheckResult>,
}

impl VerificationReport {
    /// Returns `true` when no check failed; skipped checks do not fail the report.
    #[must_use]
    pub fn passed(&self) -> bool {
        self.results
            .iter()
            .all(|result| result.status != CheckStatus::Failed)
    }
}

/// Runs every contract check, plus the trace check when tracing is enabled.
pub struct VerificationService<'a> {
    runner: &'a dyn ShellRunner,
    contracts: Vec<Box<dyn ContractCheck + 'a>>,
    files: &'a dyn FileStore,
    env: &'a dyn EnvironmentReader,
    workdir: PathBuf,
}

impl<'a> VerificationService<'a> {
    /// Creates the service. `workdir` is the cwd for every check and must exist.
    #[must_use]
    pub fn new(
        runner: &'a dyn ShellRunner,
        contracts: Vec<Box<dyn ContractCheck + 'a>>,
        files: &'a dyn FileStore,
        env: &'a dyn EnvironmentReader,
        workdir: PathBuf,
    ) -> Self {
        Self {
            runner,
            contracts,
            files,
            env,
            workdir,
        }
    }

    /// Runs all checks against `shell`.
    #[must_use]
    pub fn verify(&self, shell: &ShellPath) -> VerificationReport {
        let mut results: Vec<CheckResult> = self
            .contracts
            .iter()
            .flat_map(|contract| contract.checks())
            .map(|check| self.run_check(shell, &check))
            .collect();
        results.push(self.trace_check(shell));
        VerificationReport { results }
    }

    fn run_check(&self, shell: &ShellPath, check: &Check) -> CheckResult {
        let request = check.request(&self.workdir);
        let (status, detail) = self.evaluate(shell, &request, &check.expectation);
        CheckResult {
            name: check.name.to_owned(),
            status,
            detail,
        }
    }

    /// Runs `request` and compares the output with `expectation`.
    fn evaluate(
        &self,
        shell: &ShellPath,
        request: &ExecutionRequest,
        expectation: &Expectation,
    ) -> (CheckStatus, String) {
        match self.runner.run(shell, request) {
            Err(error) => (CheckStatus::Failed, error.to_string()),
            Ok(output) => match expectation.mismatch(&output) {
                None => (CheckStatus::Passed, String::new()),
                Some(reason) => (CheckStatus::Failed, reason),
            },
        }
    }

    /// Confirms that a probe run appends a start and an exit record with the
    /// probe's own process id to the Oxide trace file.
    ///
    /// The trace schema carries no command-line arguments, so the records are
    /// matched by the pid the runner reported for the probe. Records written
    /// concurrently by other shells have other pids and do not affect the result.
    fn trace_check(&self, shell: &ShellPath) -> CheckResult {
        let name = "trace-start-exit".to_owned();
        let Some(trace) = self
            .env
            .get(TRACE_VARIABLE)
            .filter(|value| !value.is_empty())
        else {
            return CheckResult {
                name,
                status: CheckStatus::Skipped,
                detail: format!("{TRACE_VARIABLE} not set"),
            };
        };
        let path = PathBuf::from(trace);
        let before = match self.files.read(&path) {
            Ok(content) => content.unwrap_or_default(),
            Err(error) => return failed(name, &format!("cannot read trace: {error}")),
        };
        let probe = Check {
            name: "trace-probe",
            argv: vec!["-c".to_owned(), "echo oxide-trace-probe".to_owned()],
            env: Vec::new(),
            stdin: Vec::new(),
            expectation: Expectation {
                exit_code: 0,
                stdout: StdoutMatch::Any,
            },
        };
        // Session variables would route the probe's records to the
        // session log instead of the trace file, so the probe must not see them.
        let mut request = probe.request(&self.workdir);
        request.env_remove = TRACE_PROBE_ENV_REMOVE
            .iter()
            .map(|name| (*name).to_owned())
            .collect();
        let output = match self.runner.run(shell, &request) {
            Ok(output) => output,
            Err(error) => return failed(name, &error.to_string()),
        };
        if let Some(reason) = probe.expectation.mismatch(&output) {
            return failed(name, &reason);
        }
        let Some(pid) = output.pid else {
            return failed(name, "the shell did not report the probe process id");
        };
        let after = match self.files.read(&path) {
            Ok(content) => content.unwrap_or_default(),
            Err(error) => return failed(name, &format!("cannot read trace: {error}")),
        };
        let appended = after.strip_prefix(before.as_str()).unwrap_or(&after);
        match probe_trace_mismatch(appended, pid) {
            None => CheckResult {
                name,
                status: CheckStatus::Passed,
                detail: String::new(),
            },
            Some(reason) => failed(name, &reason),
        }
    }
}

/// Inherited session variables removed from the trace probe's environment.
///
/// When any of these is present, Oxide writes the probe's records to the
/// session log rather than to the flat trace file.
const TRACE_PROBE_ENV_REMOVE: [&str; 5] = [
    "CLAUDE_CODE_SESSION_ID",
    "CODEX_SESSION_ID",
    "CODEX_THREAD_ID",
    "OXIDE_PARENT_SESSION_ID",
    "OXIDE_AGENT_PATH",
];

/// Returns `None` when `appended` holds a start record and an exit record for
/// `pid` with `exit_code` 0, otherwise the reason.
fn probe_trace_mismatch(appended: &str, pid: u32) -> Option<String> {
    let pid = i64::from(pid);
    let has_start = appended
        .lines()
        .any(|line| is_event(line, "start") && integer_field(line, "pid") == Some(pid));
    if !has_start {
        return Some(format!(
            "no start record for probe pid {pid} appended to the trace file"
        ));
    }
    let exit = appended
        .lines()
        .filter(|line| is_event(line, "exit"))
        .find(|line| integer_field(line, "pid") == Some(pid));
    match exit.map(|line| integer_field(line, "exit_code")) {
        None => Some(format!("no exit record for probe pid {pid}")),
        Some(Some(0)) => None,
        Some(code) => Some(format!(
            "exit record for probe pid {pid} has exit_code {code:?}, expected 0"
        )),
    }
}

/// Returns `true` when the JSON line carries `"event":"<event>"`.
fn is_event(line: &str, event: &str) -> bool {
    line.contains(&format!("\"event\":\"{event}\""))
}

/// Reads an integer field `"<field>":N` from one flat JSON line without a JSON parser.
///
/// Field names are matched with their quotes, so `"pid"` never matches inside
/// another key. Returns `None` when the field is absent or not an integer.
fn integer_field(line: &str, field: &str) -> Option<i64> {
    let key = format!("\"{field}\":");
    let rest = line[line.find(&key)? + key.len()..].trim_start();
    let end = rest
        .char_indices()
        .find(|&(index, character)| {
            !(character.is_ascii_digit() || (index == 0 && character == '-'))
        })
        .map_or(rest.len(), |(index, _)| index);
    rest[..end].parse().ok()
}

fn failed(name: String, detail: &str) -> CheckResult {
    CheckResult {
        name,
        status: CheckStatus::Failed,
        detail: detail.to_owned(),
    }
}

#[cfg(test)]
#[path = "../../../tests/application/services/verification/mod.rs"]
mod tests;
