# 本机最小安装：复制 cvau.exe → %LOCALAPPDATA%\clash-verge-argus-ui\bin\
# 并创建桌面 / 开始菜单快捷方式。非 NSIS。
# 用法：
#   .\scripts\install-local.ps1
#   .\scripts\install-local.ps1 -ExePath X:\code\clash-verge-argus-ui\dist\cvau.exe
param(
    [string]$ExePath = ""
)
$ErrorActionPreference = "Stop"
$Root = Split-Path $PSScriptRoot -Parent
if (-not $ExePath) {
    $ExePath = Join-Path $Root "dist\cvau.exe"
}
if (-not (Test-Path $ExePath)) {
    throw "missing exe: $ExePath — run build-release.ps1 or pass -ExePath"
}

$bin = Join-Path $env:LOCALAPPDATA "clash-verge-argus-ui\bin"
New-Item -ItemType Directory -Force -Path $bin | Out-Null
$dst = Join-Path $bin "cvau.exe"
Copy-Item -Force $ExePath $dst
Write-Host "installed $dst"

$ws = New-Object -ComObject WScript.Shell
$name = "Clash Verge Argus UI.lnk"
foreach ($dir in @(
        [Environment]::GetFolderPath("Desktop"),
        (Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs")
    )) {
    if (-not $dir) { continue }
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    $lnkPath = Join-Path $dir $name
    $s = $ws.CreateShortcut($lnkPath)
    $s.TargetPath = $dst
    $s.WorkingDirectory = $bin
    $s.Description = "Clash Verge × Argus UI"
    $s.Save()
    Write-Host "shortcut $lnkPath"
}

Write-Host "OK — open Settings → 安装 / 首次 for in-app helpers" -ForegroundColor Green
