---
type: Reference
title: "Claude workflow standard"
description: "A workflow is a JavaScript script that Claude Code runs to orchestrate many subagents."
resource: /ai/shared/skills/harness-authoring/references/workflows.md
---

# Claude workflow standard

A workflow is a JavaScript script that Claude Code runs to orchestrate many subagents. Intermediate
results stay out of the main context. Codex has no equivalent, so workflows are a Claude binding:
`ai/harnesses/claude/workflows/<name>.js`, linked as `~/.claude/workflows/`, invoked as `/<name>`.

Source: [Claude Code workflows](https://code.claude.com/docs/en/workflows), read 2026-11-29. The
docs show the API only through examples, so the template uses only the calls written below.

## Script shape

```js
export const meta = {
  name: 'audit-routes',                 // equals the file stem
  description: 'Audit every route handler for missing auth checks',
}

phase('Survey')
const found = await agent('List every .ts file under src/routes/.', {
  schema: { type: 'object', required: ['files'], properties: { files: { type: 'array', items: { type: 'string' } } } },
})

phase('Audit')
const audits = await pipeline(found.files, file =>
  agent(`Audit ${file} for missing authentication checks.`, { label: file }),
)

return audits.filter(Boolean)
```

| Call | Confirmed behavior |
|---|---|
| `agent(prompt, options?)` | spawns one subagent; resolves to its result, or `null` when stopped or on an unrecoverable API error. `schema` makes it return JSON of that shape (5 validation attempts); `label` names it in the progress view |
| `pipeline(items, fn)` | runs `fn` once per item; keeps each `null` in the results |
| `parallel(tasks)` | runs a set of agent tasks at once and waits for all |
| `phase(title)` | groups the agents that follow under a title; if `meta` lists phases, use exactly the same titles |
| `log(message)` | shows a message above the phases |
| `args` | global with the caller's structured input; `undefined` when none was given |

## Rules

- `export const meta` is the first statement and a plain object literal with `name` and
  `description`. Anything computed drops `/<name>` from autocomplete.
- No `import`; no filesystem or shell access in the script itself. Agents do the work.
- `Date.now()`, `Math.random()` and `new Date()` throw, so relaunches repeat the same calls. Pass a
  timestamp in `args`.
- No mid-run questions. Split a stage that needs sign-off into its own workflow.
- Filter `null` results before using them. Limits: 16 concurrent agents by default, 4,096 items per
  `pipeline`/`parallel`, 1,000 agents per run.
- Each agent prompt is self-contained: the subagent does not see the script or the main context.
  Prefer `schema` for anything the script branches on.
