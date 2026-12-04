# Oxide Phase 01 Specification: native Windows Bash (Sill) for Claude Code and Codex

Status: draft for implementation. Inputs: `docs/integrations/{sill,codex,claude}/research.md`. ADRs: `docs/decisions/0001..0003`.
Constraints: no MCP anywhere (never pass `--mcp`); PowerShell only for install/initial configuration; English only; Windows long paths enabled; nothing touches real `~/.claude`, `~/.codex`, registry or user env during development (temp dirs, `-WhatIf`, `--dry-run`).

Authentication is the user's responsibility: sign in to git, Claude Code and Codex in pwsh or bash beforehand; Oxide never handles credentials.

## 0. Goal and pins

One Bash for both agents: Sill `bash.exe` (Rust, native Windows) is Claude Code's Bash tool (via `CLAUDE_CODE_GIT_BASH_PATH`) and Codex's session shell (via new `[windows] shell_path`). Git Bash is never a dependency.

| item | pin |
|---|---|
| Sill upstream | `lemonadesaltbagel/sill` tag `v0.6.4` = `1a55a15d83027b9bd5dd9aafacf22f9c07696f0e` |
| Sill fork | `mariaxmxavier/sill`, branch `oxide/main` (local checkout `<sill-checkout>`) |
| Sill runtime zip | `sill-windows-x64.zip` v0.6.4, sha256 `450bae8dd6ce4eb12cc9beea0a4cdd830d6457775b047cd0281a497e3448be19` (grep/sed/awk/rg/jq etc.); fork `bash.exe` replaces the zip's `bash.exe` and `sh.exe` |
| Codex upstream | `openai/codex` tag `rust-v0.173.0` = `fcff6f6317b59220fa4a928b10c8f75cc706960d` (matches installed 0.173.0) |
| Codex patch branch | `oxide/sill-shell` (local, `<codex-checkout>`); never pushed, upstream accepts no external PRs |
| Rust toolchain | whatever each repo pins (`rust-toolchain.toml`: 1.99.1 for both Sill and Codex) |

Data flow: `Install-Oxide.ps1` -> installs Sill -> `oxide-shell discover` -> `Set-OxideAgentConfiguration.ps1` -> `oxide-shell configure {claude,codex}` -> `oxide-shell verify`. Runtime: agent -> Sill `bash.exe` -> `SILL_TRACE` JSONL.

## 1. Sill fork changes (`<sill-checkout>`, `oxide/main`)

Principle: minimal, isolated in new module files; existing fields and behavior unchanged; upstream license notices preserved untouched (ADR 0001).

1. New module `crates/sill/src/trace.rs` (rustdoc `//!`, `///` with Errors/Panics). `lib.rs` keeps only a call-site change replacing the inline trace code at `lib.rs:87-116`. API: `pub fn start() -> Option<TraceSession>`; `TraceSession::finish(self, exit_code: i32)`.
2. Start record, one JSONL line, field order stable, old fields first:
   `{"pid":N,"cwd":"..","argv":[..],"ts":"<RFC3339 UTC, ms precision, Z>","event":"start"}`.
