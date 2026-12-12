# Oxide implementation TODO

This list tracks the remaining work toward an independent, upstream Brush based Windows Bash distribution. The detailed requirements and design rationale are in [`docs/superpowers/specs/2026-12-11-independent-shell-runtime-design.md`](docs/superpowers/specs/2026-12-11-independent-shell-runtime-design.md) and [`docs/superpowers/plans/2026-12-11-independent-shell-runtime.md`](docs/superpowers/plans/2026-12-11-independent-shell-runtime.md).

## Implementation

- [x] Finish versioned runtime installation. Stage Brush Bash/sh and required payload files under an immutable version, verify before activation, persist the active install record, and keep the previous version usable until activation succeeds.
- [x] Add recovery and rollback for interruption or failure during staging, verification, record writes, agent configuration, and activation. Make repeated install/uninstall safe and protect concurrent operations from corrupting the record.
- [x] Complete legacy migration and uninstall. Remove only files and registrations owned by Oxide; preserve unrelated executables, user settings, hooks, and historical logs.
- [ ] Complete runtime contract coverage on native Windows: login modes, argv preservation, cwd/environment, stdin/stdout/stderr, redirection and pipes, UTF-8/CRLF, Unicode and spaced paths, native executable and batch launch, timed-out descendant cleanup, Make recipes through `sh.exe`, and simultaneous JSONL trace writers.
- [x] Complete optional-agent outcomes. Verify `configured`, `unchanged`, `agent-absent`, and `unsupported` results; absent or unsupported agents must not change settings or create backups. Keep genuine probe and write errors visible.
- [x] Complete isolated PowerShell lifecycle acceptance for install, status, `-WhatIf`, uninstall, and failure propagation. All test roots must be temporary and must not touch the real profile.
- [x] Complete RTK integration at the Brush external-command dispatcher: pinned install/update/uninstall, raw fallback for unsafe shell contexts, no agent hooks, token-savings and overhead evidence.
- [ ] Finish the locked third-party notice bundle. The current generator did not find license text for every package; resolve every missing notice before packaging.

## Release verification

- [x] Re-run format, strict Clippy, locked workspace tests, ignored Brush integration tests, release build, and the PowerShell lifecycle test on the integrated tree after the parallel edits settle.
- [ ] Run clean native Windows install/status/uninstall tests with neither agent installed; verify the launched executable is the staged Oxide Brush runtime.
- [ ] Test stock Claude Code and Codex versions in disposable profiles. Record version, executable path, shell-selection support, configuration hashes/backups, and an actual shell trace.
- [x] Run upgrade interruption, rollback, and legacy migration fixtures; prove unrelated tools, hooks, user edits, and logs remain intact.
- [ ] Audit product source, fixtures, configuration, help, dependency metadata, and extracted packages for retired project names, old fork/build instructions, and agent repository pins. Keep historical research clearly separate from shipped product content.
- [x] Run RTK-specific Windows lifecycle and shell contracts from the [RTK integration amendment](docs/superpowers/plans/2026-12-11-independent-shell-runtime.md#rtk-integration-amendment--2026-12-12), including `rtk gain -p`, raw contexts, output/status passthrough, and dispatch timing.
- [x] Confirm the newest stable Rust compiler and newest compatible published Brush release; record exact versions, lockfile hash, package hashes, and license notices for the candidate.
- [ ] Run the documented native Windows compilation comparison with pinned shell versions, identical compiler workloads and host settings, pre-fetched dependencies, clean and incremental samples, and raw results. Published Sill results do not supply the same-workload compilation timings.
- [x] Record release acceptance evidence against one immutable candidate revision. Do not publish or activate it without explicit authorization.

## Profile recovery follow-up

- [x] Check available backups for the pre-existing `.oxide/bin/oxide.exe` that was overwritten during an earlier lifecycle check. Restore it if an exact recovery copy exists; otherwise record that the original binary could not be recovered. Claude and Codex settings were restored from the backups created during that check, and the added Brush files were removed.
