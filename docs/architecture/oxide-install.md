# oxide install: contract

Status: draft for parallel implementation. Crate `cli/` (package and binary `oxide`). Goal: `oxide install --verbose --force` sets everything up, printing each step. Inputs: `phase-01-spec.md` sections 3-4, `bootstrap/windows/installation/Install-Oxide.ps1`, `dependencies/*/dependency.toml`, `integrations/shell` (layers, CLI conventions).

## 1. Scope

- Installs Sill (`bash.exe`), the Oxide binaries and shims, the log layout (ADR 0003), user env variables, and agent configuration through `oxide-shell`.
- Never logs in, never handles credentials. Git, Claude and Codex auth is done beforehand. Git runs with `GIT_TERMINAL_PROMPT=0` and `GCM_INTERACTIVE=Never`, so it fails instead of prompting.
- Crates: `serde_json`, `toml_edit`, `thiserror` only (no clap, async or HTTP crate). External tools: `curl.exe`, `tar.exe`, `certutil.exe` (SHA-256), `git.exe`, `cargo`, `pwsh` (user env only), `oxide-shell.exe`. Layers: `domain` imports `std` only; `application` imports `domain` and `thiserror`; `infrastructure` imports `application`, `domain` and allowed crates; `entrypoints` and `main.rs` are the only importers of everything.
- No personal paths or user names in code or docs. Paths come from `%USERPROFILE%`, `%LOCALAPPDATA%` or the overrides.

## 2. Commands

| command | behavior |
|---|---|
| `oxide install [--verbose] [--force] [--dry-run] [--home <dir>] [--local-app-data <dir>] [--source <dir>]` | install steps 1-14 in order |
| `oxide uninstall [--dry-run] [--home <dir>] [--local-app-data <dir>]` | uninstall steps U1-U3 (overrides: decision D1) |
| `oxide status [--home <dir>] [--local-app-data <dir>]` | `check()` for steps 1-14, prints each; changes nothing |

- `--verbose`: stream child stdout and stderr lines indented under the step. Color: ANSI only when stdout is a terminal and `NO_COLOR` is unset.
- `--force`: ignore `check()`, run `apply()` for every step.
- `--dry-run`: run `check()` only; print `planned`; write nothing (no files, env or JSONL).
- `--home`: base for `~/.oxide`. Default `%USERPROFILE%`. `--local-app-data`: base for `Oxide/`. Default `%LOCALAPPDATA%`.
- `--source <dir>`: existing Sill fork checkout to build from. Default: clone into `<lad>/Oxide/src/sill`.
- Exit codes (`--help` prints usage, exit 0): `0` all steps ok, skipped or warn; `1` a step failed (or `status` finds a missing step); `2` usage error (unknown command or flag, missing value, `--force` on uninstall).
- Bootstrap maps `-Verbose` to `--verbose`, `-Force` to `--force`, `-WhatIf` to `--dry-run`.

## 3. Terminal and log output

Header: `Oxide 0.1.0: install`, then rows `home`, `local data`, `source`.

Step line `[n/N] <name> ... <result>`, result one of:
- `ok`
- `skipped (already done)` or `skipped (<reason>)`
- `warn: <msg>` (never stops the run)
- `FAILED: <msg>` (stops the run)
- `planned` with `planned: <what would change>` (dry-run only)

Verbose: `[n/N] <name> ...` first, child lines as `      | <line>`, then the result line. Non-verbose: result line only.

Summary: `Done: 11 ok, 1 skipped, 1 warning, 0 failed.` then `Next: restart your terminal so PATH and SILL_TRACE take effect.` and `Next: run oxide status to re-check.` On failure: `Stopped at step n (<name>): <msg>. Fix the cause and rerun oxide install --verbose; completed steps are skipped.`

JSONL: each executed step (not dry-run) appends to `<logs>/oxide/installation.jsonl`:
`{"ts":"<RFC3339 UTC ms Z>","component":"installation","command":"<step id>","outcome":"ok|skipped|warn|failed","detail":"<text>"}`. Uninstall uses `uninstall-*` ids. A log write failure is a `warn:` and never changes the result.

## 4. Steps

Each step: `check() -> Satisfied | Missing(reason)` (read-only), then `apply() -> StepOutcome` unless satisfied and not `--force`.