3. Exit record appended on normal return from `run()`: `{"ts":"..","pid":N,"event":"exit","exit_code":N,"duration_ms":N}` (duration from a monotonic `Instant`). Exit through process kill emits no record (consumers treat a start without exit as killed/running).
4. Same JSON escaping as today; append-only, errors ignored, never alters stdout/stderr/exit code; when `SILL_TRACE` is unset/empty there is zero behavior change. No new dependency: RFC3339 formatting implemented in `trace.rs` from `SystemTime` (civil-from-days algorithm) with unit tests.
5. Claude snapshot contract: research shows `tests/claude_code.rs` (13 pass) but no live snapshot run. Therefore NO PATH change is specified up front. Contingent task: if `oxide-shell verify`/the live `bash -c -l <snapshot>` check shows the emitted `export PATH=` lacks `/usr/bin` or `/bin`, or has entries not matching `^/([a-z]/|mingw64/|ucrt64/|clangarm64/|usr/|opt/)`, add `crates/sill/src/posix_path.rs` (converting PATH entries at snapshot time only, behind login `-c -l`) with tests. The executor records the outcome in `log/comparison.md`.
6. Tests (in `crates/sill/tests/trace.rs`, new): start record has all fields and valid RFC3339; exit record has matching pid and `exit_code` for `exit 7`; `duration_ms >= sleep`; old fields byte-compatible (parse old schema subset); unset env writes nothing; unwritable path does not change exit code; JSON escaping of quotes/backslashes/unicode. Unit tests for the timestamp function (epoch, leap day, 2026-12-04). Full `cargo test --locked --workspace --no-fail-fast`; the known host failure `store_python_stub_is_skipped` is documented, not hidden.
7. Build: `cargo build --release --locked`; output `target/release/bash.exe`. Commit on `oxide/main` with the Co-Authored-By line.
8. Logs: `<sill-checkout>/log/{tests.md,comparison.md}` is NOT allowed (ownership); Sill logs live at `docs/integrations/sill/log/` in Oxide.

**Accepted deviations (user-approved 2026-12-04):**

- Sill change to `third_party/brush/brush-shell/src/entry.rs` (`run_to_exit_code`), needed for the exit record. Applies to section 1 (exit record, items 1 and 3) and section 5 (file ownership).
- Section 1.5 (`posix_path`): the conversion applies to both `-c -l` and `-lc` login commands, not only `-c -l`.

## 2. Codex patch (`<codex-checkout>`, branch `oxide/sill-shell`, base `rust-v0.173.0`)

Semantics: `[windows] shell_path = "C:\\...\\bash.exe"`, `Option<PathBuf>`. Windows only (ignored elsewhere, documented). Unset: byte-identical behavior. Set: must be absolute, an existing file, and `detect_shell_type` must return Bash (Zsh/Sh rejected for Oxide; PowerShell/Cmd/unknown rejected). Any failure is a config load error `InvalidInput` naming the path and reason; no PATH search and no fallback. Per research section 5; paths relative to `codex-rs`:

| # | file / function | change |
|---|---|---|
| 1 | `config/src/types.rs` `WindowsToml` (~:213) | add `pub shell_path: Option<PathBuf>` with doc comment (becomes schema description) |
| 2 | `core/src/shell.rs` (new fn) | `pub fn shell_from_configured_path(&Path) -> Result<Shell, ConfiguredShellError>` using `shell-command` `detect_shell_type`; does not call `get_shell_by_model_provided_path` |
| 3 | `core/src/config/mod.rs` (`Config` struct ~:1106; load near `:3783`, init near `:4862/:4964`) | add `Config.windows_shell: Option<Shell>`; resolve+validate in `load_from_base_config_with_overrides`; honor `[profiles.x.windows]` if the profile merge already covers `windows` (verify, do not add new merge logic) |
| 4 | `core/src/session/session.rs:1602-1605` | `user_shell_override.clone().or_else(\|\| config.windows_shell.clone()).unwrap_or_else(default_user_shell)`; override keeps precedence |
| 5 | `core/src/tools/handlers/unified_exec/exec_command.rs:120` `Default` | confirm test-only; do not call `default_user_shell()` for PowerShell detection when configured |
| 6 | `core/src/tools/spec_plan.rs:1234,1273` and `handlers/shell_spec.rs:56,76,323` | gate `windows_shell_guidance()` and `has_powershell` on the session shell being PowerShell/Cmd, so a bash session never sees `Remove-Item`/`Start-Process` advice |
| 7 | `core/src/shell_snapshot.rs:551` | skip snapshot on Windows for non-PowerShell shells too unless Sill passes the snapshot check (decided by `verify`; default: skip, returns Unsupported) |
| 8 | `core/src/tools/handlers/unified_exec.rs:157` `get_command` | when Windows+configured and the model's `shell` arg is bash-typed, use the configured path; on discovery failure return an error, not `cmd.exe` |
| 9 | `core/src/mcp_openai_file.rs:416`, `exec-server-protocol/src/protocol.rs:311` | reviewed; left unchanged unless review shows local session impact (record decision in comparison.md) |
| 10 | `core/config.schema.json` | regenerate via `just write-config-schema` (cargo `codex-write-config-schema`); never hand-edit |
| 11 | `docs/example-config.md` (+`docs/config.md` link) | document `[windows] shell_path` |

