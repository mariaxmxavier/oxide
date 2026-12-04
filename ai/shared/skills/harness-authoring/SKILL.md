---
name: harness-authoring
description: Use this skill when adding or changing a skill, slash command, subagent, hook or Claude workflow in the dotfiles repository (ai/shared, ai/harnesses), or when asked to "create a skill/agent/hook/command/workflow" for the workstation harness; it scaffolds the item with `bun run new`, fills it to the house standard, and wires it into Claude Code and Codex. Not for diagnosing an installed harness (harness-doctor).
metadata:
  area: cross-cutting
type: Skill
title: "harness-authoring"
resource: /ai/shared/skills/harness-authoring/SKILL.md
---

# Harness authoring

Every agent-harness item in this repository is written once and bound per harness. Hand-made
files drift from that pattern: they land in the wrong folder, skip the Codex binding, or ship with
no test. Start from the scaffolder and the standard instead.

## Quick start

From the dotfiles root (`chezmoi source-path` prints `<root>/config`; the root is its parent):

```sh
bun run new skill   pdf-forms   --description "Use this skill when ..."
bun run new command release     --description "Cut a release ..." --argument-hint "[version]"
bun run new agent   test-writer --description "Writes focused tests ..." [--readonly]
bun run new hook    no-force-push --description "Deny git push --force ..." --event PreToolUse --claude Bash --codex Bash
bun run new workflow audit-routes --description "Audit every route ..."
```

Add `--dry-run` to print the plan. The command creates the files from
[`assets/templates/`](assets/templates), registers them (inventory, renders), and prints the next
steps. Every placeholder it leaves is marked `TODO(new)`; `bun run check` fails until none remain.

## Which kind

| You need | Kind | Source | Claude | Codex |
|---|---|---|---|---|
| Know-how or a procedure the model loads when relevant | `skill` | `ai/shared/skills/<name>/` | `~/.claude/skills` | `~/.agents/skills` |
| A procedure only a person starts (`/name`, `$name`) | `command` | `ai/shared/skills/<name>/` | `disable-model-invocation` | `agents/openai.yaml` policy |
| A worker with its own context, tools and contract | `agent` | `ai/shared/agents/<name>.md` | `~/.claude/agents` | rendered TOML |
| A deterministic check on a harness event | `hook` | `ai/shared/hooks/checks/<id>.mjs` + `inventory.yaml` | rendered `settings.json` | rendered `hooks.json` |
| A script that fans work out to many subagents | `workflow` | `ai/harnesses/claude/workflows/<name>.js` | `~/.claude/workflows` | none |

A rule a check can enforce is a hook, not prose in a skill. A method several agents follow is a
skill the agents load, not a copy in each agent body.

## Rules

- Read [`references/skills.md`](references/skills.md) when writing a skill or command: it adds the
  adopted frontmatter, the body shape and budget, and what stays portable across both harnesses.
- Read [`references/agents.md`](references/agents.md) when writing an agent: it adds the dispatch
  contract, the tool rules, and what the Codex render keeps and drops.
- Read [`references/hooks.md`](references/hooks.md) when writing a hook: it adds the check result
  contract, the inventory fields, the fixture format and each harness's output dialect.
- Read [`references/workflows.md`](references/workflows.md) when writing a Claude workflow: it adds
  the script API the docs confirm and the runtime limits.
- Content lives in `ai/shared/`; `ai/harnesses/<name>/` holds only bindings and generated files.
  Never edit a rendered file (`settings.json` hooks, `hooks.json`, `codex/agents/*.toml`): change
  the source and run the render.
- Bodies stay harness-agnostic: no `.claude/` paths, no `/command` forms, no `$ARGUMENTS`. A
  harness-only feature goes in frontmatter the other harness ignores.

| Mistake | Why it fails | Do instead |
|---|---|---|
| Creating the folder under `~/.claude/...` | it is a link into this checkout or is moved by `dotfiles claude clean` | create it in the checkout with `bun run new` |
| Writing a `.claude/commands/*.md` file | Codex never sees it, and Claude merged commands into skills | `bun run new command` |
| Hand-editing `hooks.json` or the `hooks` key of `settings.json` | the next render overwrites it and `check` fails | edit `inventory.yaml`, run the renders |
| A hook that throws or exits non-zero | a broken hook would block every session | return `null`; the adapters already fail open |

## Before you hand over

| Question | If not | Action |
|---|---|---|
| Does `bun run check` pass? | a stale render, schema error or leftover `TODO(new)` | fix the source, rerun the renders |
| Does each hook have a deny/context fixture, and an allow fixture for each way it lets a call through? | the behavior is untested | add fixtures under `tests/ai/fixtures/hooks/<id>/` |
| Is the new item in its harness README table (hooks, workflows)? | the install map is out of date | add the row |
| Was it seen live (`/skills`, `/agents`, `/hooks` in Claude; `/hooks` in Codex) after `dotfiles install`? | discovery is unproven | say so in the hand-over |

## Boundary

**Owns:** the authoring standard and templates for skills, commands, agents, hooks and Claude
workflows in this repository, and the `bun run new` scaffolder that applies them.

**Does not own:** installing or repairing a harness home (`harness-doctor`, `dotfiles claude|codex`),
vendored schemas (`bun run sync:*`), and the content of any single item.
