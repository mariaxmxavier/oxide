//! End-to-end tests of the `oxide-shell` command-line contract (spec 3.3)
//! that need no real Sill shell.
//!
//! Every run gets a fresh sandbox under `CARGO_TARGET_TMPDIR` and points
//! `USERPROFILE`, `HOME`, `LOCALAPPDATA`, `TEMP` and `TMP` into it, with
//! `CODEX_HOME` and `SILL_TRACE` removed, so no test can reach the real
//! `~/.codex`, `~/.claude` or `~/.oxide`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// Result of one `oxide-shell` run.
struct Run {
    code: Option<i32>,
    json: Value,
    stderr: String,
}

/// Isolated directory tree for one test.
struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    fn new(name: &str) -> Self {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("cli")
            .join(name);
        if root.exists() {
            fs::remove_dir_all(&root).unwrap_or_else(|error| unreachable!("{error}"));
        }
        for directory in ["home", "localappdata", "tmp"] {
            fs::create_dir_all(root.join(directory))
                .unwrap_or_else(|error| unreachable!("{error}"));
        }
        Self { root }
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.root.join(relative)
    }

    /// Creates an empty file named `bash.exe`; enough for commands that only
    /// validate the path and never execute it.
    fn stub_shell(&self) -> PathBuf {
        let shell = self.path("stub").join("bash.exe");
        fs::create_dir_all(self.path("stub")).unwrap_or_else(|error| unreachable!("{error}"));
        fs::write(&shell, b"").unwrap_or_else(|error| unreachable!("{error}"));
        shell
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

    fn run(&self, args: &[&str]) -> Run {
        run_command(self.command(), args)
    }
}

fn run_command(mut command: Command, args: &[&str]) -> Run {
    let output = command
        .args(args)
        .output()
        .unwrap_or_else(|error| unreachable!("cannot start oxide-shell: {error}"));
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let json = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|error| unreachable!("stdout is not one JSON object ({error}): {stdout}"));
    Run {
        code: output.status.code(),
        json,
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn log_records(log_dir: &Path, stream: &str) -> Vec<Value> {
    let text = fs::read_to_string(log_dir.join("oxide").join(stream)).unwrap_or_default();
    text.lines()
        .map(|line| {
            serde_json::from_str(line).unwrap_or_else(|error| unreachable!("{error}: {line}"))
        })
        .collect()
}

fn text(path: &Path) -> String {
    path.display().to_string()
}

/// Version pinned in `dependencies/sill/dependency.toml` (`[release] version`).
fn pinned_sill_version() -> String {
    pinned_sill_release("version")
}

/// A `[release]` value from `dependencies/sill/dependency.toml`.
fn pinned_sill_release(key: &str) -> String {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("dependencies")
        .join("sill")
        .join("dependency.toml");
    let content = fs::read_to_string(&manifest).unwrap_or_else(|error| unreachable!("{error}"));
    let document: toml_edit::DocumentMut = content
        .parse()
        .unwrap_or_else(|error| unreachable!("{error}"));
    document["release"][key]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn help_prints_usage_and_exits_zero() {
    let sandbox = Sandbox::new("help");
    let output = sandbox
        .command()
        .arg("--help")
        .output()
        .unwrap_or_else(|error| unreachable!("{error}"));
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("oxide-shell configure codex"), "{stdout}");
}

#[test]
fn usage_errors_exit_two_with_one_json_object() {
    let sandbox = Sandbox::new("usage");
    for args in [
        &[][..],
        &["install"][..],
        &["verify"][..],
        &["configure", "gemini"][..],
        &["discover", "--shell", "x"][..],
        &["verify", "--shell", "a", "--shell", "b"][..],
    ] {
        let run = sandbox.run(args);
        assert_eq!(run.code, Some(2), "{args:?}");
        assert_eq!(run.json["error"], "usage", "{args:?}");
        assert!(run.stderr.contains("usage:"), "{args:?}: {}", run.stderr);
    }
    assert!(
        !sandbox.path("home").join(".oxide").exists(),
        "usage errors must not write logs"
    );
}

#[test]
fn discover_without_install_fails_and_names_the_pinned_version() {
    let sandbox = Sandbox::new("discover-missing");
    let logs = sandbox.path("logs");
    let run = sandbox.run(&["discover", "--log-dir", &text(&logs)]);
    let version = pinned_sill_version();
    assert_eq!(version, "0.6.4");
    assert_eq!(run.code, Some(1));
    assert_eq!(run.json["ok"], false);
    let error = run.json["error"].as_str().unwrap_or_default();
    assert!(
        error.contains(&format!("Sill {version} bash.exe not found")),
        "{error}"
    );
    let version_dir = sandbox
        .path("localappdata")
        .join("Oxide")
        .join("sill")
        .join(&version);
    // Installer layout first (`<version>/<shell_dir>/bash.exe`), then `<version>/bash.exe`.
    let installer_location = version_dir
        .join(pinned_sill_release("shell_dir"))
        .join("bash.exe");
    assert!(error.contains(&text(&installer_location)), "{error}");
    assert!(
        error.contains(&text(&version_dir.join("bash.exe"))),
        "{error}"
    );
    let records = log_records(&logs, "installation.jsonl");
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["component"], "oxide-shell");
    assert_eq!(records[0]["command"], "discover");
    assert_eq!(records[0]["outcome"], "failed");
    assert!(records[0]["ts"].as_str().unwrap_or_default().ends_with('Z'));
}

