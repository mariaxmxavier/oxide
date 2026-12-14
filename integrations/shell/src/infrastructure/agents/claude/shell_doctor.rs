//! `oxide-shell doctor claude`: checks, and with `--fix` repairs, that Claude Code runs the
//! Oxide shell. Claude Code reads `CLAUDE_CODE_GIT_BASH_PATH`; when that is unset or names a missing
//! file, Claude Code silently auto-detects a different shell instead, so an unset variable or
//! one naming a file that does not exist is drift (exit 1, with the reason on stderr).
//!
//! Checks: an Oxide shell exists (the stable `oxide/bash.exe`, else the active release's), and
//! the user `CLAUDE_CODE_GIT_BASH_PATH` names it; `--fix` sets it to that path. The report mirrors
//! the Codex doctor's shape (`ok`, `status`, `claude_shell`, `checks`,
//! `line`).

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::infrastructure::agents::codex::shell_doctor::{
    active_bash, lock::DoctorLock, same_path,
};
use crate::infrastructure::doctor::environment::VariableStore;
use crate::infrastructure::doctor::report::{self, Check, Status, drift, fixed, ok};

/// Claude Code environment variable that selects the bash it runs.
pub const VARIABLE: &str = "CLAUDE_CODE_GIT_BASH_PATH";
/// Identifier of the variable check in the report.
const ID: &str = "claude-git-bash-path";

/// Full result of one Claude doctor run.
#[derive(Debug, Clone)]
pub struct Report {
    /// Active Oxide `bash.exe`, when `install.json` names an active release that has one.
    pub bash: Option<PathBuf>,
    /// Every check, in the order they ran.
    pub checks: Vec<Check>,
}

impl Report {
    /// Overall status: drift if any check drifted, else fixed if any was fixed, else ok.
    #[must_use]
    pub fn overall(&self) -> Status {
        report::overall(&self.checks)
    }

    /// Process exit code: 1 when drift remains, else 0.
    #[must_use]
    pub fn exit_code(&self) -> i32 {
        report::exit_code(&self.checks)
    }

    /// The one human line printed on stderr.
    #[must_use]
    pub fn human_line(&self) -> String {
        let shell = self.bash.as_ref().map_or_else(
            || "<no active release>".to_owned(),
            |p| p.display().to_string(),
        );
        format!(
            "oxide: claude shell -> {shell} via {VARIABLE} ({})",
            report::state(&self.checks)
        )
    }

    /// The JSON object printed on stdout.
    #[must_use]
    pub fn to_json(&self) -> Value {
        json!({
            "ok": self.overall() != Status::Drift,
            "status": self.overall().word(),
            "claude_shell": self.bash.as_ref().map(|p| p.display().to_string()),
            "checks": report::checks_json(&self.checks),
            "line": self.human_line(),
        })
    }
}

/// Runs the checks against `oxide_home`. With `fix`, repairs the variable through `store`.
#[must_use]
pub fn run(oxide_home: &Path, fix: bool, store: &dyn VariableStore) -> Report {
    // Writes to the user environment share the Codex doctor's lock, so the two never race.
    let mut checks = Vec::new();
    let lock = if fix {
        match DoctorLock::acquire(oxide_home) {
            Ok(guard) => Some(guard),
            Err(error) => {
                checks.push(drift("doctor-lock", format!("not fixing: {error}")));
                None
            }
        }
    } else {
        None
    };
    let fix = fix && lock.is_some();
    let bash = target_shell(oxide_home);
    checks.push(match &bash {
        Some(path) => ok("active-shell", path.display().to_string()),
        None => drift(
            "active-shell",
            "no Oxide shell: neither the stable oxide\\bash.exe nor an active release with bash.exe in install.json exists"
                .into(),
        ),
    });
    checks.push(check_variable(bash.as_deref(), store, fix));
    drop(lock);
    Report { bash, checks }
}

/// The shell Claude Code must run: the stable `<oxide_home>/oxide/bash.exe` that survives
/// reinstalls, else the active release's `bash.exe`.
fn target_shell(oxide_home: &Path) -> Option<PathBuf> {
    let stable = oxide_home.join("oxide").join("bash.exe");
    if stable.is_file() {
        Some(stable)
    } else {
        active_bash(oxide_home)
    }
}

fn check_variable(shell: Option<&Path>, store: &dyn VariableStore, fix: bool) -> Check {
    let Some(value) = store.read() else {
        return drift(ID, format!("cannot read the user {VARIABLE}"));
    };
    let value = value.trim();
    let problem = if value.is_empty() {
        format!("{VARIABLE} is not set; Claude Code would auto-detect a different shell")
    } else if shell.is_some_and(|shell| same_path(Path::new(value), shell)) {
        return ok(ID, value.to_owned());
    } else if !Path::new(value).is_file() {
        format!("{VARIABLE} names {value}, which does not exist")
    } else if let Some(shell) = shell {
        format!(
            "{VARIABLE} is {value}, not the Oxide shell {}",
            shell.display()
        )
    } else {
        format!("{VARIABLE} is {value}, which is not an Oxide shell")
    };
    // Without an Oxide shell there is nothing to point at, so the variable is left alone.
    let Some(shell) = shell else {
        return drift(ID, format!("{problem}; no Oxide shell to point it at"));
    };
    if !fix {
        return drift(ID, problem);
    }
    if store.write(&shell.display().to_string()) {
        fixed(ID, format!("set {VARIABLE} to {}", shell.display()))
    } else {
        drift(ID, format!("{problem}; write failed"))
    }
}
