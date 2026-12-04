use std::path::PathBuf;

use super::super::{ShellPath, ShellPathError};
use super::fixtures::absolute;

#[test]
fn rejects_relative_path() {
    let result = ShellPath::new("bin/bash.exe");
    assert_eq!(
        result,
        Err(ShellPathError::NotAbsolute(PathBuf::from("bin/bash.exe")))
    );
}

#[test]
fn rejects_bare_program_name() {
    assert!(matches!(
        ShellPath::new("bash.exe"),
        Err(ShellPathError::NotAbsolute(_))
    ));
}

#[test]
fn rejects_other_executables() {
    for name in [
        "pwsh.exe",
        "powershell.exe",
        "cmd.exe",
        "zsh.exe",
        "bash",
        "bash.exe.bak",
    ] {
        assert!(
            matches!(
                ShellPath::new(absolute(name)),
                Err(ShellPathError::UnsupportedName(_))
            ),
            "{name} must be rejected"
        );
    }
}

#[test]
fn errors_name_the_path() {
    let relative = ShellPath::new("x/bash.exe")
        .err()
        .map(|error| error.to_string());
    assert_eq!(
        relative.as_deref(),
        Some("shell path must be absolute, got 'x/bash.exe'")
    );
    let unsupported = ShellPath::new(absolute("cmd.exe"))
        .err()
        .map_or_default(|error| error.to_string());
    assert!(unsupported.contains("cmd.exe"), "{unsupported}");
    assert!(unsupported.contains("bash.exe or sh.exe"), "{unsupported}");
}
