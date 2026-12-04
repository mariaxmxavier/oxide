# Codex on Windows: configured Sill bash as session shell (research)

Scope: Oxide Phase 01. Paths are relative to `<codex-checkout>/codex-rs` unless noted.

## 1. Baseline

| Item | Value |
|---|---|
| Clone | `<codex-checkout>`, remote renamed `origin` -> `upstream` (blobless) |
| Upstream HEAD | `5a11878364b2e6bf9abcf7be520b71e4da88fd38` (2026-12-04), 674 commits after `rust-v0.173.0` |
| Installed | `codex-cli 0.173.0` (npm shim) = tag `rust-v0.173.0` = `fcff6f6317b59220fa4a928b10c8f75cc706960d` |
| Layout at tag | `shell-command/src/shell_detect.rs` exists at 0.173.0, so the HEAD analysis applies. Patch should be based on the tag to match the installed binary, then rebased. |
| Toolchain | `rust-toolchain.toml`: channel `1.99.1` + clippy, rustfmt, rust-src (installed OK) |

## 2. Issue 16579 (openai/codex)

"Windows: allow configuring the default session shell via config", OPEN, no linked/closing PRs. Author LXL47 proposed `[windows] shell_path = "C:\\Program Files\\Git\\bin\\bash.exe"` on a personal branch (`LXL47/codex:feat/windows-shell-path-config`, commit `0d9010493`, not a PR because PR creation is collaborator-only). Design in the issue: `WindowsToml.shell_path` (config/src/types.rs), profile override, validation at config load (error, no fallback), applied where the default session shell is built (session init, `user_shell_override` still wins), tool descriptions de-PowerShell-ed, docs + schema, tests. Comments: Cygwin bash, winuxsh, Git Bash (Desktop) users want the same; one commenter notes a per-call `shell` path resolved to `C:\Windows\System32\bash.exe` (WSL). `docs/contributing.md:5`: external PRs are not accepted, so this stays a local patch. Duplicates referenced: #15371, #15294. The merged #3187 is unrelated (zsh detection). `windows.shell_path` does NOT exist upstream today.

## 3. Trace (HEAD)

