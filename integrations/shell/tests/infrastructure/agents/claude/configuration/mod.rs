//! Unit tests for the Claude Code configurator (spec 3.4 and Task 2).
//!
//! Every port is a fake: no test starts `claude`, runs a shell, or touches a
//! real profile. Each outcome is checked against the complete in-memory file
//! state, so "left byte-identical" and "no backup" are asserted directly.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io;

use serde_json::Value;

use super::*;
use crate::application::ports::discovery::DiscoveryError;
use crate::application::services::configuration::{ConfigurationOutcome, ConfigurationService};
use crate::domain::commands::DryRun;

/// In-memory file store; `fail_copy` makes every backup attempt fail.
#[derive(Default)]
struct MemoryFiles {
    files: RefCell<BTreeMap<PathBuf, String>>,
    fail_copy: bool,
}

impl FileStore for MemoryFiles {
    fn read(&self, path: &Path) -> io::Result<Option<String>> {
        Ok(self.files.borrow().get(path).cloned())
    }

    fn is_file(&self, path: &Path) -> bool {
        self.files.borrow().contains_key(path)
    }

    fn write(&self, path: &Path, content: &str) -> io::Result<()> {
        self.files
            .borrow_mut()
            .insert(path.to_path_buf(), content.to_owned());
        Ok(())
    }

    fn copy(&self, from: &Path, to: &Path) -> io::Result<()> {
        if self.fail_copy {
            return Err(io::Error::other("denied"));
        }
        let content = self.read(from)?.unwrap_or_default();
        self.write(to, &content)
    }
}

struct FixedClock;

impl Clock for FixedClock {
    fn timestamp(&self) -> String {
        "2026-12-04T10:11:12Z".to_owned()
    }

    fn compact_timestamp(&self) -> String {
        "20261204T101112Z".to_owned()
    }
}

