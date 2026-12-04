---
type: Command
title: "Claude Code Hooks for claude-flow"
description: "Automatically coordinate, format, and learn from Claude Code operations using hooks."
resource: /ai/shared/ruflo/commands/hooks/xavier-overview.md
---

# Claude Code Hooks for claude-flow

## Purpose
Automatically coordinate, format, and learn from Claude Code operations using hooks.

## Available Hooks

### Pre-Operation Hooks
- **xavier-pre-edit**: Validate and assign agents before file modifications
- **pre-bash**: Check command safety and resource requirements
- **xavier-pre-task**: Auto-spawn agents for complex tasks

### Post-Operation Hooks
- **xavier-post-edit**: Auto-format code and train neural patterns
- **post-bash**: Log execution and update metrics
- **post-search**: Cache results and improve search patterns

### MCP Integration Hooks
- **mcp-initialized**: Persist swarm configuration
- **agent-spawned**: Update agent roster
- **task-orchestrated**: Monitor task progress
- **neural-trained**: Save pattern improvements

### Session Hooks
- **notify**: Custom notifications with swarm status
- **xavier-session-end**: Generate summary and save state
- **session-restore**: Load previous session state

## Configuration
Hooks are configured in `.claude/settings.json`:

```json
{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "^(Write|Edit|MultiEdit)$",
        "hooks": [{
          "type": "command",
          "command": "npx claude-flow hook pre-edit --file '${tool.params.file_path}'"
        }]
      }
    ]
  }
}
```

## Benefits
- 🤖 Automatic agent assignment based on file type
- 🎨 Consistent code formatting
- 🧠 Continuous neural pattern improvement
- 💾 Cross-session memory persistence
- 📊 Performance metrics tracking

## See Also
- [Pre-Edit Hook](./xavier-pre-edit.md)
- [Post-Edit Hook](./xavier-post-edit.md)
- [Session End Hook](./xavier-session-end.md)