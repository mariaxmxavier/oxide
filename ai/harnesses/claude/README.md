---
type: Guide
title: "Claude Code harness"
description: "The image of the Claude Code user directory (`~/.claude`, or `$CLAUDE_CONFIG_DIR` when set)."
resource: /ai/harnesses/claude/README.md
---

# Claude Code harness

The image of the Claude Code user directory (`~/.claude`, or `$CLAUDE_CONFIG_DIR` when set).
[`harness.toml`](harness.toml) lists every entry that may exist there. Nothing else in that directory
may change Claude's behavior.

Targets Claude Code **<!-- claude-code-version -->2.1.332<!-- /claude-code-version -->**, the version
the vendored schemas in [`schemas/`](schemas) come from. Update it with `bun run sync:claude-schemas`.
That command resolves the latest stable release (npm dist-tag `stable`), vendors the settings schema
the keybindings schema, and the hook contract, and rewrites this version.

| Source | Installed as | Mode |
|---|---|---|
| `ai/harnesses/claude/CLAUDE.md` | `~/.claude/CLAUDE.md` | link |
| `ai/shared/instructions/AGENTS.md` | `~/.claude/AGENTS.md` | link |
| `ai/harnesses/claude/settings.json` | `~/.claude/settings.json` | copy, regenerated |
| `ai/harnesses/claude/hooks/` | `~/.claude/hooks/` | link |
| `ai/harnesses/claude/statusline/` | `~/.claude/statusline/` | link |
| `ai/harnesses/claude/keybindings.json` | `~/.claude/keybindings.json` | copy, regenerated |
| `ai/shared/skills/` | `~/.claude/skills/` | link |
| `ai/shared/agents/` | `~/.claude/agents/` | link |
| `ai/harnesses/claude/workflows/` | `~/.claude/workflows/` | link |

**Adding an item.** Skills, commands, agents, hooks and workflows are scaffolded with
`bun run new <kind> <name> --description "..."`, which follows the
[`harness-authoring`](../../shared/skills/harness-authoring/SKILL.md) skill. Commands are skills
with `disable-model-invocation: true`; this harness has no `commands/` folder.

