---
type: Workflow
title: "sparc-pipeline"
description: "Runs the Ruflo SPARC orchestrator as /sparc-pipeline in five phases: specification, pseudocode, architecture, refinement with TDD, and completion."
resource: /ai/harnesses/claude/workflows/sparc-pipeline.js
timestamp: 2026-11-29T00:00:00Z
---

# sparc-pipeline

Claude workflow for Ruflo `sparc run sparc <task>`. Each phase receives the outputs of the phases before it.
