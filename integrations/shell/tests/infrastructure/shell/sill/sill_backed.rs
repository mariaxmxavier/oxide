//! Sill-backed end-to-end checks of `oxide-shell` (spec 3.4 and 6).
//!
//! These tests need a real Sill `bash.exe` and are `#[ignore]`d so that a
//! plain `cargo test` reports them as ignored, never as passed. Run them with
//!
//! ```text
//! OXIDE_SILL_BASH=<abs path to bash.exe> cargo test --locked --test sill -- --ignored
//! ```
//!
//! When run with `--ignored` but without `OXIDE_SILL_BASH`, they fail with a
//! message instead of silently passing. Every run is sandboxed under
//! `CARGO_TARGET_TMPDIR` with the profile variables redirected.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

const GATE: &str = "requires OXIDE_SILL_BASH (absolute path to a Sill bash.exe)";

/// The Sill shell under test, from `OXIDE_SILL_BASH`.
fn sill_bash() -> PathBuf {
    let value = std::env::var_os("OXIDE_SILL_BASH").unwrap_or_default();
    assert!(!value.is_empty(), "{GATE}");
    let path = PathBuf::from(value);
    assert!(
        path.is_file(),
        "OXIDE_SILL_BASH is not a file: {}",
        path.display()
    );
    path
}

struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    fn new(name: &str) -> Self {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("sill")
            .join(name);
        if root.exists() {
            fs::remove_dir_all(&root).unwrap_or_else(|error| unreachable!("{error}"));
        }
        for directory in ["home", "localappdata", "tmp", "logs"] {
            fs::create_dir_all(root.join(directory))
                .unwrap_or_else(|error| unreachable!("{error}"));
        }
        Self { root }
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.root.join(relative)
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_oxide-shell"));
        command
            .env("USERPROFILE", self.path("home"))
            .env("HOME", self.path("home"))
            .env("LOCALAPPDATA", self.path("localappdata"))
            .env("TEMP", self.path("tmp"))
            .env("TMP", self.path("tmp"))
            .env_remove("CODEX_HOME")
            .env_remove("SILL_TRACE");
        command
    }

    fn run(&self, mut command: Command, args: &[&str]) -> (Option<i32>, Value) {
        let output = command
            .args(args)
            .arg("--log-dir")
            .arg(self.path("logs"))
            .output()
            .unwrap_or_else(|error| unreachable!("{error}"));
        let stdout = String::from_utf8_lossy(&output.stdout);
        let json = serde_json::from_str(stdout.trim()).unwrap_or_else(|error| {
            unreachable!(
                "{error}: {stdout}\nstderr: {}",
                String::from_utf8_lossy(&output.stderr)
            )
        });
        (output.status.code(), json)
    }

    fn log_records(&self, stream: &str) -> Vec<Value> {
        fs::read_to_string(self.path("logs").join("oxide").join(stream))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap_or_else(|error| unreachable!("{error}")))
            .collect()
    }
}

fn check_status<'a>(json: &'a Value, name: &str) -> &'a str {
    json["checks"]
        .as_array()
        .and_then(|checks| checks.iter().find(|check| check["name"] == name))
        .and_then(|check| check["status"].as_str())
        .unwrap_or("absent")
}

#[test]
#[ignore = "requires OXIDE_SILL_BASH (absolute path to a Sill bash.exe)"]
fn verify_passes_every_check_including_trace() {
    let shell = sill_bash();
    let sandbox = Sandbox::new("verify-trace");
    let trace = sandbox.path("logs").join("invocations.jsonl");
    let mut command = sandbox.command();
    command.env("SILL_TRACE", &trace);
    let (code, json) = sandbox.run(
        command,
        &["verify", "--shell", &shell.display().to_string()],
    );
    assert_eq!(code, Some(0), "{json:#}");
    assert_eq!(json["summary"]["failed"], 0, "{json:#}");
    assert_eq!(json["summary"]["skipped"], 0, "{json:#}");
    assert_eq!(check_status(&json, "trace-start-exit"), "passed");
    assert_eq!(check_status(&json, "argv-c-l-snapshot-shape"), "passed");
    let trace_text = fs::read_to_string(&trace).unwrap_or_default();
    assert!(trace_text.contains("\"event\":\"start\""));
    assert!(trace_text.contains("\"event\":\"exit\""));
    let records = sandbox.log_records("runtime.jsonl");
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["outcome"], "ok");
}

