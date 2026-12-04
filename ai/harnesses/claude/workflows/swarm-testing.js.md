---
type: Workflow
title: "swarm-testing"
description: "Runs the Ruflo testing swarm strategy as /swarm-testing: parallel testers run independent test areas and a triager groups the failures with evidence."
resource: /ai/harnesses/claude/workflows/swarm-testing.js
timestamp: 2026-11-29T00:00:00Z
---

# swarm-testing

Claude workflow for Ruflo `swarm <target> --strategy testing`. One tester per area runs in parallel; one triager groups failures.
