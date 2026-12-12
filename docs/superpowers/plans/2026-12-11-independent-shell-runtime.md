# Independent Oxide Shell Runtime Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ship an independent native Windows Bash distribution powered solely by upstream Brush.

**Architecture:** Oxide exposes Bash entry points backed by pinned upstream Brush, with Windows shell behavior and tracing at the runtime boundary. The existing Rust installer owns verification and activation, and its PowerShell entry point delegates to that installer. Stock Claude Code and Codex are optional clients.

**Tech stack:** Rust, Cargo, upstream Brush, Windows, and PowerShell.

**Spec:** [Independent Oxide shell runtime](../specs/2026-12-11-independent-shell-runtime-design.md)

## Global Constraints

- Source and pin the interpreter directly from upstream Brush.
- Use Sill as behavioral prior art and as an external benchmark comparator.
- Oxide must install and run with neither agent present.
- Remove references to retired companion projects from maintained product surfaces, including source, config, fixtures, documentation, package metadata, installation output and release materials.
- Integrate pinned RTK directly at Brush external-command dispatch; do not install RTK agent hooks.
- Preserve user settings, independently installed tools, and historical logs. Validate an isolated release before activating it.
- Use the newest stable Rust and published upstream Brush available for the candidate. Refresh stable with `rustup toolchain install stable` and use `cargo +stable` to select it explicitly. The workspace declares Rust 1.100 and locks Brush 0.5.0. On this checkout, `rustup run stable rustc --version` reported 1.100.1 while the default `rustc` reported 1.100.0. Record the exact compiler version and locked dependency graph for each validated release.

## Review Focus

- A Windows path contains spaces and Unicode, and a native program receives a literal slash-prefixed argument. The runtime preserves the intended arguments. Task 1.
- An installed stock agent does not support selecting Oxide. Configuration bytes and backup directory remain untouched. Task 2.
- Two invocations append concurrently to the same trace file. Both records remain complete and individually parseable. Task 1.
- An upgrade is interrupted after staging. Restart reconciles the staged state and leaves the previously verified shell usable until activation. Task 3.
- An unrelated hook and an independently installed tool share a configuration file or directory with old Oxide assets. Migration leaves them intact. Task 3.

## Parallel work and ownership

| Wave | Tracks | Merge rule |
|---|---|---|
| 1 | Tasks 1, 2 and 3 run in parallel with separate file ownership. | Task 1 owns the runtime and its Brush dependency. Task 2 owns shell integration. Task 3 owns the installer and retired dependency manifests. Use fixtures for shared contracts. |
| 2 | Task 4 integrates the workspace. Task 5 prepares release documentation and the Windows acceptance procedure in parallel. | One integrator edits root Cargo files and regenerates the lockfile. The release documentation worker owns only its listed files. |
| 3 | Task 6 runs acceptance against one immutable integrated revision. | A candidate may enter release review only after acceptance. Production activation requires explicit authorization. |

Implement in the existing `main` checkout, as requested. Keep worker edits within their assigned files. Workers report changed files, verification output, and unresolved findings. Candidate acceptance uses an immutable revision once the changes are committed with authorization.

## RTK integration amendment — 2026-12-12

The later explicit RTK request supersedes the retirement bullet from the original draft. The installer track owns the pinned RTK manifest, lifecycle commands, `OXIDE_RTK_PATH` ownership, and license files. The runtime track owns the pinned Brush core patch, safe standalone-command routing, raw fallbacks, and command-free timing records. The release-documentation track owns the RTK user guide and native Windows acceptance cases.

- [ ] Derive the runtime allowlist from the pinned RTK command rules and test a supported command, unsupported command, RTK spawn failure, nonzero RTK result, `rtk bypass`, and `OXIDE_RTK=0`.
- [ ] Prove pipeline, file redirection, here-document, process substitution, command substitution and interactive TTY contexts use the original executable unchanged and exactly once.
- [ ] Install and verify the pinned RTK ZIP and executable hashes, `--version`, and retained Apache/BUSL notices; test update, rollback, status, override isolation and uninstall environment restoration.
- [ ] Confirm `rtk gain` reports savings and Oxide trace records elapsed RTK/raw dispatch durations without command, environment, stdin or output data.
- [ ] Run the complete native Windows workspace and lifecycle verification, then record remaining platform acceptance gaps.

