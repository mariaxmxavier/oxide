#Requires -Version 7.0
# Library for Write-ThirdPartyNotices.ps1. Dot-source it; it defines functions only.
# Every package in Cargo.lock must resolve to license text. All failures are collected
# during planning, and nothing is written unless the whole plan is complete.

Set-StrictMode -Version Latest

function Get-NormalizedSha256 {
    <#
    .SYNOPSIS
    SHA-256 of a text file with CRLF normalized to LF, so checkout line endings do not change the hash.
    #>
    param([Parameter(Mandatory)][string] $Path)
    $text = [System.IO.File]::ReadAllText($Path, [System.Text.Encoding]::UTF8) -replace "`r`n", "`n"
    $bytes = [System.Text.Encoding]::UTF8.GetBytes($text)
    $hash = [System.Security.Cryptography.SHA256]::HashData($bytes)
    return ([System.BitConverter]::ToString($hash) -replace '-', '').ToLowerInvariant()
}

function Read-CargoLockPackages {
    <#
    .SYNOPSIS
    Parses name, version and source for every [[package]] entry in Cargo.lock text.
    #>
    param([Parameter(Mandatory)][string] $LockText)
    $packages = [System.Collections.Generic.List[object]]::new()
    $current = $null
    foreach ($line in ($LockText -split "`r?`n")) {
        if ($line -eq '[[package]]') {
            if ($null -ne $current) { $packages.Add([pscustomobject]$current) }
            $current = @{ name = $null; version = $null; source = $null }
            continue
        }
        if ($null -eq $current) { continue }
        if ($line -match '^name = "([^"]+)"$') { $current.name = $Matches[1] }
        elseif ($line -match '^version = "([^"]+)"$') { $current.version = $Matches[1] }
        elseif ($line -match '^source = "([^"]+)"$') { $current.source = $Matches[1] }
    }
    if ($null -ne $current) { $packages.Add([pscustomobject]$current) }
    foreach ($package in $packages) {
        if (-not $package.name -or -not $package.version) {
            throw 'Cargo.lock contains a [[package]] entry without a name or version.'
        }
    }
    return $packages.ToArray()
}

function Get-SpdxLicenseIds {
    <#
    .SYNOPSIS
    Returns the license identifiers named by a declared expression. Handles OR/AND, parentheses,
    legacy "/" separators, and WITH exceptions (the exception id is not a license id and is skipped).
    #>
    param([Parameter(Mandatory)][AllowEmptyString()][string] $Expression)
    $normalized = ($Expression -replace '[()]', ' ') -replace '/', ' OR '
    $tokens = @($normalized -split '\s+' | Where-Object { $_ })
    $ids = [System.Collections.Generic.List[string]]::new()
    $skipNext = $false
    foreach ($token in $tokens) {
        if ($skipNext) { $skipNext = $false; continue }
        if ($token -ceq 'AND' -or $token -ceq 'OR') { continue }
        if ($token -ceq 'WITH') { $skipNext = $true; continue }
        if (-not $ids.Contains($token)) { $ids.Add($token) }
    }
    if ($ids.Count -eq 0) { throw "License expression '$Expression' names no license identifier." }
    return $ids.ToArray()
}

function Read-SpdxManifest {
    <#
    .SYNOPSIS
    Loads the vendored SPDX manifest (revision plus per-identifier file and SHA-256).
    #>
    param([Parameter(Mandatory)][string] $SpdxDirectory)
    $manifestPath = Join-Path $SpdxDirectory 'manifest.json'
    if (-not (Test-Path -LiteralPath $manifestPath -PathType Leaf)) {
        throw "Vendored SPDX manifest is missing: $manifestPath"
    }
    return Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json -AsHashtable
}

