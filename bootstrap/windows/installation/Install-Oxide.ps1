<#
.SYNOPSIS
Installs or removes the pinned Sill Bash runtime for Oxide on Windows.

.DESCRIPTION
Reads dependencies/sill/dependency.toml and performs these idempotent steps:

1. Downloads the upstream release zip into %LOCALAPPDATA%\Oxide\sill\<version>\
   and verifies its SHA-256 against the pin. A mismatch deletes the file and fails.
2. Extracts the zip. The extracted sill\ folder is the upstream distribution.
3. Overlays the Oxide fork bash.exe as bash.exe and sh.exe. The upstream files are
   kept as *.orig copies, and the fork SHA-256 is recorded in oxide-overlay.json.
4. Creates the runtime log layout under <LogDir> (ADR 0003).
5. Validates the shell with `oxide-shell configure claude --shell <bash.exe> --dry-run`.
6. Sets the user environment variables SILL_TRACE and CLAUDE_CODE_GIT_BASH_PATH, only
   after step 5 succeeded. Prior values are recorded in a backup manifest first.

The fork binary is required: it comes from -ForkBash (prebuilt) or from -SillSource (a
fork checkout, built with cargo). A rerun without either succeeds only when bash.exe.orig
exists and bash.exe and sh.exe still match the SHA-256 recorded at overlay time; the
upstream bash.exe alone has no trace exit records and is never configured.
-Uninstall restores the recorded environment values and removes the install directory.
Logs are kept.

No step writes outside <LogDir>, %LOCALAPPDATA%\Oxide, and the two user environment
variables. Under -WhatIf nothing is changed and no log is written.

.PARAMETER Uninstall
Restores the environment values recorded by the last install and removes the
versioned install directory. Logs are kept.

.PARAMETER Root
Redirects every location for tests and dry runs: HomeDir becomes <Root>\home and
InstallRoot becomes <Root>\local unless those are given explicitly.

.PARAMETER HomeDir
Base for ~/.oxide. Defaults to the user profile. Tests redirect it to a temporary folder.

.PARAMETER InstallRoot
Base for the Oxide install and backup folders. Defaults to %LOCALAPPDATA%.

.PARAMETER LogDir
Runtime log root. Defaults to <HomeDir>\.oxide\logs.

.PARAMETER DependencyFile
Path to the Sill dependency.toml. Defaults to the repository copy relative to this script.

.PARAMETER ForkBash
Path to a prebuilt Oxide fork bash.exe to overlay.

.PARAMETER SillSource
Path to a fork checkout. Built with the command in dependency.toml when -SkipBuild is absent.

.PARAMETER SkipBuild
Do not run cargo. Requires -ForkBash when the fork binary is not already overlaid.

.PARAMETER ReleaseUrl
Overrides the release zip URL from dependency.toml (mirrors and tests). The SHA-256 pin still applies.

.PARAMETER SkipEnvironment
Does not set or restore user environment variables (install and -Uninstall). Use for development and tests.
The oxide-shell validation still runs when oxide-shell exists; otherwise it is recorded as not run.

.PARAMETER OxideShell
Path to the oxide-shell executable. Defaults to the Cargo workspace release build
(<repository>\target\release\oxide-shell.exe). Setting the environment requires it.

.EXAMPLE
PS> .\Install-Oxide.ps1 -WhatIf -Root $env:TEMP\oxide-test -LogDir $env:TEMP\oxide-test\logs

.EXAMPLE
PS> .\Install-Oxide.ps1 -ForkBash C:\src\sill\target\release\bash.exe -SkipBuild

.OUTPUTS
System.Management.Automation.PSCustomObject with Status, Version, ShellPath and Steps.