Tests (names follow existing files): `config` toml parse; `core/src/config/*_tests.rs` (valid `bash.exe` temp file, missing path, relative path, directory, PowerShell name, unknown name, unset unchanged, override precedence); `shell-command` detection test (`...\bash.exe` -> Bash on any host); `shell_spec_tests.rs` guidance gating both ways; `exec_policy/executable_identity_tests.rs` (`["C:\\..\\bash.exe","-lc",script]` parsed as bash and trusted when equal to configured path). Commands from `codex-rs`: `cargo test -p codex-config`, `-p codex-shell-command`, `-p codex-core config::`, `-p codex-core shell`, `-p codex-core exec_policy`, `-p codex-core spec_plan`, schema drift test, `just fmt`, `cargo clippy -p codex-core`. If the full build is infeasible (V8/git deps), record exactly which checks did not run. Result binary is a local candidate; activation by the orchestrator. Commit on the branch with the Co-Authored-By line.

## 3. Oxide crate `integrations/shell` (package and binary `oxide-shell`)

Root `<oxide-repo>/Cargo.toml`: `[workspace] members=["integrations/shell"]`, `resolver="3"`, edition 2024, shared `[workspace.lints]` (clippy pedantic-subset, `unsafe_code = "forbid"` except `infrastructure/platform/windows`). `Cargo.lock` committed. Allowed deps only: `serde` (derive), `serde_json`, `toml_edit`, `thiserror`; exact versions pinned by `Cargo.lock`, built with `--locked`. No async, no clap (hand-written arg parser in `entrypoints/cli`). rustfmt and clippy `-D warnings` clean. rustdoc `//!` per module, `///` with `# Errors`/`# Panics` on public items. No `utils`/`helpers` modules.

### 3.1 Module tree (only modules with real responsibility)

```
src/
  main.rs                     composition root: wires adapters, calls entrypoints::cli
  domain/
    commands.rs               CommandKind (Discover, ConfigureCodex, ConfigureClaude, Verify), Command value objects, DryRun
    execution/{input,output,status}.rs   ExecutionRequest(argv,cwd,env,stdin), ExecutionOutput(stdout,stderr bytes), ExitStatus
    environment.rs            ShellPath (validated newtype: absolute, name bash.exe), EnvironmentVariable
  application/
    ports/{execution,configuration,discovery}.rs   traits (3.2)
    services/{installation,configuration,verification}.rs
  infrastructure/
    shell/sill/{discovery,execution,compatibility}.rs
    agents/claude/configuration.rs
    agents/codex/{configuration,discovery,compatibility}.rs
    platform/windows/{processes,filesystem,environment}.rs
  entrypoints/cli.rs          parse argv, call services, print JSON, exit code
```

Dependency rule: `domain` imports only `std`; `application` imports `domain`; `infrastructure` imports `application`+`domain`+allowed crates; `entrypoints`/`main` import everything. `serde_json`/`toml_edit`/`serde` never appear in `domain` or `application`. Enforced by a test scanning `use` lines per layer (in `tests/architecture.rs`).

### 3.2 Ports and adapters

