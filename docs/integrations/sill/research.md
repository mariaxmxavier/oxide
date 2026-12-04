# Sill research (Oxide Phase 01)

Researched 2026-12-04. Clone: `<sill-checkout>` (remote renamed `origin` -> `upstream`; nothing forked or pushed).
Raw smoke output: `log/research-smoke.md`.

## 1. Upstream

| item | value |
|---|---|
| repo | https://github.com/lemonadesaltbagel/sill |
| HEAD (main) | `1a55a15d83027b9bd5dd9aafacf22f9c07696f0e` ("0.6.4: version and notes", 2026-11-04) |
| version | sill 0.6.4, vendored brush 0.4.0 (`bash.exe --version`: `sill 0.6.4 (brush 0.4.0, git:1a55a15)`) |

## 2. Licensing (CRITICAL)

**Verdict: Sill's own code has NO license. Modification and redistribution are NOT granted. Treat as all rights reserved until the author states otherwise.**

| evidence | result |
|---|---|
| root `LICENSE`/`COPYING`/`NOTICE` | none (only under `third_party/`) |
| `Cargo.toml:` `[workspace.package]` | no `license` field; `publish = false` |
| `crates/sill/Cargo.toml`, `sill-errno`, `sill-winargs` | no `license` field |
| `README.md` | no License section or statement (grep `licen` finds only unrelated text) |
| per-file headers in `crates/` | none (`//!` doc comments only, e.g. `crates/sill/src/lib.rs:1`) |
| GitHub `licenseInfo` | null (as reported) |
| `third_party/brush/LICENSE` + `Cargo.toml:25 license = "MIT"` | MIT, (c) 2024 reuben olinsky: brush is MIT |
| `third_party/findutils/LICENSE`, `uucore/LICENSE`, `uu_ls/LICENSE` | MIT-style uutils/Google licenses |
| `third_party/busybox-w32`, `gnu-tools` | only `sill.patch`/shims; the built tools (GNU grep/sed/make GPL, busybox GPLv2) are fetched/built by `scripts/*.sh` and bundled in the release zip: GPL obligations apply to any redistribution of those |

Sill's modifications to MIT components are marked `sill:` (78 in brush-core/src), but those edits are part of Sill's unlicensed work. Without a grant, copying, modifying, or redistributing Sill's code (or a binary built from it) is legally unsafe. Using unmodified Sill privately is a gray area; shipping it inside Oxide requires written permission or a license from the author (open an issue asking for MIT/Apache-2.0). Alternative: rebuild from brush (MIT) directly, which would not reuse Sill's adapter code.

## 3. Architecture and build

Workspace (`Cargo.toml:1-5`), edition 2024, rust-version 1.85; `third_party/` excluded (brush is its own workspace, used by path).

| crate | role |
|---|---|
| `crates/sill` | app; `lib.rs::run()` (`lib.rs:4`) wraps `brush_shell::entry::run()` (`lib.rs:55`) with Windows adapter (invisible console `lib.rs:137+`, tools dir `:301+`, env defaults, script hints); MCP server `src/mcp.rs` |
| `crates/sill-winargs` | argv -> Windows command line (checked by `spec/argv-test-vectors.json`) |
| `crates/sill-errno` | POSIX wording for Win32 errors |
| `third_party/brush` | interpreter (brush-core, parser, builtins, bundled uutils coreutils); `sys/job.rs` Job Objects |

