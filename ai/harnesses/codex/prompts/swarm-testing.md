---
type: Prompt
title: "swarm-testing"
description: "Codex prompt for the Ruflo testing swarm: run each independent test area with the project's own command, then group failures by root cause, in this session."
resource: /ai/harnesses/codex/prompts/swarm-testing.md
argument-hint: "<target and test areas>"
---

# swarm-testing

Codex has no workflow runtime, so these steps run one after another in this session. The Claude
version, [swarm-testing.js](../../claude/workflows/swarm-testing.js), runs each area as a parallel
agent. The mapping is in [ruflo-workflow-map.md](../ruflo-workflow-map.md).

The request that started this prompt names the application and its independent test areas.

1. For each test area, run the suite with the project's own test command. Do not invent a command.
   Record the command, the exit code, the pass and fail counts, and the exact text of each failure.
2. Group the failures by probable root cause. For each group, name the failing tests, the evidence,
   and whether it looks like a code, test or environment problem.
3. Say so for any area that produced no result.
