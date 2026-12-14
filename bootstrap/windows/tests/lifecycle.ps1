#Requires -Version 7.0
# Isolated PowerShell lifecycle acceptance. Run with:
#   pwsh -NoProfile -File bootstrap/windows/tests/lifecycle.ps1
#
# Every Oxide path lives under one temporary sandbox. Neither Claude Code nor Codex may be
# reachable on PATH. The persistent user environment is read before and compared after, and
# the process environment is restored in finally. Snapshots cover the Oxide and agent roots,
# not the whole sandbox, because child pwsh and cargo write their own caches under it.
[CmdletBinding()]
param()

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false

if ([Environment]::OSVersion.Platform -ne [PlatformID]::Win32NT) {
    throw 'This acceptance test requires native Windows.'
}

$repoRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\..\..'))
$installScript = Join-Path $PSScriptRoot '..\installation\Install-Oxide.ps1'
$configScript = Join-Path $PSScriptRoot '..\configuration\Set-OxideAgentConfiguration.ps1'
$oxide = Join-Path $repoRoot 'target\release\oxide.exe'
$pwsh = Join-Path $PSHOME 'pwsh.exe'
$tempBase = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\')
$sandbox = Join-Path $tempBase "Oxide lifecycle $([Guid]::NewGuid().ToString('N'))"
$profileDir = Join-Path $sandbox 'profile'

function Invoke-Native {
    param([string] $Program, [string[]] $Arguments)

    $lines = @(& $Program @Arguments 2>&1)
    $code = $LASTEXITCODE
    [pscustomobject]@{ Code = $code; Output = ($lines -join "`n") }
}

function Assert-Exit {
    param($Result, [int] $Expected, [string] $Label)

    if ($Result.Code -ne $Expected) {
        throw "$Label returned $($Result.Code), expected $Expected.`n$($Result.Output)"
    }
}

function Assert-Matches {
    param([string] $Text, [string] $Pattern, [string] $Label)

    if ($Text -notmatch $Pattern) {
        throw "$Label did not match '$Pattern'.`n$Text"
    }
}

function Assert-SamePath {
    param([string] $Actual, [string] $Expected, [string] $Label)

    if ([string]::IsNullOrEmpty($Actual) -or
        -not [string]::Equals([IO.Path]::GetFullPath($Actual), [IO.Path]::GetFullPath($Expected), [StringComparison]::OrdinalIgnoreCase)) {
        throw "$Label is '$Actual', expected '$Expected'."
    }
}

# Checks that an unrelated tool is byte-identical and that the historical log still starts with
# its planted text. The log may only grow, because every run appends to it.
function Assert-Bystanders {
    param([string] $Tool, [string] $ToolHash, [string] $Log, [string] $LogText, [string] $Label)

    if ((Get-FileHash -LiteralPath $Tool -Algorithm SHA256).Hash -ne $ToolHash) {
        throw "$Label changed the unrelated tool $Tool."
    }
    if (-not [IO.File]::ReadAllText($Log).StartsWith($LogText, [StringComparison]::Ordinal)) {
        throw "$Label altered a historical log line in $Log."
    }
}

# Returns one text block describing every entry under each root, including roots that are
# absent or are files. Equal text means nothing was created, removed or modified.
function Get-Snapshot {
    param([string[]] $Roots)

    $lines = foreach ($root in $Roots) {
        if (-not (Test-Path -LiteralPath $root)) {
            "absent $root"
            continue
        }
        $item = Get-Item -LiteralPath $root -Force
        if (-not $item.PSIsContainer) {
            "file $root $((Get-FileHash -LiteralPath $root -Algorithm SHA256).Hash) $($item.LastWriteTimeUtc.Ticks)"
            continue
        }
        "root $root"
        foreach ($entry in @(Get-ChildItem -LiteralPath $root -Force -Recurse | Sort-Object FullName)) {
            $relative = [IO.Path]::GetRelativePath($root, $entry.FullName)
            if ($entry.PSIsContainer) {
                "directory $relative"
            } else {
                "file $relative $((Get-FileHash -LiteralPath $entry.FullName -Algorithm SHA256).Hash) $($entry.LastWriteTimeUtc.Ticks)"
            }
        }
    }
    @($lines) -join "`n"
}

