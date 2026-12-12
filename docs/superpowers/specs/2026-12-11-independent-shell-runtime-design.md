# Independent Oxide shell runtime

Upstream Brush is Oxide's sole shell engine. The implementation on `main` establishes the direct Cargo build. Release acceptance is tracked in the [implementation plan](../plans/2026-12-11-independent-shell-runtime.md).

## Goal and scope

Oxide is a native Windows Bash distribution. Its product surface consists of the Bash-compatible shell and the utilities and lifecycle commands needed to run, install, verify and uninstall it. Claude Code and Codex are compatibility targets for the shell. Shell configuration and invocation tracing are limited to that purpose. Keep agent orchestration, provider management and unrelated hooks out of the product.

Source and pin the interpreter directly from upstream Brush. Brush owns parsing, expansion, evaluation, builtins and shell state. Oxide owns Windows distribution, shell entry points and integration. Use Sill as behavioral prior art and as an external benchmark comparator.

Treat Codex like Claude Code. Users install and update each agent independently. Oxide may discover the installed executable and configure the shell through supported host settings. Remove the Codex upstream and fork pins, patch and rebase policy, manifest parsing, installer and bootstrap references, and any checkout or build expectations. Oxide must install and run with neither agent present. Report unsupported shell selection when the installed stock agent cannot launch Oxide. Record tested agent versions as compatibility evidence.

Remove references to retired companion projects from maintained product surfaces, including source, config, fixtures, documentation, package metadata, installation output and release materials. Audit spelling and identifier variants.

## RTK integration amendment — 2026-12-12

The later explicit Oxide RTK integration request supersedes the earlier decision in this draft to retire RTK. Install the native Windows RTK release from an immutable version and SHA-256 pin, and route eligible standalone external commands through it from Brush's external-command dispatcher. Do not install Claude Code or Codex RTK hooks; keep shell dispatch agent-agnostic.

Correctness takes priority over output reduction. Preserve Brush's resolved executable, arguments, environment, working directory, standard streams, process group and exit status. Use raw execution for builtins, functions, unknown command roots, interactive terminal descriptors, pipelines, redirections, here-documents, process substitutions, command substitutions, explicit RTK bypass commands, and any context whose output is consumed by shell code. If RTK is missing or cannot start, run the resolved executable directly; never retry after RTK has started it. Provide a shell opt-out for raw execution.

Keep RTK's own output-savings history and record command-free Oxide dispatch timings. Retain RTK's license files beside the installed executable. Updates select only a release recorded in the pin manifest and activate it after archive, executable hash and version verification. Uninstall only Oxide-managed RTK files and restore `OXIDE_RTK_PATH` only while it still points into Oxide's RTK directory.

