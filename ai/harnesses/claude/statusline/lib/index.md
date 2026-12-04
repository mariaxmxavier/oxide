# lib

Pure renderers, formatters and adapters used by the status line.

* [ansi.mjs](ansi.mjs.md) - Pure terminal-text helpers for the status line: ANSI colors, visible width and truncation.
* [format.mjs](format.mjs.md) - Pure value formatters shared by the main status line and the subagent rows.
* [git.mjs](git.mjs.md) - Git adapter for the status line: collects branch, origin URL and working-tree diff totals.
* [main-line.mjs](main-line.mjs.md) - Pure renderer for the main Claude Code status line.
* [stdin.mjs](stdin.mjs.md) - Stdin adapter for the status line: reads the JSON object Claude Code pipes in.
* [subagent-rows.mjs](subagent-rows.mjs.md) - Pure renderer for `subagentStatusLine`, the per-subagent rows in Claude Code's agent panel.
