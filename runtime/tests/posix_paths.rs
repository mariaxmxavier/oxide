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

#[test]
fn every_command_an_agent_expects_is_available_in_the_shell() -> std::io::Result<()> {
    let commands = [
        "grep", "sed", "awk", "which", "diff", "head", "tail", "wc", "sort", "uniq", "tr", "cut",
        "tee", "xargs", "find", "env", "mktemp", "basename", "dirname", "realpath", "touch",
        "chmod", "ls", "cat",
    ];
    let probes = format!(
        "for c in {}; do [ \"$(type -t $c)\" = builtin ] || echo NOT-BUILTIN $c; done",
        commands.join(" ")
    );
    let output = bash(&probes)?;
    assert_eq!(stdout(&output), "", "{output:?}");
    Ok(())
}

#[test]
fn the_added_commands_do_real_work_on_posix_paths() -> std::io::Result<()> {
    let name = format!("oxide-posix-tools-{}", std::process::id());
    let script = format!(
        "printf 'alpha 1\\nbeta 2\\ngamma 3\\n' > /tmp/{name}.a \
         && printf 'alpha 1\\nbeta 9\\ngamma 3\\n' > /tmp/{name}.b \
         && grep -c a /tmp/{name}.a \
         && sed -n 2p /tmp/{name}.a \
         && awk '{{ s += $2 }} END {{ print s }}' /tmp/{name}.a \
         && (diff /tmp/{name}.a /tmp/{name}.b; test $? -eq 1) \
         && which ls"
    );
    let output = bash(&script)?;
    for suffix in ["a", "b"] {
        let _ = std::fs::remove_file(std::env::temp_dir().join(format!("{name}.{suffix}")));
    }
    assert!(output.status.success(), "{output:?}");
    let text = stdout(&output);
    assert!(text.contains("3\nbeta 2\n6\n"), "{text}");
    assert!(text.contains("beta"), "{text}");
    Ok(())
}

#[test]
fn path_inside_the_shell_is_colon_separated_with_posix_drive_entries() -> std::io::Result<()> {
    let output = bash("echo \"$PATH\"")?;
    let text = stdout(&output);
    assert!(!text.contains(';'), "{text}");
    assert!(text.split(':').all(|entry| entry.len() > 1), "{text}");
    let first = text.split(':').next().unwrap_or_default();
    assert!(first.starts_with('/'), "{text}");
    assert!(
        text.to_ascii_lowercase().contains("/c/windows/system32"),
        "{text}"
    );
    Ok(())
}

#[test]
fn spawned_windows_programs_get_a_native_semicolon_path() -> std::io::Result<()> {
    let output = Command::new(BASH)
        .args(["-c", "cmd.exe /d /c \"echo %PATH%\""])
        .env_remove("OXIDE_RTK_PATH")
        .env_remove("OXIDE_RTK")
        .output()?;
    let text = String::from_utf8_lossy(&output.stdout).to_ascii_lowercase();
    assert!(
        text.contains(";c:\\windows\\system32;") || text.contains("c:\\windows\\system32;"),
        "{text}"
    );
    assert!(!text.contains("/c/"), "{text}");
    Ok(())
}

#[test]
fn a_posix_path_edit_still_finds_programs() -> std::io::Result<()> {
    let output = bash("PATH=/c/Windows/System32:/c/Windows; hash -r; command -v where.exe")?;
    assert!(output.status.success(), "{output:?}");
    let text = stdout(&output).to_ascii_lowercase();
    assert!(text.contains("windows/system32/where.exe"), "{text}");
    Ok(())
}

#[test]
fn a_native_style_path_assignment_is_still_understood() -> std::io::Result<()> {
    let output = bash("PATH='C:\\Windows\\System32;C:\\Windows'; hash -r; command -v where.exe")?;
    assert!(output.status.success(), "{output:?}");
    Ok(())
}
