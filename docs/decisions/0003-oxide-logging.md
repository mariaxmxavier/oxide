# 0003: Oxide logging layout and schema

Status: accepted, 2026-12-04

## Context
Evidence that Sill actually runs for each agent is required (Claude Code silently falls back to Git Bash on a bad path). Logs must be portable, append-only, and separate by concern.

## Decision
Runtime root `~/.oxide/logs` (override `--log-dir` for `oxide-shell`, `-LogDir` for PowerShell). JSON Lines, UTF-8, one object per line, append-only, no locking, write errors never change command results.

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
No secrets, tokens, or environment dumps are logged; argv may contain command text, so the tree is user-private (`%USERPROFILE%` ACL). No rotation in Phase 01 (documented gap). Ambiguous outcomes are logged as such, never as success.