- Binaries (`crates/sill/Cargo.toml` `[[bin]]`): `sill` (`src/main.rs`) and **`bash`** (`src/bin/bash.rs`), same program. Output: `<sill-checkout>/target/release/bash.exe` (26,766,848 B; sill.exe identical, hardlinked).
- Toolchain: `rust-toolchain.toml` pins Rust 1.99.1 (+rustfmt, clippy); MSVC C++ build tools required. Auto-installed by rustup here.
- Build: `cargo build --release --locked` -> **OK, 6m44s** (cold), no warnings seen.
- Bundled GNU/busybox tools are NOT produced by cargo (cross-built on Linux via `scripts/build-*.sh`, `package-windows.ps1`). The bare cargo build has no `tools\` dir: `grep/sed/awk` resolve from PATH. Coreutils and `find` are built in.

### Tests

`cargo test --locked` (debug build, 9m49s incl. compile; stops at first failing binary). Re-run `cargo test --locked --workspace --no-fail-fast` (29s warm):

| binary | result |
|---|---|
| sill lib unit | 12 passed |
| tests/claude_code.rs | 13 passed |
| tests/fork_fixes.rs | **42 passed, 1 FAILED** |
| tests/mcp.rs | 13 passed |
| tests/npm_script_shell.rs | 4 passed |
| sill-errno / sill-winargs (+vectors) | 1 / 12 / 1 passed |
| **Total** | **98 passed, 1 failed, 0 ignored** |

Failure verbatim: `test store_python_stub_is_skipped ... FAILED`, `panicked at crates\sill\tests\fork_fixes.rs:464:5` (assert that `type -a python3` output does not contain `windowsapps/python3`; output was `python3 is %USERPROFILE%/AppData/Local/Microsoft/WindowsApps/python3.exe`). Host-specific: this machine has the 0-byte Store python3 stub and real Python only as `python`. Not an interpreter/shell-contract failure.

Extra gates (not run, need Linux tooling/Python): `tests/conformance/run.py` (56 cases via `-c` and `--mcp`), `tests/compat/run_compat.py` (brush compat suite vs Git Bash baseline) per `tests/README.md`.

## 4. Compatibility contract

Evidence: smoke = `log/research-smoke.md`; code refs are in `<sill-checkout>`.

| capability | status | evidence |
|---|---|---|
| `bash.exe -c CMD` | supported | smoke; clap args `third_party/brush/brush-shell/src/args.rs` |
| `-lc CMD` / `-c -l CMD` / `-cl` | supported (login flag set, `shopt login_shell` true) | `brush-shell/src/entry.rs:446`, tests `entry.rs:835-880`, smoke |
| login startup files | partial: login sources system profile (`get_system_profile_path`), then `~/.bash_profile`/`.bash_login`/`.profile` | `brush-core/src/shell/initscripts.rs:83-115`; no `/etc/profile` on a bare Windows box, so effectively `~/.bash_profile` only (Git Bash's `/etc/profile` PATH setup is not replicated; Sill instead prepends tools dir `lib.rs:309`). Not smoke-tested with a populated profile |
| `$0` under `-lc` | partial: `$0` = full exe path with backslashes (`<sill-checkout>\...\bash.exe`), real bash gives `bash`/`-bash` | smoke |
| reports as bash | supported: `BASH_VERSION=5.2.37(1)-release` (`brush-core/src/wellknownvars.rs:9-11,212`), `$BASH` = exe path with `/` (`:66-75`), `$OSTYPE=msys`, also `BRUSH_VERSION` | smoke |
| UTF-8 in/out | supported: bytes `68 c3 a9 6c 6c 6f`; console forced to CP 65001 (`lib.rs:118-135`, `SILL_CONSOLE_CP`) | smoke |
| quoting | supported (single/double/embedded quotes ok). Caveat: Windows PowerShell 5.1 callers drop inner quotes | smoke; README "With an agent harness" |
| arg encoding to native programs | supported: `crates/sill-winargs` (CRT rules for .exe, cmd rules for .bat) | spec vectors test |
| Windows <-> Bash paths | supported: `$PWD`,`$HOME` in `C:/...`; `/c/...`, `/tmp` (= `\tmp` on current drive) accepted; arg to native program rewritten only if whole arg is an existing `/c/..` path; `cygpath` bundled (needs package) | smoke (`cygpath -w /c/Windows` -> `C:\Windows`), README Known limits |
| cwd inheritance | supported (`pwd` = launch dir, `cd /c/Windows`, `cd <repos>` both work) | smoke |
| env preservation | supported (passthrough ok); defaults added unless `SILL_NO_ENV_DEFAULTS=1` (PAGER=cat, UTF-8 Python, telemetry off...) -> env is NOT purely preserved | smoke; `lib.rs:44,380` |
| stdin/stdout/stderr | supported (stdin piped to `cat`; script from stdin works; `>&2` separate) | smoke |
| exit status | supported (`exit 7`->7, 3, 4; `ls` missing -> 2) | smoke |
| pipelines | supported | smoke |
| redirections | supported (`>`, `>>`, `2>&1`, `/dev/null`) | smoke |
| background `&` | supported; bg job runs in a Job Object that outlives the shell and doesn't hold output pipe; `kill $!` ends tree | smoke; `brush-core/src/sys/job.rs:9-14`, `interp.rs:316` |
| cancellation / kill of shell | supported: each foreground program runs in its own Job Object with KILL_ON_JOB_CLOSE (`sys/job.rs:79,133`), so killing bash.exe kills the tree; smoke: `timeout 2 bash -c 'ping -n 30'` left no ping.exe | smoke |
| Ctrl-C / signals | partial: no Windows signals; `trap INT TERM` accepted but only EXIT/ERR/DEBUG/RETURN run; tokio `ctrl_c` is used (`sys/windows.rs:21`). Not tested interactively | README "Known limits" |
| timeout termination | harness-side (Sill has none for `-c`); MCP mode has `timeout_ms` (default 120000, max 600000, `mcp.rs:71,124`). Job-object tree kill makes harness timeouts effective | `mcp.rs`; smoke |
| CRLF/LF | supported: `\r\n` passes through byte-exact; `apply_patch` preserves line endings; scripts with CRLF not specifically tested | smoke; README |
| `-c` windowless start | supported: invisible console when started without one (Claude Code style) | `lib.rs:118-135` |
| Unsupported | `coproc`, stopped jobs, fds >2 to programs, `exec -a`, `cp <(cmd)`; no sudo/apt | README Known limits |

Caller shapes: Claude Code (`CLAUDE_CODE_GIT_BASH_PATH`, basename must be `bash`/`sh`, `bash.rs:1-2`; replayed contract in `tests/claude_code.rs`, 13 pass). Codex-style `bash.exe -lc "cmd"` works identically to `-c -l`. Real blockers for either: none observed; watch `$0`, profile loading, and env defaults.

## 5. SILL_TRACE and other env

`SILL_TRACE=<file>` (`crates/sill/src/lib.rs:87-116`): when set non-empty, appends one JSONL line per invocation (create+append, errors ignored, no locking; runs before arg parsing, so it also logs `--help`/`--mcp`). Schema:

```json
{"pid":<u32>,"cwd":"<string>","argv":["<argv0 = full exe path>","-lc","echo t"]}
```
Strings are JSON-escaped for `"` `\` and control chars < 0x20 (`\u00xx`); non-ASCII emitted raw UTF-8; lossy conversion for non-Unicode. No timestamp, exit status, env, or duration. Removed from the console helper's env (`lib.rs:266`). Verified: `{"pid":18896,"cwd":"<oxide-repo>","argv":["<sill-checkout>\\target\\release\\bash.exe","-lc","echo t"]}`.

Other env vars read: `SILL_CONSOLE_CP` (`lib.rs:134,224`), `SILL_CONSOLE_FALLBACK` (`:191`), `SILL_NO_TOOLS` (`:308`), `SILL_TOOLS_DIR` (set/read `:322,505`; `brush-core/src/commands.rs:492`), `SILL_NO_ENV_DEFAULTS` (`:380,487`), `SILL_MCP_ROOT` (`mcp.rs:273`), `SILL_MCP_STATE` (`mcp.rs:48`, internal).

**MCP mode exists**: `bash.exe --mcp` (`mcp.rs:42`, dispatched at `lib.rs:51`), tools `bash`, `bash_output`, `bash_kill`. Not needed; do not pass `--mcp` (only triggers when it is the sole argument).

## 6. Gaps for Oxide

1. License: no grant (blocking for redistribution).
2. 1 of 99 tests fails on this host (Store python stub); environmental.
3. Bare cargo build lacks bundled `grep/sed/awk/jq/rg` (needs the packaging pipeline, GPL tools).
4. `$0` is a backslash exe path; default env additions; login profile only `~/.bash_profile`-style.
