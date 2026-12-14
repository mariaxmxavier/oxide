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
    let rewriter = Fixed::new(Some("rtk git status"));
    let response = respond(
        bash("git status", Some("sub")).as_bytes(),
        Some("parent"),
        &rewriter,
    )
    .unwrap_or_default();
    let value = parse(&response);
    assert_eq!(
        value["hookSpecificOutput"]["updatedInput"]["command"],
        json!("export OXIDE_AGENT_PATH='parent/sub'; rtk git status")
    );
    assert_eq!(
        value["systemMessage"],
        json!("RTK: git status -> rtk git status")
    );
}

#[test]
fn a_command_the_shell_runs_in_process_is_not_rewritten_to_an_external_rtk_call() {
    // `ls`, `cat` and `head` are Oxide shell builtins: `rtk ls` would look for an `ls` program
    // on PATH, find none, and fail.
    for command in [
        "ls -la /c/repos",
        "cat notes.txt | head -5",
        "cd src && ls",
        "git status; wc -l x",
        "FOO=1 ls",
    ] {
        let rewriter = Fixed::new(Some("rtk anything"));
        assert_eq!(
            respond(bash(command, None).as_bytes(), None, &rewriter),
            None,
            "{command}"
        );
    }
}

#[test]
fn an_external_command_is_still_rewritten() {
    for command in ["git status", "cargo test 2>&1", "rg foo && git log"] {
        let rewriter = Fixed::new(Some("rtk x"));
        let response = respond(bash(command, None).as_bytes(), None, &rewriter);
        assert!(response.is_some(), "{command}");
    }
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
    let response =
        respond(bash("git status", None).as_bytes(), None, &rewriter).unwrap_or_default();
    assert_eq!(
        parse(&response)["hookSpecificOutput"]["updatedInput"]["command"],
        json!("rtk git status")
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

/// Rewriter that also reports the directory of the tool its rewrite runs.
struct WithDir {
    answer: &'static str,
    dir: Option<PathBuf>,
}

impl CommandRewriter for WithDir {
    fn rewrite(&self, _command: &str) -> Option<String> {
        Some(self.answer.to_owned())
    }

    fn tool_dir(&self) -> Option<PathBuf> {
        self.dir.clone()
    }
}

const RTK_DIR: &str = r"C:\Users\dudax\AppData\Local\Oxide\rtk\1.3.0";

fn with_rtk_dir() -> WithDir {
    WithDir {
        answer: "rtk git status",
        dir: Some(PathBuf::from(RTK_DIR)),
    }
}

fn command_of(response: &str) -> String {
    parse(response)["hookSpecificOutput"]["updatedInput"]["command"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn a_rewrite_whose_tool_dir_is_off_path_gets_a_path_export() {
    let response = respond_with_path(
        bash("git status", None).as_bytes(),
        None,
        &with_rtk_dir(),
        Some(r"C:\Windows"),
    )
    .unwrap_or_default();
    assert_eq!(
        command_of(&response),
        format!(
            r#"export PATH="/c/Users/dudax/AppData/Local/Oxide/rtk/1.3.0:$PATH"; rtk git status"#
        )
    );
    assert_eq!(
        parse(&response)["systemMessage"],
        json!("RTK: git status -> rtk git status")
    );
}

#[test]
fn a_rewrite_whose_tool_dir_is_already_on_path_gets_no_path_export() {
    // Forward slashes, another case and a trailing separator name the same directory.
    let path = r"c:/users/dudax/appdata/local/oxide/rtk/1.3.0\;C:\Windows";
    let response = respond_with_path(
        bash("git status", None).as_bytes(),
        None,
        &with_rtk_dir(),
        Some(path),
    )
    .unwrap_or_default();
    assert_eq!(command_of(&response), "rtk git status");
}

#[test]
fn a_subagent_gets_the_agent_export_before_the_path_export() {
    let response = respond_with_path(
        bash("git status", Some("sub")).as_bytes(),
        None,
        &with_rtk_dir(),
        Some(r"C:\Windows"),
    )
    .unwrap_or_default();
    assert_eq!(
        command_of(&response),
        format!(
            r#"export OXIDE_AGENT_PATH='sub'; export PATH="/c/Users/dudax/AppData/Local/Oxide/rtk/1.3.0:$PATH"; rtk git status"#
        )
    );
}

#[test]
fn an_unquotable_tool_dir_drops_the_rewrite_and_keeps_the_agent_export() {
    let rewriter = WithDir {
        answer: "rtk ls",
        dir: Some(PathBuf::from(r"C:\a$b")),
    };
    assert_eq!(
        respond_with_path(
            bash("ls", None).as_bytes(),
            None,
            &rewriter,
            Some(r"C:\Windows")
        ),
        None
    );
    let response = respond_with_path(
        bash("ls", Some("sub")).as_bytes(),
        None,
        &rewriter,
        Some(r"C:\Windows"),
    )
    .unwrap_or_default();
    assert_eq!(command_of(&response), "export OXIDE_AGENT_PATH='sub'; ls");
    assert!(parse(&response).get("systemMessage").is_none());
}

#[test]
fn a_rewrite_without_a_tool_dir_is_used_as_is() {
    let rewriter = Fixed::new(Some("rtk git status"));
    let response = respond_with_path(
        bash("git status", None).as_bytes(),
        None,
        &rewriter,
        Some(r"C:\Windows"),
    )
    .unwrap_or_default();
    assert_eq!(command_of(&response), "rtk git status");
}
