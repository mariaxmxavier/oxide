use std::path::PathBuf;

use super::super::{Invocation, Options};
use super::fixtures::*;
use crate::domain::commands::CommandKind;

#[test]
fn discover_takes_only_log_dir() {
    assert_eq!(
        parsed(&["discover", "--log-dir", "logs"]),
        Ok(Invocation::Command(
            CommandKind::Discover,
            Options {
                log_dir: Some(PathBuf::from("logs")),
                ..Options::default()
            }
        ))
    );
    assert!(message(&["discover", "--shell", "x"]).contains("unexpected argument"));
}

#[test]
fn configure_codex_accepts_all_flags_in_any_order() {
    assert_eq!(
        parsed(&[
            "configure",
            "codex",
            "--dry-run",
            "--codex-home=home",
            "--shell",
            "C:/s/bash.exe",
            "--log-dir",
            "logs",
            "--no-log",
        ]),
        Ok(Invocation::Command(
            CommandKind::ConfigureCodex,
            Options {
                shell: Some(PathBuf::from("C:/s/bash.exe")),
                codex_home: Some(PathBuf::from("home")),
                log_dir: Some(PathBuf::from("logs")),
                dry_run: true,
                no_log: true,
            }
        ))
    );
}

#[test]
fn configure_claude_rejects_codex_home() {
    assert!(
        message(&["configure", "claude", "--shell", "b", "--codex-home", "h"])
            .contains("unexpected argument '--codex-home'")
    );
}