| port (trait, in `application/ports`) | methods | adapter |
|---|---|---|
| `execution::ShellRunner` | `run(&ExecutionRequest) -> Result<ExecutionOutput, ExecutionError>` | `infrastructure/shell/sill/execution.rs` (spawns `bash.exe` via `platform/windows/processes`) |
| `discovery::ShellLocator` | `locate() -> Result<ShellPath, DiscoveryError>` | `shell/sill/discovery.rs` (checks `%LOCALAPPDATA%/Oxide/sill/<version>/bash.exe`, reads `dependencies/sill/dependency.toml` version, runs `--version`, requires `sill 0.6.4`) |
| `discovery::AgentLocator` | `installed_version(agent) -> Option<String>` | `agents/codex/discovery.rs` (codex binary `--version`), claude via `agents/claude/configuration.rs` |
| `configuration::AgentConfigurator` | `plan(&ShellPath, opts) -> ConfigurationPlan`; `apply(&ConfigurationPlan)` | `agents/codex/configuration.rs` (toml_edit merge of `[windows] shell_path`, timestamped backup first, preserves comments/other keys), `agents/claude/configuration.rs` (validation only, returns value for env var) |
| `configuration::FileStore` | read/write/backup/exists | `platform/windows/filesystem.rs` |
| `configuration::EnvironmentReader` | `get(name)` | `platform/windows/environment.rs` |
| `execution::ContractCheck` | `checks() -> Vec<Check>` | `shell/sill/compatibility.rs`, `agents/codex/compatibility.rs` (validates that codex supports `[windows] shell_path`: tests `-lc` argv shape) |
| `LogSink` (in `ports/configuration`) | `append(stream, &Record)` | `platform/windows/filesystem.rs` JSONL appender |

Services: `installation` (resolve Sill, validate pinned version/zip layout expectations, emit installation log records), `configuration` (plan then apply, dry-run emits plan only), `verification` (runs checks through `ShellRunner`, aggregates `CheckResult`). Services own sequencing; adapters own formats/OS.

### 3.3 CLI contract

All commands print one JSON object on stdout, diagnostics to stderr; exit 0 ok, 1 check/validation failure, 2 usage. Common flags `--log-dir <dir>` (default `~/.oxide/logs`), every command appends JSONL to `<log-dir>/oxide/{installation,configuration,runtime}.jsonl` with `{ts,command,outcome,detail}`.

| command | behavior |
|---|---|
| `oxide-shell discover` | resolve installed Sill `bash.exe`; print `{"shell":"<abs path>","version":"sill 0.6.4 ...","source":"..."}`; fail if missing/not pinned |
| `oxide-shell configure codex --shell <path> [--codex-home <dir>] [--dry-run]` | validate path, back up `config.toml` (default `~/.codex`) to `config.toml.oxide-bak-<ts>`, toml_edit merge `[windows] shell_path`, print diff/plan; `--dry-run` writes nothing |
| `oxide-shell configure claude --shell <path> [--dry-run]` | validate for `CLAUDE_CODE_GIT_BASH_PATH` (absolute, exists, basename bash.exe/sh.exe, runs `--version` as Sill); print `{"env":{"CLAUDE_CODE_GIT_BASH_PATH":"<path>"}}`; never sets env (PowerShell does) |
| `oxide-shell verify --shell <path>` | contract checks below, print per-check results |

Verify checks (each runs a tiny script through `ShellRunner`, small and independent): `-c` echo; `-lc` echo; `-c -l` snapshot-shape (`export PATH=` contains `/usr/bin` or `/bin`, no `# Shadow find/grep`); exit status (`exit 7`); UTF-8 (bytes `68 c3 a9 6c 6c 6f`); pipes; redirection (`>`, `>>`, `2>&1`, `>|`); cwd inheritance; env passthrough (`SILL_NO_ENV_DEFAULTS` aware); CRLF byte-exact passthrough; trace presence (when `SILL_TRACE` set: start+exit record with matching pid).

### 3.4 Tests

