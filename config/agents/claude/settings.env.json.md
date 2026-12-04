# settings.env.json.template

Reference template for routing Claude Code's Bash tool to Sill through the settings `env` block.

- Replace `<ABSOLUTE_PATH_TO_SILL_BASH_EXE>` with the absolute path to `bash.exe` (for example, the path printed by `Install-Oxide.ps1`). Use `\` or forward slashes. Do not use `~` or `%VAR%`: the env block is copied literally.
- The file must be named `bash.exe` (or `sh.exe`). Otherwise Claude Code silently falls back to Git Bash.
- Oxide does not write this file. The default route is the user environment variable set by `Install-Oxide.ps1`, which avoids editing `~/.claude/settings.json` (managed by the dotfiles harness). Use this block only when the harness owns that file and you accept its merge rules.
- Restart Claude Code after any change.
