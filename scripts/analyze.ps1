[CmdletBinding()]
param(
    [string]$ManifestPath = ".\Cargo.toml",
    [string]$Target = "",
    [int]$TopFunctions = 40,
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$startedAt = Get-Date
$projectRoot = (Get-Location).Path
$reportDir = Join-Path $projectRoot "target\analysis"
$null = New-Item -ItemType Directory -Force -Path $reportDir
$stamp = Get-Date -Format "yyyyMMdd-HHmmss"
$reportPath = Join-Path $reportDir "rust-analysis-$stamp.txt"

$script:Report = [System.Collections.Generic.List[string]]::new()
$script:Results = @{}

function Add-Report {
    param([string]$Text = "")
    $script:Report.Add($Text)
    Write-Host $Text
}

function Add-Section {
    param([string]$Title)
    Add-Report ""
    Add-Report ("=" * 78)
    Add-Report $Title
    Add-Report ("=" * 78)
}

function Save-Report {
    $script:Report | Set-Content -Path $reportPath -Encoding UTF8
}

function Invoke-LoggedCommand {
    param(
        [Parameter(Mandatory)][string]$Name,
        [Parameter(Mandatory)][string]$Executable,
        [Parameter(Mandatory)][string[]]$Arguments
    )

    Add-Section $Name
    Add-Report ("> $Executable $($Arguments -join ' ')")

    $output = @()
    $exitCode = -1
    try {
        $output = & $Executable @Arguments 2>&1 | ForEach-Object { "$_" }
        $exitCode = $LASTEXITCODE
    }
    catch {
        $output = @("Command could not be executed: $($_.Exception.Message)")
    }

    foreach ($line in $output) { Add-Report $line }
    Add-Report ""
    Add-Report "Exit code: $exitCode"

    $script:Results[$Name] = [PSCustomObject]@{
        ExitCode = $exitCode
        Output   = ($output -join "`n")
    }

    return $script:Results[$Name]
}

function Get-SccacheValue {
    param([string]$Stats, [string]$Label)
    $escaped = [regex]::Escape($Label)
    $match = [regex]::Match($Stats, "(?im)^\s*$escaped\s+([0-9][0-9,]*(?:\.[0-9]+)?\s*(?:%|MiB|GiB|s)?)")
    if ($match.Success) { return $match.Groups[1].Value.Trim() }
    return "not reported"
}

function Get-DirectorySize {
    param([string]$Path)
    if (-not (Test-Path -LiteralPath $Path)) { return 0L }
    $sum = (Get-ChildItem -LiteralPath $Path -File -Recurse -Force -ErrorAction SilentlyContinue |
        Measure-Object -Property Length -Sum).Sum
    if ($null -eq $sum) { return 0L }
    return [int64]$sum
}

try {
    Add-Section "RUST PROJECT DIAGNOSTIC"
    Add-Report "Project root : $projectRoot"
    Add-Report "Started      : $startedAt"
    Add-Report "PowerShell   : $($PSVersionTable.PSVersion)"
    Add-Report "Report       : $reportPath"

    if (-not (Test-Path -LiteralPath $ManifestPath)) {
        throw "Cargo manifest not found: $ManifestPath. Run this script from the project root or pass -ManifestPath."
    }

    foreach ($tool in @("cargo", "rustc", "sccache", "cargo-bloat")) {
        $cmd = Get-Command $tool -ErrorAction SilentlyContinue
        if ($cmd) { Add-Report ("{0,-12}: {1}" -f $tool, $cmd.Source) }
        else { Add-Report ("{0,-12}: NOT FOUND" -f $tool) }
    }

    $rustcVersion = Invoke-LoggedCommand -Name "RUSTC VERSION" -Executable "rustc" -Arguments @("--version", "--verbose")
    $cargoVersion = Invoke-LoggedCommand -Name "CARGO VERSION" -Executable "cargo" -Arguments @("--version")
    $sccacheVersion = Invoke-LoggedCommand -Name "SCCACHE VERSION" -Executable "sccache" -Arguments @("--version")

    $beforeStatsResult = Invoke-LoggedCommand -Name "SCCACHE STATS BEFORE" -Executable "sccache" -Arguments @("--show-stats")
    $beforeStats = $beforeStatsResult.Output

    $targetDir = Join-Path $projectRoot "target"
    $targetSizeBefore = Get-DirectorySize $targetDir
    Add-Section "TARGET DIRECTORY BEFORE ANALYSIS"
    Add-Report ("Target directory size: {0:N2} GiB" -f ($targetSizeBefore / 1GB))

    $bloatArgs = @("bloat", "--release")
    if ($ManifestPath -ne ".\Cargo.toml") {
        $bloatArgs += @("--manifest-path", (Resolve-Path -LiteralPath $ManifestPath).Path)
    }
    if ($Target) { $bloatArgs += @("--target", $Target) }

    if (-not $SkipBuild) {
        $null = Invoke-LoggedCommand -Name "CARGO BLOAT - CRATE BREAKDOWN" -Executable "cargo" -Arguments ($bloatArgs + @("--crates"))
        $null = Invoke-LoggedCommand -Name "CARGO BLOAT - TOP FUNCTIONS" -Executable "cargo" -Arguments ($bloatArgs + @("-n", "$TopFunctions"))
    }
    else {
        Add-Section "CARGO BLOAT"
        Add-Report "Skipped because -SkipBuild was specified."
    }

    $afterStatsResult = Invoke-LoggedCommand -Name "SCCACHE STATS AFTER" -Executable "sccache" -Arguments @("--show-stats")
    $afterStats = $afterStatsResult.Output

    Add-Section "RELEASE EXECUTABLES"
    $releaseDir = Join-Path $targetDir "release"
    $exeFiles = @()
    if (Test-Path -LiteralPath $releaseDir) {
        $exeFiles = Get-ChildItem -LiteralPath $releaseDir -Filter "*.exe" -File -Recurse -ErrorAction SilentlyContinue |
            Sort-Object Length -Descending
    }
    if ($exeFiles.Count -gt 0) {
        foreach ($file in ($exeFiles | Select-Object -First 15)) {
            Add-Report ("{0,10:N2} MiB  {1}" -f ($file.Length / 1MB), $file.FullName)
        }
    }
    else {
        Add-Report "No .exe found under target\release."
    }

    $targetSizeAfter = Get-DirectorySize $targetDir
    Add-Section "FINAL SUMMARY"
    Add-Report ("Elapsed time             : {0}" -f ((Get-Date) - $startedAt))
    Add-Report ("Target size before       : {0:N2} GiB" -f ($targetSizeBefore / 1GB))
    Add-Report ("Target size after        : {0:N2} GiB" -f ($targetSizeAfter / 1GB))
    Add-Report ("Target size delta        : {0:N2} GiB" -f (($targetSizeAfter - $targetSizeBefore) / 1GB))
    Add-Report ("Sccache hits (before)    : {0}" -f (Get-SccacheValue $beforeStats "Cache hits"))
    Add-Report ("Sccache hits (after)     : {0}" -f (Get-SccacheValue $afterStats "Cache hits"))
    Add-Report ("Sccache misses (before)  : {0}" -f (Get-SccacheValue $beforeStats "Cache misses"))
    Add-Report ("Sccache misses (after)   : {0}" -f (Get-SccacheValue $afterStats "Cache misses"))
    Add-Report ("Sccache Rust hit rate    : {0}" -f (Get-SccacheValue $afterStats "Cache hits rate (Rust)"))
    Add-Report ("Sccache cache size       : {0}" -f (Get-SccacheValue $afterStats "Cache size"))

    foreach ($name in @("CARGO BLOAT - CRATE BREAKDOWN", "CARGO BLOAT - TOP FUNCTIONS")) {
        if ($script:Results.ContainsKey($name)) {
            Add-Report ("{0} exit code: {1}" -f $name, $script:Results[$name].ExitCode)
        }
    }

    if ($afterStats -match "(?im)^\s*Compilation failures\s+([1-9][0-9,]*)") {
        Add-Report "WARNING: sccache reports compilation failures. Inspect SCCACHE STATS AFTER."
    }
    if ($script:Results.ContainsKey("CARGO BLOAT - TOP FUNCTIONS") -and
        $script:Results["CARGO BLOAT - TOP FUNCTIONS"].ExitCode -ne 0) {
        Add-Report "NOTE: Function-level bloat analysis failed. With strip = `"symbols`", try a diagnostic build with strip = false, then rerun."
    }

    Save-Report
    Write-Host ""
    Write-Host "Analysis complete. Report saved to:" -ForegroundColor Green
    Write-Host $reportPath -ForegroundColor Cyan
}
catch {
    Add-Report ""
    Add-Report "FATAL ERROR: $($_.Exception.Message)"
    Save-Report
    Write-Error $_
    exit 1
}