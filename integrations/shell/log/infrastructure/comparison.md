# infrastructure before vs after (Phase 01)

Baseline: state left by the earlier session (untracked files, no commits for `integrations/`) plus the crate-core pass (`comparison-core.md`). Evidence commands are in `tests-infra.md`.

| area | before | after | evidence |
|---|---|---|---|
Scope: `src/infrastructure/**` (adapters: Codex/Sill configuration, discovery, platform, log sink) and the cross-component notes.

| `JsonlLogSink` | wrote `{ts, command, outcome, detail}` | writes ADR 0003 `{ts, component, command, outcome, detail}` with `component = "oxide-shell"` (crate-core blocker 2) | log records in tests-infra.md; `tests/cli.rs` asserts `component` |
| Sill contract (`shell/sill/compatibility.rs`) | 11 checks; snapshot check was `echo $PATH` contains `/bin` (also matched `/c/bin...`); `2>&1` check never wrote to stderr; no cwd check; env check ignored `SILL_NO_ENV_DEFAULTS` | 13 checks: `-c -l` snapshot shape per Claude research (PATH has `/usr/bin` or `/bin`, every earlier entry POSIX-style, no `# Shadow find/grep` in `declare -f`/`alias`), `redirect-stderr` writes via `1>&2`, `redirect-clobber` under `set -C`, `cwd-inheritance`, `env-passthrough` with and without `SILL_NO_ENV_DEFAULTS=1` (value with a space) | 3 unit tests; all pass against fork `bash.exe`; all fail against a non-Sill exe |
| Codex backup naming | `config.toml.oxide-bak-<ts>`; a second change within the same second overwrote the first backup (lost the original) | `-<n>` suffix when the name is taken | unit `second_backup_in_the_same_second_gets_a_new_name`; `tests/toml_merge.rs` keeps 3 backups for 3 changes |
| Codex configurator tests | 5 merge tests using `expect` (denied by workspace lints, so clippy failed) | 12 tests without `expect`: merge (create, preserve, update in place, idempotent, not-a-table, invalid), plan writes nothing, rejects `sh.exe` and missing shell, backup before write, no backup for new file, failed backup leaves target untouched | clippy exit 0 |
| Codex discovery | only `codex` (not found on Windows when npm installs `codex.cmd`) | tries `codex`, then `codex.cmd`; first non-empty line | `discover` reports `codex-cli 0.173.0` |
| `tests/toml_merge.rs` | missing | 7 end-to-end tests through the binary in temp Codex homes | PASS |
| `tests/sill.rs` | missing | 5 tests gated by `OXIDE_SILL_BASH`, `#[ignore]`d so a plain run reports "ignored", and failing (not passing) when run with `--ignored` but no gate | PASS with gate; ignored without |

## Contingent snapshot task (spec 1.5)

`argv-c-l-snapshot-shape` passes against fork `bash.exe` (`git:d356768`) from both Git Bash and native PowerShell. The fork commit already puts `/usr/bin` on the login PATH ("/usr/bin on PATH for login commands"); the entries before it are `/f/...`, `/c/...` (POSIX-style). No `posix_path.rs` change is needed from the crate side. The live Claude `bash -c -l <snapshot>` run is still the orchestrator's activation check.


## Cross-component notes (not edited by crate-infra)

1. crate-core: `serde` is still unused by the crate (crate-infra uses `serde_json::Value`/`Map` only). Cargo prints `unused dependency serde` (manifest warning, not denied by clippy). crate-core can drop it from `integrations/shell/Cargo.toml` and refresh `Cargo.lock`, or keep it as allowed.
2. bootstrap: `Set-OxideAgentConfiguration.ps1` can rely on the stdout JSON fields `ok`, `env.CLAUDE_CODE_GIT_BASH_PATH` (configure claude), `target`/`backup`/`applied` (configure codex), and `summary.failed` (verify); exit codes 0/1/2.
3. bootstrap: resolved in the crate. `discover` checks the installer layout `%LOCALAPPDATA%\Oxide\sill\0.6.4\sill\bash.exe` (`[release] shell_dir`, as `Install-Oxide.ps1` and `Set-OxideAgentConfiguration.ps1` use it) first, then `%LOCALAPPDATA%\Oxide\sill\0.6.4\bash.exe` (spec 3.2 wording). No bootstrap change is needed. If `shell_dir` changes in `dependency.toml`, `PINNED_SILL_SHELL_DIR` in `main.rs` must change with it (a `tests/cli.rs` assertion fails otherwise). The orchestrator may want spec 3.2 to name the `shell_dir` path.
