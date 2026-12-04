use super::super::ConfigurationService;
use super::fixtures::*;
use crate::application::ports::configuration::ConfigurationError;
use crate::domain::commands::DryRun;
use std::path::Path;

#[test]
fn plan_errors_stop_before_apply() {
    let configurator = FakeConfigurator::new(true);
    let result = ConfigurationService::new(&configurator).run(
        &shell("sh.exe"),
        Path::new("home"),
        DryRun::new(false),
    );
    assert!(matches!(result, Err(ConfigurationError::InvalidShell(_))));
    assert_eq!(configurator.applied.get(), 0);
}

#[test]
fn apply_errors_are_returned() {
    let mut configurator = FakeConfigurator::new(true);
    configurator.fail_apply = true;
    let result = ConfigurationService::new(&configurator).run(
        &shell("bash.exe"),
        Path::new("home"),
        DryRun::new(false),
    );
    let message = result.err().map(|error| error.to_string());
    assert_eq!(message.as_deref(), Some("config.toml: read-only"));
}
