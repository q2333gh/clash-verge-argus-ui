# 运行 Windows 壳：默认 GPUI 窗；传入 -Headless 仅冒烟
param(
    [switch]$Headless
)
$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot -Parent)
if ($Headless) {
    cargo run -p cvau-shell -- --headless
} else {
    cargo run -p cvau-shell
}
