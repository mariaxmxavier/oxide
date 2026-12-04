---
type: Guide
title: "Codex harness"
description: "The Codex user home is `$CODEX_HOME`, or `~/.codex` when that variable is unset."
resource: /ai/harnesses/codex/README.md
---

# Codex harness

The Codex user home is `$CODEX_HOME`, or `~/.codex` when that variable is unset. Its managed image is
declared in [`harness.toml`](harness.toml). The reconciler keeps only declared behavior entries and
the runtime state in `[runtime].keep`; other entries are moved to a recoverable backup outside the
Codex home.

Hook command schemas are vendored from OpenAI Codex's
[`codex-rs/hooks/schema/generated`](https://github.com/openai/codex/tree/main/codex-rs/hooks/schema/generated).
Their exact release tag is recorded in [`schemas/VERSION`](schemas/VERSION) and `schemas/source.json`.
`bun run sync:codex-hook-schemas` updates them from the latest stable GitHub release, or from a
specified tag such as `bun run sync:codex-hook-schemas rust-v0.169.0`. The checked-in set can be
compared with `bun run check:codex-hook-schemas`, which requires network access to GitHub.

| Source | Installed as | Mode |
|---|---|---|
| `ai/harnesses/codex/config.toml` | `$CODEX_HOME/config.toml` | regenerated copy |
| `ai/shared/instructions/AGENTS.md` | `$CODEX_HOME/AGENTS.md` (global instructions) | file link |
| `ai/harnesses/codex/hooks.json` | `$CODEX_HOME/hooks.json` | regenerated copy |
| `ai/shared/hooks/` | `$CODEX_HOME/hooks/` | directory link |
| `ai/harnesses/codex/hooks/` | `$CODEX_HOME/hook-adapters/dotfiles/` | directory link |
| `ai/harnesses/codex/agents/` | `$CODEX_HOME/agents/dotfiles/` | directory link |
| each `ai/shared/skills/<name>/` | `$HOME/.agents/skills/<name>/` | child directory link |

`config.toml` and `hooks.json` are copies so Codex runtime state stays outside the checkout. If either
copy is edited, `dotfiles codex apply` backs up the drifted file and restores the committed version.

Agents: each `ai/harnesses/codex/agents/<name>.toml` is generated from the portable name, description
and instructions of [`ai/shared/agents/<name>.md`](../../shared/agents/) by
`bun run render:codex-agents`; `bun run check:codex-agents` reports stale generated files. An agent
opts out of a harness with frontmatter `metadata: { harnesses: [claude] }` (no field: every harness),
and gets no Codex TOML. `repo-reviewer` is Claude-only: its read-only limit is a Claude tool list, and
a Codex custom agent has no tool allowlist, and `sandbox_mode` in its TOML does not override the
parent session's sandbox; instructions that ask for no edits do not create a read-only sandbox
([Codex subagents](https://learn.chatgpt.com/docs/agent-configuration/subagents)). So the folder may
hold only its README.

## Hooks *(rendered)*

[`hooks.json`](hooks.json) is rendered from the `codex:` matchers in
[`ai/shared/hooks/inventory.yaml`](../../shared/hooks/inventory.yaml) by `bun run render:codex-hooks`;
`bun run check:codex-hooks` fails when it is stale. Do not edit it by hand.

Every entry runs [`hooks/run.mjs`](hooks/run.mjs) `<id>` from `$CODEX_HOME/hook-adapters/dotfiles/`:
`command` resolves the home through Node for POSIX shells, `commandWindows` through `cmd.exe`. The
adapter runs the shared check `ai/shared/hooks/checks/<id>.mjs` and emits Codex's dialect: a
`PreToolUse` deny as `permissionDecision: "deny"`, a block on `PostToolUse`, `UserPromptSubmit`,
`Stop` and `SubagentStop` as `decision: "block"`, and non-blank `additionalContext` on
`SessionStart`, `UserPromptSubmit`, `PostToolUse` and `SubagentStart`. It never emits `ask`, a bare
`allow` or blank context, which Codex rejects. Errors and malformed input go to stderr and allow the
call. Review and trust each new registration in Codex's `/hooks` view.

| id | Event | Matcher | Does |
|---|---|---|---|
| `harness-session-start` | SessionStart | `startup\|resume` | Adds a reminder that dotfiles manage the agent configuration |
| `mermaid-validate` | PostToolUse | `Write\|Edit\|apply_patch` | Validates Mermaid diagrams written by a file edit; blocks on syntax errors |
| `mermaid-prompt` | UserPromptSubmit | any | Adds context to load `mermaid-graph` for diagram requests |
| `ruflo-pre-bash` | PreToolUse | Bash | Runs Ruflo's pre-bash gate; denies the call when the gate exits 2 |
| `ruflo-post-edit` | PostToolUse | `apply_patch` | Runs Ruflo's post-edit hook on files a patch just wrote |
| `ruflo-compact-manual` | PreCompact | manual | Runs Ruflo's compaction hook, then session-end, before a manual compact (unverified: the pinned Ruflo 3.80.12 `hooks --help` does not list this subcommand, so the hook allows every call) |
| `ruflo-compact-auto` | PreCompact | auto | Runs Ruflo's compaction hook, then session-end, before an automatic compact (unverified: the pinned Ruflo 3.80.12 `hooks --help` does not list this subcommand, so the hook allows every call) |
| `ruflo-route` | UserPromptSubmit | any | Runs Ruflo's route hook on each prompt and adds its routing context |
| `ruflo-session-restore` | SessionStart | any | Runs Ruflo's session-restore hook and adds the restored session context |
| `ruflo-auto-memory-import` | SessionStart | any | Imports Claude auto-memory through the Ruflo runtime at session start (unverified: the pinned Ruflo 3.80.12 `hooks --help` does not list this subcommand, so the hook allows every call) |
| `ruflo-auto-memory-sync` | Stop | any | Syncs Claude auto-memory through the Ruflo runtime when a response finishes (unverified: the pinned Ruflo 3.80.12 `hooks --help` does not list this subcommand, so the hook allows every call) |

For regular sessions, the pinned Codex 0.172.0 source queues a `SessionStart` with source
`compact` when it installs a compaction result. Its
[integration tests](https://github.com/openai/codex/blob/3d86e43b075adeba2193ec5c22ac92f55afd82e6/codex-rs/core/tests/suite/hooks.rs#L2188)
cover context delivery after manual compaction and during automatic compaction within a turn.
The [hook dispatcher](https://github.com/openai/codex/blob/3d86e43b075adeba2193ec5c22ac92f55afd82e6/codex-rs/core/src/hook_runtime.rs#L133)
skips this start event for subagent sessions, so the snapshot restore is not guaranteed there.
These are upstream source and test findings; a live, trusted hook run has not yet been verified.

`tests/ai/codex-harness.test.ts` runs every Codex-bound hook through the exact registered command
(`commandWindows` on Windows) with its fixtures, and validates input and output against
[`schemas/`](schemas). Add a hook with `bun run new hook <id> ... --codex <matcher>` (see the
[`harness-authoring`](../../shared/skills/harness-authoring/SKILL.md) skill).

## Commands

| Command | Effect |
|---|---|
| `dotfiles codex status` | Report managed entries, runtime state, conflicts, drift and extra entries |
| `dotfiles codex apply` | Create or repair declared links and regenerated copies, backing up conflicts first |
| `dotfiles codex clean` | Apply the image and back up every non-runtime extra entry |
| `dotfiles codex` | Clean the Codex home, preserving only declared runtime state and backing up other extras |
| `dotfiles install` | Apply each harness declared in `links.toml`; Codex runs clean mode via `clean_on_install = true` |

The backup directory is outside `$CODEX_HOME`, at `$CODEX_HOME-backups/<timestamp>` (for a custom
home, beside that home). Codex runtime files such as credentials, session transcripts, history,
SQLite state and logs listed in `harness.toml` remain in place during cleanup.

Codex uses the top-level `notify` command to send an OS notification when an agent turn completes.
This runs outside the TUI and uses the managed hook adapter. TUI notifications are disabled to
avoid duplicate completion notifications; enable `tui.notifications` if you also need terminal
notifications such as approval prompts and accept possible duplicates.
