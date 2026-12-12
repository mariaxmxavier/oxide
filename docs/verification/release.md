# Oxide release record and audit (2026-12-12)

Status: **not accepted.** No immutable candidate revision exists yet. The working tree has uncommitted changes from parallel tracks, so the values below describe this working tree, not a release. Re-record every value against the committed candidate before release review. Procedure: [windows-shell.md](windows-shell.md).

## 1. Toolchain and dependency evidence

| Item | Recorded value | Command or source |
| --- | --- | --- |
| Git HEAD | `643c01b` on `main`, with uncommitted changes | `git log --oneline -1`, `git status` |
| Workspace Rust requirement | `rust-version = "1.100"` | `Cargo.toml` |
| Newest stable Rust (rustup) | `rustc 1.100.1 (20ddd0171 2026-11-25)` | `rustup check` reports stable up to date at 1.100.1 |
| Cargo for the stable channel | `cargo 1.100.1 (3acc79c0c 2026-11-05)` | `cargo +stable --version` |
| rustup | `1.29.3` | `rustup check` |
| Default toolchain on this host | `1.100.0` (not used by the repository) | `rustup toolchain list`; `rust-toolchain.toml` selects `channel = "stable"` |
| Locked Brush | `brush-shell` `0.5.0`, MIT, `rust-version = 1.95.0` | `Cargo.lock` (package entry at line 484); `cargo +stable info brush-shell` |
| Newest published `brush-shell` | `0.5.0` (highest version reported by the registry search) | `cargo search brush-shell --limit 1` |
| Upstream release tag | `brush-shell-v0.5.0` | [Brush v0.5.0 release](https://github.com/reubeno/brush/releases/tag/brush-shell-v0.5.0) |
| `Cargo.lock` SHA-256 | `a4b15498f197ed5261ed33f46aece9c1c0c62159baa5bd15fb56f2a986271f8e` | `certutil -hashfile Cargo.lock SHA256` (working tree) |

Notes:

- The locked and newest published Brush versions match. Do not update `Cargo.lock` without running the compatibility suite.
- The stable channel reports 1.100.1 while the host default is 1.100.0. Release evidence must record the exact compiler string, as the table does, not the channel name.
- `Cargo.lock` is modified in the working tree, so the hash above is not tied to a commit. Re-run `Get-FileHash Cargo.lock -Algorithm SHA256` on the candidate.
- Package hashes are not recorded yet. The notice generator (`docs/verification/Write-ThirdPartyNotices.ps1`) finds license text for every locked package in the current `Cargo.lock` and fails, writing nothing, if one is missing. The three first-party workspace crates still declare `LicenseRef-Oxide-Proprietary` while their text is the repository `LICENSE`; the owner must reconcile the two (see `TODO.md`, implementation item on notices). The runtime payload ships the notice table as `third-party-notices.md` together with every `licenses/<sha256>.txt` it links to.

## 2. Product audit for retired names

Scope: tracked product roots `cli/`, `runtime/`, `integrations/`, `bootstrap/`, `Cargo.toml`, `Cargo.lock`, `README.md`, `index.md`. Excluded: `docs/superpowers/` (spec and plan history), `docs/verification/` (this audit and the procedure), `TODO.md` (task list), `target/`, and `.worktrees/` (an untracked local worktree of an earlier checkout, not a product path).

Pattern, case-insensitive, with word boundaries for short names: `xavier[-_ ]?cli`, `\brus\b`, `\borca\b`, `sill`, `\brtk\b`, `lemonadesaltbagel`, and `codex` near `fork`, `repository` or `checkout`. The release audit script in `windows-shell.md` uses the same intent with spelling variants.

Result on 2026-12-12:

| Path | Owner | Hit | Disposition |
| --- | --- | --- | --- |
| `cli/src/domain/layout.rs` (line 78) | CLI track (Plan Task 3) | Doc comment for the legacy Sill tree location | Open. Acceptable only if it names the migration target. Reword or allow-list with reason. |
| `cli/src/application/steps/legacy.rs` | CLI track (Plan Task 3) | Legacy file names (`sill-bash.exe`, `oxide-rtk.exe`), legacy Sill directories, and the RTK hook marker used for removal | Open. Migration-only, attributable to Oxide. Keep these as an explicit allow-list entry with reason. |
| `cli/tests/lifecycle.rs` | CLI track (Plan Task 3) | Fixtures for legacy migration (14 lines) | Open. Test fixtures for removal behavior. Allow-list with reason. |
| `runtime/`, `integrations/`, `bootstrap/`, `Cargo.toml`, `Cargo.lock` | Runtime, shell and integration tracks | No hits | Pass |
| Tracked `*/log/*.md` files | Owners of each log | No hits | Pass |
| `README.md`, `index.md` | Release documentation (this track) | No retired names. The README no longer names the previous fork. | Pass after this revision |
| Agent repository or fork pins | All product roots | No hits | Pass |

Product release failure rule: a match in a product path is a failure until it is reviewed and removed or allow-listed with path, reason and owner. Migration code that must name legacy assets is the expected exception, and each such name must be reviewed by the CLI track before release.

## 3. Windows compilation comparison

The procedure, the reproducibility rules and the harness are documented here. The harness is not a measurement. No Sill release has been downloaded or run, and the benchmark remains open by user decision. Git Bash and Sill belong only in the isolated comparison environment described in `windows-shell.md`.

The harness is `Measure-ShellBuildComparison.ps1`. It is intended to be saved verbatim as `docs/verification/Measure-ShellBuildComparison.ps1` by the owner of that path (outside this track). Its behavior, checked with PowerShell 5.1-compatible syntax and a smoke test that used `powershell.exe` as the test shell in a temporary directory:

- Refuses an existing output directory, so raw results are never overwritten.
- Runs each shell as a child process with the same workload command, shuffles shell order per sample with a recorded seed, and times only the shell process.
- Runs `-PrepareScript` untimed before the warm-up and before each sample. Deletes the expected output artifact before each timed run, so a stale file cannot pass.
- Treats a non-zero exit, a timeout, or a missing or empty artifact as a failed run. Failed runs stay in `raw-results.csv` and are counted. Statistics use successful runs only.
- Records stdout and stderr SHA-256 for each run, the artifact SHA-256, shell executable hashes, command hash, seed, OS, CPU and PowerShell version in `run-metadata.json`.
- Measures startup with a no-op command separately from project build time (`Phase = startup`).

Smoke test results (temporary directory, not the real profile): the success path produced three successful samples per shell with artifact hashes; a command that exits 3 produced `ExitCode 3` and `Success False` for every sample; a one-second timeout on a five-second command produced `TimedOut True`; reuse of an existing output directory was rejected.

Limitations of the harness: it cannot restore a VM snapshot, apply a source edit, or stop descendant processes of a timed-out shell. Those steps belong to `-PrepareScript` and to the operator, as documented in `windows-shell.md`. The two fixed workloads (native C/C++ with `cl.exe`, and .NET with `dotnet build --no-restore`) are not checked in, so no workload has been run.

Usage:

```powershell
pwsh -NoProfile -File .\docs\verification\Measure-ShellBuildComparison.ps1 `
  -Shells @{ oxide = (Resolve-Path .\target\release\bash.exe).Path; gitbash = 'C:\Program Files\Git\bin\bash.exe' } `
  -CommandFile C:\bench\cmd\build-cl.txt `
  -OutputArtifact C:\bench\src\out\app.exe `
  -Mode clean `
  -PrepareScript C:\bench\cmd\restore-snapshot.ps1 `
  -Samples 10 -StartupSamples 30 `
  -OutputDirectory C:\bench\results\clean-cl-2026-12-12
```

The script source:

```powershell
#requires -Version 5.1
<#
.SYNOPSIS
Times one identical Windows build command under several shells and writes raw results.

.DESCRIPTION
Each run starts `<shell> <ShellArguments> <command>` as a child process and times only that
process. Shell order is shuffled per sample with a recorded seed. -PrepareScript runs untimed
before every warm-up and sample (restore the VM snapshot, apply the one-line source edit, clear
caches). -OutputArtifact is deleted before each timed run and its SHA-256 is recorded afterwards,
so a stale file cannot count as a successful build. Failed or timed-out runs are kept in the raw
file and counted in the summary; statistics use successful sample runs only.

.EXAMPLE
pwsh -NoProfile -File .\Measure-ShellBuildComparison.ps1 -Shells @{ oxide = 'C:\oxide\bin\bash.exe'; gitbash = 'C:\Program Files\Git\bin\bash.exe' } -CommandFile C:\work\cmd\build-cl.txt -OutputArtifact C:\work\src\out\app.exe -Mode clean -PrepareScript C:\work\cmd\restore-snapshot.ps1 -OutputDirectory C:\results\clean-cl-2026-12-12

.NOTES
The output directory must not exist, so earlier raw results are never overwritten.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)] [hashtable] $Shells,
    [Parameter(Mandatory = $true)] [string] $CommandFile,
    [Parameter(Mandatory = $true)] [string] $OutputArtifact,
    [Parameter(Mandatory = $true)] [ValidateSet('clean', 'incremental')] [string] $Mode,
    [Parameter(Mandatory = $true)] [string] $OutputDirectory,
    [string] $PrepareScript,
    [string[]] $ShellArguments = @('-c'),
    [string] $NoOpCommand = 'exit 0',
    [int] $Samples = 10,
    [int] $StartupSamples = 30,
    [int] $TimeoutSeconds = 1800,
    [int] $Seed = 20261212
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if ($Samples -lt 1 -or $StartupSamples -lt 1 -or $TimeoutSeconds -lt 1) { throw 'Counts and timeout must be positive.' }
if ($Shells.Count -lt 1) { throw 'At least one shell is required.' }
foreach ($name in $Shells.Keys) {
    if (-not (Test-Path -LiteralPath $Shells[$name] -PathType Leaf)) { throw "Shell '$name' was not found: $($Shells[$name])" }
}
if (-not (Test-Path -LiteralPath $CommandFile -PathType Leaf)) { throw "Command file not found: $CommandFile" }
if ($PrepareScript -and -not (Test-Path -LiteralPath $PrepareScript -PathType Leaf)) { throw "Prepare script not found: $PrepareScript" }
if (Test-Path -LiteralPath $OutputDirectory) {
    throw "Output directory already exists: $OutputDirectory. Choose a new directory so earlier raw results are never overwritten."
}

