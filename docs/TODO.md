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

- [ ] **Patched Codex build.** Build and install Codex from the fork branch
      `oxide/sill-shell-0.174.0` (release build of `codex-cli`). Until then the installed Codex
      ignores `[windows] shell_path` and keeps PowerShell.
- [ ] **Update Codex to 0.174.0** (or the newest release) so `configure codex` stops warning
      "review needed".
- [ ] **Live check, Claude Code.** New session: `claude --debug` shows no Git Bash fallback, and
      `~/.oxide/logs/shell/sill/invocations.jsonl` gets the `-c -l` snapshot and the `eval`
      wrapper records.
- [ ] **Live check, Codex.** With the patched build, a session reports `<shell>bash</shell>` and
      Sill appears in the process tree and in `invocations.jsonl`.
- [ ] **`oxide status` exit code.** The validation steps (manifests, validate Claude shell,
      configure Codex, verify) always show `planned: missing`, so `status` exits 1 on a healthy
      install. Run their read-only checks in `status` and report `ok`.

## Installer (`cli/`)

- [ ] `oxide uninstall` reads the manifests from the repo checkout; store the pins it needs at
      install time (`%LOCALAPPDATA%/Oxide`) so it runs from anywhere.
- [ ] `oxide uninstall` cannot delete the running `oxide.exe`; schedule removal of
      `~/.oxide/bin` after exit or document the manual step in the summary.
- [ ] `configure codex` treats "version differs from patch base" as the only unsupported signal;
      add a capability probe for `[windows] shell_path`.
- [ ] Add `.gitattributes` (`* text=auto eol=lf`, `*.ps1 eol=crlf` if wanted) to stop the
      CRLF warnings from Windows editors.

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
- [ ] Never push or open PRs to `openai/codex` or `lemonadesaltbagel/sill`; the local `upstream`
      remotes have push disabled.
- [ ] Local Codex clone: run `git fsck` (missing blobs were seen during the 0.174.0 cherry-pick)
      and re-fetch if needed.

## Risks still open

- [ ] Sill under the Codex sandbox (restricted token / MXC) is not validated.
- [ ] No log rotation for `~/.oxide/logs` (ADR 0003 gap).
- [ ] Codex patch: the shell detection test runs on Windows only, and rejecting `sh.exe` or zsh as
      `shell_path` has no test (new tests are optional by user decision).

## Later phases

- [ ] The README promises the Python AI ecosystem side of Oxide; no Phase 02 spec exists yet.
