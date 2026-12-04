use super::super::ConfigurationService;
use super::fixtures::*;
use crate::domain::commands::DryRun;
use std::path::Path;

#[test]
fn changed_plan_is_applied_once_and_reports_backup() {
    let configurator = FakeConfigurator::new(true);
    let outcome = ConfigurationService::new(&configurator)
        .run(&shell("bash.exe"), Path::new("home"), DryRun::new(false))
        .unwrap_or_else(|error| unreachable!("{error}"));
    assert_eq!(configurator.applied.get(), 1);
    assert!(outcome.backup.is_some());
}
