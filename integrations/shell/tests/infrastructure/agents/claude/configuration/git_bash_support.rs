//! Outcomes when the installed Claude Code executable does not read
//! `CLAUDE_CODE_GIT_BASH_PATH`. Unsupported must change nothing: no settings
//! read or write, no backup, and the settings bytes stay identical.

use super::*;

/// CLI probe for a Claude Code install with a fixed Git Bash support result.
struct CliWithSupport(Result<GitBashPathSupport, &'static str>);

impl ClaudeCliProbe for CliWithSupport {
    fn identity(&self) -> Result<ClaudeCliIdentity, ConfigurationError> {
        Ok(ClaudeCliIdentity::ClaudeCode)
    }

    fn git_bash_path_support(&self) -> Result<GitBashPathSupport, ConfigurationError> {
        self.0.map_err(|reason| ConfigurationError::AgentProbe {
            agent: Agent::Claude.name(),
            reason: reason.to_owned(),
        })
    }
}

fn no_backup_exists(files: &MemoryFiles) -> bool {
    files
        .files
        .borrow()
        .keys()
        .all(|path| !path.to_string_lossy().contains("oxide-bak"))
}

#[test]
fn unsupported_claude_is_skipped_without_reading_or_writing_settings() {
    for dry_run in [false, true] {
        let (files, shell, home) = fixture();
        seed(&files, &settings(&home), "not json, never parsed");
        let before = snapshot(&files);

        let outcome = configure(
            &files,
            &CliWithSupport(Ok(GitBashPathSupport::Unsupported)),
            &reachable(),
            &shell,
            &home,
            dry_run,
        )
        .unwrap_or_else(|error| unreachable!("{error}"));

        assert_eq!(outcome.plan.status, ConfigurationStatus::Unsupported);
        assert_eq!(outcome.plan.status.label(), "unsupported");
        assert!(!outcome.plan.status.changed());
        assert_eq!(outcome.plan.target, None);
        assert!(outcome.plan.content.is_none());
        assert_eq!(outcome.plan.env, Vec::new());
        assert_eq!(outcome.backup, None);
        assert_eq!(snapshot(&files), before, "dry_run={dry_run}");
    }
}

#[test]
fn unsupported_claude_keeps_valid_settings_byte_identical_with_no_backup() {
    let (files, shell, home) = fixture();
    let original = "{\n  \"model\": \"sonnet\",\n  \"hooks\": {\"PreToolUse\": [{\"matcher\": \"Edit\", \"hooks\": [{\"type\": \"command\", \"command\": \"prettier\"}]}]}\n}\r\n";
    seed(&files, &settings(&home), original);

    let outcome = configure(
        &files,
        &CliWithSupport(Ok(GitBashPathSupport::Unsupported)),
        &reachable(),
        &shell,
        &home,
        false,
    )
    .unwrap_or_else(|error| unreachable!("{error}"));

    assert_eq!(outcome.plan.status, ConfigurationStatus::Unsupported);
    assert_eq!(outcome.backup, None);
    assert_eq!(read(&files, &settings(&home)), original);
    assert!(no_backup_exists(&files));
    assert_eq!(files.files.borrow().len(), 2, "only the shell and settings");
}

#[test]
fn unsupported_claude_without_settings_creates_nothing() {
    let (files, shell, home) = fixture();
    let before = snapshot(&files);

    let outcome = configure(
        &files,
        &CliWithSupport(Ok(GitBashPathSupport::Unsupported)),
        &reachable(),
        &shell,
        &home,
        false,
    )
    .unwrap_or_else(|error| unreachable!("{error}"));

    assert_eq!(outcome.plan.status, ConfigurationStatus::Unsupported);
    assert_eq!(outcome.backup, None);
    assert_eq!(snapshot(&files), before);
    assert!(!files.is_file(&settings(&home)));
}

#[test]
fn failed_support_probe_is_an_error_that_writes_nothing() {
    let (files, shell, home) = fixture();
    seed(&files, &settings(&home), "{\"model\": \"kept\"}\n");
    let before = snapshot(&files);

    let result = configure(
        &files,
        &CliWithSupport(Err("cannot read claude.exe: access denied")),
        &reachable(),
        &shell,
        &home,
        false,
    );

    assert!(
        matches!(result, Err(ConfigurationError::AgentProbe { .. })),
        "{result:?}"
    );
    assert_eq!(snapshot(&files), before);
}

#[test]
fn undetermined_support_keeps_the_existing_configuration_path() {
    let (files, shell, home) = fixture();
    let original = "{\"model\": \"kept\"}\n";
    seed(&files, &settings(&home), original);

    let outcome = configure(
        &files,
        &CliWithSupport(Ok(GitBashPathSupport::Undetermined)),
        &reachable(),
        &shell,
        &home,
        false,
    )
    .unwrap_or_else(|error| unreachable!("{error}"));

    assert_eq!(outcome.plan.status, ConfigurationStatus::Configured);
    let backup = outcome
        .backup
        .unwrap_or_else(|| unreachable!("an existing file must be backed up first"));
    assert_eq!(read(&files, &backup), original);
}

#[test]
fn supported_support_configures_and_backs_up_as_before() {
    let (files, shell, home) = fixture();
    seed(&files, &settings(&home), "{\"model\": \"kept\"}\n");

    let outcome = configure(
        &files,
        &CliWithSupport(Ok(GitBashPathSupport::Supported)),
        &reachable(),
        &shell,
        &home,
        false,
    )
    .unwrap_or_else(|error| unreachable!("{error}"));

    assert_eq!(outcome.plan.status, ConfigurationStatus::Configured);
    assert!(outcome.backup.is_some());
}
