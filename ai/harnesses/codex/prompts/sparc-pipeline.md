---
type: Prompt
title: "sparc-pipeline"
description: "Codex prompt for the Ruflo SPARC orchestrator: specification, pseudocode, architecture, refinement with TDD, and completion, run in order in this session."
resource: /ai/harnesses/codex/prompts/sparc-pipeline.md
argument-hint: "<task>"
---

# sparc-pipeline

Codex has no workflow runtime, so these phases run in order in this session. The Claude version,
[sparc-pipeline.js](../../claude/workflows/sparc-pipeline.js), uses the same five phases with a stop
between them. The mapping is in [ruflo-workflow-map.md](../ruflo-workflow-map.md).

The request that started this prompt names the system to build.

1. Specification. Clarify the objective into functional requirements, edge cases and constraints.
   Never hard-code environment variables or secrets.
2. Pseudocode. Write high-level pseudocode for each requirement, with a named test case for each.
3. Architecture. Design the modules and service boundaries. Keep every file under 500 lines and
   every module testable on its own.
4. Refinement. Implement with TDD: write the tests from step 2 first, then the code, then debug and
   optimize until the tests pass.
5. Completion. Integrate the modules, document usage, review the change for security problems, and
   write a post-deployment monitoring plan.

Report what each phase produced and the file paths it wrote. Stop at a phase that produces nothing.
