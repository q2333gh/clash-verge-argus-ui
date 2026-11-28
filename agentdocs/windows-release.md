# Windows 打包与发布

> 对应切片：本地 release 产出 + **Release 池**（合 main 后并行打 Windows 包并上传）。

## 版本号约定

| 项 | 约定 |
|----|------|
| Cargo | 根 `Cargo.toml` → `[workspace.package] version`（当前 `0.1.0`）；三 crate 均 `version.workspace = true` |
| Git tag | **`vX.Y.Z`**，与 workspace version **对齐**（例：`0.1.0` → tag `v0.1.0`） |
| Release 名 | 与 tag 相同 |
| 产物文件名 | `cvau-vX.Y.Z-windows-x86_64.exe`；本地拷贝另有 `dist/cvau.exe` |
| SemVer | 预发可用 `v0.1.0-rc.1`；仍须前缀 `v` |
| 默认 | **draft** Release；已有同号 tag 时用 **patch bump**（改 Cargo version → 如 `v0.1.1`）再发 |

发版前：version 与拟打 tag 对齐 → `.\scripts\publish-release.ps1`（或手动 tag + workflow）。

## Release 池（合 main 后必跑）

**不阻塞**其它并行切片（Profiles / UI 等）。功能合入 `main` 后，另开 **Release 池** worker 打 Windows 包并发布。

| 项 | 约定 |
|----|------|
| 何时 | 每次**功能**合入 `main` 后（纯 docs/chore 可跳过） |
| 谁 | 本角色 / 同类 Release worker（Project 任务「Release 池」）；可与功能开发并行 |
| 本机路径 | `X:\code\clash-verge-argus-ui`（脏工作树时用 **worktree** 从 `origin/main` 检出，勿扰并行分支） |
| 一口令 | `.\scripts\publish-release.ps1` → draft + 上传 `cvau-<tag>-windows-x86_64.exe` |
| 正式发布 | `.\scripts\publish-release.ps1 -Publish` |
| 指定 tag | `.\scripts\publish-release.ps1 -Tag v0.1.1` |
| 重试 | 脚本内 build / push tag / `gh release` 默认最多 3 次 |
| 日志 | `agentdocs/release-logs/publish-*.log`（见该目录 README） |

### 如何召唤本 agent

在 Project「Clash Verge × Argus UI」对协调者说例如：

> 跑一轮 Release 池：对当前 main 打 Windows draft，上传 exe。

或新建/指派 tracker 任务 **Release 池**，绑定本类 worker。并行约定：

1. **功能 worker** 只改功能分支；合 main 后**不必**自己打包。  
2. **Release worker** 只从 **main tip** 打包发布；用 worktree，不 checkout 掉他人脏分支。  
3. Release 失败 → 看 `agentdocs/release-logs/`，重跑 `publish-release.ps1`（可 `-SkipBuild` 若 exe 已好）。

## 本地打包（仅构建）

```powershell
cd X:\code\clash-verge-argus-ui
.\scripts\check.ps1                 # 合入前门禁
.\scripts\build-release.ps1         # → dist\cvau.exe
just release                        # 可选 just 入口
```

## 本机一键发布（推荐）

```powershell
cd X:\code\clash-verge-argus-ui
# 或 worktree：cd X:\code\_wt_cvau_release
.\scripts\publish-release.ps1
# 等价 just：
just publish-release
```

流程：`build-release.ps1` → 命名 `dist\cvau-vX.Y.Z-windows-x86_64.exe` → 推 tag → `gh release create/upload`（默认 draft）。

产物路径：

| 路径 | 说明 |
|------|------|
| `target\release\cvau.exe` | cargo 原始输出 |
| `dist\cvau.exe` | `build-release.ps1` 拷贝（`/dist/` 已 gitignore） |
| `dist\cvau-vX.Y.Z-windows-x86_64.exe` | 上传用命名产物 |
| `agentdocs/release-logs/publish-*.log` | 本机发布日志 |

## 安装 / 运行 / 联 Mihomo

本阶段**无安装器**：下载或本地打出的 exe 即用。

1. **准备 Mihomo**（Clash Meta）：开启 external-controller，常见 `127.0.0.1:9090`；若有 secret 记下。  
2. **运行**：
   ```powershell
   .\dist\cvau.exe
   .\dist\cvau.exe --mihomo-url http://127.0.0.1:9090
   .\dist\cvau.exe --mihomo-url http://127.0.0.1:9090 --mihomo-secret YOUR_SECRET
   .\scripts\run-stub.ps1 -MihomoUrl http://127.0.0.1:9090
   ```
3. **数据源**：默认 `auto`——能连 Mihomo 用真源，否则 `fallback-stub`。强制 stub：`--stub` / `--data-source stub`。  
4. **无窗冒烟**：`.\dist\cvau.exe --headless` 或 `.\scripts\run-stub.ps1 -Headless`。

Settings / Profiles 落盘：`%LOCALAPPDATA%\clash-verge-argus-ui\`（见 P2 / P3d 文档）。

## GitHub Actions：`release-draft`（备份路径）

| 触发 | Runner | 步骤 |
|------|--------|------|
| push tag `v*` | `windows-latest` | `build-release.ps1` → 命名 exe → upload-artifact → softprops 草稿 Release |

**主路径是本机 Release 池**（更快、可重试）。推 tag 后 GHA 仍可能跑一轮并更新同一 draft，属备份。  
PR / `main` 的 **`ci`** 仍只做 fmt/clippy/check/test。

## Agent 检查清单

- [ ] workspace version 与拟打 tag 一致（或已 patch bump）  
- [ ] 从 **main tip** 构建（worktree OK）  
- [ ] `.\scripts\publish-release.ps1` 成功；日志在 `agentdocs/release-logs/`  
- [ ] Release URL / tag / 产物名已回报协调者  
- [ ] 未改动并行功能分支工作树  
