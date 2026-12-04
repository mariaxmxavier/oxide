---
name: mermaid-graph
description: "Use this skill whenever a diagram is made or changed: the user asks for a diagram, flowchart, sequence, state, class or ER diagram, architecture or data-model visual, gives Mermaid code or .mmd files, or a mermaid-validate or mermaid-prompt hook names it; it authors Mermaid source and renders it to themed SVG, PNG or terminal text with the Vercel beautiful-mermaid renderer."
metadata:
  area: diagrams
---

# Mermaid Graph

Agents hand-write Mermaid that does not parse, or that renders only because the renderer is
lenient, and then reach for an upstream CLI instead of the checked renderer in this skill. Write
the source, run `scripts/check.mjs` to catch structural errors, and render with `scripts/render.mjs`
so the output matches what the repository's hooks accept.

## Quick start

Write `auth.mmd`:

```mermaid
flowchart LR
    Request[Request] --> Auth{Authorized?}
    Auth -->|yes| Handler[Handler]
    Auth -->|no| Deny[403]
```

Check, then render (paths are relative to the skill root, the folder that holds this SKILL.md):

```sh
node scripts/check.mjs auth.mmd
# ok: 1 file(s) checked
node scripts/render.mjs --input auth.mmd --output auth.svg --theme nord
# SVG written to auth.svg
```

`render.mjs` lints first and exits 1 with line numbers when the diagram does not parse, so a
separate check is needed only when you want the result before rendering.

## Workflow

1. Author the source as a `.mmd` file, or as a fenced `mermaid` block in Markdown. Pick the type
   from the request; `references/diagram-types.md` has the syntax for each supported type.
2. Run `node scripts/check.mjs <files>`. Fix every `error` line. A `warning` means the type is
   valid Mermaid but the renderer cannot draw it; keep such a diagram as a fenced block.
3. Render with `node scripts/render.mjs --input <file> --output <out>` (`--format svg|png|ascii`,
   `--theme`). For many files, use `scripts/batch.mjs --input-dir <dir> --output-dir <dir>`.
4. Inspect the output: open the SVG or PNG, or read the ASCII text, and confirm every node and
   edge from the source appears.
5. Return the source path and the rendered paths.

## Rules

- Read `references/diagram-types.md` when writing non-trivial syntax: it adds the header words the
  lint accepts, one example per type, and the errors the lint reports.
- Read `references/themes.md` when choosing colors: it adds the theme list, when to override with
  `--bg` and `--fg`, and why PNG needs hex colors.
- Read `references/api.md` when extending the scripts: it adds the renderer API and the options the
  scripts pass to it.

| Mistake | Why it fails | Do instead |
|---|---|---|
| Installing or calling an upstream `mermaid-cli` or `npx mmdc` | output differs from the checked renderer and the hooks | run `scripts/render.mjs` from this skill |
| Trusting that a render succeeded as proof the source is valid | the renderer is lenient and draws broken input | run `scripts/check.mjs` first; render exits 1 only on lint errors |
| Writing a gantt, pie, journey or mindmap and expecting an image | the renderer cannot draw those types | keep it as a fenced block and say so, or use a supported type |
| Leaving a `subgraph` without `end`, or a `{` without `}` | the lint rejects the diagram | balance each block; check with `check.mjs` |
| `A->>B` with no text in a sequence diagram | the lint rejects the message | write `A->>B: text` |
| An ER relationship without a label | the lint rejects it | write `USER \|\|--o{ ORDER : places` |
| Using `--format png` with a CSS variable or `color-mix()` color | PNG cannot resolve them | pass concrete hex colors, as `references/themes.md` describes |
| Editing the scripts to get past a lint error | hides the real fault in the source | fix the source; the lint is the reference |

## Before you hand over

| Question | If not | Action |
|---|---|---|
| Does `check.mjs` exit 0 on every file? | the diagram does not parse or the lint rejects it | fix the lines it names and check again |
| Did `render.mjs` write the output file? | the render failed | read the message, fix the source, render again |
| Does the rendered output show every node and edge? | the source and the picture disagree | compare with the source and fix the source |
| Are the returned paths absolute or repo-relative? | the reader cannot open them | return the absolute path of each output |

## Boundary

**Owns:** Mermaid source authoring rules for this repository, the lint in `scripts/mermaid.mjs`,
and the render, check, theme and batch CLIs in `scripts/`.

**Does not own:** the `mermaid-validate` and `mermaid-prompt` hook checks in
`ai/shared/hooks/checks/`, which call this skill's scripts and are registered in `ai/harnesses/`;
and the diagram-writing agent `mermaid-diagrammer`, which uses this skill to write diagrams beside
a source document.
