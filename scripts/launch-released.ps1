# 从 GitHub Release 下载 Windows exe → 覆盖稳定验收路径 → 启动
# 稳定路径（用户固定打开）：X:\code\clash-verge-argus-ui\dist\cvau.exe
# 用法：
#   .\scripts\launch-released.ps1                 # 最新 draft/release
#   .\scripts\launch-released.ps1 -Tag v0.1.7
# 落盘：dist\released\cvau-<tag>-windows-x86_64.exe（版本归档）
#       + 覆盖 dist\cvau.exe（稳定验收）
param(
    [string]$Tag = "",
    [switch]$SkipLaunch
)
$ErrorActionPreference = "Stop"
$Root = Split-Path $PSScriptRoot -Parent
Set-Location $Root

if (-not $Tag) {
    $line = gh release list -L 1
    if (-not $line) { throw "no releases found" }
    # gh release list columns: TITLE  TYPE  TAG NAME  PUBLISHED
    $parts = ($line | Select-Object -First 1) -split '\t'
    if ($parts.Count -ge 3) { $Tag = $parts[2].Trim() } else { $Tag = $parts[0].Trim() }
}
if ($Tag -notmatch '^v') { $Tag = "v$Tag" }

$assetName = "cvau-$Tag-windows-x86_64.exe"
$distDir = Join-Path $Root "dist"
$releasedDir = Join-Path $distDir "released"
$stableExe = Join-Path $distDir "cvau.exe"
New-Item -ItemType Directory -Force -Path $releasedDir | Out-Null
$local = Join-Path $releasedDir $assetName

Write-Host "== gh release download $Tag → $releasedDir ==" -ForegroundColor Cyan
gh release download $Tag -p $assetName -D $releasedDir --clobber
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
if (-not (Test-Path $local)) { throw "missing $local" }

Copy-Item -Force $local $stableExe
Write-Host "== stable overwrite $stableExe ==" -ForegroundColor Cyan
Get-Item $stableExe | Format-List FullName, Length, LastWriteTime

if (-not $SkipLaunch) {
    Write-Host "== launching stable $stableExe ==" -ForegroundColor Cyan
    Start-Process -FilePath $stableExe
    Write-Host "OK — launched stable path (do not only report download links)" -ForegroundColor Green
} else {
    Write-Host "OK — stable path refreshed; SkipLaunch" -ForegroundColor Green
}
