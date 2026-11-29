# Windows Release 池：build-release → 命名 exe → gh draft Release + 上传
# → 再从 GitHub 下载到 dist\released\，并 **覆盖稳定验收路径** dist\cvau.exe 后启动
# 稳定路径（用户固定打开）：X:\code\clash-verge-argus-ui\dist\cvau.exe
# 用法：
#   .\scripts\publish-release.ps1                 # 读 Cargo workspace version → vX.Y.Z draft
#   .\scripts\publish-release.ps1 -Tag v0.1.1     # 指定 tag
#   .\scripts\publish-release.ps1 -Publish        # 正式（非 draft）
#   .\scripts\publish-release.ps1 -SkipBuild      # 复用已有 dist\cvau.exe
#   .\scripts\publish-release.ps1 -SkipLaunch     # 上传后不下载/不启动（仍保留 build 写出的稳定路径）
# 失败可重试；日志写入 agentdocs\release-logs\
param(
    [string]$Tag = "",
    [switch]$Publish,
    [switch]$SkipBuild,
    [switch]$SkipLaunch,
    [int]$MaxRetries = 3
)
$ErrorActionPreference = "Stop"
$Root = Split-Path $PSScriptRoot -Parent
Set-Location $Root

function Write-ReleaseLog {
    param([string]$Message, [string]$LogFile)
    $line = "[{0}] {1}" -f (Get-Date -Format "yyyy-MM-dd HH:mm:ss"), $Message
    Add-Content -Path $LogFile -Value $line -Encoding utf8
    Write-Host $line
}

function Invoke-WithRetry {
    param([scriptblock]$Action, [string]$Label, [string]$LogFile, [int]$Retries)
    $attempt = 0
    while ($true) {
        $attempt++
        try {
            Write-ReleaseLog "$Label (attempt $attempt/$Retries)" $LogFile
            & $Action
            return
        } catch {
            Write-ReleaseLog "FAIL $Label : $($_.Exception.Message)" $LogFile
            if ($attempt -ge $Retries) { throw }
            Start-Sleep -Seconds ([Math]::Min(8 * $attempt, 32))
        }
    }
}

$logDir = Join-Path $Root "agentdocs\release-logs"
New-Item -ItemType Directory -Force -Path $logDir | Out-Null
$stamp = Get-Date -Format "yyyyMMdd-HHmmss"
$LogFile = Join-Path $logDir "publish-$stamp.log"

Write-ReleaseLog "cwd=$Root" $LogFile

# Resolve tag from [workspace.package] version if not provided
if (-not $Tag) {
    $cargo = Get-Content (Join-Path $Root "Cargo.toml") -Raw
    if ($cargo -match '(?ms)\[workspace\.package\].*?^version\s*=\s*"([^"]+)"') {
        $Tag = "v$($Matches[1])"
    } else {
        throw "cannot parse workspace version from Cargo.toml; pass -Tag"
    }
}
if ($Tag -notmatch '^v') { $Tag = "v$Tag" }
$draft = -not $Publish
$assetName = "cvau-$Tag-windows-x86_64.exe"
$distDir = Join-Path $Root "dist"
$plainExe = Join-Path $distDir "cvau.exe"
$namedExe = Join-Path $distDir $assetName

Write-ReleaseLog "tag=$Tag draft=$draft asset=$assetName" $LogFile

$head = (git rev-parse HEAD).Trim()
$headShort = (git rev-parse --short HEAD).Trim()
Write-ReleaseLog "HEAD=$headShort ($head)" $LogFile

if (-not $SkipBuild) {
    Invoke-WithRetry -Label "build-release.ps1" -LogFile $LogFile -Retries $MaxRetries -Action {
        & (Join-Path $Root "scripts\build-release.ps1") -OutDir $distDir
        if ($LASTEXITCODE -ne 0) { throw "build-release exit $LASTEXITCODE" }
        if (-not (Test-Path $plainExe)) { throw "missing $plainExe" }
    }
} else {
    if (-not (Test-Path $plainExe)) { throw "SkipBuild but missing $plainExe" }
    Write-ReleaseLog "SkipBuild — reuse $plainExe" $LogFile
}

