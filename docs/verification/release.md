# Oxide release record and audit (2026-12-12)

Status: **not accepted.** Section 6 holds the evidence for the newest candidate revision. Sections 1 to 4 describe the earlier working tree, before that commit, and are kept as history; the notice table has since been regenerated with LF endings, so its hash there is superseded. Re-record every value against the committed candidate before release review. Procedure: [windows-shell.md](windows-shell.md).

## 1. Toolchain and dependency evidence

| Item | Recorded value | Command or source |
| --- | --- | --- |
| Git HEAD | `9b6145f` (`oxide log`) on `main`, with uncommitted changes (41 entries in `git status --short` when recorded) | `git rev-parse --short HEAD`, `git status --short` |
| Workspace Rust requirement | `rust-version = "1.100"` | `Cargo.toml` |
| Newest stable Rust (rustup) | `rustc 1.100.1 (20ddd0171 2026-11-25)` | `rustup check` reports stable up to date at 1.100.1 |
| Cargo for the stable channel | `cargo 1.100.1 (3acc79c0c 2026-11-05)` | `cargo +stable --version` |
| rustup | `1.29.3` | `rustup check` |
| Default toolchain on this host | `1.100.0` (not used by the repository) | `rustup toolchain list`; `rust-toolchain.toml` selects `channel = "stable"` |
| Locked Brush | `brush-shell` `0.5.0`, MIT, `rust-version = 1.95.0` | `Cargo.lock` (package entry at line 484); `cargo +stable info brush-shell` |
| Newest published `brush-shell` | `0.5.0` (highest version reported by the registry search) | `cargo search brush-shell --limit 1` |
| Upstream release tag | `brush-shell-v0.5.0` | [Brush v0.5.0 release](https://github.com/reubeno/brush/releases/tag/brush-shell-v0.5.0) |
| `Cargo.lock` SHA-256 | `a4b15498f197ed5261ed33f46aece9c1c0c62159baa5bd15fb56f2a986271f8e` | `certutil -hashfile Cargo.lock SHA256` (working tree, recorded 2026-12-12 unchanged by the release build, which uses `--locked`) |
| Release build | `cargo +stable build --release --locked --workspace` exited 0 (2026-12-12, working tree) | Log: scratchpad `release-build.log`; outputs in `target/release/` |
| Notice bundle SHA-256 | `b45edadd077804182689a029f4edd7b52312292880fc1aff7ae5f21244b81f47` (`docs/verification/notices/THIRD_PARTY_NOTICES.md`) | `certutil -hashfile ... SHA256`; 513 locked packages, 809 table rows, 225 license files |
| Windows | Windows 11 Pro `10.0.26300.10248` (x64) | `cmd /c ver` |
| PowerShell | `7.6.11` | `pwsh -NoProfile -Command '$PSVersionTable.PSVersion'` |

Notes:

- The locked and newest published Brush versions match. Do not update `Cargo.lock` without running the compatibility suite.
- The stable channel reports 1.100.1 while the host default is 1.100.0. Release evidence must record the exact compiler string, as the table does, not the channel name.
- `Cargo.lock` is unchanged from the committed file, so the hash above also applies to the candidate in section 6. (An earlier wording of this note said the file was modified; it was not.)
- The notice generator (`docs/verification/Write-ThirdPartyNotices.ps1`) finds license text for every locked package in the current `Cargo.lock` and fails, writing nothing, if one is missing. The three first-party workspace crates declare `MIT` (owner-confirmed), the same license as the repository `LICENSE` file used as their text; the notice generator emits no first-party warning. The runtime payload ships the notice table as `third-party-notices.md` together with every `licenses/<sha256>.txt` it links to.
- Stored license texts are LF-normalized and named by the SHA-256 of those LF bytes, matching the repository's `eol=lf` setting. Earlier generated names were the SHA-256 of CRLF source bytes, so the committed texts did not match their names. Ten such files were renamed in this revision.
- Copyright holders: 19 canonical MIT texts carried the placeholder `Copyright (c) <year> <copyright holders>`. Four are now filled with copyright lines found verbatim in the locked registry source (`r-efi` 7.2.0 from `AUTHORS`; `wasite` 1.0.2 from `README.md`; `winapi-i686-pc-windows-gnu` and `winapi-x86_64-pc-windows-gnu` 0.4.0 from `src/lib.rs`), listed with their evidence in `docs/verification/notices-holders.json`. The generator fails if a line is not found. The other 15 keep the placeholder, because their registry source names no holder. No holder was invented. Each of those 15 needs a holder from its owner before release, so the notice bundle is not final.
- Package SHA-256 (`Stage-ReleasePackage.ps1` output on 2026-12-12, staged from the release build above; the package is `bin/` executables, `notices/`, `LICENSE`, and `SHA256SUMS.txt`):

| Staged file | SHA-256 |
| --- | --- |
| `bin/bash.exe` | `beca02df24ad11b44e11170cd91191cff2a28a27a06d3bd334fa0c621ea266e3` |
| `bin/sh.exe` | `866d1882351ba3462959f3e2708adf8624e29766488f9ea1965b559e080ebab8` |
| `bin/oxide.exe` | `4e853349205777ae25c78a5558b5349778ea520794e43259a3fca931b942a57d` |
| `bin/oxide-shell.exe` | `3557b80c9e7f30487e74eaaccbc598eeaf6162e1db0d605d5578187d2332230b` |
| `bin/oxide-brush-engine.exe` | `e87adca318fe8e14e5d7f728abfc15a2dd730eabef9f712ce2b57450509158b3` |
| `notices/THIRD_PARTY_NOTICES.md` | `b45edadd077804182689a029f4edd7b52312292880fc1aff7ae5f21244b81f47` |
| `LICENSE` | `152357dd04c00fd6b8f3fd63e9fed8d5021e1a72ceae1beb4cdb0135439bd794` |

The package was built from the working tree, not a commit, so these hashes are not candidate evidence. Re-stage and re-record them against the committed revision.

## 2. Product audit for retired names

Scope: product roots `cli/`, `runtime/`, `integrations/`, `bootstrap/` (excluding `target/`), `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `README.md`, `index.md`, and, for the release package, every file of the staged package. Excluded: `docs/superpowers/` (spec and plan history), `docs/verification/` (this audit and its evidence), and `TODO.md` (task list). No `.worktrees/` folder exists, and `git worktree list` shows only the main worktree.

Patterns (case-insensitive; identifiers used in the allow-list): `xavier-cli` (`xavier[-_ ]?cli`), `rus`, `orca` (whole words), `sill` (word start), `rtk` (whole word), `fork-author` (`lemonadesaltbagel`), `agent-repo-pin` (`github.com/<owner>/(codex|sill)`), and `codex-fork-checkout` (`codex` on a line with `fork`, `repository` or `checkout`).

Audit: `docs/verification/Test-RetiredNames.ps1`, with reviewed dispositions in `docs/verification/retired-names.allowlist.json` and tests in `docs/verification/tests/Test-RetiredNames.ps1`. Each (scope, path, pattern) count must equal its reviewed count. The audit fails for an unlisted hit, a count above the reviewed count, or a stale entry. The package scope runs against a staged copy made by `docs/verification/Stage-ReleasePackage.ps1`: `Test-RetiredNames.ps1 -PackageDirectory <staged folder>`.

Result on 2026-12-12 (working tree at `9b6145f` with uncommitted changes):

- Source scope: 183 files, 335 hits, 23 reviewed keys, all passing.
- Package scope: 232 staged files, all hits passing. The only package hits are in `bin/oxide.exe` (`rtk`, 3 hits): compiled-in `oxide-rtk.exe` names that the uninstall step needs to recognise.

| Path (scope) | Owner | Hits | Disposition |
| --- | --- | --- | --- |
| `cli/src/application/steps/legacy.rs` | CLI track (Plan Task 3) | `sill` 3, `rtk` 14 | Legacy migration: retired `sill-bash.exe` and `oxide-rtk.exe` names and Sill trees that uninstall removes. Plain `rtk.exe` is kept. |
| `cli/src/domain/layout.rs` | CLI track (Plan Task 3) | `sill` 7 | Legacy migration: doc comments and a fixture for the retired Sill tree location, recognised only in order to remove it. |
| `cli/tests/lifecycle.rs` | CLI track (Plan Task 3) | `sill` 17, `rtk` 19 | Legacy migration fixtures, including the independent `rtk.exe` that must survive. |
| `bootstrap/windows/tests/lifecycle.ps1` | Bootstrap track | `rtk` 2 | Bystander fixture: an independent `rtk.exe` that uninstall must leave in place. |
| `bin/oxide.exe` (package) | CLI track | `rtk` 3 | Compiled-in legacy names, as above. Count is per build; re-review on rebuild. |
| `cli/log/tests.md`, `bootstrap/windows/log/*.md`, `integrations/shell/log/**/*.md` | Each track | `sill` (many), `fork-author`, `agent-repo-pin`, `codex-fork-checkout` | Historical run logs. Not packaged. Owners must confirm or regenerate before release. See the open items below. |
| `README.md`, `index.md`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` | Release documentation and workspace | No hits | Pass |

Correction: the earlier version of this section reported no hits in `*/log/*.md` and no agent pins. The audit found them, so they are now dispositioned above rather than treated as clean.

Open items from this audit:

- The `bootstrap/windows/log/*.md` and `integrations/shell/log/**` logs record an earlier plan that pinned the Sill fork and a Codex fork (`github.com/mariaxmxavier/codex`, Sill release download URL). They are not current pins, but the bootstrap track must confirm that no current configuration references them before release.
- Count-based entries cannot tell two hits in the same file apart. A reviewer must re-check the reason when a count changes.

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
| Product audit defined and run on source and staged package | Done: `Test-RetiredNames.ps1` passes on source and on the staged package with reviewed allow-list; 12 audit tests and 7 staging tests pass | Section 2 |
| Record stable Rust, Brush and `Cargo.lock` hash | Done for this working tree | Section 1 |
| Windows comparison procedure and harness | Done as documentation; no measurement run | Section 3 |
| `cargo +stable build --release --locked --workspace` and package checksums | Build done (exit 0) and package SHA-256 recorded for the working tree; not candidate evidence until re-run on a committed revision | Section 1 |
| Third-party notice bundle and its tests | Generated (513 packages); 46 notice tests pass; 15 MIT placeholders still need holders from owners | Section 1 |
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

## 6. Evidence for candidate revision 1a46c19 (2026-12-12)

Candidate: commit `1a46c19a9ec2963d8712cc171698e4c3724038585b8b902d87adacee2a1d8ae1` on the local branch `main` (not pushed). The working tree was clean when the package was staged. Acceptance is still **not** granted.

### 6.1 Gates (cargo +stable, `--locked`)

The gates ran on the staged tree that was then committed unchanged as this revision.

| Gate | Command | Result |
| --- | --- | --- |
| Format | `cargo +stable fmt --all --check` | exit 0 |
| Strict lint | `cargo +stable clippy --locked --workspace --all-targets -- -D warnings` | exit 0 |
| Workspace tests | `cargo +stable test --locked --workspace` | exit 0; 0 failed; 18 CLI unit, 43 CLI lifecycle, 7 runtime unit, 14 runtime contract, 113 integration unit, 4 architecture, 15 CLI and 9 TOML merge tests passed; 7 ignored (6 Brush, 1 GNU Make) |
| Brush integration (ignored) | `OXIDE_BRUSH_BASH=<repo>/target/release/bash.exe cargo +stable test --locked -p oxide-shell --test brush -- --ignored` | exit 0; 6 passed |
| Release build | `cargo +stable build --release --locked --workspace` | exit 0 |
| PowerShell lifecycle | `pwsh -NoProfile -File bootstrap/windows/tests/lifecycle.ps1` | exit 0; temporary roots only |
| Notice, audit and staging tests | `docs/verification/tests/Test-*.ps1` | 46, 12 and 7 passed; 0 failed |
| Retired-name audit, source and staged package | `Test-RetiredNames.ps1 -PackageDirectory <staged folder>` | exit 0; 338 hits, 24 reviewed keys |

### 6.2 Versions, package and input hashes

`rustc 1.100.1 (20ddd0171 2026-11-25)`, `cargo 1.100.1 (3acc79c0c 2026-11-05)`; `rustup check` reports stable up to date. `cargo search brush-shell` reports `0.5.0`, the locked version. `Stage-ReleasePackage.ps1` staged 232 files.

| File | SHA-256 |
| --- | --- |
| `bin/bash.exe` | `beca02df24ad11b44e11170cd91191cff2a28a27a06d3bd334fa0c621ea266e3` |
| `bin/sh.exe` | `866d1882351ba3462959f3e2708adf8624e29766488f9ea1965b559e080ebab8` |
| `bin/oxide.exe` | `731a6c18eb044f91e183b76478c4dd8bb03650277f5baf17cdd699fc8ceb623c` |
| `bin/oxide-shell.exe` | `500bfc7ec344014d6258279fa06e99b3e9d727992e38df95b88425ff9dce7851` |
| `bin/oxide-brush-engine.exe` | `e87adca318fe8e14e5d7f728abfc15a2dd730eabef9f712ce2b57450509158b3` |
| `notices/THIRD_PARTY_NOTICES.md` | `3a6e39f42a76caa5b72834c4750008066b97ac990d09273c7eb4f91fe92f8c6a` |
| `LICENSE` | `152357dd04c00fd6b8f3fd63e9fed8d5021e1a72ceae1beb4cdb0135439bd794` |
| `Cargo.lock` | `a4b15498f197ed5261ed33f46aece9c1c0c62159baa5bd15fb56f2a986271f8e` |
| `rust-toolchain.toml` | `ebc5360fd3b6b35d0578ec1607d2a671e74fa5c3527a7fee576e15e57eed175d` |

The binaries are not signed. The hashes describe this host's build; reproducible builds were not checked.

### 6.3 Changes since 713daf9 and their limits

- `CODEX_HOME` is now honored (ignored when `--home` is given), which closes the gap in section 5.5. Installs record the Codex directories they configure, and `~/.codex` is always checked, because earlier records listed none.
- A release that is still referenced is listed in `.oxide/pending-releases.json` and removed by a later install or uninstall.
- Claude Code is reported `unsupported` only when a native `claude.exe` names `CLAUDE_CONFIG_DIR` but not `CLAUDE_CODE_GIT_BASH_PATH`. An npm `.cmd` shim or a launcher cannot be judged and is configured as before. This is verified with fixture executables; no stock build without the variable was available. The installed Claude Code 2.1.346 names both.
- CRLF script lines keep the CR, as documented in `README.md`. This replaces an ignored test that expected LF behaviour; it accepts upstream behaviour, and no GNU bash was run here to compare.
- Uninstall and legacy cleanup keep user settings and key order but write Claude and hook JSON back as indented JSON, so whitespace can change.

### 6.4 Still open

- GNU Make recipe contract test: no GNU Make on this host.
- Clean native Windows install, status and uninstall: Windows Sandbox is not installed; temporary roots on a developer machine are not a clean system.
- Stock Claude Code and Codex shell traces: login required.
- Notice bundle: 15 MIT texts lack a copyright holder.
- Retired-name audit: the owner must decide whether to keep, regenerate or remove the historical run logs.
- Windows compilation comparison: open by user decision.
