# application test evidence (Phase 01, spec section 3)

Scope: `integrations/shell/src/application/**`, with the whole-crate runs and architecture test also covering domain.
Toolchain: `cargo 1.100.0 (3acc79c0c 2026-11-05)`. Host: Windows 11, `core.longpaths=true`.
Date: 2026-12-04.


## Summary

| check | where | result |
|---|---|---|
| `cargo fmt --check` | repo | FAIL (blocked): rustfmt cannot resolve `mod entrypoints` (crate-infra file missing). No diff reported for core files |
| `rustfmt --check --edition 2024` on core files | repo | PASS |
| `cargo clippy --locked --all-targets -- -D warnings` | repo | FAIL (blocked): `E0583 file not found for module entrypoints` in `main.rs` (crate-infra) |
| `cargo clippy --all-targets -- -D warnings` on core layers | temp harness | PASS |
| `cargo test --locked` | repo | FAIL (blocked): same `E0583` |
| `cargo test` on core layers (45 unit + 4 architecture) | temp harness | PASS |
| architecture test detects a real violation (mutation) | temp harness | PASS (test failed as intended, then file restored) |
| `cargo tree --locked -e normal` (dependency set) | repo | PASS: only serde, serde_json, thiserror, toml_edit + transitive |

## Blocker (cross-component)

`integrations/shell/src/main.rs` declares `mod entrypoints;` but `src/entrypoints.rs` / `src/entrypoints/cli.rs` do not exist yet (owned by crate-infra). The binary crate cannot compile, so none of the three required repo commands can complete. Core layers were therefore validated in a temporary harness crate (below), which compiles the real repo files, not copies of them.

## Repo commands (exact, trimmed output)

```
$ cargo fmt --check
Error writing files: failed to resolve mod `entrypoints`: \\?\<oxide-repo>\integrations\shell\src\entrypoints.rs does not exist
exit=1
```

```
$ rustfmt --check --edition 2024 integrations/shell/src/domain.rs integrations/shell/src/application.rs integrations/shell/tests/architecture.rs
exit=0
```

```
$ cargo clippy --locked --all-targets -- -D warnings
error[E0583]: file not found for module `entrypoints`
 --> integrations\shell\src\main.rs:9:1
error: could not compile `oxide-shell` (bin "oxide-shell") due to 1 previous error
error: could not compile `oxide-shell` (bin "oxide-shell" test) due to 1 previous error
warning: unused dependency `serde`
  --> integrations\shell\Cargo.toml:15:1
exit=101
```

```
$ cargo test --locked
error[E0583]: file not found for module `entrypoints`
 --> integrations\shell\src\main.rs:9:1
error: could not compile `oxide-shell` (bin "oxide-shell") due to 1 previous error
exit=101
```

```
$ cargo tree --locked -e normal
oxide-shell v0.1.0 (<oxide-repo>\integrations\shell)
├── serde v1.0.229 (serde_core, serde_derive -> proc-macro2, quote, syn, unicode-ident)
├── serde_json v1.0.154 (itoa, memchr, serde_core, zmij)
├── thiserror v2.0.21 (thiserror-impl)
└── toml_edit v0.22.27 (indexmap -> equivalent, hashbrown; toml_datetime, toml_write, winnow)
$ grep -c '^name' Cargo.lock
21
```
(tree condensed; full output shows exactly these 21 packages. `--locked` succeeded, so `Cargo.lock` matches the manifests.)

## Temporary harness (core layers only)

Location: `<temp>/core-harness` (a job temp directory; personal path replaced with a placeholder) (outside the repo, not committed).
Layout: `src/domain`, `src/application`, `src/infrastructure` are NTFS junctions to the repo directories; `src/domain.rs` and `src/application.rs` are byte copies of the repo files (verified with `diff`); `src/lib.rs` = `pub mod application; pub mod domain;`; `[[test]] architecture` points at the repo's `tests/architecture.rs` through a junction. Lints copied verbatim from `[workspace.lints]`. Dependency: `thiserror = "=2.0.21"` (same version as `Cargo.lock`). Run with `--offline` (no `--locked`: the harness has its own lock).

```
$ CARGO_TARGET_DIR=.../core-harness-target cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.38s
exit=0
```

```
$ CARGO_TARGET_DIR=.../core-harness-target cargo test --offline
     Running unittests src\lib.rs
test result: ok. 45 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
     Running tests_real\architecture.rs
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
   Doc-tests oxide_core_harness
test result: ok. 0 passed; 0 failed
exit=0
```

Unit tests (45): domain `checks` (7), `commands` (5), `environment` (8), `execution::input` (1), `execution::status` (2); application `ports::configuration` (2), `ports::discovery` (2), `services::configuration` (5), `services::installation` (2), `services::verification` (11, including trace start/exit pid matching, concurrent-writer records ignored, unreadable trace, spawn failure, skipped-not-passed when `SILL_TRACE` unset).

Architecture tests (4): `layers_respect_the_dependency_rule`, `domain_and_application_have_unit_tests_without_os_access`, `no_catch_all_modules`, `scanner_detects_violations`.

### Mutation: the architecture test catches a real violation

```
$ printf '#[cfg(any())]\nuse toml_edit::DocumentMut;\n' >> src/domain.rs   # harness copy only
$ cargo test --offline --test architecture
test layers_respect_the_dependency_rule ... FAILED
...\core-harness\src\domain.rs: line 11: references toml_edit
...\core-harness\src\domain.rs: line 11: use of `toml_edit`
test result: FAILED. 3 passed; 1 failed
$ cp <tmp>/domain.bak src/domain.rs && diff src/domain.rs integrations/shell/src/domain.rs && echo restored
restored
```

## Not run

- Repo `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked` to success: not run to completion, blocked by missing `entrypoints` (crate-infra). Must be re-run once crate-infra lands.
- Dead-code check in the binary context: the harness exposes modules as `pub`, so items unused by the future `entrypoints` (for example `CommandKind`, `LogRecord::new`) are not flagged there. Only the repo clippy run can prove this.
- Sill-backed checks: not applicable to core layers (no OS access).
