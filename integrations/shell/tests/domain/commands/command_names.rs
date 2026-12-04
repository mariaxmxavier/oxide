use super::super::CommandKind;

#[test]
fn command_names_match_cli_contract() {
    assert_eq!(CommandKind::Discover.name(), "discover");
    assert_eq!(CommandKind::ConfigureCodex.name(), "configure codex");
    assert_eq!(CommandKind::ConfigureClaude.name(), "configure claude");
    assert_eq!(CommandKind::Verify.name(), "verify");
}
