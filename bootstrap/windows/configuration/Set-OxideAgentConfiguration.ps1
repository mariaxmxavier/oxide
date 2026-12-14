#Requires -Version 7.0
<#
.SYNOPSIS
Configures Claude Code and Codex to use Oxide's Brush Bash runtime.

.DESCRIPTION
Delegates configuration and verification to oxide-shell. The helper defaults
to .oxide\bin under HomeDir, and Bash comes from the active installed release.
Use -WhatIf to preview configuration. Use oxide uninstall to remove the
runtime and restore the user environment.

.PARAMETER HomeDir
Base directory for Oxide and Claude Code configuration. Defaults to the user profile.

.PARAMETER InstallRoot
Optional root containing Oxide\bin. Use ShellPath and OxideShell to override
individual executable paths.

.PARAMETER Uninstall
Shows the command that handles runtime removal and environment restoration.
#>
[CmdletBinding(SupportsShouldProcess = $true, ConfirmImpact = 'Medium')]
param(
    [ValidateSet('claude', 'codex', 'both')]
    [string] $Agent = 'both',
    [switch] $Uninstall,
    [string] $HomeDir = $env:USERPROFILE,
    [string] $CodexHome,
    [string] $InstallRoot,
    [string] $ShellPath,
    [string] $OxideShell,
    [string] $LogDir
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
if ($Uninstall) {
    Write-Output 'Run oxide uninstall to remove the runtime and restore the saved user environment.'
    return
}
if (-not $HomeDir) { $HomeDir = [Environment]::GetFolderPath('UserProfile') }
$HomeDir = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($HomeDir)
if (-not $CodexHome) {
    $CodexHome = if (-not $PSBoundParameters.ContainsKey('HomeDir') -and $env:CODEX_HOME) {
        $env:CODEX_HOME
    } else {
        Join-Path $HomeDir '.codex'
    }
}
if (-not $LogDir) { $LogDir = Join-Path $HomeDir '.oxide\logs' }
$binDir = if ($InstallRoot) { Join-Path $InstallRoot 'Oxide\bin' } else { Join-Path $HomeDir '.oxide\bin' }
if (-not $OxideShell) { $OxideShell = Join-Path $binDir 'oxide-shell.exe' }
$OxideShell = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OxideShell)

if (-not (Test-Path -LiteralPath $OxideShell -PathType Leaf)) {
    if ($WhatIfPreference) {
        Write-Output "Would configure $Agent after oxide-shell is installed."
        return
    }
    throw "oxide-shell.exe not found at $OxideShell. Run oxide install first."
}
if (-not $ShellPath) {
    if ($InstallRoot) {
        $ShellPath = Join-Path $binDir 'bash.exe'
    } else {
        $recordPath = Join-Path $HomeDir '.oxide\install.json'
        if (-not (Test-Path -LiteralPath $recordPath -PathType Leaf)) {
            if ($WhatIfPreference) {
                Write-Output "Would configure $Agent after an Oxide shell release is active."
                return
            }
            throw "Oxide installation record not found at $recordPath. Run oxide install first."
        }
        $record = Get-Content -LiteralPath $recordPath -Raw | ConvertFrom-Json
        # The CLI record holds the active release as an object: { schema, active: { id, files }, environment }.
        $activeId = $null
        $active = $record.PSObject.Properties['active']
        if ($active -and $active.Value -and $active.Value.PSObject.Properties['id']) {
            $activeId = $active.Value.id
        }
        if ($activeId -isnot [string] -or $activeId -cnotmatch '^oxide-[0-9A-Fa-f]{16}\z') {
            if ($WhatIfPreference) {
                Write-Output "Would configure $Agent after an Oxide shell release is active."
                return
            }
            throw "No valid active Oxide shell release in $recordPath. Run oxide install first."
        }
        $ShellPath = Join-Path $HomeDir ".oxide\releases\$activeId\bin\bash.exe"
    }
}
$ShellPath = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($ShellPath)
if (-not (Test-Path -LiteralPath $ShellPath -PathType Leaf)) {
    if ($WhatIfPreference) {
        Write-Output "Would configure $Agent to use $ShellPath after the runtime is installed."
        return
    }
    throw "Oxide shell (bash.exe) not found at $ShellPath. Run oxide install first."
}

$CodexHome = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($CodexHome)
$LogDir = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($LogDir)
$commonArgs = @('--shell', $ShellPath, '--log-dir', $LogDir)
$configArgs = $commonArgs
if ($WhatIfPreference) { $configArgs += @('--dry-run', '--no-log') }

$previousProfile = $env:USERPROFILE
$previousTracePath = $env:OXIDE_TRACE_PATH
try {
    # oxide-shell uses USERPROFILE to resolve the Claude settings directory.
    $env:USERPROFILE = $HomeDir
    if ($WhatIfPreference) {
        # The version probe runs Bash even in a configuration preview.
        $env:OXIDE_TRACE_PATH = $null
    }

    if ($Agent -in @('claude', 'both') -and ($WhatIfPreference -or $PSCmdlet.ShouldProcess($HomeDir, 'Configure Claude Code for Oxide shell'))) {
        & $OxideShell configure claude @configArgs
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
    if ($Agent -in @('codex', 'both') -and ($WhatIfPreference -or $PSCmdlet.ShouldProcess($CodexHome, 'Configure Codex for Oxide shell'))) {
        & $OxideShell configure codex @configArgs --codex-home $CodexHome
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
    if (-not $WhatIfPreference -and $PSCmdlet.ShouldProcess($ShellPath, 'Verify Oxide Brush Bash runtime')) {
        & $OxideShell verify @commonArgs
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
}
finally {
    $env:USERPROFILE = $previousProfile
    if ($WhatIfPreference) { $env:OXIDE_TRACE_PATH = $previousTracePath }
}
