# Sill fork: test evidence (Phase 01, spec section 1)

Repository `<sill-checkout>`, branch `oxide/main`, commit `d356768574763a674067c625648c43926344c187` (parent `1a55a15`, tag `v0.6.4`).
Toolchain 1.99.1 (`rust-toolchain.toml`). Host: Windows 11, x86_64-pc-windows-msvc.
`<tmp>` = the job temp dir (`TMP`/`TEMP` were set to it for every test run). `B` = `<sill-checkout>/target/release/bash.exe`.

## Summary

| check | result |
|---|---|
| `cargo build --release --locked` | pass |
| `cargo test --locked -p sill --test trace` (10 tests) | pass |
| `trace.rs` unit tests (timestamp, JSON escaping; 7 tests) | pass |
| `posix_path` unit (5) + integration (5) tests | pass |
| `cargo test --locked --workspace --no-fail-fast` | 125 pass, 1 fail: the documented host failure `store_python_stub_is_skipped` |
| manual `SILL_TRACE=f bash.exe -lc "exit 7"` | pass: start+exit, `exit_code":7`, RFC 3339 `ts`, `duration_ms` |
| `bash.exe --version` | pass: `sill 0.6.4 (brush 0.4.0, git:d356768)` |
| `cargo clippy --locked -p sill --all-targets` | 1 warning, upstream code (`lib.rs:333`, `ensure_drive_tmp`), none in changed code |
| `cargo fmt --check` | not enforced: upstream sill is not rustfmt-clean (diffs in untouched `lib.rs` lines); not applied, to keep the diff minimal |
| vendored brush `brush-shell` lib unit tests (modified `entry.rs`) | pass: 47 passed, 0 failed |
| vendored brush `brush-integration-tests`, modified vs upstream `1a55a15` | same result on both: 157 cases, 150 ok, 1 failed (`zsh preexec skips a syntax error`, stderr prefix), 6 known to fail, 6 skipped. The failure is upstream, not caused by the change |
| vendored brush `brush-version-tests`, `brush-interactive-tests` | pass (0 tests each on this host) |
| vendored brush `brush-compat-tests`, `brush-completion-tests` | not completed: compat harness reports host fixture errors (pty tests unsupported on Windows, os errors 123/3) and ended with exit 143; completion tests were still running when the 580 s limit was reached. No baseline run either, so they say nothing about the change |
| vendored brush `cargo clippy -p brush-shell --all-targets` | fails the same way on modified and upstream trees: `brush-core` (unchanged) has 54 clippy errors under toolchain 1.99.1; `brush-shell` was not reached |
| `rustfmt --check` on `entry.rs` | 1 diff, unchanged upstream code (line 1019 modified / 1008 upstream: the change adds 11 lines); none in the changed lines 66-154 |

## Commands and output (trimmed, verbatim)

### Release build
```
$ cd <sill-checkout> && cargo build --release --locked
   Compiling brush-shell v0.4.0 (<sill-checkout>\third_party\brush\brush-shell)
   Compiling sill v0.6.4 (<sill-checkout>\crates\sill)
    Finished `release` profile [optimized] target(s) in 38.07s
```
One rebuild between runs failed with `Access is denied. (os error 5)` (the release `bash.exe` was locked by another process); the immediate retry succeeded (`Finished release ... in 3.09s`), and the post-commit rebuild succeeded (`in 33.99s`).

### Trace integration tests
```
$ cargo test --locked -p sill --test trace
running 10 tests
test arguments_are_escaped_as_json ... ok
test exit_record_matches_pid_and_exit_code ... ok
test start_record_has_every_field_in_order ... ok
test exit_record_for_a_login_shell ... ok
test unwritable_trace_changes_nothing ... ok
test version_is_traced_too ... ok
test old_fields_keep_their_form ... ok
test unset_or_empty_writes_nothing ... ok
test records_append_across_runs ... ok
test duration_covers_the_command ... ok
test result: ok. 10 passed; 0 failed
```
First run: `duration_covers_the_command` failed (`left: Null, right: 0`). Cause: `sleep` is a bundled tool, so sill runs itself for it and that child, inheriting `SILL_TRACE`, writes its own start/exit records, so line 2 was the child's start. The test was corrected to select the exit record by the parent pid (the trace file showed 4 records: parent start, child start, child exit 1003 ms, parent exit 1045 ms). This is the expected behavior, not a bug.

