---
type: Reference
title: "Skill and command standard"
description: "One folder serves both harnesses: Claude reads `~/.claude/skills/<name>/SKILL.md` (a link to `ai/shared/skills`), Codex reads `~/.agents/skills/<name>/SKILL.md` (one link per skill)."
resource: /ai/shared/skills/harness-authoring/references/skills.md
---

# Skill and command standard

One folder serves both harnesses: Claude reads `~/.claude/skills/<name>/SKILL.md` (a link to
`ai/shared/skills`), Codex reads `~/.agents/skills/<name>/SKILL.md` (one link per skill). The
format is the [Agent Skills specification](https://agentskills.io/specification); this page records
what this repository adopts on top of it.

Sources: [Claude Code skills](https://code.claude.com/docs/en/skills),
[Codex skills](https://learn.chatgpt.com/docs/build-skills), Skillery
[`creating-skills.md`](https://github.com/meaningfy-ws/skillery/blob/develop/docs/development/creating-skills.md).
Read 2026-11-29.

## Layout

```
ai/shared/skills/<name>/
  SKILL.md                 required; name equals the folder
  references/<question>.md loaded when SKILL.md points to it
  scripts/                 executed, never read as instructions
  assets/                  templates and data, never read as instructions
  agents/openai.yaml       Codex-only metadata (commands use it, see below)
```

Names are flat kebab-case (`create-pr`, not `git/create-pr`). Group with `metadata.area`. The names
`synced` and `anthropic-skills` are reserved by claude.ai. A file named `SKILL.md` anywhere below a
skill may be picked up as another skill by Codex, so templates use `SKILL.md.tmpl`.

## Frontmatter

| Field | Adopted | Notes |
|---|---|---|
| `name` | required | equals the folder name |
| `description` | required | "Use this skill when <trigger, with the user's phrases>; it <does/produces>." Add "Not for <neighbour> (<owner>)" only to separate a near miss. Put the trigger first: Claude truncates description + `when_to_use` at 1,536 characters |
| `metadata` | yes | string values only; `area` at least |
| `disable-model-invocation` | commands only | Claude: only `/name` starts it |
| `argument-hint` | commands only | Claude autocomplete hint |
| `allowed-tools`, `disallowed-tools` | when needed | Claude-only; Codex ignores them. Never the only guard for a destructive action |
| `paths` | when needed | Claude-only activation globs |
| `context: fork`, `agent`, `model`, `effort`, `hooks`, `shell` | not by default | Claude-only behavior; record why in the skill when used |
| `version` | no | use `metadata.version` |

Quote a description that contains `: `. Codex reads only `name` and `description`; other keys are
ignored there, so a skill must still make sense without them.

## Body

Order: `# Title` and the mistake the skill corrects, `## Quick start` (one real worked example),
`## Rules` (with a **Mistake | Why it fails | Do instead** table), optional `## Triggers`,
`## Before you hand over` (**Question | If not | Action**), `## Boundary` (owns, does not own,
related). Leave out empty sections.

- Keep the body near 6 KB and `SKILL.md` under 500 lines; move detail to `references/`.
- Every reference pointer is one sentence at the point of need: "Read `references/x.md` when
  <situation>: it adds <what>." No closing "References" or "See also" list.
- Only what a capable model would not do unprompted. No overview that restates the description,
  no history, no TODOs.
- Portable text: no `.claude/` or `~/.codex` paths, no `/command` forms. Refer to bundled files by
  relative path from the skill folder; Claude also expands `${CLAUDE_SKILL_DIR}`, Codex does not.

## Commands

A command is a skill a person starts explicitly. Claude merged `.claude/commands/*.md` into skills,
and Codex `/prompts` are not shared, so this repository has no separate command format.

- `disable-model-invocation: true` in `SKILL.md` (Claude: `/name` only).
- `agents/openai.yaml` with `policy: { allow_implicit_invocation: false }` (Codex: `$name` only).
- Do not write `$ARGUMENTS`, `$0` or `$name`: Codex does not substitute them. Claude appends the
  arguments as `ARGUMENTS: <value>` when the body has no placeholder, and Codex passes the user's
  message, so write "The request that started this command names <the argument>".