### Task 1. Brush runtime and trace

**Ownership:** `runtime/`. Task 4 owns workspace registration and the root lockfile.

**Current implementation:** `bash.exe` and `sh.exe` run the sibling `oxide-brush-engine.exe`. The engine invokes the upstream Brush entry point. The launchers pass argv, inherit stdin, stdout, stderr, cwd and environment, and return the child exit status. Both launchers currently share the same entry point. `OXIDE_TRACE_PATH` enables JSONL start and exit events. Current start events include argument contents. The target trace format calls for a versioned schema with a default that excludes argument and environment contents.

- [x] Add the Windows Bash and sh launchers and their upstream engine. Lock the published Brush package via Cargo.
- [ ] Verify `sh.exe` runs a POSIX script invoked by Make. Establish whether Brush needs an explicit shell mode for this entry point.
- [ ] Add cases for the three option forms, login snapshot PATH, streams and redirects, cwd and env, UTF-8 and CRLF, literal slash arguments, Unicode and spaced paths, native executable and batch launch, and timeout cleanup. Assert native helper argv against the fixture's exact input and check its timed-out child PID exits.
- [x] Add opt-in start and exit tracing and flat trace verification.
- [ ] Record dependency notices and the exact compiler used for Windows release validation. Document missing upstream capabilities with reproducible cases before adding workarounds.
- [ ] Finish the trace schema and default field policy. Run two shell processes against the same trace file and assert complete records for both invocations. Cover tracing enabled and disabled.
- [ ] Add and run the remaining process contract tests in `runtime/tests/windows_contract.rs` on native Windows.

### Task 2. Optional agent configuration and verification

**Owns:** `integrations/shell/src`, `integrations/shell/tests`, and `integrations/shell/Cargo.toml`.

**Consumes:** Explicit `--shell <path>` and Task 1's executable contract. Use the existing `ShellRunner::run(&self, shell: &ShellPath, request: &ExecutionRequest) -> Result<ExecutionOutput, ExecutionError>` port.

**Produces:** `oxide-shell verify --shell <path> --log-dir <dir>` without agent discovery. `oxide-shell configure claude|codex --shell <path>` retains supported config merge behavior. Configuration reports `configured`, `unchanged`, `agent-absent`, or `unsupported` in a JSON `status` field. Optional skips are successful results with `applied: false`. Genuine probe or write errors return an error.

- [ ] Update `integrations/shell/tests/infrastructure/agents/codex/configuration/toml_merge.rs` and the CLI tests to assert an absent agent and a stock agent without supported shell selection leave existing settings byte-identical and create no backup.
- [x] Replace the Sill-specific discovery and compatibility suite with Brush probes and an explicit runtime path for `oxide-shell verify`.
- [x] Add the `brush` integration test target, which requires `OXIDE_BRUSH_BASH` when its ignored tests are run explicitly.
- [ ] Gate configuration writes on confirmed agent support. Cover `agent-absent` and `unsupported` outcomes and verify existing files and backups remain intact.
- [ ] Run `cargo +stable test --locked -p oxide-shell`. With `OXIDE_BRUSH_BASH` set to the resolved path of the staged launcher, run `cargo +stable test --locked -p oxide-shell --test brush -- --ignored`.

### Task 3. Rust installer, migration and dependency removal

**Ownership:** `cli/` and removal of the retired dependency manifests. Task 4 owns retirement of the workspace integration crate.

**Consumes:** Task 1's Bash and sh artifacts and Task 2's explicit verifier and configuration statuses. For pre-integration tests use a staged fixture and process fake.

**Produces:** Existing `oxide install`, `oxide status`, and `oxide uninstall` use a versioned runtime payload and a persisted installation record. A verified payload contains `bin/bash.exe`, `bin/sh.exe`, its required independently pinned tools, and notices. The active shell path is derived from the recorded payload. Resolve paths against the chosen installation root and pass absolute paths only at the external configuration boundary.