function Get-VerifiedSpdxText {
    <#
    .SYNOPSIS
    Returns the vendored canonical text for one SPDX identifier after verifying its SHA-256.
    #>
    param(
        [Parameter(Mandatory)] $Manifest,
        [Parameter(Mandatory)][string] $SpdxDirectory,
        [Parameter(Mandatory)][string] $Id
    )
    if (-not $Manifest.licenses.ContainsKey($Id)) {
        throw "No vendored canonical SPDX text for '$Id'."
    }
    $entry = $Manifest.licenses[$Id]
    $path = Join-Path $SpdxDirectory $entry.file
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw "Vendored SPDX text for '$Id' is missing: $path"
    }
    $actual = Get-NormalizedSha256 -Path $path
    if ($actual -ne $entry.sha256) {
        throw "Vendored SPDX text for '$Id' failed SHA-256 verification (expected $($entry.sha256), got $actual)."
    }
    return [pscustomobject]@{ Id = $Id; Path = $path; Revision = [string]$Manifest.revision }
}

function Get-CrateLicenseFiles {
    <#
    .SYNOPSIS
    License or notice files shipped inside a Cargo registry source package, in stable order.
    #>
    param([Parameter(Mandatory)][string] $PackageRoot)
    $files = @(Get-ChildItem -LiteralPath $PackageRoot -Recurse -File -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -match '^(?i)(license|licence|copying|notice)(?:$|[._-])' } |
        Sort-Object FullName)
    return $files
}

function Get-TextBytesSha256 {
    <#
    .SYNOPSIS
    SHA-256 of generated notice text, encoded as UTF-8 without a byte order mark.
    #>
    param([Parameter(Mandatory)][string] $Text)
    $hash = [System.Security.Cryptography.SHA256]::HashData([System.Text.Encoding]::UTF8.GetBytes($Text))
    return ([System.BitConverter]::ToString($hash) -replace '-', '').ToLowerInvariant()
}

function Get-EntryContent {
    <#
    .SYNOPSIS
    Generated text of a plan entry, or $null when the entry is a copy of a source file.
    #>
    param([Parameter(Mandatory)] $Entry)
    if ($Entry.PSObject.Properties['Content']) { return $Entry.Content }
    return $null
}

function Read-HolderEvidence {
    <#
    .SYNOPSIS
    Loads the reviewed holder evidence file, keyed by "name version id". Returns an empty map when no path is given.
    Each entry names a registry source file and the copyright lines that must appear in it verbatim.
    #>
    param([string] $Path)
    $map = @{}
    if (-not $Path) { return $map }
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { throw "Holder evidence file is missing: $Path" }
    $document = Get-Content -LiteralPath $Path -Raw | ConvertFrom-Json
    foreach ($item in @($document.holders)) {
        $key = "$($item.package) $($item.version) $($item.id)"
        if ($map.ContainsKey($key)) { throw "Duplicate holder evidence: $key" }
        if (-not $item.file -or @($item.lines).Count -eq 0) { throw "Holder evidence for $key names no file or no lines." }
        $map[$key] = [pscustomobject]@{ File = [string]$item.file; Lines = [string[]]@($item.lines) }
    }
    return $map
}

