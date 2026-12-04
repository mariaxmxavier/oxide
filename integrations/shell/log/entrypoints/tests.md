# entrypoints tests (Phase 01)

Scope: `integrations/shell/src/entrypoints/**`, `src/main.rs` (CLI acceptance runs), with the whole-crate runs also covering infrastructure.
Toolchain: `cargo 1.100.0 (3acc79c0c 2026-11-05)`. Host: Windows 11, `core.longpaths=true`.
Sill under test: `<sill-checkout>/target/release/bash.exe`, `--version` = `sill 0.6.4 (brush 0.4.0, git:d356768)` (fork commit `d356768`, "SILL_TRACE: exit records, RFC 3339 timestamps; /usr/bin on PATH for login commands").
Temp root for every manual run: `<temp>/infra-evidence`, where `<temp>` is a job temp directory outside the repository and the real agent homes (personal paths in this log are replaced with placeholders: `<temp>`, `%USERPROFILE%`, `~`) (`TEMP`/`TMP` pointed there too). Integration tests use `CARGO_TARGET_TMPDIR` and redirect `USERPROFILE`, `HOME`, `LOCALAPPDATA`, `TEMP`, `TMP`; `CODEX_HOME` and `SILL_TRACE` are removed.

## Summary

| check | where | result |
|---|---|---|
| `cargo fmt --check` | repo root | PASS (exit 0) |
| `cargo clippy --locked --all-targets -- -D warnings` | repo root | PASS (exit 0); one cargo manifest warning `unused dependency serde` (not a rustc lint, not denied; see cross-component note) |
| `cargo test --locked` | repo root | PASS: 75 unit, 4 architecture, 9 cli, 7 toml_merge; 6 sill tests IGNORED (gated) |
| `OXIDE_SILL_BASH=... cargo test --locked --test sill -- --ignored` | repo root | PASS: 6/6 against the fork `bash.exe` (includes installer layout `<version>\sill\bash.exe` and fallback `<version>\bash.exe`) |
| `cargo test --locked --test sill -- --ignored` without `OXIDE_SILL_BASH` | repo root | FAILS by design (gate asserts), proving the gate never reports a pass without Sill |
| `oxide-shell discover` (temp `LOCALAPPDATA`, installer layout `Oxide\sill\0.6.4\sill\bash.exe`) | manual | PASS, exit 0 (rerun after review fix) |
| `oxide-shell discover` (temp `LOCALAPPDATA`, flat fallback `Oxide\sill\0.6.4\bash.exe`) | manual | PASS, exit 0 (before the fix; layout still accepted) |
| `oxide-shell discover` with no `bash.exe` in either location | manual | FAILS as expected, exit 1, error names both locations |
| `oxide-shell configure codex --dry-run` (temp `--codex-home`) | manual | PASS, exit 0, file byte-identical, no backup |
| `oxide-shell configure claude --dry-run` | manual | PASS, exit 0 |
| `oxide-shell verify` with `SILL_TRACE` (temp) | manual | PASS, 15 passed, 0 failed, 0 skipped |
| `oxide-shell verify` from native PowerShell (no Git Bash env) | manual | PASS, 14 passed, 1 skipped (`SILL_TRACE` unset) |
| negative: `verify` / `configure claude` on a non-Sill exe named `bash.exe` | manual | FAILS as expected, exit 1 |
| real `~/.codex/config.toml` untouched, `~/.oxide` not created | manual | PASS (mtime, size, sha256 prefix identical before/after) |

## Commands and trimmed output

