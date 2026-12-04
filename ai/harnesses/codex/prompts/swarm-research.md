---
type: Prompt
title: "swarm-research"
description: "Codex prompt for the Ruflo research swarm: research sub-questions, verify each claim against its source, then write the report, in this session."
resource: /ai/harnesses/codex/prompts/swarm-research.md
argument-hint: "<topic>"
---

# swarm-research

Codex has no workflow runtime, so these steps run one after another in this session. The Claude
version, [swarm-research.js](../../claude/workflows/swarm-research.js), runs the sub-questions as
parallel agents. The mapping is in [ruflo-workflow-map.md](../ruflo-workflow-map.md).

The request that started this prompt names the research topic.

1. Plan. Split the topic into at most six independent sub-questions.
2. Research each sub-question. For every claim, record the source URL or file path. List separately
   any claim you could not source.
3. Verify. Check each claim against its recorded source. Drop any claim the source does not support,
   and say why.
4. Write the report from the verified claims only, with the sources inline.
