---
type: Backlog
title: Oxide TODO
description: Open work after Phase 01 - patched Codex build, live checks, installer gaps, fork upkeep and open risks.
resource: /docs/TODO.md
tags: [todo, phase-01]
timestamp: 2026-12-04T00:00:00Z
---

# Oxide TODO

Open work after Phase 01 (state on 2026-12-04: `oxide install --verbose --force` ran on the
development machine with 12 ok, 1 warning, 0 failed).

## Next

- [x] **Patched Codex build.** Built `codex-cli` 0.174.0 from fork commit `149d7406` and confirmed
      the release build with `--locked` after refreshing workspace version metadata in the
      candidate lockfile. Activated the verified executable in `~/.oxide/bin`. A fresh launcher
      resolves to that binary and reports `<shell>bash</shell>` with the existing configuration.
- [x] **Align Codex with 0.174.0.** The pinned fork commit descends from `rust-v0.174.0`, and
      the active patched CLI reports 0.174.0.
- [x] **Live check, Claude Code.** A fresh process using the configured user environment
      values launched Sill without a Git Bash fallback. The `-c -l` snapshot and `eval` wrapper
      both exited 0 in the Sill trace. The Claude turn subsequently hit the account rate limit.
- [x] **Live check, Codex.** In a temporary `CODEX_HOME`, `debug prompt-input` reports
      `<shell>bash</shell>`. A loopback-only mock Responses session ran a benign `printf` through
      Sill `bash.exe -lc`; Sill exited 0, appeared under the candidate `codex.exe` in the process
      tree, and wrote the invocation trace. MXC was selected and the command exited 0. The smoke
      used a candidate built in an isolated target before activation.
- [x] **`oxide status` exit code.** `status` now validates the manifests, Claude shell, Codex
      configuration and shell verification with read-only checks. Codex configuration uses a
      dry run, helper logging is disabled, and inherited `SILL_TRACE` is suppressed for verify.
      Missing or stale checks remain planned and make `status` exit 1.
- [x] **Oxide helper rollout.** Updated `oxide.exe` and `oxide-shell.exe` through the installer.
      The installed `oxide status` passed all 13 checks.

## Installer (`cli/`)

- [x] Save dependency pins to `%LOCALAPPDATA%/Oxide/pins.json` after install so uninstall can
      run outside the repository checkout. Validate the saved state before uninstall changes anything.
- [x] `oxide uninstall` cannot delete the running `oxide.exe`; document the manual step in the
      summary.
- [x] `configure codex` probes `[windows] shell_path` behavior directly; version difference alone
      no longer classifies the installed Codex as unsupported.
- [x] Add `.gitattributes` to normalize text files to LF, including PowerShell scripts.

## Forks and upstream

- [ ] **Codex patch per release.** On each new `rust-v*` tag: `gh repo sync mariaxmxavier/codex
      --branch main`, cherry-pick the patch onto the tag as `oxide/sill-shell-<version>`, run the
      build and the patch tests, then update `dependencies/codex/dependency.toml` (`patch_base`,
      fork branch and commit). Consider a scheduled check that opens a local reminder.
- [ ] **Sill updates.** On each upstream release: sync the fork, rebase `oxide/main`, re-pin the
      release zip (url, sha256, version) and the fork commit. The Oxide change to
      `third_party/brush/brush-shell/src/entry.rs` must be carried on every rebase.
- [ ] **Sill license.** Follow https://github.com/lemonadesaltbagel/sill/issues/3. On a grant,
      record it in ADR 0001 and `dependencies/sill/dependency.toml` (`[license] status`). If it
      is refused: fallback from ADR 0001 (rebuild from brush, MIT, without Sill's adapter code).
- [x] Verify that the local Codex and Sill `upstream` remotes disable pushes. Never push or open
      PRs to `openai/codex` or `lemonadesaltbagel/sill`.
- [x] Restore the local Codex clone's `blob:none` partial-clone settings for the fetch-only
      upstream remote. Git fetched sample historical blobs on demand, and the connectivity check
      passed. The pinned patch commit has zero missing objects.

## Risks still open

- [x] Verify Sill under both Codex Windows sandboxes. Direct Sill `-lc` smoke tests passed
      under restricted-token and MXC sandboxing in stock Codex 0.174.0. Patched session shell
      selection remains part of the Codex live check above.
- [x] Rotate Oxide-owned JSONL logs. [ADR 0003](decisions/0003-oxide-logging.md) records
      the retention policy and the limits for concurrent writers.
- [x] Adopt Sill trace rotation. Pinned and installed fork commit `221c403`. The installed Sill
      rotated a 5 MiB temporary trace and recorded matching start and successful exit records.
- [ ] Codex patch: the shell detection test runs on Windows only, and rejecting `sh.exe` or zsh as
      `shell_path` has no test (new tests are optional by user decision).

## Later phases

- [ ] The README promises the Python AI ecosystem side of Oxide; no Phase 02 spec exists yet.