| n | id | check: satisfied when | apply |
|---|---|---|---|
| 1 | `manifests` | never cached: `Missing` | load pins from both `dependency.toml` files; fail on unsupported lines |
| 2 | `sill-download` | `<ver>/sill-windows-x64.zip` exists and its SHA-256 equals the pin | `curl.exe -fsSL --proto =https --tlsv1.2 -o <zip>.part <url>`; hash it; mismatch deletes `.part`, `FAILED`; match renames to `<zip>` |
| 3 | `sill-extract` | `<ver>/sill/bash.exe` exists | remove `<ver>/sill`; `tar.exe -xf <zip> -C <ver>` |
| 4 | `sill-source` | source is a git checkout with HEAD equal to the pinned fork commit | `--source`: use as is, never checks out, `FAILED` if HEAD differs. Else clone `fork.url` branch `fork.branch` into `<lad>/Oxide/src/sill` if absent, then `git checkout --detach <commit>`. A `TBD-*` commit is `FAILED: fork commit not pinned` |
| 5 | `sill-build` | `<src>/target/release/bash.exe` exists and step 4 satisfied | `cargo build --release --locked` in `<src>` |
| 6 | `sill-overlay` | `<ver>/sill/oxide-overlay.json` hashes match installed `bash.exe`, `sh.exe` and the built fork `bash.exe` | keep `bash.exe.orig` and `sh.exe.orig` (created once from upstream); copy fork `bash.exe` over both; write overlay record |
| 7 | `oxide-binaries` | `~/.oxide/bin/oxide.exe` and `oxide-shell.exe` match the current `oxide.exe` and `<repo>/target/release/oxide-shell.exe` | `cargo build --release --locked -p oxide-shell` in repo root; copy `oxide-shell.exe`; copy running `oxide.exe` if different. A locked target is `warn`, not `FAILED` |
| 8 | `shim-links` | `~/.oxide/bin/sill-bash.exe` resolves to `<ver>/sill/bash.exe` (link target, or same length and hash) | remove stale entry; symlink; on `LinkPrivilege` hard link; on failure copy. Detail names the method; not a symlink is `warn` |
| 9 | `log-layout` | every "logs" path in section 5 exists | create dirs and empty files (ADR 0003); never truncate |
| 10 | `configure-claude` | never cached: `Missing` | `oxide-shell configure claude --shell <bash> --dry-run`; exit 1 is `FAILED` with first stderr line. Runs before any env change |
| 11 | `user-env` | `SILL_TRACE` and `CLAUDE_CODE_GIT_BASH_PATH` equal desired values; user PATH has `~/.oxide/bin` | skipped `(overrides given: user environment not changed)` when `--home` or `--local-app-data` is set. Else, if a value changes: write backup, then set. Prepend `~/.oxide/bin` to user PATH only if absent (case-insensitive, trailing `\` ignored). Never adds the Sill dir to PATH |
| 12 | `configure-codex` | never cached: `Missing` | `oxide-shell configure codex --shell <bash> --codex-home <home>/.codex --log-dir <logs>`; stderr lines starting `warning:` become `warn`; exit 1 is `FAILED` |
| 13 | `claude-hook` | `oxide-shell configure claude --shell <bash> --dry-run --no-log` reports `"changed": false` (hook already present) | `oxide-shell configure claude --shell <bash> --log-dir <logs>`; merges the `PreToolUse` hook into `~/.claude/settings.json` with a backup; `warning:` lines become `warn`; exit 1 is `FAILED` |
| 14 | `verify` | never cached: `Missing` | `oxide-shell verify --shell <bash> --log-dir <logs>`; exit 1 is `FAILED` |

Desired values: `SILL_TRACE` = absolute `<logs>/shell/sill/invocations.jsonl`; `CLAUDE_CODE_GIT_BASH_PATH` = absolute `<ver>/sill/bash.exe`.

Uninstall:
- U1 `uninstall-env`: restore `SILL_TRACE` and `CLAUDE_CODE_GIT_BASH_PATH` from the newest backup (remove if recorded absent); remove only the `~/.oxide/bin` PATH entry; delete that backup after success. No backup: remove the two variables only if they equal Oxide's values.
- U2 `uninstall-shims`: remove `sill-bash.exe` and `oxide-shell.exe`. `oxide.exe` is running: `warn: remove ~/.oxide/bin after this process exits`.
- U3 `uninstall-sill`: remove `<lad>/Oxide/sill/<ver>`. Keeps `src/`, other backups and logs.
- Codex `[windows] shell_path` is left in place; the summary says so.

## 5. Layout

| key | path |
|---|---|
| logs | `<home>/.oxide/logs` (ADR 0003 tree) |
| trace | `<logs>/shell/sill/invocations.jsonl` |
| install log | `<logs>/oxide/installation.jsonl` |
| sill version | `<lad>/Oxide/sill/<ver>` (`[release] version`) |
| sill zip | `<ver>/sill-windows-x64.zip` |
| sill bash | `<ver>/sill/bash.exe` (`[release] shell_dir` = `sill`) |
| overlay record | `<ver>/sill/oxide-overlay.json` |
| source | `<lad>/Oxide/src/sill` (or `--source`) |
| backups | `<lad>/Oxide/backups/<ts>/env.json` |

`<ts>` is the UTC timestamp with `:` and `.` replaced by `-`.

## 6. Rules

1. Dev safety: with `--home` or `--local-app-data`, user env and real `~/.codex` are never touched (step 11 skipped; step 12 gets `--codex-home` under `--home`).
2. Backups are written only when a user env value actually changes. Uninstall restores the newest backup and deletes it, so repeated installs keep the original values.
3. Downloads go to `.part` and are hashed before rename. No retries; the user reruns.
4. A `FAILED` stops the run; warnings do not. Ordering lives only in `StepId::INSTALL_ORDER` and `UNINSTALL_ORDER`.

## 8. Ports (signatures fixed; files in `cli/src/application/ports/`)

```rust
// ports/runner.rs
pub struct CommandSpec { pub program: String, pub args: Vec<String>, pub cwd: Option<PathBuf>, pub env: Vec<(String, String)> }
pub trait Runner { fn run(&self, spec: &CommandSpec, on_line: &mut dyn FnMut(&str)) -> Result<i32, RunError>; }
// Ok(code) for any exit; Err only if the process cannot start. stdout and stderr both go to on_line.

// ports/filesystem.rs
pub trait FileSystem {
    fn exists(&self, p: &Path) -> bool;  fn is_dir(&self, p: &Path) -> bool;
    fn read_to_string(&self, p: &Path) -> Result<String, FsError>;
    fn write(&self, p: &Path, contents: &[u8]) -> Result<(), FsError>;     // creates parents
    fn append_line(&self, p: &Path, line: &str) -> Result<(), FsError>;    // creates file and parents
    fn create_dir_all(&self, p: &Path) -> Result<(), FsError>;
    fn create_empty_file(&self, p: &Path) -> Result<(), FsError>;          // no-op if present
    fn rename(&self, from: &Path, to: &Path) -> Result<(), FsError>;
    fn copy(&self, from: &Path, to: &Path) -> Result<u64, FsError>;
    fn remove_file(&self, p: &Path) -> Result<(), FsError>;                // missing is Ok
    fn remove_dir_all(&self, p: &Path) -> Result<(), FsError>;             // missing is Ok
    fn symlink_file(&self, target: &Path, link: &Path) -> Result<(), FsError>; // LinkPrivilege if denied
    fn hard_link(&self, target: &Path, link: &Path) -> Result<(), FsError>;
    fn read_link(&self, p: &Path) -> Option<PathBuf>;
    fn file_len(&self, p: &Path) -> Option<u64>;
    fn list_dirs(&self, p: &Path) -> Result<Vec<PathBuf>, FsError>;        // empty if parent missing
}

// ports/environment.rs
pub trait Environment {
    fn process_var(&self, name: &str) -> Option<String>;
    fn get_user(&self, name: &str) -> Result<Option<String>, EnvError>;
    fn set_user(&self, name: &str, value: Option<&str>) -> Result<(), EnvError>; // None removes
}
// Adapter passes name and value to pwsh as child env vars, never interpolated.

// ports/download.rs
pub trait Downloader {
    fn download(&self, url: &str, dest: &Path, on_line: &mut dyn FnMut(&str)) -> Result<(), ToolError>;
    fn sha256(&self, path: &Path) -> Result<String, ToolError>;            // lowercase hex
}
pub trait Archive { fn extract(&self, archive: &Path, dest: &Path, on_line: &mut dyn FnMut(&str)) -> Result<(), ToolError>; }

// ports/reporter.rs
pub trait Reporter {
    fn header(&self, header: &Header);
    fn step_started(&self, label: &StepLabel);                             // verbose only
    fn child_line(&self, line: &str);
    fn step_finished(&self, label: &StepLabel, outcome: &StepOutcome);
    fn summary(&self, summary: &RunSummary);
    fn message(&self, text: &str);                                         // status, next steps
}

// ports/log.rs
pub trait InstallLog { fn append(&self, record: &LogRecord) -> Result<(), LogError>; }
pub trait Clock { fn now_rfc3339_millis(&self) -> String; }

// ports/manifest.rs
pub trait ManifestSource {
    fn repo_root(&self) -> Result<PathBuf, ManifestError>;                 // nearest [workspace] Cargo.toml above cwd
    fn load_pins(&self, repo_root: &Path) -> Result<Pins, ManifestError>;
}

// ports/state.rs
pub trait StateStore {
    fn write_backup(&self, dir: &Path, prior: &[PriorValue]) -> Result<(), StateError>; // dir/env.json
    fn read_backup(&self, dir: &Path) -> Result<Vec<PriorValue>, StateError>;
    fn write_overlay(&self, sill_dir: &Path, record: &OverlayRecord) -> Result<(), StateError>;
    fn read_overlay(&self, sill_dir: &Path) -> Option<OverlayRecord>;
}

// application/ports.rs: Ports<'a> holds one &dyn of each port above.
// application/services/install.rs
impl InstallService<'_> {
    pub fn install(&self, options: &Options) -> RunSummary;
    pub fn uninstall(&self, options: &Options) -> RunSummary;
    pub fn status(&self, options: &Options) -> RunSummary;
}
```

Domain (`cli/src/domain/`): `StepId` (`INSTALL_ORDER`, `UNINSTALL_ORDER`, `id()`, `name()`), `StepLabel`, `StepCheck`, `StepOutcome`, `RunSummary`, `Options`, `Layout`, `Pins`, `OverlayRecord`, `PriorValue`, env name constants.

## 9. Module layout and file ownership

```
cli/Cargo.toml, cli/src/main.rs, cli/src/domain/**, cli/src/application/**   A
cli/src/infrastructure.rs (declarations), root Cargo.toml member, Cargo.lock  A
cli/src/infrastructure/platform/**                    B  ProcessRunner, StdFileSystem, PowerShellEnvironment
cli/src/infrastructure/tools/**                       C  CurlDownloader, TarArchive
cli/src/infrastructure/{manifest,reporter,log,state}.rs   C  FileManifestSource, TerminalReporter, JsonlInstallLog + SystemClock, JsonStateStore
cli/src/entrypoints.rs, entrypoints/cli.rs            D  parser, Invocation, usage, exit codes
README.md, bootstrap/windows/installation/Install-Oxide.ps1   D
```

Each worker edits only its own paths. Cross-worker needs go back to the orchestrator. `main.rs` (A) constructs adapters by these names and calls `entrypoints::cli::run`.

Bootstrap (D): check `cargo` on PATH; `cargo install --path cli --locked --root ~/.oxide`; then run `oxide install` with the mapped flags from the repo root.

## 10. Decisions

- D1: `uninstall` also accepts `--home` and `--local-app-data`, not in the requested list, so it can be tested in temp dirs.
- D2: `oxide-shell` is built from the repo root, found by `ManifestSource::repo_root`. Outside the repo, step 7 is `FAILED` with a hint.
- D3: `configure claude` validates (step 10) before env is set (step 11), as phase-01 section 4 requires. This changes the requested order (env first).
- D4: the Sill fork commit is `TBD-pinned-by-orchestrator`. Steps 4 and 5 fail on a real run until the orchestrator pins it; dry-run reports `planned` with a warning.
- No tests in this phase (user decision). Validation is `cargo check` only.
