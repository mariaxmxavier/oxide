use super::super::InstallationService;
use super::fixtures::*;
use crate::application::ports::discovery::DiscoveryError;

#[test]
fn discovery_errors_pass_through_without_agent_probe() {
    let error = DiscoveryError::VersionMismatch {
        path: "C:\\x\\bash.exe".to_owned(),
        expected: "0.6.4".to_owned(),
        actual: "GNU bash, version 5.2".to_owned(),
    };
    let locator = FakeLocator(Err(error.clone()));
    let agents = FakeAgents::default();
    let result = InstallationService::new(&locator, &agents).discover();
    assert_eq!(result, Err(error));
    assert!(agents.asked.borrow().is_empty());
}
