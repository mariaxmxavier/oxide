<#
.SYNOPSIS
Points Claude Code and Codex at the Sill Bash runtime through oxide-shell.

.DESCRIPTION
This script only calls the oxide-shell binary and never edits agent files itself:

- Codex: `oxide-shell configure codex --shell <bash.exe> --codex-home <dir>` merges
  `[windows] shell_path` into config.toml. oxide-shell takes a timestamped backup first.
- Claude Code: `oxide-shell configure claude --shell <bash.exe>` validates the path for
  CLAUDE_CODE_GIT_BASH_PATH and prints the env value. The environment variable itself is
  set by Install-Oxide.ps1, which records prior values for -Uninstall.

Then `oxide-shell verify --shell <bash.exe>` runs the Sill compatibility contract.

Under -WhatIf, oxide-shell runs with --dry-run (it writes nothing), and no backup is made.
This script never changes environment variables: Install-Oxide.ps1 sets them and restores
the recorded prior values with its own -Uninstall.

With -Uninstall, this script changes nothing. oxide-shell has no command that removes
`[windows] shell_path` yet, so the script reports the newest config.toml.oxide-bak-*
backup and the manual restore step instead of copying files itself.

.PARAMETER Agent
Which agent to configure: claude, codex or both. Default both.

.PARAMETER Uninstall
Report the Codex config backup to restore by hand. Changes no file and no environment value.

.PARAMETER HomeDir
Base for ~/.oxide and the default Codex home. Defaults to the user profile.

.PARAMETER CodexHome
Codex home folder. Defaults to <HomeDir>\.codex.

.PARAMETER InstallRoot
Base of the Oxide Sill install. Defaults to %LOCALAPPDATA%.

.PARAMETER ShellPath
Absolute path to the Sill bash.exe. Defaults to the pinned install location.

.PARAMETER OxideShell
Path to the oxide-shell executable. Defaults to the Cargo workspace release build
(<repository>\target\release\oxide-shell.exe).

.PARAMETER LogDir
Runtime log root. Defaults to <HomeDir>\.oxide\logs.

.PARAMETER DependencyFile
Path to dependencies\sill\dependency.toml. Defaults to the repository copy.

.EXAMPLE
PS> .\Set-OxideAgentConfiguration.ps1 -Agent codex -WhatIf -CodexHome $env:TEMP\codex-test

.EXAMPLE
PS> .\Set-OxideAgentConfiguration.ps1 -Agent both

.OUTPUTS
System.Management.Automation.PSCustomObject with Agent, ShellPath, Results and Status.

