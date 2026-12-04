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
```

- `shell/sill/invocations.jsonl` is written by Sill via `SILL_TRACE` (user env, set by bootstrap). Start: `{"pid","cwd","argv","ts","event":"start"}`; exit: `{"ts","pid","event":"exit","exit_code","duration_ms"}`. `ts` is RFC3339 UTC. Original fields unchanged; a start with no exit means killed or still running.
- `oxide/*.jsonl` written by `oxide-shell` and `Install-Oxide.ps1`: `{"ts","component","command","outcome","detail"}`.
- Other files are reserved for adapters (process tree samples, agent tool-call mirrors); creating the empty files at install keeps the layout stable.
- Development evidence is separate: each component keeps `log/tests.md` and `log/comparison.md` in the repository.

## Consequences
No secrets, tokens, or environment dumps are logged; argv may contain command text, so the tree is user-private (`%USERPROFILE%` ACL). Rotation retains three backups per stream. A concurrent Sill invocation can trigger rotation between another invocation's start and exit records. Ambiguous outcomes are logged as such, never as success.