| Stage | Location | Behavior |
|---|---|---|
| Tool surface | `core/src/tools/spec_plan.rs:1243` `add_shell_tools` | Only `exec_command` (+ `write_stdin`) is registered. `shell`/`shell_command`/`local_shell` are only accepted names for trace/legacy (`rollout-trace/src/tool_dispatch.rs:236`, `core/src/tools/registry.rs:622`); no handler. One-shot variant when UnifiedExec is off. |
| Handler | `core/src/tools/handlers/unified_exec/exec_command.rs:148` `handle_call`; `preparation.rs:~240` `prepare` | Shell = `turn_environment.shell` else `session.user_shell()` (`preparation.rs:248-252`). |
| Local env shell | `core/src/environment_selection.rs:1111-1136` | Local env gets `Some(local_shell)` = session shell. Remote env gets shell from `ShellInfo` (`core/src/shell.rs:64`). |
| Session shell | `core/src/session/session.rs:1602-1605` | `session_configuration.user_shell_override.clone().unwrap_or_else(shell::default_user_shell)`. `user_shell_override` is only set programmatically (`thread_manager.rs:1784,1811`, `test_support.rs`), never from config. |
| Default shell | `shell-command/src/shell_detect.rs:359-382` | `if cfg!(windows) { get_shell(PowerShell).unwrap_or_else(ultimate_fallback_shell) }`. Windows never consults bash. Last resort `cmd.exe` (`:328`). |
| Types | `shell_detect.rs:6-25` | `ShellType {Zsh,Bash,PowerShell,Sh,Cmd}`; `core/src/shell.rs:11` `Shell{shell_type, shell_path}`. |
| Type by path | `shell_detect.rs:39-59` `detect_shell_type` | Matches whole string or recurses on `file_stem()`, so `...\bash.exe` -> `Bash` (any directory, any vendor). |
| PATH lookup | `shell_detect.rs:205-229` `get_shell_path` | `which::which("bash")` then fallbacks `/bin/bash`, `/usr/bin/bash` (`:242`). No Git Bash locations. Unix passwd shell only (`:136` returns None off unix). |
| Model `shell` arg | `unified_exec.rs:157-180` `get_command`; `shell_detect.rs:343` | `shell` param is a path used ONLY to pick a type, then re-discovered via PATH. Unknown/missing -> silently `cmd.exe` (`ultimate_fallback_shell`). |
| Args | `core/src/shell.rs:24-51` `derive_exec_args` | Bash/Zsh/Sh: `[path, "-lc"\|"-c", cmd]` (`-lc` when login). PowerShell: `-NoProfile -Command`. Cmd: `/c`. Login default = `allow_login_shell` (`unified_exec.rs:162-168`), default true, so default is `bash -lc <cmd>`. Sill must support `-lc`. |
| PATH prepend helper | `shell.rs:105-150` | Applies only to POSIX login shells and POSIX path URIs; returns None on Windows paths. Harmless. |
| Approvals | `core/src/exec_policy/executable_identity.rs:15-98`; `core/src/exec_policy.rs:974-1004`; `shell-command/src/bash.rs:103-124` | `extract_bash_command` accepts `[shell, -lc/-c, script]` where stem detects as bash/zsh/sh (works with `bash.exe`); tree-sitter parse -> plain commands, platform independent. On Windows command platform, `extract_powershell_command` returns None for bash so it falls through to the bash parser. `shell_approval_command` trusts argv[0] only if it equals `configured_shell.shell_path` (case-insensitive on Windows; `:88-90`) or is under System32. A configured Sill path therefore equals session shell path and retains prefix rules. Unknown executables get evaluated as opaque. |
| Dangerous cmds | `shell-command/src/command_safety/is_dangerous_command.rs:67,75` | Literal bash parse always runs; Windows-specific rules additionally apply. |
| Sandbox | `unified_exec/preparation.rs` -> `tools/runtimes/unified_exec.rs:228+`; `windows-sandbox-rs`, `mxc-sandbox` | Sandbox wraps argv generically; nothing in windows-sandbox-rs keys on bash. Sill must run under restricted token/MXC (needs validation). `fallback_powershell_shell_for_windows_sandbox` (`shell_detect.rs:301`) is PowerShell only. |
| Snapshot | `tools/runtimes/mod.rs:294` returns early on Windows (no wrap); BUT `core/src/shell_snapshot.rs:551` only skips PowerShell/Cmd, so with `ShellType::Bash` on Windows the `shell_snapshot` feature (default true, `features/src/lib.rs:1347`) will try to run a bash snapshot script at session start. Needs a Windows guard or confirm Sill tolerates/fails softly. |
| Spawn/timeout/cancel | `unified_exec/process_manager.rs`; `exec_command.rs:280-300` (`completion_timeout`, `cancellation_token`); `utils/pty` (`JobObject` `win.rs`, `terminate`) | Shell-agnostic; PTY/pipe + Windows job object kill. Sill gets same lifecycle. |
| Model-facing | `core/src/context/world_state/environment.rs:508` `<shell>` = `shell.name()` ("bash"; `:679-682`); PowerShell version only if PowerShell (`:100-110`) | Rendered automatically from session shell. |
| Tool description | `core/src/tools/handlers/shell_spec.rs:56` (`has_powershell` login text), `:76,323` `windows_shell_guidance()` | `include_windows_shell_guidance` is `cfg!(windows)`/platform-based (`spec_plan.rs:1234`), NOT shell-based, so a bash session still gets PowerShell cmdlet advice (`Remove-Item`, `Start-Process`). Needs gating on shell type. `has_powershell` is shell-based (`spec_plan.rs:1274`) but `ExecCommandHandler::default()` (`exec_command.rs:120-121`) calls `default_user_shell()` directly. |
| Other direct callers of `default_user_shell` | `core/src/mcp_openai_file.rs:416`; `exec-server-protocol/src/protocol.rs:311` (`EnvironmentInfo::local()`, reported shell + `credential_masking`) | Must also honor config, or be confirmed irrelevant for local native tools. |
| Other shell consumers | `session/mod.rs:6703`, `tasks/user_shell.rs:147` (`!cmd`), `hook_environment_executor.rs:215`, `shell_snapshot.rs:1047` | All take `Shell` from session; follow automatically. |

