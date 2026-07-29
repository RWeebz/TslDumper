[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [ValidateSet("pinned", "semantic")]
    [string]$Mode,

    [Parameter(Mandatory)]
    [string]$Output,

    [ValidateSet("process", "driver")]
    [string]$MemoryTransport = "process",

    [string]$Process = "TslGame.exe",
    [string]$Driver = "127.0.0.1:9095",
    [string]$PatternCatalog = "pattern-catalog.yaml",
    [string]$Selections = "offset-selections.yaml",
    [Nullable[int]]$RuntimeSampleLimit,
    [Nullable[int]]$RuntimeIntervalMs,
    [switch]$DumpPe,
    [switch]$DebugDiscovery,
    [switch]$ForceOutput,
    [switch]$PlanOnly,
    [switch]$SkipBuild,
    [switch]$ElevatedChild
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
if (Test-Path variable:PSNativeCommandUseErrorActionPreference) {
    $PSNativeCommandUseErrorActionPreference = $false
}

function Test-Administrator {
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    $principal = [Security.Principal.WindowsPrincipal]::new($identity)
    return $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Resolve-WorkspacePath {
    param(
        [Parameter(Mandatory)]
        [string]$Path,

        [Parameter(Mandatory)]
        [string]$Root
    )

    $resolved = if ([IO.Path]::IsPathRooted($Path)) {
        [IO.Path]::GetFullPath($Path)
    }
    else {
        [IO.Path]::GetFullPath((Join-Path $Root $Path))
    }
    $relative = [IO.Path]::GetRelativePath($Root, $resolved)
    if ($relative -eq ".." -or $relative.StartsWith("..$([IO.Path]::DirectorySeparatorChar)")) {
        throw "Path escapes the repository workspace: $Path"
    }
    return $resolved
}

function Write-State {
    param(
        [Parameter(Mandatory)]
        [string]$Path,

        [Parameter(Mandatory)]
        [hashtable]$State
    )

    $State.updated_at = [DateTimeOffset]::Now.ToString("O")
    $State | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $Path -Encoding utf8
}

function Add-RelaySwitch {
    param(
        [Parameter(Mandatory)]
        [System.Collections.Generic.List[string]]$Arguments,

        [Parameter(Mandatory)]
        [string]$Name,

        [Parameter(Mandatory)]
        [bool]$Enabled
    )

    if ($Enabled) {
        $Arguments.Add("-$Name")
    }
}

$repoRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot "..\..\..\.."))
Set-Location -LiteralPath $repoRoot

$resolvedOutput = Resolve-WorkspacePath -Path $Output -Root $repoRoot
$resolvedCatalog = Resolve-WorkspacePath -Path $PatternCatalog -Root $repoRoot
$resolvedSelections = Resolve-WorkspacePath -Path $Selections -Root $repoRoot
$statePath = "$resolvedOutput.capture-state.json"
$logPath = "$resolvedOutput.capture.log"
$dumperPath = Join-Path $repoRoot "target\debug\dumper.exe"

if ($Mode -eq "pinned") {
    if ($DebugDiscovery -or $ForceOutput -or $null -ne $RuntimeSampleLimit -or $null -ne $RuntimeIntervalMs) {
        throw "Pinned mode intentionally rejects semantic and post-SDK options."
    }
}
else {
    if (-not (Test-Path -LiteralPath $resolvedCatalog -PathType Leaf)) {
        throw "Pattern Catalog does not exist: $resolvedCatalog"
    }
    if (-not (Test-Path -LiteralPath $resolvedSelections -PathType Leaf)) {
        throw "Selection manifest does not exist: $resolvedSelections"
    }
}

$runArguments = [System.Collections.Generic.List[string]]::new()
$runArguments.Add("run")
$runArguments.Add("--memory-transport")
$runArguments.Add($MemoryTransport)
$runArguments.Add("--process")
$runArguments.Add($Process)
$runArguments.Add("--output")
$runArguments.Add($resolvedOutput)
if ($MemoryTransport -eq "driver") {
    $runArguments.Add("--driver")
    $runArguments.Add($Driver)
}
if ($DumpPe) {
    $runArguments.Add("--dump-pe")
}

if ($Mode -eq "semantic") {
    $runArguments.Add("--semantic-discovery")
    $runArguments.Add("--pattern-catalog")
    $runArguments.Add($resolvedCatalog)
    $runArguments.Add("--selections")
    $runArguments.Add($resolvedSelections)
    $runArguments.Add("--generate")
    if ($null -ne $RuntimeSampleLimit) {
        $runArguments.Add("--runtime-sample-limit")
        $runArguments.Add([string]$RuntimeSampleLimit)
    }
    if ($null -ne $RuntimeIntervalMs) {
        $runArguments.Add("--runtime-interval-ms")
        $runArguments.Add([string]$RuntimeIntervalMs)
    }
    if ($DebugDiscovery) {
        $runArguments.Add("--debug-discovery")
    }
    if ($ForceOutput) {
        $runArguments.Add("--force-output")
    }
}

