# ruflo

Ruflo coordination MCP server, shared by Claude Code and Codex.

<<<<<<< HEAD
* [start.mjs](start.mjs.md) - Starts `ruflo mcp start` over stdio using the pinned npm release.
* `.mcp.json` - Claude plugin MCP declaration; runs `start.mjs` from the plugin root.
=======
* [start.mjs](start.mjs.md) - Starts `ruflo mcp start` over stdio: the Xavier-bundled CLI from `XAVIER_RUFLO_CLI`, else the pinned `ruflo@3.80.12` npm release.
* [.mcp.json](.mcp.json.md) - Claude plugin MCP declaration; runs `start.mjs` from the plugin root.
>>>>>>> xavier/a-assets
* [.claude-plugin/](.claude-plugin/index.md) - Declares the folder as the `ruflo-mcp` Claude plugin. Claude links it as `~/.claude/skills/ruflo-mcp`; Codex links it as `$CODEX_HOME/mcp/ruflo` and starts it from `config.toml` `[mcp_servers.ruflo]`.
