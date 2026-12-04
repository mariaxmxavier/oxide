---
type: Command
title: "xavier-agent-metrics"
description: "View agent performance metrics."
resource: /ai/shared/ruflo/commands/monitoring/xavier-agent-metrics.md
---

# xavier-agent-metrics

View agent performance metrics.

## Usage
```bash
npx claude-flow agent metrics [options]
```

## Options
- `--agent-id <id>` - Specific agent
- `--period <time>` - Time period
- `--format <type>` - Output format

## Examples
```bash
# All agents metrics
npx claude-flow agent metrics

# Specific agent
npx claude-flow agent metrics --agent-id agent-001

# Last hour
npx claude-flow agent metrics --period 1h
```
