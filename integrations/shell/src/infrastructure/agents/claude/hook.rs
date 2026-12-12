//! Claude Code `PreToolUse` hook: tags Bash calls made inside a subagent.
//!
//! The hook never blocks a tool call. Input it cannot use produces no output
//! and exit code 0, which Claude Code treats as "no decision".

use std::io::Read;

use serde_json::{Map, Value, json};

use crate::domain::agent_path::{chain, export_prefixed};

/// Largest hook payload read; anything beyond is ignored.
const MAX_INPUT_BYTES: u64 = 1 << 20;

/// Returns the JSON response for one hook payload, or `None` for no output.
///
/// Only `Bash` calls with a non-empty `agent_id` are rewritten. The rewritten
/// command exports `OXIDE_AGENT_PATH` as the inherited chain plus `agent_id`.
#[must_use]
pub fn respond(input: impl Read, inherited: Option<&str>) -> Option<String> {
    let mut text = String::new();
    input.take(MAX_INPUT_BYTES).read_to_string(&mut text).ok()?;
    let payload: Value = serde_json::from_str(&text).ok()?;
    if payload.get("tool_name")?.as_str()? != "Bash" {
        return None;
    }
    let agent_id = payload.get("agent_id")?.as_str()?;
    if agent_id.is_empty() {
        return None;
    }
    let tool_input = payload.get("tool_input")?.as_object()?;
    let command = tool_input.get("command")?.as_str()?;
    let path = chain(inherited, agent_id)?;
    let mut updated: Map<String, Value> = tool_input.clone();
    updated.insert(
        "command".to_owned(),
        Value::String(export_prefixed(&path, command)),
    );
    let response = json!({
        "hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "updatedInput": updated,
        }
    });
    serde_json::to_string(&response).ok()
}
