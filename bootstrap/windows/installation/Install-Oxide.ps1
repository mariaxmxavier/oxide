<#
.SYNOPSIS
Builds the oxide command from this repository and runs `oxide install`.

.DESCRIPTION
Thin bootstrap. All installation logic lives in the `oxide` binary (cli/). This script:

1. Checks that cargo is on PATH.
2. Installs the binary with `cargo install --path cli --locked --root %USERPROFILE%\.oxide`,
   so it lands in %USERPROFILE%\.oxide\bin.
3. Runs `oxide install` from the repository root, mapping the parameters below to flags.

Under -WhatIf, step 2 is replaced by `cargo run -p oxide`, which builds into the repository
target folder only, and the install runs with --dry-run (nothing is written under
%USERPROFILE%\.oxide or the user environment).

Sign in to Git, Claude Code and Codex before running this script. Oxide never logs in and
never handles credentials.

.PARAMETER Force
Maps to `oxide install --force`: run every step even when its check is already satisfied.

.PARAMETER Verbose
Common parameter. Maps to `oxide install --verbose`: child command output is shown under
each step.

.PARAMETER WhatIf
Common parameter. Maps to `oxide install --dry-run`: check only, print what would change.

.EXAMPLE
PS> .\bootstrap\windows\installation\Install-Oxide.ps1 -Verbose -Force

.EXAMPLE
PS> .\bootstrap\windows\installation\Install-Oxide.ps1 -WhatIf

.OUTPUTS
None. The exit code is the exit code of `oxide install`: 0 ok, 1 a step failed, 2 usage error.

.NOTES
Requires PowerShell 5.1 or later and the Rust toolchain (cargo) on PATH.
#>
[CmdletBinding(SupportsShouldProcess = $true, ConfirmImpact = 'Medium')]
param(
    [switch] $Force
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$repoRoot = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..\..'))
$oxideHome = Join-Path ([Environment]::GetFolderPath('UserProfile')) '.oxide'

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw 'cargo was not found on PATH. Install the Rust toolchain (rustup) and run this script again.'
}

$oxideArgs = @('install')
if ($VerbosePreference -eq 'Continue') { $oxideArgs += '--verbose' }
if ($Force) { $oxideArgs += '--force' }
if ($WhatIfPreference) { $oxideArgs += '--dry-run' }

Push-Location $repoRoot
try {
    if ($WhatIfPreference) {
        & cargo run --locked -p oxide -- @oxideArgs
    }
    else {
        & cargo install --path cli --locked --root $oxideHome
        if ($LASTEXITCODE -ne 0) {
            throw "cargo install failed with exit code $LASTEXITCODE."
        }
        & (Join-Path $oxideHome 'bin\oxide.exe') @oxideArgs
    }
    $exitCode = $LASTEXITCODE
}
finally {
    Pop-Location
}

exit $exitCode