Copy-Item -Force $plainExe $namedExe
$len = (Get-Item $namedExe).Length
Write-ReleaseLog "staged $namedExe ($len bytes)" $LogFile

# Prefer gh release create --target（远端建 tag）；git push 不通时仍可用
Invoke-WithRetry -Label "gh release $Tag" -LogFile $LogFile -Retries $MaxRetries -Action {
    # gh view 在无 release 时写 stderr；勿让 Stop 把「不存在」当成致命异常
    $prevEap = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    gh release view $Tag 1>$null 2>$null
    $releaseExists = ($LASTEXITCODE -eq 0)
    $ErrorActionPreference = $prevEap

    if ($releaseExists) {
        Write-ReleaseLog "release $Tag exists — upload asset (clobber)" $LogFile
        gh release upload $Tag $namedExe --clobber
        if ($LASTEXITCODE -ne 0) { throw "gh release upload failed" }
        return
    }

    $notes = @"
## clash-verge-argus-ui $Tag

Windows-only Argus/GPUI Clash Verge remake（本机 Release 池发布）。

### 产物
- ``$assetName`` — 主程序（``cvau-shell`` release）

### 运行
1. 先启动 Mihomo（external-controller，常见 ``http://127.0.0.1:9090``）。
2. 运行 exe；或 ``cvau.exe --mihomo-url http://127.0.0.1:9090``。
3. 无 Mihomo 时默认 ``auto`` → ``fallback-stub``。

版本约定：tag ``vX.Y.Z`` 对齐 workspace ``version``（见 agentdocs/windows-release.md）。
"@
    $notesFile = Join-Path $env:TEMP "cvau-release-notes-$Tag.md"
    Set-Content -Path $notesFile -Value $notes -Encoding utf8

    Write-ReleaseLog "creating draft/release $Tag target=$headShort" $LogFile
    if ($draft) {
        gh release create $Tag $namedExe --draft --title $Tag --target $head --notes-file $notesFile
    } else {
        gh release create $Tag $namedExe --title $Tag --target $head --notes-file $notesFile
    }
    if ($LASTEXITCODE -ne 0) { throw "gh release create failed exit=$LASTEXITCODE" }
}

$url = "https://github.com/q2333gh/clash-verge-argus-ui/releases/tag/$Tag"
Write-ReleaseLog "OK — $url" $LogFile
Write-ReleaseLog "asset=$assetName log=$LogFile" $LogFile

# 必做（除非 -SkipLaunch）：从 GH 下载 → 覆盖稳定路径 dist\cvau.exe → 启动稳定路径
# 稳定路径：用户每次打开同一文件验收（每次发版覆盖，勿改路径）
$releasedDir = Join-Path $distDir "released"
$localReleased = Join-Path $releasedDir $assetName
$stableExe = $plainExe
if (-not $SkipLaunch) {
    Invoke-WithRetry -Label "gh download + stable overwrite + launch $Tag" -LogFile $LogFile -Retries $MaxRetries -Action {
        New-Item -ItemType Directory -Force -Path $releasedDir | Out-Null
        Write-ReleaseLog "download $assetName → $releasedDir" $LogFile
        gh release download $Tag -p $assetName -D $releasedDir --clobber
        if ($LASTEXITCODE -ne 0) { throw "gh release download failed exit=$LASTEXITCODE" }
        if (-not (Test-Path $localReleased)) { throw "missing downloaded $localReleased" }
        $dlLen = (Get-Item $localReleased).Length
        Copy-Item -Force $localReleased $stableExe
        $stLen = (Get-Item $stableExe).Length
        Write-ReleaseLog "stable overwrite $stableExe ($stLen bytes from $dlLen) — launching stable" $LogFile
        Start-Process -FilePath $stableExe
    }
} else {
    # 未下载时仍保证稳定路径 = 本轮 staged 产物
    Copy-Item -Force $namedExe $stableExe
    Write-ReleaseLog "SkipLaunch — stable path refreshed from staged: $stableExe" $LogFile
}

Write-Host ""
Write-Host "Release: $url" -ForegroundColor Green
Write-Host "Asset:   $assetName"
Write-Host "Stable:  $stableExe" -ForegroundColor Green
Write-Host "Archive: $localReleased"
Write-Host "Log:     $LogFile"
