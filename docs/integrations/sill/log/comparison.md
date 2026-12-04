# Sill fork: before vs after (Phase 01, spec section 1)

Before: upstream tag `v0.6.4` (`1a55a15`). After: `oxide/main` commit `d356768574763a674067c625648c43926344c187`.

## Files changed

| file | change |
|---|---|
| `crates/sill/src/trace.rs` (new) | `start() -> Option<TraceSession>`, `TraceSession::finish(self, exit_code)`; RFC 3339 formatter (civil-from-days) and JSON string escaping, with unit tests |
| `crates/sill/src/lib.rs` | inline `trace_invocation()` (old `lib.rs:87-116`) removed; `let trace = trace::start();` at the same point; `--version` and the shell's end go through `exit_traced(trace, code)`; `posix_path::apply(&args)` in the Windows setup block; `mod trace; mod posix_path;` |
| `third_party/brush/brush-shell/src/entry.rs` | `run_to_exit_code() -> i32` added; `run()` is now `std::process::exit(run_to_exit_code())`. See "Deviation" |
| `crates/sill/src/posix_path.rs` (new, contingent task) | trailing `/usr/bin` PATH entry for login shells running a command |
| `crates/sill/tests/trace.rs`, `crates/sill/tests/posix_path.rs` (new) | integration tests against the real binary |

License files and notices: untouched (`git show --stat d356768` lists only the six files above).

## Trace records

Before (research smoke sample, `docs/integrations/sill/log/research-smoke.md`):
```
{"pid":18896,"cwd":"<oxide-repo>","argv":["<sill-checkout>\\target\\release\\bash.exe","-lc","echo t"]}
```
After (same command, same cwd):
```
{"pid":30684,"cwd":"<oxide-repo>","argv":["<sill-checkout>\\target\\release\\bash.exe","-lc","echo t"],"ts":"2026-12-04T09:07:19.069Z","event":"start"}
{"ts":"2026-12-04T09:07:19.074Z","pid":30684,"event":"exit","exit_code":0,"duration_ms":5}
```
The old fields keep their order and encoding byte for byte (only the pid differs, as it must); the start line adds `ts` and `event` after them. Test `old_fields_keep_their_form` rebuilds the old-schema prefix from parsed values and asserts the new line starts with it. Unset or empty `SILL_TRACE`: no file is written and output/exit code are unchanged (`unset_or_empty_writes_nothing`). Unwritable target (a directory): stdout, stderr and exit code unchanged (`unwritable_trace_changes_nothing`).

Behavior note: bundled tools (`sleep`, `grep`, ... run as `sill.exe <tool> --invoke-bundled`) are separate sill processes and, inheriting `SILL_TRACE`, were already traced with a start line before; they now also get an exit record. Consumers should pair records by `pid`.

## Deviation from the spec (needs orchestrator acknowledgement)

The spec placed the change in `trace.rs` + a `lib.rs` call site, and assumed `run()` returns normally. It does not: `brush_shell::entry::run()` ends in `std::process::exit`, which on Windows is `ExitProcess` (checked in toolchain 1.99.1 `library/std/src/sys/exit.rs`) with no hook, so no exit record can be written from `lib.rs` alone. The minimal fix is in the vendored brush (`third_party/brush/brush-shell/src/entry.rs`, part of the sill repo but not in the section 5 path list): `run_to_exit_code()` returns the code from every path that used to exit (bundled dispatch, argument errors, runtime creation failure, normal end). `run()` keeps its old behavior. The Tokio runtime is `mem::forget`-ed so returning does not wait for blocking tasks, which `process::exit` never did. The sill caller exits immediately after writing the record. Diff: +15/-4 lines.

Review status (finding: edit outside section 5 owned paths): no code change. The deviation stays because without it the exit record cannot be written. Open actions for others: the orchestrator records and accepts the deviation, and the docs owner amends spec sections 1.1/1.3/5 to list `third_party/brush/brush-shell/src/entry.rs` (`run_to_exit_code`) as sill-owned. Evidence added: the vendored brush-shell tests were run against the modified file and against upstream (tests.md).

## Contingent task: Claude Code snapshot PATH (spec 1.5)

Trigger evaluated: with a native Windows PATH (as Claude Code passes it), `bash.exe -c -l` showed `export PATH=<sill-checkout>/target/release:/c/Windows/system32:/c/Windows:/c/Program\ Files/Git/cmd`, with no `/usr/bin` or `/bin` entry, so it fails Claude Code's snapshot check (claude research: an entry `/usr/bin` or `/bin` is required, and every entry before it must match `^/([a-z]/|mingw64/|ucrt64/|clangarm64/|usr/|opt/)`). All existing entries already matched the regex: sill converts `C:\x` to `/c/x`. Outcome: **triggered, implemented** as `crates/sill/src/posix_path.rs`.

Design: on Windows, when the arguments ask for a login shell that runs a command (`-c -l`, `-lc`, `-cl`, `--login -c`) and PATH has no literal `/usr/bin`/`/bin` entry, append `/usr/bin` **last** (so it shadows nothing; every real entry before it is already POSIX-style). Windows has no such directory: the shell's lookup there finds nothing and children see `\usr\bin` (nonexistent), which is harmless (checked: `cmd.exe /d /c "echo %PATH%"` printed `...;C:\Windows;\usr\bin`). Not applied for plain `-c`, scripts, `--version`, `--mcp`; disabled with `SILL_NO_ENV_DEFAULTS=1`. Codex's `-lc` sessions also get the entry, which only adds a final empty lookup.

After:
```
export PATH=<sill-checkout>/target/release:/c/Windows/system32:/c/Windows:/c/Program\ Files/Git/cmd:/usr/bin
```
`tests/posix_path.rs::snapshot_path_passes_claude_codes_check` applies Claude Code's rule to the emitted PATH and passes; existing `tests/claude_code.rs` (13) still pass, including `snapshot_round_trip_with_builtins` and `path_probe_is_posix_style`.

Residual risk: a real directory `\usr\bin` at the root of the current drive would become the last PATH entry for login commands. Not validated: a live Claude Code snapshot (forbidden in development; orchestrator activation step).

## Not changed / not run

- `cargo fmt` not applied: upstream is not rustfmt-clean; new files follow upstream's wide-line style.
- Vendored brush workspace: brush-shell lib unit tests (47) pass. `brush-integration-tests` gives the same result on the modified and upstream (`1a55a15`) trees: 150/157, with the same single upstream failure. `brush-compat-tests` and `brush-completion-tests` did not complete on this host (pty unsupported, fixture os errors, time limit). See tests.md, "Vendored brush workspace".