$expectedArtifacts = [System.Collections.Generic.List[string]]::new()
foreach ($artifact in @(
        "DUMP",
        "DUMP_CANONICAL",
        "NamesDump.txt",
        "ObjectsDump.txt",
        "canonical-name-overlay.json",
        "sdk-index.json"
    )) {
    $expectedArtifacts.Add($artifact)
}
if ($Mode -eq "semantic") {
    foreach ($artifact in @(
            "offsets.rs",
            "offsets-provenance.json",
            "offsets-discovery-report.json"
        )) {
        $expectedArtifacts.Add($artifact)
    }
}
if ($DumpPe) {
    $expectedArtifacts.Add("TslGame_dump.exe")
}

$state = @{
    schema_version      = 1
    mode                = $Mode
    status              = "planned"
    repository_root     = $repoRoot
    output              = $resolvedOutput
    log                 = $logPath
    memory_transport    = $MemoryTransport
    process             = $Process
    administrator       = Test-Administrator
    executable          = $dumperPath
    arguments           = @($runArguments)
    expected_artifacts  = @($expectedArtifacts)
    started_at          = [DateTimeOffset]::Now.ToString("O")
    updated_at          = [DateTimeOffset]::Now.ToString("O")
}

if ($PlanOnly) {
    $state | ConvertTo-Json -Depth 8
    exit 0
}

$stateDirectory = Split-Path -Parent $statePath
New-Item -ItemType Directory -Path $stateDirectory -Force | Out-Null

if (-not $SkipBuild) {
    $state.status = "building"
    Write-State -Path $statePath -State $state
    & cargo build --quiet
    if ($LASTEXITCODE -ne 0) {
        $state.status = "build_failed"
        $state.exit_code = $LASTEXITCODE
        Write-State -Path $statePath -State $state
        exit $LASTEXITCODE
    }
}

if (-not (Test-Path -LiteralPath $dumperPath -PathType Leaf)) {
    $state.status = "build_failed"
    $state.error = "Compiled dumper executable is missing: $dumperPath"
    Write-State -Path $statePath -State $state
    throw $state.error
}

if (-not (Test-Administrator)) {
    if ($ElevatedChild) {
        $state.status = "elevation_failed"
        $state.error = "The elevated child still has no administrator token."
        Write-State -Path $statePath -State $state
        throw $state.error
    }

    $sudo = Get-Command sudo.exe -ErrorAction SilentlyContinue
    $pwsh = Get-Command pwsh.exe -ErrorAction SilentlyContinue
    if ($null -eq $sudo -or $null -eq $pwsh) {
        $state.status = "elevation_required"
        $state.error = "Windows sudo and PowerShell 7 are required; run this script from an administrator PowerShell 7 session."
        Write-State -Path $statePath -State $state
        throw $state.error
    }

    $relay = [System.Collections.Generic.List[string]]::new()
    foreach ($argument in @(
            "-NoProfile",
            "-File",
            $PSCommandPath,
            "-Mode",
            $Mode,
            "-Output",
            $resolvedOutput,
            "-MemoryTransport",
            $MemoryTransport,
            "-Process",
            $Process,
            "-Driver",
            $Driver,
            "-PatternCatalog",
            $resolvedCatalog,
            "-Selections",
            $resolvedSelections,
            "-SkipBuild",
            "-ElevatedChild"
        )) {
        $relay.Add($argument)
    }
    if ($null -ne $RuntimeSampleLimit) {
        $relay.Add("-RuntimeSampleLimit")
        $relay.Add([string]$RuntimeSampleLimit)
    }
    if ($null -ne $RuntimeIntervalMs) {
        $relay.Add("-RuntimeIntervalMs")
        $relay.Add([string]$RuntimeIntervalMs)
    }
    Add-RelaySwitch -Arguments $relay -Name "DumpPe" -Enabled $DumpPe
    Add-RelaySwitch -Arguments $relay -Name "DebugDiscovery" -Enabled $DebugDiscovery
    Add-RelaySwitch -Arguments $relay -Name "ForceOutput" -Enabled $ForceOutput

    $state.status = "awaiting_elevation"
    $state.elevation_executable = $sudo.Source
    $state.elevation_arguments = @("--inline", $pwsh.Source) + @($relay)
    Write-State -Path $statePath -State $state

    & $sudo.Source --inline $pwsh.Source @relay
    exit $LASTEXITCODE
}

$state.administrator = $true
$state.status = "running"
Write-State -Path $statePath -State $state

$exitCode = 1
try {
    "=== $([DateTimeOffset]::Now.ToString("O")) $Mode refresh capture ===" |
        Add-Content -LiteralPath $logPath -Encoding utf8
    & $dumperPath @runArguments 2>&1 | Tee-Object -FilePath $logPath -Append
    $exitCode = $LASTEXITCODE

    if ($exitCode -eq 0) {
        $missing = @(
            foreach ($artifact in $expectedArtifacts) {
                if (-not (Test-Path -LiteralPath (Join-Path $resolvedOutput $artifact))) {
                    $artifact
                }
            }
        )
        if ($missing.Count -gt 0) {
            $exitCode = 2
            $state.status = "artifact_validation_failed"
            $state.missing_artifacts = $missing
        }
        else {
            $state.status = "completed"
        }
    }
    else {
        $state.status = "capture_failed"
    }
}
catch {
    $state.status = "launcher_failed"
    $state.error = $_.Exception.Message
    $exitCode = 1
}
finally {
    $state.exit_code = $exitCode
    $state.completed_at = [DateTimeOffset]::Now.ToString("O")
    Write-State -Path $statePath -State $state
}

exit $exitCode
