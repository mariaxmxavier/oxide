# config.windows.toml.template

Reference fragment for the `[windows] shell_path` setting added by the Oxide Codex patch.

- `shell_path` must be an absolute path to an existing `bash.exe` (Sill). Codex rejects relative paths, directories, PowerShell and unknown shells at config load; there is no fallback.
- Unset means unchanged upstream behavior (PowerShell on Windows).
- `Set-OxideAgentConfiguration.ps1` applies this through `oxide-shell configure codex`, which takes a timestamped backup of `config.toml` first.
- Profile-scoped values (`[profiles.<name>.windows]`) are covered only if the patch verifies the profile merge (ADR 0002).
