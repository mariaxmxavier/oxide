#Requires -Version 7.0
<#
.SYNOPSIS
Focused tests for Test-RetiredNames.ps1. Uses only temporary roots under the user temp folder.
Run: pwsh -NoProfile -File docs/verification/tests/Test-RetiredNames.ps1
#>
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$verificationRoot = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$repoRoot = [System.IO.Path]::GetFullPath((Join-Path $verificationRoot '..\..'))
$audit = Join-Path $verificationRoot 'Test-RetiredNames.ps1'
$realAllowList = Join-Path $verificationRoot 'retired-names.allowlist.json'

$tempRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("oxide-retired-test-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tempRoot -Force | Out-Null
$script:results = [System.Collections.Generic.List[string]]::new()
$script:failed = 0

function Report-Result {
    param([string] $Name, [bool] $Passed, [string] $Detail = '')
    if ($Passed) { $script:results.Add("PASS $Name") }
    else { $script:failed++; $script:results.Add("FAIL $Name $Detail") }
}

# Runs the audit in a child process and returns its exit code and output text.
function Invoke-Audit {
    param([string] $Root, [string] $AllowList, [string] $PackageDirectory = '')
    $arguments = @('-NoProfile', '-File', $audit, '-RepoRoot', $Root, '-AllowListPath', $AllowList)
    if ($PackageDirectory) { $arguments += @('-PackageDirectory', $PackageDirectory) }
    $output = & pwsh @arguments 2>&1 | ForEach-Object { "$_" }
    return [pscustomobject]@{ ExitCode = $LASTEXITCODE; Text = ($output -join "`n") }
}

function New-Fixture {
    param([string] $Name, [hashtable] $Files)
    $root = Join-Path $tempRoot $Name
    foreach ($relative in $Files.Keys) {
        $path = Join-Path $root $relative
        New-Item -ItemType Directory -Path (Split-Path -Parent $path) -Force | Out-Null
        [System.IO.File]::WriteAllText($path, [string]$Files[$relative])
    }
    return $root
}

function New-AllowList {
    param([string] $Name, [object[]] $Entries)
    $path = Join-Path $tempRoot "$Name.json"
    $document = [pscustomobject]@{ schema = 1; entries = @($Entries) }
    [System.IO.File]::WriteAllText($path, ($document | ConvertTo-Json -Depth 5))
    return $path
}

function New-Entry {
    param([string] $Path, [string] $Pattern, [int] $Count, [string] $Owner = 'test owner', [string] $Reason = 'test reason')
    return [pscustomobject]@{ scope = 'source'; path = $Path; pattern = $Pattern; count = $Count; reason = $Reason; owner = $Owner }
}

try {
    $empty = New-AllowList 'empty' @()

    # 1. Clean product tree passes with an empty allow-list.
    $clean = New-Fixture 'clean' @{ 'cli/src/lib.rs' = "fn main() { println!(`"hello`"); }`n"; 'README.md' = "Oxide runtime.`n" }
    $r = Invoke-Audit -Root $clean -AllowList $empty
    Report-Result 'clean tree passes' ($r.ExitCode -eq 0) "exit $($r.ExitCode): $($r.Text)"

    # 2. An unlisted hit fails and is named.
    $dirty = New-Fixture 'dirty' @{ 'cli/src/lib.rs' = "const BIN: &str = `"sill-bash.exe`";`n" }
    $r = Invoke-Audit -Root $dirty -AllowList $empty
    Report-Result 'unlisted hit fails' ($r.ExitCode -eq 1 -and $r.Text -match 'UNLISTED source\|cli/src/lib\.rs\|sill') "exit $($r.ExitCode): $($r.Text)"

    # 3. A reviewed hit with the matching count passes.
    $listed = New-AllowList 'listed' @((New-Entry -Path 'cli/src/lib.rs' -Pattern 'sill' -Count 1))
    $r = Invoke-Audit -Root $dirty -AllowList $listed
    Report-Result 'reviewed hit passes' ($r.ExitCode -eq 0) "exit $($r.ExitCode): $($r.Text)"

    # 4. A count above the reviewed count fails, so a new hit cannot hide behind an old entry.
    $twoHits = New-Fixture 'two-hits' @{ 'cli/src/lib.rs' = "sill-bash`nsill-shell`n" }
    $r = Invoke-Audit -Root $twoHits -AllowList $listed
    Report-Result 'extra hit above reviewed count fails' ($r.ExitCode -eq 1 -and $r.Text -match 'only 1 reviewed') "exit $($r.ExitCode): $($r.Text)"

    # 5. A stale entry (reviewed hit no longer present) fails.
    $stale = New-Fixture 'stale' @{ 'cli/src/lib.rs' = "no names here`n" }
    $r = Invoke-Audit -Root $stale -AllowList $listed
    Report-Result 'stale entry fails' ($r.ExitCode -eq 1 -and $r.Text -match 'STALE .*found 0') "exit $($r.ExitCode): $($r.Text)"

    # 6. Entries without an owner or reason are rejected before the scan.
    $noOwner = New-AllowList 'no-owner' @((New-Entry -Path 'cli/src/lib.rs' -Pattern 'sill' -Count 1 -Owner ' '))
    $r = Invoke-Audit -Root $dirty -AllowList $noOwner
    Report-Result 'entry without owner is rejected' ($r.ExitCode -ne 0 -and $r.Text -match "lacks 'owner'") "exit $($r.ExitCode): $($r.Text)"

    # 7. Unknown pattern identifiers are rejected.
    $badPattern = New-AllowList 'bad-pattern' @((New-Entry -Path 'cli/src/lib.rs' -Pattern 'not-a-pattern' -Count 1))
    $r = Invoke-Audit -Root $dirty -AllowList $badPattern
    Report-Result 'unknown pattern id is rejected' ($r.ExitCode -ne 0 -and $r.Text -match 'unknown pattern') "exit $($r.ExitCode): $($r.Text)"

    # 8. Excluded areas are not scanned: docs/verification, docs/superpowers, TODO.md and target/.
    $excluded = New-Fixture 'excluded' @{
        'docs/verification/history.md' = "sill everywhere`n"
        'docs/superpowers/specs/spec.md' = "sill everywhere`n"
        'TODO.md' = "sill item`n"
        'cli/target/debug/build.rs' = "sill`n"
        'cli/src/ok.rs' = "fine`n"
    }
    $r = Invoke-Audit -Root $excluded -AllowList $empty
    Report-Result 'excluded paths are not scanned' ($r.ExitCode -eq 0) "exit $($r.ExitCode): $($r.Text)"

    # 9. Package scope: an ASCII name and a UTF-16 name inside a binary are both found.
    $package = Join-Path $tempRoot 'package'
    New-Item -ItemType Directory -Path $package -Force | Out-Null
    $binaryBytes = [System.Text.Encoding]::ASCII.GetBytes('MZ-header sill-bash.exe tail') + [byte[]](0, 0) + [System.Text.Encoding]::Unicode.GetBytes('oxide sill') + [byte[]](0, 0, 0)
    [System.IO.File]::WriteAllBytes((Join-Path $package 'bash.exe'), [byte[]]$binaryBytes)
    [System.IO.File]::WriteAllText((Join-Path $package 'third-party-notices.md'), "clean notices`n")
    $packageAllow = New-AllowList 'package-empty' @()
    $r = Invoke-Audit -Root $clean -AllowList $packageAllow -PackageDirectory $package
    Report-Result 'unlisted name inside package binary fails' ($r.ExitCode -eq 1 -and $r.Text -match 'UNLISTED package\|bash\.exe\|sill') "exit $($r.ExitCode): $($r.Text)"
    $packageListed = New-AllowList 'package-listed' @(
        [pscustomobject]@{ scope = 'package'; path = 'bash.exe'; pattern = 'sill'; count = 2; reason = 'test reason'; owner = 'test owner' }
    )
    $r = Invoke-Audit -Root $clean -AllowList $packageListed -PackageDirectory $package
    Report-Result 'reviewed package hits pass' ($r.ExitCode -eq 0) "exit $($r.ExitCode): $($r.Text)"

    # 10. An empty or missing package directory is an error, not a pass.
    $emptyPackage = Join-Path $tempRoot 'empty-package'
    New-Item -ItemType Directory -Path $emptyPackage -Force | Out-Null
    $r = Invoke-Audit -Root $clean -AllowList $empty -PackageDirectory $emptyPackage
    Report-Result 'empty package directory is an error' ($r.ExitCode -ne 0 -and $r.Text -match 'Package directory is empty') "exit $($r.ExitCode): $($r.Text)"

    # 11. The real repository passes against the committed allow-list.
    $real = Invoke-Audit -Root $repoRoot -AllowList $realAllowList
    Report-Result 'real repository passes with reviewed allow-list' ($real.ExitCode -eq 0) "exit $($real.ExitCode): $($real.Text)"
}
finally {
    Remove-Item -LiteralPath $tempRoot -Recurse -Force -ErrorAction SilentlyContinue
}

$script:results | ForEach-Object { $_ }
"Passed: $(@($script:results | Where-Object { $_ -like 'PASS*' }).Count)  Failed: $script:failed"
if ($script:failed -gt 0) { exit 1 }