```
$ cargo fmt --check; echo "fmt exit=$?"
fmt exit=0

$ cargo clippy --locked --all-targets -- -D warnings
warning: unused dependency `serde`
  --> integrations\shell\Cargo.toml:15:1
   = note: `cargo::unused_dependencies` is set to `warn` by default
warning: `oxide-shell` (manifest) generated 1 warning
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.34s
clippy exit=0

$ cargo test --locked
     Running unittests src\main.rs
test result: ok. 75 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
     Running tests\architecture.rs
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
     Running tests\cli.rs
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
     Running tests\sill.rs
test configure_claude_dry_run_returns_the_environment_value ... ignored, requires OXIDE_SILL_BASH (absolute path to a Sill bash.exe)
(5 more ignored with the same reason)
test result: ok. 0 passed; 0 failed; 6 ignored; 0 measured; 0 filtered out
     Running tests\toml_merge.rs
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
test exit=0

$ OXIDE_SILL_BASH='<sill-checkout>\target\release\bash.exe' cargo test --locked --test sill -- --ignored
test configure_codex_dry_run_against_sill_writes_nothing ... ok
test configure_claude_dry_run_returns_the_environment_value ... ok
test discover_falls_back_to_bash_in_the_version_directory ... ok
test discover_finds_the_installer_layout ... ok
test verify_passes_every_check_including_trace ... ok
test verify_without_trace_reports_the_trace_check_as_skipped ... ok
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.79s

$ cargo test --locked --test sill -- --ignored        # gate check, OXIDE_SILL_BASH unset
test discover_finds_the_installer_layout ... FAILED
test verify_passes_every_check_including_trace ... FAILED
...
```



### Acceptance commands (spec 6, crate-infra)

Setup: `T=<temp>/infra-evidence`; fork `bash.exe` copied to `$T/localappdata/Oxide/sill/0.6.4/` (flat fallback layout; the installer layout is in the review-fix section below); `$T/codex-home/config.toml` seeded with a comment, `model`, and `[windows] sandbox`; `B=target/debug/oxide-shell.exe`; `S='<sill-checkout>\target\release\bash.exe'`; `TEMP=TMP=$T/tmp`.

```
$ LOCALAPPDATA="$(cygpath -w $T/localappdata)" $B discover --log-dir $T/logs
{"codex_version":"codex-cli 0.173.0","command":"discover","ok":true,"shell":"<temp>\\infra-evidence\\localappdata\\Oxide\\sill\\0.6.4\\bash.exe","source":"installed","version":"sill 0.6.4 (brush 0.4.0, git:d356768)"}
exit=0

$ $B configure codex --shell "$S" --codex-home $T/codex-home --dry-run --log-dir $T/logs
{"agent":"codex","applied":false,"backup":null,"changed":true,"command":"configure codex","diff":["+shell_path = 'F:\\repos\\sill\\target\\release\\bash.exe'"],"dry_run":true,"ok":true,"summary":"set [windows] shell_path in config.toml","target":"<temp>/infra-evidence/codex-home\\config.toml"}
exit=0
$ ls $T/codex-home
config.toml                                  # no backup, content unchanged

$ $B configure claude --shell "$S" --dry-run --log-dir $T/logs
{"agent":"claude","applied":false,"command":"configure claude","dry_run":true,"env":{"CLAUDE_CODE_GIT_BASH_PATH":"F:\\repos\\sill\\target\\release\\bash.exe"},"ok":true,"summary":"set CLAUDE_CODE_GIT_BASH_PATH to the Sill shell"}
exit=0

$ SILL_TRACE="$(cygpath -w $T/logs/shell/sill/invocations.jsonl)" $B verify --shell "$S" --log-dir $T/logs
{"checks":[{"name":"argv-c","status":"passed"},{"name":"argv-lc","status":"passed"},{"name":"argv-c-l-snapshot-shape","status":"passed"},{"name":"exit-status","status":"passed"},{"name":"utf8","status":"passed"},{"name":"pipes","status":"passed"},{"name":"redirect-append","status":"passed"},{"name":"redirect-clobber","status":"passed"},{"name":"redirect-stderr","status":"passed"},{"name":"cwd-inheritance","status":"passed"},{"name":"env-passthrough","status":"passed"},{"name":"env-passthrough-no-defaults","status":"passed"},{"name":"crlf-stdin-passthrough","status":"passed"},{"name":"codex-argv-lc","status":"passed"},{"name":"trace-start-exit","status":"passed"}],"command":"verify","ok":true,"shell":"F:\\repos\\sill\\target\\release\\bash.exe","summary":{"failed":0,"passed":15,"skipped":0}}
exit=0
(empty "detail" fields trimmed)
```

