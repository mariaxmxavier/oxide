---
type: Reference
title: "Agent standard"
description: "An agent is a thin worker: a role, one job, a dispatch contract, and the skills it follows."
resource: /ai/shared/skills/harness-authoring/references/agents.md
---

# Agent standard

An agent is a thin worker: a role, one job, a dispatch contract, and the skills it follows. Reusable
method lives in a skill the agent names, never copied into the body.

Canonical file: `ai/shared/agents/<name>.md`. Claude loads it unchanged from `~/.claude/agents`.
`bun run render:codex-agents` writes `ai/harnesses/codex/agents/<name>.toml` (`name`,
`description`, `developer_instructions`), installed at `$CODEX_HOME/agents/dotfiles/`.

Sources: [Claude Code subagents](https://code.claude.com/docs/en/sub-agents),
[Codex subagents](https://learn.chatgpt.com/docs/agent-configuration/subagents), Skillery
[`agent-template.md`](https://github.com/meaningfy-ws/skillery/blob/develop/docs/development/agent-template.md).
Read 2026-11-29.

## Frontmatter

| Field | Adopted | Notes |
|---|---|---|
| `name` | required | equals the file stem; kebab-case; no `:` |
| `description` | required | one job in one sentence, then "Use to/when ...". May add "Not for ...". No `<example>` blocks: the description is always in context |
| `tools` | yes | comma list. Omit only on purpose: the agent then inherits every tool, MCP included |
| `disallowedTools` | yes | enforce a refusal here when a tool list can; a specifier such as `Bash(git push *)` removes the whole tool |
| `color` | optional | red, blue, green, yellow, purple, orange, pink, cyan |
| `model`, `effort` | not by default | inherit the parent; set only for a recorded reason (for example a cheap fan-out worker) |
| `skills` | when needed | preloads full skill content in Claude; Codex ignores it, so the body still says "Load `<skill>`" |
| `permissionMode`, `isolation`, `memory`, `maxTurns`, `background`, `mcpServers`, `hooks`, `initialPrompt` | not by default | Claude-only; adopt one per agent with a reason in the body |

Only `name`, `description` and the body reach Codex. Tool limits and every other field are
Claude-only, so on Codex a **Refuses** line is a prose guard: name that residual risk when it
matters. When the guard must be enforced (a read-only reviewer, for example), keep the agent
out of Codex with `metadata: { harnesses: [claude] }`; the list must include `claude`, and an
agent without the field goes to every harness (see `scripts/harness/agents.ts`).

## Body

```markdown
You <do one job> in the repository you are started in.

## Dispatch contract

- **Input:** what the caller passes for one run.
- **Output:** what it returns, the only thing the caller sees. End with a machine-readable line
  when the caller branches on it (`verdict: ok`).
- **Side effects:** what it may change, or "none on files".
- **Refuses:** what it will not do, and what it returns instead.

## Method

1. Read the project's own rules first (`AGENTS.md`, contributing docs).
2. <steps no skill owns>.
```

- A delegated run returns once and cannot ask. An action that needs consent (commit, push,
  publish, delete) is refused and returned as a recommendation; an open question goes in the
  Output.
- Keep the body harness-agnostic: no `.claude/` paths, no slash commands, no tool names that exist
  in only one harness unless the step says what to do in the other.
- One agent per job. A second agent with a near-identical description makes delegation a coin toss.
