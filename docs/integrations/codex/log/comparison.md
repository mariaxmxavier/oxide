# Codex patch: before vs after

Commit `ce03607a0e59761eedcdeeaea8a2967cdc423d39` on `oxide/sill-shell` over `rust-v0.173.0` (`fcff6f63`). Not pushed. 20 files, +747/-6.

## Spec section 2 rows

| # | before (0.173.0) | after | evidence |
|---|---|---|---|
| 1 `WindowsToml` | no `shell_path` | `pub shell_path: Option<PathBuf>` with doc comment | `config/src/types.rs`; `windows_toml_tests` (3 tests) |
| 2 shell helper | only `get_shell_by_model_provided_path` (PATH search with fallback) | `core/src/shell/configured.rs`: `shell_from_configured_path`, `resolve_windows_shell`, `select_session_shell`, `ConfiguredShellError` (NotAbsolute, NotAFile, NotBash), all built on `detect_shell_type` | `shell::configured::tests` (12 tests) |
| 3 `Config` | none | `Config.windows_shell: Option<Shell>`, resolved in `load_from_base_config_with_overrides`; errors are `io::ErrorKind::InvalidInput` naming the path and reason | `config::windows_shell_tests` (7 tests) |
| 3 profiles | n/a | Not changed. Profile-v2 files are a user config layer TOML-merged into `cfg`, so `[windows] shell_path` in a profile file already applies. The legacy `ConfigProfile.windows` (`[profiles.x.windows]`) is never read by core for any windows key, including `sandbox`. As the spec requires, no new merge logic was added. | `config/src/loader/mod.rs:300-345`, grep shows no core reader of profile `.windows` |
| 4 session | `user_shell_override.unwrap_or_else(default_user_shell)` | `select_session_shell(override, config.windows_shell, default_user_shell)`: the override keeps precedence | precedence tests in `configured_tests.rs` |
| 5 `ExecCommandHandler::Default` | calls `default_user_shell()` | unchanged. Confirmed test-only: every `ExecCommandHandler::default()` call is in `*_tests.rs` or `session/tests*`. Production uses `ExecCommandHandler::new(options)` from `spec_plan.rs` | grep |
| 6 guidance | Windows guidance whenever the executor platform is windows | also requires no POSIX (bash/zsh/sh) turn shell. `has_powershell` was already keyed on `ShellType::PowerShell`, so it is unchanged | `spec_plan_tests::exec_command_windows_guidance_is_gated_on_session_shell_type` (PowerShell and Cmd get guidance, bash does not get it and gets no `Remove-Item`); `shell_spec_tests::windows_shell_guidance_is_only_added_when_requested` |
| 7 snapshot | bail for PowerShell/Cmd only | also bails on Windows for every shell type (default: skip until verify shows Sill passes) | `shell_snapshot.rs:551` |
| 8 `get_command` | model `shell` resolved through `get_shell_by_model_provided_path` (WSL `System32\bash.exe` or `cmd.exe` fallback possible) | on Windows, when the session shell is bash and the requested shell is bash, the configured session executable is reused. Other requests behave as before | `unified_exec_tests::test_get_command_reuses_configured_bash_for_bash_request` |
| 9 review | n/a | left unchanged. `mcp_openai_file.rs:411` is inside `#[cfg(test)] mod tests` (line 303). `exec-server-protocol/src/protocol.rs:311` builds executor info for exec-server environments. Local sessions take their shell from `local_shell` (the session `default_shell`), and only remote environments use `info.shell` (`environment_selection.rs:1098`). No local session impact | code reading |
| 10 schema | no `shell_path` | regenerated with `codex-write-config-schema` (+4 lines); drift test passes | tests.md rows 1 and 10 |
| 11 docs | none | `docs/config.md` "Windows session shell" section; `docs/example-config.md` example linking to it | diff |
| tests | n/a | exec_policy: configured `C:\Tools\sill\bash.exe -lc "git status && ls -la"` is trusted as a whole command and parsed into `[git status]`, `[ls -la]` (Generic origin); another `bash.exe` path is not trusted | `executable_identity_tests` |

Unset behavior: `unset_shell_path_leaves_windows_shell_unset` (Config) plus `unset_configuration_keeps_platform_default` (selection uses `default_user_shell`). On non-Windows hosts `resolve_windows_shell` always returns `Ok(None)`.

## Changes to the earlier session's work

- Replaced the wrong test `windows_table_rejects_unknown_keys` (serde accepts unknown keys; only the schema denies them) with a round-trip test.
- Added `select_session_shell` so precedence is unit-tested, and used it in `session.rs` (same semantics as the spec's `or_else` form).
- Added the missing config-load, exec_policy and spec_plan tests. The existing `exec_command_guidance_follows_executor_platform_and_fallbacks` now pins a PowerShell session shell, so its expectations stay the same on Linux hosts, where the default shell is bash and the new gating would otherwise apply.
- Normalized `shell_spec_tests.rs` from CRLF, introduced by the earlier session, back to LF.

## Cargo.lock

The working tree had 356 changed lines in `Cargo.lock`. Every one was `version = "0.0.0"` -> `version = "0.173.0"` (178 packages); no dependency was added or removed. The cause is the release commit at the tag: it sets workspace `version = "0.173.0"` (`Cargo.toml:180`) but leaves the lockfile at `0.0.0`, so any cargo command rewrites it. The patch adds no dependency (`thiserror`, `tempfile`, `anyhow`, `pretty_assertions`, `toml` were already dependencies of the touched crates). The churn is unrelated to the patch and was reverted; it is not in the commit. Consequence: `cargo metadata --locked` at the tag fails (`error: cannot update the lock file ... because --locked was passed`), so builds of this tag cannot use `--locked` unless the lockfile is regenerated. That is upstream state, not something the patch introduced.

## Risks and cross-component notes

- Project-local config: `config/src/loader/mod.rs` `PROJECT_LOCAL_CONFIG_DENYLIST` blocks `notify`, `profiles` and similar keys from repository `.codex/config.toml` because they choose which local commands run. `windows` is not on that list, so a trusted project config could set `[windows] shell_path`. The path must be absolute and named bash, which limits but does not remove the risk. This is outside the section-2 file list; the orchestrator decides whether to add a follow-up row.
- WSL `C:\Windows\System32\bash.exe` counts as a trusted system shell in `executable_identity.rs` (System32 parent), an upstream behavior. The patch avoids selecting it when bash is configured (row 8).
- Multi-environment turns: guidance is dropped if any environment's shell is POSIX.
- Build status: no release binary built (see tests.md "Not run").
