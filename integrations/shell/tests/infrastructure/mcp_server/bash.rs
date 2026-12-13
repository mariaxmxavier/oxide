//! Tests for the `bash` tool executor. Windows-only cases use a batch file as a stand-in for
//! `bash.exe`, so they need no Git Bash installation.

use super::*;
use std::error::Error;
use std::fs;
use std::path::PathBuf;

type TestResult = Result<(), Box<dyn Error>>;

struct NoRewrite;

impl CommandRewriter for NoRewrite {
    fn rewrite(&self, _command: &str) -> Option<String> {
        None
    }
}

struct FixedRewrite;

impl CommandRewriter for FixedRewrite {
    fn rewrite(&self, _command: &str) -> Option<String> {
        Some("rtk ls".to_owned())
    }
}

fn scratch(name: &str) -> std::io::Result<PathBuf> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("oxide-bash-exec-{name}-{nanos}"));
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

#[test]
fn missing_program_is_a_spawn_failure_with_header() {
    let outcome = execute(
        Path::new(r"C:\definitely\missing\bash.exe"),
        "echo hi",
        None,
        Duration::from_secs(5),
        &NoRewrite,
    );
    assert!(outcome.is_error);
    assert!(
        outcome.text.starts_with("[oxide-bash C:\\definitely"),
        "{}",
        outcome.text
    );
    assert!(outcome.text.contains("exit spawn-failed"));
}

#[test]
fn missing_workdir_is_a_clear_error_before_spawning() {
    let missing = Path::new(r"C:\definitely\missing\workdir");
    let outcome = execute(
        Path::new(r"C:\definitely\missing\bash.exe"),
        "echo hi",
        Some(missing),
        Duration::from_secs(5),
        &NoRewrite,
    );
    assert!(outcome.is_error);
    assert!(
        outcome.text.contains("workdir not found"),
        "{}",
        outcome.text
    );
    assert!(outcome.text.ends_with("exit workdir-missing"));
}

#[test]
fn rewritten_command_is_the_one_shown_and_run() {
    let outcome = execute(
        Path::new(r"C:\definitely\missing\bash.exe"),
        "ls -la",
        None,
        Duration::from_secs(5),
        &FixedRewrite,
    );
    assert!(outcome.text.contains("$ rtk ls"), "{}", outcome.text);
    assert!(!outcome.text.contains("$ ls -la"));
}

#[test]
fn read_tail_keeps_only_the_last_bytes_of_a_long_stream() {
    let mut data = vec![b'a'; TAIL_BYTES * 3];
    data.extend_from_slice(b"END");
    let kept = read_tail(data.as_slice());
    assert_eq!(kept.len(), TAIL_BYTES);
    assert!(kept.ends_with("END"));
}

#[test]
fn read_tail_keeps_short_streams_whole() {
    assert_eq!(read_tail(&b"short output"[..]), "short output");
}

#[cfg(windows)]
#[test]
fn nonzero_exit_is_reported_and_marked_as_error() -> TestResult {
    let dir = scratch("exit")?;
    let bash = dir.join("fake-bash.cmd");
    fs::write(&bash, "@echo off\r\necho ran %2\r\nexit /b 3\r\n")?;
    let outcome = execute(&bash, "echo hi", None, Duration::from_secs(20), &NoRewrite);
    assert!(outcome.is_error);
    assert!(outcome.text.contains("ran"), "{}", outcome.text);
    assert!(outcome.text.ends_with("exit 3"), "{}", outcome.text);
    fs::remove_dir_all(dir).ok();
    Ok(())
}

#[cfg(windows)]
#[test]
fn success_is_not_an_error_and_ends_with_exit_zero() -> TestResult {
    let dir = scratch("ok")?;
    let bash = dir.join("ok-bash.cmd");
    fs::write(&bash, "@echo off\r\necho hello\r\n")?;
    let outcome = execute(&bash, "true", None, Duration::from_secs(20), &NoRewrite);
    assert!(!outcome.is_error, "{}", outcome.text);
    assert!(outcome.text.contains("hello"));
    assert!(outcome.text.ends_with("exit 0"));
    fs::remove_dir_all(dir).ok();
    Ok(())
}

#[cfg(windows)]
#[test]
fn timeout_kills_the_command_and_reports_it() -> TestResult {
    let dir = scratch("timeout")?;
    let bash = dir.join("slow-bash.cmd");
    fs::write(&bash, "@echo off\r\nping -n 30 127.0.0.1 >nul\r\n")?;
    let outcome = execute(&bash, "sleep", None, Duration::from_millis(300), &NoRewrite);
    assert!(outcome.is_error);
    assert!(
        outcome.text.ends_with("exit timeout after 300 ms"),
        "{}",
        outcome.text
    );
    fs::remove_dir_all(dir).ok();
    Ok(())
}

#[test]
fn combine_keeps_the_tail_when_output_is_too_long() {
    let long = "x".repeat(OUTPUT_CAP + 10);
    let combined = combine(&long, "");
    assert!(combined.starts_with("[... output truncated ...]\n"));
    assert_eq!(combined.chars().filter(|c| *c == 'x').count(), OUTPUT_CAP);
}

#[test]
fn combine_joins_stdout_and_stderr_with_a_line_break() {
    assert_eq!(combine("out", "err"), "out\nerr");
    assert_eq!(combine("out\n", "err"), "out\nerr");
    assert_eq!(combine("", "err"), "err");
}
