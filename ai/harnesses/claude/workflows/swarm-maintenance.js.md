---
type: Workflow
title: "swarm-maintenance"
description: "Runs the Ruflo maintenance swarm strategy as /swarm-maintenance: backup, test, update and verify, each step gated on the previous one."
resource: /ai/harnesses/claude/workflows/swarm-maintenance.js
timestamp: 2026-11-29T00:00:00Z
---

# swarm-maintenance

Claude workflow for Ruflo `swarm <task> --strategy maintenance`. A step that does not report ok stops the run, so later steps never act on a failed backup or test.
