use super::super::ShellPathSupport;
use super::super::classify_capability_output;
use super::super::{CodexCapabilityProbe, CodexConfigurator};
use super::fixtures::{FixedClock, MemoryFiles};
use crate::application::ports::configuration::AgentConfigurator;

struct FixedSupport(ShellPathSupport);

impl CodexCapabilityProbe for FixedSupport {
    fn shell_path_support(&self) -> ShellPathSupport {
        self.0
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
        ShellPathSupport::Supported
    );
}

#[test]
fn unknown_shell_path_field_confirms_capability_is_unsupported() {
    assert_eq!(
        classify_capability_output(1, b"", b"unknown field `shell_path`, expected `sandbox`"),
        ShellPathSupport::Unsupported
    );
}

#[test]
fn unrelated_failure_is_inconclusive() {
    assert_eq!(
        classify_capability_output(1, b"", b"authentication required"),
        ShellPathSupport::Inconclusive
    );
}

#[test]
fn successful_config_load_with_invalid_shell_is_unsupported() {
    assert_eq!(
        classify_capability_output(0, b"generated prompt", b""),
        ShellPathSupport::Unsupported
    );
}

#[test]
fn only_unsupported_or_inconclusive_capability_probes_warn() {
    let files = MemoryFiles::default();
    let clock = FixedClock;
    let supported = FixedSupport(ShellPathSupport::Supported);
    let unsupported = FixedSupport(ShellPathSupport::Unsupported);
    let inconclusive = FixedSupport(ShellPathSupport::Inconclusive);
    assert_eq!(
        CodexConfigurator::with_capability(&files, &clock, &supported).warnings(),
        Vec::<String>::new()
    );
    assert!(
        CodexConfigurator::with_capability(&files, &clock, &unsupported).warnings()[0]
            .contains("does not support")
    );
    assert!(
        CodexConfigurator::with_capability(&files, &clock, &inconclusive).warnings()[0]
            .contains("could not confirm")
    );
}
