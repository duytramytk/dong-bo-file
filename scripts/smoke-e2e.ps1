# Smoke end-to-end: scan → plan → execute trên 2 folder thật (không UI).
# Usage: powershell -ExecutionPolicy Bypass -File scripts/smoke-e2e.ps1

$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
Set-Location src-tauri

Write-Host "=== FolderSync smoke E2E ===" -ForegroundColor Cyan
cargo test smoke_e2e -- --nocapture
if ($LASTEXITCODE -ne 0) {
    Write-Host "SMOKE FAILED" -ForegroundColor Red
    exit $LASTEXITCODE
}

Write-Host ""
Write-Host "SMOKE PASSED" -ForegroundColor Green
$smokeDir = Join-Path (Get-Location) ".." ".smoke"
if (Test-Path $smokeDir) {
    Write-Host "Artifacts: $((Resolve-Path $smokeDir).Path)" -ForegroundColor Yellow
    Get-ChildItem $smokeDir -Directory | Sort-Object LastWriteTime -Descending | Select-Object -First 3 | ForEach-Object {
        $result = Join-Path $_.FullName "SMOKE_RESULT.txt"
        if (Test-Path $result) {
            Write-Host "--- $($_.Name) ---"
            Get-Content $result
        }
    }
}
