# oxide CLI: manual validation log

Commands were run from the worktree with `cargo run -p oxide -- ...` (binary `target/debug/oxide.exe`). All overrides point at a temp directory (`<tmp>`). No real `%LOCALAPPDATA%\Oxide`, `~/.oxide`, user environment, PATH, `~/.claude` or `~/.codex` was touched. After the runs, `<tmp>/home` and `<tmp>/lad` were empty, and the real `~/.oxide` and `%LOCALAPPDATA%\Oxide` did not exist.

Checks run: `cargo fmt --all`, `cargo clippy --locked --all-targets -- -D warnings` (passes for `oxide`; one pre-existing `unused dependency serde` warning in `integrations/shell`, not owned here), `cargo test --locked` (all suites pass).

## install --dry-run --verbose

```
Oxide 0.1.0: install
  home        <tmp>/home
  local data  <tmp>/lad
  source      <tmp>/lad\Oxide\src\sill
[1/13] read manifests ...
[1/13] read manifests ... planned: pins are read on every run
[2/13] download Sill ...
[2/13] download Sill ... planned: archive not downloaded
[3/13] extract Sill ...
[3/13] extract Sill ... planned: bash.exe is not extracted
[4/13] Sill source ...
[4/13] Sill source ... planned: fork commit not pinned
warning: a real run stops at this step until the fork commit is pinned
[5/13] build Sill ...
[5/13] build Sill ... planned: fork commit not pinned
[6/13] overlay fork bash ...
[6/13] overlay fork bash ... planned: no overlay record
[7/13] install oxide binaries ...
[7/13] install oxide binaries ... planned: oxide-shell.exe is not built
[8/13] create shims ...
[8/13] create shims ... planned: sill-bash.exe is missing or stale
[9/13] create log layout ...
[9/13] create log layout ... planned: log layout is incomplete
[10/13] validate Claude shell ...
[10/13] validate Claude shell ... planned: validation runs on every install
[11/13] set user environment ...
[11/13] set user environment ... skipped (already done)
[12/13] configure Codex ...
[12/13] configure Codex ... planned: validation runs on every install
[13/13] verify shell ...
[13/13] verify shell ... planned: validation runs on every install

Done: 0 ok, 1 skipped, 0 warnings, 0 failed, 12 planned.
Dry run: nothing was changed.
exit=0
```

## status

```
Oxide 0.1.0: status
  home        <tmp>/home
  local data  <tmp>/lad
  source      <tmp>/lad\Oxide\src\sill
[1/13] read manifests ... planned: missing: pins are read on every run
[2/13] download Sill ... planned: missing: archive not downloaded
[3/13] extract Sill ... planned: missing: bash.exe is not extracted
[4/13] Sill source ... planned: missing: fork commit not pinned
[5/13] build Sill ... planned: missing: fork commit not pinned
[6/13] overlay fork bash ... planned: missing: no overlay record
[7/13] install oxide binaries ... planned: missing: oxide-shell.exe is not built
[8/13] create shims ... planned: missing: sill-bash.exe is missing or stale
[9/13] create log layout ... planned: missing: log layout is incomplete
[10/13] validate Claude shell ... planned: missing: validation runs on every install
[11/13] set user environment ... ok (satisfied)
[12/13] configure Codex ... planned: missing: validation runs on every install
[13/13] verify shell ... planned: missing: validation runs on every install

Done: 1 ok, 0 skipped, 0 warnings, 0 failed, 12 planned.
exit=1
```

## uninstall --dry-run

```
Oxide 0.1.0: uninstall
  home        <tmp>/home
  local data  <tmp>/lad
  source      <tmp>/lad\Oxide\src\sill
[1/3] restore user environment ... skipped (already done)
[2/3] remove shims ... skipped (already done)
[3/3] remove Sill ... skipped (already done)

Done: 0 ok, 3 skipped, 0 warnings, 0 failed.
Dry run: nothing was changed.
exit=0
```

## --help (exit 0)

```
oxide 0.1.0: installs Sill, the Oxide shims, logs and agent configuration.

usage:
  oxide install [--verbose] [--force] [--dry-run] [--home <dir>]
                [--local-app-data <dir>] [--source <dir>]
  oxide uninstall [--dry-run] [--home <dir>] [--local-app-data <dir>]
  oxide status [--home <dir>] [--local-app-data <dir>]
  oxide --help

options:
  --verbose                print each child command line under its step
  --force                  run every step, even when its check is satisfied
  --dry-run                check only: print what would change, write nothing
  --home <dir>             base for ~/.oxide (default: %USERPROFILE%)
  --local-app-data <dir>   base for Oxide\ (default: %LOCALAPPDATA%); the user
                           environment is not changed when either override is given
  --source <dir>           existing Sill fork checkout to build from
                           (default: clone into Oxide\src\sill)

exit codes: 0 ok, 1 a step failed (or status found a missing step), 2 usage error
exit=0
```

## bad flag (exit 2)

```
oxide: unexpected argument '--bogus' for install

usage: (same text as --help)
exit=2
```

## Observations and gaps

- `install --dry-run --force` output matches the plain dry run. Step 11 still reports `skipped (already done)` under `--home`; the override reason was expected but is not shown.
- `status` read the real user environment (step 11 `ok (satisfied)`), even though `--home` / `--local-app-data` were given. Read-only, but it contradicts "overrides never touch the user environment"; step 11 under overrides should report the override reason.
- `status` exits 1 because `planned > 0` (manifests, configure-claude, configure-codex and verify are never cached). This is the intended rule and should be written into the contract.
- In verbose mode each step prints its start line and then the result line again (no in-place update on a non-terminal). Readable, but noisy.
- The log tree and JSONL routing (`LogRecord.path`) were not exercised by these dry runs; no log file is written in dry-run mode.
- Real (non-dry) install was not run: it needs a pinned fork commit (step 4 fails by design).

## real run in temp dirs (not a dry run)

Ran `install --verbose` against the temp overrides. Steps 1-3 succeeded (manifests read, Sill zip downloaded and SHA-256 verified, extracted). Step 4 failed by design because the fork commit is not pinned yet. The run stopped with exit 1 and printed the rerun hint. The JSONL log was written to `<tmp>/home/.oxide/logs/oxide/installation.jsonl` (records routed through `LogRecord::path`, after the fix below).

Summary of the fix: `JsonlInstallLog::new(clock)` now appends to `LogRecord::path`. Before this, every step logged `warn: installation log: ... (os error 3)`.

## Remaining gaps

- Status reads the real user environment (step 11) even with overrides; read-only but inconsistent with the override rule.
- Verbose output repeats each step line (start, then result) on non-terminals.
- Step 11 under `--home` does not show the override reason in `--force` runs.
- The step 4 pin (`fork commit not pinned`) must be set by the orchestrator before a real install can complete.
- Contract: document `status` exit 1 when planned > 0, and that uninstall accepts only `--dry-run`, `--home`, `--local-app-data`.
