# Codex patch: test evidence

Repository: `<codex-checkout>`, branch `oxide/sill-shell`, base `rust-v0.173.0` (`fcff6f6317b59220fa4a928b10c8f75cc706960d`).
Commit under test: `ce03607a0e59761eedcdeeaea8a2967cdc423d39`.
Host: Windows 11, `cargo 1.99.1`, `rustc 1.99.1`. All commands run from `codex-rs` unless noted. Cold `target/` at start.
Lockfile note: `--locked` cannot be used at this tag (see comparison.md), so commands ran without it and the regenerated `Cargo.lock` was reverted afterwards.

| # | command | result |
|---|---|---|
| 1 | `cargo run -p codex-config-schema --bin codex-write-config-schema` (= `just write-config-schema`) | pass: exit 0, `core/config.schema.json` +4 lines (`shell_path`) |
| 2 | `cargo test -p codex-config` | pass: `test result: ok. 432 passed; 0 failed` |
| 3 | `cargo test -p codex-shell-command` | pass: `test result: ok. 175 passed; 0 failed` |
| 4 | `cargo test -p codex-core --lib config::` | pass: `ok. 617 passed; 0 failed` (includes schema drift test) |
| 5 | `cargo test -p codex-core --lib shell` | pass: `ok. 94 passed; 0 failed; 1 ignored` |
| 6 | `RUST_MIN_STACK=8388608 cargo test -p codex-core --lib exec_policy` | pass: `ok. 114 passed; 0 failed` |
| 7 | `RUST_MIN_STACK=8388608 cargo test -p codex-core --lib spec_plan` | pass: `ok. 60 passed; 0 failed` |
| 8 | `RUST_MIN_STACK=8388608 cargo test -p codex-core --lib tools::handlers::shell_spec` | pass: `ok. 5 passed` |
| 9 | `RUST_MIN_STACK=8388608 cargo test -p codex-core --lib tools::handlers::unified_exec` | pass: `ok. 21 passed` |
| 10 | schema drift: `config::schema::tests::config_schema_matches_fixture` (in run 4) | pass |
| 11 | rustfmt with `scripts/format.py` Rust args on changed files, then `--check` | pass (exit 0) |
| 12 | `cargo clippy -p codex-core` | pass with 3 warnings, all upstream code untouched by the patch |
| 13 | `cargo clippy -p codex-core --lib --tests` | fail (exit 101) on upstream integration test files only |

## Verbatim excerpts

1. Schema
```
   Compiling codex-config-schema v0.173.0 (<codex-checkout>\codex-rs\config-schema)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 5m 08s
     Running `target\debug\codex-write-config-schema.exe`
exit=0
+        "shell_path": {
+          "description": "Absolute path to a bash executable, such as `C:\\Tools\\sill\\bash.exe`, used as the default session shell on Windows. ...",
+          "type": "string"
```

2. `cargo test -p codex-config`. First run failed on a test carried over from the earlier session:
```
test windows_toml_tests::windows_table_rejects_unknown_keys ... FAILED
test result: FAILED. 431 passed; 1 failed
```
Cause: `WindowsToml` only has `#[schemars(deny_unknown_fields)]`, which affects the JSON schema; serde still accepts unknown keys. The test asserted behavior that does not exist, so it was replaced by `windows_shell_path_round_trips_through_toml`. Rerun:
```
test windows_toml_tests::windows_shell_path_defaults_to_unset ... ok
test windows_toml_tests::windows_shell_path_parses_from_windows_table ... ok
test windows_toml_tests::windows_shell_path_round_trips_through_toml ... ok
test result: ok. 432 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.38s
```

3. `cargo test -p codex-shell-command`
```
test shell_detect::bash_path_detection_tests::powershell_and_unknown_executables_are_not_bash ... ok
test shell_detect::bash_path_detection_tests::bash_exe_in_any_directory_is_detected_as_bash ... ok
test result: ok. 175 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.72s
```

4. `cargo test -p codex-core --lib config::`
```
test config::schema::tests::config_schema_matches_fixture ... ok
test config::windows_shell_tests::directory_shell_path_fails_to_load ... ok
test config::windows_shell_tests::relative_shell_path_fails_to_load ... ok
test config::windows_shell_tests::missing_shell_path_fails_to_load ... ok
test config::windows_shell_tests::powershell_shell_path_fails_to_load ... ok
test config::windows_shell_tests::unknown_shell_name_fails_to_load ... ok
test config::windows_shell_tests::unset_shell_path_leaves_windows_shell_unset ... ok
test config::windows_shell_tests::existing_bash_exe_is_loaded_on_windows ... ok
test result: ok. 617 passed; 0 failed; 0 ignored; 0 measured; 2405 filtered out; finished in 2.37s
```