All tests live under `integrations/shell/tests/`, mirroring the layout of `integrations/shell/src/`. Unit tests for a module at `src/<path>.rs` sit in `tests/<path>/` and are attached to the module through `#[path]`, so no test code lives under `src/`. Each category file holds its test bodies; shared fixtures belong in that tree. Integration tests (for example `architecture.rs`, `cli.rs`, `toml_merge.rs`, `sill.rs`) are registered as `[[test]]` targets in the crate `Cargo.toml`. Use fakes for ports (domain/application need no OS). `toml_edit` merge tests: preserves comments and unrelated tables, idempotent, creates `[windows]`, updates existing value. Integration tests use a temp dir and a fake `bash.exe` stub only where Sill is absent; Sill-backed tests are gated by `OXIDE_SILL_BASH` and reported as skipped, never as passed, when unset. `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`.

Verification of the shell contract is performed by `oxide-shell verify` (Rust), not by bash scripts. The former `scripts/verification/` bash checks were removed by user decision (see `bootstrap/windows/log/tests.md`).

## 4. Windows bootstrap and repository layout

```
bootstrap/windows/installation/Install-Oxide.ps1
bootstrap/windows/configuration/Set-OxideAgentConfiguration.ps1
dependencies/sill/dependency.toml
dependencies/codex/dependency.toml
config/agents/claude/   settings.env.json.template (env block only)
config/agents/codex/    config.windows.toml.template ([windows] shell_path)
```

The `scripts/verification/` bash checks (and the empty `scripts/` folder) were removed by user decision; `oxide-shell verify` runs the same checks in Rust.

`Install-Oxide.ps1` (`[CmdletBinding(SupportsShouldProcess)]`, `-Uninstall`, `-WhatIf`, `-Root`, `-LogDir`, `-SkipBuild`): idempotent steps, each skipped when already satisfied: (1) read `dependencies/sill/dependency.toml`; (2) download zip into `%LOCALAPPDATA%/Oxide/sill/<version>/` and verify sha256 against the pin, abort and delete on mismatch; (3) extract; (4) `cargo build --release --locked` in the Sill fork checkout at the pinned commit; (5) overlay fork `bash.exe` as `bash.exe` and `sh.exe` (keeping `*.orig` copies); (6) create `~/.oxide/logs/{agents/{claude,codex}/{tool-calls,errors}.jsonl, shell/sill/{invocations,processes,execution,errors}.jsonl, oxide/{installation,configuration,runtime}.jsonl}`; (7) set user env `SILL_TRACE=~/.oxide/logs/shell/sill/invocations.jsonl` and `CLAUDE_CODE_GIT_BASH_PATH=<bash.exe>` after `oxide-shell configure claude` validates; (8) back up prior values/configs to `%LOCALAPPDATA%/Oxide/backups/<ts>/`. `-Uninstall` restores recorded prior env values, removes the install dir, leaves logs. Every action logs to `oxide/installation.jsonl`. `Set-OxideAgentConfiguration.ps1` (`-Agent claude|codex|both`, `-WhatIf`, `-CodexHome`) only calls `oxide-shell configure ...` and `oxide-shell verify`.

`dependency.toml` schema (both files): `name`, `[upstream] url, tag, commit`, `[fork] url, branch, commit` (Sill: pinned `oxide/main` head after commit; Codex: branch `oxide/sill-shell`), `[release]` (Sill only: `asset`, `url`, `sha256`, `version`), `[license] status` (Sill: `absent-upstream`, ADR 0001; Codex: `Apache-2.0`), `[build] command` (`cargo build --release --locked`), `[codex] policy, patch_base`.

Logging runtime layout and record schemas: ADR 0003. No script or crate may write outside `~/.oxide/logs`, `%LOCALAPPDATA%/Oxide`, and the explicitly targeted agent config.

## 5. File ownership (no overlaps)

