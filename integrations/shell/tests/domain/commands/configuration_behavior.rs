use super::super::{Agent, CommandKind};

#[test]
fn configure_commands_name_their_agent() {
    assert_eq!(CommandKind::ConfigureCodex.agent(), Some(Agent::Codex));
    assert_eq!(CommandKind::ConfigureClaude.agent(), Some(Agent::Claude));
    assert_eq!(CommandKind::Discover.agent(), None);
    assert_eq!(CommandKind::Verify.agent(), None);
}

#[test]
fn only_codex_configuration_writes_files() {
    assert!(CommandKind::ConfigureCodex.writes_configuration());
    assert!(!CommandKind::ConfigureClaude.writes_configuration());
    assert!(!CommandKind::Discover.writes_configuration());
    assert!(!CommandKind::Verify.writes_configuration());
}
