---
type: Prompt
title: "sparc-tdd"
description: "Codex prompt for the Ruflo SPARC TDD mode: for each behavior, write a failing test, make it pass with minimal code, then refactor with the tests green, in this session."
resource: /ai/harnesses/codex/prompts/sparc-tdd.md
argument-hint: "<behaviors, one per line>"
---

# sparc-tdd

Codex has no workflow runtime, so these cycles run one after another in this session. The Claude
version, [sparc-tdd.js](../../claude/workflows/sparc-tdd.js), has the same red, green and refactor
gates. The mapping is in [ruflo-workflow-map.md](../ruflo-workflow-map.md).

The request that started this prompt lists the behaviors to build, one per line.

For each behavior, in order:

1. Red. Write one failing test in the project's test framework. Run it and confirm that it fails for
   the right reason. Write no implementation yet. Stop the whole run if the test does not fail.
2. Green. Write the smallest code that makes that test pass. Do not change the test to make it pass.
   Stop the whole run if the test still fails.
3. Refactor. Clean up the code with the tests green. Keep the public behavior and the test file
   unchanged, then run the full test suite and report the result.