New-Item -ItemType Directory -Path $OutputDirectory | Out-Null
$command = (Get-Content -LiteralPath $CommandFile -Raw).Trim()
$names = @($Shells.Keys | Sort-Object)
$random = [System.Random]::new($Seed)
$rows = New-Object System.Collections.Generic.List[object]

function Get-TextSha256([string] $Text) {
    $sha = [System.Security.Cryptography.SHA256]::Create()
    try {
        return ([System.BitConverter]::ToString($sha.ComputeHash([System.Text.Encoding]::UTF8.GetBytes($Text))) -replace '-', '').ToLowerInvariant()
    } finally {
        $sha.Dispose()
    }
}

function ConvertTo-ProcessArgument([string] $Value) {
    # Windows argv quoting: double backslashes that precede a quote or end the argument.
    '"' + (($Value -replace '(\\*)"', '$1$1\"') -replace '(\\+)$', '$1$1') + '"'
}

function Get-Median([double[]] $Values) {
    if ($Values.Count -eq 0) { return $null }
    $sorted = @($Values | Sort-Object)
    $middle = [int][math]::Floor($sorted.Count / 2)
    if ($sorted.Count % 2 -eq 1) { return $sorted[$middle] }
    return ($sorted[$middle - 1] + $sorted[$middle]) / 2
}

