# Antibits Reproducible Single-Command Quality & Build Verification Gate
# Usage: powershell -NoProfile -ExecutionPolicy Bypass -File scripts\verify-all.ps1
param(
    [switch]$SkipReleaseBuild
)

$ErrorActionPreference = "Stop"
$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
Set-Location $RepoRoot

function Invoke-Step {
    param([string]$Label, [scriptblock]$Action)
    Write-Host ""
    Write-Host "============================================================" -ForegroundColor Cyan
    Write-Host "  $Label" -ForegroundColor Cyan
    Write-Host "============================================================" -ForegroundColor Cyan
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    & $Action
    if ($LASTEXITCODE -ne 0) {
        Write-Host "[FAIL] $Label failed with exit code $LASTEXITCODE" -ForegroundColor Red
        exit $LASTEXITCODE
    }
    $sw.Stop()
    Write-Host "[PASS] $Label ($([math]::Round($sw.Elapsed.TotalSeconds, 2))s)" -ForegroundColor Green
}

Invoke-Step "1/7 TypeScript Strict Typecheck (tsc --noEmit)" { npm.cmd run typecheck }
Invoke-Step "2/7 Frontend ESLint Check" { npm.cmd run lint }
Invoke-Step "3/7 Frontend Vitest Unit & Component Suite" { npm.cmd run test }
Invoke-Step "4/7 Rust Formatting Check (cargo fmt --check)" { cargo fmt --manifest-path src-tauri\Cargo.toml -- --check }
Invoke-Step "5/7 Rust Clippy Strict Lint (-D warnings)" { cargo clippy --manifest-path src-tauri\Cargo.toml --all-targets -- -D warnings }
Invoke-Step "6/7 Rust Unit & Integration Tests (cargo test)" { cargo test --manifest-path src-tauri\Cargo.toml }

if (-not $SkipReleaseBuild) {
    Invoke-Step "7/7 Production Vite Bundle (npm run build)" { npm.cmd run build }
} else {
    Write-Host "[SKIP] Production Vite Bundle skipped via -SkipReleaseBuild" -ForegroundColor Yellow
}

Write-Host ""
Write-Host "ALL ANTIBITS VERIFICATION GATES PASSED." -ForegroundColor Green
