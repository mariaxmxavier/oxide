use super::super::InstallationService;
use super::fixtures::*;
use crate::domain::commands::Agent;

#[test]
fn discover_reports_shell_and_codex_version() {
    let locator = FakeLocator(Ok(discovered()));
    let agents = FakeAgents::default();
    let report = InstallationService::new(&locator, &agents)
        .discover()
        .unwrap_or_else(|error| unreachable!("{error}"));
    assert_eq!(report.shell, discovered());
    assert_eq!(report.codex_version.as_deref(), Some("codex-cli 0.173.0"));
    assert_eq!(*agents.asked.borrow(), vec![Agent::Codex]);
}
