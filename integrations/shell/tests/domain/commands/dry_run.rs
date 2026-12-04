use super::super::DryRun;

#[test]
fn dry_run_reports_its_flag() {
    assert!(DryRun::new(true).is_enabled());
    assert!(!DryRun::new(false).is_enabled());
}
