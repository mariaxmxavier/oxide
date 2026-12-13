//! `oxide-shell doctor codex [--fix] [--codex-home <dir>] [--no-log]`.
//!
//! Prints one JSON object on stdout and one human line on stderr. Exit 0 when everything is
//! ok or was fixed, 1 when drift remains, 2 for a usage error.

use std::env;
use std::path::PathBuf;

use crate::infrastructure::agents::codex::shell_doctor::{self, Paths};
use crate::infrastructure::doctor::environment::UserEnvironmentVariable;
use crate::infrastructure::platform::windows::environment::home_dir;

/// Usage line printed after a usage error.
pub const DOCTOR_USAGE: &str =
    "usage: oxide-shell doctor codex [--fix] [--codex-home <dir>] [--no-log]";

/// Runs the doctor for the arguments after `doctor`.
#[must_use]
pub fn run(args: &[String]) -> i32 {
    let options = match parse(args) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("oxide-shell: {message}\n{DOCTOR_USAGE}");
            return 2;
        }
    };
    let paths = Paths {
        oxide_home: home_dir().join(".oxide"),
        codex_home: options.codex_home.unwrap_or_else(default_codex_home),
        profile_codex: home_dir().join(".codex"),
    };
    let path_store = UserEnvironmentVariable { name: "Path" };
    let codex_home_store = UserEnvironmentVariable { name: "CODEX_HOME" };
    let report = shell_doctor::run(&paths, options.fix, &path_store, &codex_home_store);
    println!("{}", report.to_json());
    eprintln!("{}", report.human_line());
    report.exit_code()
}

/// Parsed doctor options.
#[derive(Debug, Default, PartialEq, Eq)]
struct Options {
    fix: bool,
    codex_home: Option<PathBuf>,
}

fn parse(args: &[String]) -> Result<Options, String> {
    let [target, rest @ ..] = args else {
        return Err("doctor requires a target: codex".into());
    };
    if target != "codex" {
        return Err(format!("unknown doctor target '{target}'"));
    }
    let mut options = Options::default();
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        match word.as_str() {
            "--fix" => options.fix = true,
            // The doctor writes no JSONL log records, so --no-log is accepted and has no effect.
            "--no-log" => {}
            "--codex-home" => {
                let dir = words
                    .next()
                    .ok_or_else(|| "--codex-home needs a directory".to_owned())?;
                options.codex_home = Some(PathBuf::from(dir));
            }
            other => return Err(format!("unknown argument '{other}'")),
        }
    }
    Ok(options)
}

fn default_codex_home() -> PathBuf {
    env::var_os("CODEX_HOME")
        .filter(|value| !value.is_empty())
        .map_or_else(|| home_dir().join(".codex"), PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn parses_fix_and_codex_home_forms() -> Result<(), String> {
        let options = parse(&words(&[
            "codex",
            "--fix",
            "--codex-home",
            "C:\\c",
            "--no-log",
        ]))?;
        assert_eq!(
            options,
            Options {
                fix: true,
                codex_home: Some(PathBuf::from("C:\\c")),
            }
        );
        Ok(())
    }

    #[test]
    fn rejects_unknown_targets_and_flags() {
        assert!(parse(&words(&["claude"])).is_err());
        assert!(parse(&words(&["codex", "--bogus"])).is_err());
        assert!(parse(&words(&["codex", "--codex-home"])).is_err());
        assert!(parse(&words(&[])).is_err());
    }
}
