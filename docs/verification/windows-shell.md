# Windows shell release verification

This procedure validates an Oxide candidate on native Windows and compares shell-mediated Windows workloads. It does not treat another shell's benchmark as evidence that Oxide passed Bash compatibility tests.

## Candidate record

Record the immutable Git revision, Windows edition/build, architecture, CPU, RAM, PowerShell version, rustup version, stable Rust compiler version, Cargo lockfile hash, and the exact Brush crate version. Refresh/select stable before the build:

```powershell
rustup toolchain install stable
rustup run stable rustc --version
cargo +stable tree --locked -i brush-shell
Get-FileHash Cargo.lock -Algorithm SHA256
```

The reviewed source currently pins `brush-shell` 0.5.0 in `Cargo.lock`. Confirm that `cargo info brush-shell` and the [upstream release page](https://brush.sh/releases/) still identify that as the candidate version. Do not update the lockfile without running the compatibility suite. Record the actual compiler version instead of recording only the moving `stable` channel name.

Values recorded on 2026-12-12 for the uncommitted working tree (`rustup run stable rustc --version` reports `rustc 1.100.1 (20ddd0171 2026-11-25)`; the host default `rustc` is 1.100.0; `cargo search brush-shell` reports 0.5.0 as the newest published crate; `Cargo.lock` SHA-256 `a4b15498f197ed5261ed33f46aece9c1c0c62159baa5bd15fb56f2a986271f8e`) are listed with their sources in [release.md](release.md#1-toolchain-and-dependency-evidence). Those values are not candidate evidence until they are re-recorded against a committed revision.

The `brush` integration test target runs only with `OXIDE_BRUSH_BASH` set. Brush's published release artifacts are not evidence for the candidate unless their checksums are recorded alongside the candidate's lockfile hash.

Build and validate in a clean checkout with no global Git Bash, Sill, or agent installation on `PATH`:

```powershell
cargo +stable fmt --all -- --check
cargo +stable clippy --locked --workspace --all-targets -- -D warnings
cargo +stable test --locked --workspace
cargo +stable build --release --locked --workspace
$env:OXIDE_BRUSH_BASH = (Resolve-Path 'target/release/bash.exe').Path
cargo +stable test --locked -p oxide-shell --test brush -- --ignored
```

Run install, status, update, interruption recovery, rollback and uninstall with unique temporary `--home` and `--local-app-data` directories. Assert no writes occur under the actual profile. Test twice-install and twice-uninstall convergence, plus failure injection at staging, verification, record-write and activation boundaries. Confirm an old active payload remains runnable until the new candidate has passed the Brush verification contract. Keep the full installation record and log directory as test evidence.

For agent coverage, use independently installed stock agents in a disposable Windows profile. Record executable path, exact version, whether shell selection is supported, the resulting `status` and `applied` fields, configuration hashes before and after, backup list, and a trace from an actual shell call. Repeat with both agents absent and with a probe that explicitly reports unsupported. Do not infer agent support from a config merge or from the executable merely existing.

## Bash/runtime contract

Status: not complete. The runtime tests in `runtime/tests/windows_contract.rs` do not yet cover every case below (Plan Task 1). A passing run is required before candidate review.

Run the black-box contract suite against the staged `bash.exe` and `sh.exe`. Include `-c`, `-lc`, and `-c -l`; startup environment/PATH; stdin/stdout/stderr and redirection; pipes; exit status; current directory; UTF-8 and CRLF; literal slash-prefixed native arguments; Unicode and spaced paths; native `.exe` and `.bat` launch; timeout and descendant cleanup; and a Make recipe through `sh.exe`. Compare native helper argv byte-for-byte with the fixture. Test simultaneous writers against one trace path, parse every JSONL record independently, and verify tracing off writes nothing.

The test record must include each case's command, expected bytes/status, actual bytes/status, and pass/fail result. Do not count a wrapper's exit code as evidence that a timed-out descendant exited; check the child PID explicitly.

## Release audit

Audit the shipped product paths and the extracted candidate, while excluding the historical spec, plan and research pages that explain why the migration occurred. The source-tree result of 2026-12-12 (migration-only files and historical run logs with reviewed hits, open items listed there) is in [release.md, section 2](release.md#2-product-audit-for-retired-names). Search tracked Rust, PowerShell, fixtures, manifests, help output and package metadata for retired project identifiers (including spelling/case variants), Sill fork/source/clone/download/build instructions, and agent repository or fork pins. Sill references may remain only in explicitly historical research and isolated comparison materials. A match in a product path is a release failure until reviewed and removed.

The audit is `docs/verification/Test-RetiredNames.ps1`, run from the repository root. It scans the product roots and fails on any hit that has no reviewed entry in `docs/verification/retired-names.allowlist.json` (path, pattern, count, reason and owner). It also fails on a stale entry, so the reviewed list stays current:

```powershell
pwsh -NoProfile -File docs/verification/Test-RetiredNames.ps1
pwsh -NoProfile -File docs/verification/tests/Test-RetiredNames.ps1
```

Audit the extracted candidate package the same way. Stage it into a new, empty folder, which writes `SHA256SUMS.txt` for every staged file, and then audit that folder:

```powershell
pwsh -NoProfile -File docs/verification/Stage-ReleasePackage.ps1 -OutputDirectory C:\oxide-stage\candidate-<revision>
pwsh -NoProfile -File docs/verification/Test-RetiredNames.ps1 -PackageDirectory C:\oxide-stage\candidate-<revision>
```

Staging needs the release build (`cargo +stable build --release --locked --workspace`) and the generated notice bundle. The package lists the executables named in the script and is only as complete as that list; a payload manifest that fixes the list is still pending (Plan Tasks 1 to 4). Treat each false positive as an explicit review entry with path, reason, and owner; never widen a pattern or drop a count to pass.

## Reproducible Windows workload comparison

No public benchmark located for this migration reports the same Windows compiler workload under upstream Brush, Sill and Git Bash. Sill's [published Windows-boundary benchmark](https://github.com/lemonadesaltbagel/sill#on-everyday-coding-work-nothing-is-given-up) includes MSVC and .NET tasks and reports shell/task outcomes, not clean or incremental compilation timings. The comparison below produces local evidence without presenting those published task counts as build-speed results.

Pin one Oxide revision and Brush version, a Sill release/commit used only as the comparator, and a Git for Windows release. Save the binary hashes and source URLs. Use a clean Windows VM snapshot with the same MSVC Build Tools, .NET SDK, Git, antivirus policy, source tree and compiler flags. Download dependencies once before timing; disconnect the network during timed runs. Keep source, build outputs and dependency caches on the same local NTFS volume. Do not compare compilation of each shell's own implementation: Rust, C and Go builds are different workloads and toolchains.

The harness for this procedure is `Measure-ShellBuildComparison.ps1`, documented with its usage and smoke-test results in [release.md, section 3](release.md#3-windows-compilation-comparison). It runs one identical command per shell, records every run, and keeps startup separate. The two fixtures below are not yet checked in, so no timing has been collected.

Use two fixed workloads that exercise a shell launching Windows build tools:

1. A checked-in native C/C++ fixture built by `cl.exe` (same `.sln`/project, source, `/O2` and `/MD` flags).
2. A checked-in .NET fixture built by `dotnet build` (same SDK, project, configuration and `--no-restore`).

For each shell, run the exact same `.cmd`/PowerShell harness and project bytes. The harness records tool versions, command lines, exit codes, stdout/stderr hashes, output hashes and wall-clock duration. Warm each shell once, then collect at least ten clean samples and ten incremental samples per workload. Restore the identical snapshot before each clean sample; apply the same one-line source edit before each incremental sample. Randomize shell order by sample to limit thermal/cache bias. Keep dependency restore outside the measurement. Report median, minimum, maximum, median absolute deviation, sample count and every failed run. Report shell startup separately from project build time, using a no-op command measured at least 30 times. Publish raw CSV and the harness with the result.

If Sill or a toolchain is unavailable, mark that comparison missing. Do not substitute a different workload, report only successful runs, or infer a speed advantage from language choice.

## Dependency notices

Generate the shipped third-party notice bundle from the exact locked dependency graph used for the candidate. Include each package name, locked version, source, declared license expression, and the license/notice text distributed with its source package. Include the Brush MIT notice and retain Oxide's own license separately. Fail packaging if a locked package's license expression or license text cannot be determined. Record the Cargo.lock SHA-256 alongside the generated notices. Never use an unpinned latest dependency during release packaging.

Generate the bundle with `pwsh -NoProfile -File docs/verification/Write-ThirdPartyNotices.ps1 -OutputDirectory docs/verification/notices` and test the generator with `pwsh -NoProfile -File docs/verification/tests/Test-ThirdPartyNotices.ps1`. Copyright holders come only from `docs/verification/notices-holders.json`, and each line there must appear verbatim in the locked registry source, or the generator fails. Placeholder holder lines are never invented; packages without a holder in their registry source stay marked as unresolved in the bundle.