#[test]
#[ignore = "requires OXIDE_SILL_BASH (absolute path to a Sill bash.exe)"]
fn verify_without_trace_reports_the_trace_check_as_skipped() {
    let shell = sill_bash();
    let sandbox = Sandbox::new("verify-no-trace");
    let (code, json) = sandbox.run(
        sandbox.command(),
        &["verify", "--shell", &shell.display().to_string()],
    );
    assert_eq!(code, Some(0), "{json:#}");
    assert_eq!(check_status(&json, "trace-start-exit"), "skipped");
    assert_eq!(json["summary"]["skipped"], 1);
}

/// Copies the Sill shell to `<LOCALAPPDATA>/Oxide/sill/0.6.4/<relative>/bash.exe`,
/// runs `discover`, and checks it reports that exact path.
fn assert_discover_finds(sandbox: &Sandbox, relative: &[&str]) {
    let shell = sill_bash();
    let mut install = sandbox
        .path("localappdata")
        .join("Oxide")
        .join("sill")
        .join("0.6.4");
    for part in relative {
        install = install.join(part);
    }
    fs::create_dir_all(&install).unwrap_or_else(|error| unreachable!("{error}"));
    fs::copy(&shell, install.join("bash.exe")).unwrap_or_else(|error| unreachable!("{error}"));
    let (code, json) = sandbox.run(sandbox.command(), &["discover"]);
    assert_eq!(code, Some(0), "{json:#}");
    assert_eq!(
        json["shell"],
        install.join("bash.exe").display().to_string()
    );
    assert!(
        json["version"]
            .as_str()
            .unwrap_or_default()
            .starts_with("sill 0.6.4"),
        "{json:#}"
    );
    assert_eq!(json["source"], "installed");
    assert_eq!(sandbox.log_records("installation.jsonl").len(), 1);
}

#[test]
#[ignore = "requires OXIDE_SILL_BASH (absolute path to a Sill bash.exe)"]
fn discover_finds_the_installer_layout() {
    // Install-Oxide.ps1: <version>\<shell_dir>\bash.exe with shell_dir = "sill".
    let sandbox = Sandbox::new("discover");
    assert_discover_finds(&sandbox, &["sill"]);
}

#[test]
#[ignore = "requires OXIDE_SILL_BASH (absolute path to a Sill bash.exe)"]
fn discover_falls_back_to_bash_in_the_version_directory() {
    let sandbox = Sandbox::new("discover-flat");
    assert_discover_finds(&sandbox, &[]);
}

#[test]
#[ignore = "requires OXIDE_SILL_BASH (absolute path to a Sill bash.exe)"]
fn configure_claude_dry_run_returns_the_environment_value() {
    let shell = sill_bash();
    let sandbox = Sandbox::new("claude");
    let shell_text = shell.display().to_string();
    let (code, json) = sandbox.run(
        sandbox.command(),
        &["configure", "claude", "--shell", &shell_text, "--dry-run"],
    );
    assert_eq!(code, Some(0), "{json:#}");
    assert_eq!(json["env"]["CLAUDE_CODE_GIT_BASH_PATH"], shell_text);
    assert_eq!(json["applied"], false);
    assert!(!sandbox.path("home").join(".claude").exists());
}

#[test]
#[ignore = "requires OXIDE_SILL_BASH (absolute path to a Sill bash.exe)"]
fn configure_codex_dry_run_against_sill_writes_nothing() {
    let shell = sill_bash();
    let sandbox = Sandbox::new("codex");
    let codex_home = sandbox.path("codex");
    let (code, json) = sandbox.run(
        sandbox.command(),
        &[
            "configure",
            "codex",
            "--shell",
            &shell.display().to_string(),
            "--codex-home",
            &codex_home.display().to_string(),
            "--dry-run",
        ],
    );
    assert_eq!(code, Some(0), "{json:#}");
    assert_eq!(json["changed"], true);
    assert_eq!(json["applied"], false);
    assert!(!codex_home.exists());
}
