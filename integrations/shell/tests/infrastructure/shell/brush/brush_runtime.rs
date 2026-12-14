//! Brush-backed end-to-end checks of `oxide-shell` (spec 3.4 and 6).
//!
//! These tests need a real Brush `bash.exe` and are `#[ignore]`d so that a
//! plain `cargo test` reports them as ignored, never as passed. Run them with
//!
//! ```text
//! OXIDE_BRUSH_BASH=<abs path to bash.exe> cargo test --locked --test brush -- --ignored
//! ```
//!
//! When run with `--ignored` but without `OXIDE_BRUSH_BASH`, they fail with a
//! message instead of silently passing. Every run is sandboxed under
//! `CARGO_TARGET_TMPDIR` with the profile variables redirected.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

#[path = "../../../support/agent_cli.rs"]
mod agent_cli;

const GATE: &str = "requires OXIDE_BRUSH_BASH (absolute path to a Brush bash.exe)";

/// The Brush shell under test, from `OXIDE_BRUSH_BASH`.
fn brush_bash() -> PathBuf {
    let value = std::env::var_os("OXIDE_BRUSH_BASH").unwrap_or_default();
    assert!(!value.is_empty(), "{GATE}");
    let path = PathBuf::from(value);
    assert!(
        path.is_file(),
        "OXIDE_BRUSH_BASH is not a file: {}",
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
            .join("brush")
            .join(name);
        if root.exists() {
            fs::remove_dir_all(&root).unwrap_or_else(|error| unreachable!("{error}"));
        }
        for directory in ["bin", "home", "localappdata", "tmp", "logs"] {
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
            .env_remove("OXIDE_TRACE_PATH");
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
#[ignore = "requires OXIDE_BRUSH_BASH (absolute path to a Brush bash.exe)"]
fn verify_passes_every_check_including_trace() {
    let shell = brush_bash();
    let sandbox = Sandbox::new("verify-trace");
    let trace = sandbox.path("logs").join("invocations.jsonl");
    let mut command = sandbox.command();
    command.env("OXIDE_TRACE_PATH", &trace);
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
#[ignore = "requires OXIDE_BRUSH_BASH (absolute path to a Brush bash.exe)"]
fn verify_without_trace_reports_the_trace_check_as_skipped() {
    let shell = brush_bash();
    let sandbox = Sandbox::new("verify-no-trace");
    let (code, json) = sandbox.run(
        sandbox.command(),
        &["verify", "--shell", &shell.display().to_string()],
    );
    assert_eq!(code, Some(0), "{json:#}");
    assert_eq!(check_status(&json, "trace-start-exit"), "skipped");
    assert_eq!(json["summary"]["skipped"], 1);
}

/// Copies the Oxide shell executable to its install path and verifies discovery.
fn assert_discover_finds(sandbox: &Sandbox) {
    let shell = brush_bash();
    let install = sandbox.path("home").join(".oxide").join("bin");
    fs::create_dir_all(&install).unwrap_or_else(|error| unreachable!("{error}"));
    fs::copy(&shell, install.join("bash.exe")).unwrap_or_else(|error| unreachable!("{error}"));
    let engine = shell.with_file_name("oxide-brush-engine.exe");
    fs::copy(engine, install.join("oxide-brush-engine.exe"))
        .unwrap_or_else(|error| unreachable!("{error}"));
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
            .starts_with("brush 0.5.0"),
        "{json:#}"
    );
    assert_eq!(json["source"], "installed");
    assert_eq!(sandbox.log_records("installation.jsonl").len(), 1);
}
#[test]
#[ignore = "requires OXIDE_BRUSH_BASH (absolute path to a Brush bash.exe)"]
fn discover_finds_the_oxide_install_layout() {
    // Oxide discovers the runtime from the user's .oxide/bin directory.
    let sandbox = Sandbox::new("discover");
    assert_discover_finds(&sandbox);
}

#[test]
#[ignore = "requires OXIDE_BRUSH_BASH (absolute path to a Brush bash.exe)"]
fn discover_uses_oxide_install_layout() {
    let sandbox = Sandbox::new("discover-flat");
    assert_discover_finds(&sandbox);
}

#[test]
#[ignore = "requires OXIDE_BRUSH_BASH (absolute path to a Brush bash.exe)"]
fn configure_claude_dry_run_returns_the_environment_value() {
    let shell = brush_bash();
    let sandbox = Sandbox::new("claude");
    agent_cli::stub_agent(&sandbox.path("bin"), "claude", "2.1.346 (Claude Code)", 0);
    let mut command = sandbox.command();
    command.env("PATH", sandbox.path("bin"));
    let shell_text = shell.display().to_string();
    let (code, json) = sandbox.run(
        command,
        &["configure", "claude", "--shell", &shell_text, "--dry-run"],
    );
    assert_eq!(code, Some(0), "{json:#}");
    assert_eq!(json["status"], "configured");
    assert_eq!(json["env"]["CLAUDE_CODE_GIT_BASH_PATH"], shell_text);
    assert_eq!(json["applied"], false);
    assert!(!sandbox.path("home").join(".claude").exists());
}

#[test]
#[ignore = "requires OXIDE_BRUSH_BASH (absolute path to a Brush bash.exe)"]
fn configure_codex_dry_run_against_brush_writes_nothing() {
    let shell = brush_bash();
    let sandbox = Sandbox::new("codex");
    agent_cli::stub_agent(
        &sandbox.path("bin"),
        "codex",
        "windows.shell_path does not name an existing file",
        1,
    );
    let mut command = sandbox.command();
    command.env("PATH", sandbox.path("bin"));
    let codex_home = sandbox.path("codex");
    let (code, json) = sandbox.run(
        command,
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
    assert_eq!(json["status"], "configured");
    assert_eq!(json["changed"], true);
    assert_eq!(json["applied"], false);
    assert!(!codex_home.exists());
}