## 4. Existing mechanism? NO

- Config: `ConfigToml.windows: Option<WindowsToml>` (`config/src/config_toml.rs:578`) holds only `sandbox` and `allow_mxc` (`config/src/types.rs:213-218`); `ProfileToml.windows` exists (`profile_toml.rs:67`). No `shell`, `default_shell`, `shell_path`. `Config.zsh_path` (`core/src/config/mod.rs:1106`) is documented "Ignored compatibility field". `shell_environment_policy` governs env vars only. No env var override for shell. Schema (`core/config.schema.json` `WindowsToml` ~L8113) confirms.
- Only programmatic: `user_shell_override` (not reachable from config.toml/CLI).
- Discovery: bash found via `which("bash")` only, with Unix fallback paths. No Git Bash (`C:\Program Files\Git\bin\bash.exe`) probing.
- If Sill `bash.exe` is first on PATH: default session shell is STILL PowerShell (`shell_detect.rs:365`). It would be used only if the model passes `shell: "bash"` per call, in which case `which("bash")` returns the first PATH hit (note System32 WSL `bash.exe` often precedes; the 16579 comment shows this). If `bash` is not found the call silently becomes `cmd.exe /c`. So PATH ordering is neither sufficient nor safe: no default, model-dependent, silent fallback.

## 5. Proposed minimal change

Field: `[windows] shell_path = "C:\\path\\to\\bash.exe"` (name matches issue 16579 and so is likely compatible with upstream if ever adopted; verified absent). Optional Oxide-friendly: also readable per `[profiles.x.windows]` (already free if profile merge is used; verify). Type `Option<PathBuf>`.

Semantics: Windows only (ignored with no effect elsewhere; or error on non-Windows? choose ignore + doc). Unset -> byte-identical behavior. Set -> must be absolute, exist as file, `detect_shell_type` must return Bash/Zsh/Sh (Oxide: require Bash; reject PowerShell/Cmd/unknown); otherwise config load FAILS with explicit error (no fallback). No PATH search.

