---
type: Command
title: "xavier-swarm-init"
description: "Initialize a new swarm with specified topology."
resource: /ai/shared/ruflo/commands/swarm/xavier-swarm-init.md
---

# xavier-swarm-init

Initialize a new swarm with specified topology.

## Usage
```bash
npx claude-flow swarm init [options]
```

## Options
- `--topology <type>` - Swarm topology (mesh, hierarchical, ring, star)
- `--max-agents <n>` - Maximum agents
- `--strategy <type>` - Distribution strategy

## Examples
```bash
npx claude-flow swarm init --topology mesh
npx claude-flow swarm init --topology hierarchical --max-agents 8
```
