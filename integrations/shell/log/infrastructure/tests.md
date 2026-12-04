# infrastructure tests (Phase 01)

Scope: `integrations/shell/src/infrastructure/**` (adapters, Sill-backed tests), with the whole-crate runs also covering entrypoints.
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



### Review fix: installer layout (2026-12-04)

Finding: `Install-Oxide.ps1` puts the fork `bash.exe` in `<version>\<shell_dir>\bash.exe` with `[release] shell_dir = "sill"`, but `discover` only checked `<version>\bash.exe`. Fix: `SillInstall` checks `<version>\sill\bash.exe` first (constant `PINNED_SILL_SHELL_DIR` in `main.rs`, tied to `dependency.toml` by `tests/cli.rs::discover_finds_bash_in_the_installer_shell_dir_layout`), then `<version>\bash.exe`. `NotInstalled` names both paths.

Every command in the summary table that runs cargo was rerun after the fix:

```
$ cargo fmt --check; echo "fmt exit=$?"
fmt exit=0
$ cargo clippy --locked --all-targets -- -D warnings
warning: `oxide-shell` (manifest) generated 1 warning      # same unused `serde` manifest warning
clippy exit=0
$ cargo test --locked
test result: ok. 75 passed; 0 failed; 0 ignored    (unittests)
test result: ok. 4 passed; 0 failed; 0 ignored     (architecture)
test result: ok. 9 passed; 0 failed; 0 ignored     (cli, includes discover_finds_bash_in_the_installer_shell_dir_layout)
test result: ok. 0 passed; 0 failed; 6 ignored     (sill, gated)
test result: ok. 7 passed; 0 failed; 0 ignored     (toml_merge)
$ OXIDE_SILL_BASH='<sill-checkout>\target\release\bash.exe' cargo test --locked --test sill -- --ignored
test configure_codex_dry_run_against_sill_writes_nothing ... ok
test configure_claude_dry_run_returns_the_environment_value ... ok
test verify_without_trace_reports_the_trace_check_as_skipped ... ok
test discover_falls_back_to_bash_in_the_version_directory ... ok
test discover_finds_the_installer_layout ... ok
test verify_passes_every_check_including_trace ... ok
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.79s
$ cargo test --locked --test sill -- --ignored        # gate check, OXIDE_SILL_BASH unset
test result: FAILED. 0 passed; 6 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
```

Manual `discover` in the installer layout:

```
$ T=<temp>/infra-layout; mkdir -p $T/localappdata/Oxide/sill/0.6.4/sill $T/home $T/tmp $T/logs
$ cp <sill-checkout>/target/release/bash.exe $T/localappdata/Oxide/sill/0.6.4/sill/
$ LOCALAPPDATA="$T/localappdata" USERPROFILE="$T/home" HOME="$T/home" TEMP="$T/tmp" TMP="$T/tmp" target/debug/oxide-shell.exe discover --log-dir "$T/logs"
{"codex_version":"codex-cli 0.173.0","command":"discover","ok":true,"shell":"<temp>/infra-layout/localappdata\\Oxide\\sill\\0.6.4\\sill\\bash.exe","source":"installed","version":"sill 0.6.4 (brush 0.4.0, git:d356768)"}
exit=0
$ rm $T/localappdata/Oxide/sill/0.6.4/sill/bash.exe; <same discover command>
{"command":"discover","error":"Sill 0.6.4 bash.exe not found at '<temp>/infra-layout/localappdata\\Oxide\\sill\\0.6.4\\sill\\bash.exe' or '<temp>/infra-layout/localappdata\\Oxide\\sill\\0.6.4\\bash.exe'","ok":false}
exit=1
```


### Negative cases

```
$ cp /c/Windows/System32/where.exe $T/fake/bash.exe
$ $B verify --shell "$(cygpath -w $T/fake/bash.exe)" --log-dir $T/logs
oxide-shell: verify: ...\fake\bash.exe 0 passed, 14 failed, 1 skipped: argv-c, argv-lc, ...
exit=1
$ $B configure claude --shell "$(cygpath -w $T/fake/bash.exe)" --dry-run --log-dir $T/logs
{"agent":"claude","command":"configure claude","error":"shell probe failed: --version exited with Some(1)","ok":false}
exit=1
$ $B configure claude --shell 'C:\nope\bash.exe' --dry-run ...      -> exit=1 "shell does not exist"
$ $B configure codex --shell relative/bash.exe ... --dry-run         -> exit=1 "shell path must be absolute"
```


## Not run

- Real `configure codex` without `--dry-run` against `~/.codex`: not run by design (development must not touch the real profile). The apply path was exercised only in temp Codex homes (`tests/toml_merge.rs`, and a manual run in `<temp>/infra-manual`).
- `discover` against the real `%LOCALAPPDATA%/Oxide/sill/0.6.4`: not run; nothing is installed there yet (installer belongs to bootstrap). Tested with a temp `LOCALAPPDATA` in the installer layout (`<version>\sill\bash.exe`, from `Install-Oxide.ps1` and `[release] shell_dir`) instead. A real `Install-Oxide.ps1` run followed by `discover`: not run (the installer is owned by bootstrap; a real install is the orchestrator's activation step).
- Sill-backed checks with the full upstream runtime zip next to `bash.exe`: not run; the zip is not extracted on this host. The checks use only `echo`, `printf`, `pwd`, `cat`, and `declare`/`alias`; `type cat` under Sill reports `cat is a shell builtin`, so they do not depend on the zip tools. The installed-layout run belongs to the orchestrator's activation step.
