---
type: Prompt
title: "swarm-development"
description: "Codex prompt for the Ruflo development swarm: plan, build, review and test one objective, one role at a time, in this session."
resource: /ai/harnesses/codex/prompts/swarm-development.md
argument-hint: "<objective>"
---

# swarm-development

Codex has no workflow runtime, so these steps run one after another in this session. The Claude
version, [swarm-development.js](../../claude/workflows/swarm-development.js), runs the same roles as
parallel agents. The mapping is in [ruflo-workflow-map.md](../ruflo-workflow-map.md).

The request that started this prompt names the objective.

1. Plan. Split the objective into at most five work items. Each item takes one role: architect,
   coder, tester or reviewer. For each coder item, name the files it may touch, and keep those lists
   disjoint.
2. Run the roles in this order: architect, coder, tester, reviewer. For each item, do the work,
   touch only the files it names, and carry a short summary of the earlier results forward.
3. Report the files changed, the checks run with their results, and any item you could not finish.
