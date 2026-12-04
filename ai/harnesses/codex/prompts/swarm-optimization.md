---
type: Prompt
title: "swarm-optimization"
description: "Codex prompt for the Ruflo optimization swarm: profile a target, then apply and re-measure one change per hotspot, keeping only confirmed changes, in this session."
resource: /ai/harnesses/codex/prompts/swarm-optimization.md
argument-hint: "<target>"
---

# swarm-optimization

Codex has no workflow runtime, so these steps run one after another in this session. The Claude
version, [swarm-optimization.js](../../claude/workflows/swarm-optimization.js), runs the hotspots in
parallel. The mapping is in [ruflo-workflow-map.md](../ruflo-workflow-map.md).

The request that started this prompt names the code path or service to optimize.

1. Profile. Measure the target with the project's own benchmark or profiler, without changing code.
   Record the command, the baseline numbers, and up to eight hotspots ranked by measured cost.
2. For each hotspot in turn, apply one minimal, behavior-preserving change that lowers its measured
   cost. Then re-measure the target and compare with the baseline.
3. Keep a change only when the measured cost fell and the tests still pass. Otherwise revert it and
   say so. Report each hotspot as confirmed or reverted, with its numbers.
