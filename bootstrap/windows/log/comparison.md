# Bootstrap comparison (before vs after this session)

> Note (2026-12-04): `scripts/verification/` was removed by user decision; the bash checks referenced below no longer exist. `oxide-shell verify` replaces them. History is not rewritten.

The baseline is the uncommitted work from the earlier session. Nothing in `bootstrap/**`,
`dependencies/**`, `config/agents/**` or `scripts/verification/**` is committed yet. Evidence is in
`tests.md`.

| area | before | after | evidence |
|---|---|---|---|
| `Install-Oxide.ps1` parameters | `-HomeDir`, `-InstallRoot` only; the spec names `-Root` | adds `-Root <dir>`, which sets HomeDir to `<Root>\home` and InstallRoot to `<Root>\local` unless they are given explicitly | tests.md 1-2, 10 |
| `-Uninstall` with `-SkipEnvironment` | restored environment values from the newest manifest anyway | leaves environment values unchanged | code review (no manifest existed in the temp runs) |
| ShouldProcess on inner functions | 9 PSScriptAnalyzer warnings: `$PSCmdlet.ShouldProcess` called without `SupportsShouldProcess` | `[CmdletBinding(SupportsShouldProcess = $true)]` on Set-UserEnvironmentRecorded, New-LogLayout, Invoke-SillUninstall, Invoke-OxideShell, Restore-CodexConfigBackup and Remove-OwnedEnvironment; 0 findings; WhatIf output unchanged (preferences are inherited from the script scope) | tests.md 1-4 |
| `dependencies/codex/dependency.toml` `[fork]` | url only | adds `remote = "origin"`, `upstream_remote = "upstream"` and `publish = "local-only"` (ADR 0002: the patch branch is not pushed); commit stays `TBD` | tests.md 9 |
| `dependencies/sill/dependency.toml` | no fork mirror recorded | `[fork]` adds `remote`/`upstream_remote`. A new `[mirror]` section records the GitHub forks of `lemonadesaltbagel/sill` (source, API, refspec `+refs/heads/*:refs/forks/<owner>/*`, namespace `refs/forks`, expected about 100, `usage = "review-only"`, commit `TBD`) | tests.md 9; local checkout had 547 refs from 19 owners under `refs/forks` at check time (mirror still running) |
| Shell scripts | written, not validated | `bash -n` clean under the Sill fork; 15 files, max 33 lines; functional run 11/12 | tests.md 6, 11 |
| SHA-256 fail-closed | untested | both branches tested (stale zip deleted; corrupted download throws, `.part` removed, `failed` record logged) | tests.md 7-8 |
| Review F1: fork binary required (`Install-Oxide.ps1`) | with neither `-ForkBash` nor `-SillSource` (or with `-SillSource -SkipBuild`), the overlay was skipped silently. The upstream `bash.exe` passed the `sill 0.6.4` version check and the install reported `installed` | fails before any download unless a fork source is given or a verified overlay exists. Overlay writes `oxide-overlay.json` (fork SHA-256). "Verified" means `bash.exe.orig` exists and `bash.exe` and `sh.exe` both match the recorded hash. A post-overlay check throws if verification fails. Under `-WhatIf`, a warning replaces the error | tests.md 12, 15 (reviewer repro now throws; rerun without fork source passes via `overlay-verified`; reverted `bash.exe` throws; `-ForkBash` repairs) |
| Review F2: env gated by oxide-shell (`Install-Oxide.ps1`) | `CLAUDE_CODE_GIT_BASH_PATH` was set straight to `$bashPath`, and oxide-shell was never called | new `-OxideShell` parameter, default `<repo>\target\release\oxide-shell.exe`. Before the manifest or env step, the installer runs `oxide-shell configure claude --shell <bash> --dry-run --log-dir <LogDir>` and requires exit 0 and `env.CLAUDE_CODE_GIT_BASH_PATH == $bashPath`. Otherwise it throws and changes nothing. A missing binary throws unless `-SkipEnvironment` is set; then the step is recorded as `claude-validation:not-run` plus a `validate-claude skipped` log record | tests.md 13, 15 (stub; real binary not built: not run) |
| Review F3: `Set-OxideAgentConfiguration.ps1 -Uninstall` | deleted `CLAUDE_CODE_GIT_BASH_PATH`/`SILL_TRACE` (so `Install-Oxide -Uninstall` then lost the recorded prior value), and copied a backup over `config.toml` | `Remove-OwnedEnvironment` and `Restore-CodexConfigBackup` are removed. The script no longer calls `SetEnvironmentVariable`. `-Uninstall` is read-only: it reports whether `config.toml` still references the shell, plus the newest `oxide-bak` backup and the manual step (`Status=manual-step-required`). Env restore stays with `Install-Oxide -Uninstall` | tests.md 14 |
| oxide-shell default path (both scripts) | `integrations\shell\target\release\oxide-shell.exe` | `<repo>\target\release\oxide-shell.exe`: the crate is a member of the root Cargo workspace, so Cargo writes to the root `target/` | root `Cargo.toml` `[workspace] members` |
| `Install-Oxide.ps1` example | personal checkout path in `.EXAMPLE` | generic `C:\src\sill\...` (spec 6: no personal machine paths) | diff |

Observations for the orchestrator:

- An external writer replaced `Install-Oxide.ps1` with an older copy at 06:00:30 (local time), 4
  seconds after this worker's first edit, which removed `-Root`. The edits were re-applied once at
  06:01:05 and were still in place at the final check (06:01:52). Check that no other worker or
  editor buffer owns this file.
- `snapshot-shape` fails because PATH lacks `/usr/bin` and `/bin` (the contingent task in spec 1.5,
  Sill-owned).
- `Invoke-WebRequest` in PowerShell 7 rejects `file://`, so `-ReleaseUrl` accepts HTTP(S) mirrors
  only. This is documented and not changed.
- Cross-component (crate-infra): `Install-Oxide.ps1` calls
  `oxide-shell configure claude --shell <path> --dry-run --log-dir <dir>` and parses
  `env.CLAUDE_CODE_GIT_BASH_PATH` from stdout (spec 3.3). The CLI must accept `--dry-run` and
  `--log-dir` on that subcommand. It is not built yet, so the real call is not run.
- Cross-component (crate-infra and docs): there is no oxide-shell command that removes
  `[windows] shell_path` or restores `config.toml.oxide-bak-*`. Until one exists (for example
  `oxide-shell configure codex --remove`, which needs a spec 3.3 update), the Codex uninstall is a
  manual step that `Set-OxideAgentConfiguration.ps1 -Uninstall` reports.
