---
type: Guide
title: "Claude Code status line"
description: "How the Claude Code status line and subagent rows are built, installed and tested."
resource: /ai/harnesses/claude/statusline/README.md
---

# Claude Code status line

This folder holds the status line script for Claude Code. It is linked as `~/.claude/statusline`
(see [`../harness.toml`](../harness.toml)), and `settings.json` runs it twice:

| Setting | Command |
|---|---|
| `statusLine` | `node "${CLAUDE_CONFIG_DIR:-$HOME/.claude}/statusline/statusline.mjs"` |
| `subagentStatusLine` | `node "${CLAUDE_CONFIG_DIR:-$HOME/.claude}/statusline/statusline.mjs" --subagent` |

It uses only Node built-ins (no npm packages) and runs the same on Windows (Git Bash runs the
command) and POSIX.

## Layout

| File | Role |
|---|---|
| `statusline.mjs` | Entrypoint and composition root. Reads stdin, gathers git facts, picks the renderer, writes stdout, and catches every error |
| `lib/main-line.mjs` | Pure. Turns the input JSON and git facts into the main line |
| `lib/subagent-rows.mjs` | Pure. Turns the `--subagent` input into JSON rows |
| `lib/format.mjs` | Pure. Thresholds, countdowns, durations, money, model names, repo slugs, numstat totals |
| `lib/ansi.mjs` | Pure. Colors, visible width, truncation over `{ text, color }` parts |
| `lib/git.mjs` | Adapter. Runs `git -C <cwd>` queries in parallel with a 1 s timeout |
| `lib/stdin.mjs` | Adapter. Reads and parses stdin, and never blocks on a terminal |

Pure modules do no I/O. They get the clock, the width and the color switch as arguments. Tests live
in [`tests/ai/statusline.test.ts`](../../../../tests/ai/statusline.test.ts), and their stdin
fixtures are in [`tests/ai/fixtures/statusline/`](../../../../tests/ai/fixtures/statusline).

## Main line

```
acme/widgets | widgets | main | +2 -1 | Opus 4.5 | Claude | ctx 72% | 5h 62% ↺1h12m · 7d 88% ↺3d | $0.42 | 12m | 3f2a9c1e-…
```

| Segment | Source | Color | Omitted when |
|---|---|---|---|
| `org/repo` | `workspace.repo.owner`/`name`, otherwise parsed from `git remote get-url origin` | blue | no repo or no `origin` |
| directory | last segment of `workspace.current_dir` (fallback `cwd`) | bold | no directory |
| branch | `git branch --show-current`; `@<sha>` when HEAD is detached | magenta | not a git repo |
| `+A -D` | `git diff --numstat HEAD` summed (binary files skipped) | green / red | not a repo, no commits, or no changes |
| model | `model.display_name` without a trailing `(… context)` | cyan | absent |
| Claude | static label for the managed Claude configuration | magenta | dropped first when the line is too narrow; it does not report connection state |
| `ctx N%` | context remaining: `100 - context_window.used_percentage`, fallback `remaining_percentage` | threshold | both null (early in a session) |
| usage | `rate_limits.five_hour`, `seven_day`, and `spend_limit` (gateway): `% remaining ↺time to reset` | threshold; reset gray | `rate_limits` or the window absent (API-key users) |
| cost | `cost.total_cost_usd` as `$0.42` | default | absent |
| duration | `cost.total_duration_ms` as `45s`, `12m`, `1h12m` | gray | absent |
| session | `session_id` | gray | absent |

Threshold colors use the percent **remaining**: green at 30 or more, yellow at 10 or more, red
below 10. The reset countdown is `resets_at` (Unix epoch seconds) minus now, rounded up to the
minute (`25m`, `1h12m`, `3d`, `1d6h`).

When `COLUMNS` is set (Claude Code sets it), the line is kept 4 columns narrower than the terminal.
Segments are dropped in this order until it fits: Claude, session, duration, cost, diff, repo, directory,
branch, model, usage, context.

## Subagent rows

Claude Code 2.1.326 and later support `AgentRow` mod rendering. The managed
`skills/agent-rows` plugin uses the same row formatter as the legacy `--subagent` command.
Claude discovers it as `agent-rows@skills-dir`; `claude plugin validate
ai/harnesses/claude/mods/agent-rows` and `claude plugin test
ai/harnesses/claude/mods/agent-rows` validate the plugin and its event handling. The legacy
setting remains as a fallback until discovery and rendering have been verified in a live session.
The mod reads the clock from Claude's API and leaves the engine's row unchanged if rendering fails.

## Legacy subagent rows (`--subagent`)

The docs page that `subagentStatusLine` links to (`statusline#subagent-status-lines`) has no such
section. The contract below was read from the Claude Code 2.1.332 CLI, which also logs that
`subagentStatusLine` "is deprecated in favor of mods and will stop working in a future release".

- **Input:** one JSON object holding the base session fields (`session_id`, `transcript_path`, `cwd`,
  `permission_mode`, …), `columns` (the row width), and `tasks`. Each task has `id`, `name`, `type`,
  `agentType`, `status`, `description`, `label`, `startTime` (epoch ms), `model`, `effort`,
  `contextWindowSize`, `tokenCount`, `tokenSamples` and `cwd`.
- **Output:** one JSON object per line, `{"id": "<task id>", "content": "<row text>"}`. A task left out
  keeps its default row, and `content: ""` hides the row. Claude Code reruns the command about every
  5 s and stops it after 5 s.

Each row renders as

```
reviewer (code-reviewer) · sonnet-4-5 · ctx 85% · 2m · Reading files
```

That is the name (with the agent type in gray when it differs), the short model id, the context
remaining from `tokenCount / contextWindowSize` (threshold colors), the time since `startTime`, the
status when it isn't running (`done`, `failed`, `stopped`), and finally `label`, falling back to
`description`. Each row is cut to `columns` and ends with `…` when cut.

## Failure behavior

- Unreadable, empty or non-object stdin prints nothing. When stdin is a terminal, the script doesn't
  wait for input.
- Each git query has a 1 s timeout and runs with `GIT_OPTIONAL_LOCKS=0` and `GIT_TERMINAL_PROMPT=0`.
  A failed query only drops its own segment.
- If rendering throws, or the script runs past 2.5 s, it prints `model | Claude | dir` without colors.
- The exit code is always 0, because Claude Code blanks the status line on any other code.

## Environment

| Variable | Effect |
|---|---|
| `COLUMNS` | Terminal width (Claude Code sets it); the line is kept to `COLUMNS - 4` |
| `NO_COLOR` | Any non-empty value turns colors off |
| `CLAUDE_STATUSLINE_NOW` | Epoch milliseconds that replace the clock; the tests use it |

To try the script by hand, pipe in a fixture:
`node ai/harnesses/claude/statusline/statusline.mjs < input.json`.

## Input fields used

From <https://code.claude.com/docs/en/statusline#available-data> (read 2026-11-29):
`workspace.current_dir`, `cwd`, `workspace.repo.owner`, `workspace.repo.name`, `model.display_name`,
`context_window.used_percentage`, `context_window.remaining_percentage`,
`rate_limits.{five_hour,seven_day,spend_limit}.used_percentage`,
`rate_limits.{five_hour,seven_day,spend_limit}.resets_at`, `cost.total_cost_usd`,
`cost.total_duration_ms`, and `session_id`.
