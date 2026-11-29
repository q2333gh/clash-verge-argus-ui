# 启动稳定验收路径（不重新下载/构建）
# 路径：X:\code\clash-verge-argus-ui\dist\cvau.exe
# 用法：.\scripts\launch-stable.ps1
# 刷新该文件：build-release / publish-release / launch-released（均会覆盖）
$ErrorActionPreference = "Stop"
$Root = Split-Path $PSScriptRoot -Parent
$stableExe = Join-Path $Root "dist\cvau.exe"
if (-not (Test-Path $stableExe)) {
    throw "missing stable exe: $stableExe — run build-release.ps1 or launch-released.ps1 first"
}
Write-Host "== launching stable $stableExe ==" -ForegroundColor Cyan
Get-Item $stableExe | Format-List FullName, Length, LastWriteTime
Start-Process -FilePath $stableExe
Write-Host "OK — launched $stableExe" -ForegroundColor Green