| # | File | Change |
|---|---|---|
| 1 | `config/src/types.rs:213` `WindowsToml` | add `pub shell_path: Option<PathBuf>` with doc comment (schema description). |
| 2 | `core/src/config/mod.rs` (near `:3783` where `cfg.windows` is read; struct near `:1106`; init near `:4964`/`:4862`) | add `Config.windows_shell: Option<Shell>` (or `windows_shell_path`); resolve + validate during `Config::load_from_base_config_with_overrides`; return `io::Error(InvalidInput)` with message naming path + reason. Add helper in `core/src/shell.rs`: `pub fn shell_from_configured_path(&Path) -> Result<Shell, String>` using `detect_shell_type` (not `get_shell_by_model_provided_path`, which rediscover/falls back). |
| 3 | `core/src/session/session.rs:1602-1605` | `user_shell_override.clone().or_else(\|\| config.windows_shell.clone()).unwrap_or_else(default_user_shell)`. Keeps override precedence. This single point feeds env selection, approvals, snapshots, `<shell>`, spec has_powershell. |
| 4 | `core/src/tools/handlers/unified_exec/exec_command.rs:120` | `Default` impl should not call `default_user_shell()` for PowerShell detection when configured (or confirm only tests use it). |
| 5 | `core/src/tools/spec_plan.rs:1234,1273` + `shell_spec.rs:76,323` | Gate `windows_shell_guidance` on "shell is PowerShell/Cmd" (or neutral text) so bash sessions do not get `Remove-Item`/`Start-Process` rules; `shell` param description "Defaults to the user's default shell" already neutral. |
| 6 | `core/src/shell_snapshot.rs:551` | Skip (return Unsupported) snapshot on Windows regardless of type, or verify Sill compatibility. |
| 7 | `core/src/tools/handlers/unified_exec.rs:157` (optional but needed for "no silent fallback") | If model passes `shell` whose type matches the configured session shell, use the configured path; if discovery fails, error instead of `cmd.exe`. At minimum for Windows+configured. |
| 8 | `core/src/mcp_openai_file.rs:416`, `exec-server-protocol/src/protocol.rs:311` | Review; likely leave (local exec-server info is separate from the session shell) but `credential_masking` is unix-gated already. |
| 9 | Schema | `core/config.schema.json` regenerated: `just write-config-schema` = `cargo run -p codex-config-schema --bin codex-write-config-schema` (from `justfile:173`). Drift test enforces it. |
| 10 | Docs | `docs/config.md` (links out) and `docs/example-config.md`: add `[windows] shell_path` example. |
| 11 | Tests | `config/src/` toml parse; `core/src/config/*_tests.rs` (load valid path via tempfile `bash.exe`, missing path error, PowerShell/unknown-name error, relative path error, unset unchanged, `user_shell_override` precedence); `core/src/shell` helper test (`shell_tests.rs` is `cfg(unix)` only, add windows-gated or platform-neutral tests in `shell-command`); `shell_spec_tests.rs`/`spec_plan` guidance gating; `exec_policy` test that `["C:\\...\\bash.exe","-lc",script]` is parsed as bash and trusted when equal to configured shell (extend `executable_identity_tests.rs`). |

Test commands (from `codex-rs`): `cargo test -p codex-config`, `cargo test -p codex-shell-command`, `cargo test -p codex-core config::`, `cargo test -p codex-core shell`, `cargo test -p codex-core exec_policy`, `cargo test -p codex-core spec_plan` (confirm names), `cargo test -p codex-config-schema` / schema check, `just fmt`, `cargo clippy -p codex-core`.

## 6. Build feasibility

See result below (cargo check -p codex-core --locked from `codex-rs`, toolchain 1.99.1, MSVC).

`cargo check -p codex-core --locked` was started from `<codex-checkout>/codex-rs` (rustc/cargo 1.99.1 per `rust-toolchain.toml`; 1.100.0 is the default toolchain). After ~15 min it was still in dependency fetch (git deps incl. `openai-oss-forks` crates and `rusty_v8` with many chromium submodules); NO compile result yet. Treat a full workspace build as heavy (V8, many git deps, long first build); `-p codex-core` check is feasible only after the fetch completes. Log: scratchpad `check.log`. Re-run to record a final time. Not verified: any test run.

## 7. Risks

1. Sill must support `-lc` (default login) and `-c`; if not, set `allow_login_shell=false` or add arg handling for configured shell.
2. Shell snapshot (default on) will execute a bash script under Sill on Windows (item 6).
3. PowerShell-centric Windows guidance and `has_powershell` text mislead the model (item 5).
4. Sandbox (restricted token / MXC) compatibility of Sill is unvalidated; approvals/prefix rules key on exact `shell_path` equality.
5. Model-provided `shell` arg path still rediscovers via PATH and falls back to `cmd.exe` silently (item 7).
6. Path style: Sill is native Windows; `workdir`/cwd are native paths, but `derive_exec_args_with_path_prepends` is skipped for Windows paths (fine). Env context reports `bash`, indistinguishable from Git Bash/WSL.
7. Upstream drift (674 commits since 0.173.0; shell code was recently moved to `codex-shell-command`). Maintain as small patch series over a pinned tag; upstream does not accept external PRs.
8. Remote environments and exec-server local `EnvironmentInfo` still report their own shells (out of scope).
