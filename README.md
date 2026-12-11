# oxide

High-performance infrastructure for AI coding agents on native Windows. Oxide is a modular, deterministic and token-efficient toolkit designed to configure, extend and orchestrate Codex and Claude Code, combining Rust's execution performance with Python's AI ecosystem.

Oxide's installer is the `oxide` command (crate `cli/`). It sets up the Sill Bash runtime, the Oxide shims, the log layout and the agent configuration in one run, and prints each step as it goes, the same way a dotfiles install does.

## Quick start

1. Sign in to Git, Claude Code and Codex yourself, in PowerShell or bash. Oxide never logs in and never handles credentials. Git runs with `GIT_TERMINAL_PROMPT=0` and `GCM_INTERACTIVE=Never`, so a missing login fails instead of prompting.
2. From the repository root, run:

   ```powershell
   .\bootstrap\windows\installation\Install-Oxide.ps1 -Verbose -Force
   ```

   The bootstrap installs `oxide` with `cargo install --locked` into `%USERPROFILE%\.oxide\bin` and then runs `oxide install --verbose --force`. You can also run the same command yourself once `oxide` is on PATH:

   ```powershell
   oxide install --verbose --force
   ```

3. Restart your terminal so PATH and `SILL_TRACE` take effect.
4. Check the result at any time with `oxide status`.

Requirements: Windows 10 or 11, the Rust toolchain (`cargo`) on PATH, `git.exe`, `curl.exe`, `certutil.exe` and `tar.exe` (shipped with Windows 10 and later), and `dotfiles` on PATH (it comes from the separate dot-cli checkout). A failing `dotfiles install` stops the install.

## What gets installed and where

Paths are relative to `%USERPROFILE%` (`~`) and `%LOCALAPPDATA%`. Nothing is written elsewhere, except the two user environment variables and the user PATH entry described below.

