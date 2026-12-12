//! Capability evidence for `CLAUDE_CODE_GIT_BASH_PATH`: streamed byte search and
//! `PATH` lookup. Fixtures are files under a temporary root. No `claude` process
//! is started, and no real profile is read.

use std::fs;
use std::path::{Path, PathBuf};

use super::*;

const NAME: &[u8] = b"CLAUDE_CODE_GIT_BASH_PATH";

/// Temporary directory removed when the test ends.
struct TempRoot(PathBuf);

impl TempRoot {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "oxide-claude-capability-{label}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap_or_else(|error| unreachable!("{error}"));
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn write_file(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap_or_else(|error| unreachable!("{error}"));
    }
    fs::write(path, bytes).unwrap_or_else(|error| unreachable!("{error}"));
}

fn scan(bytes: &[u8], chunk_size: usize) -> bool {
    let mut reader = bytes;
    contains_bytes(&mut reader, NAME, chunk_size).unwrap_or_else(|error| unreachable!("{error}"))
}

#[test]
fn chunked_search_finds_the_name_across_every_read_boundary() {
    let mut data = b"0123456789".to_vec();
    data.extend_from_slice(NAME);
    data.extend_from_slice(b"tail");
    for chunk_size in 1..=NAME.len() + 3 {
        assert!(scan(&data, chunk_size), "chunk size {chunk_size}");
    }
}

#[test]
fn near_misses_and_empty_input_are_not_found() {
    for chunk_size in [1, 4, CHUNK_SIZE] {
        assert!(!scan(b"", chunk_size));
        assert!(!scan(b"CLAUDE_CODE_GIT_BASH_PAT", chunk_size));
        assert!(!scan(b"claude_code_git_bash_path", chunk_size));
        assert!(!scan(&NAME[..NAME.len() - 1], chunk_size));
    }
}

#[test]
fn executable_naming_the_variable_is_supported_and_one_without_it_is_not() {
    let root = TempRoot::new("support");
    let with = root.path().join("with").join("claude.exe");
    let without = root.path().join("without").join("claude.exe");
    write_file(
        &with,
        b"MZ\x90\x00 padding CLAUDE_CODE_GIT_BASH_PATH padding",
    );
    write_file(&without, b"MZ\x90\x00 padding CLAUDE_CONFIG_DIR padding");

    assert_eq!(
        support_in_executable(&with).unwrap_or_else(|error| unreachable!("{error}")),
        GitBashPathSupport::Supported
    );
    assert_eq!(
        support_in_executable(&without).unwrap_or_else(|error| unreachable!("{error}")),
        GitBashPathSupport::Unsupported
    );
}

#[test]
fn a_launcher_named_claude_exe_is_not_judged_unsupported() {
    let root = TempRoot::new("launcher");
    let launcher = root.path().join("claude.exe");
    write_file(&launcher, b"MZ\x90\x00 shim that starts another program");

    assert_eq!(
        support_in_executable(&launcher).unwrap_or_else(|error| unreachable!("{error}")),
        GitBashPathSupport::Undetermined
    );
}

#[test]
fn unreadable_executable_is_an_error_not_a_verdict() {
    let root = TempRoot::new("missing");
    let missing = root.path().join("claude.exe");

    assert!(support_in_executable(&missing).is_err());
}

#[test]
fn path_lookup_takes_the_first_native_executable_in_search_order() {
    let root = TempRoot::new("order");
    let first = root.path().join("first");
    let second = root.path().join("second");
    write_file(&first.join("claude.cmd"), b"@echo off");
    write_file(&second.join("claude.exe"), b"");
    write_file(&root.path().join("third").join("claude.exe"), b"");
    let path_var = std::env::join_paths([&first, &second, &root.path().join("third")])
        .unwrap_or_else(|error| unreachable!("{error}"));

    assert_eq!(
        locate_native_executable(&path_var),
        Some(second.join("claude.exe"))
    );
}

#[test]
fn npm_shim_only_path_has_no_native_executable_to_inspect() {
    let root = TempRoot::new("shim");
    let shim_dir = root.path().join("shim");
    write_file(&shim_dir.join("claude.cmd"), b"@echo off");
    let path_var =
        std::env::join_paths([&shim_dir]).unwrap_or_else(|error| unreachable!("{error}"));

    assert_eq!(locate_native_executable(&path_var), None);
}
