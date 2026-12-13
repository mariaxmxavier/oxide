//! Unit tests for the Claude Code Bash hook. Rewriting is injected, so no test runs `rtk`.

use std::cell::Cell;

use super::*;

/// Rewriter that records each call and answers with a fixed result.
struct Fixed {
    answer: Option<String>,
    calls: Cell<usize>,
}

impl Fixed {
    fn new(answer: Option<&str>) -> Self {
        Self {
            answer: answer.map(str::to_owned),
            calls: Cell::new(0),
        }
    }
}

impl CommandRewriter for Fixed {
    fn rewrite(&self, _command: &str) -> Option<String> {
        self.calls.set(self.calls.get() + 1);
        self.answer.clone()
    }
}

fn bash(command: &str, agent_id: Option<&str>) -> String {
    let mut payload = json!({
        "tool_name": "Bash",
        "tool_input": { "command": command, "description": "test" },
    });
    if let Some(id) = agent_id {
        payload["agent_id"] = json!(id);
    }
    payload.to_string()
}

fn parse(response: &str) -> Value {
    // A response that is not JSON becomes an object holding the raw text, so the assertion that
    // follows fails with the response in view instead of panicking here.
    serde_json::from_str(response).unwrap_or_else(|_| json!({ "unparsed": response }))
}

#[test]
fn a_main_thread_bash_call_is_rewritten_without_an_agent_export() {
    let rewriter = Fixed::new(Some("rtk git status"));
    let response =
        respond(bash("git status", None).as_bytes(), None, &rewriter).unwrap_or_default();
    let value = parse(&response);
    assert_eq!(rewriter.calls.get(), 1);
    assert_eq!(
        value["hookSpecificOutput"]["hookEventName"],
        json!("PreToolUse")
    );
    assert_eq!(
        value["hookSpecificOutput"]["updatedInput"]["command"],
        json!("rtk git status")
    );
    assert_eq!(
        value["hookSpecificOutput"]["updatedInput"]["description"],
        json!("test")
    );
    assert_eq!(
        value["systemMessage"],
        json!("RTK: git status -> rtk git status")
    );
    assert!(
        value
            .get("hookSpecificOutput")
            .and_then(|h| h.get("permissionDecision"))
            .is_none()
    );
}

#[test]
fn a_subagent_call_gets_the_export_on_the_rewritten_command() {
    let rewriter = Fixed::new(Some("rtk ls"));
    let response = respond(
        bash("ls", Some("sub")).as_bytes(),
        Some("parent"),
        &rewriter,
    )
    .unwrap_or_default();
    let value = parse(&response);
    assert_eq!(
        value["hookSpecificOutput"]["updatedInput"]["command"],
        json!("export OXIDE_AGENT_PATH='parent/sub'; rtk ls")
    );
    assert_eq!(value["systemMessage"], json!("RTK: ls -> rtk ls"));
}

#[test]
fn a_subagent_call_without_a_rewrite_still_gets_the_export_and_no_message() {
    let rewriter = Fixed::new(None);
    let response = respond(bash("ls", Some("sub")).as_bytes(), None, &rewriter).unwrap_or_default();
    let value = parse(&response);
    assert_eq!(
        value["hookSpecificOutput"]["updatedInput"]["command"],
        json!("export OXIDE_AGENT_PATH='sub'; ls")
    );
    assert!(value.get("systemMessage").is_none());
}

#[test]
fn nothing_to_change_prints_nothing() {
    let rewriter = Fixed::new(None);
    assert_eq!(respond(bash("ls", None).as_bytes(), None, &rewriter), None);
    assert_eq!(
        respond(bash("ls", Some("")).as_bytes(), None, &rewriter),
        None
    );
}

#[test]
fn other_tools_and_unusable_input_print_nothing() {
    let rewriter = Fixed::new(Some("rtk ls"));
    let edit = json!({"tool_name": "Edit", "tool_input": {"command": "ls"}}).to_string();
    assert_eq!(respond(edit.as_bytes(), None, &rewriter), None);
    assert_eq!(respond(&b"{ broken"[..], None, &rewriter), None);
    let no_command = json!({"tool_name": "Bash", "tool_input": {}}).to_string();
    assert_eq!(respond(no_command.as_bytes(), None, &rewriter), None);
    assert_eq!(rewriter.calls.get(), 0);
}

#[test]
fn a_closure_can_be_the_rewriter() {
    let rewriter = |command: &str| Some(format!("rtk {command}"));
    let response = respond(bash("ls", None).as_bytes(), None, &rewriter).unwrap_or_default();
    assert_eq!(
        parse(&response)["hookSpecificOutput"]["updatedInput"]["command"],
        json!("rtk ls")
    );
}

#[test]
fn long_commands_are_clipped_in_the_system_message() {
    let long = "a".repeat(200);
    let rewritten = format!("rtk {long}");
    let rewriter = Fixed::new(Some(&rewritten));
    let response = respond(bash(&long, None).as_bytes(), None, &rewriter).unwrap_or_default();
    let message = parse(&response)["systemMessage"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    // The rewritten side starts with "rtk " so only 116 of its `a` characters fit.
    let expected = format!("RTK: {}... -> rtk {}...", "a".repeat(120), "a".repeat(116));
    assert_eq!(message, expected);
}
