//! `oxide-shell doctor claude [--fix] [--no-log]`.
//!
//! Prints one JSON object on stdout and one human line on stderr. Exit 0 when everything is
//! ok or was fixed, 1 when drift remains, 2 for a usage error.
//!
//! Test-only seam: when `OXIDE_DOCTOR_USER_ENV_FILE` is set, a file replaces the user
//! environment, so tests never write the real one. Production runs must leave it unset; the
//! seam is documented in `integrations/shell/README.md`.

use std::env;
use std::path::PathBuf;

use crate::infrastructure::agents::claude::shell_doctor::{self, VARIABLE};
use crate::infrastructure::doctor::environment::{
    FileVariable, UserEnvironmentVariable, VariableStore,
};
use crate::infrastructure::platform::windows::environment::home_dir;

/// Usage line printed after a usage error.
pub const DOCTOR_USAGE: &str = "usage: oxide-shell doctor claude [--fix] [--no-log]";

/// Test seam: a file that stands in for the user `CLAUDE_CODE_GIT_BASH_PATH`.
const STORE_OVERRIDE: &str = "OXIDE_DOCTOR_USER_ENV_FILE";

/// Runs the doctor for the arguments after `doctor claude`.
#[must_use]
pub fn run(args: &[String]) -> i32 {
    let fix = match parse(args) {
        Ok(fix) => fix,
        Err(message) => {
            eprintln!("oxide-shell: {message}\n{DOCTOR_USAGE}");
            return 2;
        }
    };
    let store: Box<dyn VariableStore> = match env::var_os(STORE_OVERRIDE) {
        Some(path) => Box::new(FileVariable {
            path: PathBuf::from(path),
        }),
        None => Box::new(UserEnvironmentVariable { name: VARIABLE }),
    };
    let report = shell_doctor::run(&home_dir().join(".oxide"), fix, store.as_ref());
    println!("{}", report.to_json());
    eprintln!("{}", report.human_line());
    report.exit_code()
}

fn parse(args: &[String]) -> Result<bool, String> {
    let mut fix = false;
    for word in args {
        match word.as_str() {
            "--fix" => fix = true,
            // The doctor writes no JSONL log records, so --no-log is accepted and has no effect.
            "--no-log" => {}
            other => return Err(format!("unknown argument '{other}'")),
        }
    }
    Ok(fix)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn parses_fix_and_accepts_no_log() {
        assert_eq!(parse(&words(&[])), Ok(false));
        assert_eq!(parse(&words(&["--fix", "--no-log"])), Ok(true));
    }

    #[test]
    fn rejects_unknown_arguments() {
        assert!(parse(&words(&["--bogus"])).is_err());
        assert!(parse(&words(&["codex"])).is_err());
    }
}
