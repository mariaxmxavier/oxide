//! `oxide-shell doctor claude [--fix]` driven through the binary.
//!
//! The user `CLAUDE_CODE_GIT_BASH_PATH` value is read and written through the
//! file named by `OXIDE_DOCTOR_USER_ENV_FILE`, so no test touches the real user
//! environment. Everything else lives in the sandbox from `binary.rs`.

use std::fs;
use std::path::Path;

use super::{Run, Sandbox, text};

const RELEASE: &str = "oxide-1";

/// Creates `~/.oxide/install.json` naming the active release and its `bash.exe`.
/// Returns the path of that `bash.exe`.
fn install_active_release(sandbox: &Sandbox) -> std::path::PathBuf {
    let oxide = sandbox.path("home").join(".oxide");
    let bin = oxide.join("releases").join(RELEASE).join("bin");
    fs::create_dir_all(&bin).unwrap_or_else(|error| unreachable!("{error}"));
    let bash = bin.join("bash.exe");
    fs::write(&bash, b"").unwrap_or_else(|error| unreachable!("{error}"));
    let manifest = format!(r#"{{"active":{{"id":"{RELEASE}"}}}}"#);
    fs::write(oxide.join("install.json"), manifest).unwrap_or_else(|error| unreachable!("{error}"));
    bash
}

fn user_value(env_file: &Path) -> String {
    fs::read_to_string(env_file).unwrap_or_default()
}

fn doctor_claude(sandbox: &Sandbox, env_file: &Path, extra: &[&str]) -> Run {
    let mut command = sandbox.command();
    command.env("OXIDE_DOCTOR_USER_ENV_FILE", env_file);
    let mut args = vec!["doctor", "claude"];
    args.extend_from_slice(extra);
    super::run_command(command, &args)
}

fn check<'a>(run: &'a Run, id: &str) -> &'a serde_json::Value {
    run.json["checks"]
        .as_array()
        .and_then(|checks| checks.iter().find(|check| check["id"] == id))
        .unwrap_or_else(|| unreachable!("no check {id} in {}", run.json))
}

#[test]
fn valid_git_bash_path_pointing_at_active_bash_is_ok() {
    let sandbox = Sandbox::new("claude-doctor-ok");
    let bash = install_active_release(&sandbox);
    let env_file = sandbox.path("user-env.txt");
    fs::write(&env_file, text(&bash)).unwrap_or_else(|error| unreachable!("{error}"));

    let run = doctor_claude(&sandbox, &env_file, &[]);

    assert_eq!(run.code, Some(0), "{}", run.json);
    assert_eq!(run.json["ok"], true);
    assert_eq!(run.json["status"], "ok");
    assert_eq!(run.json["claude_shell"], text(&bash));
    assert_eq!(check(&run, "claude-git-bash-path")["status"], "ok");
    assert!(run.stderr.contains("claude"), "{}", run.stderr);
}

#[test]
fn stale_git_bash_path_is_drift_without_fix_and_redirected_with_fix() {
    let sandbox = Sandbox::new("claude-doctor-stale");
    let bash = install_active_release(&sandbox);
    let env_file = sandbox.path("user-env.txt");
    let stale = sandbox
        .path("home")
        .join(".oxide")
        .join("releases")
        .join("oxide-0")
        .join("bin")
        .join("bash.exe");
    fs::write(&env_file, text(&stale)).unwrap_or_else(|error| unreachable!("{error}"));

    let drift = doctor_claude(&sandbox, &env_file, &[]);
    assert_eq!(drift.code, Some(1), "{}", drift.json);
    assert_eq!(drift.json["ok"], false);
    assert_eq!(drift.json["status"], "drift");
    assert_eq!(check(&drift, "claude-git-bash-path")["status"], "drift");
    assert!(drift.stderr.contains("drift"), "{}", drift.stderr);
    assert_eq!(user_value(&env_file), text(&stale), "no-fix must not write");

    let fixed = doctor_claude(&sandbox, &env_file, &["--fix"]);
    assert_eq!(fixed.code, Some(0), "{}", fixed.json);
    assert_eq!(fixed.json["status"], "fixed");
    assert_eq!(check(&fixed, "claude-git-bash-path")["status"], "fixed");
    assert_eq!(user_value(&env_file), text(&bash));

    let again = doctor_claude(&sandbox, &env_file, &[]);
    assert_eq!(again.code, Some(0));
    assert_eq!(again.json["status"], "ok");
}

#[test]
fn missing_git_bash_path_is_drift_and_fix_sets_it_to_active_bash() {
    let sandbox = Sandbox::new("claude-doctor-missing");
    let bash = install_active_release(&sandbox);
    let env_file = sandbox.path("user-env.txt");

    let drift = doctor_claude(&sandbox, &env_file, &[]);
    assert_eq!(drift.code, Some(1), "{}", drift.json);
    assert_eq!(check(&drift, "claude-git-bash-path")["status"], "drift");

    let fixed = doctor_claude(&sandbox, &env_file, &["--fix"]);
    assert_eq!(fixed.code, Some(0), "{}", fixed.json);
    assert_eq!(user_value(&env_file), text(&bash));
}