function New-HolderNoticeText {
    <#
    .SYNOPSIS
    Replaces the placeholder copyright line of a canonical MIT text with holder lines that appear verbatim in the
    package's registry source. Throws when the file is outside the package or a line is not found. Never invents a holder.
    #>
    param(
        [Parameter(Mandatory)][string] $SpdxPath,
        [Parameter(Mandatory)] $Evidence,
        [Parameter(Mandatory)][string] $PackageRoot
    )
    $packageFull = [System.IO.Path]::GetFullPath($PackageRoot).TrimEnd('\', '/') + [System.IO.Path]::DirectorySeparatorChar
    $crateFile = [System.IO.Path]::GetFullPath((Join-Path $PackageRoot $Evidence.File))
    if (-not $crateFile.StartsWith($packageFull, [System.StringComparison]::OrdinalIgnoreCase)) {
        throw "holder evidence file is outside the package source: $($Evidence.File)"
    }
    if (-not (Test-Path -LiteralPath $crateFile -PathType Leaf)) {
        throw "holder evidence file is missing from the registry source: $($Evidence.File)"
    }
    $crateText = [System.IO.File]::ReadAllText($crateFile, [System.Text.Encoding]::UTF8) -replace "`r`n", "`n"
    foreach ($line in $Evidence.Lines) {
        if (-not $crateText.Contains($line)) { throw "holder line not found verbatim in $($Evidence.File): $line" }
    }
    $spdxText = [System.IO.File]::ReadAllText($SpdxPath, [System.Text.Encoding]::UTF8) -replace "`r`n", "`n"
    $placeholder = 'Copyright (c) <year> <copyright holders>'
    $placeholderCount = ([regex]::Matches($spdxText, [regex]::Escape($placeholder))).Count
    if ($placeholderCount -ne 1) {
        throw "canonical MIT text must contain the placeholder line exactly once (found $placeholderCount): $SpdxPath"
    }
    return $spdxText.Replace($placeholder, ($Evidence.Lines -join "`n"))
}

function New-NoticePlan {
    <#
    .SYNOPSIS
    Builds the complete, validated list of license texts for every Cargo.lock package.
    Throws one error listing every package that cannot be resolved. Writes nothing.
    #>
    param(
        [Parameter(Mandatory)][string] $RepoRoot,
        [Parameter(Mandatory)][string] $SpdxDirectory,
        [string] $HolderEvidencePath
    )
    $holderEvidence = Read-HolderEvidence -Path $HolderEvidencePath
    $usedHolderKeys = @{}
    $lockPath = Join-Path $RepoRoot 'Cargo.lock'
    if (-not (Test-Path -LiteralPath $lockPath -PathType Leaf)) { throw "Cargo.lock not found at $lockPath." }
    $lockText = [System.IO.File]::ReadAllText($lockPath)
    $lockPackages = @(Read-CargoLockPackages -LockText $lockText)
    if ($lockPackages.Count -eq 0) { throw 'Cargo.lock contains no packages.' }

    $metadataText = & cargo metadata --format-version 1 --locked --manifest-path (Join-Path $RepoRoot 'Cargo.toml')
    if ($LASTEXITCODE -ne 0) { throw "cargo metadata failed with exit code $LASTEXITCODE." }
    $metadata = ($metadataText -join "`n") | ConvertFrom-Json -AsHashtable

    $byKey = @{}
    foreach ($package in $metadata.packages) {
        $source = if ($package.source) { [string]$package.source } else { '' }
        $byKey["$($package.name) $($package.version) $source"] = $package
    }

    $errors = [System.Collections.Generic.List[string]]::new()
    $warnings = [System.Collections.Generic.List[string]]::new()
    $lockKeys = @{}
    foreach ($lockPackage in $lockPackages) {
        $source = if ($lockPackage.source) { [string]$lockPackage.source } else { '' }
        $key = "$($lockPackage.name) $($lockPackage.version) $source"
        if ($lockKeys.ContainsKey($key)) { $errors.Add("duplicate Cargo.lock entry: $key"); continue }
        $lockKeys[$key] = $true
        if (-not $byKey.ContainsKey($key)) { $errors.Add("Cargo.lock package is absent from cargo metadata: $key") }
    }
    if ($byKey.Count -ne $lockKeys.Count) {
        $errors.Add("cargo metadata lists $($byKey.Count) packages but Cargo.lock lists $($lockKeys.Count).")
    }

    $manifest = Read-SpdxManifest -SpdxDirectory $SpdxDirectory
    $entries = [System.Collections.Generic.List[object]]::new()

    foreach ($lockPackage in ($lockPackages | Sort-Object name, version)) {
        $source = if ($lockPackage.source) { [string]$lockPackage.source } else { '' }
        $key = "$($lockPackage.name) $($lockPackage.version) $source"
        if (-not $byKey.ContainsKey($key)) { continue }
        $metaPackage = $byKey[$key]
        $label = "$($lockPackage.name) $($lockPackage.version)"
        $declared = if ($metaPackage.license) { [string]$metaPackage.license } else { '' }
        try {
            $vendorRoot = [System.IO.Path]::GetFullPath((Join-Path $RepoRoot 'vendor')).TrimEnd('\', '/') + [System.IO.Path]::DirectorySeparatorChar
            $localRoot = if ($lockPackage.source) { '' } else { [System.IO.Path]::GetFullPath((Split-Path -Parent ([string]$metaPackage.manifest_path))) }
            if (-not $lockPackage.source -and $localRoot.StartsWith($vendorRoot, [System.StringComparison]::OrdinalIgnoreCase)) {
                # Vendored, path-patched third-party crate: its own LICENSE file is its text, not the repository LICENSE.
                $vendoredFiles = @(Get-ChildItem -LiteralPath $localRoot -File |
                    Where-Object { $_.Name -match '^(?i)(license|licence|copying)(?:$|[._-])' } | Sort-Object Name)
                if ($vendoredFiles.Count -eq 0) { throw 'vendored crate ships no LICENSE file.' }
                foreach ($file in $vendoredFiles) {
                    $entries.Add([pscustomobject]@{
                        Package = $lockPackage.name; Version = $lockPackage.version; Origin = 'vendored'
                        Declared = $declared; TextSource = 'vendored crate LICENSE'
                        SourcePath = $file.FullName; SourceFile = "vendor/$($lockPackage.name)/$($file.Name)"; Placeholders = $false
                    })
                }
            }
            elseif (-not $lockPackage.source) {
                # First-party workspace crate: the repository LICENSE file is its text.
                $repoLicense = Join-Path $RepoRoot 'LICENSE'
                if (-not (Test-Path -LiteralPath $repoLicense -PathType Leaf)) {
                    throw 'first-party crate has no repository LICENSE file.'
                }
                $entries.Add([pscustomobject]@{
                    Package = $lockPackage.name; Version = $lockPackage.version; Origin = 'first-party'
                    Declared = $declared; TextSource = 'repository LICENSE (first-party)'
                    SourcePath = $repoLicense; SourceFile = 'LICENSE'; Placeholders = $false
                })
            }
            elseif ($lockPackage.source.StartsWith('registry+')) {
                $packageRoot = Split-Path -Parent ([string]$metaPackage.manifest_path)
                $crateFiles = @(Get-CrateLicenseFiles -PackageRoot $packageRoot)
                if ($crateFiles.Count -gt 0) {
                    foreach ($file in $crateFiles) {
                        $relative = $file.FullName.Substring($packageRoot.Length).TrimStart('\', '/') -replace '\\', '/'
                        $entries.Add([pscustomobject]@{
                            Package = $lockPackage.name; Version = $lockPackage.version; Origin = 'registry'
                            Declared = $declared; TextSource = 'crate source file'
                            SourcePath = $file.FullName; SourceFile = $relative; Placeholders = $false
                        })
                    }
                }
                else {
                    if (-not $declared) { throw 'no license file and no declared license expression.' }
                    foreach ($id in (Get-SpdxLicenseIds -Expression $declared)) {
                        $spdx = Get-VerifiedSpdxText -Manifest $manifest -SpdxDirectory $SpdxDirectory -Id $id
                        $isPlaceholder = ($id -in 'MIT', 'MIT-0', 'BSD-2-Clause', 'BSD-3-Clause', 'ISC')
                        $holderKey = "$($lockPackage.name) $($lockPackage.version) $id"
                        if ($isPlaceholder -and $holderEvidence.ContainsKey($holderKey)) {
                            # The holder line comes only from the registry source, and only if it is found there verbatim.
                            $evidence = $holderEvidence[$holderKey]
                            $usedHolderKeys[$holderKey] = $true
                            $entries.Add([pscustomobject]@{
                                Package = $lockPackage.name; Version = $lockPackage.version; Origin = 'registry'
                                Declared = $declared; TextSource = "canonical SPDX $id, holder line from crate source"
                                SourcePath = $spdx.Path; SourceFile = "spdx/$id.txt; holder lines from $($evidence.File)"
                                Placeholders = $false
                                Content = (New-HolderNoticeText -SpdxPath $spdx.Path -Evidence $evidence -PackageRoot $packageRoot)
                            })
                        }
                        else {
                            $entries.Add([pscustomobject]@{
                                Package = $lockPackage.name; Version = $lockPackage.version; Origin = 'registry'
                                Declared = $declared; TextSource = "canonical SPDX $id (rev $($spdx.Revision.Substring(0, 12)))"
                                SourcePath = $spdx.Path; SourceFile = "spdx/$id.txt"
                                Placeholders = $isPlaceholder; Content = $null
                            })
                        }
                    }
                }
            }
            else {
                throw "unsupported package source '$($lockPackage.source)'."
            }
        }
        catch {
            $errors.Add("${label}: $($_.Exception.Message)")
        }
    }

    foreach ($holderKey in $holderEvidence.Keys) {
        if (-not $usedHolderKeys.ContainsKey($holderKey)) {
            $errors.Add("holder evidence matches no placeholder text in this plan: $holderKey")
        }
    }

    if ($errors.Count -gt 0) {
        throw ("Cannot produce complete notices for $($errors.Count) package(s):`n" + ($errors -join "`n"))
    }

    foreach ($entry in $entries) {
        $content = Get-EntryContent -Entry $entry
        $hash = if ($null -ne $content) { Get-TextBytesSha256 -Text $content }
            else { Get-NormalizedSha256 -Path $entry.SourcePath }
        $entry | Add-Member -NotePropertyName Sha256 -NotePropertyValue $hash
    }

    return [pscustomobject]@{
        LockSha256 = (Get-FileHash -LiteralPath $lockPath -Algorithm SHA256).Hash.ToLowerInvariant()
        PackageCount = $lockPackages.Count
        Entries = $entries.ToArray()
        Warnings = $warnings.ToArray()
        SpdxRevision = [string]$manifest.revision
    }
}

function Write-NoticeBundle {
    <#
    .SYNOPSIS
    Writes licenses/<sha256>.txt for each distinct text and THIRD_PARTY_NOTICES.md. Re-checks every
    source file hash first. The table is written last, so an interrupted run leaves no table that
    references missing files.
    #>
    param(
        [Parameter(Mandatory)] $Plan,
        [Parameter(Mandatory)][string] $OutputDirectory
    )
    $licenseDirectory = Join-Path $OutputDirectory 'licenses'
    foreach ($entry in $Plan.Entries) {
        $content = Get-EntryContent -Entry $entry
        if ($null -ne $content) {
            if ((Get-TextBytesSha256 -Text $content) -ne $entry.Sha256) {
                throw "Generated notice text changed after planning: $($entry.Package) $($entry.Version)"
            }
            continue
        }
        if (-not (Test-Path -LiteralPath $entry.SourcePath -PathType Leaf)) { throw "License source disappeared: $($entry.SourcePath)" }
        if ((Get-NormalizedSha256 -Path $entry.SourcePath) -ne $entry.Sha256) {
            throw "License source changed after planning: $($entry.SourcePath)"
        }
    }
    New-Item -ItemType Directory -Path $licenseDirectory -Force | Out-Null

    $written = @{}
    foreach ($entry in $Plan.Entries) {
        if ($written.ContainsKey($entry.Sha256)) { continue }
        $destination = Join-Path $licenseDirectory "$($entry.Sha256).txt"
        $temporary = "$destination.tmp"
        # Stored text is LF-normalized, so the name (its SHA-256) matches the bytes git keeps under eol=lf.
        $content = Get-EntryContent -Entry $entry
        $text = if ($null -ne $content) { $content }
            else { [System.IO.File]::ReadAllText($entry.SourcePath, [System.Text.Encoding]::UTF8) -replace "`r`n", "`n" }
        [System.IO.File]::WriteAllText($temporary, $text, [System.Text.UTF8Encoding]::new($false))
        Move-Item -LiteralPath $temporary -Destination $destination -Force
        $written[$entry.Sha256] = $true
    }

    $placeholderPackages = @($Plan.Entries | Where-Object { $_.Placeholders } | ForEach-Object { "$($_.Package) $($_.Version)" } | Sort-Object -Unique)
    $canonicalCount = @($Plan.Entries | Where-Object { $_.TextSource -like 'canonical SPDX*' }).Count
    $holderCount = @($Plan.Entries | Where-Object { $_.TextSource -like '*holder line from crate source' }).Count
    $crateCount = @($Plan.Entries | Where-Object { $_.TextSource -eq 'crate source file' }).Count
    $firstPartyCount = @($Plan.Entries | Where-Object { $_.Origin -eq 'first-party' }).Count
    $vendoredCount = @($Plan.Entries | Where-Object { $_.Origin -eq 'vendored' }).Count
    $packageCountWithEntries = @($Plan.Entries | ForEach-Object { "$($_.Package) $($_.Version)" } | Sort-Object -Unique).Count

    $lines = [System.Collections.Generic.List[string]]::new()
    $lines.Add('# Third-party notices')
    $lines.Add('')
    $lines.Add("Cargo.lock SHA-256: ``$($Plan.LockSha256)``. Packages in Cargo.lock: $($Plan.PackageCount). Packages with license text: $packageCountWithEntries. Table rows: $($Plan.Entries.Count).")
    $lines.Add('')
    $lines.Add('Text sources, in order of use:')
    $lines.Add("- **crate source file** ($crateCount rows): license or notice file shipped inside the exact Cargo registry source package.")
    $lines.Add("- **canonical SPDX** ($canonicalCount rows): the package ships no license file, so the canonical text of each identifier in its declared expression is used. Vendored from SPDX license-list-data at ``$($Plan.SpdxRevision)`` (see ``docs/verification/spdx/manifest.json``), SHA-256 verified before use.")
    $lines.Add("- **first-party** ($firstPartyCount rows): the repository ``LICENSE`` file, for workspace crates.")
    $lines.Add("- **vendored crate** ($vendoredCount rows): the LICENSE file shipped in the path-patched third-party crate under ``vendor/``, not the repository license.")
    $lines.Add('')
    $lines.Add("Copyright holders: $holderCount canonical MIT rows have the placeholder line ``Copyright (c) <year> <copyright holders>`` replaced by copyright lines that appear verbatim in that package's registry source (evidence in ``docs/verification/notices-holders.json``). No holder was supplied or invented for any other row.")
    $lines.Add('')
    if ($placeholderPackages.Count -gt 0) {
        $lines.Add("Still unresolved: the placeholder line was left as published for these packages, because their registry source names no copyright holder: $($placeholderPackages -join ', '). Each needs a holder from its owner before release.")
        $lines.Add('')
    }
    foreach ($warning in $Plan.Warnings) { $lines.Add("Warning: $warning"); $lines.Add('') }
    $lines.Add('| Package | Version | Declared license | Text source | Included text | Source file |')
    $lines.Add('|---|---|---|---|---|---|')
    foreach ($entry in ($Plan.Entries | Sort-Object Package, Version, SourceFile)) {
        $lines.Add("| ``$($entry.Package)`` | ``$($entry.Version)`` | ``$($entry.Declared)`` | $($entry.TextSource) | ``licenses/$($entry.Sha256).txt`` | ``$($entry.SourceFile)`` |")
    }

    $table = Join-Path $OutputDirectory 'THIRD_PARTY_NOTICES.md'
    $temporaryTable = "$table.tmp"
    # LF endings, as git stores the file (eol=lf), so a recorded table hash survives a checkout.
    [System.IO.File]::WriteAllText($temporaryTable, (($lines -join "`n") + "`n"), [System.Text.UTF8Encoding]::new($false))
    Move-Item -LiteralPath $temporaryTable -Destination $table -Force

    foreach ($file in @(Get-ChildItem -LiteralPath $licenseDirectory -File -Filter '*.txt')) {
        if ($file.BaseName -match '^[0-9a-f]{64}$' -and -not $written.ContainsKey($file.BaseName)) {
            Remove-Item -LiteralPath $file.FullName -Force
        }
    }

    Assert-NoticeBundle -Plan $Plan -OutputDirectory $OutputDirectory
}

function Assert-NoticeBundle {
    <#
    .SYNOPSIS
    Re-reads the written bundle: every table row must name an existing license file with the planned hash.
    #>
    param(
        [Parameter(Mandatory)] $Plan,
        [Parameter(Mandatory)][string] $OutputDirectory
    )
    $table = Join-Path $OutputDirectory 'THIRD_PARTY_NOTICES.md'
    $tableText = [System.IO.File]::ReadAllText($table)
    foreach ($entry in $Plan.Entries) {
        $licensePath = Join-Path $OutputDirectory "licenses/$($entry.Sha256).txt"
        if (-not (Test-Path -LiteralPath $licensePath -PathType Leaf)) { throw "Bundle is missing $licensePath" }
        if ((Get-NormalizedSha256 -Path $licensePath) -ne $entry.Sha256) {
            throw "Bundle license file has the wrong hash: $licensePath"
        }
        if (-not $tableText.Contains("licenses/$($entry.Sha256).txt")) { throw "Table does not reference $($entry.Sha256)" }
    }
}