/// CLI probe with a canned answer; `Err` models an executable that exists but cannot start.
struct FakeCli(Result<ClaudeCliIdentity, &'static str>);

impl ClaudeCliProbe for FakeCli {
    fn identity(&self) -> Result<ClaudeCliIdentity, ConfigurationError> {
        self.0.map_err(|reason| ConfigurationError::AgentProbe {
            agent: Agent::Claude.name(),
            reason: reason.to_owned(),
        })
    }

    /// The default fake executable names the variable, so existing outcomes are unchanged.
    fn git_bash_path_support(&self) -> Result<GitBashPathSupport, ConfigurationError> {
        Ok(GitBashPathSupport::Supported)
    }
}

mod git_bash_support;

/// Shell probe that either confirms the pinned Brush build or fails to run.
struct FakeShell {
    reachable: bool,
}

impl ShellProbe for FakeShell {
    fn version(&self, _shell: &ShellPath) -> Result<String, DiscoveryError> {
        if self.reachable {
            Ok("brush 0.5.0".to_owned())
        } else {
            Err(DiscoveryError::Probe("exited with None".to_owned()))
        }
    }
}

fn ready() -> FakeCli {
    FakeCli(Ok(ClaudeCliIdentity::ClaudeCode))
}

fn reachable() -> FakeShell {
    FakeShell { reachable: true }
}

/// Files holding only the shell, plus the home directory that contains `.claude`.
fn fixture() -> (MemoryFiles, ShellPath, PathBuf) {
    let root = std::env::temp_dir().join("oxide-claude-unit");
    let shell = ShellPath::new(root.join("brush").join("bash.exe"))
        .unwrap_or_else(|error| unreachable!("{error}"));
    let files = MemoryFiles::default();
    files
        .files
        .borrow_mut()
        .insert(shell.as_path().to_path_buf(), String::new());
    (files, shell, root.join("home"))
}

fn settings(home: &Path) -> PathBuf {
    home.join(".claude").join(SETTINGS_FILE)
}

fn snapshot(files: &MemoryFiles) -> BTreeMap<PathBuf, String> {
    files.files.borrow().clone()
}

fn seed(files: &MemoryFiles, path: &Path, content: &str) {
    files
        .files
        .borrow_mut()
        .insert(path.to_path_buf(), content.to_owned());
}

fn read(files: &MemoryFiles, path: &Path) -> String {
    files
        .files
        .borrow()
        .get(path)
        .cloned()
        .unwrap_or_else(|| unreachable!("{} was not written", path.display()))
}

/// Runs the same service path the CLI uses for `configure claude`.
fn configure(
    files: &MemoryFiles,
    cli: &dyn ClaudeCliProbe,
    shell_probe: &dyn ShellProbe,
    shell: &ShellPath,
    home: &Path,
    dry_run: bool,
) -> Result<ConfigurationOutcome, ConfigurationError> {
    let configurator = ClaudeConfigurator::with_cli(shell_probe, cli, files, &FixedClock);
    ConfigurationService::new(&configurator).run(shell, home, DryRun::new(dry_run))
}

#[test]
fn absent_claude_is_skipped_without_reading_settings() {
    let (files, shell, home) = fixture();
    seed(&files, &settings(&home), "not json, never parsed");
    let before = snapshot(&files);

    let outcome = configure(
        &files,
        &FakeCli(Ok(ClaudeCliIdentity::Absent)),
        &reachable(),
        &shell,
        &home,
        false,
    )
    .unwrap_or_else(|error| unreachable!("{error}"));

    assert_eq!(outcome.plan.status, ConfigurationStatus::AgentAbsent);
    assert!(!outcome.plan.status.changed());
    assert_eq!(outcome.plan.target, None);
    assert_eq!(outcome.backup, None);
    assert_eq!(snapshot(&files), before);
}

#[test]
fn unexpected_version_and_start_failure_are_errors_that_write_nothing() {
    for cli in [
        FakeCli(Ok(ClaudeCliIdentity::Unexpected(Some(1)))),
        FakeCli(Err("cannot run claude: access denied")),
    ] {
        let (files, shell, home) = fixture();
        seed(&files, &settings(&home), "{\"model\": \"kept\"}\n");
        let before = snapshot(&files);

        let result = configure(&files, &cli, &reachable(), &shell, &home, false);

        assert!(
            matches!(result, Err(ConfigurationError::AgentProbe { .. })),
            "{result:?}"
        );
        assert_eq!(snapshot(&files), before);
    }
}

#[test]
fn shell_probe_failure_writes_nothing_and_a_retry_succeeds() {
    let (files, shell, home) = fixture();
    seed(&files, &settings(&home), "{\"model\": \"kept\"}\n");
    let before = snapshot(&files);

    let failed = configure(
        &files,
        &ready(),
        &FakeShell { reachable: false },
        &shell,
        &home,
        false,
    );
    assert!(
        matches!(failed, Err(ConfigurationError::Discovery(_))),
        "{failed:?}"
    );
    assert_eq!(snapshot(&files), before);

    let outcome = configure(&files, &ready(), &reachable(), &shell, &home, false)
        .unwrap_or_else(|error| unreachable!("{error}"));
    assert_eq!(outcome.plan.status, ConfigurationStatus::Configured);
    assert!(outcome.backup.is_some());
}

#[test]
fn missing_shell_is_rejected_before_settings_are_read() {
    let (files, _, home) = fixture();
    seed(&files, &settings(&home), "not json, never parsed");
    let missing = ShellPath::new(
        std::env::temp_dir()
            .join("oxide-claude-unit")
            .join("absent")
            .join("bash.exe"),
    )
    .unwrap_or_else(|error| unreachable!("{error}"));

    let result = configure(&files, &ready(), &reachable(), &missing, &home, false);

    assert!(
        matches!(result, Err(ConfigurationError::InvalidShell(_))),
        "{result:?}"
    );
}

#[test]
fn missing_settings_are_created_without_a_backup() {
    let (files, shell, home) = fixture();

    let outcome = configure(&files, &ready(), &reachable(), &shell, &home, false)
        .unwrap_or_else(|error| unreachable!("{error}"));

    assert_eq!(outcome.plan.status, ConfigurationStatus::Configured);
    assert_eq!(outcome.backup, None);
    let written: Value = serde_json::from_str(&read(&files, &settings(&home)))
        .unwrap_or_else(|error| unreachable!("{error}"));
    assert_eq!(
        written["hooks"]["PreToolUse"][0]["hooks"][0]["command"],
        HOOK_COMMAND
    );
    let [variable] = outcome.plan.env.as_slice() else {
        unreachable!("expected one environment value: {:?}", outcome.plan.env);
    };
    assert_eq!(variable.name(), GIT_BASH_PATH_VARIABLE);
    assert_eq!(variable.value().to_owned(), shell.display());
}

#[test]
fn existing_settings_are_backed_up_and_unrelated_entries_survive() {
    let (files, shell, home) = fixture();
    let original = "{\n  \"model\": \"sonnet\",\n  \"hooks\": {\"PostToolUse\": [{\"matcher\": \"Edit\", \"hooks\": [{\"type\": \"command\", \"command\": \"prettier\"}]}]}\n}\n";
    seed(&files, &settings(&home), original);

    let outcome = configure(&files, &ready(), &reachable(), &shell, &home, false)
        .unwrap_or_else(|error| unreachable!("{error}"));

    assert_eq!(outcome.plan.status, ConfigurationStatus::Configured);
    let backup = outcome
        .backup
        .unwrap_or_else(|| unreachable!("an existing file must be backed up first"));
    assert_eq!(
        backup,
        home.join(".claude")
            .join("settings.json.oxide-bak-20261204T101112Z")
    );
    assert_eq!(read(&files, &backup), original);
    let written: Value = serde_json::from_str(&read(&files, &settings(&home)))
        .unwrap_or_else(|error| unreachable!("{error}"));
    assert_eq!(written["model"], "sonnet");
    assert_eq!(
        written["hooks"]["PostToolUse"][0]["hooks"][0]["command"],
        "prettier"
    );
    assert_eq!(
        written["hooks"]["PreToolUse"][0]["hooks"][0]["command"],
        HOOK_COMMAND
    );
}

#[test]
fn current_hook_is_unchanged_and_writes_nothing_on_repeat() {
    let (files, shell, home) = fixture();
    let current = merge_pre_tool_use_hook("{}", HOOK_COMMAND)
        .unwrap_or_else(|error| unreachable!("{error}"))
        .unwrap_or_else(|| unreachable!("an empty document needs the hook"));
    seed(&files, &settings(&home), &current);
    let before = snapshot(&files);

    for _ in 0..2 {
        let outcome = configure(&files, &ready(), &reachable(), &shell, &home, false)
            .unwrap_or_else(|error| unreachable!("{error}"));
        assert_eq!(outcome.plan.status, ConfigurationStatus::Unchanged);
        assert!(!outcome.plan.status.changed());
        assert_eq!(outcome.backup, None);
        assert_eq!(snapshot(&files), before);
    }
}

#[test]
fn stale_oxide_hook_is_updated_in_place() {
    let (files, shell, home) = fixture();
    let stale = "{\"hooks\": {\"PreToolUse\": [{\"matcher\": \"Bash\", \"hooks\": [{\"type\": \"command\", \"command\": \"C:/old/oxide-shell.exe hook claude-pre-tool-use\"}]}]}}";
    seed(&files, &settings(&home), stale);

    let outcome = configure(&files, &ready(), &reachable(), &shell, &home, false)
        .unwrap_or_else(|error| unreachable!("{error}"));

    assert_eq!(outcome.plan.status, ConfigurationStatus::Configured);
    assert!(outcome.backup.is_some());
    let written = read(&files, &settings(&home));
    assert_eq!(written.matches("oxide-shell").count(), 1, "{written}");
    assert!(written.contains(HOOK_COMMAND), "{written}");
    assert!(!written.contains("C:/old"), "{written}");
}

#[test]
fn invalid_settings_fail_without_touching_the_file_or_backing_up() {
    for content in ["{ broken", "[]", "{\"hooks\": {\"PreToolUse\": {}}}"] {
        let (files, shell, home) = fixture();
        seed(&files, &settings(&home), content);
        let before = snapshot(&files);

        let result = configure(&files, &ready(), &reachable(), &shell, &home, false);

        assert!(
            matches!(result, Err(ConfigurationError::Json(_))),
            "{content}: {result:?}"
        );
        assert_eq!(snapshot(&files), before, "{content}");
    }
}

#[test]
fn dry_run_plans_the_change_without_writing() {
    let (files, shell, home) = fixture();
    let before = snapshot(&files);

    let outcome = configure(&files, &ready(), &reachable(), &shell, &home, true)
        .unwrap_or_else(|error| unreachable!("{error}"));

    assert_eq!(outcome.plan.status, ConfigurationStatus::Configured);
    assert_eq!(outcome.backup, None);
    assert_eq!(snapshot(&files), before);
}

#[test]
fn failed_backup_leaves_existing_settings_untouched() {
    let (mut files, shell, home) = fixture();
    files.fail_copy = true;
    let original = "{\"model\": \"kept\"}\n";
    seed(&files, &settings(&home), original);
    let before = snapshot(&files);

    let result = configure(&files, &ready(), &reachable(), &shell, &home, false);

    assert!(
        matches!(result, Err(ConfigurationError::Io { .. })),
        "{result:?}"
    );
    assert_eq!(snapshot(&files), before);
}

#[test]
fn version_output_must_name_claude_code_with_exit_zero() {
    assert_eq!(
        classify_version_output(Some(0), b"2.1.346 (Claude Code)\n"),
        ClaudeCliIdentity::ClaudeCode
    );
    assert_eq!(
        classify_version_output(Some(0), b"some other tool 1.0"),
        ClaudeCliIdentity::Unexpected(Some(0))
    );
    assert_eq!(
        classify_version_output(Some(1), b"2.1.346 (Claude Code)"),
        ClaudeCliIdentity::Unexpected(Some(1))
    );
    assert_eq!(
        classify_version_output(None, b""),
        ClaudeCliIdentity::Unexpected(None)
    );
}
