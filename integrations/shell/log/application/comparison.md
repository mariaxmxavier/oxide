# application before vs after (Phase 01)

Baseline: state left by the earlier session (untracked files, no commits for `integrations/`). Evidence commands are in `tests-core.md`.

| area | before | after | evidence |
|---|---|---|---|
Scope: `src/application/**` plus the cross-layer rows (architecture test, Cargo, open items) that also apply to domain.

| `LogRecord` | `{ts, command, outcome, detail}` | adds `component` (ADR 0003 schema `{ts, component, command, outcome, detail}`), `LOG_COMPONENT = "oxide-shell"`, `LogRecord::new` | 2 tests |
| `DiscoveryError` | not `Clone` | `Clone` (needed by fakes, harmless) | 2 tests |
| verification trace check | named `trace-exit-record`; passed if any appended line contained `"exit_code"`, so concurrent shells writing to the same `SILL_TRACE` could make it pass falsely | named `trace-start-exit`; finds the probe's start record by the `oxide-trace-probe` marker in `argv`, then requires an exit record with the same `pid` and `exit_code` 0 (spec 3.3: "start+exit record with matching pid"); integer fields read without a JSON crate | 11 verification tests, including other-process records ignored |
| application unit tests | none | fakes for `ShellRunner`, `FileStore`, `EnvironmentReader`, `ContractCheck`, `AgentConfigurator`, `ShellLocator`, `AgentLocator`; dry-run writes nothing, unchanged plan not applied, apply errors surfaced, skip is not pass | 22 tests pass in harness |
| `tests/architecture.rs` | missing | scans every non-comment line per layer: domain = std only; application = domain + std + thiserror; infrastructure must not use entrypoints; serde/serde_json/toml_edit banned from domain and application (inline paths too); no grouped `crate::{..}`; no `std::fs/process/net/env::var` in domain/application; no `utils/helpers/common/misc` modules | 4 tests pass; mutation (cfg'd-out `use toml_edit` in domain) makes it fail |
| formatting | `ports/configuration.rs`, `ports/execution.rs` not rustfmt-clean | rustfmt-clean (`rustfmt --check --edition 2024` exit 0) | tests-core.md |
| `Cargo.toml` (root, crate), `Cargo.lock` | present | unchanged; `cargo tree --locked` shows only the 4 allowed crates and their transitive set (21 lock entries) | tests-core.md |


## Open items for the orchestrator (cross-component)

1. crate-infra: `src/entrypoints.rs` / `src/entrypoints/cli.rs` missing; `main.rs` cannot compile. Blocks all repo cargo commands.
2. crate-infra: `platform/windows/filesystem.rs` `JsonlLogSink` should write the new `component` field; entrypoints should build records with `LogRecord::new(...)`.
3. crate-infra: entrypoints should use `CommandKind::name()` for log `command` values; otherwise `CommandKind` is dead code in the binary and clippy `-D warnings` fails.
4. `serde` is declared but unused (`cargo::unused_dependencies` warning). Kept because the spec lists it as allowed and infra may derive `Serialize` for JSON output; if infra does not use it, crate-core should drop it from the crate `Cargo.toml` and refresh `Cargo.lock` (removes `serde`, `serde_derive`).
5. Optional: a `src/lib.rs` (not in any owner's paths) would let core layers be tested independently of the binary; decision for the orchestrator.
