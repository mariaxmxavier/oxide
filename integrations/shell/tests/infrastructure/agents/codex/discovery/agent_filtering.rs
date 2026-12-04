use super::*;

#[test]
fn claude_is_not_probed_here() {
    assert_eq!(CodexCli.installed_version(Agent::Claude), None);
}
