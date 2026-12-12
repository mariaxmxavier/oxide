use super::super::ShellPathSupport;
use super::super::classify_capability_output;
use super::super::{CodexCapabilityProbe, CodexConfigurator};
use super::fixtures::FixedClock;
use crate::application::ports::configuration::{ConfigurationError, ConfigurationStatus};
use crate::application::services::configuration::ConfigurationService;
use crate::domain::commands::DryRun;

struct FixedSupport(ShellPathSupport);

impl CodexCapabilityProbe for FixedSupport {
    fn shell_path_support(&self) -> Result<ShellPathSupport, ConfigurationError> {
        Ok(self.0)
    }
}

#[test]
fn shell_path_validation_error_confirms_capability() {
    assert_eq!(
        classify_capability_output(
            1,
            b"",
            b"windows.shell_path does not name an existing file: `C:\\missing\\bash.exe`"
        ),
        Some(ShellPathSupport::Supported)
    );
}

#[test]
fn unknown_shell_path_field_confirms_capability_is_unsupported() {
    assert_eq!(
        classify_capability_output(1, b"", b"unknown field `shell_path`, expected `sandbox`"),
        Some(ShellPathSupport::Unsupported)
    );
}

#[test]
fn unrelated_failure_is_inconclusive() {
    assert_eq!(
        classify_capability_output(1, b"", b"authentication required"),
        None
    );
}

#[test]
fn successful_config_load_with_invalid_shell_is_unsupported() {
    assert_eq!(
        classify_capability_output(0, b"generated prompt", b""),
        Some(ShellPathSupport::Unsupported)
    );
}

#[test]
fn unsupported_or_unavailable_codex_is_left_untouched() {
    let (files, shell, home) = super::fixtures::fixture();
    files
        .files
        .borrow_mut()
        .insert(home.join("config.toml"), "not valid TOML".to_owned());
    let before = files.files.borrow().clone();
    for (support, expected_status) in [
        (
            ShellPathSupport::Unsupported,
            ConfigurationStatus::Unsupported,
        ),
        (
            ShellPathSupport::Unavailable,
            ConfigurationStatus::AgentAbsent,
        ),
    ] {
        let capability = FixedSupport(support);
        let configurator = CodexConfigurator::with_capability(&files, &FixedClock, &capability);
        let outcome = ConfigurationService::new(&configurator)
            .run(&shell, &home, DryRun::new(false))
            .unwrap_or_else(|error| unreachable!("{error}"));
        assert_eq!(outcome.plan.status, expected_status);
        assert!(outcome.backup.is_none());
        assert_eq!(*files.files.borrow(), before);
    }
}
