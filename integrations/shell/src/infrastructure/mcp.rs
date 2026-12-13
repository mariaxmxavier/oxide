//! Minimal MCP stdio server (JSON-RPC 2.0, newline-delimited) that exposes one `bash` tool,
//! registered in Codex as the `oxide-bash` server.
//!
//! Supported: `initialize`, `notifications/*` (no reply), `ping`, `tools/list`, `tools/call`.

pub mod bash;

use std::io::{self, BufRead, Write};
use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};

use self::bash::{MAX_TIMEOUT_MS, execute};
use crate::infrastructure::agents::claude::hook::CommandRewriter;
use crate::infrastructure::agents::codex::shell_doctor;

/// Protocol revision answered when the client does not name one.
const DEFAULT_PROTOCOL: &str = "2025-06-18";
/// Server name reported in `initialize`.
const SERVER_NAME: &str = "oxide-bash";
/// Name of the single tool.
const TOOL_NAME: &str = "bash";
const PARSE_ERROR: i64 = -32700;
const INVALID_PARAMS: i64 = -32602;
const METHOD_NOT_FOUND: i64 = -32601;

/// Serves requests line by line until input ends.
///
/// # Errors
/// Returns an I/O error when reading input or writing a response fails.
pub fn serve(
    input: impl BufRead,
    mut output: impl Write,
    oxide_home: &Path,
    rewriter: &dyn CommandRewriter,
) -> io::Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(response) = handle_line(&line, oxide_home, rewriter) {
            writeln!(output, "{response}")?;
            output.flush()?;
        }
    }
    Ok(())
}

/// Handles one JSON-RPC message. Returns `None` for notifications, which get no reply.
#[must_use]
pub fn handle_line(line: &str, oxide_home: &Path, rewriter: &dyn CommandRewriter) -> Option<Value> {
    let Ok(message) = serde_json::from_str::<Value>(line) else {
        return Some(error_response(&Value::Null, PARSE_ERROR, "parse error"));
    };
    let id = message.get("id")?.clone();
    let method = message.get("method").and_then(Value::as_str).unwrap_or("");
    let params = message.get("params");
    let result = match method {
        "initialize" => Ok(initialize_result(params)),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": [tool_schema()]})),
        "tools/call" => call_tool(params, oxide_home, rewriter),
        other => Err((METHOD_NOT_FOUND, format!("method not found: {other}"))),
    };
    Some(match result {
        Ok(value) => json!({"jsonrpc": "2.0", "id": id, "result": value}),
        Err((code, text)) => error_response(&id, code, &text),
    })
}

fn error_response(id: &Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

fn initialize_result(params: Option<&Value>) -> Value {
    let protocol = params
        .and_then(|p| p.get("protocolVersion"))
        .and_then(Value::as_str)
        .unwrap_or(DEFAULT_PROTOCOL);
    json!({
        "protocolVersion": protocol,
        "capabilities": {"tools": {}},
        "serverInfo": {"name": SERVER_NAME, "version": env!("CARGO_PKG_VERSION")},
    })
}

fn tool_schema() -> Value {
    json!({
        "name": TOOL_NAME,
        "description": "Run a command with Oxide bash (bash.exe -c). Use this instead of the \
                        default shell for Bash commands.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "command": {"type": "string", "description": "Command line to run"},
                "workdir": {"type": "string", "description": "Working directory (optional)"},
                "timeout_ms": {
                    "type": "integer",
                    "minimum": 1,
                    "maximum": MAX_TIMEOUT_MS,
                    "default": MAX_TIMEOUT_MS,
                },
            },
            "required": ["command"],
        },
    })
}

fn call_tool(
    params: Option<&Value>,
    oxide_home: &Path,
    rewriter: &dyn CommandRewriter,
) -> Result<Value, (i64, String)> {
    let name = params.and_then(|p| p.get("name")).and_then(Value::as_str);
    if name != Some(TOOL_NAME) {
        return Err((
            INVALID_PARAMS,
            format!("unknown tool: {}", name.unwrap_or("")),
        ));
    }
    let arguments = params
        .and_then(|p| p.get("arguments"))
        .cloned()
        .unwrap_or_else(|| json!({}));
    let command = arguments
        .get("command")
        .and_then(Value::as_str)
        .filter(|c| !c.trim().is_empty())
        .ok_or((
            INVALID_PARAMS,
            "command must be a non-empty string".to_owned(),
        ))?;
    let workdir = arguments
        .get("workdir")
        .and_then(Value::as_str)
        .map(Path::new);
    let timeout_ms = arguments
        .get("timeout_ms")
        .and_then(Value::as_u64)
        .unwrap_or(MAX_TIMEOUT_MS)
        .clamp(1, MAX_TIMEOUT_MS);

    let outcome = match shell_doctor::active_bash(oxide_home) {
        Some(bash) => execute(
            &bash,
            command,
            workdir,
            Duration::from_millis(timeout_ms),
            rewriter,
        ),
        None => bash::BashOutcome {
            text: "no active Oxide release: run oxide install".to_owned(),
            is_error: true,
        },
    };
    Ok(json!({
        "content": [{"type": "text", "text": outcome.text}],
        "isError": outcome.is_error,
    }))
}

#[cfg(test)]
#[path = "../../tests/infrastructure/mcp_server/mod.rs"]
mod tests;