JSONL records written (`$T/logs/oxide/`):

```
## configuration.jsonl
{"command":"configure codex","component":"oxide-shell","detail":"dry run: would change <temp>/infra-evidence/codex-home\\config.toml","outcome":"ok","ts":"2026-12-04T09:16:14Z"}
{"command":"configure claude","component":"oxide-shell","detail":"validated F:\\repos\\sill\\target\\release\\bash.exe for CLAUDE_CODE_GIT_BASH_PATH","outcome":"ok","ts":"2026-12-04T09:16:14Z"}
## installation.jsonl
{"command":"discover","component":"oxide-shell","detail":"sill 0.6.4 (brush 0.4.0, git:d356768) at C:\\...\\localappdata\\Oxide\\sill\\0.6.4\\bash.exe","outcome":"ok","ts":"2026-12-04T09:16:13Z"}
## runtime.jsonl
{"command":"verify","component":"oxide-shell","detail":"F:\\repos\\sill\\target\\release\\bash.exe 15 passed, 0 failed, 0 skipped","outcome":"ok","ts":"2026-12-04T09:16:17Z"}
```

Sill trace file `$T/logs/shell/sill/invocations.jsonl`: 38 lines after one `verify`; the probe pair:

```
{"pid":24444,"cwd":"...\\oxide-verify-16716","argv":["F:\\repos\\sill\\target\\release\\bash.exe","-c","echo oxide-trace-probe"],"ts":"2026-12-04T09:12:44.744Z","event":"start"}
{"ts":"2026-12-04T09:12:44.769Z","pid":24444,"event":"exit","exit_code":0,"duration_ms":25}
```

The `oxide-verify-<pid>` work directory under `$T/tmp` is removed after the run (`ls $T/tmp` empty).


### Native PowerShell environment

```
PS> & <oxide-repo>\target\debug\oxide-shell.exe verify --shell '<sill-checkout>\target\release\bash.exe' --log-dir "$T\logs-pwsh"
{... 14 x "passed", "trace-start-exit":"skipped" (SILL_TRACE not set) ...,"summary":{"failed":0,"passed":14,"skipped":1}}
exit=0
PS> & '<sill-checkout>\target\release\bash.exe' -c -l 'echo "$PATH"'
<sill-checkout>/target/release:/c/Program Files/PowerShell/7:~/AppData/Local/mise/installs/...
```


### Real profile untouched

```
$ (stat -c '%y %s' ~/.codex/config.toml; sha256sum ~/.codex/config.toml | cut -c1-16; ls ~/.oxide) # before and after all runs
2026-12-03 03:35:23.770226400 -0300 9249
36b1ceca53203a27
ls: cannot access '~/.oxide': No such file or directory
$ diff after before && echo "real ~/.codex/config.toml unchanged, ~/.oxide absent"
real ~/.codex/config.toml unchanged, ~/.oxide absent
```

(`discover` runs `codex --version` read-only, which reported `codex-cli 0.173.0`.)


## Not run

- Real `configure codex` without `--dry-run` against `~/.codex`: not run by design (development must not touch the real profile). The apply path was exercised only in temp Codex homes (`tests/toml_merge.rs`, and a manual run in `<temp>/infra-manual`).
- `discover` against the real `%LOCALAPPDATA%/Oxide/sill/0.6.4`: not run; nothing is installed there yet (installer belongs to bootstrap). Tested with a temp `LOCALAPPDATA` in the installer layout (`<version>\sill\bash.exe`, from `Install-Oxide.ps1` and `[release] shell_dir`) instead. A real `Install-Oxide.ps1` run followed by `discover`: not run (the installer is owned by bootstrap; a real install is the orchestrator's activation step).
- Sill-backed checks with the full upstream runtime zip next to `bash.exe`: not run; the zip is not extracted on this host. The checks use only `echo`, `printf`, `pwd`, `cat`, and `declare`/`alias`; `type cat` under Sill reports `cat is a shell builtin`, so they do not depend on the zip tools. The installed-layout run belongs to the orchestrator's activation step.
