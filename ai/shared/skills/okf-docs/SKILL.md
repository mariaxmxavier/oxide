---
name: okf-docs
description: Use this skill when a task created or wrote files and documentation is needed, or when the okf-docs Stop hook blocks the end of a task listing missing OKF documents; it writes each document in the Open Knowledge Format (OKF v0.3) so Google Cloud Knowledge Catalog can ingest the repository as a bundle.
metadata:
  area: documentation
type: Skill
title: "okf-docs"
resource: /ai/shared/skills/okf-docs/SKILL.md
---

# OKF documentation

The `okf-docs` Stop hook checks indexes for folders containing written files and OKF frontmatter
for written Markdown concepts. It does not require a sidecar document for every source or asset file.

## Quick start

When creating `docs/api/client.md`, make that Markdown file an OKF concept and update the indexes
for its folder and every parent folder up to the repository root:

```markdown
---
type: Source File
title: Client API
description: HTTP client API documentation.
resource: /docs/api/client.md
tags: [api]
timestamp: 2026-11-29T00:00:00Z
generated:
  by: claude-code/2.1.326
  at: 2026-11-29T12:00:00Z
---

# Client API

Describes the public HTTP client API.
```

```markdown
<!-- docs/api/index.md -->
# api

* [client.md](client.md) - HTTP client API documentation.
```

The root `index.md` carries the bundle metadata:

```markdown
---
okf_version: "0.3"
title: Repository name
description: What the repository covers and when to use it.
---

# Repository name

* [src](src/index.md) - Application source.
```

## Rules

- Do not create a documentation sidecar for every source, asset, or other non-Markdown file. Only
  document a Markdown file when the task creates or edits it as a documentation concept; put that
  documentation in the Markdown file itself with OKF frontmatter.
- Add or update `index.md` in every folder containing a created file and each parent folder up to
  the root. Indexes list Markdown concepts and subfolders, not source files that have no OKF page.
- A Markdown concept you create is itself the document; do not create a second sidecar for it.
- Every concept's frontmatter has a non-empty `type`. Add `title`, `description`, and `resource`
  (the repo-relative path with a leading `/`). `tags`, `timestamp` and `generated` are optional.
- Folder `index.md` files have no frontmatter. They list each concept or subfolder as a bullet
  `* [name](path) - one-line description`, under a `#` heading.
- The root `index.md` alone carries `okf_version: "0.3"` in frontmatter.
- Never use `index.md` or `log.md` for a concept. `log.md` is optional and is dated `## YYYY-MM-DD`.
- Links are relative or start with `/` for the bundle root. Do not invent a link to a missing file.

| Mistake | Why it fails | Do instead |
|---|---|---|
| Creating `source.ts.md` for every source file | non-Markdown files do not need OKF sidecars | document Markdown concepts in place and maintain folder indexes |
| Frontmatter without `type` | a concept without `type` is skipped by OKF consumers | add `type: <kind>` (for example `Source File`) |
| Listing only the root `index.md` | folders on the path are also checked | add `index.md` to each folder that holds a created file |
| Putting `okf_version` in a non-root index | the root is the only place it is read | keep it to the root `index.md` |

## Before you hand over

| Question | If not | Action |
|---|---|---|
| Does every created Markdown concept have OKF frontmatter with `type`? | the hook denies the stop | add frontmatter to that Markdown file |
| Does every folder on the path have an `index.md` listing its Markdown concepts and subfolders? | the hook denies the stop | add or update the bullet list |
| Is the root `index.md` present with `okf_version: "0.3"`? | the hook denies the stop | create it |

## Boundary

**Owns:** the OKF document shape this repository uses for created files and folders, and the
`okf-docs` Stop check's expectations (`ai/shared/hooks/checks/okf-docs.mjs`).

**Does not own:** the OKF specification itself (see `references/format.md`), the hook registration
(`harness-authoring`), and Knowledge Catalog upload, which is a separate `kcmd push` step.
