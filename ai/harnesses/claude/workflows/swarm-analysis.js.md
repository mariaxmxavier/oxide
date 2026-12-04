---
type: Workflow
title: "swarm-analysis"
description: "Runs the Ruflo analysis swarm strategy as /swarm-analysis: parallel read-only analysts cover separate scope items and a reporter merges the findings."
resource: /ai/harnesses/claude/workflows/swarm-analysis.js
timestamp: 2026-11-29T00:00:00Z
---

# swarm-analysis

Claude workflow for Ruflo `swarm <objective> --strategy analysis`. One analyst per scope item runs in parallel; the analysts must not edit files.
