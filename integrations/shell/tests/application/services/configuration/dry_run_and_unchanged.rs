use super::super::ConfigurationService;
use super::fixtures::*;
use crate::domain::commands::DryRun;
use std::path::Path;

#[test]
fn dry_run_plans_without_applying() {
    let configurator = FakeConfigurator::new(true);
    let outcome = ConfigurationService::new(&configurator)
        .run(&shell("bash.exe"), Path::new("home"), DryRun::new(true))
        .unwrap_or_else(|error| unreachable!("{error}"));
    assert_eq!(configurator.applied.get(), 0);
    assert!(outcome.plan.status.changed());
    assert_eq!(outcome.backup, None);
}

#[test]
fn unchanged_plan_is_not_applied() {
    let configurator = FakeConfigurator::new(false);
    let outcome = ConfigurationService::new(&configurator)
        .run(&shell("bash.exe"), Path::new("home"), DryRun::new(false))
        .unwrap_or_else(|error| unreachable!("{error}"));
    assert_eq!(configurator.applied.get(), 0);
    assert_eq!(outcome.backup, None);
}