.NOTES
Requires PowerShell 5.1 or later. When -SillSource is used, the fork commit in
dependency.toml is compared with the checkout HEAD, and a TBD placeholder fails a real
run (under -WhatIf it is reported as a warning).
#>
[CmdletBinding(SupportsShouldProcess = $true, ConfirmImpact = 'High')]
param(
    [switch] $Uninstall,
    [string] $Root,
    [string] $HomeDir = [Environment]::GetFolderPath('UserProfile'),
    [string] $InstallRoot = [Environment]::GetFolderPath('LocalApplicationData'),
    [string] $LogDir,
    [string] $DependencyFile,
    [string] $ForkBash,
    [string] $SillSource,
    [switch] $SkipBuild,
    [string] $ReleaseUrl,
    [switch] $SkipEnvironment,
    [string] $OxideShell
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if ($Root) {
    if (-not $PSBoundParameters.ContainsKey('HomeDir')) { $HomeDir = Join-Path $Root 'home' }
    if (-not $PSBoundParameters.ContainsKey('InstallRoot')) { $InstallRoot = Join-Path $Root 'local' }
}
if (-not $DependencyFile) {
    $DependencyFile = Join-Path $PSScriptRoot '..\..\..\dependencies\sill\dependency.toml'
}
$DependencyFile = [System.IO.Path]::GetFullPath($DependencyFile)
if (-not $LogDir) {
    $LogDir = Join-Path $HomeDir '.oxide\logs'
}
if (-not $OxideShell) {
    $OxideShell = Join-Path $PSScriptRoot '..\..\..\target\release\oxide-shell.exe'
}
$OxideShell = [System.IO.Path]::GetFullPath($OxideShell)
$steps = New-Object System.Collections.Generic.List[string]

function Read-DependencyFile {
    <#
    .SYNOPSIS
    Parses the subset of TOML used by dependency.toml.

    .DESCRIPTION
    Supports [section] headers, key = "value" pairs with optional trailing comments,
    and top-level keys (stored under the empty section name).

    .PARAMETER Path
    The dependency.toml file to read.

    .OUTPUTS
    System.Collections.Hashtable of section name to hashtable of key to value.

    .EXAMPLE
    PS> (Read-DependencyFile -Path $DependencyFile)['release']['sha256']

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
    Appends one installation record to the Oxide installation log.

    .DESCRIPTION
    Writes a JSON Lines record with ts, component, command, outcome and detail to
    <LogDir>\oxide\installation.jsonl. Nothing is written under -WhatIf.

    .PARAMETER Command
    The step or command name.

    .PARAMETER Outcome
    One of ok, skipped, failed, planned.

    .PARAMETER Detail
    Free text. Must not contain secrets or environment dumps.

    .OUTPUTS
    None.

    .EXAMPLE
    PS> Write-OxideRecord -Command 'download' -Outcome 'ok' -Detail 'sha256 verified'

    .NOTES
    Write errors are reported as warnings and never change the install result.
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
            component = 'installation'
            command   = $Command
            outcome   = $Outcome
            detail    = $Detail
        }
        Add-Content -LiteralPath (Join-Path $dir 'installation.jsonl') -Value ($record | ConvertTo-Json -Compress) -Encoding UTF8
    } catch {
        Write-Warning "Could not write installation log: $($_.Exception.Message)"
    }
}

function Get-FileSha256 {
    <#
    .SYNOPSIS
    Returns the lowercase SHA-256 of a file.

    .DESCRIPTION
    Uses Get-FileHash and lowercases the result to match the pin format.

    .PARAMETER Path
    The file to hash.

    .OUTPUTS
    System.String.

    .EXAMPLE
    PS> Get-FileSha256 -Path $zip

    .NOTES
    Throws if the file does not exist.
    #>
    param([Parameter(Mandatory = $true)][string] $Path)
    return (Get-FileHash -Algorithm SHA256 -LiteralPath $Path).Hash.ToLowerInvariant()
}

