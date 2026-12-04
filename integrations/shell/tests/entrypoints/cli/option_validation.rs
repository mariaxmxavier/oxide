use super::fixtures::*;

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
