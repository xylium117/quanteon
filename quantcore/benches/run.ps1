#!/usr/bin/env pwsh
<#
.SYNOPSIS
    Run QuantCore benchmarks with visual progress feedback

.DESCRIPTION
    This script runs all Criterion benchmarks for the quantcore crate with
    colorful progress bars and real-time feedback.

.PARAMETER BenchName
    Specific benchmark to run (rng_bench, distribution_bench, stats_bench, compute_bench)
    If not specified, runs all benchmarks.

.PARAMETER Features
    Cargo features to enable (default: "stats")

.PARAMETER Quick
    Run quick benchmarks only (smaller sample sizes)

.PARAMETER OutputFormat
    Output format: "console", "json", "html" (default: "console")

.EXAMPLE
    .\run_benchmarks.ps1
    .\run_benchmarks.ps1 -BenchName rng_bench
    .\run_benchmarks.ps1 -Quick
    .\run_benchmarks.ps1 -OutputFormat html
#>

param(
    [Parameter(Mandatory=$false)]
    [ValidateSet("rng_bench", "distribution_bench", "stats_bench", "compute_bench", "all")]
    [string]$BenchName = "all",

    [Parameter(Mandatory=$false)]
    [string]$Features = "stats",

    [Parameter(Mandatory=$false)]
    [switch]$Quick = $false,

    [Parameter(Mandatory=$false)]
    [ValidateSet("console", "json", "html")]
    [string]$OutputFormat = "console"
)

# Enable ANSI/VT sequences for colors in Windows 10+
try {
    $null = [Console]::OutputEncoding = [System.Text.Encoding]::UTF8
    $host.UI.RawUI.WindowTitle = "QuantCore Benchmarks"
} catch {}

# PowerShell native colors
$colors = @{
    Reset       = [ConsoleColor]::Reset
    DarkGray    = [ConsoleColor]::DarkGray
    Red         = [ConsoleColor]::Red
    Green       = [ConsoleColor]::Green
    Yellow      = [ConsoleColor]::Yellow
    Blue        = [ConsoleColor]::Blue
    Magenta     = [ConsoleColor]::Magenta
    Cyan        = [ConsoleColor]::Cyan
    Gray        = [ConsoleColor]::Gray
    DarkRed     = [ConsoleColor]::DarkRed
    DarkGreen   = [ConsoleColor]::DarkGreen
    DarkYellow  = [ConsoleColor]::DarkYellow
    DarkBlue    = [ConsoleColor]::DarkBlue
    DarkMagenta = [ConsoleColor]::DarkMagenta
    DarkCyan    = [ConsoleColor]::DarkCyan
}

function Write-Color([ConsoleColor]$Color, [string]$Message) {
    $oldColor = $host.UI.RawUI.ForegroundColor
    $host.UI.RawUI.ForegroundColor = $Color
    Write-Host $Message
    $host.UI.RawUI.ForegroundColor = $oldColor
}

function Write-ColorNoNewline([ConsoleColor]$Color, [string]$Message) {
    $oldColor = $host.UI.RawUI.ForegroundColor
    $host.UI.RawUI.ForegroundColor = $Color
    Write-Host $Message -NoNewline
    $host.UI.RawUI.ForegroundColor = $oldColor
}

function Write-ProgressBar([string]$Title, [int]$Current, [int]$Total, [ConsoleColor]$Color = "Cyan") {
    $width = 40
    $percent = if ($Total -gt 0) { [math]::Round($Current / $Total * 100) } else { 0 }
    $filled = [math]::Round($Current / $Total * $width)
    $empty = $width - $filled
    $bar = "=" * $filled + "-" * $empty
    Write-ColorNoNewline $Color "`r$Title [$bar] $percent% ($Current/$Total)"
}

function Show-Banner {
    Write-Color "Cyan" "================================================================================"
    Write-Color "Cyan" "  QuantCore Benchmark Suite"
    Write-Color "Cyan" "  Probability | Statistics | Monte Carlo"
    Write-Color "Cyan" "================================================================================`n"
}

