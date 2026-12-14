<#
.SYNOPSIS
Builds the oxide command from this repository and runs `oxide install`, `oxide status`
or `oxide uninstall`.

.DESCRIPTION
Builds the release CLI and runs it from the repository root. The CLI performs the
operation. For install, the CLI also copies itself to the Oxide bin directory.

Under -WhatIf, install and uninstall run the CLI with --dry-run, which writes nothing.
Status is read-only and runs unchanged. Cargo can still update build artifacts.

.PARAMETER Command
The CLI subcommand to run: install (default), status or uninstall.

.PARAMETER Force
Maps to `oxide install --force`: run every step even when its check is already satisfied.
Only install accepts it; any other command fails before it builds anything.

.PARAMETER Verbose
Common parameter. Maps to `oxide install --verbose`: child command output is shown under
each step. Ignored by status and uninstall.

.PARAMETER WhatIf
Common parameter. Maps to `--dry-run` for install and uninstall: check only, print what
would change.

.PARAMETER HomeDir
Maps to `--home`. Defaults to the user profile. An explicit value disables changes to
the persistent user environment.

.PARAMETER LocalAppData
Maps to `--local-app-data`. Defaults to the local application data directory. An explicit
value disables changes to the persistent user environment.

.EXAMPLE
PS> .\bootstrap\windows\installation\Install-Oxide.ps1 -Verbose -Force

.EXAMPLE
PS> .\bootstrap\windows\installation\Install-Oxide.ps1 -Command status -HomeDir $env:TEMP\x

.EXAMPLE
PS> .\bootstrap\windows\installation\Install-Oxide.ps1 -Command uninstall -WhatIf

.OUTPUTS
The CLI's report. The wrapper returns the exit status from Cargo or the CLI.

.NOTES
Requires PowerShell 7 (`pwsh`) and the Rust toolchain (cargo) on PATH.
#>

#Requires -Version 7.0
[CmdletBinding(SupportsShouldProcess = $true, ConfirmImpact = 'Medium')]
param(
    [ValidateSet('install', 'status', 'uninstall')]
    [string] $Command = 'install',
    [switch] $Force,
    [ValidateNotNullOrEmpty()]
    [string] $HomeDir,
    [ValidateNotNullOrEmpty()]
    [string] $LocalAppData
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false

$repoRoot = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..\..'))

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw 'cargo was not found on PATH. Install the Rust toolchain (rustup) and run this script again.'
}
if ($Force -and $Command -ne 'install') {
    throw "-Force applies only to install, not $Command."
}

$oxideArgs = @($Command)
if ($Command -eq 'install' -and $VerbosePreference -eq 'Continue') { $oxideArgs += '--verbose' }
if ($Force) { $oxideArgs += '--force' }
if ($WhatIfPreference -and $Command -ne 'status') { $oxideArgs += '--dry-run' }
if ($PSBoundParameters.ContainsKey('HomeDir')) {
    $oxideArgs += @('--home', $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($HomeDir))
}
if ($PSBoundParameters.ContainsKey('LocalAppData')) {
    $oxideArgs += @('--local-app-data', $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($LocalAppData))
}

if ($Command -ne 'status' -and -not $WhatIfPreference) {
    $action = if ($Command -eq 'install') { 'Install' } else { 'Uninstall' }
    if (-not $PSCmdlet.ShouldProcess('Oxide shell runtime', $action)) { return }
}

Push-Location $repoRoot
try {
    & cargo +stable run --quiet --release --locked -p oxide -- @oxideArgs
    $exitCode = $LASTEXITCODE
}
finally {
    Pop-Location
}

exit $exitCode
