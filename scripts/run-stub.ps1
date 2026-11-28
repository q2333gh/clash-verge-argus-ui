# 运行 Windows 壳：默认 GPUI 窗；-Headless 冒烟；可传 Mihomo 参数
param(
    [switch]$Headless,
    [ValidateSet("auto", "mihomo", "stub")]
    [string]$DataSource = "",
    [string]$MihomoUrl = "",
    [string]$MihomoSecret = ""
)
$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot -Parent)

$extra = @()
if ($DataSource) { $extra += @("--data-source", $DataSource) }
if ($MihomoUrl) { $extra += @("--mihomo-url", $MihomoUrl) }
if ($MihomoSecret) { $extra += @("--mihomo-secret", $MihomoSecret) }
if ($Headless) { $extra = @("--headless") + $extra }

cargo run -p cvau-shell -- @extra
