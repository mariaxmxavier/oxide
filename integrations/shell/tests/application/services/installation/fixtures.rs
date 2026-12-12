use std::cell::RefCell;

use crate::application::ports::discovery::{
    AgentLocator, DiscoveredShell, DiscoveryError, ShellLocator,
};
use crate::domain::commands::Agent;
use crate::domain::environment::ShellPath;

pub(super) struct FakeLocator(pub(super) Result<DiscoveredShell, DiscoveryError>);

impl ShellLocator for FakeLocator {
    fn locate(&self) -> Result<DiscoveredShell, DiscoveryError> {
        self.0.clone()
    }
}

#[derive(Default)]
pub(super) struct FakeAgents {
    pub(super) asked: RefCell<Vec<Agent>>,
}

impl AgentLocator for FakeAgents {
    fn installed_version(&self, agent: Agent) -> Option<String> {
        self.asked.borrow_mut().push(agent);
        Some("codex-cli 0.173.0".to_owned())
    }
}

pub(super) fn discovered() -> DiscoveredShell {
    DiscoveredShell {
        path: ShellPath::new(std::env::temp_dir().join("bash.exe"))
            .unwrap_or_else(|error| unreachable!("{error}")),
        version: "brush 0.6.4".to_owned(),
        source: "installed".to_owned(),
    }
}
