---
type: Source File
title: message.mjs
description: Builds the systemMessage line every dotfiles hook shows the user, for both Claude Code and Codex.
resource: /ai/shared/hooks/message.mjs
tags: [hooks]
timestamp: 2026-11-29T00:00:00Z
---

# Schema
Exports `systemMessage(id, result, pass)`. Returns the check's `message`, else `<id>: blocked` on deny,
else `<id>: <first line of the added context>`, else the check's exported `PASS`, else `<id>: ok`.
