# 运行 Windows stub 二进制
$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot -Parent)
cargo run -p cvau-shell
