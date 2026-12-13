//! Check results and the report shape shared by the Claude and Codex shell doctors.

use serde_json::{Value, json};

/// Outcome of one check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The check passes.
    Ok,
    /// The check failed and `--fix` repaired it.
    Fixed,
    /// The check fails.
    Drift,
}

impl Status {
    /// The word used for this status in JSON output and the human line.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Fixed => "fixed",
            Self::Drift => "drift",
        }
    }
}

/// One named check and its result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    /// Stable identifier, used in JSON output and drift reports.
    pub id: &'static str,
    /// Result of the check.
    pub status: Status,
    /// Human-readable detail.
    pub detail: String,
}

/// Overall status: drift if any check drifted, else fixed if any was fixed, else ok.
#[must_use]
pub fn overall(checks: &[Check]) -> Status {
    if checks.iter().any(|c| c.status == Status::Drift) {
        Status::Drift
    } else if checks.iter().any(|c| c.status == Status::Fixed) {
        Status::Fixed
    } else {
        Status::Ok
    }
}

/// Process exit code: 1 when drift remains, else 0.
#[must_use]
pub fn exit_code(checks: &[Check]) -> i32 {
    i32::from(overall(checks) == Status::Drift)
}

/// The state part of the human line: `ok`, `fixed`, or `drift: <id>: <detail>; ...`.
#[must_use]
pub fn state(checks: &[Check]) -> String {
    match overall(checks) {
        Status::Ok => "ok".to_owned(),
        Status::Fixed => "fixed".to_owned(),
        Status::Drift => {
            let problems: Vec<String> = checks
                .iter()
                .filter(|c| c.status == Status::Drift)
                .map(|c| format!("{}: {}", c.id, c.detail))
                .collect();
            format!("drift: {}", problems.join("; "))
        }
    }
}

/// The `checks` array of the JSON report.
#[must_use]
pub fn checks_json(checks: &[Check]) -> Value {
    let items: Vec<Value> = checks
        .iter()
        .map(|c| json!({"id": c.id, "status": c.status.word(), "detail": c.detail}))
        .collect();
    Value::Array(items)
}

/// A passing check.
#[must_use]
pub fn ok(id: &'static str, detail: String) -> Check {
    Check {
        id,
        status: Status::Ok,
        detail,
    }
}

/// A check that failed and was repaired.
#[must_use]
pub fn fixed(id: &'static str, detail: String) -> Check {
    Check {
        id,
        status: Status::Fixed,
        detail,
    }
}

/// A check that fails.
#[must_use]
pub fn drift(id: &'static str, detail: String) -> Check {
    Check {
        id,
        status: Status::Drift,
        detail,
    }
}