#[test]
fn no_active_release_is_drift_and_nothing_is_redirected() {
    let sandbox = Sandbox::new("claude-doctor-no-release");
    let env_file = sandbox.path("user-env.txt");
    fs::write(&env_file, "C:\\Program Files\\Git\\bin\\bash.exe")
        .unwrap_or_else(|error| unreachable!("{error}"));

    let run = doctor_claude(&sandbox, &env_file, &["--fix"]);

    assert_eq!(run.code, Some(1), "{}", run.json);
    assert_eq!(check(&run, "active-shell")["status"], "drift");
    assert_eq!(run.json["claude_shell"], serde_json::Value::Null);
    assert_eq!(
        user_value(&env_file),
        "C:\\Program Files\\Git\\bin\\bash.exe",
        "without an active Oxide shell the variable must be left alone"
    );
}

#[test]
fn busy_doctor_lock_reports_drift_and_writes_nothing() {
    let sandbox = Sandbox::new("claude-doctor-busy");
    install_active_release(&sandbox);
    let env_file = sandbox.path("user-env.txt");
    // A fresh lock file held by another run; the doctor waits for it, then gives up.
    let lock = sandbox.path("home").join(".oxide").join("doctor.lock");
    fs::write(&lock, "999999\n").unwrap_or_else(|error| unreachable!("{error}"));

    let run = doctor_claude(&sandbox, &env_file, &["--fix"]);

    assert_eq!(run.code, Some(1), "{}", run.json);
    assert_eq!(check(&run, "doctor-lock")["status"], "drift");
    assert!(
        !env_file.exists(),
        "a busy lock must not write the user variable"
    );
}

#[test]
fn unknown_flags_are_usage_errors() {
    let sandbox = Sandbox::new("claude-doctor-usage");
    let env_file = sandbox.path("user-env.txt");
    let mut command = sandbox.command();
    command.env("OXIDE_DOCTOR_USER_ENV_FILE", &env_file);
    let output = command
        .args(["doctor", "claude", "--bogus"])
        .output()
        .unwrap_or_else(|error| unreachable!("{error}"));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr.contains("doctor claude"), "{stderr}");
    assert!(
        !env_file.exists(),
        "a usage error must not write the variable"
    );
}

/// Adds the stable launcher `~/.oxide/oxide/bash.exe` that agents are configured with.
fn install_stable_shell(sandbox: &Sandbox) -> std::path::PathBuf {
    let dir = sandbox.path("home").join(".oxide").join("oxide");
    fs::create_dir_all(&dir).unwrap_or_else(|error| unreachable!("{error}"));
    let bash = dir.join("bash.exe");
    fs::write(&bash, b"").unwrap_or_else(|error| unreachable!("{error}"));
    bash
}

#[test]
fn fix_points_claude_at_the_stable_oxide_shell_not_the_versioned_release() {
    let sandbox = Sandbox::new("claude-doctor-stable");
    let release = install_active_release(&sandbox);
    let stable = install_stable_shell(&sandbox);
    let env_file = sandbox.path("user-env.txt");
    fs::write(&env_file, text(&release)).unwrap_or_else(|error| unreachable!("{error}"));

    let drift = doctor_claude(&sandbox, &env_file, &[]);
    assert_eq!(drift.code, Some(1), "{}", drift.json);

    let fixed = doctor_claude(&sandbox, &env_file, &["--fix"]);
    assert_eq!(fixed.code, Some(0), "{}", fixed.json);
    assert_eq!(user_value(&env_file), text(&stable));
    assert_eq!(fixed.json["claude_shell"], text(&stable));
}

#[test]
fn a_variable_naming_a_file_that_does_not_exist_fails_loudly() {
    let sandbox = Sandbox::new("claude-doctor-nonexistent");
    let stable = install_stable_shell(&sandbox);
    let env_file = sandbox.path("user-env.txt");
    let gone = sandbox.path("home").join("gone").join("bash.exe");
    fs::write(&env_file, text(&gone)).unwrap_or_else(|error| unreachable!("{error}"));

    let run = doctor_claude(&sandbox, &env_file, &[]);
    assert_eq!(run.code, Some(1), "{}", run.json);
    let detail = check(&run, "claude-git-bash-path")["detail"].to_string();
    assert!(detail.contains("does not exist"), "{detail}");
    assert!(run.stderr.contains("drift"), "{}", run.stderr);
    assert_eq!(user_value(&env_file), text(&gone), "no-fix must not write");

    let fixed = doctor_claude(&sandbox, &env_file, &["--fix"]);
    assert_eq!(fixed.code, Some(0), "{}", fixed.json);
    assert_eq!(user_value(&env_file), text(&stable));
}

#[test]
fn a_missing_variable_with_no_oxide_shell_installed_still_fails() {
    let sandbox = Sandbox::new("claude-doctor-nothing");
    let env_file = sandbox.path("user-env.txt");

    let run = doctor_claude(&sandbox, &env_file, &["--fix"]);
    assert_eq!(run.code, Some(1), "{}", run.json);
    assert!(
        check(&run, "claude-git-bash-path")["detail"]
            .to_string()
            .contains("not set"),
        "{}",
        run.json
    );
    assert_eq!(user_value(&env_file), "", "nothing to point at");
}