**How instructions load.** [`CLAUDE.md`](CLAUDE.md) imports the shared manual with
`@~/.claude/AGENTS.md`, so every session gets it once, in any project. The built-in AGENTS.md plugin
(`instructionFiles` under *Settings*) is not used for this: it reads only `AGENTS.md` and
`.claude/AGENTS.md` in the working directory and the directories above it, so it misses projects
outside `$HOME`. Where both would apply, Claude Code skips an `AGENTS.md` it already loaded through
an import ([memory docs](https://code.claude.com/docs/en/memory#agents-md)). User-scope imports load
without the external-import dialog.

## Commands

| Command | Effect |
|---|---|
| `dotfiles claude status` | Report each entry as `ok`, `missing`, `conflict` or `drifted`; list `extra` entries and `foreign` files. Exit 1 when not in sync |
| `dotfiles claude apply` | Create or repair every entry. Anything in the way is moved to `~/.claude-backups/<timestamp>/` |
| `dotfiles claude clean` | `apply`, then move every top-level item that is neither an entry nor Claude runtime state (`[runtime].keep`) to the backup folder |
| `dotfiles install` | Also runs `dotfiles claude apply` |

Add `--dry-run` to `apply` or `clean` to print the plan without changing anything.

`settings.json` and `keybindings.json` are copies because Claude Code writes to them (for example
`/config`, `/model` and "always allow"). Those writes show up as `drifted` and are replaced on the
next `apply` or `clean`, after the old copy is backed up. To keep a change, put it in this folder's
file.

`foreign` files are untracked files inside a linked source, such as a skill created through
`~/.claude/skills`. They are reported, not moved, because they live in this checkout. Commit or delete
them.

## Settings

JSON holds no comments, so every key of [`settings.json`](settings.json) is documented here. Keys
marked *rendered* are generated; change their source, then run `bun run render:claude-settings`.
Reference: [All settings](https://code.claude.com/docs/en/settings-reference).

Claude Code 2.1.287 and later ignore the early-access `CLAUDE_CODE_ENABLE_FUNCTION_HOOKS`
flag; [mods are enabled by default](https://code.claude.com/docs/en/plugins/mods/overview#turn-mods-on-or-off).
The harness therefore does not set that flag. Plugin enablement remains controlled separately.

### Display

| Subcategory | Key | Value | Effect |
|---|---|---|---|
| Renderer | `tui` | `"fullscreen"` | Flicker-free alt-screen renderer with virtualized scrollback |
| Theme | `theme` | `"dark-ansi"` | Dark theme limited to the terminal's 16 ANSI colors, so the terminal palette applies |
| Transcript | `viewMode` | `"verbose"` | Start in the verbose transcript (expanded tool details). When set, it overrides the sticky `/focus` choice; Ctrl+O / Ctrl+F toggle the transcript view |
| Transcript | `verbose` | `true` | Full tool output instead of truncated summaries; consistent with `viewMode: "verbose"` |
| Transcript | `showThinkingSummaries` | `true` | Show thinking summaries in the transcript (`Ctrl+O`) |
| Status line | `statusLine` | `node "${CLAUDE_CONFIG_DIR:-$HOME/.claude}/statusline/statusline.mjs"`, `padding: 0` | Main session status line, from the linked `statusline/` folder |
| Status line | `subagentStatusLine` | same command plus `--subagent` | Status line for subagent sessions. The schema allows only `type` and `command` here |

### Session

| Subcategory | Key | Value | Effect |
|---|---|---|---|
| Model | `model` | `"opus"` | Default model alias for new sessions |
| Model | `modelSettings` | `claude-opus-5-5`: effort `high`; `claude-sonnet-5-5`: effort `low` | Saved effort per model. Copied from what `/model` wrote; not in the vendored schema yet, but documented and accepted |
| Context | `autoCompactEnabled` | `true` | Compact the conversation automatically near the context limit |
| Context | `skillListingBudgetFraction` | `0.06` | Reserve 6% of the context window (default 1%) for the skill listing, so skill descriptions are not cut |
| Instructions | `pluginConfigs["cc-plugin-agents-md@builtin"].options.instructionFiles` | `"claude-md-and-agents-md"` | **Project instructions** of the built-in AGENTS.md plugin: read both a repository's `CLAUDE.md` and its `AGENTS.md` (shared with Codex). `"claude-md-or-agents-md"` reads AGENTS.md only when there is no CLAUDE.md. Read only from user or managed settings |

### Permissions (*rendered*)

Rendered from [`ai/shared/policies/permissions.yaml`](../../shared/policies/permissions.yaml), which
explains each rule. A rule renders for Claude when it has a `claude:` binding; Codex bindings go
under `codex:` later. Deny beats allow.

| Subcategory | Rules |
|---|---|
| Mode | `defaultMode: "auto"`: a classifier approves or prompts for each call |
| Allow | `Bash(pnpm:*)`, `Bash(bun:*)`, `Bash(cargo:*)`, `Bash(mise:*)`, `Bash(find:*)`, `Bash(printf:*)`, `Bash(gh:*)`, `Read(**)` |
| Deny | `Read(./.env)`, `Read(./.env.*)` |
| Parked | `SendMessage`: the vendored schema rejects it as a rule and the tool needs no permission |

### Git

| Subcategory | Key | Value | Effect |
|---|---|---|---|
| Attribution | `attribution.commit` | `Co-Authored-By: Claude <noreply@anthropic.com>` | Trailer added to commits Claude writes |
| Attribution | `attribution.pr` | `🤖 Generated with [Claude Code](https://claude.com/claude-code)` | Line added to pull request descriptions |

Change the trailer here. An empty string hides that part; `"attribution": false` hides both and the
session link. A `CLAUDE.md` or memory rule about attribution takes precedence over these lines.

### Paths

| Key | Value | Effect |
|---|---|---|
| `plansDirectory` | `"./docs/plans"` | Plan mode writes plans to `docs/plans/` in the project root, instead of `~/.claude/plans` |

`plansDirectory` is one fixed path, relative to the project root, with no variables. Claude Code
falls back to `~/.claude/plans` when it resolves outside the project. Category folders
(`docs/plans/<category>/`) are a convention: move a plan there once you know where it belongs.

### Notifications

| Key | Value | Effect |
|---|---|---|
| `remoteControlAtStartup` | `true` | Connect Remote Control at the start of every interactive session |
| `inputNeededNotifEnabled` | `true` | Push to your phone when a prompt or question waits for you (needs Remote Control) |
| `agentPushNotifEnabled` | `true` | Let Claude push to your phone, for example when a long task ends (needs Remote Control) |
| `preferredNotifChannel` | `"auto"` | Desktop notification in iTerm2, Ghostty and Kitty; nothing in other terminals. `"terminal_bell"` rings in any terminal |

### Plugins

| Key | Value | Effect |
|---|---|---|
| `enabledPlugins` | `{}` | No marketplace plugins enabled by the harness. The managed `agent-rows@skills-dir` mod is discovered separately |

To enable a plugin, add `"<plugin>@<marketplace>": true` to `enabledPlugins` here. A marketplace
Claude Code does not know yet also needs an `extraKnownMarketplaces` entry. A plugin enabled through
`/plugin` is written to the copy, shows as `drifted`, and is reset on the next `apply`.

### Files beside settings.json

| Entry | Mode | Purpose |
|---|---|---|
| `statusline/` | link | Script behind `statusLine` and `subagentStatusLine` (`statusline.mjs`; `--subagent` selects the subagent layout) |
| `skills/agent-rows` | link | Claude Code mod that renders agent rows through `ui.render`; the legacy setting is kept as a fallback |
| `keybindings.json` | copy | [Keyboard shortcuts](https://code.claude.com/docs/en/keybindings). A copy because `/keybindings` writes it |

## Hooks *(rendered)*

Hook intent lives in [`ai/shared/hooks/inventory.yaml`](../../shared/hooks/inventory.yaml), and the
check logic in `ai/shared/hooks/checks/<id>.mjs`. `bun run render:claude-settings` writes the `hooks`
key of `settings.json` from the inventory; `bun run check:claude-settings` fails when it is stale.

Every entry runs `node "${CLAUDE_CONFIG_DIR:-$HOME/.claude}/hooks/run.mjs" <id>`.
[`hooks/run.mjs`](hooks/run.mjs) is the only Claude-specific code. It reads the event, runs the
check, and prints a system message, except for `PreCompact`, whose stdout must remain empty. A deny on
`PreToolUse` uses `permissionDecision: "deny"`. Any error allows the call and goes to stderr.

| id | Event | Matcher | Denies |
|---|---|---|---|
| `uv-preference` | PreToolUse | Bash | `pip install`/`uninstall` under a `uv.lock` |
| `npm-script-preference` | PreToolUse | Bash | `npx`, `bunx`, `pnpm dlx` and similar when a package.json script covers the binary |
| `no-poll-loops` | PreToolUse | Bash | `sleep` inside loops and `watch -n` |
| `okf-docs` | Stop | any | Ends the task only when each file it wrote has an OKF document (`okf-docs` skill) |
| `desktop-notify` | Notification | permission, idle, agent input or background completion | Sends a desktop notification |
| `desktop-notify-stop` | Stop | any | Sends a generic desktop notification when the main agent produces a response |
| `mermaid-validate` | PostToolUse | Write\|Edit | Validates Mermaid diagrams written by a file edit; blocks on syntax errors |
| `mermaid-prompt` | UserPromptSubmit | any | Adds context to load `mermaid-graph` for diagram requests |
| `ruflo-pre-bash` | PreToolUse | Bash | Runs Ruflo's pre-bash gate; denies the call when the gate exits 2 |
| `ruflo-post-edit` | PostToolUse | Write\|Edit\|MultiEdit | Runs Ruflo's post-edit hook on files a file-edit tool just wrote |
| `ruflo-compact-manual` | PreCompact | manual | Runs Ruflo's compaction hook, then session-end, before a manual compact (unverified: the pinned Ruflo 3.80.12 `hooks --help` does not list this subcommand, so the hook allows every call) |
| `ruflo-compact-auto` | PreCompact | auto | Runs Ruflo's compaction hook, then session-end, before an automatic compact (unverified: the pinned Ruflo 3.80.12 `hooks --help` does not list this subcommand, so the hook allows every call) |
| `ruflo-route` | UserPromptSubmit | any | Runs Ruflo's route hook on each prompt and adds its routing context |
| `ruflo-session-restore` | SessionStart | any | Runs Ruflo's session-restore hook and adds the restored session context |
| `ruflo-auto-memory-import` | SessionStart | any | Imports Claude auto-memory through the Ruflo runtime at session start (unverified: the pinned Ruflo 3.80.12 `hooks --help` does not list this subcommand, so the hook allows every call) |
| `ruflo-auto-memory-sync` | Stop | any | Syncs Claude auto-memory through the Ruflo runtime when a response finishes (unverified: the pinned Ruflo 3.80.12 `hooks --help` does not list this subcommand, so the hook allows every call) |

Claude runs Stop hooks in parallel. A response notification can therefore appear before another
Stop hook blocks and resumes work; it means a response was produced, not that the task is complete.
Background agent-view sessions may also emit `agent_completed`, resulting in two notifications.
The Stop notification omits the response text to avoid exposing it on the desktop.

## Workflows

Saved [dynamic workflows](https://code.claude.com/docs/en/workflows) live in
[`workflows/`](workflows), one `<name>.js` per workflow, run as `/<name>`. They are Claude-only:
Codex has no workflow runtime. Scaffold one with `bun run new workflow <name> --description "..."`;
the script rules are in the skill's
[`references/workflows.md`](../../shared/skills/harness-authoring/references/workflows.md).

| Workflow | Does |
|---|---|
| `hive-mind-spawn` | Ruflo `hive-mind spawn`: a queen plans, workers run in parallel, and an odd panel of voters approves or rejects the combined result by majority |
| `sparc-pipeline` | Ruflo `sparc run sparc`: the five SPARC phases in order, each receiving the earlier phase outputs |
| `sparc-tdd` | Ruflo SPARC `tdd` mode: one test-first cycle per behavior; a cycle stops the run when its test does not fail first or does not pass after the change |
| `swarm-analysis` | Ruflo `swarm --strategy analysis`: read-only analysts per scope item in parallel, then one reporter merges the findings |
| `swarm-development` | Ruflo `swarm --strategy development`: architect, coder, tester and reviewer roles run in waves |
| `swarm-maintenance` | Ruflo `swarm --strategy maintenance`: four steps in sequence; a step that does not report ok stops the run |
| `swarm-optimization` | Ruflo `swarm --strategy optimization`: profiles the target, then optimizes and verifies each hotspot; a change counts only when re-measured |
| `swarm-research` | Ruflo `swarm --strategy research`: parallel researchers, parallel verifiers, and one writer who synthesizes the verified findings |
| `swarm-testing` | Ruflo `swarm --strategy testing`: one tester per test area in parallel; one triager groups the failures |

## Checks

`bun run check` renders the settings, the Codex hooks and the Codex agents in check mode, then runs
`tests/ai`. The tests validate `settings.json` and `keybindings.json` against their vendored schemas and check that
`hooks` and `permissions` equal their renders. They also run every Claude-bound hook through
`run.mjs` in Git Bash (as Claude Code does on Windows) with the fixtures in
`tests/ai/fixtures/hooks/`, and validate each input and output against the vendored hook contract.
`tests/ai/authoring.test.ts` fails while a scaffolded `TODO(new)` remains and checks workflow shape.
