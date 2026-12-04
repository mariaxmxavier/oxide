---
type: Reference
title: "OKF v0.3 format used here"
description: "Summary of the OKF v0.3 format: concepts, frontmatter, indexes and bundle layout."
resource: /ai/shared/skills/okf-docs/references/format.md
---

# OKF v0.3 format used here

Sources: the Google Cloud blog "Introducing OKF v0.3" (Nov 18, 2026) and the OKF tools page section
"Google Cloud Knowledge Catalog (the backend)". The normative SPEC.md lives at
https://github.com/open-knowledge-format/open-knowledge-format/blob/main/SPEC.md; check it before
relying on MUST/SHOULD wording. Read 2026-11-29.

- A bundle is a directory tree of `.md` files. A concept is one `.md` file. Its ID is the path minus `.md`.
- Frontmatter is YAML between `---` lines; `type` is required and open-vocabulary.
- Recommended: `title`, `description`, `resource`, `tags`, `timestamp` (RFC 3339 with an offset).
- Trust fields (optional): `generated: {by, at}`, `verified`, `sources`, `status`, `stale_after`.
  Actors are `<producer>/<version>`, `human:<id>` or `process:<id>`.
- v0.3: `superseded_by` on deprecated concepts. A `.md` file without `type` is skipped, so
  README.md and AGENTS.md can sit in a bundle.
- Unknown keys must be preserved; keys a producer invents should start `x-<producer>-`.
- Index files list concepts as bullets. The root `index.md` holds `okf_version`, `title`,
  `description` and `license`.
- Citations for external claims go under `# Citations`, numbered.
