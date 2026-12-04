---
type: Guide
title: "Claude Code keybindings"
description: "Documents keybindings.json: the Claude Code key bindings this harness changes and why."
resource: /ai/harnesses/claude/keybindings.md
---

# Claude Code keybindings

Documents [`keybindings.json`](keybindings.json). JSON has no comments, so the notes live here.

`keybindings.json` is installed as `~/.claude/keybindings.json` (see [`harness.toml`](harness.toml)).
Claude Code reads it on change, without a restart. `/keybindings` opens the installed copy. A change
made there shows as `drifted` and is replaced on the next `dotfiles claude apply`, so make changes here.

The file adds bindings on top of Claude Code's defaults. A default stays active unless the file sets
its key to `null`. Reference: <https://code.claude.com/docs/en/keybindings> (read 2026-11-29, Claude
Code 2.1.326).

## Bindings

| Context | Key | Action | Effect |
|---|---|---|---|
| `Global` | `ctrl+f` | `app:toggleTranscript` | Open or close the transcript (details) view: full tool input and output, timestamps, the model on each reply, and expanded MCP and cross-session lines |

`app:toggleTranscript` keeps its default key, `Ctrl+O`, so both keys work. An action can have more
than one key, as several defaults do (`chat:sendNow` is `Ctrl+Enter` and `Ctrl+X Ctrl+S`).

## What Ctrl+F replaces

Claude Code binds no `Ctrl+F` in the `Global` or `Chat` contexts, and `Ctrl+F` is not a reserved
shortcut. It has a default in two other places:

- **Agent view (`claude agents`).** `Ctrl+F` runs `agents:find`. The `Agents` context wins over
  `Global` for the keys it binds, so `Ctrl+F` still finds sessions there. Nothing is lost.
- **Transcript mode in fullscreen rendering.** `settings.json` sets `"tui": "fullscreen"`, where
  `Ctrl+F` pages down a full screen in the transcript (`less`-style, not a rebindable action). With
  this binding, `Ctrl+F` in transcript mode may close the transcript instead of paging. Use `Space`
  to page down, and `Ctrl+B` or `b` to page up.

Outside Claude Code, a terminal can take `Ctrl+F` before it reaches Claude Code. The VS Code
integrated terminal, for example, opens its own find bar on `Ctrl+F`. Windows Terminal uses
`Ctrl+Shift+F` for find, so `Ctrl+F` reaches Claude Code there.

## Schema

`$schema` is `https://json.schemastore.org/claude-code-keybindings.json` (the docs show the same file
at `www.schemastore.org`). `bun run sync:claude-schemas` vendors it as
[`schemas/claude-code-keybindings.schema.json`](schemas/claude-code-keybindings.schema.json), and
[`tests/ai/keybindings.test.ts`](../../../tests/ai/keybindings.test.ts) validates this file against
it. The test also checks that `Ctrl+F` maps to `app:toggleTranscript` and that `Ctrl+O` and the
reserved shortcuts (`Ctrl+C`, `Ctrl+D`, `Ctrl+M`, `Ctrl+[`, `Ctrl+I`, `Ctrl+H`) are untouched.

The schemastore file lags the docs. Its context list omits newer contexts such as `Agents`,
`DiffPanel`, `EffortSlider`, `AbovePrompt` and `Pane`, and its action list omits newer actions such as
`chat:queueSubmit` and `chat:sendNow`. A binding that uses one of them fails the test until
schemastore catches up and the schema is synced again. Claude Code itself only logs unknown contexts
and actions to the debug log (`claude --debug`) and skips them.
