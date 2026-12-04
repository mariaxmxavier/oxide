---
type: Prompt
title: "swarm-analysis"
description: "Codex prompt for the Ruflo analysis swarm: analyze each part of a system read-only, then merge the findings into one ranked report, in this session."
resource: /ai/harnesses/codex/prompts/swarm-analysis.md
argument-hint: "<objective and scope paths>"
---

# swarm-analysis

Codex has no workflow runtime, so these steps run one after another in this session. The Claude
version, [swarm-analysis.js](../../claude/workflows/swarm-analysis.js), runs one analyst per part in
parallel. The mapping is in [ruflo-workflow-map.md](../ruflo-workflow-map.md).

The request that started this prompt names the objective and the paths to split.

1. Split the named scope into its parts: one part per path or component.
2. Analyze each part for the objective. Do not edit files. For each finding, give the file and line,
   a severity and the evidence.
3. Merge the findings into one report. Remove duplicates, rank by severity, and mark any conflicting
   conclusions between parts.

Codex custom agents have no read-only sandbox per agent, so read-only is an instruction in this
prompt, not an enforced limit.
