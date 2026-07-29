<#
.SYNOPSIS
Runs the README's standard interactive Dumper workflow.

.EXAMPLE
sudo --inline pwsh -NoProfile -File .\run-dumper.ps1

.EXAMPLE
sudo --inline pwsh -NoProfile -File .\run-dumper.ps1 `
    -Output .\output\2607.1.2.3

.EXAMPLE
.\run-dumper.ps1 -PlanOnly
#>
[CmdletBinding()]
param(
    [string]$Output,
    [switch]$DumpPe,
    [switch]$DebugDiscovery,
    [switch]$ForceOutput,
    [switch]$PlanOnly
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Test-Administrator {
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    $principal = [Security.Principal.WindowsPrincipal]::new($identity)
    return $principal.IsInRole(
        [Security.Principal.WindowsBuiltInRole]::Administrator
    )
}

if ([string]::IsNullOrWhiteSpace($Output)) {
    $timestamp = Get-Date -Format "yyyyMMdd-HHmmss"
    $Output = "output-selected-$timestamp"
}

$repoRoot = [IO.Path]::GetFullPath($PSScriptRoot)
$dumper = Join-Path $repoRoot "target\release\dumper.exe"
$patternCatalog = Join-Path $repoRoot "pattern-catalog.yaml"
$selections = Join-Path $repoRoot "offset-selections.yaml"
$resolvedOutput = if ([IO.Path]::IsPathRooted($Output)) {
    [IO.Path]::GetFullPath($Output)
}
else {
    [IO.Path]::GetFullPath((Join-Path $repoRoot $Output))
}

foreach ($requiredFile in @($dumper, $patternCatalog, $selections)) {
    if (-not (Test-Path -LiteralPath $requiredFile -PathType Leaf)) {
        throw "Required file does not exist: $requiredFile"
    }
}

$arguments = [System.Collections.Generic.List[string]]::new()
foreach ($argument in @(
        "run",
        "--memory-transport",
        "process",
        "--semantic-discovery",
        "--pattern-catalog",
        $patternCatalog,
        "--selections",
        $selections,
        "--output",
        $resolvedOutput
    )) {
    $arguments.Add($argument)
}
if ($DumpPe) {
    $arguments.Add("--dump-pe")
}
if ($DebugDiscovery) {
    $arguments.Add("--debug-discovery")
}
if ($ForceOutput) {
    $arguments.Add("--force-output")
}

if ($PlanOnly) {
    [pscustomobject]@{
        administrator = Test-Administrator
        executable = $dumper
        arguments = @($arguments)
        output = $resolvedOutput
    } | ConvertTo-Json -Depth 4
    exit 0
}

if (-not (Test-Administrator)) {
    throw @"
The Dumper requires an administrator token. Run:
sudo --inline pwsh -NoProfile -File .\run-dumper.ps1
"@
}

Set-Location -LiteralPath $repoRoot

& $dumper @arguments
exit $LASTEXITCODE
