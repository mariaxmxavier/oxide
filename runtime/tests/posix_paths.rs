//! Black-box contracts for POSIX-style paths and the tools an agent expects in Oxide bash.

#![cfg(windows)]

use std::process::{Command, Output};

const BASH: &str = env!("CARGO_BIN_EXE_bash");

fn bash(script: &str) -> std::io::Result<Output> {
    Command::new(BASH)
        .args(["-c", script])
        .env_remove("OXIDE_RTK_PATH")
        .env_remove("OXIDE_RTK")
        .output()
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout)
        .trim()
        .replace('\\', "/")
}

#[test]
fn cd_follows_a_posix_drive_path() -> std::io::Result<()> {
    let output = bash("cd /c/Windows && pwd")?;
    assert!(output.status.success(), "{output:?}");
    assert!(
        stdout(&output).eq_ignore_ascii_case("C:/Windows"),
        "pwd printed {}",
        stdout(&output)
    );
    Ok(())
}

#[test]
fn cd_to_a_bare_drive_letter_reaches_the_drive_root() -> std::io::Result<()> {
    let output = bash("cd /c && pwd")?;
    assert!(output.status.success(), "{output:?}");
    assert!(
        stdout(&output).eq_ignore_ascii_case("C:/"),
        "pwd printed {}",
        stdout(&output)
    );
    Ok(())
}

#[test]
fn pwd_never_carries_a_verbatim_prefix() -> std::io::Result<()> {
    let output = bash("cd C:/Windows && pwd && echo \"$PWD\"")?;
    assert!(output.status.success(), "{output:?}");
    assert!(!stdout(&output).contains("//?/"), "{}", stdout(&output));
    Ok(())
}

#[test]
fn tmp_paths_resolve_to_the_temp_directory() -> std::io::Result<()> {
    let name = format!("oxide-posix-{}", std::process::id());
    let output = bash(&format!("echo hi > /tmp/{name} && test -f /tmp/{name}"))?;
    let real = std::env::temp_dir().join(&name);
    let exists = real.is_file();
    let _ = std::fs::remove_file(&real);
    assert!(output.status.success(), "{output:?}");
    assert!(exists, "{} was not created", real.display());
    Ok(())
}

#[test]
fn a_name_that_only_starts_with_a_drive_letter_is_not_a_drive() -> std::io::Result<()> {
    let output = bash("cd /cx/y")?;
    assert!(!output.status.success());
    Ok(())
}

#[test]
fn coreutils_and_test_accept_posix_drive_paths() -> std::io::Result<()> {
    let name = format!("oxide-posix-cu-{}", std::process::id());
    let script = format!(
        "[ -d /c/Windows ] && ls /c/Windows > /dev/null && cat /c/Windows/win.ini > /dev/null \
         && echo x > /tmp/{name} && cp /tmp/{name} /tmp/{name}.b && [ -f /tmp/{name}.b ]"
    );
    let output = bash(&script)?;
    let _ = std::fs::remove_file(std::env::temp_dir().join(&name));
    let _ = std::fs::remove_file(std::env::temp_dir().join(format!("{name}.b")));
    assert!(output.status.success(), "{output:?}");
    Ok(())
}

#[test]
fn find_and_xargs_are_gnu_style_builtins_not_the_windows_find() -> std::io::Result<()> {
    let output = bash(
        "[ \"$(type -t find)\" = builtin ] && [ \"$(type -t xargs)\" = builtin ] \
         && find /c/Windows -maxdepth 1 -name win.ini | cat",
    )?;
    assert!(
        stdout(&output).to_ascii_lowercase().contains("win.ini"),
        "{output:?}"
    );
    Ok(())
}

#[test]
fn every_bundled_utility_the_hook_skips_is_a_builtin() -> std::io::Result<()> {
    let listed = bash("type -t ls cat head tail cp mv rm find xargs wc sort")?;
    assert_eq!(
        stdout(&listed)
            .lines()
            .filter(|line| *line == "builtin")
            .count(),
        11,
        "{listed:?}"
    );
    Ok(())
}