function Invoke-Prepare([string] $Shell, [string] $Phase, [int] $Index) {
    if ($PrepareScript) {
        try {
            & $PrepareScript -Shell $Shell -Phase $Phase -Index $Index
        } catch {
            throw "Prepare script failed for $Shell $Phase $Index. Run aborted. $($_.Exception.Message)"
        }
    }
    if (Test-Path -LiteralPath $OutputArtifact) { Remove-Item -LiteralPath $OutputArtifact -Force }
}

function Invoke-ShellRun([string] $Name, [string] $Text, [string] $Phase, [string] $Mode, [int] $Index, [bool] $CheckArtifact) {
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $Shells[$Name]
    $psi.Arguments = ((@($ShellArguments) + @($Text)) | ForEach-Object { ConvertTo-ProcessArgument $_ }) -join ' '
    $psi.UseShellExecute = $false
    $psi.RedirectStandardInput = $true
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.CreateNoWindow = $true

    $watch = [System.Diagnostics.Stopwatch]::StartNew()
    $process = [System.Diagnostics.Process]::Start($psi)
    $process.StandardInput.Close()
    $stdoutTask = $process.StandardOutput.ReadToEndAsync()
    $stderrTask = $process.StandardError.ReadToEndAsync()
    $exited = $process.WaitForExit($TimeoutSeconds * 1000)
    if (-not $exited) {
        # Stop only the process this script started; descendants are reported, not cleaned up here.
        $process.Kill()
        $process.WaitForExit()
    }
    $watch.Stop()
    $process.WaitForExit()

    $artifactHash = ''
    if ($CheckArtifact -and (Test-Path -LiteralPath $OutputArtifact -PathType Leaf)) {
        $artifactHash = (Get-FileHash -LiteralPath $OutputArtifact -Algorithm SHA256).Hash.ToLowerInvariant()
    }
    $success = $exited -and ($process.ExitCode -eq 0)
    if ($CheckArtifact -and $success -and $artifactHash -eq '') { $success = $false }

    $row = [pscustomobject][ordered]@{
        Phase          = $Phase
        Mode           = $Mode
        Index          = $Index
        Shell          = $Name
        ElapsedSeconds = [math]::Round($watch.Elapsed.TotalSeconds, 4)
        ExitCode       = if ($exited) { $process.ExitCode } else { $null }
        TimedOut       = (-not $exited)
        ArtifactSha256 = $artifactHash
        StdoutSha256   = Get-TextSha256 $stdoutTask.Result
        StderrSha256   = Get-TextSha256 $stderrTask.Result
        Success        = $success
    }
    $process.Dispose()
    $rows.Add($row)
    return $row
}

