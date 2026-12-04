use super::super::Agent;

#[test]
fn agent_names_are_lowercase_cli_names() {
    assert_eq!(Agent::Codex.name(), "codex");
    assert_eq!(Agent::Claude.name(), "claude");
}
