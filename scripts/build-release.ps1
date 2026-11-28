# Windows release：cargo build --release → dist/cvau.exe
param(
    [string]$OutDir = ""
)
$ErrorActionPreference = "Stop"
$Root = Split-Path $PSScriptRoot -Parent
Set-Location $Root

if (-not $OutDir) { $OutDir = Join-Path $Root "dist" }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

Write-Host "== cargo build --release -p cvau-shell ==" -ForegroundColor Cyan
cargo build --release -p cvau-shell
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$src = Join-Path $Root "target\release\cvau.exe"
if (-not (Test-Path $src)) {
    Write-Error "missing release binary: $src"
    exit 1
}

$dst = Join-Path $OutDir "cvau.exe"
Copy-Item -Force $src $dst
Write-Host "OK — $dst" -ForegroundColor Green
Get-Item $dst | Format-List FullName, Length, LastWriteTime