- [ ] In `cli/tests/lifecycle.rs` assert fresh install and status succeed with no agents, unsupported agents leave configuration intact, and uninstall preserves unrelated hooks, user edits, independent tools and historical logs.
- [ ] Add fault injection for verification failure, interruption after staging, and partial activation. Assert the prior active path still runs on failure or is restored during reconciliation. Assert repeated install and uninstall converge and competing operations cannot corrupt the install record.
- [x] Remove the Sill download, build, and overlay steps, the Codex repository manifest, and bundled RTK provisioning. Build the Brush payload through Cargo.
- [ ] Verify the new payload before activation. Keep the previous verified payload until activation succeeds. Journal owned changes before writing and restore them on failure.
- [ ] Limit legacy migration to assets attributable to Oxide and scope agent writes to supported shell selection and runtime tracing.
- [ ] Run `cargo +stable test --locked -p oxide` and record install, status, migration, rollback, and uninstall results.

### Task 4. Workspace and PowerShell integration

**Owns:** `Cargo.toml`, `Cargo.lock`, deletion of `integrations/rtk`, `bootstrap/windows/installation/Install-Oxide.ps1`, `bootstrap/windows/configuration/Set-OxideAgentConfiguration.ps1`, and `bootstrap/windows/tests/lifecycle.ps1` (new).

**Consumes:** Tasks 1–3. **Produces:** One locked workspace and one lifecycle path accessible from both Rust and PowerShell.

- [ ] Write a temp-root PowerShell acceptance test that asserts the same exit status and installation outcome through the wrapper and the Rust CLI, including dry-run without mutation and failure propagation.
- [x] Register the runtime, remove the RTK workspace member and its subtree, and update the workspace Rust requirement and lockfile.
- [x] Route PowerShell shell configuration to `oxide-shell` and remove the dependency manifest reader from that wrapper.
- [ ] Run `cargo +stable fmt --all --check`, `cargo +stable clippy --locked --workspace --all-targets -- -D warnings`, `cargo +stable test --locked --workspace`, and `pwsh -NoProfile -File bootstrap/windows/tests/lifecycle.ps1`. Record each exit status.

### Task 5. Documentation, package audit and Windows measurement procedure

**Owns:** `README.md`, `index.md`, and `docs/verification/windows-shell.md` (new). Coordinate cleanup of mentions in implementation files through the owning track.

- [ ] Document the Brush source, native shell contract, payload layout, optional stock agents, migration and rollback, and how upstream and artifact pins are validated. Remove obsolete names and instructions from maintained product documentation.
- [ ] Define the release audit over tracked product source, fixture, configuration, help, dependency metadata and extracted artifacts. Assert retired names and active Sill or agent repository references have zero matches in shipped surfaces. Keep spec and plan history separate from release content.
- [ ] Document a Windows comparison using the same host, compiler, flags, source, build parallelism and pre-fetched dependencies. Pin Oxide/Brush and the external comparator versions. Record outputs and failures, startup separately, and clean and incremental workload times with run count, median and spread. Keep Sill and Git Bash in the isolated comparison environment.

### Task 6. Windows release acceptance

**Owns:** Candidate validation and its evidence record. Coordinate fixes with the file owners. **Consumes:** Tasks 4 and 5 at the identical candidate revision.

- [ ] Build with `cargo +stable build --release --locked --workspace` and check the distribution checksums, dependency provenance and licenses. Run Task 5's product audit on the extracted candidate.
- [ ] On clean native Windows, run install, status, the runtime suite, and uninstall without Sill, Codex or Claude Code. Collect results and prove the executable actually resolves to Oxide.
- [ ] Run live sandboxed shell calls with independently installed stock agents. Record their versions, executable selection, and trace output. Record unsupported host configuration explicitly.
- [ ] Run migration and interruption checks with an isolated legacy fixture. Confirm rollback and cleanup keep user settings, tools and logs intact.
- [ ] Run the documented benchmark and attach results with the candidate revision. Review the exact revision and checksums before requesting release or activation authorization.
