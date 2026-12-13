//! Protocol tests for the `oxide-bash` MCP server: framing, methods, errors and the
//! no-active-release path. No test starts a real bash.

use super::*;
use std::error::Error;
use std::path::PathBuf;

type TestResult = Result<(), Box<dyn Error>>;

struct NoRewrite;

impl CommandRewriter for NoRewrite {
    fn rewrite(&self, _command: &str) -> Option<String> {
        None
    }
}

fn missing_home() -> PathBuf {
    std::env::temp_dir().join("oxide-bash-mcp-test-no-such-home")
}

fn call(line: &str) -> Option<Value> {
    handle_line(line, &missing_home(), &NoRewrite)
}

#[test]
fn initialize_answers_with_tools_capability_and_server_name() -> TestResult {
    let response = call(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05"}}"#)
        .ok_or("initialize replies")?;
    assert_eq!(response["id"], 1);
    assert_eq!(response["result"]["protocolVersion"], "2024-11-05");
    assert_eq!(response["result"]["capabilities"]["tools"], json!({}));
    assert_eq!(response["result"]["serverInfo"]["name"], "oxide-bash");
    Ok(())
}

#[test]
fn notifications_get_no_reply() {
    assert_eq!(
        call(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#),
        None
    );
}

#[test]
fn ping_returns_an_empty_result() -> TestResult {
    let response = call(r#"{"jsonrpc":"2.0","id":"p","method":"ping"}"#).ok_or("ping replies")?;
    assert_eq!(response["id"], "p");
    assert_eq!(response["result"], json!({}));
    Ok(())
}

#[test]
fn tools_list_exposes_one_bash_tool_with_command_required() -> TestResult {
    let response =
        call(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#).ok_or("list replies")?;
    let tools = response["result"]["tools"]
        .as_array()
        .ok_or("tools array")?;
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0]["name"], "bash");
    assert_eq!(tools[0]["inputSchema"]["required"], json!(["command"]));
    assert_eq!(
        tools[0]["inputSchema"]["properties"]["timeout_ms"]["maximum"],
        MAX_TIMEOUT_MS
    );
    Ok(())
}

#[test]
fn bash_call_without_active_release_is_a_tool_error() -> TestResult {
    let line = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"bash","arguments":{"command":"echo hi"}}}"#;
    let response = call(line).ok_or("call replies")?;
    assert_eq!(response["result"]["isError"], true);
    let text = response["result"]["content"][0]["text"]
        .as_str()
        .ok_or("text")?;
    assert!(text.contains("no active Oxide release"), "{text}");
    Ok(())
}

#[test]
fn unknown_tool_and_empty_command_are_invalid_params() -> TestResult {
    let unknown = r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"zsh","arguments":{"command":"ls"}}}"#;
    assert_eq!(call(unknown).ok_or("replies")?["error"]["code"], -32602);
    let empty = r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"bash","arguments":{"command":"  "}}}"#;
    assert_eq!(call(empty).ok_or("replies")?["error"]["code"], -32602);
    Ok(())
}

#[test]
fn unknown_method_and_malformed_json_return_errors() -> TestResult {
    let unknown = call(r#"{"jsonrpc":"2.0","id":6,"method":"resources/list"}"#).ok_or("replies")?;
    assert_eq!(unknown["error"]["code"], -32601);
    let malformed = call("{not json").ok_or("replies")?;
    assert_eq!(malformed["error"]["code"], -32700);
    assert_eq!(malformed["id"], Value::Null);
    Ok(())
}

#[test]
fn serve_writes_one_line_per_reply_and_skips_blank_lines() -> TestResult {
    let input = concat!(
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n",
        "\n",
        "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"ping\"}\n",
    );
    let mut output = Vec::new();
    serve(input.as_bytes(), &mut output, &missing_home(), &NoRewrite)?;
    let text = String::from_utf8(output)?;
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    assert!(lines[1].contains("\"id\":2"));
    Ok(())
}