#[test]
fn discover_finds_bash_in_the_installer_shell_dir_layout() {
    // Install-Oxide.ps1 puts the fork bash.exe in <version>\<shell_dir>\bash.exe.
    let sandbox = Sandbox::new("discover-installer-layout");
    let shell_dir = pinned_sill_release("shell_dir");
    assert_eq!(
        shell_dir, "sill",
        "keep PINNED_SILL_SHELL_DIR in main.rs in sync"
    );
    let installed = sandbox
        .path("localappdata")
        .join("Oxide")
        .join("sill")
        .join(pinned_sill_version())
        .join(&shell_dir)
        .join("bash.exe");
    fs::create_dir_all(installed.parent().unwrap_or_else(|| unreachable!()))
        .unwrap_or_else(|error| unreachable!("{error}"));
    // An empty file is found but cannot run, so discovery reaches the --version probe.
    fs::write(&installed, b"").unwrap_or_else(|error| unreachable!("{error}"));
    let logs = sandbox.path("logs");
    let run = sandbox.run(&["discover", "--log-dir", &text(&logs)]);
    assert_eq!(run.code, Some(1));
    let error = run.json["error"].as_str().unwrap_or_default();
    assert!(!error.contains("bash.exe not found"), "{error}");
    let records = log_records(&logs, "installation.jsonl");
    assert_eq!(records.len(), 1);
    assert_eq!(
        records[0]["outcome"], "error",
        "probe failure, not NotInstalled"
    );
}

#[test]
fn default_log_dir_is_oxide_logs_under_the_user_profile() {
    let sandbox = Sandbox::new("default-log-dir");
    let run = sandbox.run(&["discover"]);
    assert_eq!(run.code, Some(1));
    let logs = sandbox.path("home").join(".oxide").join("logs");
    assert_eq!(log_records(&logs, "installation.jsonl").len(), 1);
}

#[test]
fn rotates_oversized_log_before_appending_new_record() {
    let sandbox = Sandbox::new("log-rotation");
    let logs = sandbox.path("logs");
    let directory = logs.join("oxide");
    fs::create_dir_all(&directory).unwrap_or_else(|error| unreachable!("{error}"));
    let active = directory.join("installation.jsonl");
    let old = vec![b'x'; 5 * 1024 * 1024];
    fs::write(&active, &old).unwrap_or_else(|error| unreachable!("{error}"));

    let run = sandbox.run(&["discover", "--log-dir", &text(&logs)]);

    assert_eq!(run.code, Some(1));
    assert_eq!(
        fs::read(active.with_extension("jsonl.1")).unwrap_or_default(),
        old
    );
    let records = log_records(&logs, "installation.jsonl");
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["command"], "discover");
}

#[test]
fn rotation_failure_still_appends_to_writable_active_log() {
    let sandbox = Sandbox::new("log-rotation-failure");
    let logs = sandbox.path("logs");
    let directory = logs.join("oxide");
    fs::create_dir_all(&directory).unwrap_or_else(|error| unreachable!("{error}"));
    let active = directory.join("installation.jsonl");
    fs::write(&active, vec![b'x'; 5 * 1024 * 1024]).unwrap_or_else(|error| unreachable!("{error}"));
    fs::write(directory.join("installation.jsonl.2"), b"older")
        .unwrap_or_else(|error| unreachable!("{error}"));
    fs::create_dir(directory.join("installation.jsonl.3"))
        .unwrap_or_else(|error| unreachable!("{error}"));

    let run = sandbox.run(&["discover", "--log-dir", &text(&logs)]);

    assert_eq!(run.code, Some(1));
    assert!(run.stderr.contains("cannot write log"), "{}", run.stderr);
    let contents = fs::read_to_string(active).unwrap_or_default();
    assert!(contents.ends_with('\n'));
    assert!(contents.contains("\"command\":\"discover\""));
}

