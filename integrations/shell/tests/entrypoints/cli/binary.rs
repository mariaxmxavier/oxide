//! End-to-end tests of the `oxide-shell` command-line contract (spec 3.3)
//! that need no real Brush shell.
//!
//! Every run gets a fresh sandbox under `CARGO_TARGET_TMPDIR` and points
//! `USERPROFILE`, `HOME`, `LOCALAPPDATA`, `TEMP` and `TMP` into it, with
//! `CODEX_HOME` and `OXIDE_TRACE_PATH` removed, so no test can reach the real
//! `~/.codex`, `~/.claude` or `~/.oxide`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

#[path = "../../support/agent_cli.rs"]
mod agent_cli;
mod claude_doctor;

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
        for directory in ["bin", "home", "localappdata", "tmp"] {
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
            .env("PATH", self.path("bin"))
            .env("LOCALAPPDATA", self.path("localappdata"))
            .env("TEMP", self.path("tmp"))
            .env("TMP", self.path("tmp"))
            .env_remove("CODEX_HOME")
            .env_remove("OXIDE_TRACE_PATH");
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
fn discover_without_install_names_the_expected_brush_version_and_path() {
    let sandbox = Sandbox::new("discover-missing");
    let logs = sandbox.path("logs");
    let run = sandbox.run(&["discover", "--log-dir", &text(&logs)]);
    let version = "0.5.0";
    assert_eq!(run.code, Some(1));
    assert_eq!(run.json["ok"], false);
    let error = run.json["error"].as_str().unwrap_or_default();
    assert!(
        error.contains(&format!("Oxide shell runtime {version} not found")),
        "{error}"
    );
    let version_dir = sandbox
        .path("home")
        .join(".oxide")
        .join("bin")
        .join("bash.exe");
    assert!(error.contains(&text(&version_dir)), "{error}");
    let records = log_records(&logs, "installation.jsonl");
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["component"], "oxide-shell");
    assert_eq!(records[0]["command"], "discover");
    assert_eq!(records[0]["outcome"], "failed");
    assert!(records[0]["ts"].as_str().unwrap_or_default().ends_with('Z'));
}

#[test]
fn discover_probes_bash_in_the_oxide_bin_layout() {
    let sandbox = Sandbox::new("discover-oxide-bin-layout");
    let installed = sandbox
        .path("home")
        .join(".oxide")
        .join("bin")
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
    agent_cli::stub_agent(
        &sandbox.path("bin"),
        "codex",
        "windows.shell_path does not name an existing file",
        1,
    );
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
fn configure_claude_rejects_missing_relative_and_non_brush_shells() {
    let sandbox = Sandbox::new("claude-invalid");
    agent_cli::stub_agent(&sandbox.path("bin"), "claude", "2.1.346 (Claude Code)", 0);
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
fn configure_with_an_absent_agent_preserves_settings_and_creates_no_backup() {
    for (agent, settings) in [("codex", "config.toml"), ("claude", "settings.json")] {
        let sandbox = Sandbox::new(&format!("{agent}-absent"));
        let shell = sandbox.stub_shell();
        let agent_home = sandbox.path("home").join(format!(".{agent}"));
        fs::create_dir_all(&agent_home).unwrap_or_else(|error| unreachable!("{error}"));
        let config = agent_home.join(settings);
        let original = b"invalid settings that should never be parsed\r\n";
        fs::write(&config, original).unwrap_or_else(|error| unreachable!("{error}"));

        let run = sandbox.run(&["configure", agent, "--shell", &text(&shell), "--no-log"]);

        assert_eq!(run.code, Some(0), "{}", run.json);
        assert_eq!(run.json["status"], "agent-absent");
        assert_eq!(run.json["applied"], false);
        assert_eq!(run.json["backup"], Value::Null);
        assert_eq!(fs::read(&config).unwrap_or_default(), original);
        assert_eq!(directory_entries(&agent_home), [config]);
    }
}

#[test]
fn configure_claude_probe_failures_are_errors_that_leave_settings_intact() {
    for (name, message, exit_code, expected) in [
        (
            "claude-start-failed",
            "failed to start",
            1,
            "configuration probe failed",
        ),
        (
            "claude-other-tool",
            "some other tool 1.0",
            0,
            "unexpected --version result",
        ),
    ] {
        let sandbox = Sandbox::new(name);
        agent_cli::stub_agent(&sandbox.path("bin"), "claude", message, exit_code);
        let shell = sandbox.stub_shell();
        let agent_home = sandbox.path("home").join(".claude");
        fs::create_dir_all(&agent_home).unwrap_or_else(|error| unreachable!("{error}"));
        let settings = agent_home.join("settings.json");
        let original = b"{\"model\": \"kept\"}\r\n";
        fs::write(&settings, original).unwrap_or_else(|error| unreachable!("{error}"));

        let run = sandbox.run(&["configure", "claude", "--shell", &text(&shell), "--no-log"]);

        assert_eq!(run.code, Some(1), "{name}: {}", run.json);
        assert_eq!(run.json["ok"], false, "{name}");
        assert!(
            run.json["error"]
                .as_str()
                .unwrap_or_default()
                .contains(expected),
            "{name}: {}",
            run.json
        );
        assert!(run.json.get("status").is_none(), "{name}: {}", run.json);
        assert_eq!(fs::read(&settings).unwrap_or_default(), original, "{name}");
        assert_eq!(directory_entries(&agent_home), [settings], "{name}");
    }
}

#[test]
fn configure_codex_with_unsupported_shell_selection_is_a_successful_skip() {
    let sandbox = Sandbox::new("codex-unsupported");
    agent_cli::stub_agent(
        &sandbox.path("bin"),
        "codex",
        "unknown field `shell_path`",
        1,
    );
    let shell = sandbox.stub_shell();
    let agent_home = sandbox.path("home").join(".codex");
    fs::create_dir_all(&agent_home).unwrap_or_else(|error| unreachable!("{error}"));
    let config = agent_home.join("config.toml");
    let original = b"# Keep this setting\r\nmodel = 'test'\r\n";
    fs::write(&config, original).unwrap_or_else(|error| unreachable!("{error}"));

    let run = sandbox.run(&["configure", "codex", "--shell", &text(&shell), "--no-log"]);

    assert_eq!(run.code, Some(0), "{}", run.json);
    assert_eq!(run.json["status"], "unsupported");
    assert_eq!(run.json["applied"], false);
    assert_eq!(run.json["backup"], Value::Null);
    assert!(run.stderr.contains("does not support [windows] shell_path"));
    assert_eq!(fs::read(&config).unwrap_or_default(), original);
    assert_eq!(directory_entries(&agent_home), [config]);
}

fn directory_entries(directory: &Path) -> Vec<PathBuf> {
    fs::read_dir(directory)
        .unwrap_or_else(|error| unreachable!("{error}"))
        .map(|entry| entry.unwrap_or_else(|error| unreachable!("{error}")).path())
        .collect()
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
