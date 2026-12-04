# oxide
High-performance infrastructure for AI coding agents on native Windows.  Oxide is a modular, deterministic and token-efficient toolkit designed to configure, extend and orchestrate Codex and Claude Code, combining Rust's execution performance with Python's AI ecosystem.

## Day-to-day use

After one install you don't run Oxide day to day. Use Claude Code and Codex as usual, in any terminal: their shell commands run in Sill's native `bash.exe`, because the install points both agents at it (`CLAUDE_CODE_GIT_BASH_PATH` for Claude Code, `[windows] shell_path` for Codex).

| When | What to run |
|---|---|
| Check that everything is still wired up | `oxide status` |
| See which shell commands the agents ran | read `~/.oxide/logs/shell/sill/invocations.jsonl` (one `start` and one `exit` line per command) |
| After a Codex update | `oxide status`: a "review needed" warning means the Oxide Codex patch should be rebased; everything keeps working meanwhile |
| After pulling a new Oxide or Sill version | `oxide install` (steps already done are skipped) |
| Something broke, or a new machine | `oxide install --force` |
| Remove Oxide | `oxide uninstall` (restores your previous environment values) |

Authentication is your responsibility: sign in to git, Claude Code and Codex in pwsh or bash beforehand. Oxide never handles credentials.