function Test-LongPathsEnabled {
    <#
    .SYNOPSIS
    Reports whether Windows long paths are enabled.

    .DESCRIPTION
    Reads HKLM FileSystem LongPathsEnabled. Reading the registry changes nothing.

    .OUTPUTS
    System.Boolean.

    .EXAMPLE
    PS> Test-LongPathsEnabled

    .NOTES
    Enabling the setting requires administrator rights and is not done by this script.
    #>
    $value = 0
    try {
        $value = (Get-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\FileSystem' -Name LongPathsEnabled).LongPathsEnabled
    } catch {
        $value = 0
    }
    return ([int]$value -eq 1)
}

function Get-SillVersionOutput {
    <#
    .SYNOPSIS
    Runs bash.exe --version and returns its first line.

    .DESCRIPTION
    Executes the given Sill binary with --version. This runs a program, not a change.

    .PARAMETER BashPath
    Absolute path to bash.exe.

    .OUTPUTS
    System.String.

    .EXAMPLE
    PS> Get-SillVersionOutput -BashPath $bash

    .NOTES
    Throws if the binary cannot run.
    #>
    param([Parameter(Mandatory = $true)][string] $BashPath)
    $output = & $BashPath --version 2>&1
    if ($LASTEXITCODE -ne 0) { throw "$BashPath --version exited with $LASTEXITCODE" }
    return [string]($output | Select-Object -First 1)
}

function Set-UserEnvironmentRecorded {
    <#
    .SYNOPSIS
    Sets a user environment variable after recording its prior value.

    .DESCRIPTION
    Sets the variable with the User scope. The caller writes the backup manifest
    before calling this, so prior values survive an interrupted run.

    .PARAMETER Name
    The variable name.

    .PARAMETER Value
    The value to set.

    .OUTPUTS
    None.

    .EXAMPLE
    PS> Set-UserEnvironmentRecorded -Name 'SILL_TRACE' -Value $trace

    .NOTES
    Honors -WhatIf through ShouldProcess.
    #>
    [CmdletBinding(SupportsShouldProcess = $true)]
    param(
        [Parameter(Mandatory = $true)][string] $Name,
        [Parameter(Mandatory = $true)][string] $Value
    )
    if ($PSCmdlet.ShouldProcess("user environment variable $Name", 'Set')) {
        [Environment]::SetEnvironmentVariable($Name, $Value, 'User')
        Write-OxideRecord -Command "env:$Name" -Outcome 'ok' -Detail 'set'
    }
}

function New-LogLayout {
    <#
    .SYNOPSIS
    Creates the empty runtime log files defined by ADR 0003.

    .DESCRIPTION
    Creates agents/{claude,codex}/{tool-calls,errors}.jsonl, shell/sill/{invocations,
    processes,execution,errors}.jsonl and oxide/{installation,configuration,runtime}.jsonl
    beneath <LogDir>. Existing files are left unchanged.

    .OUTPUTS
    None.

    .EXAMPLE
    PS> New-LogLayout

    .NOTES
    Honors -WhatIf through ShouldProcess.
    #>
    [CmdletBinding(SupportsShouldProcess = $true)]
    param()
    $files = @(
        'agents\claude\tool-calls.jsonl', 'agents\claude\errors.jsonl',
        'agents\codex\tool-calls.jsonl', 'agents\codex\errors.jsonl',
        'shell\sill\invocations.jsonl', 'shell\sill\processes.jsonl',
        'shell\sill\execution.jsonl', 'shell\sill\errors.jsonl',
        'oxide\installation.jsonl', 'oxide\configuration.jsonl', 'oxide\runtime.jsonl'
    )
    if (-not $PSCmdlet.ShouldProcess($LogDir, 'Create log layout')) { return }
    foreach ($relative in $files) {
        $path = Join-Path $LogDir $relative
        if (-not (Test-Path -LiteralPath $path)) {
            New-Item -ItemType Directory -Force -Path (Split-Path -Parent $path) | Out-Null
            New-Item -ItemType File -Path $path | Out-Null
        }
    }
}

function Test-ForkOverlayCurrent {
    <#
    .SYNOPSIS
    Reports whether the fork bash.exe is already overlaid in the install folder.

    .DESCRIPTION
    True only when bash.exe.orig exists, the overlay marker oxide-overlay.json exists, and
    both bash.exe and sh.exe match the SHA-256 recorded in the marker. The upstream
    bash.exe from the zip never satisfies this check. Reading files changes nothing.

    .PARAMETER MarkerPath
    Path of oxide-overlay.json.

    .PARAMETER BashPath
    Path of the installed bash.exe.

    .PARAMETER ShPath
    Path of the installed sh.exe.

    .OUTPUTS
    System.Boolean.

    .EXAMPLE
    PS> Test-ForkOverlayCurrent -MarkerPath $marker -BashPath $bash -ShPath $sh

    .NOTES
    An unreadable marker counts as not overlaid.
    #>
    param(
        [Parameter(Mandatory = $true)][string] $MarkerPath,
        [Parameter(Mandatory = $true)][string] $BashPath,
        [Parameter(Mandatory = $true)][string] $ShPath
    )
    foreach ($path in @($MarkerPath, $BashPath, $ShPath, "$BashPath.orig")) {
        if (-not (Test-Path -LiteralPath $path)) { return $false }
    }
    try {
        $recorded = [string](Get-Content -LiteralPath $MarkerPath -Raw | ConvertFrom-Json).sha256
    } catch {
        return $false
    }
    if (-not $recorded) { return $false }
    return ((Get-FileSha256 -Path $BashPath) -eq $recorded) -and ((Get-FileSha256 -Path $ShPath) -eq $recorded)
}

function Invoke-ClaudeShellValidation {
    <#
    .SYNOPSIS
    Validates bash.exe for CLAUDE_CODE_GIT_BASH_PATH through oxide-shell.

    .DESCRIPTION
    Runs `oxide-shell configure claude --shell <bash.exe> --dry-run --log-dir <LogDir>`
    (spec section 4 step 7). Succeeds only when oxide-shell exits 0 and its JSON
    env.CLAUDE_CODE_GIT_BASH_PATH equals the given path. Returns 'validated', or
    'not-run' when oxide-shell is missing and the caller allowed that. Under -WhatIf
    nothing runs and 'not-run' is returned.

    .PARAMETER BashPath
    The bash.exe that would be configured.

    .PARAMETER AllowMissing
    Returns 'not-run' instead of throwing when oxide-shell is not built.

    .OUTPUTS
    System.String: validated or not-run.

    .EXAMPLE
    PS> Invoke-ClaudeShellValidation -BashPath $bashPath

    .NOTES
    Throws on a non-zero exit, unparsable output or a different env value. Claude Code
    falls back to Git Bash silently on a bad path, so this check is never skipped before
    the environment is set.
    #>
    param(
        [Parameter(Mandatory = $true)][string] $BashPath,
        [switch] $AllowMissing
    )
    if (-not (Test-Path -LiteralPath $OxideShell)) {
        $message = "oxide-shell not found at $OxideShell. Build the workspace (cargo build --release --locked) first."
        if ($WhatIfPreference -or $AllowMissing) {
            Write-Warning "$message Claude shell validation not run."
            Write-OxideRecord -Command 'validate-claude' -Outcome 'skipped' -Detail 'not run: oxide-shell not built'
            return 'not-run'
        }
        Write-OxideRecord -Command 'validate-claude' -Outcome 'failed' -Detail 'oxide-shell not built'
        throw "$message The environment is not set without this validation."
    }
    if ($WhatIfPreference) {
        Write-Warning "WhatIf: would run oxide-shell configure claude --shell $BashPath --dry-run"
        return 'not-run'
    }
    $raw = & $OxideShell configure claude --shell $BashPath --dry-run --log-dir $LogDir
    $exitCode = $LASTEXITCODE
    if ($exitCode -ne 0) {
        Write-OxideRecord -Command 'validate-claude' -Outcome 'failed' -Detail "oxide-shell exit $exitCode"
        throw "oxide-shell configure claude rejected ${BashPath} (exit $exitCode). The environment was not changed."
    }
    $value = $null
    $parsed = $null
    try {
        $parsed = ($raw | Out-String) | ConvertFrom-Json
        $value = [string]$parsed.env.CLAUDE_CODE_GIT_BASH_PATH
    } catch {
        $value = $null
    }
    if ($parsed -and $parsed.PSObject.Properties['warnings']) {
        foreach ($warning in @($parsed.warnings)) {
            if ($warning) { Write-Warning "review needed: oxide-shell warning: $warning" }
        }
    }
    if ($value -ne $BashPath) {
        Write-OxideRecord -Command 'validate-claude' -Outcome 'failed' -Detail 'env value mismatch'
        throw "oxide-shell configure claude returned '$value', expected '$BashPath'. The environment was not changed."
    }
    Write-OxideRecord -Command 'validate-claude' -Outcome 'ok' -Detail $BashPath
    return 'validated'
}

function Invoke-SillUninstall {
    <#
    .SYNOPSIS
    Reverts the last install: environment values and the versioned install folder.

    .DESCRIPTION
    Reads the newest backup manifest under <InstallRoot>\Oxide\backups. For each variable
    still equal to the value Oxide set, restores the prior value (removes it when none
    existed). Variables changed by someone else are left alone and reported.

    .PARAMETER Dependency
    The parsed dependency.toml hashtable.

    .OUTPUTS
    None.

    .EXAMPLE
    PS> Invoke-SillUninstall -Dependency $dep

    .NOTES
    Logs are kept on purpose.
    #>
    [CmdletBinding(SupportsShouldProcess = $true)]
    param([Parameter(Mandatory = $true)][hashtable] $Dependency)

    $backupRoot = Join-Path $InstallRoot 'Oxide\backups'
    $latest = $null
    if (Test-Path -LiteralPath $backupRoot) {
        $latest = Get-ChildItem -LiteralPath $backupRoot -Directory | Sort-Object Name | Select-Object -Last 1
    }
    if ($SkipEnvironment) {
        Write-Verbose '-SkipEnvironment: environment values left unchanged.'
    } elseif ($latest) {
        $manifestPath = Join-Path $latest.FullName 'manifest.json'
        $manifest = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
        foreach ($property in $manifest.env.PSObject.Properties) {
            $name = $property.Name
            $current = [Environment]::GetEnvironmentVariable($name, 'User')
            if ($current -ne $property.Value.ours) {
                Write-Warning "$name changed since install; left unchanged."
                Write-OxideRecord -Command "env:$name" -Outcome 'skipped' -Detail 'changed since install'
                continue
            }
            if ($PSCmdlet.ShouldProcess("user environment variable $name", 'Restore prior value')) {
                [Environment]::SetEnvironmentVariable($name, $property.Value.prior, 'User')
                Write-OxideRecord -Command "env:$name" -Outcome 'ok' -Detail 'restored'
            }
        }
    } else {
        Write-Verbose 'No backup manifest found; environment unchanged.'
    }

    $versionDir = Join-Path $InstallRoot ('Oxide\sill\' + $Dependency['release']['version'])
    if (Test-Path -LiteralPath $versionDir) {
        if ($PSCmdlet.ShouldProcess($versionDir, 'Remove install directory')) {
            Remove-Item -LiteralPath $versionDir -Recurse -Force
            Write-OxideRecord -Command 'remove-install' -Outcome 'ok' -Detail $versionDir
        }
    }
}

# ---- main ----------------------------------------------------------------

$dep = Read-DependencyFile -Path $DependencyFile
$version = $dep['release']['version']
$versionDir = Join-Path $InstallRoot ('Oxide\sill\' + $version)

if ($Uninstall) {
    Invoke-SillUninstall -Dependency $dep
    $steps.Add('uninstall')
    $uninstallStatus = 'uninstalled'
    if ($WhatIfPreference) { $uninstallStatus = 'planned' }
    return [pscustomobject]@{ Status = $uninstallStatus; Version = $version; ShellPath = $null; Steps = $steps.ToArray() }
}

$zipUrl = $dep['release']['url']
if ($ReleaseUrl) { $zipUrl = $ReleaseUrl }
$zipPath = Join-Path $versionDir $dep['release']['asset']
$shellDir = Join-Path $versionDir $dep['release']['shell_dir']
$bashPath = Join-Path $shellDir 'bash.exe'
$shPath = Join-Path $shellDir 'sh.exe'
$overlayMarker = Join-Path $versionDir 'oxide-overlay.json'

if (-not (Test-LongPathsEnabled)) {
    $message = 'Windows long paths are not enabled (HKLM FileSystem LongPathsEnabled is not 1). Enable it as administrator, then rerun.'
    if ($WhatIfPreference) { Write-Warning $message } else { throw $message }
}
$steps.Add('long-paths-checked')

# The fork bash.exe is required (spec section 4 step 5). Fail before any download when no
# source is given and no verified overlay exists: the upstream bash.exe has no exit/trace
# records and reports the same version, so it must never be configured.
$forkSourceGiven = [bool]$ForkBash -or ([bool]$SillSource -and -not $SkipBuild)
$overlayCurrent = Test-ForkOverlayCurrent -MarkerPath $overlayMarker -BashPath $bashPath -ShPath $shPath
if (-not $forkSourceGiven -and -not $overlayCurrent) {
    $message = 'The Oxide fork bash.exe is required: pass -ForkBash <bash.exe>, or -SillSource <checkout> without -SkipBuild. No verified overlay exists in ' + $versionDir + '.'
    if ($WhatIfPreference) {
        Write-Warning $message
    } else {
        Write-OxideRecord -Command 'overlay' -Outcome 'failed' -Detail 'fork bash.exe not given and not overlaid'
        throw $message
    }
}

# 1. Download and verify the upstream zip.
$pin = $dep['release']['sha256']
if (Test-Path -LiteralPath $zipPath) {
    if ((Get-FileSha256 -Path $zipPath) -eq $pin) {
        $steps.Add('download-skipped')
        Write-OxideRecord -Command 'download' -Outcome 'skipped' -Detail 'zip present and verified'
    } else {
        Write-Warning 'Existing zip does not match the pin; re-downloading.'
        if ($PSCmdlet.ShouldProcess($zipPath, 'Delete mismatched zip')) { Remove-Item -LiteralPath $zipPath -Force }
    }
}
if (-not (Test-Path -LiteralPath $zipPath)) {
    if ($PSCmdlet.ShouldProcess($zipUrl, "Download $($dep['release']['asset'])")) {
        New-Item -ItemType Directory -Force -Path $versionDir | Out-Null
        $part = "$zipPath.part"
        Invoke-WebRequest -Uri $zipUrl -OutFile $part -UseBasicParsing
        $actual = Get-FileSha256 -Path $part
        if ($actual -ne $pin) {
            Remove-Item -LiteralPath $part -Force
            Write-OxideRecord -Command 'download' -Outcome 'failed' -Detail 'sha256 mismatch'
            throw "SHA-256 mismatch for $($dep['release']['asset']): expected $pin, got $actual. Partial file deleted."
        }
        Move-Item -LiteralPath $part -Destination $zipPath -Force
        $steps.Add('download')
        Write-OxideRecord -Command 'download' -Outcome 'ok' -Detail 'sha256 verified'
    }
}

# 2. Extract the upstream distribution when missing.
if (-not (Test-Path -LiteralPath $bashPath)) {
    if ($PSCmdlet.ShouldProcess($zipPath, 'Extract')) {
        Expand-Archive -LiteralPath $zipPath -DestinationPath $versionDir -Force
        $steps.Add('extract')
        Write-OxideRecord -Command 'extract' -Outcome 'ok' -Detail $versionDir
    }
} else {
    $steps.Add('extract-skipped')
}

# 3. Overlay the fork bash.exe as bash.exe and sh.exe.
$fork = $ForkBash
if (-not $fork -and $SillSource -and -not $SkipBuild) {
    $build = $dep['build']['command'] -split ' '
    $forkCommit = (& git -C $SillSource rev-parse HEAD).Trim()
    if ($dep['fork']['commit'] -like 'TBD*') {
        if (-not $WhatIfPreference) { throw 'The fork commit in dependency.toml is not pinned (TBD). Pin it before a real install.' }
        Write-Warning 'Fork commit not pinned (TBD); a real install would fail here.'
    } elseif ($forkCommit -ne $dep['fork']['commit']) {
        throw "SillSource HEAD $forkCommit does not match the pinned fork commit $($dep['fork']['commit'])."
    }
    if ($PSCmdlet.ShouldProcess($SillSource, $dep['build']['command'])) {
        Push-Location -LiteralPath $SillSource
        try {
            & $build[0] $build[1..($build.Length - 1)]
            if ($LASTEXITCODE -ne 0) { throw "Build failed with exit $LASTEXITCODE" }
        } finally {
            Pop-Location
        }
        $fork = Join-Path $SillSource $dep['build']['output']
    }
}
if ($fork) {
    if (-not (Test-Path -LiteralPath $fork)) { throw "Fork bash.exe not found: $fork" }
    $forkHash = Get-FileSha256 -Path $fork
    foreach ($target in @($bashPath, $shPath)) {
        $origin = "$target.orig"
        if ((Test-Path -LiteralPath $target) -and -not (Test-Path -LiteralPath $origin)) {
            if ($PSCmdlet.ShouldProcess($target, 'Keep upstream copy')) { Copy-Item -LiteralPath $target -Destination $origin }
        }
        if ((Test-Path -LiteralPath $target) -and ((Get-FileSha256 -Path $target) -eq $forkHash)) {
            $steps.Add("overlay-skipped:$(Split-Path -Leaf $target)")
            continue
        }
        if ($PSCmdlet.ShouldProcess($target, "Overlay fork bash.exe from $fork")) {
            Copy-Item -LiteralPath $fork -Destination $target -Force
            $steps.Add("overlay:$(Split-Path -Leaf $target)")
            Write-OxideRecord -Command 'overlay' -Outcome 'ok' -Detail (Split-Path -Leaf $target)
        }
    }
    if ($PSCmdlet.ShouldProcess($overlayMarker, 'Record overlay SHA-256')) {
        [ordered]@{ sha256 = $forkHash; source = $fork; recorded = [DateTime]::UtcNow.ToString('o') } |
            ConvertTo-Json | Set-Content -LiteralPath $overlayMarker -Encoding UTF8
    }
} elseif ($overlayCurrent) {
    $steps.Add('overlay-verified')
    Write-OxideRecord -Command 'overlay' -Outcome 'skipped' -Detail 'fork overlay present and verified'
}
if (-not $WhatIfPreference -and -not (Test-ForkOverlayCurrent -MarkerPath $overlayMarker -BashPath $bashPath -ShPath $shPath)) {
    Write-OxideRecord -Command 'overlay' -Outcome 'failed' -Detail 'overlay not verified'
    throw "The fork overlay in $shellDir could not be verified against $overlayMarker."
}

# 4. Verify the shell that will be configured.
if (Test-Path -LiteralPath $bashPath) {
    $versionLine = Get-SillVersionOutput -BashPath $bashPath
    if ($versionLine -notmatch ('^sill ' + [regex]::Escape($version) + '\b')) {
        throw "Unexpected version from ${bashPath}: '$versionLine' (expected sill $version)."
    }
    $steps.Add('version-verified')
} else {
    Write-Verbose 'bash.exe not present yet; version verification skipped (WhatIf or dry run).'
}

# 5. Logs, validation and environment.
New-LogLayout
$steps.Add('log-layout')
# Spec section 4 step 7: the environment is set only after oxide-shell validates the path.
$validation = Invoke-ClaudeShellValidation -BashPath $bashPath -AllowMissing:$SkipEnvironment
$steps.Add("claude-validation:$validation")
$traceFile = Join-Path $LogDir 'shell\sill\invocations.jsonl'
$backupDir = Join-Path $InstallRoot ('Oxide\backups\' + [DateTime]::UtcNow.ToString('yyyyMMddTHHmmssfffZ'))
# Record prior values before any change, so -Uninstall can restore them.
$plan = [ordered]@{}
foreach ($pair in @(@('SILL_TRACE', $traceFile), @('CLAUDE_CODE_GIT_BASH_PATH', $bashPath))) {
    $prior = [Environment]::GetEnvironmentVariable($pair[0], 'User')
    if ($SkipEnvironment) {
        Write-OxideRecord -Command "env:$($pair[0])" -Outcome 'skipped' -Detail '-SkipEnvironment'
    } elseif ($prior -ne $pair[1]) {
        $plan[$pair[0]] = @{ prior = $prior; ours = $pair[1] }
    } else {
        Write-OxideRecord -Command "env:$($pair[0])" -Outcome 'skipped' -Detail 'already set'
    }
}
if ($plan.Count -gt 0 -and $PSCmdlet.ShouldProcess($backupDir, 'Write backup manifest')) {
    New-Item -ItemType Directory -Force -Path $backupDir | Out-Null
    [ordered]@{ created = [DateTime]::UtcNow.ToString('o'); env = $plan } |
        ConvertTo-Json -Depth 4 |
        Set-Content -LiteralPath (Join-Path $backupDir 'manifest.json') -Encoding UTF8
    $steps.Add('backup-manifest')
}
foreach ($name in $plan.Keys) {
    Set-UserEnvironmentRecorded -Name $name -Value $plan[$name].ours
}

$status = 'planned'
if (-not $WhatIfPreference) { $status = 'installed' }
[pscustomobject]@{
    Status    = $status
    Version   = $version
    ShellPath = $bashPath
    Steps     = $steps.ToArray()
}