| what | where |
|---|---|
| Oxide binaries (`oxide.exe`, `oxide-shell.exe`, `oxide-rtk.exe`) | `~/.oxide/bin` |
| rtk binary (installed by `oxide-rtk install`) | `~/.oxide/bin/rtk.exe` |
| rtk release zip and extraction (pinned in `dependencies/rtk/dependency.toml`) | `%LOCALAPPDATA%\Oxide\rtk\<version>\` |
| Sill shim | `~/.oxide/bin/sill-bash.exe` |
| Sill release (pinned in `dependencies/sill/dependency.toml`) | `%LOCALAPPDATA%\Oxide\sill\<version>\sill\` |
| Sill release zip, SHA-256 checked | `%LOCALAPPDATA%\Oxide\sill\<version>\` |
| Sill fork source and build | `%LOCALAPPDATA%\Oxide\src\sill` (or `--source`) |
| Overwritten upstream files (kept as `*.orig`) | `%LOCALAPPDATA%\Oxide\sill\<version>\sill\` |
| Environment backups, taken only when a value changes | `%LOCALAPPDATA%\Oxide\backups\<timestamp>\env.json` |
| Installed dependency pins for status and uninstall | `%LOCALAPPDATA%\Oxide\pins.json` |
| Runtime and install logs | `~/.oxide/logs` (per-session shell traces under `sessions/`) |
| Claude Code shell and Codex `shell_path` | user environment and agent configuration (see below) |

Steps, in order (`oxide install` prints each one):

1. Run `dotfiles install` (with `--force` when you pass it). It runs first, because it copies `~/.claude/settings.json` and the Codex config from the harness image, and the later steps add their hooks to them. `dotfiles` (from the dot-cli checkout) must be on PATH; if `dotfiles install` fails, the install stops here. Step 1 runs on every install, even when it would otherwise be skipped.
2. Read the pinned manifests (`dependencies/sill` and `dependencies/codex`).
3. Download the Sill zip and verify its SHA-256 against the pin.
4. Extract the zip.
5. Obtain the Sill fork source at the pinned commit.
6. Build the fork with `cargo build --release --locked`.
7. Overlay the fork `bash.exe` as `bash.exe` and `sh.exe`.
8. Build and install `oxide.exe`, `oxide-shell.exe` and `oxide-rtk.exe` into `~/.oxide/bin` (`cargo build --release --locked -p oxide-shell -p oxide-rtk`).
9. Create `~/.oxide/bin/sill-bash.exe` (a symlink, or a hard link or copy when links are not allowed).
10. Create the log layout under `~/.oxide/logs`.
11. Validate the shell for Claude Code (`oxide-shell configure claude --dry-run`). This runs before any environment change.
12. Set the user environment: `SILL_TRACE` and `CLAUDE_CODE_GIT_BASH_PATH`, and prepend `~/.oxide/bin` to the user PATH if it is absent. The Sill directory is never added to PATH.
13. Write the Codex `[windows] shell_path` with `oxide-shell configure codex`.
14. Register the subagent `PreToolUse` hook in `~/.claude/settings.json` with `oxide-shell configure claude` (see below).
15. Install rtk with `oxide-rtk install`, which writes `~/.oxide/bin/rtk.exe` and, unless `--home` or `--local-app-data` is given, adds rtk's Claude Code and Codex hooks. Step 15 runs on every install, even when rtk is already installed, because step 1 re-copies the agent config and removes those hooks. Re-running is safe: the download is skipped when the cached zip hash matches.
16. Verify the shell with `oxide-shell verify`.

Each step first runs a read-only check. A satisfied step prints `skipped (already done)` and is not applied again, unless you pass `--force`.

## Commands

```
oxide install   [--verbose] [--force] [--dry-run] [--home <dir>] [--local-app-data <dir>] [--source <dir>]
oxide uninstall [--dry-run] [--home <dir>] [--local-app-data <dir>]
oxide status    [--home <dir>] [--local-app-data <dir>]
oxide --help
```

| flag | meaning |
|---|---|
| `--verbose` | print each child command line under its step, indented with `\|` |
| `--force` | run every step, even when its check is satisfied |
| `--dry-run` | run the checks only, print `planned` for each step, write nothing (no files, environment or logs) |
| `--home <dir>` | base for `~/.oxide`. Default: `%USERPROFILE%` |
| `--local-app-data <dir>` | base for the `Oxide\` folder. Default: `%LOCALAPPDATA%` |
| `--source <dir>` | existing Sill fork checkout to build from, instead of cloning |

When `--home` or `--local-app-data` is given, the user environment is not changed and the real `~/.codex` is not touched. Use these two flags to try Oxide in a temporary folder.

Exit codes: `0` every step ok, skipped or warned; `1` a step failed (or `status` found a missing step); `2` usage error.

Output: each step prints `[n/N] <name> ... <result>`, where the result is `ok`, `skipped (...)`, `warn: ...`, `FAILED: ...` or `planned: ...`. A warning never stops the run. A failure stops it, and the message says to fix the cause and rerun. Completed steps are skipped on the rerun.

Every executed step is also appended to `~/.oxide/logs/oxide/installation.jsonl`.

### Uninstall

```powershell
oxide uninstall
```

Uninstall works from any directory once an install has saved its dependency pins. For an older installation without saved pins, run uninstall from the Oxide repository checkout.

First removes rtk: unless `--home` or `--local-app-data` is given, runs `rtk init -g --uninstall` and `rtk init -g --codex --uninstall` (a failure there is a warning), then removes `rtk.exe` and `oxide-rtk.exe` from `~/.oxide/bin`. Then restores `SILL_TRACE` and `CLAUDE_CODE_GIT_BASH_PATH` from the newest backup (or removes them when they were not set before), removes the `~/.oxide/bin` PATH entry, removes `sill-bash.exe` and `oxide-shell.exe`, and removes the installed Sill version folder. The Claude `PreToolUse` hook in `~/.claude/settings.json` is not removed: `oxide-shell` has no removal command yet, so delete the `hooks.PreToolUse` entry whose command is `~/.oxide/bin/oxide-shell.exe hook claude-pre-tool-use` by hand (the file is backed up as `settings.json.oxide-bak-<timestamp>` before each change). It keeps `%LOCALAPPDATA%\Oxide\src`, the other backups and the logs. The Codex `[windows] shell_path` is left in place; the summary says so. `oxide.exe` is still running during uninstall, so `~/.oxide/bin` may need to be removed by hand after the process exits.

### Status

```powershell
oxide status
```

Runs the read-only check for every install step and prints each result. It changes nothing.

## Day-to-day use

After installing, use Claude Code and Codex as usual. Claude Code reads `CLAUDE_CODE_GIT_BASH_PATH` from the terminal environment. Codex uses Sill when the selected Codex binary supports `[windows] shell_path`.

Subagent traces: `oxide-shell hook claude-pre-tool-use` is a Claude Code `PreToolUse` hook for the `Bash` tool. When a Bash call comes from a subagent (the hook input has a non-empty `agent_id`), it prefixes the command with `export SILL_AGENT_PATH='<chain>'`, where `<chain>` is any inherited `SILL_AGENT_PATH` followed by the `agent_id`. Sill then writes the call under that agent chain. The hook never blocks a tool call: unusable input produces no output and exit code 0. Environment variables used by the shell layer: `SILL_TRACE` (flat trace file), `SILL_PARENT_SESSION_ID` (one-level parent, kept as an alias), `SILL_AGENT_PATH` (agent chain below the session, `/`-separated, segments limited to `[A-Za-z0-9._-]`), and `CODEX_SESSION_ID` / `CODEX_THREAD_ID` (Codex session and thread; the thread is appended to the chain when it differs from the session). `~/.oxide/bin/oxide-shell.exe` must exist for the hook to run.

| When | What to run |
|---|---|
| Check that everything is still wired up | `oxide status` |
| See which shell commands the agents ran | read `~/.oxide/logs/shell/sill/invocations.jsonl` (one `start` and one `exit` line per command) |
| See the commands of one agent session | read `~/.oxide/logs/sessions/<agent>/<session-id>/shell/sill/invocations.jsonl`. A subagent's commands are under `agents/<seg1>/agents/<seg2>/...` below its session (one `agents/` segment per level of nesting). Used when the session id is set, otherwise the flat file is written. |
| After a Codex update | `oxide install` checks whether the Codex executable supports `shell_path` |
| After pulling a new Oxide or Sill version | `oxide install` (steps already done are skipped) |
| Something broke, or a new machine | `oxide install --force` |
| Remove Oxide | `oxide uninstall` (restores your previous environment values) |

Oxide tracks the latest Codex release. The `[windows] shell_path` patch is based on the `patch_base` tag in `dependencies/codex/dependency.toml`. Normal configuration tests whether the installed executable recognizes the setting. It still writes the setting if the probe cannot confirm support and reports a warning. `oxide status` checks the value in the configuration file.

## Credentials

Oxide does not log in to Git, Claude Code or Codex, does not read or store tokens, and does not write credentials to any file, log or environment variable. Sign in beforehand in your own shell. Oxide's only network access is the pinned Sill download and the Git clone of the Sill fork, both with TLS 1.2 or later.

## Forks

- The Sill and Codex forks are separate repositories, synced with their upstreams (`gh repo sync <fork> --branch main`).
- Oxide patches live on `oxide/*` branches in the forks. They are never pushed or PR'd upstream.
- Sill license status: Oxide's changes are MIT (`LICENSE-OXIDE-CHANGES` in the Sill fork). The request for an upstream license is open. [Sill issue #3](https://github.com/lemonadesaltbagel/sill/issues/3)

## Repository layout

- `cli/`: the `oxide` installer crate (domain, application, infrastructure and entrypoints layers).
- `integrations/shell/`: `oxide-shell`, which configures Claude Code and Codex and verifies the shell.
- `integrations/rtk/`: `oxide-rtk`, which installs rtk and wires its agent hooks; `oxide install` runs it.
- `bootstrap/windows/`: PowerShell bootstrap scripts.
- `dependencies/`: pinned Sill, Codex and rtk manifests (`dependencies/rtk` is the rtk release).
- `docs/`: phase 1 specification, decision records and integration research.