function Run-Benchmark {
    param(
        [string]$Name,
        [string]$DisplayName,
        [string[]]$ExtraArgs = @(),
        [string]$Features = "stats",
        [switch]$Quick = $false
    )

    Write-Color "Blue" "`n--------------------------------------------------------------------------------"
    Write-Color "Blue" "  $DisplayName"
    Write-Color "Blue" "--------------------------------------------------------------------------------"

    $cargoArgs = @("bench", "--package", "quantcore", "--features", $Features, "--bench", $Name)
    if ($ExtraArgs -and $ExtraArgs.Count -gt 0) {
        $cargoArgs += $ExtraArgs
    }

    if ($Quick) {
        $cargoArgs += "--", "--quick"
    }

    $startTime = Get-Date
    Write-Color "Yellow" "   Starting: cargo $($cargoArgs -join ' ')"
    Write-Color "DarkGray" "   $(Get-Date -Format 'HH:mm:ss') - Compiling and running..."

    try {
        $process = Start-Process "cargo" -ArgumentList $cargoArgs -Wait -PassThru -NoNewWindow
        $duration = (Get-Date) - $startTime

        if ($process.ExitCode -eq 0) {
            Write-Color "Green" "   [OK] Completed in $([math]::Round($duration.TotalSeconds, 1))s"
            return $true
        } else {
            Write-Color "Red" "   [FAIL] Exit code $($process.ExitCode)"
            return $false
        }
    } catch {
        Write-Color "Red" "   [ERROR] $_"
        return $false
    }
}

# Main execution
Show-Banner

$benchmarks = @(
    @{ Name = "rng_bench"; DisplayName = "RNG Algorithms (Pcg64, XorShift, SplitMix, ChaCha, Philox)" },
    @{ Name = "distribution_bench"; DisplayName = "Probability Distributions (Normal, Gamma, Beta, Poisson, etc.)" },
    @{ Name = "stats_bench"; DisplayName = "Statistics (Descriptive, Correlation, Hypothesis Tests, Online)" },
    @{ Name = "compute_bench"; DisplayName = "Compute/Monte Carlo (MC Engine, Variance Reduction, Pricing)" }
)

$selectedBenchmarks = if ($BenchName -eq "all") { $benchmarks } else { $benchmarks | Where-Object { $_.Name -eq $BenchName } }

$total = $selectedBenchmarks.Count
$passed = 0
$failed = 0
$overallStart = Get-Date

Write-Color "Magenta" "`nRunning $total benchmark suite(s) with features: [$Features]`n"

foreach ($bench in $selectedBenchmarks) {
    $benchName = $bench["Name"]
    $benchDisplayName = $bench["DisplayName"]
    $current = $passed + $failed + 1
    Write-ProgressBar "Overall Progress" $current $total "Magenta"
    Write-Host "" # New line after progress bar

    if (Run-Benchmark -Name $benchName -DisplayName $benchDisplayName -Features $Features -Quick:$Quick) {
        $passed++
    } else {
        $failed++
    }
}

$overallDuration = (Get-Date) - $overallStart

Write-Color "Cyan" "`n================================================================================"
Write-Color "Cyan" "  BENCHMARK SUMMARY"
Write-Color "Cyan" "================================================================================"
Write-Color "Green" "   Passed: $passed"
Write-Color "Red" "   Failed: $failed"
Write-Color "Yellow" "   Total Time: $([math]::Round($overallDuration.TotalMinutes, 1)) minutes"
Write-Color "Blue" "   Completed: $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')"

if ($failed -gt 0) {
    Write-Color "Red" "`nSome benchmarks failed. Check output above for details."
} else {
    Write-Color "Green" "`nAll benchmarks completed successfully!"
}

# Keep window open when double-clicked
if ($MyInvocation.MyCommand.CommandType -eq 'ExternalScript') {
    Write-Color "DarkGray" "Press any key to exit..."
    $null = $Host.UI.RawUI.ReadKey('NoEcho,IncludeKeyDown')
}