# Warm-up: one untimed build per shell, recorded but excluded from statistics.
foreach ($name in $names) {
    Invoke-Prepare -Shell $name -Phase 'warmup' -Index 0
    $null = Invoke-ShellRun -Name $name -Text $command -Phase 'warmup' -Mode $Mode -Index 0 -CheckArtifact $true
}

# Timed build samples; shell order is shuffled for each sample.
for ($index = 1; $index -le $Samples; $index++) {
    foreach ($name in @($names | Sort-Object { $random.Next() })) {
        Invoke-Prepare -Shell $name -Phase 'sample' -Index $index
        $null = Invoke-ShellRun -Name $name -Text $command -Phase 'sample' -Mode $Mode -Index $index -CheckArtifact $true
    }
}

# Startup: a no-op command measured separately from project build time.
for ($index = 1; $index -le $StartupSamples; $index++) {
    foreach ($name in @($names | Sort-Object { $random.Next() })) {
        $null = Invoke-ShellRun -Name $name -Text $NoOpCommand -Phase 'startup' -Mode 'startup' -Index $index -CheckArtifact $false
    }
}

$rows | Export-Csv -LiteralPath (Join-Path $OutputDirectory 'raw-results.csv') -NoTypeInformation -Encoding UTF8

$summary = foreach ($name in $names) {
    foreach ($phase in @('sample', 'startup')) {
        $all = @($rows | Where-Object { $_.Shell -eq $name -and $_.Phase -eq $phase })
        if ($all.Count -eq 0) { continue }
        $ok = [double[]]@($all | Where-Object { $_.Success } | ForEach-Object { [double] $_.ElapsedSeconds })
        $median = Get-Median $ok
        $deviations = [double[]]@($ok | ForEach-Object { [math]::Abs($_ - $median) })
        [pscustomobject][ordered]@{
            Phase         = $phase
            Shell         = $name
            Runs          = $all.Count
            Successful    = $ok.Count
            Failed        = $all.Count - $ok.Count
            MedianSeconds = if ($ok.Count) { [math]::Round($median, 4) } else { $null }
            MinSeconds    = if ($ok.Count) { [math]::Round(($ok | Measure-Object -Minimum).Minimum, 4) } else { $null }
            MaxSeconds    = if ($ok.Count) { [math]::Round(($ok | Measure-Object -Maximum).Maximum, 4) } else { $null }
            MadSeconds    = if ($ok.Count) { [math]::Round((Get-Median $deviations), 4) } else { $null }
        }
    }
}
$summary | Export-Csv -LiteralPath (Join-Path $OutputDirectory 'summary.csv') -NoTypeInformation -Encoding UTF8