### Unit tests
```
$ cargo test --locked -p sill --lib trace
test trace::tests::epoch_is_1970 ... ok
test trace::tests::json_keeps_non_ascii_text ... ok
test trace::tests::json_escapes_quotes_backslashes_and_controls ... ok
test trace::tests::last_moment_of_leap_day_2024 ... ok
test trace::tests::leap_day_2000_with_milliseconds ... ok
test trace::tests::start_of_2026_12_04 ... ok
test trace::tests::one_millisecond_before_the_epoch ... ok
test result: ok. 7 passed; 0 failed

$ cargo test --locked -p sill --lib posix_path
test posix_path::tests::other_invocations_are_not ... ok
test posix_path::tests::a_windows_usr_bin_is_not_the_entry ... ok
test posix_path::tests::appends_the_entry_last ... ok
test posix_path::tests::claude_code_snapshot_and_codex_forms_are_login_commands ... ok
test posix_path::tests::keeps_a_path_that_has_it ... ok
test result: ok. 5 passed; 0 failed
```

### Full workspace
```
$ cargo test --locked --workspace --no-fail-fast      (rc=101)
     Running unittests src\lib.rs (sill)          test result: ok. 24 passed; 0 failed
     Running tests\claude_code.rs                 test result: ok. 13 passed; 0 failed
     Running tests\fork_fixes.rs
test store_python_stub_is_skipped ... FAILED
thread 'store_python_stub_is_skipped' panicked at crates\sill\tests\fork_fixes.rs:464:5:
python3 is %LOCALAPPDATA%/Microsoft/WindowsApps/python3.exe
python is %LOCALAPPDATA%/Programs/Python/Python314/python.exe
python is %LOCALAPPDATA%/Microsoft/WindowsApps/python.exe
Python 3.14.3
                                                  test result: FAILED. 42 passed; 1 failed
     Running tests\mcp.rs                         test result: ok. 13 passed; 0 failed
     Running tests\npm_script_shell.rs            test result: ok. 4 passed; 0 failed
     Running tests\posix_path.rs                  test result: ok. 5 passed; 0 failed
     Running tests\trace.rs                       test result: ok. 10 passed; 0 failed
     Running unittests src\lib.rs (sill_errno)    test result: ok. 1 passed; 0 failed
     Running unittests src\lib.rs (sill_winargs)  test result: ok. 12 passed; 0 failed
     Running tests\vectors.rs                     test result: ok. 1 passed; 0 failed
```
Total 126 tests: 125 pass, 1 fail. Baseline (research, upstream v0.6.4 on this host) was 98 pass + the same failure; the difference is the 27 new tests (7 trace unit, 10 trace integration, 5 posix_path unit, 5 posix_path integration). `store_python_stub_is_skipped` is a known host failure: this machine has a real Python install whose Store `python3.exe` alias is first on PATH; it fails identically on the unmodified upstream tag.

Flaky observation: in one targeted run (`--test posix_path --test claude_code`, without `--no-fail-fast`) `detached_console_fallback_for_older_windows` failed once; three isolated reruns passed (`1 passed ... 0.52s/0.52s/0.42s`) and it passed in both full workspace runs. It tests the console fallback path, which this change does not touch; recorded as a timing-sensitive upstream test.

### Manual acceptance (release binary, cwd `<oxide-repo>`)
```
$ SILL_TRACE=<tmp>/manual2.jsonl $B -lc "exit 7"; echo "[exit=$?]"; cat <tmp>/manual2.jsonl
[exit=7]
{"pid":6328,"cwd":"<oxide-repo>","argv":["<sill-checkout>\\target\\release\\bash.exe","-lc","exit 7"],"ts":"2026-12-04T09:07:18.858Z","event":"start"}
{"ts":"2026-12-04T09:07:18.869Z","pid":6328,"event":"exit","exit_code":7,"duration_ms":10}

$ $B --version
sill 0.6.4 (brush 0.4.0, git:d356768)
[exit=0]

$ env -u SILL_TRACE $B -c 'echo hi; exit 3'; ls <tmp>/manual.jsonl.u
hi
[exit=3]
ls: cannot access '<tmp>/manual.jsonl.u': No such file or directory
```

