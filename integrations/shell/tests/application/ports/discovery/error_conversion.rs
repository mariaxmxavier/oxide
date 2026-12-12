use super::super::DiscoveryError;
use crate::application::ports::execution::ExecutionError;
#[test]
fn spawn_failures_become_probe_errors() {
    let error = DiscoveryError::from(ExecutionError::Spawn {
        shell: "C:/brush/bash.exe".to_owned(),
        reason: "not found".to_owned(),
    });
    assert_eq!(
        error,
        DiscoveryError::Probe("failed to start C:/brush/bash.exe: not found".to_owned())
    );
}
