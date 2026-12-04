---
type: Prompt
title: "swarm-maintenance"
description: "Codex prompt for the Ruflo maintenance swarm: back up, record a test baseline, make the change, then verify, stopping at the first failed step, in this session."
resource: /ai/harnesses/codex/prompts/swarm-maintenance.md
argument-hint: "<maintenance task>"
---

# swarm-maintenance

Codex has no workflow runtime, so these steps run one after another in this session. The Claude
version, [swarm-maintenance.js](../../claude/workflows/swarm-maintenance.js), uses the same four
steps with a gate between them. The mapping is in [ruflo-workflow-map.md](../ruflo-workflow-map.md).

The request that started this prompt names the maintenance task.

1. Backup. Record a restorable state: a git ref, or a copy of the files the task touches. Do not
   change the code.
2. Test. Run the project test suite and record the baseline before any change.
3. Update. Make the change the task asks for, and keep the diff limited to it.
4. Verify. Run the test suite again and compare it with the baseline. Report any new failure.

If a step does not succeed, stop there. Do not run the later steps on a failed backup or test.
