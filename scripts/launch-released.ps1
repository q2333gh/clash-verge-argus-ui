# 从 GitHub Release 下载 Windows exe 到本机 Y9 并启动（不重新打包）
# 用法：
#   .\scripts\launch-released.ps1                 # 最新 draft/release
#   .\scripts\launch-released.ps1 -Tag v0.1.7
# 落盘：dist\released\cvau-<tag>-windows-x86_64.exe
param(
    [string]$Tag = ""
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
$releasedDir = Join-Path $Root "dist\released"
New-Item -ItemType Directory -Force -Path $releasedDir | Out-Null
$local = Join-Path $releasedDir $assetName

Write-Host "== gh release download $Tag → $releasedDir ==" -ForegroundColor Cyan
gh release download $Tag -p $assetName -D $releasedDir --clobber
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
if (-not (Test-Path $local)) { throw "missing $local" }

Get-Item $local | Format-List FullName, Length, LastWriteTime
Write-Host "== launching $local ==" -ForegroundColor Cyan
Start-Process -FilePath $local
Write-Host "OK — launched (do not only report download links)" -ForegroundColor Green
