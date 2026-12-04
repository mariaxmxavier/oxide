# 0003: Oxide logging layout and schema

Status: accepted, 2026-12-04

## Context
Evidence that Sill actually runs for each agent is required (Claude Code silently falls back to Git Bash on a bad path). Logs must be portable, append-only, and separate by concern.

## Decision
Runtime root `~/.oxide/logs` (override `--log-dir` for `oxide-shell`, `-LogDir` for PowerShell). JSON Lines, UTF-8, one object per line, append-only, no locking, write errors never change command results.

Oxide-owned JSONL appenders rotate before an append when the active file is at least 5 MiB. The active file is renamed to `<name>.1`. Existing backups move up one slot, and `<name>.3` is discarded. This applies to the Rust `oxide` and `oxide-shell` writers and the PowerShell configuration writer. Concurrent writers can interleave rotation and appends. A rotation error produces a warning and the writer still attempts the append. The pinned Sill writer applies the same threshold and retention to `shell/sill/invocations.jsonl` at invocation start. It still attempts to write the trace if rotation fails.

```
agents/{claude,codex}/{tool-calls,errors}.jsonl
shell/sill/{invocations,processes,execution,errors}.jsonl
oxide/{installation,configuration,runtime}.jsonl
sessions/<agent>/<session-id>/shell/sill/invocations.jsonl                          (per-session traces)
sessions/<agent>/<session-id>/agents/<seg1>/agents/<seg2>/.../shell/sill/invocations.jsonl (subagents, nested)
```

- `shell/sill/invocations.jsonl` is written by Sill via `SILL_TRACE` (user env, set by bootstrap). Start: `{"pid","cwd","argv","ts","event":"start"}`; exit: `{"ts","pid","event":"exit","exit_code","duration_ms"}`. `ts` is RFC3339 UTC. Original fields unchanged; a start with no exit means killed or still running.
- Per-session traces (extension, 2026-12-04): when the agent exposes a session id, Sill writes the same `invocations.jsonl` records under `sessions/<agent>/<session-id>/shell/sill/invocations.jsonl`, where `<agent>` is `claude` or `codex`.
- Recursive agent layout: `SILL_AGENT_PATH` names the chain of agent ids below the session, as a `/`-separated list. The trace path is `sessions/<agent>/<session-id>/agents/<seg1>/agents/<seg2>/.../shell/sill/invocations.jsonl`. Each segment is sanitized to `[A-Za-z0-9._-]` (other characters become `_`, at most 128 characters); empty and dot-only segments (`.`, `..`, `...`) are dropped. With no session id the flat `SILL_TRACE` file is used unchanged. `SILL_PARENT_SESSION_ID` is kept for compatibility: it becomes the root session and the native session id becomes the first agent segment. Records carry `agent_path` when it is set.
- Claude: `oxide-shell hook claude-pre-tool-use` is a `PreToolUse` hook for `Bash`, registered in `~/.claude/settings.json` by `oxide-shell configure claude`. It reads the hook JSON on stdin. For `tool_name` `Bash` with a non-empty `agent_id`, it returns `hookSpecificOutput` `{hookEventName: "PreToolUse", updatedInput}`, where `updatedInput` is the original `tool_input` with `command` replaced by `export SILL_AGENT_PATH='<chain>'; <command>`. `<chain>` is the inherited `SILL_AGENT_PATH` (if any) plus the sanitized `agent_id`. Any other input, or invalid JSON, produces no output and exit code 0. The hook never blocks a tool call. Only `tool_name`, `agent_id` and `tool_input` are read; no other hook input is logged.
- Codex: the session is `CODEX_SESSION_ID`. When `CODEX_THREAD_ID` is set and differs from it, it is appended to the chain as a segment. No parent-thread variable was found for Codex, so the chain holds only the thread id. The Claude hook sees the subagent's own `agent_id` and no parent id, so a nested Claude chain is built only from an inherited `SILL_AGENT_PATH`.
- Configuration: `oxide-shell configure claude` merges the hook entry (matcher `Bash`, command `~/.oxide/bin/oxide-shell.exe hook claude-pre-tool-use`) into `~/.claude/settings.json` under `hooks.PreToolUse`. The merge keeps other hooks and settings and is idempotent. The previous file is copied to `settings.json.oxide-bak-<timestamp>` before a change. `--dry-run` writes nothing. Oxide has no command that removes the entry; removal is manual (see README). Rotation and retention are the same as the flat file. Sill derives the routing from `SILL_TRACE`, which must end in `shell/sill/invocations.jsonl`.
- `oxide/*.jsonl` written by `oxide-shell` and `Install-Oxide.ps1`: `{"ts","component","command","outcome","detail"}`.
- Other files are reserved for adapters (process tree samples, agent tool-call mirrors); creating the empty files at install keeps the layout stable.
- Development evidence is separate: each component keeps `log/tests.md` and `log/comparison.md` in the repository.

## Consequences
No secrets, tokens, or environment dumps are logged; argv may contain command text, so the tree is user-private (`%USERPROFILE%` ACL). Rotation retains three backups per stream. A concurrent Sill invocation can trigger rotation between another invocation's start and exit records. Ambiguous outcomes are logged as such, never as success.
