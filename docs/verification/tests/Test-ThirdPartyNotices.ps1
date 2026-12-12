<#
.SYNOPSIS
Focused tests for the third-party notice generator. Uses only temporary roots under the user temp folder.
Run: pwsh -NoProfile -File docs/verification/tests/Test-ThirdPartyNotices.ps1
#>
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$verificationRoot = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$repoRoot = [System.IO.Path]::GetFullPath((Join-Path $verificationRoot '..\..'))
. (Join-Path $verificationRoot 'ThirdPartyNotices.Lib.ps1')
$generator = Join-Path $verificationRoot 'Write-ThirdPartyNotices.ps1'
$spdxDirectory = Join-Path $verificationRoot 'spdx'

$tempRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("oxide-notices-test-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tempRoot -Force | Out-Null
$script:results = [System.Collections.Generic.List[string]]::new()
$script:failed = 0

function Report-Result {
    param([string] $Name, [bool] $Passed, [string] $Detail = '')
    if ($Passed) { $script:results.Add("PASS $Name") }
    else { $script:failed++; $script:results.Add("FAIL $Name $Detail") }
}

function Assert-Throws {
    param([string] $Name, [scriptblock] $Block, [string] $Pattern)
    try { & $Block } catch {
        $message = $_.Exception.Message
        Report-Result $Name ($message -match $Pattern) "unexpected message: $message"
        return
    }
    Report-Result $Name $false 'expected an error, none thrown'
}

function Assert-Equal {
    param([string] $Name, $Expected, $Actual)
    Report-Result $Name ([string]$Expected -ceq [string]$Actual) "expected [$Expected] got [$Actual]"
}

try {
    # 1. Cargo.lock parsing: path and registry sources, checksum lines ignored.
    $lockFixture = @'
version = 4

[[package]]
name = "alpha"
version = "1.2.3"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "abc"

[[package]]
name = "workspace-crate"
version = "0.1.0"

[[package]]
name = "beta"
version = "0.0.1"
source = "registry+https://github.com/rust-lang/crates.io-index"
'@
    $parsed = @(Read-CargoLockPackages -LockText $lockFixture)
    Assert-Equal 'lock parse counts packages' 3 $parsed.Count
    Assert-Equal 'lock parse keeps registry source' 'registry+https://github.com/rust-lang/crates.io-index' $parsed[0].source
    Assert-Equal 'lock parse leaves path source empty' '' $parsed[1].source

    Assert-Throws 'lock parse rejects entry without version' {
        Read-CargoLockPackages -LockText "[[package]]`nname = `"broken`"`n"
    } 'without a name or version'

    # 2. License expression parsing, including legacy separators and WITH exceptions.
    Assert-Equal 'expression OR' 'MIT,Apache-2.0' ((Get-SpdxLicenseIds 'MIT OR Apache-2.0') -join ',')
    Assert-Equal 'expression legacy slash' 'MIT,Apache-2.0' ((Get-SpdxLicenseIds 'MIT/Apache-2.0') -join ',')
    Assert-Equal 'expression spaced slash' 'Apache-2.0,MIT' ((Get-SpdxLicenseIds 'Apache-2.0 / MIT') -join ',')
    Assert-Equal 'expression WITH exception skipped' 'Apache-2.0,MIT' ((Get-SpdxLicenseIds 'Apache-2.0 WITH LLVM-exception OR MIT') -join ',')
    Assert-Equal 'expression parentheses and AND' 'MIT,Apache-2.0,Unicode-3.0' ((Get-SpdxLicenseIds '(MIT OR Apache-2.0) AND Unicode-3.0') -join ',')
    Assert-Throws 'expression with no identifier throws' { Get-SpdxLicenseIds '   ' } 'names no license identifier'

    # 3. Hashing is independent of CRLF versus LF checkout endings.
    $crlfPath = Join-Path $tempRoot 'crlf.txt'
    $lfPath = Join-Path $tempRoot 'lf.txt'
    [System.IO.File]::WriteAllText($crlfPath, "line one`r`nline two`r`n")
    [System.IO.File]::WriteAllText($lfPath, "line one`nline two`n")
    Assert-Equal 'normalized hash ignores CRLF' (Get-NormalizedSha256 -Path $crlfPath) (Get-NormalizedSha256 -Path $lfPath)
    $otherPath = Join-Path $tempRoot 'other.txt'
    [System.IO.File]::WriteAllText($otherPath, "line one`nline 2`n")
    Report-Result 'normalized hash changes with content' ((Get-NormalizedSha256 -Path $otherPath) -ne (Get-NormalizedSha256 -Path $lfPath)) 'hash did not change'

    # 4. Vendored SPDX verification: success, tamper, missing file, unknown id.
    $spdxCopy = Join-Path $tempRoot 'spdx'
    Copy-Item -LiteralPath $spdxDirectory -Destination $spdxCopy -Recurse
    $manifest = Read-SpdxManifest -SpdxDirectory $spdxCopy
    $mitText = Get-VerifiedSpdxText -Manifest $manifest -SpdxDirectory $spdxCopy -Id 'MIT'
    Assert-Equal 'verified SPDX MIT returns revision' $manifest.revision $mitText.Revision
    Assert-Throws 'unknown SPDX id throws' { Get-VerifiedSpdxText -Manifest $manifest -SpdxDirectory $spdxCopy -Id 'Not-A-License' } 'No vendored canonical SPDX text'

    Add-Content -LiteralPath (Join-Path $spdxCopy 'MIT.txt') -Value 'tampered'
    Assert-Throws 'tampered SPDX text fails hash verification' { Get-VerifiedSpdxText -Manifest $manifest -SpdxDirectory $spdxCopy -Id 'MIT' } 'failed SHA-256 verification'
    Remove-Item -LiteralPath (Join-Path $spdxCopy 'Zlib.txt') -Force
    Assert-Throws 'missing SPDX text file throws' { Get-VerifiedSpdxText -Manifest $manifest -SpdxDirectory $spdxCopy -Id 'Zlib' } 'is missing'
    Assert-Throws 'missing SPDX manifest throws' { Read-SpdxManifest -SpdxDirectory (Join-Path $tempRoot 'no-such-dir') } 'manifest is missing'

    # 5. Full plan on the real repository: every lock package resolves to text.
    $plan = New-NoticePlan -RepoRoot $repoRoot -SpdxDirectory $spdxDirectory
    $distinctPackages = @($plan.Entries | ForEach-Object { "$($_.Package) $($_.Version)" } | Sort-Object -Unique).Count
    Assert-Equal 'every Cargo.lock package has an entry' $plan.PackageCount $distinctPackages
    Assert-Equal 'real plan lists 513 locked packages' 513 $plan.PackageCount
    Assert-Equal 'real plan has no first-party license warnings' 0 @($plan.Warnings).Count
    $firstPartyRows = @($plan.Entries | Where-Object { $_.Origin -eq 'first-party' })
    Assert-Equal 'first-party crates are three' 3 $firstPartyRows.Count
    Report-Result 'first-party rows declare MIT' (@($firstPartyRows | Where-Object { $_.Declared -cne 'MIT' }).Count -eq 0) 'a first-party row declares a different license'

    # 6. Missing SPDX texts make the plan fail and name every unresolved package.
    $emptySpdx = Join-Path $tempRoot 'empty-spdx'
    New-Item -ItemType Directory -Path $emptySpdx -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $spdxDirectory 'manifest.json') -Destination $emptySpdx
    Assert-Throws 'plan fails when canonical texts are missing' {
        New-NoticePlan -RepoRoot $repoRoot -SpdxDirectory $emptySpdx
    } 'Cannot produce complete notices for 19 package\(s\)'

    # 7. Recovery: a failed write leaves the previous bundle byte-identical; a retry succeeds identically.
    $outputRoot = Join-Path $tempRoot 'bundle'
    Write-NoticeBundle -Plan $plan -OutputDirectory $outputRoot
    $tablePath = Join-Path $outputRoot 'THIRD_PARTY_NOTICES.md'
    $goodTable = [System.IO.File]::ReadAllBytes($tablePath)
    $brokenPlan = [pscustomobject]@{
        LockSha256 = $plan.LockSha256; PackageCount = $plan.PackageCount; Warnings = @(); SpdxRevision = $plan.SpdxRevision
        Entries = @($plan.Entries | Select-Object -Skip 0)
    }
    $brokenPlan.Entries[0] = [pscustomobject]@{
        Package = 'broken'; Version = '0.0.0'; Origin = 'registry'; Declared = 'MIT'; TextSource = 'crate source file'
        SourcePath = (Join-Path $tempRoot 'missing-license.txt'); SourceFile = 'LICENSE'; Placeholders = $false
        Sha256 = ('0' * 64)
    }
    Assert-Throws 'write with a missing source file throws' { Write-NoticeBundle -Plan $brokenPlan -OutputDirectory $outputRoot } 'License source disappeared'
    $afterFailure = [System.IO.File]::ReadAllBytes($tablePath)
    Report-Result 'failed write leaves previous table unchanged' ([System.Linq.Enumerable]::SequenceEqual([byte[]]$goodTable, [byte[]]$afterFailure)) 'table changed after failed write'
    Report-Result 'failed write leaves no temporary table' (-not (Test-Path -LiteralPath "$tablePath.tmp")) 'temporary table left behind'

    # 8. Stale hash-named licenses are pruned; unrelated user files are kept.
    $staleName = ('f' * 64) + '.txt'
    Set-Content -LiteralPath (Join-Path $outputRoot "licenses/$staleName") -Value 'stale'
    Set-Content -LiteralPath (Join-Path $outputRoot 'licenses/user-notes.txt') -Value 'keep me'
    Write-NoticeBundle -Plan $plan -OutputDirectory $outputRoot
    Report-Result 'stale hash-named license is pruned' (-not (Test-Path -LiteralPath (Join-Path $outputRoot "licenses/$staleName"))) 'stale file remained'
    Report-Result 'unrelated file in licenses is kept' (Test-Path -LiteralPath (Join-Path $outputRoot 'licenses/user-notes.txt')) 'user file removed'
    $rerunTable = [System.IO.File]::ReadAllBytes($tablePath)
    Report-Result 'rerun produces identical table' ([System.Linq.Enumerable]::SequenceEqual([byte[]]$goodTable, [byte[]]$rerunTable)) 'table differs on rerun'

    # 9. End to end through the entry script: success on the real tree, and a clean failure with missing texts.
    $e2eOut = Join-Path $tempRoot 'e2e'
    & pwsh -NoProfile -File $generator -OutputDirectory $e2eOut *> $null
    Assert-Equal 'entry script succeeds on the real tree' 0 $LASTEXITCODE
    Report-Result 'entry script writes the table' (Test-Path -LiteralPath (Join-Path $e2eOut 'THIRD_PARTY_NOTICES.md')) 'no table written'

    $failOut = Join-Path $tempRoot 'e2e-fail'
    & pwsh -NoProfile -File $generator -OutputDirectory $failOut -SpdxDirectory $emptySpdx *> $null
    Report-Result 'entry script exits nonzero when a package is missing' ($LASTEXITCODE -ne 0) "exit was $LASTEXITCODE"
    Report-Result 'entry script writes nothing when a package is missing' (-not (Test-Path -LiteralPath $failOut)) 'output created despite failure'
}
finally {
    Remove-Item -LiteralPath $tempRoot -Recurse -Force -ErrorAction SilentlyContinue
}

$script:results | ForEach-Object { $_ }
"Passed: $(@($script:results | Where-Object { $_ -like 'PASS*' }).Count)  Failed: $script:failed"
if ($script:failed -gt 0) { exit 1 }
