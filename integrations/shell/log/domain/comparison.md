# domain before vs after (Phase 01)

Baseline: state left by the earlier session (untracked files, no commits for `integrations/`). Evidence commands are in `tests-core.md`.

| area | before | after | evidence |
|---|---|---|---|
Scope: `src/domain/**` plus the cross-layer rows (architecture test, Cargo, open items) that also apply to application.

| `domain/commands.rs` | `Agent`, `DryRun` only; spec 3.1 requires `CommandKind` | added `CommandKind {Discover, ConfigureCodex, ConfigureClaude, Verify}` with `name()` (CLI/log name), `agent()`, `writes_configuration()` | 5 unit tests |
| domain unit tests | none | `checks` (byte-exact, UTF-8 bytes `68 c3 a9 6c 6c 6f`, CRLF, contains, missing exit code), `environment` (absolute, case-insensitive name, rejects relative / pwsh / cmd / zsh / `bash`), `execution::{input,status}` | 23 tests pass in harness |
| `tests/architecture.rs` | missing | scans every non-comment line per layer: domain = std only; application = domain + std + thiserror; infrastructure must not use entrypoints; serde/serde_json/toml_edit banned from domain and application (inline paths too); no grouped `crate::{..}`; no `std::fs/process/net/env::var` in domain/application; no `utils/helpers/common/misc` modules | 4 tests pass; mutation (cfg'd-out `use toml_edit` in domain) makes it fail |
| `Cargo.toml` (root, crate), `Cargo.lock` | present | unchanged; `cargo tree --locked` shows only the 4 allowed crates and their transitive set (21 lock entries) | tests-core.md |


## Open items for the orchestrator (cross-component)

1. crate-infra: `src/entrypoints.rs` / `src/entrypoints/cli.rs` missing; `main.rs` cannot compile. Blocks all repo cargo commands.
2. crate-infra: `platform/windows/filesystem.rs` `JsonlLogSink` should write the new `component` field; entrypoints should build records with `LogRecord::new(...)`.
3. crate-infra: entrypoints should use `CommandKind::name()` for log `command` values; otherwise `CommandKind` is dead code in the binary and clippy `-D warnings` fails.
4. `serde` is declared but unused (`cargo::unused_dependencies` warning). Kept because the spec lists it as allowed and infra may derive `Serialize` for JSON output; if infra does not use it, crate-core should drop it from the crate `Cargo.toml` and refresh `Cargo.lock` (removes `serde`, `serde_derive`).
5. Optional: a `src/lib.rs` (not in any owner's paths) would let core layers be tested independently of the binary; decision for the orchestrator.
