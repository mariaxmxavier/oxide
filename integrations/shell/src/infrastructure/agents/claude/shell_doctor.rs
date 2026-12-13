//! `oxide-shell doctor claude`: checks, and with `--fix` repairs, that Claude Code runs the
//! active Oxide Bash. Claude Code reads `CLAUDE_CODE_GIT_BASH_PATH`; when that names a missing
//! or removed release, Claude Code silently falls back to auto-detecting Git Bash.
//!
//! Checks: the active release has `bash.exe`, and the user `CLAUDE_CODE_GIT_BASH_PATH` names
//! it. The report mirrors the Codex doctor's shape (`ok`, `status`, `claude_shell`, `checks`,
//! `line`).

mod user_env;

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

pub use self::user_env::{FileVariable, UserEnvironmentVariable, VariableStore};
use crate::infrastructure::agents::codex::shell_doctor::{
    Check, Status, active_bash, lock::DoctorLock, same_path,
};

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
        if self.checks.iter().any(|c| c.status == Status::Drift) {
            Status::Drift
        } else if self.checks.iter().any(|c| c.status == Status::Fixed) {
            Status::Fixed
        } else {
            Status::Ok
        }
    }

    /// Process exit code: 1 when drift remains, else 0.
    #[must_use]
    pub fn exit_code(&self) -> i32 {
        i32::from(self.overall() == Status::Drift)
    }

    /// The one human line printed on stderr.
    #[must_use]
    pub fn human_line(&self) -> String {
        let shell = self.bash.as_ref().map_or_else(
            || "<no active release>".to_owned(),
            |p| p.display().to_string(),
        );
        let state = match self.overall() {
            Status::Ok => "ok".to_owned(),
            Status::Fixed => "fixed".to_owned(),
            Status::Drift => {
                let problems: Vec<String> = self
                    .checks
                    .iter()
                    .filter(|c| c.status == Status::Drift)
                    .map(|c| format!("{}: {}", c.id, c.detail))
                    .collect();
                format!("drift: {}", problems.join("; "))
            }
        };
        format!("oxide: claude shell -> {shell} via {VARIABLE} ({state})")
    }

    /// The JSON object printed on stdout.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let checks: Vec<Value> = self
            .checks
            .iter()
            .map(|c| json!({"id": c.id, "status": word(c.status), "detail": c.detail}))
            .collect();
        json!({
            "ok": self.overall() != Status::Drift,
            "status": word(self.overall()),
            "claude_shell": self.bash.as_ref().map(|p| p.display().to_string()),
            "checks": checks,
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
    let bash = active_bash(oxide_home);
    checks.push(match &bash {
        Some(path) => ok("active-bash", path.display().to_string()),
        None => drift(
            "active-bash",
            "no active Oxide release with bash.exe in install.json".into(),
        ),
    });
    checks.push(check_variable(bash.as_deref(), store, fix));
    drop(lock);
    Report { bash, checks }
}

fn check_variable(bash: Option<&Path>, store: &dyn VariableStore, fix: bool) -> Check {
    // Without an active Oxide bash there is nothing to point at, so the variable is left alone.
    let Some(bash) = bash else {
        return drift(ID, format!("skipped: no active Oxide bash for {VARIABLE}"));
    };
    let Some(value) = store.read() else {
        return drift(ID, format!("cannot read the user {VARIABLE}"));
    };
    let value = value.trim();
    let problem = if value.is_empty() {
        format!("{VARIABLE} is not set; Claude Code would auto-detect Git Bash")
    } else if same_path(Path::new(value), bash) {
        return ok(ID, bash.display().to_string());
    } else {
        format!(
            "{VARIABLE} is {value}, not the active Oxide bash {}",
            bash.display()
        )
    };
    if !fix {
        return drift(ID, problem);
    }
    if store.write(&bash.display().to_string()) {
        fixed(ID, format!("set {VARIABLE} to {}", bash.display()))
    } else {
        drift(ID, format!("{problem}; write failed"))
    }
}

const fn word(status: Status) -> &'static str {
    match status {
        Status::Ok => "ok",
        Status::Fixed => "fixed",
        Status::Drift => "drift",
    }
}

fn ok(id: &'static str, detail: String) -> Check {
    Check {
        id,
        status: Status::Ok,
        detail,
    }
}

fn fixed(id: &'static str, detail: String) -> Check {
    Check {
        id,
        status: Status::Fixed,
        detail,
    }
}

fn drift(id: &'static str, detail: String) -> Check {
    Check {
        id,
        status: Status::Drift,
        detail,
    }
}
