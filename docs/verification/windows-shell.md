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

## RTK external-command dispatch

RTK is invoked by the Brush external-command dispatcher, using the pinned Oxide-managed executable named by `OXIDE_RTK_PATH`. No Claude Code or Codex hooks are part of this integration. Dispatch only bare commands resolved through `PATH` that RTK recognizes, and only when Brush can establish that output is a standalone result for the caller. Path-qualified commands, builtins, shell functions, `rtk` itself, unknown commands, interactive commands, and commands whose output participates in shell semantics must execute through the original resolved executable.

The correctness gate is raw execution for pipelines, command substitutions, explicit stdin/stdout/stderr redirections, here-documents, and any execution context where RTK would change bytes consumed by another command or script. A missing/stale RTK path or failure to start RTK falls back to the original executable only when the original has not started; once RTK has started the command, never retry it, to avoid duplicate side effects. RTK's own filter failure behavior must return raw output and the original command status. Preserve the shell's argument vector, working directory, environment, stdin, stderr, process-group behavior, and command exit status on every optimized and raw path.

The runtime contract suite must prove both paths on native Windows. For eligible commands, compare RTK's result with the expected filtered bytes, verify status passthrough for success and failure, and check that an explicit raw/bypass request is not optimized. For raw contexts, use commands with observable side effects to prove the original executable runs exactly once and its complete output reaches the pipe, redirection target, or command substitution unchanged. Include unknown commands and an unavailable RTK executable. Run the same contracts with RTK disabled and confirm byte-for-byte parity with Brush's ordinary dispatch.

Savings evidence comes from the pinned RTK binary's `rtk gain` data, which estimates token counts from output bytes; report byte savings separately from estimated tokens. Oxide runtime metrics must record optimized/raw dispatch counts and RTK execution overhead without recording command arguments, environment values, stdin, or output. Metrics write failures must not change shell behavior. Record warm and cold overhead distributions on native Windows and compare them with raw dispatch for the same commands; RTK's upstream latency claim is not a substitute for Oxide measurements.

Native Windows smoke result (2026-12-12): RTK v1.3.0 processed `git diff -- sample.txt` in a disposable Git repository containing a 1,200-line file with 1,000 changed lines. Ten raw and ten optimized invocations through the release `bash.exe` returned status 0. Average stdout was 169,879 bytes raw and 8,493 bytes through RTK, saving 161,386 bytes per invocation (95.0%), or about 40,346 estimated tokens at four bytes per token. Dispatch duration medians were 77 ms raw and 249 ms through RTK; paired overhead median was 178 ms (range 130–263 ms). These are per-invocation process timings on this host, not a cross-machine performance claim. The fixture output and Oxide trace were compared directly. Running `rtk gain -p` from the disposable project reported 10 matching commands and 403.8K estimated tokens saved. The separate global `rtk gain` view includes pre-existing history and is not fixture-only evidence.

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

## Claude Code shell name evidence (2026-12-13)

Question: does Claude Code accept `CLAUDE_CODE_GIT_BASH_PATH` pointing at a launcher not named `bash.exe`, so the shell could ship as `oxide.exe`?

Method: on native Windows, Claude Code run from a temporary directory with `claude -p "Run the shell command: echo hi; type -t grep. Reply with the output only." --allowedTools Bash --output-format stream-json --verbose`. The Oxide `bash.exe` launcher and `oxide-brush-engine.exe` were copied into a temporary directory twice, once as `oxide.exe` and once as `bash.exe`, and `CLAUDE_CODE_GIT_BASH_PATH` was set to each.

| `CLAUDE_CODE_GIT_BASH_PATH` | Tool Claude Code used | Result |
| --- | --- | --- |
| `...\b\oxide.exe` | `PowerShell` | rejected: no Bash tool, the command ran in PowerShell and `type -t` failed |
| `...\b\bash.exe` | `Bash` | accepted: printed `hi` and `builtin` |

Conclusion: Claude Code accepts only a file named `bash.exe` (or `sh.exe`). Oxide keeps the stable `~\.oxide\oxide\bash.exe` and puts its name in the directory. Every message, doctor check, install log line, MCP tool description, status line and guidance text that a user or agent sees calls it the "Oxide shell". `bash.exe` appears only where it is the literal file name.