#[test]
fn codex_home_defaults_to_codex_home_variable_then_profile() {
    let sandbox = Sandbox::new("codex-home-default");
    let shell = sandbox.stub_shell();
    let logs = sandbox.path("logs");
    let args = [
        "configure",
        "codex",
        "--shell",
        &text(&shell),
        "--dry-run",
        "--log-dir",
        &text(&logs),
    ];
    let from_profile = sandbox.run(&args);
    assert_eq!(from_profile.code, Some(0), "{}", from_profile.stderr);
    assert_eq!(
        from_profile.json["target"],
        text(&sandbox.path("home").join(".codex").join("config.toml"))
    );
    let mut command = sandbox.command();
    command.env("CODEX_HOME", sandbox.path("codex-env"));
    let from_variable = run_command(command, &args);
    assert_eq!(
        from_variable.json["target"],
        text(&sandbox.path("codex-env").join("config.toml"))
    );
    assert!(!sandbox.path("home").join(".codex").exists());
    assert!(!sandbox.path("codex-env").exists());
}

#[test]
fn configure_claude_rejects_missing_relative_and_non_sill_shells() {
    let sandbox = Sandbox::new("claude-invalid");
    let logs = sandbox.path("logs");
    let missing = sandbox.path("absent").join("bash.exe");
    let stub = sandbox.stub_shell();
    let pwsh = sandbox.path("pwsh.exe");
    for shell in [
        text(&missing),
        "bin/bash.exe".to_owned(),
        text(&stub),
        text(&pwsh),
    ] {
        let run = sandbox.run(&[
            "configure",
            "claude",
            "--shell",
            &shell,
            "--dry-run",
            "--log-dir",
            &text(&logs),
        ]);
        assert_eq!(run.code, Some(1), "{shell}: {}", run.stderr);
        assert_eq!(run.json["ok"], false);
        assert_eq!(run.json["agent"], "claude");
        assert!(run.json.get("env").is_none(), "{shell}");
    }
    let records = log_records(&logs, "configuration.jsonl");
    assert_eq!(records.len(), 4);
    assert!(
        records
            .iter()
            .all(|record| record["command"] == "configure claude" && record["outcome"] != "ok")
    );
}

#[test]
fn verify_rejects_a_missing_shell_before_running_checks() {
    let sandbox = Sandbox::new("verify-missing");
    let logs = sandbox.path("logs");
    let shell = sandbox.path("absent").join("bash.exe");
    let run = sandbox.run(&[
        "verify",
        "--shell",
        &text(&shell),
        "--log-dir",
        &text(&logs),
    ]);
    assert_eq!(run.code, Some(1));
    assert!(run.json.get("checks").is_none());
    let records = log_records(&logs, "runtime.jsonl");
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["outcome"], "failed");
}

#[test]
fn log_write_failure_does_not_change_the_result() {
    let sandbox = Sandbox::new("log-failure");
    let shell = sandbox.stub_shell();
    let blocker = sandbox.path("not-a-directory");
    fs::write(&blocker, b"file").unwrap_or_else(|error| unreachable!("{error}"));
    let run = sandbox.run(&[
        "configure",
        "codex",
        "--shell",
        &text(&shell),
        "--codex-home",
        &text(&sandbox.path("codex")),
        "--dry-run",
        "--log-dir",
        &text(&blocker),
    ]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert_eq!(run.json["ok"], true);
    assert!(run.stderr.contains("cannot write log"), "{}", run.stderr);
}

#[test]
fn no_log_skips_the_configuration_log_write() {
    let sandbox = Sandbox::new("no-log");
    let shell = sandbox.stub_shell();
    let logs = sandbox.path("logs");
    let run = sandbox.run(&[
        "configure",
        "codex",
        "--shell",
        &text(&shell),
        "--codex-home",
        &text(&sandbox.path("codex")),
        "--dry-run",
        "--no-log",
        "--log-dir",
        &text(&logs),
    ]);
    assert_eq!(run.code, Some(0), "{}", run.stderr);
    assert_eq!(run.json["dry_run"], true);
    assert!(!logs.exists());
}
