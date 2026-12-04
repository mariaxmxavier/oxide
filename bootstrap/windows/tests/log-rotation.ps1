$ErrorActionPreference = 'Stop'

$scriptPath = Join-Path $PSScriptRoot '..\configuration\Set-OxideAgentConfiguration.ps1'
$tokens = $null
$parseErrors = $null
$ast = [System.Management.Automation.Language.Parser]::ParseFile(
    (Resolve-Path $scriptPath), [ref]$tokens, [ref]$parseErrors
)
if ($parseErrors.Count -gt 0) { throw ($parseErrors -join "`n") }
$function = $ast.Find({
    param($node)
    $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and
    $node.Name -eq 'Rotate-OxideLog'
}, $true)
if (-not $function) { throw 'Rotate-OxideLog was not found' }
. ([scriptblock]::Create($function.Extent.Text))
$writer = $ast.Find({
    param($node)
    $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and
    $node.Name -eq 'Write-OxideRecord'
}, $true)
if (-not $writer) { throw 'Write-OxideRecord was not found' }
. ([scriptblock]::Create($writer.Extent.Text))

$directory = Join-Path $env:TEMP ('oxide-log-rotation-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $directory | Out-Null
try {
    $path = Join-Path $directory 'configuration.jsonl'
    $current = 'x' * 5MB
    [IO.File]::WriteAllText($path, $current)
    1..3 | ForEach-Object { [IO.File]::WriteAllText("$path.$_", "backup$_") }

    Rotate-OxideLog -Path $path

    if ([IO.File]::ReadAllText("$path.1") -ne $current) { throw 'Active log was not moved to .1' }
    if ([IO.File]::ReadAllText("$path.2") -ne 'backup1') { throw 'Backup .1 was not moved to .2' }
    if ([IO.File]::ReadAllText("$path.3") -ne 'backup2') { throw 'Backup .2 was not moved to .3' }
    if ([IO.File]::Exists("$path.4")) { throw 'Rotation retained more than three backups' }

    $LogDir = $directory
    $configurationDirectory = Join-Path $directory 'oxide'
    New-Item -ItemType Directory -Path $configurationDirectory | Out-Null
    $configurationPath = Join-Path $configurationDirectory 'configuration.jsonl'
    [IO.File]::WriteAllText($configurationPath, $current)
    [IO.File]::WriteAllText("$configurationPath.2", 'older')
    [IO.File]::WriteAllText("$configurationPath.3", 'locked')
    $lock = [IO.File]::Open("$configurationPath.3", [IO.FileMode]::Open, [IO.FileAccess]::ReadWrite, [IO.FileShare]::None)
    try { Write-OxideRecord -Command 'rotation-error' -Outcome 'ok' }
    finally { $lock.Dispose() }
    if (-not [IO.File]::ReadAllText($configurationPath).Contains('"command":"rotation-error"')) {
        throw 'A rotation failure prevented the new record from being appended'
    }
} finally {
    Remove-Item -LiteralPath $directory -Recurse -Force
}

Write-Output 'PowerShell log rotation passed.'