5. `cargo test -p codex-core --lib shell`
```
test shell::configured::tests::accepts_absolute_existing_bash_file ... ok
test shell::configured::tests::accepts_bash_exe_name ... ok
test shell::configured::tests::rejects_relative_path ... ok
test shell::configured::tests::rejects_missing_file ... ok
test shell::configured::tests::rejects_directory_named_bash ... ok
test shell::configured::tests::rejects_powershell_executable ... ok
test shell::configured::tests::rejects_unknown_executable_name ... ok
test shell::configured::tests::unset_path_resolves_to_none ... ok
test shell::configured::tests::configured_path_error_is_reported_on_windows_only ... ok
test shell::configured::tests::user_shell_override_takes_precedence_over_configured_shell ... ok
test shell::configured::tests::configured_shell_is_used_without_override ... ok
test shell::configured::tests::unset_configuration_keeps_platform_default ... ok
test result: ok. 94 passed; 0 failed; 1 ignored; 0 measured; 2927 filtered out; finished in 4.14s
```

6/7. Without `RUST_MIN_STACK` the test binary aborted (not a test failure of the patch):
```
process didn't exit successfully: `...codex_core-bae9c4b9938b7b01.exe exec_policy` (exit code: 0xc00000fd, STATUS_STACK_OVERFLOW)
```
The repository's CI sets `RUST_MIN_STACK: "8388608" # 8 MiB` (`.github/workflows/rust-ci.yml:162`). With it:
```
test exec_policy::executable_identity::tests::other_windows_bash_is_not_trusted_as_configured_shell ... ok
test exec_policy::executable_identity::tests::configured_windows_bash_is_parsed_and_trusted ... ok
test result: ok. 114 passed; 0 failed; 0 ignored; 0 measured; 2908 filtered out; finished in 0.85s
test tools::spec_plan::tests::exec_command_guidance_follows_executor_platform_and_fallbacks ... ok
test tools::spec_plan::tests::exec_command_windows_guidance_is_gated_on_session_shell_type ... ok
test result: ok. 60 passed; 0 failed; 0 ignored; 0 measured; 2962 filtered out; finished in 11.36s
```

8/9.
```
test tools::handlers::shell_spec::tests::windows_shell_guidance_is_only_added_when_requested ... ok
test result: ok. 5 passed; 0 failed
test tools::handlers::unified_exec::tests::test_get_command_reuses_configured_bash_for_bash_request ... ok
test result: ok. 21 passed; 0 failed
```

11. `just` is not installed on this host, so `just fmt` could not run as such. Ran the Rust group of `scripts/format.py` by hand on the changed files:
`rustfmt --edition 2024 --config-path rustfmt.toml --config imports_granularity=Item,skip_children=true <files>` -> exit 0 (stable rustfmt warns that `imports_granularity` is nightly-only, same as the script). Then `rustfmt --edition 2024 --config-path rustfmt.toml --check <files changed in HEAD>` -> exit 0.

12. `cargo clippy -p codex-core`
```
   --> core\src\responses_metadata.rs:361:42     (unused variable `include_internal`)
    --> core\src\session\session.rs:1850:13      (collapsible_if)
   --> core\src\rollout_budget.rs:145:9          (let_and_return)
warning: `codex-core` (lib) generated 3 warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 4m 26s
```
None of these lines is in the patch (the only `session.rs` hunk is near line 1501).

13. `cargo clippy -p codex-core --lib --tests`: exit 101. The errors are in upstream integration tests only: `core\tests\suite\scenarios_multi_environment_mcp.rs:44:9` (`unnecessary closure used with bool::then`, error) and `core\tests\suite\scenarios.rs:4671:23` (warning). No diagnostics in patch files.

## Not run

- `just fmt` / `just write-config-schema` through `just`: not run, because `just` is not installed. The equivalent underlying commands were run (rows 1 and 11).
- Full formatter groups (just, buildifier, Python SDK, Python scripts): not run. The patch touches no files they cover.
- Full `cargo test -p codex-core` (all lib and integration tests, about 3000 lib tests plus the `all` suite): not run because of time. Only the filtered runs above.
- Full workspace build of the `codex` binary (`cargo build --release`): not run because of time and size (V8 and other heavy dependencies). There is no candidate binary yet; activation still needs that build.
- Live check with Sill `bash.exe` as `shell_path` in a Codex session: not run. It needs the built binary and a temporary `CODEX_HOME`, which is orchestrator activation.
- Linux and macOS runs: not run. Non-Windows behavior (setting ignored) is covered by `cfg!(windows)` branches in the tests, but those branches ran only on Windows here.
