#requires -Version 5.1
<#
.SYNOPSIS
Fails when a retired project name, a Sill fork reference or an agent repository pin appears in a
shipped product path or in an extracted release package without a reviewed allow-list entry.

.DESCRIPTION
Source scope: cli/, runtime/, integrations/, bootstrap/ (excluding target/), Cargo.toml, Cargo.lock,
rust-toolchain.toml, README.md and index.md. Excluded by design: docs/superpowers/ (spec and plan
history), docs/verification/ (this audit and its evidence), TODO.md (task list) and target/.

Package scope (-PackageDirectory): every file of an extracted release package. NUL bytes are removed
before matching, so UTF-16 strings are found. A binary file (one containing a NUL byte) is scanned
as runs of six or more printable characters, so machine-code noise does not match; its line numbers
are not meaningful. Text files are scanned line by line.

Each hit is counted per (scope, path, pattern). The count must equal the count recorded in
retired-names.allowlist.json, where every entry carries a reason and an owner. The audit fails for
an unlisted hit, for a count above the reviewed count, and for an entry whose count is no longer
reached, so the allow-list cannot go stale. Count-based entries cannot tell two different hits in
the same file apart; a reviewer must re-check the reason when a count changes.

Exit code 0 means every hit is reviewed. Exit code 1 means at least one finding is unreviewed.