### Snapshot PATH (contingent task), PowerShell, native Windows PATH
```
PS> $env:PATH='C:\Windows\system32;C:\Windows;C:\Program Files\Git\cmd'
PS> & $B -c -l 'printf "export PATH=%q\n" "$PATH"'
before (1a55a15-based build): export PATH=<sill-checkout>/target/release:/c/Windows/system32:/c/Windows:/c/Program\ Files/Git/cmd
after  (d356768):             export PATH=<sill-checkout>/target/release:/c/Windows/system32:/c/Windows:/c/Program\ Files/Git/cmd:/usr/bin
PS> & $B -c 'printf "export PATH=%q\n" "$PATH"'          # not a login shell: unchanged
export PATH=<sill-checkout>/target/release:/c/Windows/system32:/c/Windows:/c/Program\ Files/Git/cmd
PS> $env:SILL_NO_ENV_DEFAULTS='1'; & $B -c -l 'echo "$PATH"'   # opt-out: unchanged
<sill-checkout>/target/release:/c/Windows/system32:/c/Windows:/c/Program Files/Git/cmd
```
The "before" line comes from the build made before `posix_path.rs` was added (same session). Not run: a live Claude Code session creating a real snapshot under `~/.claude/shell-snapshots` (forbidden during development; part of the orchestrator's final activation).

### Vendored brush workspace (review finding: `entry.rs` outside section 5)

Tests ran in `<sill-checkout>/third_party/brush` (modified `entry.rs`, commit `d356768`). The upstream baseline is `git archive 1a55a15` of the whole sill repo, extracted to `<tmp>/brush-base`. The brush workspace depends on `../../crates/sill-errno`, so the whole repo is needed. Each tree has its own `CARGO_TARGET_DIR` under `<tmp>`. Nothing was written into `<sill-checkout>`.
```
$ cd <sill-checkout>/third_party/brush
$ CARGO_TARGET_DIR=<tmp>/brush-target timeout 580 cargo test --locked -p brush-shell --no-fail-fast
     Running unittests src\lib.rs (...brush_shell-c3ac6798c02f45a8.exe)
test result: ok. 47 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
     Running unittests src\main.rs (...brush-b571754be54117aa.exe)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running tests\compat_tests.rs (...brush_compat_tests-c57ed7c57d5a8735.exe)
HARNESS-ERROR [Some("Interactive")] Some("Basic interactive test"): pty test not supported on this platform
HARNESS-ERROR [Some("Patterns")] Some("Expansion with escaped characters"): Failed to initialize fixture: Failed when writing to a file.
Cause: The filename, directory name, or volume label syntax is incorrect. (os error 123)
HARNESS-ERROR [Some("IFS")] Some("Literal word text still globs under a non-default IFS"): Failed to initialize fixture: Failed when writing to a file.
Cause: The system cannot find the path specified. (os error 3)
error: test failed, to rerun pass `-p brush-shell --test brush-compat-tests`
  process didn't exit successfully: `...brush_compat_tests-c57ed7c57d5a8735.exe` (exit code: 143)
     Running tests\completion_tests.rs (...)
(timeout 580 s reached; exit=124)

$ CARGO_TARGET_DIR=<tmp>/brush-target timeout 170 cargo test --locked -p brush-shell --test brush-version-tests
test result: ok. 0 passed; 0 failed; ...      rc=0
$ ... --test brush-interactive-tests
test result: ok. 0 passed; 0 failed; ...      rc=0

$ ... --test brush-integration-tests          # modified (d356768)
* Test case: [zsh preexec skips a syntax error]...
      exit code matches ✔️
      stdout matches ✔️
      stderr DIFFERS:
        - brush: main: syntax error at line 1 col 6
        + brush: syntax error at line 1 col 6
    FAILED.
157 test case(s) ran: 150 succeeded, 1 failed, 6 known to fail, 6 skipped.
rc=1

$ cd <tmp>/brush-base/third_party/brush        # upstream (1a55a15)
$ CARGO_TARGET_DIR=<tmp>/brush-base-target timeout 170 cargo test --locked -p brush-shell --test brush-integration-tests
* Test case: [zsh preexec skips a syntax error]...
      stderr DIFFERS:
        - brush: main: syntax error at line 1 col 6
        + brush: syntax error at line 1 col 6
    FAILED.
157 test case(s) ran: 150 succeeded, 1 failed, 6 known to fail, 6 skipped.
rc=1

$ cargo clippy --locked -p brush-shell --all-targets   # both trees
error: first doc comment paragraph is too long
error: could not compile `brush-core` (lib) due to 54 previous errors

$ rustfmt --check --edition 2024 brush-shell/src/entry.rs
Diff in \?\<sill-checkout>\third_party\brush\brush-shell\src\entry.rs:1019:      # modified
Diff in \?\C:\...\brush-base\third_party\brush\brush-shell\src\entry.rs:1008:  # upstream (same hunk)
```
Result: the `entry.rs` change gives the same results as upstream in every brush-shell suite that finished on this host. Not completed: `brush-compat-tests` and `brush-completion-tests` (host/pty limits and the time limit; see summary).
