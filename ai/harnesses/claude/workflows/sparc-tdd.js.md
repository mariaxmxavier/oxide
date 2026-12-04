---
type: Workflow
title: "sparc-tdd"
description: "Runs the Ruflo SPARC TDD mode as /sparc-tdd: for each behavior, write a failing test, make it pass with minimal code, then refactor with the tests green."
resource: /ai/harnesses/claude/workflows/sparc-tdd.js
timestamp: 2026-11-29T00:00:00Z
---

# sparc-tdd

Claude workflow for Ruflo SPARC `tdd` mode. A cycle stops the run when its test does not fail first or does not pass after the change.