function Get-StepOutcomes {
    param([string] $Output)

    $steps = foreach ($line in ($Output -split "`n")) {
        if ($line -match '^(\[\d+/\d+\] .+? \.\.\. (?:ok|skipped|warn|FAILED|planned))\b') {
            $Matches[1]
        }
    }
    if (-not $steps) { throw "CLI reported no step outcomes.`n$Output" }
    @($steps) -join "`n"
}

# Runs install, status or uninstall either through the PowerShell wrapper or the Rust CLI
# directly. Both receive the same explicit roots, so neither touches the persistent user
# environment.
function Invoke-Lifecycle {
    param(
        [ValidateSet('wrapper', 'direct')] [string] $Mode,
        [ValidateSet('install', 'status', 'uninstall')] [string] $Operation,
        [string] $HomeDir,
        [string] $LocalData,
        [switch] $WhatIf,
        [switch] $Force
    )

    if ($Mode -eq 'wrapper') {
        $arguments = @('-NoProfile', '-NonInteractive', '-File', $installScript,
            '-Command', $Operation, '-HomeDir', $HomeDir, '-LocalAppData', $LocalData)
        if ($WhatIf) { $arguments += '-WhatIf' }
        if ($Force) { $arguments += '-Force' }
        return Invoke-Native $pwsh $arguments
    }
    $arguments = @($Operation, '--home', $HomeDir, '--local-app-data', $LocalData)
    if ($WhatIf -and $Operation -ne 'status') { $arguments += '--dry-run' }
    if ($Force) { $arguments += '--force' }
    Invoke-Native $oxide $arguments
}

# Starts the installed launcher, which the test owns, and proves the shell that runs is the
# staged release: the launcher image and its engine child both resolve under ReleaseBin.
# Also checks that the trace records the same launcher pid for start and a zero exit.
function Assert-LaunchedRuntime {
    param([string] $ReleaseBin, [string] $TraceDir, [string] $Label)

    New-Item -ItemType Directory -Path $TraceDir -Force | Out-Null
    $bash = Join-Path $ReleaseBin 'bash.exe'
    $engine = Join-Path $ReleaseBin 'oxide-brush-engine.exe'
    $trace = Join-Path $TraceDir 'launch-trace.jsonl'

    $start = [Diagnostics.ProcessStartInfo]::new($bash)
    $start.ArgumentList.Add('-c')
    $start.ArgumentList.Add('read line; echo "received:$line"')
    $start.UseShellExecute = $false
    $start.RedirectStandardInput = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.CreateNoWindow = $true
    $start.WorkingDirectory = $TraceDir
    $start.Environment['OXIDE_TRACE_PATH'] = $trace
    foreach ($name in 'CLAUDE_CODE_SESSION_ID', 'CODEX_SESSION_ID', 'CODEX_THREAD_ID', 'OXIDE_PARENT_SESSION_ID', 'OXIDE_AGENT_PATH') {
        [void]$start.Environment.Remove($name)
    }

    $process = [Diagnostics.Process]::Start($start)
    try {
        $stdout = $process.StandardOutput.ReadToEndAsync()
        $stderr = $process.StandardError.ReadToEndAsync()

        $engineProcess = $null
        $deadline = [DateTime]::UtcNow.AddSeconds(30)
        while (-not $engineProcess -and -not $process.HasExited -and [DateTime]::UtcNow -lt $deadline) {
            Start-Sleep -Milliseconds 50
            $engineProcess = Get-CimInstance -ClassName Win32_Process -Filter "ParentProcessId = $($process.Id)" |
                Where-Object { $_.Name -ieq 'oxide-brush-engine.exe' } | Select-Object -First 1
        }
        if (-not $engineProcess) { throw "$Label launched no engine child under launcher $($process.Id)." }

        $launcherImage = (Get-CimInstance -ClassName Win32_Process -Filter "ProcessId = $($process.Id)").ExecutablePath
        Assert-SamePath $launcherImage $bash "$Label launcher image"
        Assert-SamePath $engineProcess.ExecutablePath $engine "$Label engine image"

        $process.StandardInput.WriteLine('ok')
        $process.StandardInput.Close()
        if (-not $process.WaitForExit(30000)) { throw "$Label launched shell did not exit within 30 seconds." }
        $process.WaitForExit()
        $output = $stdout.Result
        if ($process.ExitCode -ne 0) { throw "$Label launched shell exited $($process.ExitCode).`n$($stderr.Result)" }
        Assert-Matches $output 'received:ok' "$Label launched shell output"

        $records = @(Get-Content -LiteralPath $trace | ForEach-Object { $_ | ConvertFrom-Json })
        $started = @($records | Where-Object { $_.event -eq 'start' -and $_.pid -eq $process.Id })
        $ended = @($records | Where-Object { $_.event -eq 'exit' -and $_.pid -eq $process.Id -and $_.exit_code -eq 0 })
        if ($started.Count -ne 1 -or $ended.Count -ne 1 -or $started[0].schema_version -ne 1) {
            throw "$Label trace did not hold one start and one zero exit for pid $($process.Id)."
        }
        "$Label runs $launcherImage with engine $($engineProcess.ExecutablePath)"
    }
    finally {
        if (-not $process.HasExited) { $process.Kill() }
        $process.Dispose()
    }
}

