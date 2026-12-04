use std::cell::RefCell;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

use super::super::VerificationService;
use crate::application::ports::configuration::{EnvironmentReader, FileStore};
use crate::application::ports::execution::{ContractCheck, ExecutionError, ShellRunner};
use crate::domain::checks::{Check, Expectation, StdoutMatch};
use crate::domain::environment::ShellPath;
use crate::domain::execution::input::ExecutionRequest;
use crate::domain::execution::output::ExecutionOutput;
use crate::domain::execution::status::ExitStatus;

pub(super) const TRACE: &str = "trace.jsonl";

/// Runner that echoes the script after `echo ` and exits with the code after `exit `.
/// When `trace` is set, it appends Sill-shaped records for each run.
pub(super) struct ScriptedRunner<'a> {
    pub(super) files: Option<&'a MemoryFiles>,
    pub(super) trace_exit_code: i32,
    pub(super) fail_spawn: bool,
    pub(super) requests: RefCell<Vec<ExecutionRequest>>,
}

impl ScriptedRunner<'_> {
    pub(super) fn new() -> Self {
        Self {
            files: None,
            trace_exit_code: 0,
            fail_spawn: false,
            requests: RefCell::new(Vec::new()),
        }
    }
}

impl ShellRunner for ScriptedRunner<'_> {
    fn run(
        &self,
        shell: &ShellPath,
        request: &ExecutionRequest,
    ) -> Result<ExecutionOutput, ExecutionError> {
        self.requests.borrow_mut().push(request.clone());
        if self.fail_spawn {
            return Err(ExecutionError::Spawn {
                shell: shell.display(),
                reason: "access denied".to_owned(),
            });
        }
        let script = request.argv.last().cloned().unwrap_or_default();
        if let Some(files) = self.files {
            files.append(
                    TRACE,
                    &format!(
                        "{{\"pid\":41,\"cwd\":\"x\",\"argv\":[\"bash.exe\",\"-c\",\"{script}\"],\"ts\":\"t\",\"event\":\"start\"}}\n\
                         {{\"ts\":\"t\",\"pid\":41,\"event\":\"exit\",\"exit_code\":{},\"duration_ms\":3}}\n",
                        self.trace_exit_code
                    ),
                );
        }
        let (stdout, code) = if let Some(code) = script.strip_prefix("exit ") {
            (Vec::new(), code.parse().unwrap_or(1))
        } else if let Some(text) = script.strip_prefix("echo ") {
            (format!("{text}\n").into_bytes(), 0)
        } else {
            (Vec::new(), 0)
        };
        Ok(ExecutionOutput {
            stdout,
            stderr: Vec::new(),
            status: ExitStatus::new(Some(code)),
        })
    }
}

#[derive(Default)]
pub(super) struct MemoryFiles {
    pub(super) content: RefCell<HashMap<PathBuf, String>>,
    pub(super) unreadable: bool,
}

impl MemoryFiles {
    pub(super) fn append(&self, path: &str, text: &str) {
        self.content
            .borrow_mut()
            .entry(PathBuf::from(path))
            .or_default()
            .push_str(text);
    }
}

impl FileStore for MemoryFiles {
    fn read(&self, path: &Path) -> io::Result<Option<String>> {
        if self.unreadable {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "denied"));
        }
        Ok(self.content.borrow().get(path).cloned())
    }
    fn is_file(&self, path: &Path) -> bool {
        self.content.borrow().contains_key(path)
    }
    fn write(&self, path: &Path, content: &str) -> io::Result<()> {
        self.content
            .borrow_mut()
            .insert(path.to_path_buf(), content.to_owned());
        Ok(())
    }
    fn copy(&self, from: &Path, to: &Path) -> io::Result<()> {
        let text = self.content.borrow().get(from).cloned().unwrap_or_default();
        self.write(to, &text)
    }
}

pub(super) struct Env(pub(super) HashMap<String, String>);

impl Env {
    pub(super) fn empty() -> Self {
        Self(HashMap::new())
    }
    pub(super) fn with_trace() -> Self {
        Self(HashMap::from([("SILL_TRACE".to_owned(), TRACE.to_owned())]))
    }
}

impl EnvironmentReader for Env {
    fn get(&self, name: &str) -> Option<String> {
        self.0.get(name).cloned()
    }
}

pub(super) struct Contract(pub(super) Vec<Check>);

impl ContractCheck for Contract {
    fn checks(&self) -> Vec<Check> {
        self.0.clone()
    }
}

pub(super) fn check(
    name: &'static str,
    script: &str,
    exit_code: i32,
    stdout: StdoutMatch,
) -> Check {
    Check {
        name,
        argv: vec!["-c".to_owned(), script.to_owned()],
        env: Vec::new(),
        stdin: Vec::new(),
        expectation: Expectation { exit_code, stdout },
    }
}

pub(super) fn shell() -> ShellPath {
    ShellPath::new(std::env::temp_dir().join("bash.exe"))
        .unwrap_or_else(|error| unreachable!("{error}"))
}

pub(super) fn service<'a>(
    runner: &'a ScriptedRunner<'a>,
    checks: Vec<Check>,
    files: &'a MemoryFiles,
    env: &'a Env,
) -> VerificationService<'a> {
    VerificationService::new(
        runner,
        vec![Box::new(Contract(checks))],
        files,
        env,
        PathBuf::from("workdir"),
    )
}
