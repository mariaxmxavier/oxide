---
type: Script
title: start.mjs
description: Launches the Ruflo MCP server over stdio for Claude Code and Codex.
resource: /ai/shared/mcp/ruflo/start.mjs
---

# start.mjs

<<<<<<< HEAD
Runs `ruflo mcp start` with the current Node and the pinned npm release. Update `RUFLO_VERSION`
when a new release has passed compatibility checks. Codex imports the module and calls `main()`.
=======
Runs `ruflo mcp start`. With `XAVIER_RUFLO_CLI` set it runs that Ruflo CLI with the current Node;
otherwise `npx -y ruflo@3.80.12 mcp start` (through the shell on Windows, where npx is a `.cmd`
shim). Bump `RUFLO_VERSION` with the Ruflo gitlink in xavier-cli. `rufloCommand()` and `main()` are exported; Codex imports the module and calls `main()`.
>>>>>>> xavier/a-assets