| component | owner paths | Oxide-side log folder |
|---|---|---|
| sill | `<sill-checkout>` (branch `oxide/main`): `crates/sill/src/trace.rs`, `src/lib.rs` call-site, `crates/sill/tests/trace.rs`, optional `posix_path.rs` | `docs/integrations/sill/log/` |
| codex | `<codex-checkout>` (branch `oxide/sill-shell`): files in section 2 only | `docs/integrations/codex/log/` |
| crate-core | `integrations/shell/src/{domain,application}/**`, `integrations/shell/tests/{domain,application}/**`, `Cargo.toml` (root and crate), `Cargo.lock`, `tests/architecture.rs` | `integrations/shell/log/{domain,application}/{tests,comparison}.md` |
| crate-infra | `integrations/shell/src/{infrastructure,entrypoints,main.rs}/**`, `integrations/shell/tests/{infrastructure,entrypoints}/**`, `integrations/shell/tests/{cli,toml_merge,sill}.rs` | `integrations/shell/log/{infrastructure,entrypoints}/{tests,comparison}.md` |
| bootstrap | `bootstrap/windows/**`, `dependencies/**`, `config/agents/**` | `bootstrap/windows/log/` |
| docs | `docs/architecture/**`, `docs/decisions/**`, `docs/integrations/*/research.md`, `docs/README` index | `docs/log/` |

Rule: a worker edits only its own paths; cross-component needs are reported to the orchestrator. Each log folder holds `tests.md` (exact commands, verbatim trimmed output, pass/fail) and `comparison.md` (before vs after with evidence). Unrun checks are marked "not run" with the reason.

## 6. Acceptance checks

| component | accepted when |
|---|---|
| sill | `cargo build --release --locked` ok; trace tests pass; workspace tests = upstream baseline (98 pass, only the documented Store-stub failure); manual: `SILL_TRACE=f bash.exe -lc "exit 7"` yields start+exit with `exit_code":7`, RFC3339 `ts`, `duration_ms`; `bash.exe --version` reports `sill 0.6.4`; old fields unchanged (diff of sample vs research sample); committed on `oxide/main` |
| codex | schema regenerated with no drift; new tests pass or exact reason not run; unset config path produces unchanged behavior (test); bad/relative/PowerShell path errors at load; guidance gating tests; committed on `oxide/sill-shell`; documented build status |
| crate-core | `cargo fmt --check`, clippy `-D warnings`, `cargo test --locked` pass; architecture test proves layer rule; no extra deps in `Cargo.lock` beyond the four and their transitive set |
| crate-infra | same commands; `discover`, `configure codex --dry-run`, `configure claude --dry-run`, `verify` run against built fork `bash.exe` in a temp `--codex-home`/`--log-dir`; toml merge tests; JSONL records written; real `~/.codex` untouched |
| bootstrap | `Install-Oxide.ps1 -WhatIf` and `-Uninstall -WhatIf` run clean (no changes); PSScriptAnalyzer clean if available; shell-contract checks run through `oxide-shell verify` (no bash scripts remain); sha256 mismatch path tested with a corrupted zip in a temp dir; dependency.toml parses |
| docs | spec <=~350 lines, 3 ADRs, links resolve, claims match research; no secrets or personal machine paths in committed files |

Final activation (orchestrator): run installer for real, set env, restart Claude Code, confirm `claude --debug` shows no fallback warning, trace shows `-c -l` snapshot and `eval` wrapper, and a Codex session reports `<shell>bash</shell>` with Sill in the process tree.

## 7. Open risks (carried from research)

Sill license absent (ADR 0001); Sill sandbox compatibility under Codex restricted token/MXC unvalidated; GPL tools in the zip are fetched from upstream, not redistributed by Oxide; `$0` is a backslash exe path and env defaults are added (`SILL_NO_ENV_DEFAULTS`); Codex upstream drift (674 commits past the tag), patch is a small series over a pinned tag; Claude silently falls back to Git Bash on a bad path, so Oxide validates itself and checks process evidence.
