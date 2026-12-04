use super::fixtures::*;
use crate::entrypoints::cli::Invocation;

#[test]
fn shell_is_required_except_for_discover() {
    assert_eq!(
        message(&["verify"]),
        "--shell <path> is required for verify"
    );
    assert_eq!(
        message(&["configure", "codex", "--dry-run"]),
        "--shell <path> is required for configure codex"
    );
}

#[test]
fn rejects_unknown_command_and_agent() {
    assert_eq!(message(&[]), "missing command");
    assert_eq!(message(&["install"]), "unknown command 'install'");
    assert_eq!(
        message(&["configure"]),
        "configure requires an agent: codex or claude"
    );
    assert_eq!(
        message(&["configure", "gemini"]),
        "unknown agent 'gemini': expected codex or claude"
    );
}

#[test]
fn rejects_duplicates_and_missing_values() {
    assert_eq!(
        message(&["verify", "--shell", "a", "--shell", "b"]),
        "--shell given more than once"
    );
    assert_eq!(message(&["verify", "--shell"]), "--shell requires a value");
    assert_eq!(
        message(&["verify", "--shell", "--log-dir", "x"]),
        "--shell requires a value"
    );
    assert_eq!(
        message(&["verify", "--shell="]),
        "--shell requires a non-empty value"
    );
    assert_eq!(
        message(&[
            "configure",
            "claude",
            "--shell",
            "a",
            "--dry-run",
            "--dry-run"
        ]),
        "--dry-run given more than once"
    );
    assert_eq!(
        message(&["configure", "claude", "--shell", "a", "--dry-run=yes"]),
        "--dry-run takes no value"
    );
}

#[test]
fn parses_no_log_for_status_safe_commands() {
    let Ok(invocation) = parsed(&["verify", "--shell", "bash.exe", "--no-log"]) else {
        unreachable!("expected valid command")
    };
    let Invocation::Command(_, options) = invocation else {
        unreachable!("expected a command")
    };
    assert!(options.no_log);
}

#[test]
fn rejects_repeated_no_log_flag() {
    assert_eq!(
        message(&["verify", "--shell", "bash.exe", "--no-log", "--no-log"]),
        "--no-log given more than once"
    );
}
