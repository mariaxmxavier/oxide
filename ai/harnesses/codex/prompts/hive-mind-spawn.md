---
type: Prompt
title: "hive-mind-spawn"
description: "Codex prompt for the Ruflo hive-mind pattern: plan worker tasks, do them, then take a three-pass majority vote on the combined result, in this session."
resource: /ai/harnesses/codex/prompts/hive-mind-spawn.md
argument-hint: "<objective>"
---

# hive-mind-spawn

Codex has no workflow runtime, so these steps run one after another in this session. The Claude
version, [hive-mind-spawn.js](../../claude/workflows/hive-mind-spawn.js), runs the workers in
parallel and the voters as separate agents. The mapping is in
[ruflo-workflow-map.md](../ruflo-workflow-map.md).

The request that started this prompt names the objective.

1. Queen plans. Split the objective into at most five self-contained worker tasks. Each task names
   the files it may touch.
2. Workers. Do each task in turn. Touch only the files its task names. Record what changed and what
   was verified.
3. Consensus. Review the combined worker results three times, once per pass, and vote approve or
   reject on each pass with a reason. The result is approved when more than half the passes approve.
   These passes are not independent reviewers, so say so in the report.
4. Report the vote, the reasons, and each worker's result.