.NOTES
Exit semantics come from oxide-shell: 0 ok, 1 validation or check failure, 2 usage.
#>
[CmdletBinding(SupportsShouldProcess = $true, ConfirmImpact = 'Medium')]
param(
    [ValidateSet('claude', 'codex', 'both')]
    [string] $Agent = 'both',
    [switch] $Uninstall,
    [string] $HomeDir = [Environment]::GetFolderPath('UserProfile'),
    [string] $CodexHome,
    [string] $InstallRoot = [Environment]::GetFolderPath('LocalApplicationData'),
    [string] $ShellPath,
    [string] $OxideShell,
    [string] $LogDir,
    [string] $DependencyFile
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$repoRoot = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..\..'))
if (-not $DependencyFile) { $DependencyFile = Join-Path $repoRoot 'dependencies\sill\dependency.toml' }
if (-not $CodexHome) { $CodexHome = Join-Path $HomeDir '.codex' }
if (-not $LogDir) { $LogDir = Join-Path $HomeDir '.oxide\logs' }
if (-not $OxideShell) { $OxideShell = Join-Path $repoRoot 'target\release\oxide-shell.exe' }
$codexDependencyFile = Join-Path $repoRoot 'dependencies\codex\dependency.toml'

function Read-DependencyFile {
    <#
    .SYNOPSIS
    Parses the subset of TOML used by the dependency manifests.

    .DESCRIPTION
    Supports [section] headers and key = "value" pairs with optional trailing comments.

    .PARAMETER Path
    The dependency.toml file to read.

    .OUTPUTS
    System.Collections.Hashtable of section name to hashtable of key to value.

    .EXAMPLE
    PS> (Read-DependencyFile -Path $DependencyFile)['release']['version']

    .NOTES
    Throws on any line outside the supported subset.
    #>
    param([Parameter(Mandatory = $true)][string] $Path)
    $result = @{ '' = @{} }
    $section = ''
    foreach ($raw in [System.IO.File]::ReadAllLines($Path)) {
        $line = $raw.Trim()
        if ($line -eq '' -or $line.StartsWith('#')) { continue }
        if ($line -match '^\[([A-Za-z0-9_.-]+)\]$') {
            $section = $Matches[1]
            if (-not $result.ContainsKey($section)) { $result[$section] = @{} }
            continue
        }
        if ($line -match '^([A-Za-z0-9_-]+)\s*=\s*"([^"]*)"\s*(#.*)?$') {
            $result[$section][$Matches[1]] = $Matches[2]
            continue
        }
        throw "Unsupported line in ${Path}: $raw"
    }
    return $result
}

function Write-OxideRecord {
    <#
    .SYNOPSIS
    Appends one configuration record to the Oxide configuration log.

    .DESCRIPTION
    Writes a JSON Lines record to <LogDir>\oxide\configuration.jsonl. Nothing is written
    under -WhatIf.

    .PARAMETER Command
    The operation name.

    .PARAMETER Outcome
    One of ok, skipped, failed, planned.

    .PARAMETER Detail
    Free text without secrets.

    .OUTPUTS
    None.

    .EXAMPLE
    PS> Write-OxideRecord -Command 'configure-codex' -Outcome 'ok'

    .NOTES
    Write errors are warnings only.
    #>
    param(
        [Parameter(Mandatory = $true)][string] $Command,
        [Parameter(Mandatory = $true)][string] $Outcome,
        [string] $Detail = ''
    )
    if ($WhatIfPreference) { return }
    try {
        $dir = Join-Path $LogDir 'oxide'
        New-Item -ItemType Directory -Force -Path $dir | Out-Null
        $record = [ordered]@{
            ts        = [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ss.fffZ')
            component = 'configuration'
            command   = $Command
            outcome   = $Outcome
            detail    = $Detail
        }
        Add-Content -LiteralPath (Join-Path $dir 'configuration.jsonl') -Value ($record | ConvertTo-Json -Compress) -Encoding UTF8
    } catch {
        Write-Warning "Could not write configuration log: $($_.Exception.Message)"
    }
}

function Invoke-OxideShell {
    <#
    .SYNOPSIS
    Runs oxide-shell with the given arguments and parses its JSON output.

    .DESCRIPTION
    Under -WhatIf, adds --dry-run so the binary writes nothing. Without -WhatIf, the call
    runs only when ShouldProcess confirms it. A missing binary is an error except under
    -WhatIf, where the planned call is reported.

    .PARAMETER Arguments
    Arguments for oxide-shell, starting with the subcommand.

    .PARAMETER Description
    Human-readable target used in ShouldProcess messages.

    .PARAMETER AlwaysDryRun
    Adds --dry-run even when not in -WhatIf mode (validation-only subcommands).

    .OUTPUTS
    System.Management.Automation.PSCustomObject, or $null when nothing ran.

    .EXAMPLE
    PS> Invoke-OxideShell -Arguments @('verify', '--shell', $bash) -Description 'Sill'

    .NOTES
    Throws when oxide-shell exits non-zero.
    #>
    [CmdletBinding(SupportsShouldProcess = $true)]
    param(
        [Parameter(Mandatory = $true)][string[]] $Arguments,
        [Parameter(Mandatory = $true)][string] $Description,
        [switch] $AlwaysDryRun
    )
    if (-not (Test-Path -LiteralPath $OxideShell)) {
        $message = "oxide-shell not found at $OxideShell. Build integrations/shell first."
        if ($WhatIfPreference) {
            Write-Warning "$message (WhatIf: would run: oxide-shell $($Arguments -join ' '))"
            return $null
        }
        throw $message
    }
    $callArgs = @($Arguments)
    if ($WhatIfPreference -or $AlwaysDryRun) {
        $callArgs += '--dry-run'
    } elseif (-not $PSCmdlet.ShouldProcess($Description, "oxide-shell $($Arguments[0])")) {
        return $null
    }
    $raw = & $OxideShell @callArgs
    if ($LASTEXITCODE -ne 0) {
        throw "oxide-shell $($Arguments[0]) failed with exit $LASTEXITCODE for $Description."
    }
    return ($raw | Out-String | ConvertFrom-Json)
}

function Get-CodexRestorePlan {
    <#
    .SYNOPSIS
    Reports how to undo Oxide's Codex change without changing any file.

    .DESCRIPTION
    Checks whether config.toml still references the Oxide shell and names the newest
    config.toml.oxide-bak-* backup written by oxide-shell. Restoring is a manual step
    until oxide-shell provides a removal command (spec section 4: this script only calls
    oxide-shell).

    .PARAMETER ShellPath
    The Oxide-owned bash.exe path that may appear in config.toml.

    .OUTPUTS
    System.Management.Automation.PSCustomObject with Config, Referenced, Backup and Action.

    .EXAMPLE
    PS> Get-CodexRestorePlan -ShellPath $bash

    .NOTES
    Read-only. The match checks both the plain path and its TOML-escaped form.
    #>
    param([Parameter(Mandatory = $true)][string] $ShellPath)

    $config = Join-Path $CodexHome 'config.toml'
    $referenced = $false
    if (Test-Path -LiteralPath $config) {
        $text = Get-Content -LiteralPath $config -Raw
        $escaped = $ShellPath.Replace('\', '\\')
        $referenced = [bool]$text -and ($text.Contains($ShellPath) -or $text.Contains($escaped))
    }
    $backup = $null
    if (Test-Path -LiteralPath $CodexHome) {
        $backup = Get-ChildItem -LiteralPath $CodexHome -Filter 'config.toml.oxide-bak-*' -File |
            Sort-Object Name | Select-Object -Last 1
    }
    $action = 'none: config.toml does not reference the Oxide shell'
    if ($referenced -and $backup) {
        $action = "manual: review and copy $($backup.Name) over config.toml, or delete [windows] shell_path"
    } elseif ($referenced) {
        $action = 'manual: delete [windows] shell_path from config.toml (no backup found)'
    }
    return [pscustomobject]@{
        Config     = $config
        Referenced = $referenced
        Backup     = $(if ($backup) { $backup.FullName } else { $null })
        Action     = $action
    }
}

function Write-OxideShellWarnings {
    <#
    .SYNOPSIS
    Reports oxide-shell warnings as "review needed" without stopping the run.

    .DESCRIPTION
    Reads an optional warnings array from an oxide-shell JSON result and writes one
    Write-Warning per entry. Never throws.

    .PARAMETER Label
    The check the result belongs to, used in the message.

    .PARAMETER Result
    The parsed oxide-shell JSON result, or $null.

    .OUTPUTS
    None.

    .EXAMPLE
    PS> Write-OxideShellWarnings -Label 'configure codex' -Result $codex

    .NOTES
    Warnings never change the exit status or the Status of the run.
    #>
    param(
        [Parameter(Mandatory = $true)][string] $Label,
        [AllowNull()] $Result
    )
    if ($null -eq $Result -or -not $Result.PSObject.Properties['warnings']) { return }
    foreach ($warning in @($Result.warnings)) {
        if ($warning) { Write-Warning "review needed: $Label oxide-shell warning: $warning" }
    }
}

function Test-CodexVersionPolicy {
    <#
    .SYNOPSIS
    Compares the installed Codex version with the patch base and warns on a mismatch.

    .DESCRIPTION
    Version policy (ADR 0002): always the latest Codex. A version other than patch_base
    writes Write-Warning "review needed" and continues. Runs `codex --version` only; it
    reads no credentials and changes nothing.

    .PARAMETER Path
    The Codex dependency.toml. Its [codex] patch_base is compared.

    .OUTPUTS
    None.

    .EXAMPLE
    PS> Test-CodexVersionPolicy -Path $codexDependencyFile

    .NOTES
    Never throws: a missing codex command or an unreadable manifest only warns.
    #>
    param([Parameter(Mandatory = $true)][string] $Path)
    try {
        $patchBase = [string](Read-DependencyFile -Path $Path)['codex']['patch_base']
    } catch {
        Write-Warning "review needed: could not read Codex dependency manifest: $($_.Exception.Message)"
        return
    }
    $expected = $patchBase -replace '^rust-v', ''
    $codexCommand = Get-Command codex -ErrorAction SilentlyContinue
    if (-not $codexCommand) {
        Write-Warning "review needed: codex is not on PATH; installed version not compared with patch base $expected."
        Write-OxideRecord -Command 'codex-version' -Outcome 'skipped' -Detail 'codex not on PATH'
        return
    }
    $line = [string](& $codexCommand.Source --version 2>&1 | Select-Object -First 1)
    $installed = $null
    if ($line -match '(\d+\.\d+\.\d+)') { $installed = $Matches[1] }
    if ($installed -eq $expected) {
        Write-OxideRecord -Command 'codex-version' -Outcome 'ok' -Detail "matches patch base $expected"
        return
    }
    Write-Warning "review needed: installed Codex '$installed' differs from patch base '$expected' (policy: latest). Continuing; Oxide does not block on this."
    Write-OxideRecord -Command 'codex-version' -Outcome 'skipped' -Detail "review needed: $installed differs from $expected"
}

# ---- main ----------------------------------------------------------------

$dep = Read-DependencyFile -Path $DependencyFile
$version = $dep['release']['version']
if (-not $ShellPath) {
    $ShellPath = Join-Path $InstallRoot ('Oxide\sill\' + $version + '\' + $dep['release']['shell_dir'] + '\bash.exe')
}
$results = New-Object System.Collections.Generic.List[object]

if ($Uninstall) {
    # Environment values belong to Install-Oxide.ps1 -Uninstall (it restores the recorded
    # prior values). Codex config restore waits for an oxide-shell removal command.
    $uninstallStatus = 'nothing-to-do'
    if ($Agent -in @('codex', 'both')) {
        $restore = Get-CodexRestorePlan -ShellPath $ShellPath
        $results.Add([pscustomobject]@{ Agent = 'codex'; Result = $restore })
        if ($restore.Referenced) {
            Write-Warning "Codex config still uses the Oxide shell. $($restore.Action)"
            Write-OxideRecord -Command 'restore-codex' -Outcome 'skipped' -Detail 'manual step required: no oxide-shell removal command'
            $uninstallStatus = 'manual-step-required'
        }
    }
    Write-Verbose 'Environment variables are restored by Install-Oxide.ps1 -Uninstall.'
    return [pscustomobject]@{ Agent = $Agent; ShellPath = $ShellPath; Results = $results.ToArray(); Status = $uninstallStatus }
}

if (-not $WhatIfPreference -and -not (Test-Path -LiteralPath $ShellPath)) {
    throw "Sill bash.exe not found at $ShellPath. Run Install-Oxide.ps1 first."
}

if ($Agent -in @('codex', 'both')) { Test-CodexVersionPolicy -Path $codexDependencyFile }

if ($Agent -in @('claude', 'both')) {
    $claude = Invoke-OxideShell -Arguments @('configure', 'claude', '--shell', $ShellPath) -Description 'Claude Code' -AlwaysDryRun
    Write-OxideShellWarnings -Label 'configure claude' -Result $claude
    if ($claude) {
        $results.Add([pscustomobject]@{ Agent = 'claude'; Result = $claude })
        $envValue = $claude.env.CLAUDE_CODE_GIT_BASH_PATH
        if ([Environment]::GetEnvironmentVariable('CLAUDE_CODE_GIT_BASH_PATH', 'User') -ne $envValue) {
            Write-Warning 'CLAUDE_CODE_GIT_BASH_PATH is not set to the validated path. Run Install-Oxide.ps1.'
        }
    }
    Write-OxideRecord -Command 'configure-claude' -Outcome $(if ($WhatIfPreference) { 'planned' } else { 'ok' }) -Detail $ShellPath
}

if ($Agent -in @('codex', 'both')) {
    $codex = Invoke-OxideShell -Arguments @('configure', 'codex', '--shell', $ShellPath, '--codex-home', $CodexHome) -Description $CodexHome
    Write-OxideShellWarnings -Label 'configure codex' -Result $codex
    if ($codex) { $results.Add([pscustomobject]@{ Agent = 'codex'; Result = $codex }) }
    Write-OxideRecord -Command 'configure-codex' -Outcome $(if ($WhatIfPreference) { 'planned' } else { 'ok' }) -Detail $CodexHome
}

# verify runs processes, so it is skipped under -WhatIf rather than dry-run.
if ($WhatIfPreference) {
    Write-Warning "WhatIf: would run oxide-shell verify --shell $ShellPath"
} elseif ($PSCmdlet.ShouldProcess($ShellPath, 'Run Sill compatibility contract')) {
    $verify = Invoke-OxideShell -Arguments @('verify', '--shell', $ShellPath) -Description 'Sill contract'
    Write-OxideShellWarnings -Label 'verify' -Result $verify
    if ($verify) { $results.Add([pscustomobject]@{ Agent = 'shell'; Result = $verify }) }
}

[pscustomobject]@{
    Agent     = $Agent
    ShellPath = $ShellPath
    Results   = $results.ToArray()
    Status    = $(if ($WhatIfPreference) { 'planned' } else { 'configured' })
}
