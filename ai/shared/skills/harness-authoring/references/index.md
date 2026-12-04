# references

Authoring references per item kind.

* [agents.md](agents.md) - An agent is a thin worker: a role, one job, a dispatch contract, and the skills it follows.
* [hooks.md](hooks.md) - A hook is written once as a pure check and bound per harness from one inventory entry.
* [skills.md](skills.md) - One folder serves both harnesses: Claude reads `~/.claude/skills/<name>/SKILL.md` (a link to `ai/shared/skills`), Codex reads `~/.agents/skills/<name>/SKILL.md` (one link per skill).
* [workflows.md](workflows.md) - A workflow is a JavaScript script that Claude Code runs to orchestrate many subagents.
