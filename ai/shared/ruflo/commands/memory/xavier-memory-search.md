---
type: Command
title: "xavier-memory-search"
description: "Search through stored memory."
resource: /ai/shared/ruflo/commands/memory/xavier-memory-search.md
---

# xavier-memory-search

Search through stored memory.

## Usage
```bash
npx claude-flow memory search [options]
```

## Options
- `--query <text>` - Search query
- `--pattern <regex>` - Pattern matching
- `--limit <n>` - Result limit

## Examples
```bash
# Search memory
npx claude-flow memory search --query "authentication"

# Pattern search
npx claude-flow memory search --pattern "api-.*"

# Limited results
npx claude-flow memory search --query "config" --limit 10
```
