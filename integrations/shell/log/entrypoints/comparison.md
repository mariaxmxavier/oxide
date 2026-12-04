# entrypoints before vs after (Phase 01)

Baseline: state left by the earlier session (untracked files, no commits for `integrations/`) plus the crate-core pass (`comparison-core.md`). Evidence commands are in `tests-infra.md`.

| area | before | after | evidence |
|---|---|---|---|
Scope: `src/entrypoints/**`, `src/main.rs` (CLI parsing, command wiring, log command/outcome values, decisions).

| `src/entrypoints.rs`, `src/entrypoints/cli.rs` | missing; `main.rs` declared `mod entrypoints` so nothing compiled (crate-core blocker 1) | hand-written parser (`--flag value` and `--flag=value`; unknown, duplicate, misplaced flags and missing values rejected; `--help` anywhere), four commands, one JSON object on stdout, diagnostics on stderr, exit 0/1/2, one JSONL record per command; `configure codex` prints an LCS line diff; default `--log-dir` `~/.oxide/logs`, default Codex home `CODEX_HOME` then `~/.codex` | 9 unit tests, `tests/cli.rs` 8, manual runs |
| `main.rs` | passed an unused `probe` field to a `Context` that did not exist | wires `files` into `Context`; work directory named from `WORKDIR_PREFIX` (used by the cwd check) | builds, clippy clean |
| log `command` values | n/a | `CommandKind::name()`; `CommandKind::agent()` names the agent in output; `writes_configuration()` selects the file-writing path (crate-core blocker 3: no dead code) | clippy `-D warnings` exit 0 |
| log outcomes | n/a | `ok`; `failed` (validation, check, not installed, version mismatch, invalid TOML); `error` (I/O, probe could not run). Log write failure prints a warning and never changes the exit code | `log_write_failure_does_not_change_the_result` |

## Decisions recorded

- `configure codex` validates the path (absolute, `bash.exe`, existing file) but does not run `--version`, matching spec 3.3 ("validate path"); Codex itself validates by name. `configure claude` and `discover` do run `--version` and require `sill 0.6.4`.
- The cwd check relies on `main` naming the work directory `oxide-verify-<pid>` (`WORKDIR_PREFIX`), because a `ContractCheck` does not know the work directory.
- The pinned Sill version stays a constant in `main.rs` (`0.6.4`); the binary may run outside the repository, so it does not read `dependencies/sill/dependency.toml` at run time. `tests/cli.rs` reads that file and asserts that `discover` names the same version, so drift fails a test. The same holds for `[release] shell_dir` (`PINNED_SILL_SHELL_DIR`).
- JSON keys come out sorted (serde_json without `preserve_order`; enabling it would add a feature to the locked set).


## Cross-component notes (not edited by crate-infra)

1. crate-core: `serde` is still unused by the crate (crate-infra uses `serde_json::Value`/`Map` only). Cargo prints `unused dependency serde` (manifest warning, not denied by clippy). crate-core can drop it from `integrations/shell/Cargo.toml` and refresh `Cargo.lock`, or keep it as allowed.
2. bootstrap: `Set-OxideAgentConfiguration.ps1` can rely on the stdout JSON fields `ok`, `env.CLAUDE_CODE_GIT_BASH_PATH` (configure claude), `target`/`backup`/`applied` (configure codex), and `summary.failed` (verify); exit codes 0/1/2.
3. bootstrap: resolved in the crate. `discover` checks the installer layout `%LOCALAPPDATA%\Oxide\sill\0.6.4\sill\bash.exe` (`[release] shell_dir`, as `Install-Oxide.ps1` and `Set-OxideAgentConfiguration.ps1` use it) first, then `%LOCALAPPDATA%\Oxide\sill\0.6.4\bash.exe` (spec 3.2 wording). No bootstrap change is needed. If `shell_dir` changes in `dependency.toml`, `PINNED_SILL_SHELL_DIR` in `main.rs` must change with it (a `tests/cli.rs` assertion fails otherwise). The orchestrator may want spec 3.2 to name the `shell_dir` path.