.EXAMPLE
pwsh -NoProfile -File docs/verification/Test-RetiredNames.ps1
pwsh -NoProfile -File docs/verification/Test-RetiredNames.ps1 -PackageDirectory C:\oxide-stage\package
#>
[CmdletBinding()]
param(
    [string] $RepoRoot = (Join-Path $PSScriptRoot '..\..'),
    [string] $AllowListPath = (Join-Path $PSScriptRoot 'retired-names.allowlist.json'),
    [string] $PackageDirectory
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$script:Patterns = @(
    [pscustomobject]@{ Id = 'xavier-cli'; Regex = '(?i)xavier[-_ ]?cli' }
    [pscustomobject]@{ Id = 'rus'; Regex = '(?i)(?<![a-z])rus(?![a-z])' }
    [pscustomobject]@{ Id = 'orca'; Regex = '(?i)(?<![a-z])orca(?![a-z])' }
    [pscustomobject]@{ Id = 'sill'; Regex = '(?i)(?<![a-z])sill' }
    [pscustomobject]@{ Id = 'rtk'; Regex = '(?i)(?<![a-z])rtk(?![a-z])' }
    [pscustomobject]@{ Id = 'fork-author'; Regex = '(?i)lemonadesaltbagel' }
    [pscustomobject]@{ Id = 'agent-repo-pin'; Regex = '(?i)github\.com/[^\s"''`]+/(codex|sill)' }
    [pscustomobject]@{ Id = 'codex-fork-checkout'; Regex = '(?i)codex.*\b(fork|repositor(y|ies)|checkout)\b|\b(fork|repositor(y|ies)|checkout)\b.*codex' }
)

function Get-RelativePath {
    param([string] $Root, [string] $Full)
    $rootFull = [System.IO.Path]::GetFullPath($Root).TrimEnd('\', '/')
    $fullPath = [System.IO.Path]::GetFullPath($Full)
    return $fullPath.Substring($rootFull.Length).TrimStart('\', '/') -replace '\\', '/'
}

function Add-TextHits {
    param(
        [System.Collections.Generic.List[object]] $Hits,
        [string] $Scope,
        [string] $RelativePath,
        [string] $Text
    )
    $lineNumber = 0
    foreach ($line in ($Text -split "`n")) {
        $lineNumber++
        foreach ($pattern in $script:Patterns) {
            foreach ($match in [regex]::Matches($line, $pattern.Regex)) {
                $Hits.Add([pscustomobject]@{
                        Scope = $Scope; Path = $RelativePath; Line = $lineNumber
                        Pattern = $pattern.Id; Text = $match.Value.Trim()
                    })
            }
        }
    }
}

function Get-SourceFiles {
    param([string] $Root)
    $files = [System.Collections.Generic.List[string]]::new()
    foreach ($directory in @('cli', 'runtime', 'integrations', 'bootstrap')) {
        $path = Join-Path $Root $directory
        if (-not (Test-Path -LiteralPath $path -PathType Container)) { continue }
        foreach ($file in (Get-ChildItem -LiteralPath $path -Recurse -File)) {
            if ($file.FullName -notmatch '[\\/]target[\\/]') { $files.Add($file.FullName) }
        }
    }
    foreach ($name in @('Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml', 'README.md', 'index.md')) {
        $path = Join-Path $Root $name
        if (Test-Path -LiteralPath $path -PathType Leaf) { $files.Add($path) }
    }
    return $files.ToArray()
}

function Get-PackageHits {
    param([System.Collections.Generic.List[object]] $Hits, [string] $Root)
    $latin1 = [System.Text.Encoding]::GetEncoding(28591)
    foreach ($file in (Get-ChildItem -LiteralPath $Root -Recurse -File)) {
        $bytes = [System.IO.File]::ReadAllBytes($file.FullName)
        $isBinary = [System.Array]::IndexOf($bytes, [byte]0) -ge 0
        $text = $latin1.GetString($bytes).Replace([string][char]0, '')
        if ($isBinary) {
            # Binaries: scan printable runs of six or more characters, so machine-code noise cannot match.
            $runs = @([regex]::Matches($text, '[\x20-\x7E]{6,}') | ForEach-Object { $_.Value })
            $text = $runs -join "`n"
        }
        Add-TextHits -Hits $Hits -Scope 'package' -RelativePath (Get-RelativePath -Root $Root -Full $file.FullName) -Text $text
    }
}

function Read-AllowList {
    param([string] $Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { throw "Allow-list not found: $Path" }
    $document = Get-Content -LiteralPath $Path -Raw | ConvertFrom-Json
    $problems = [System.Collections.Generic.List[string]]::new()
    foreach ($entry in @($document.entries)) {
        foreach ($field in 'scope', 'path', 'pattern', 'count', 'reason', 'owner') {
            if ($null -eq $entry.$field -or ([string]$entry.$field).Trim() -eq '') {
                $problems.Add("allow-list entry for '$($entry.path)' lacks '$field'.")
            }
        }
        if ($entry.pattern -and -not ($script:Patterns.Id -ccontains [string]$entry.pattern)) {
            $problems.Add("allow-list entry for '$($entry.path)' names unknown pattern '$($entry.pattern)'.")
        }
    }
    if ($problems.Count -gt 0) { throw ("Invalid allow-list:`n" + ($problems -join "`n")) }
    return @($document.entries)
}

$repoRootFull = [System.IO.Path]::GetFullPath($RepoRoot)
$hits = [System.Collections.Generic.List[object]]::new()

foreach ($file in (Get-SourceFiles -Root $repoRootFull)) {
    $text = [System.IO.File]::ReadAllText($file, [System.Text.Encoding]::UTF8)
    Add-TextHits -Hits $hits -Scope 'source' -RelativePath (Get-RelativePath -Root $repoRootFull -Full $file) -Text $text
}

$packageFileCount = 0
if ($PackageDirectory) {
    if (-not (Test-Path -LiteralPath $PackageDirectory -PathType Container)) { throw "Package directory not found: $PackageDirectory" }
    $packageFullPath = [System.IO.Path]::GetFullPath($PackageDirectory)
    $packageFileCount = @(Get-ChildItem -LiteralPath $packageFullPath -Recurse -File).Count
    if ($packageFileCount -eq 0) { throw "Package directory is empty: $packageFullPath" }
    Get-PackageHits -Hits $hits -Root $packageFullPath
}

$allowed = Read-AllowList -Path $AllowListPath
$allowedByKey = @{}
foreach ($entry in $allowed) {
    $key = "$($entry.scope)|$($entry.path)|$($entry.pattern)"
    if ($allowedByKey.ContainsKey($key)) { throw "Duplicate allow-list entry: $key" }
    $allowedByKey[$key] = $entry
}

$actual = @{}
foreach ($hit in $hits) {
    $key = "$($hit.Scope)|$($hit.Path)|$($hit.Pattern)"
    if ($actual.ContainsKey($key)) { $actual[$key]++ } else { $actual[$key] = 1 }
}

$findings = [System.Collections.Generic.List[string]]::new()
$report = [System.Collections.Generic.List[object]]::new()
foreach ($key in ($actual.Keys | Sort-Object)) {
    $parts = $key -split '\|', 3
    $count = [int]$actual[$key]
    $entry = $allowedByKey[$key]
    if ($null -eq $entry) {
        $findings.Add("UNLISTED ${key}: $count hit(s). Review it and add an allow-list entry, or remove the name.")
        $disposition = 'UNLISTED'
    }
    elseif ($count -gt [int]$entry.count) {
        $findings.Add("UNLISTED ${key}: $count hit(s), but only $($entry.count) reviewed.")
        $disposition = 'UNLISTED'
    }
    elseif ($count -lt [int]$entry.count) {
        $findings.Add("STALE ${key}: allow-list records $($entry.count) hit(s), found $count. Update the entry.")
        $disposition = 'STALE'
    }
    else { $disposition = 'allowed' }
    $report.Add([pscustomobject]@{ Scope = $parts[0]; Path = $parts[1]; Pattern = $parts[2]; Count = $count; Disposition = $disposition })
}
foreach ($key in ($allowedByKey.Keys | Sort-Object)) {
    # Package entries are checked only when a package directory is audited.
    $skip = (-not $PackageDirectory) -and ($key -like 'package|*')
    if (-not $actual.ContainsKey($key) -and -not $skip) {
        $findings.Add("STALE ${key}: allow-list records $($allowedByKey[$key].count) hit(s), found 0. Remove the entry.")
    }
}

$report | Format-Table -AutoSize | Out-String | Write-Output
"Scanned $(@(Get-SourceFiles -Root $repoRootFull).Count) source files$(if ($PackageDirectory) { " and $packageFileCount package files" }): $($hits.Count) hit(s), $($report.Count) reviewed key(s)."

if ($findings.Count -gt 0) {
    $findings | ForEach-Object { Write-Output $_ }
    Write-Output "Retired-name audit FAILED: $($findings.Count) finding(s)."
    exit 1
}
Write-Output 'Retired-name audit passed: every hit has a reviewed allow-list entry.'
exit 0