$os = try { (Get-CimInstance -ClassName Win32_OperatingSystem).Caption } catch { 'unavailable' }
$cpu = try { (Get-CimInstance -ClassName Win32_Processor | Select-Object -First 1).Name } catch { 'unavailable' }
$metadata = [ordered]@{
    Mode             = $Mode
    Samples          = $Samples
    StartupSamples   = $StartupSamples
    TimeoutSeconds   = $TimeoutSeconds
    Seed             = $Seed
    ShellArguments   = @($ShellArguments)
    Command          = $command
    CommandSha256    = Get-TextSha256 $command
    OutputArtifact   = $OutputArtifact
    PrepareScript    = $PrepareScript
    PowerShell       = $PSVersionTable.PSVersion.ToString()
    OperatingSystem  = $os
    Processor        = $cpu
    Shells           = @(foreach ($name in $names) {
            [ordered]@{ Name = $name; Path = $Shells[$name]; Sha256 = (Get-FileHash -LiteralPath $Shells[$name] -Algorithm SHA256).Hash.ToLowerInvariant() }
        })
}
$metadata | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $OutputDirectory 'run-metadata.json') -Encoding UTF8

$summary | Format-Table -AutoSize | Out-String | Write-Output
if (@($rows | Where-Object { -not $_.Success }).Count -gt 0) {
    Write-Warning 'One or more runs failed or timed out. See raw-results.csv before reporting timings.'
}
```

## 4. Acceptance status (Plan Tasks 5 and 6)

| Item | Status | Evidence or reason |
| --- | --- | --- |
| Document Brush source, shell contract, payload layout, optional agents, migration and rollback | Done in `README.md`; payload and rollback details pending implementation | `README.md` |
| Product audit defined and run on source roots | Done for source; extracted-package audit pending | Section 2 |
| Record stable Rust, Brush and `Cargo.lock` hash | Done for this working tree | Section 1 |
| Windows comparison procedure and harness | Done as documentation; no measurement run | Section 3 |
| `cargo +stable build --release --locked --workspace` and package checksums | Not run | Pending candidate commit and notice bundle |
| Clean native Windows install, status, runtime suite, uninstall without agents | Not run | Pending Plan Tasks 1 to 4 |
| Live stock Claude Code and Codex runs | Not run | Pending Task 2 gating and disposable profiles |
| Migration and interruption fixtures | Not run | Pending Task 3 |
| Benchmark with candidate revision | Not run; open by user decision | Sill is not downloaded or run |
| Release or activation authorization | Not requested | Requires explicit authorization after review of the exact revision |

## 5. Evidence for candidate revision 713daf9 (2026-12-12)

Candidate: commit `713daf9fadf3731541ae39a6d909dc1806feb1052deb6dd50734bd640cc41f41` on the local branch `oxide/independent-runtime-verification` (not pushed). This section records values against that commit. Sections 1 to 4 describe the earlier working tree and are kept for history. Acceptance is still **not** granted; the open items are listed in `TODO.md`.

### 5.1 Gates (cargo +stable, `--locked`)

| Gate | Command | Result |
| --- | --- | --- |
| Format | `cargo +stable fmt --all -- --check` | exit 0 |
| Strict lint | `cargo +stable clippy --locked --workspace --all-targets -- -D warnings` | exit 0 |
| Workspace tests | `cargo +stable test --locked --workspace` | exit 0; every result line 0 failed; 8 ignored (6 Brush, 2 runtime contract) |
| Brush integration (ignored) | `OXIDE_BRUSH_BASH=<repo>/target/release/bash.exe cargo +stable test --locked -p oxide-shell --test brush -- --ignored` | exit 0; 6 passed, 0 failed |
| Release build | `cargo +stable build --release --locked --workspace` | exit 0 |
| PowerShell lifecycle | `pwsh -NoProfile -File bootstrap/windows/tests/lifecycle.ps1` | exit 0; "PowerShell and Rust lifecycle outcomes match" (temporary roots only) |
| Toolchain | `rustc 1.100.1 (20ddd0171 2026-11-25)`, `cargo 1.100.1 (3acc79c0c 2026-11-05)` | from `cargo +stable` |

Not run on this revision: ignored runtime-contract tests (2) and the CRLF and GNU Make cases listed in `TODO.md`.

### 5.2 Package and input hashes (SHA-256)

Built with `cargo +stable build --release --locked --workspace` from the candidate tree.

| File | Bytes | SHA-256 |
| --- | --- | --- |
| `target/release/oxide.exe` | 1216000 | `2046047c9dcf63c73359ad6112fd747265bcc4e5da771999a7c02ec1edf327a5` |
| `target/release/oxide-shell.exe` | 937984 | `bd936ce32487ddaeda41112045c2e35244634127f70277d6f8cab8a600cfdb18` |
| `target/release/bash.exe` | 295424 | `d1aed57ab2ea2595ad501c751dc790acb0cf508a223dbf01167a21c126e2ca02` |
| `target/release/sh.exe` | 295424 | `01f15ffa19272638125b38f2706690f2dbc21645ff80b0e6a2f3a3f69e64a70d` |
| `target/release/oxide-brush-engine.exe` | 22216192 | `3eecb31356da5c1b55d9ab5700461bf80e4bc710d331f0726e05b5152de2c6c8` |
| `Cargo.lock` (committed) | | `a4b15498f197ed5261ed33f46aece9c1c0c62159baa5bd15fb56f2a986271f8e` |
| `rust-toolchain.toml` (committed) | | `ebc5360fd3b6b35d0578ec1607d2a671e74fa5c3527a7fee576e15e57eed175d` |
| `docs/verification/notices/THIRD_PARTY_NOTICES.md` | | `c74b4267a1425830a2e1ddd8121c018a4cdaeed7525f39a3a54e2df3639774e9` |

Release binaries are not signed and no installer package has been produced for this revision.

### 5.3 Stock agents in disposable profiles

Each run used `env -i` with `USERPROFILE`, `HOME`, `APPDATA`, `LOCALAPPDATA`, `TEMP` and `TMP` pointing at a new directory under the session scratchpad. `CLAUDE_CONFIG_DIR` or `CODEX_HOME` pointed at a fresh `.claude` or `.codex` directory inside it. No credential file was copied or read.

| Agent | Version | Executable | Result in disposable profile |
| --- | --- | --- | --- |
| Claude Code | `2.1.346 (Claude Code)` | `<user>\.local\bin\claude.exe` | `claude --version` ok. `claude -p ... --allowed-tools Bash` exits 1 with "Not logged in". **Agent shell trace not run: login required.** |
| Codex CLI | `codex-cli 0.174.0` | `<user>\.oxide\bin\codex.exe` | `codex --version` ok. `codex exec` fails with HTTP 401 "Missing bearer or basic authentication". **Agent shell trace not run: login required.** |

Shell selection through `oxide-shell`, run with the candidate binaries and the temporary profiles above:

| Step | Result |
| --- | --- |
| `oxide-shell configure claude --shell <candidate>\bash.exe --dry-run` | `status: configured`, planned change: `CLAUDE_CODE_GIT_BASH_PATH` and the PreToolUse hook |
| `oxide-shell configure claude --shell ...` (applied) | `status: configured`, applied true, `backup: null` (no prior file) |
| `oxide-shell configure codex --shell ...` (applied) | `status: configured`, `[windows] shell_path` written. The capability probe recognized the key in the installed Codex, so the result was not `unsupported`. |
| `oxide-shell verify --shell <candidate>\bash.exe` | 15 passed, 0 failed, 0 skipped, including `trace-start-exit` |

Configuration hashes in the temporary profiles after configuration:

| File | SHA-256 |
| --- | --- |
| temporary `.claude/settings.json` | `91cff77bad58c7c991dc602c7faa2a82123e94dda9f67e0495c1566eaf33fc1f` |
| temporary `.codex/config.toml` | `a2f39a58a722c92b6e85ee1dd606fb6e888419cac75504066e13bb038e53f90d` |

Trace evidence: running the candidate `bash.exe` under a clean environment with `OXIDE_TRACE_PATH` set appended two JSONL records (`schema_version` 1, `component` `oxide-runtime`, events `start` and `exit` with exit code 0). The trace is from the Oxide runtime, not from a stock agent session.

Real profile check: SHA-256 of `.claude.json`, `.claude/settings.json`, `.codex/config.toml`, `.codex/hooks.json`, `.codex/config.toml.oxide-bak-20261212T085452Z` and every `.oxide/bin/*.exe` was taken before and after these runs. All values were identical.

### 5.4 Profile recovery (`.oxide/bin/oxide.exe`)

Search: read-only, under the user profile, for `oxide*.exe` and for Oxide backup folders.

| Candidate | Bytes | SHA-256 | Decision |
| --- | --- | --- | --- |
| Current `.oxide/bin/oxide.exe` (overwritten 2026-12-12 05:54 local) | 869888 | `76af1dee23408047f184566e8e06d002b46d6e64e58c4283f1cf18a42851f5aa` | Not the original. Equal to the lifecycle test copy. |
| `AppData/Local/Oxide/rollout-backup-20261204-175003/oxide.exe` | 901632 | `3b8eefa8de386f6a827aa2b811dc5892d6623872b4d36f44516d1b497bf74793` | Older rollout copy. The installer ran again on 2026-12-10 and 2026-12-12, so this is not provably the file overwritten on 2026-12-12. Not restored. |
| Lifecycle temp copy created after the overwrite | 858112 | `8f5a73ce8445d209ecb6953fe374eae01c682e33605f9a95e8598f0405a70ab0` | Post-overwrite, not the original. |

The install log entry for 2026-12-12 08:54:51Z records `installed ... oxide.exe` and no backup of the replaced file. No recorded hash of the original exists in the repository or logs.

**Result: unrecovered.** The original `.oxide/bin/oxide.exe` cannot be proven identical to any copy on this machine. Nothing was restored.

### 5.5 Gaps that remain open

- Stock agent shell traces: login required in both disposable profiles.
- The Oxide CLI always writes `<home>\.codex` and ignores `CODEX_HOME`, so a user with `CODEX_HOME` set gets the Codex configuration in the wrong place. Not fixed on this revision.
- Retired-name audit (section 2) still has open dispositions.
- Notice bundle and benchmark remain open, as recorded in sections 1 and 3.
