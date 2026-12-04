# claude

Claude Code user-directory image: settings, hooks adapter, status line, keybindings.

* [hooks/](hooks/index.md) - Claude Code adapter that runs the shared hook checks.
* [schemas/](schemas/index.md) - Vendored Claude Code JSON schemas for settings, hooks and keybindings.
* [statusline/](statusline/index.md) - Claude Code status line and subagent rows.
* [workflows/](workflows/index.md) - Reserved for Claude Code workflow scripts.
* [CLAUDE.md](CLAUDE.md) - User-level Claude Code instructions, linked to ~/.claude/CLAUDE.md by harness.toml.
* [harness.toml](harness.toml.md) - Image of the Claude Code user directory that `dotfiles claude apply` and `clean` enforce.
* [keybindings.json](keybindings.json.md) - Claude Code keybindings, installed as ~/.claude/keybindings.json.
* [keybindings.md](keybindings.md) - Documents keybindings.json: the Claude Code key bindings this harness changes and why.
* [README.md](README.md) - The image of the Claude Code user directory (`~/.claude`, or `$CLAUDE_CONFIG_DIR` when set).
* [settings.json](settings.json.md) - Claude Code user settings; `hooks` and `permissions` are rendered from shared intent.
* [mods/](mods/index.md) - Claude Code mods managed by this harness.
