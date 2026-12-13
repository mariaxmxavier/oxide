#Requires -Version 7.0
<#
.SYNOPSIS
Generates the candidate's locked third-party license-text bundle for every package in Cargo.lock.

.DESCRIPTION
Each package gets license text from one of three sources, recorded per row in THIRD_PARTY_NOTICES.md:
  1. crate source file: a license or notice file shipped in the exact Cargo registry source package.
  2. canonical SPDX: for registry packages that ship no license file, the canonical text of each
     identifier in the declared expression, vendored under docs/verification/spdx and SHA-256 verified.
  3. first-party: the repository LICENSE file, for workspace crates.
The script fails, writing nothing, if any package cannot be resolved. Failures are listed together.
Helper functions live in ThirdPartyNotices.Lib.ps1.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [string] $OutputDirectory,
    [string] $RepoRoot = (Join-Path $PSScriptRoot '..\..'),
    [string] $SpdxDirectory = (Join-Path $PSScriptRoot 'spdx'),
    [string] $HolderEvidencePath = (Join-Path $PSScriptRoot 'notices-holders.json')
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'ThirdPartyNotices.Lib.ps1')

$repoRootFull = [System.IO.Path]::GetFullPath($RepoRoot)
$outputFull = [System.IO.Path]::GetFullPath($OutputDirectory)
$spdxFull = [System.IO.Path]::GetFullPath($SpdxDirectory)

$plan = New-NoticePlan -RepoRoot $repoRootFull -SpdxDirectory $spdxFull -HolderEvidencePath ([System.IO.Path]::GetFullPath($HolderEvidencePath))
foreach ($warning in $plan.Warnings) { Write-Warning $warning }
Write-NoticeBundle -Plan $plan -OutputDirectory $outputFull
Write-Host "Wrote $(Join-Path $outputFull 'THIRD_PARTY_NOTICES.md'): $($plan.PackageCount) locked packages, $($plan.Entries.Count) table rows."
