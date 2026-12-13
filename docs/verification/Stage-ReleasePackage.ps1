#requires -Version 5.1
<#
.SYNOPSIS
Stages the release candidate package from a built target directory into a new, empty folder and
writes SHA-256 sums for every staged file.

.DESCRIPTION
The package is the shipped executables from the release build, the generated third-party notice
bundle and the repository LICENSE. The output folder must not exist, so an earlier package is never
overwritten. Run Test-RetiredNames.ps1 -PackageDirectory on the output to audit it.

Layout of the output folder:
  bin/<executable>      each executable listed in -Executables, copied from -TargetDirectory
  notices/              THIRD_PARTY_NOTICES.md and licenses/<sha256>.txt from -NoticesDirectory
  LICENSE               the repository license
  SHA256SUMS.txt        "<sha256>  <relative path>" for every other staged file

Build the release first with: cargo +stable build --release --locked --workspace

.EXAMPLE
pwsh -NoProfile -File docs/verification/Stage-ReleasePackage.ps1 -OutputDirectory C:\oxide-stage\candidate
#>
[CmdletBinding()]
param(
    [string] $RepoRoot = (Join-Path $PSScriptRoot '..\..'),
    [string] $TargetDirectory = (Join-Path $PSScriptRoot '..\..\target\release'),
    [Parameter(Mandatory)] [string] $OutputDirectory,
    [string] $NoticesDirectory = (Join-Path $PSScriptRoot 'notices'),
    [string[]] $Executables = @('bash.exe', 'sh.exe', 'oxide.exe', 'oxide-shell.exe', 'oxide-codex.exe', 'oxide-brush-engine.exe')
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$outputFull = [System.IO.Path]::GetFullPath($OutputDirectory)
if (Test-Path -LiteralPath $outputFull) {
    throw "Output directory already exists: $outputFull. Choose a new folder so an earlier package is never overwritten."
}
$targetFull = [System.IO.Path]::GetFullPath($TargetDirectory)
$noticesFull = [System.IO.Path]::GetFullPath($NoticesDirectory)
$licenseFull = Join-Path ([System.IO.Path]::GetFullPath($RepoRoot)) 'LICENSE'

$required = @()
foreach ($name in $Executables) { $required += (Join-Path $targetFull $name) }
$required += (Join-Path $noticesFull 'THIRD_PARTY_NOTICES.md')
$required += $licenseFull
$missing = @($required | Where-Object { -not (Test-Path -LiteralPath $_ -PathType Leaf) })
if ($missing.Count -gt 0) {
    throw ("Package inputs are missing; build the release and generate the notices first:`n" + ($missing -join "`n"))
}

New-Item -ItemType Directory -Path $outputFull | Out-Null
try {
    $binDirectory = Join-Path $outputFull 'bin'
    New-Item -ItemType Directory -Path $binDirectory | Out-Null
    foreach ($name in $Executables) { Copy-Item -LiteralPath (Join-Path $targetFull $name) -Destination (Join-Path $binDirectory $name) }

    $noticesOut = Join-Path $outputFull 'notices'
    New-Item -ItemType Directory -Path (Join-Path $noticesOut 'licenses') | Out-Null
    Copy-Item -LiteralPath (Join-Path $noticesFull 'THIRD_PARTY_NOTICES.md') -Destination (Join-Path $noticesOut 'THIRD_PARTY_NOTICES.md')
    $licenseSource = Join-Path $noticesFull 'licenses'
    if (Test-Path -LiteralPath $licenseSource -PathType Container) {
        foreach ($file in @(Get-ChildItem -LiteralPath $licenseSource -File -Filter '*.txt')) {
            Copy-Item -LiteralPath $file.FullName -Destination (Join-Path $noticesOut 'licenses')
        }
    }
    Copy-Item -LiteralPath $licenseFull -Destination (Join-Path $outputFull 'LICENSE')

    $staged = @(Get-ChildItem -LiteralPath $outputFull -Recurse -File | Sort-Object FullName)
    $sums = foreach ($file in $staged) {
        $relative = $file.FullName.Substring($outputFull.Length).TrimStart('\', '/') -replace '\\', '/'
        "$((Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant())  $relative"
    }
    Set-Content -LiteralPath (Join-Path $outputFull 'SHA256SUMS.txt') -Value $sums -Encoding utf8
    Write-Output "Staged $($staged.Count) files into $outputFull. Sums: SHA256SUMS.txt."
}
catch {
    # Remove only the folder this run created, so a failed stage leaves no partial package.
    Remove-Item -LiteralPath $outputFull -Recurse -Force
    throw
}