$environment = @{
    USERPROFILE = $profileDir
    HOME = $profileDir
    LOCALAPPDATA = Join-Path $sandbox 'appdata\local'
    APPDATA = Join-Path $sandbox 'appdata\roaming'
    CODEX_HOME = Join-Path $profileDir '.codex'
    CLAUDE_CONFIG_DIR = Join-Path $profileDir '.claude'
    TEMP = Join-Path $sandbox 'temp'
    TMP = Join-Path $sandbox 'temp'
    NO_COLOR = '1'
    OXIDE_TRACE_PATH = $null
    # Agent session variables reroute traces into per-session directories; the flat trace is asserted.
    CLAUDE_CODE_SESSION_ID = $null
    CODEX_SESSION_ID = $null
    CODEX_THREAD_ID = $null
    OXIDE_PARENT_SESSION_ID = $null
    OXIDE_AGENT_PATH = $null
    CARGO_TARGET_DIR = Join-Path $repoRoot 'target'
    # Toolchain homes are resolved from the real profile before USERPROFILE is redirected.
    CARGO_HOME = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
    RUSTUP_HOME = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { Join-Path $env:USERPROFILE '.rustup' }
    PATH = ($env:PATH -split ';' | Where-Object {
        $entry = $_.Trim('"')
        $entry -and -not (Test-Path -LiteralPath (Join-Path $entry 'codex.exe')) -and
            -not (Test-Path -LiteralPath (Join-Path $entry 'codex.cmd')) -and
            -not (Test-Path -LiteralPath (Join-Path $entry 'claude.exe')) -and
            -not (Test-Path -LiteralPath (Join-Path $entry 'claude.cmd'))
    }) -join ';'
}
# Read the stored value unexpanded: the test overrides USERPROFILE, which would change how a
# REG_EXPAND_SZ Path such as `%USERPROFILE%\go\bin` expands without the stored value changing.
function Get-StoredUserVariable([string] $Name) {
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment')
    try { $key.GetValue($Name, $null, [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames) } finally { $key.Dispose() }
}
$previousEnvironment = @{}
$userVariables = @('Path', 'OXIDE_TRACE_PATH', 'CLAUDE_CODE_GIT_BASH_PATH')
$userValues = @{}
foreach ($name in $userVariables) {
    $userValues[$name] = Get-StoredUserVariable $name
}

New-Item -ItemType Directory -Path $sandbox | Out-Null
try {
    Push-Location $repoRoot
    New-Item -ItemType Directory -Path $environment.TEMP, $environment.USERPROFILE | Out-Null
    foreach ($name in $environment.Keys) {
        $previousEnvironment[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
        [Environment]::SetEnvironmentVariable($name, $environment[$name], 'Process')
    }

    foreach ($agent in 'claude', 'codex') {
        if (Get-Command $agent -ErrorAction SilentlyContinue) {
            throw "$agent is reachable on the sandbox PATH; the acceptance requires neither agent present."
        }
    }

    $build = Invoke-Native 'cargo' @('+stable', 'build', '--release', '--locked', '-p', 'oxide')
    Assert-Exit $build 0 'Build CLI'

    $results = @{}
    foreach ($mode in 'wrapper', 'direct') {
        $caseRoot = Join-Path $sandbox $mode
        $homeDir = Join-Path $caseRoot 'home'
        $localData = Join-Path $caseRoot 'local'
        $blockedHome = Join-Path $caseRoot 'blocked-home'
        $recordPath = Join-Path $homeDir '.oxide\install.json'
        $roots = @($caseRoot, (Join-Path $profileDir '.oxide'), (Join-Path $profileDir '.claude'), (Join-Path $profileDir '.codex'))
        New-Item -ItemType Directory -Path $caseRoot | Out-Null

        # Bystanders that no Oxide run may change: an independent tool and a historical log line.
        $bystanderTool = Join-Path $homeDir '.oxide\bin\rtk.exe'
        $bystanderLog = Join-Path $homeDir '.oxide\logs\oxide\installation.jsonl'
        New-Item -ItemType Directory -Path (Split-Path -Parent $bystanderTool), (Split-Path -Parent $bystanderLog) -Force | Out-Null
        [IO.File]::WriteAllText($bystanderTool, 'independent rtk')
        [IO.File]::WriteAllText($bystanderLog, "{`"historical`":true}`n")
        $toolHash = (Get-FileHash -LiteralPath $bystanderTool -Algorithm SHA256).Hash
        $logText = [IO.File]::ReadAllText($bystanderLog)

        # Preview writes nothing and reports the planned installation.
        $before = Get-Snapshot $roots
        $preview = Invoke-Lifecycle -Mode $mode -Operation install -HomeDir $homeDir -LocalData $localData -WhatIf
        Assert-Exit $preview 0 "$mode install preview"
        Assert-Matches $preview.Output 'Dry run: nothing was changed\.' "$mode install preview"
        Assert-Matches $preview.Output 'planned:' "$mode install preview"
        if ((Get-Snapshot $roots) -cne $before) { throw "$mode install preview mutated the test roots." }

        $missing = Invoke-Lifecycle -Mode $mode -Operation status -HomeDir $homeDir -LocalData $localData
        Assert-Exit $missing 1 "$mode status before installation"
        if ((Get-Snapshot $roots) -cne $before) { throw "$mode status before installation mutated the test roots." }

        $installed = Invoke-Lifecycle -Mode $mode -Operation install -HomeDir $homeDir -LocalData $localData
        Assert-Exit $installed 0 "$mode install"
        Assert-Bystanders -Tool $bystanderTool -ToolHash $toolHash -Log $bystanderLog -LogText $logText -Label "$mode install"
        $record = Get-Content -LiteralPath $recordPath -Raw | ConvertFrom-Json
        $activeId = $record.active.id
        if ($activeId -isnot [string] -or $activeId -cnotmatch '^oxide-[0-9A-Fa-f]{16}\z') {
            throw "$mode install produced an invalid active release."
        }
        $releaseDir = Join-Path $homeDir ".oxide\releases\$activeId"
        $releaseBin = Join-Path $releaseDir 'bin'
        foreach ($required in 'bash.exe', 'sh.exe', 'oxide-brush-engine.exe', 'oxide-shell.exe') {
            if (-not (Test-Path -LiteralPath (Join-Path $releaseBin $required) -PathType Leaf)) {
                throw "$mode release $activeId lacks $required."
            }
        }
        $launch = Assert-LaunchedRuntime -ReleaseBin $releaseBin -TraceDir (Join-Path $caseRoot 'trace') -Label "$mode install"

        $before = Get-Snapshot $roots
        $status = Invoke-Lifecycle -Mode $mode -Operation status -HomeDir $homeDir -LocalData $localData
        Assert-Exit $status 0 "$mode status after installation"
        if ((Get-Snapshot $roots) -cne $before) { throw "$mode status mutated the test roots." }

        $uninstallPreview = Invoke-Lifecycle -Mode $mode -Operation uninstall -HomeDir $homeDir -LocalData $localData -WhatIf
        Assert-Exit $uninstallPreview 0 "$mode uninstall preview"
        Assert-Matches $uninstallPreview.Output 'Dry run: nothing was changed\.' "$mode uninstall preview"
        if ((Get-Snapshot $roots) -cne $before) { throw "$mode uninstall preview mutated the test roots." }

        # A regular file where the home directory should be fails the install and propagates.
        New-Item -ItemType File -Path $blockedHome | Out-Null
        $failed = Invoke-Lifecycle -Mode $mode -Operation install -HomeDir $blockedHome -LocalData $localData
        Assert-Exit $failed 1 "$mode install on a blocked home"
        Assert-Matches $failed.Output 'FAILED' "$mode blocked-home install"
        if (-not (Test-Path -LiteralPath $blockedHome -PathType Leaf)) { throw "$mode blocked-home install replaced the file." }

        if ($mode -eq 'wrapper') {
            $configArgs = @('-NoProfile', '-NonInteractive', '-File', $configScript, '-HomeDir', $homeDir)

            # The configuration preview reports the active release and writes no trace.
            $traceFile = Join-Path $caseRoot 'preview-trace.jsonl'
            $env:OXIDE_TRACE_PATH = $traceFile
            $before = Get-Snapshot $roots
            $configPreview = Invoke-Native $pwsh ($configArgs + @('-Agent', 'claude', '-WhatIf'))
            $env:OXIDE_TRACE_PATH = $null
            Assert-Exit $configPreview 0 'Configuration wrapper preview'
            $report = $configPreview.Output | ConvertFrom-Json
            if (-not $report.ok -or $report.agent -ne 'claude' -or -not $report.dry_run -or $report.applied) {
                throw "Configuration wrapper did not preview without applying.`n$($configPreview.Output)"
            }
            if ((Get-Snapshot $roots) -cne $before -or (Test-Path -LiteralPath $traceFile)) {
                throw 'Configuration wrapper preview mutated the test roots.'
            }

            # Neither agent is installed, so configuration skips both without writing settings.
            $recordBefore = (Get-FileHash -LiteralPath $recordPath -Algorithm SHA256).Hash
            $configured = Invoke-Native $pwsh ($configArgs + @('-Agent', 'both'))
            Assert-Exit $configured 0 'Configuration wrapper with agents absent'
            if (Test-Path -LiteralPath (Join-Path $profileDir '.claude')) { throw 'Agent-absent Claude configuration created a settings directory.' }
            if (Test-Path -LiteralPath (Join-Path $profileDir '.codex')) { throw 'Agent-absent Codex configuration created a settings directory.' }
            if ((Get-FileHash -LiteralPath $recordPath -Algorithm SHA256).Hash -ne $recordBefore) { throw 'Configuration changed the install record.' }

            # A helper that fails must fail the wrapper with the same status, not succeed silently.
            $stubDir = Join-Path $caseRoot 'stub'
            New-Item -ItemType Directory -Path $stubDir | Out-Null
            $stub = Join-Path $stubDir 'oxide-shell.cmd'
            Set-Content -LiteralPath $stub -Value @('@echo off', 'echo stub helper refused 1>&2', 'exit /b 7') -Encoding ASCII
            $helperFailed = Invoke-Native $pwsh ($configArgs + @('-Agent', 'claude', '-OxideShell', $stub))
            Assert-Exit $helperFailed 7 'Configuration wrapper with a failing helper'
            if (Test-Path -LiteralPath (Join-Path $profileDir '.claude')) { throw 'A failing helper left a Claude settings directory.' }

            # Wrapper-only flag validation: -Force is install-only and fails before any work.
            $badForce = Invoke-Lifecycle -Mode wrapper -Operation uninstall -HomeDir $homeDir -LocalData $localData -Force
            if ($badForce.Code -eq 0) { throw 'Wrapper accepted -Force for uninstall.' }
            Assert-Matches $badForce.Output '-Force applies only to install' 'Wrapper -Force validation'
        }

        $uninstalled = Invoke-Lifecycle -Mode $mode -Operation uninstall -HomeDir $homeDir -LocalData $localData
        Assert-Exit $uninstalled 0 "$mode uninstall"
        Assert-Bystanders -Tool $bystanderTool -ToolHash $toolHash -Log $bystanderLog -LogText $logText -Label "$mode uninstall"
        if (Test-Path -LiteralPath $releaseDir) { throw "$mode uninstall left release $activeId on disk." }
        if (Test-Path -LiteralPath $recordPath) { throw "$mode uninstall left the install record." }
        $afterUninstall = Invoke-Lifecycle -Mode $mode -Operation status -HomeDir $homeDir -LocalData $localData
        Assert-Exit $afterUninstall 1 "$mode status after uninstall"
        $repeat = Invoke-Lifecycle -Mode $mode -Operation uninstall -HomeDir $homeDir -LocalData $localData
        Assert-Exit $repeat 0 "$mode repeated uninstall"

        $results[$mode] = @{
            ActiveRelease = $activeId
            Preview = Get-StepOutcomes $preview.Output
            Install = Get-StepOutcomes $installed.Output
            Status = Get-StepOutcomes $status.Output
            Failure = Get-StepOutcomes $failed.Output
            UninstallPreview = Get-StepOutcomes $uninstallPreview.Output
            Uninstall = Get-StepOutcomes $uninstalled.Output
            StatusAfterUninstall = Get-StepOutcomes $afterUninstall.Output
            Launch = $launch
        }
    }

    foreach ($name in 'ActiveRelease', 'Preview', 'Install', 'Status', 'Failure', 'UninstallPreview', 'Uninstall', 'StatusAfterUninstall') {
        if ($results.wrapper[$name] -cne $results.direct[$name]) {
            throw "Wrapper and CLI $name differ.`nwrapper: $($results.wrapper[$name])`ndirect: $($results.direct[$name])"
        }
    }

    foreach ($name in $userVariables) {
        if ((Get-StoredUserVariable $name) -cne $userValues[$name]) {
            throw "The lifecycle test changed the persistent user variable $name."
        }
    }

    Write-Output 'PowerShell and Rust lifecycle outcomes match. Preview, install, status, uninstall, configuration and failure propagation passed.'
    Write-Output ($results.wrapper.Launch -join "`n")
}
finally {
    Pop-Location
    foreach ($name in $previousEnvironment.Keys) {
        [Environment]::SetEnvironmentVariable($name, $previousEnvironment[$name], 'Process')
    }
    if (Test-Path -LiteralPath $sandbox) {
        $resolvedSandbox = (Resolve-Path -LiteralPath $sandbox).ProviderPath
        if ([IO.Path]::GetDirectoryName($resolvedSandbox).TrimEnd('\') -ieq $tempBase) {
            Remove-Item -LiteralPath $resolvedSandbox -Recurse -Force
        }
    }
}
