# Windows 打包与发布

> 对应切片：本地 release 产出 + tag `v*` 草稿 Release 带 Windows exe。

## 版本号约定

| 项 | 约定 |
|----|------|
| Cargo | 根 `Cargo.toml` → `[workspace.package] version`（当前 `0.1.0`）；三 crate 均 `version.workspace = true` |
| Git tag | **`vX.Y.Z`**，与 workspace version **对齐**（例：`0.1.0` → tag `v0.1.0`） |
| Release 名 | 与 tag 相同（workflow 用 `github.ref_name`） |
| 产物文件名 | `cvau-vX.Y.Z-windows-x86_64.exe`（草稿附件）；本地拷贝为 `dist/cvau.exe` |
| SemVer | 预发可用 `v0.1.0-rc.1`；仍须前缀 `v`，以匹配 `release-draft` 的 `v*` |

发版前改 version → commit → `git tag vX.Y.Z` → `git push origin vX.Y.Z`。

## 本地打包

```powershell
cd X:\code\clash-verge-argus-ui
.\scripts\check.ps1                 # 合入前门禁
.\scripts\build-release.ps1         # → dist\cvau.exe
# 等价：
#   cargo build --release -p cvau-shell
#   Copy-Item target\release\cvau.exe dist\cvau.exe
just release                        # 可选 just 入口
```

产物路径：

| 路径 | 说明 |
|------|------|
| `target\release\cvau.exe` | cargo 原始输出 |
| `dist\cvau.exe` | `build-release.ps1` 拷贝（`/dist/` 已 gitignore） |

## 安装 / 运行 / 联 Mihomo

本阶段**无安装器**：下载或本地打出的 exe 即用。

1. **准备 Mihomo**（Clash Meta）：开启 external-controller，常见 `127.0.0.1:9090`；若有 secret 记下。  
2. **运行**：
   ```powershell
   .\dist\cvau.exe
   # 或显式接真源：
   .\dist\cvau.exe --mihomo-url http://127.0.0.1:9090
   .\dist\cvau.exe --mihomo-url http://127.0.0.1:9090 --mihomo-secret YOUR_SECRET
   # 开发态：
   .\scripts\run-stub.ps1 -MihomoUrl http://127.0.0.1:9090
   ```
3. **数据源**：默认 `auto`——能连 Mihomo 用真源，否则 `fallback-stub`。强制 stub：`--stub` / `--data-source stub`。  
4. **无窗冒烟**：`.\dist\cvau.exe --headless` 或 `.\scripts\run-stub.ps1 -Headless`。

Settings / Profiles 落盘：`%LOCALAPPDATA%\clash-verge-argus-ui\`（见 P2 / P3d 文档）。

## GitHub Actions：`release-draft`

| 触发 | Runner | 步骤 |
|------|--------|------|
| push tag `v*` | `windows-latest` | `build-release.ps1` → 命名 `cvau-<tag>-windows-x86_64.exe` → upload-artifact → softprops 草稿 Release（含附件） |

PR / `main` 的 **`ci`** 仍只做 fmt/clippy/check/test（不做 release 构建，保持 PR 快）。

手动验证草稿：

```powershell
git tag v0.1.0   # 仅在 version 已对齐时
git push origin v0.1.0
# Actions → release-draft → 仓库 Releases 草稿
```

## Agent 检查清单

- [ ] workspace version 与拟打 tag 一致  
- [ ] `.\scripts\check.ps1` 绿  
- [ ] `.\scripts\build-release.ps1` 产出 `dist\cvau.exe`  
- [ ] 文档路径与 CI 触发描述未过期  