The first implementation patches pinned Brush core source because its external dispatcher is private and the published shell API exposes no command-proxy hook. Keep the upstream Brush version, source revision, checksum and local patch record together. The [Windows verification procedure](../../verification/windows-shell.md#rtk-external-command-dispatch) defines the required dispatch, lifecycle and metrics evidence.

## Current system

The Oxide installer builds the locked workspace and installs the Bash and sh launchers beside `oxide-brush-engine.exe`. The engine calls the published `brush-shell` entry point, with Brush's bundled coreutils feature enabled. The launchers pass the arguments to the engine, inherit standard streams, and record start and exit events when tracing is enabled. The separate `oxide-shell` helper probes the installed shell and handles agent configuration. [Runtime manifest](../../../runtime/Cargo.toml) · [Launcher](../../../runtime/src/lib.rs) · [Lockfile](../../../Cargo.lock) · [Installer](../../../cli/src/application/steps/oxide.rs) · [Shell integration](../../../integrations/shell/src)

```text
Sill distribution                 Oxide distribution
-----------------                 ------------------
Vendored Brush + Windows patches  Published upstream Brush + locked Cargo graph
                |                                  |
                v                                  v
Build bash.exe, copy it as sh.exe Build engine and two Oxide entry points
                |                                  |
                v                                  v
Package the shell with utilities  Install engine, launchers and shell helper
                                                   |
                                                   v
                                  Run Bash directly or via a supported agent
```

## Historical reference

The previous Oxide installer downloaded the pinned Sill release zip for its Windows utilities, built the Oxide fork of Sill, and overlaid the extracted `bash.exe` and `sh.exe` with the fork build. The old `<local-app-data>/Oxide/src/sill` directory was the external fork checkout. The current `runtime/src/` contains Oxide's launchers, tracing and Brush entry point.

Sill v0.6.4 at `1a55a15` builds a Bash-compatible executable from a vendored Rust Brush fork with experimental bundled coreutils, then copies it as `sh.exe`. Sill and its Brush changes adapt process launching, paths, encoding, consoles and environment for native Windows. The shell uses windows-sys. MCP uses rmcp, Tokio, serde, serde_json and schemars. The package builds patched busybox-w32 FRP-6075 applets and native GNU grep 3.12, sed 4.10, diffutils 3.12 and make 4.4.1. The fetch script pins ripgrep 15.2.0 and jq 1.8.2. The Oxide fork at `51a62f7` added tracing and POSIX path and login environment behavior. [Historical Sill source](https://github.com/lemonadesaltbagel/sill/tree/1a55a15d83027b9bd5dd9aafacf22f9c07696f0e)

Sill's documented motivations are quoting, path conversion, encoding, console windows, background processes and missing tools. Brush supplied an existing interpreter that Sill could modify at the execution boundary. The fit is inferred from the implementation. The author's engine comparison remains unverified.

## Approaches

| Engine | Benefits | Costs and deciding evidence |
|---|---|---|
| Upstream Brush | MIT Rust interpreter, Windows source build, same language as Oxide. | Test Windows features, shell compatibility, extension points, patch and toolchain burden. [Brush install guide](https://brush.sh/getting-started/install/) |
| GNU Bash via MSYS2 or Git for Windows | GNU Bash semantics and maintained packages. Provides a reference implementation for syntax. | POSIX runtime, native argument and environment conversion, distribution and per-component GPL review. [Bash package](https://packages.msys2.org/packages/bash) · [MSYS2 porting](https://www.msys2.org/wiki/Porting/) · [Git for Windows](https://github.com/git-for-windows/build-extra) |
| mvdan/sh | BSD-3-Clause Go library with non-interactive Bash mode and process and file hooks. | Go build alongside Rust, launcher CLI and compatibility burden. Upstream describes gosh as a prototype. [Project](https://github.com/mvdan/sh) · [Interpreter API](https://pkg.go.dev/mvdan.cc/sh/v3/interp) |

Cygwin adds a POSIX DLL and distribution. WSL adds a Linux environment and filesystem boundary. BusyBox ash targets POSIX-style scripts and would need Bash compatibility work. PowerShell changes the command language. Owning an entire new interpreter would add parsing, expansion, shell state and ongoing Bash conformance to Oxide. [Cygwin](https://cygwin.com/) · [WSL filesystems](https://learn.microsoft.com/en-us/windows/wsl/filesystems) · [BusyBox for Windows](https://github.com/rmyorston/busybox-w32)

Oxide uses upstream Brush for its Rust engine and native Windows support. The workspace lockfile pins `brush-shell` 0.5.0. Use Git Bash as an external GNU Bash reference. Compare performance with the Windows procedure below. [Brush v0.5.0 release](https://github.com/reubeno/brush/releases/tag/brush-shell-v0.5.0)

## Published benchmark evidence

Sill's Windows-boundary benchmark includes MSVC and .NET builds among its 17 tasks. The publisher reports that deterministic reference scripts passed 17 of 17 under Sill and 12 of 17 under Git Bash. Its agent runs report aggregate task and failure counts. Upstream Brush and per-build compilation timings are absent from the published comparison. [Sill benchmark results](https://github.com/lemonadesaltbagel/sill#on-everyday-coding-work-nothing-is-given-up) · [Public test repository](https://github.com/lemonadesaltbagel/sill-bash-tests)

A separate Debian ARM64 comparison reports shell startup of 1.6 ms for Brush 0.5.0 and 0.4–0.6 ms for GNU Bash 5.2.37, and a 200,000-iteration script at 1.20 s versus 0.70 s. These measurements cover Linux shell runtime. No published comparison was located that times the same Windows compilation workload under upstream Brush, Sill, and Git Bash, or compares clean source builds of the shell executables themselves. [Published Debian measurements](https://free-linux.com/articles/brush-0-5-bash-in-rust-tested)

## Acceptance and decision

1. Pin exact source revisions, toolchain and tool artifacts. Record checksums, license notices and distribution requirements. Build and install in a clean native Windows environment without Sill. Audit the Rust installer, PowerShell bootstrap and final distribution for active Sill dependencies.
2. Reuse Oxide's execution port and agent configuration services. Put Windows launch, path and environment behavior at the engine boundary. Own tracing and concurrent appends in Oxide, preserve access to historical logs, and pin utilities from their original suppliers.
3. Apply a black-box suite to the Brush-based Oxide executable and use reference shells where applicable. Cover -c, -lc, -c -l, login snapshot behavior, env and cwd, exit status, UTF-8 and CRLF stdin, pipes and redirects, paths with spaces, literal slash arguments, .exe and .bat launches, background-process cleanup, and Make recipes through sh.exe.
4. Verify Oxide installs and runs with neither agent present. For independently installed stock Claude Code and Codex builds, verify supported shell selection and trace output through the usual sandboxed path. Record the tested versions and any unsupported shell selection explicitly. Test that unsupported configuration leaves the user's settings intact.
5. Verify fresh install, migration, interruption, retry, rollback and uninstall in isolated roots. Include a Sill-backed Oxide installation. Verify the replacement before switching the active path. Preserve user configuration and logs and retire legacy registrations safely.
6. Compare the passed and failed contracts, maintenance and patch burden, package size and launch latency. For build workload timings, use the same pinned Windows host, compiler, flags, source, build parallelism, and pre-fetched dependencies for each shell. Measure clean and incremental builds separately, validate the build outputs, and report elapsed time and failures with the run count and spread. Record shell startup and shell executable compilation separately from project build time.
7. Verify the release package, dependency graph, CLI help and maintained docs against the Bash-only product scope. Search current source, fixtures, config, packaging and docs for the retired names and variants. Verify that install, status and uninstall do not provision unrelated agent tools and have no agent repository or fork dependency.
