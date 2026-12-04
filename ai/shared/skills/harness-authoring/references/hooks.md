---
type: Reference
title: "Hook standard"
description: "A hook is written once as a pure check and bound per harness from one inventory entry."
resource: /ai/shared/skills/harness-authoring/references/hooks.md
---

# Hook standard

A hook is written once as a pure check and bound per harness from one inventory entry. The harness
adapters translate the check's result into each harness's output format and fail open.

```
ai/shared/hooks/inventory.yaml            intent: id, event, matcher per harness, timeout, status
ai/shared/hooks/checks/<id>.mjs           export function check(event) -> result
ai/harnesses/claude/hooks/run.mjs         Claude adapter   (rendered into settings.json "hooks")
ai/harnesses/codex/hooks/run.mjs          Codex adapter    (rendered into codex/hooks.json)
tests/ai/fixtures/hooks/<id>/*.json       fixtures, run through every bound harness
```

Sources: [Claude Code hooks](https://code.claude.com/docs/en/hooks),
[Codex hooks](https://learn.chatgpt.com/docs/hooks), the vendored schemas in
`ai/harnesses/*/schemas/`, and Skillery
[`hook-bindings.md`](https://github.com/meaningfy-ws/skillery/blob/develop/docs/development/hook-bindings.md).
Read 2026-11-29.

## The check

```js
export const PASS = "no-force-push: no force push found"; // shown to the user on allow

export function check(event) {
  // null                      allow; the user sees PASS
  // { deny, message? }        block; deny is the reason the model sees, message is shown to the user
  // { context, message? }     add model context (events that accept it)
}
```

Hook runs print one `systemMessage` for the user: the result's `message`, else `PASS`, else
`<id>: ok` (`ai/shared/hooks/message.mjs`). Claude's `PreCompact` is silent on success:
Claude treats its stdout as compaction instructions and discards its `systemMessage`.

- Pure and fast: read stdin fields and local files only. No network, no writes, no prompts.
- Guard the input first (`event?.tool_name !== "Bash"` returns `null`). Unknown shapes allow.
- Offer an escape hatch for a deny when a person may need it (`# uv-skip`), and name it in the
  reason.
- A deny reason says what to do instead, not only what was refused.

## Inventory entry

```yaml
  - id: no-force-push              # file name of the check; kebab-case
    description: Deny git push --force on protected branches.
    event: PreToolUse              # the harness's event name
    matcher: { claude: Bash, codex: Bash }   # omit a harness to skip it; "" matches everything
    timeout: 10                    # seconds
    status: Checking force push    # spinner text
```

`bun run render:claude-settings` and `bun run render:codex-hooks` turn the inventory into
`settings.json` and `hooks.json`. Both renders have a `--check` mode that `bun run check` runs.

## Events both harnesses share

| Event | Matcher matches | Result the adapters emit |
|---|---|---|
| `PreToolUse` | tool name (`Bash`, `Edit\|Write`, `mcp__server__.*`; Codex also `apply_patch`) | deny: `hookSpecificOutput.permissionDecision: "deny"` |
| `PostToolUse` | tool name | deny: `decision: "block"`; context: `additionalContext` |
| `UserPromptSubmit` | no matcher (`""`) | deny: `decision: "block"`; context: `additionalContext` |
| `SessionStart` | `startup`, `resume`, `clear`, `compact` (Codex adds `fork`) | context: `additionalContext` |
| `Stop`, `SubagentStop` | no matcher / agent type | deny: `decision: "block"` keeps the agent working |
| `SubagentStart` | agent type | context (Codex); Claude: side effect only |
| `PreCompact`, `PostCompact`, `SessionEnd` | `manual`/`auto`, end reason | side effect only |

Claude has many more events (`PermissionRequest`, `Notification`, `PostToolBatch`, `FileChanged`,
`TaskCompleted`, ...); Codex adds `PreModelRequest`, `PostModelRequest` and `Interrupt`. An event
only one harness has is bound with only that harness's matcher. A result an event cannot carry is
dropped by the adapter (the call is allowed), so check the table before relying on a deny.

Codex specifics: it rejects blank `additionalContext`, `permissionDecision: "ask"`, and `allow`
without `updatedInput`; the adapter never emits them. Codex shows each new hook in `/hooks` for the
person to trust before it runs.

At the pinned Codex 0.172 revision, shell commands arrive as `tool_name: "Bash"` with
`tool_input.command`; `apply_patch` also places its patch text in `tool_input.command`. The names
are hook-facing identities, not necessarily the model-facing tool names. See the pinned upstream
[tool names](https://github.com/openai/codex/blob/3d86e43b075adeba2193ec5c22ac92f55afd82e6/codex-rs/core/src/tools/hook_names.rs)
and [apply_patch handler](https://github.com/openai/codex/blob/3d86e43b075adeba2193ec5c22ac92f55afd82e6/codex-rs/core/src/tools/handlers/apply_patch.rs).

## Fixtures

One JSON file per case, named `<allow|deny|context>-<case>.json`:

```json
{ "command": "git push --force origin main", "files": { "package.json": "{}" }, "expect": "deny" }
```

| Field | Meaning |
|---|---|
| `command` | shortcut for `tool_name: "Bash"` with `tool_input.command` |
| `input` | other event fields, merged in (`{ "source": "startup" }`, `{ "tool_name": "Edit", "tool_input": {...} }`) |
| `files` | files written into the temporary working directory first |
| `expect` | `allow` (no output), `deny` or `context` |
| `harnesses` | optional subset, when a case applies to one harness only |

The tests build a schema-valid event for each harness, run the exact registered command, and
validate input and output against the vendored schemas. Every hook needs at least one `deny` or
`context` fixture, and an `allow` fixture for each way the check lets a call through (the
escape hatch, the out-of-scope input).
