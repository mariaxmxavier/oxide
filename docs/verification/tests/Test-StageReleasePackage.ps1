#Requires -Version 7.0
<#
.SYNOPSIS
Focused tests for Stage-ReleasePackage.ps1. Uses only fake inputs under a temporary root.
Run: pwsh -NoProfile -File docs/verification/tests/Test-StageReleasePackage.ps1
#>
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$verificationRoot = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$stage = Join-Path $verificationRoot 'Stage-ReleasePackage.ps1'
$tempRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("oxide-stage-test-" + [guid]::NewGuid().ToString('N'))
$script:results = [System.Collections.Generic.List[string]]::new()
$script:failed = 0

function Report-Result {
    param([string] $Name, [bool] $Passed, [string] $Detail = '')
    if ($Passed) { $script:results.Add("PASS $Name") }
    else { $script:failed++; $script:results.Add("FAIL $Name $Detail") }
}

$shipped = @('bash.exe', 'sh.exe', 'oxide.exe', 'oxide-shell.exe', 'oxide-codex.exe', 'oxide-brush-engine.exe')

function New-FakeInputs {
    param([string] $Name)
    $base = Join-Path $tempRoot $Name
    $target = Join-Path $base 'target'
    $notices = Join-Path $base 'notices'
    $repo = Join-Path $base 'repo'
    New-Item -ItemType Directory -Path $target, (Join-Path $notices 'licenses'), $repo -Force | Out-Null
    foreach ($exe in $shipped) { [System.IO.File]::WriteAllText((Join-Path $target $exe), "binary $exe") }
    [System.IO.File]::WriteAllText((Join-Path $notices 'THIRD_PARTY_NOTICES.md'), "# Notices`n")
    [System.IO.File]::WriteAllText((Join-Path $notices 'licenses\abc.txt'), "license text`n")
    [System.IO.File]::WriteAllText((Join-Path $repo 'LICENSE'), "MIT License`n")
    return [pscustomobject]@{ Target = $target; Notices = $notices; Repo = $repo; Base = $base }
}

function Invoke-Stage {
    param($Inputs, [string] $Output)
    $arguments = @('-NoProfile', '-File', $stage, '-RepoRoot', $Inputs.Repo, '-TargetDirectory', $Inputs.Target,
        '-NoticesDirectory', $Inputs.Notices, '-OutputDirectory', $Output)
    $output = & pwsh @arguments 2>&1 | ForEach-Object { "$_" }
    return [pscustomobject]@{ ExitCode = $LASTEXITCODE; Text = ($output -join "`n") }
}

try {
    New-Item -ItemType Directory -Path $tempRoot -Force | Out-Null

    # 1. A complete set stages bin/, notices/, LICENSE and SHA256SUMS.txt with one line per staged file.
    $inputs = New-FakeInputs -Name 'ok'
    $out = Join-Path $inputs.Base 'candidate'
    $r = Invoke-Stage -Inputs $inputs -Output $out
    $sums = @()
    if (Test-Path -LiteralPath (Join-Path $out 'SHA256SUMS.txt')) { $sums = @(Get-Content -LiteralPath (Join-Path $out 'SHA256SUMS.txt')) }
    Report-Result 'complete inputs stage successfully' ($r.ExitCode -eq 0) "exit $($r.ExitCode): $($r.Text)"
    Report-Result 'bin, notices, LICENSE and sums are staged' ((Test-Path -LiteralPath (Join-Path $out 'bin\bash.exe')) -and (Test-Path -LiteralPath (Join-Path $out 'bin\sh.exe')) -and (Test-Path -LiteralPath (Join-Path $out 'notices\THIRD_PARTY_NOTICES.md')) -and (Test-Path -LiteralPath (Join-Path $out 'notices\licenses\abc.txt')) -and (Test-Path -LiteralPath (Join-Path $out 'LICENSE'))) 'a required file is missing'
    Report-Result 'sums list every staged file except itself (9 files)' ($sums.Count -eq 9 -and (@($sums | Where-Object { $_ -match 'SHA256SUMS' }).Count -eq 0)) "sums had $($sums.Count) lines"
    $binHash = (Get-FileHash -LiteralPath (Join-Path $out 'bin\bash.exe') -Algorithm SHA256).Hash.ToLowerInvariant()
    Report-Result 'sum for bin/bash.exe matches its bytes' (@($sums | Where-Object { $_ -ceq "$binHash  bin/bash.exe" }).Count -eq 1) 'hash line missing or wrong'

    # 2. An existing output folder is refused and left untouched.
    $keep = Join-Path $out 'keep.txt'
    $r = Invoke-Stage -Inputs $inputs -Output $out
    Report-Result 'existing output folder is refused' ($r.ExitCode -ne 0 -and $r.Text -match 'already exists' -and (Test-Path -LiteralPath (Join-Path $out 'SHA256SUMS.txt'))) "exit $($r.ExitCode): $($r.Text)"

    # 3. A missing executable fails before anything is created.
    $partial = New-FakeInputs -Name 'partial'
    Remove-Item -LiteralPath (Join-Path $partial.Target 'sh.exe') -Force
    $partialOut = Join-Path $partial.Base 'candidate'
    $r = Invoke-Stage -Inputs $partial -Output $partialOut
    Report-Result 'missing executable fails before staging' ($r.ExitCode -ne 0 -and $r.Text -match 'sh\.exe' -and -not (Test-Path -LiteralPath $partialOut)) "exit $($r.ExitCode): $($r.Text)"

    # 3b. The Codex PATH shim is shipped too, so a missing oxide-codex.exe fails before staging.
    $noCodex = New-FakeInputs -Name 'no-codex'
    Remove-Item -LiteralPath (Join-Path $noCodex.Target 'oxide-codex.exe') -Force
    $noCodexOut = Join-Path $noCodex.Base 'candidate'
    $r = Invoke-Stage -Inputs $noCodex -Output $noCodexOut
    Report-Result 'missing oxide-codex.exe fails before staging' ($r.ExitCode -ne 0 -and $r.Text -match 'oxide-codex\.exe' -and -not (Test-Path -LiteralPath $noCodexOut)) "exit $($r.ExitCode): $($r.Text)"

    # 4. A missing notice table fails before staging.
    $noNotice = New-FakeInputs -Name 'no-notice'
    Remove-Item -LiteralPath (Join-Path $noNotice.Notices 'THIRD_PARTY_NOTICES.md') -Force
    $noNoticeOut = Join-Path $noNotice.Base 'candidate'
    $r = Invoke-Stage -Inputs $noNotice -Output $noNoticeOut
    Report-Result 'missing notice table fails before staging' ($r.ExitCode -ne 0 -and -not (Test-Path -LiteralPath $noNoticeOut)) "exit $($r.ExitCode): $($r.Text)"
}
finally {
    Remove-Item -LiteralPath $tempRoot -Recurse -Force -ErrorAction SilentlyContinue
}

$script:results | ForEach-Object { $_ }
"Passed: $(@($script:results | Where-Object { $_ -like 'PASS*' }).Count)  Failed: $script:failed"
if ($script:failed -gt 0) { exit 1 }
