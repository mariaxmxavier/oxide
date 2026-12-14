# Oxide

Oxide is an independent Windows Bash distribution built in Rust. Its shell engine is upstream [Brush](https://github.com/reubeno/brush), locked in this Cargo workspace as `brush-shell` 0.5.0 (MIT). Oxide owns the Windows distribution: the `bash.exe` and `sh.exe` entry points, the installer, the lifecycle commands, and the shell-compatibility checks.

Oxide does not install, launch, or provision Claude Code or Codex. Both agents are optional clients that users install and update themselves. Oxide must install and run with neither agent present.

Status: pre-release. Open implementation and release items are listed in [TODO.md](TODO.md). Release evidence and the product audit are in [docs/verification/release.md](docs/verification/release.md).

## Install

Requirements: Windows 10 or 11, PowerShell 7 (`pwsh`; Windows PowerShell 5.1 is not supported), and the Rust toolchain (`rustup` and `cargo`). From this checkout, run:

```powershell
.\bootstrap\windows\installation\Install-Oxide.ps1
```

Or run the Rust installer directly:

```powershell
cargo run --locked -p oxide -- install
```

The installer builds the locked workspace, including the Brush engine and the `bash` and `sh` launchers, installs the pinned RTK release, and installs the shell files under `~/.oxide`. `oxide install --dry-run` (or `-WhatIf` through the wrapper) previews every change without writing. `oxide status` reports the installed state.

`CLAUDE_CODE_GIT_BASH_PATH` points at the stable `~\.oxide\oxide\bash.exe` (with `sh.exe` and the engine beside it), not into a versioned release, so running Claude Code sessions keep a shell across reinstalls. Claude Code accepts only a file named `bash.exe` or `sh.exe` (a copy named `oxide.exe` was tested and rejected; the evidence is in [windows-shell.md](docs/verification/windows-shell.md#claude-code-shell-name-evidence-2026-12-13)), so the Oxide name is the directory and everything the user or an agent reads calls the shell the Oxide shell. The release an install replaces is kept for one more install when the configured path used to name it. The installer manages four user environment values: `CLAUDE_CODE_GIT_BASH_PATH`, `OXIDE_TRACE_PATH`, `OXIDE_RTK_PATH`, and the user `Path`. It does not write `[windows] shell_path` for Codex; Codex uses the PATH shim and the `oxide` MCP server instead, described under [Codex](#codex). Before Oxide overwrites a user environment value, it saves the prior value under `%LOCALAPPDATA%\Oxide\backups\`. RTK is dispatched by the shell. `oxide install` also configures RTK globally with the pinned executable (`rtk init -g` for Claude Code and `rtk init -g --codex` for Codex, which write RTK's instruction files and the Codex hook) and enables RTK telemetry. It removes RTK's own Claude Code `PreToolUse` hook, because the `oxide-shell` hook is the single Bash rewrite point for Claude Code.

## Layout

| Component | Purpose |
| --- | --- |
| `runtime/` | `bash` and `sh` launchers and the `oxide-brush-engine` binary, built on `brush-shell` with its bundled coreutils feature |
| `cli/` | Installer, `status`, and `uninstall` commands, and the install layout |
| `integrations/shell/` | `oxide-shell` helper: `verify`, `configure claude|codex`, `mcp` (the `oxide` MCP server), `doctor codex`, `doctor claude`; and the `oxide-codex` PATH shim |
| `vendor/brush-core/` | Pinned Brush core with Oxide's external-command RTK dispatch patch |
| `dependencies/rtk/` | Immutable Windows RTK release and executable hash pin |
| `bootstrap/windows/` | PowerShell wrappers that delegate to the CLI |
| `docs/verification/` | Windows verification procedure, release record, product audit, and notices |

Installed paths:

```text
~/.oxide/
  bin/oxide-shell.exe           Claude Code PreToolUse hook helper and Codex MCP server
  bin/codex.exe                 Codex PATH shim (oxide-codex)
  doctor.lock                   serialises `oxide-shell doctor codex --fix`
  releases/<id>/bin/bash.exe    active runtime release (immutable per release id)
  releases/<id>/bin/sh.exe
  install.json                  record of the active release and prior environment values
  install-transaction.json      journal for an in-flight install
  install.lock                  serialises mutating operations
  logs/                         invocation, session, and installer logs
%LOCALAPPDATA%\Oxide\backups\   prior user environment values
%LOCALAPPDATA%\Oxide\rtk\<version>\  pinned RTK executable and license notices
```

Each runtime release is staged in its own directory. Verification happens before activation, the previously active release is kept until activation succeeds, and install-level rollback and recovery after interruption are implemented. Complete native Windows runtime contract coverage is still an open item (TODO.md).

## Commands

```text
oxide install   [--verbose] [--force] [--dry-run] [--home <dir>] [--local-app-data <dir>]
oxide status    [--home <dir>] [--local-app-data <dir>]
oxide uninstall [--dry-run] [--home <dir>] [--local-app-data <dir>]
oxide rtk install|update [--verbose] [--dry-run] [--home <dir>] [--local-app-data <dir>]
oxide rtk status|uninstall [--dry-run] [--home <dir>] [--local-app-data <dir>]

oxide-shell verify --shell <path> [--log-dir <dir>] [--no-log]
oxide-shell configure claude --shell <path> [--dry-run] [--log-dir <dir>] [--no-log]
oxide-shell configure codex  --shell <path> [--codex-home <dir>] [--dry-run] [--log-dir <dir>] [--no-log]
oxide-shell mcp                                   (oxide MCP server; JSON-RPC on stdin)
oxide-shell doctor codex [--fix] [--codex-home <dir>] [--no-log]
oxide-shell doctor claude [--fix] [--no-log]
```

`CODEX_HOME`, when set, selects the Codex configuration directory; `--home` ignores it and uses `<dir>\.codex`. `--home` and `--local-app-data` redirect every path Oxide owns into a separate root. With either option, the installer does not change the persistent user environment or any agent configuration. `--force` runs each install step even when its check is satisfied.

`uninstall` removes only files and registrations that Oxide created. It restores backed-up environment values, removes `~/.oxide/bin/codex.exe` when it matches a release, and removes the Codex `[windows] shell_path` entry and the `[mcp_servers.oxide]` table only when they name an Oxide-owned path. Unrelated executables, user hooks, user settings, and historical logs are kept.

`oxide-shell verify` runs the explicit `--shell` path through the Brush verification contract and does not discover agents.

## RTK command-output optimization

Oxide installs the Windows RTK release pinned in `dependencies/rtk/dependency.toml`. `oxide rtk status` checks it, `oxide rtk update` installs the repository's current pin, and `oxide rtk uninstall` removes only Oxide's versioned RTK files. `oxide install` installs the same pinned release automatically. Updates stage and verify the new version before changing `OXIDE_RTK_PATH`; uninstall restores the prior environment value when it still points into Oxide's managed RTK directory.

Claude Code Bash calls are rewritten by the `oxide-shell hook claude-pre-tool-use` `PreToolUse` hook, which runs `rtk rewrite -- <command>` on every Bash call with a 2-second timeout. The hook uses the rewritten command only when RTK exits 0 or 3 with a changed answer. Any other result, including a timeout or a missing RTK, keeps the original command. When a command is rewritten, the hook prints a visible `systemMessage` of the form `RTK: <original> -> <rewritten>` (each side truncated to about 120 characters). Subagent calls also keep the `OXIDE_AGENT_PATH` export. Set `RTK_DISABLED=1` (also `true`, `yes` or `on`) or `OXIDE_RTK=0` (also `false`, `off` or `no`) to turn the Claude Code rewrite off; `OXIDE_RTK_PATH` names the executable that is used when it exists, otherwise `rtk` on `PATH` is used. The pinned RTK release directory (`%LOCALAPPDATA%\Oxide\rtk\<version>`) is placed on the user `Path` by the installer (an older Oxide RTK directory is replaced, and uninstall removes it), so rewritten commands such as `rtk git status` resolve in new terminals. A shell that started before the install does not see that entry: the hook then prefixes the rewritten command with `export PATH="<rtk dir>;$PATH";`, and the MCP `bash` tool adds the directory to the child's `PATH`. If the directory cannot be quoted safely, the hook leaves the command unchanged.

The Brush external-command dispatcher sends supported standalone bare commands resolved through `PATH` through RTK when the pinned binary is available. Path-qualified commands, shell builtins and functions, unknown command roots, interactive terminal contexts, pipelines, redirections, here-documents, process substitutions and command substitutions execute the resolved program directly. `rtk` itself is never wrapped, so `rtk bypass <command> ...` remains an explicit raw-output path. Set `OXIDE_RTK=0` (also accepts `false`, `off` or `no`) for a shell process or session that needs all external commands to run raw.

`rtk gain` reports output-byte savings and estimated tokens. Token totals are approximate (`bytes / 4`). With `OXIDE_TRACE_PATH` enabled, Oxide also appends command-free `external_dispatch` records with `mode` (`rtk` or `raw`), elapsed milliseconds and exit status. These durations cover the dispatched process lifetime; compare eligible commands with raw runs to estimate RTK's added latency. The records contain no command arguments, environment values or output.

## Script line endings

Oxide does not convert line endings in script files. A script saved with CRLF keeps the CR before each LF, as GNU bash on Linux does. The CR is not a shell delimiter, so it stays part of the last word on each line. For example, the CRLF line `printf '[%s]\n' "$1"` passes the value `café\r` to `printf`, and the output is `[café\r]`. The runtime contract test `crlf_script_file_keeps_a_trailing_cr_in_its_final_word` asserts this for both `bash` and `sh`. Scripts that must behave the same on Linux and Windows should use LF line endings.

## Trace and logs

Set `OXIDE_TRACE_PATH` to a JSONL file to enable invocation tracing. Shell start/exit records include `schema_version`, `ts`, `component`, `event`, `pid`, and, for exit events, `exit_code`. External dispatch records add only `mode`, `duration_ms`, and `exit_code`. Command-line arguments, environment values, and working directories are not recorded. The runtime contract test `concurrent_trace_has_complete_versioned_records_without_argument_or_env_values` checks that concurrent appends leave complete records.

- Flat shell invocations: `~/.oxide/logs/shell/oxide/invocations.jsonl`
- Per-agent-session invocations: `~/.oxide/logs/sessions/<agent>/<session-id>/`
- Installer: `~/.oxide/logs/oxide/installation.jsonl`

The Claude Code hook adds Oxide agent-path metadata to Bash calls. Install and uninstall must preserve historical logs; that lifecycle check is open (TODO.md).

## Agents

Claude Code and Codex are compatibility targets. Shell selection is to be verified for each installed agent version. No stock-agent version has been recorded yet (see [release.md](docs/verification/release.md), section 4). An agent that cannot select Oxide is reported as `unsupported`, and its settings and backups must remain unchanged.

### Codex

Oxide works with stock, latest Codex and carries no Codex fork. It uses three pieces:

- **PATH shim.** `~/.oxide/bin/codex.exe` (built from `oxide-codex`) sits first on the user `Path`. It finds the real `codex` further down `Path`, prepends the active release `bin` directory, sets `OXIDE_CODEX_SHELL` to that `bash.exe`, and starts the real Codex with inherited stdio, forwarding its exit code. It prints `oxide: codex shell -> <bash.exe> (PATH shim; MCP oxide)` unless `OXIDE_QUIET=1`.
- **MCP server.** `config.toml` registers `[mcp_servers.oxide]` with `command` set to `~/.oxide/bin/oxide-shell.exe`, `args = ["mcp"]` and `tool_timeout_sec = 660`. The server exposes one `oxide` tool that runs the active Oxide `bash.exe -c`, with the RTK rewrite, a timeout that kills the process tree, and output capped to its last 30000 characters.
- **Doctor.** `oxide-shell doctor codex` checks the active release, the shim, the user `Path` order, the MCP registration, any stale `[windows] shell_path`, and that the user `CODEX_HOME` is set (`--fix` sets it to `%USERPROFILE%\.codex` when unset, so Codex session discovery works from Oxide shell; `oxide install` runs this fix). It prints one JSON object (`status`, `checks`, `line`) on stdout and the `oxide: codex shell -> ...` line on stderr. Exit 0 means ok or fixed, 1 means drift remains. `--fix` repairs what it can; it takes `~/.oxide/doctor.lock` and writes `config.toml` atomically, so concurrent runs do not race.

- **Claude doctor.** `oxide-shell doctor claude` checks that the user `CLAUDE_CODE_GIT_BASH_PATH` names the stable `~\.oxide\oxide\bash.exe` (or, before that exists, the active release's `bash.exe`). An unset value, a value naming a file that does not exist, and a value naming any other shell are drift (exit 1, with the reason on stderr), because Claude Code would otherwise silently auto-detect a different shell. `--fix` sets the variable to that stable path. It prints the same JSON shape as the Codex doctor (with `claude_shell` in place of `codex_shell`) and the `oxide: claude shell -> ...` line, and it shares `~/.oxide/doctor.lock` with the Codex doctor. Exit codes match the Codex doctor. `OXIDE_DOCTOR_USER_ENV_FILE` is a test-only seam: when set, the doctor reads and writes that file instead of the user environment. Production runs must leave it unset.

`oxide install` publishes the shim and runs `doctor codex --fix --no-log` as the `configure Codex Oxide shell` step; its outcome carries the doctor's line. A dry run runs the doctor without `--fix`. The step is skipped under `--home` or `--local-app-data`. Re-checks at Codex session start are run by oxcatalyst, which invokes `oxide-shell doctor codex --fix`.

The `configure Codex Oxide shell` step is always skipped, so install never writes `[windows] shell_path` into `config.toml`.

## Upstream pins and verification

- Brush is pinned by `Cargo.lock` (`brush-shell` 0.5.0). Re-check the newest published version with `cargo search brush-shell` and `cargo +stable info brush-shell` before a candidate is recorded.
- The RTK archive and executable are pinned by `dependencies/rtk/dependency.toml`; updates install explicit manifest revisions rather than an unverified moving release.
- Toolchain: `rust-toolchain.toml` selects the stable channel. The workspace requires Rust 1.100.
- The standard checks are listed in [docs/verification/windows-shell.md](docs/verification/windows-shell.md): `cargo +stable fmt --all -- --check`, strict Clippy, `cargo +stable test --locked --workspace`, the release build, and the ignored Brush integration tests with `OXIDE_BRUSH_BASH` set.

## Repository map

- `runtime/`: Brush-backed `bash` and `sh` launchers and the engine binary.
- `cli/`: Windows installer and lifecycle commands.
- `integrations/shell/`: `oxide-shell` verification and optional agent configuration.
- `bootstrap/windows/`: PowerShell wrappers and their lifecycle tests.
- `docs/verification/`: release procedure, audit, and notices.
- `docs/superpowers/`: the independent runtime specification and implementation plan.
- [`index.md`](index.md): documentation index.
