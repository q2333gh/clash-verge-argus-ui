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
| 一口令 | `.\scripts\publish-release.ps1` → draft + 上传 + **覆盖稳定路径 + 启动** |
| 正式发布 | `.\scripts\publish-release.ps1 -Publish` |
| 指定 tag | `.\scripts\publish-release.ps1 -Tag v0.1.1` |
| 仅下载刷新 | `.\scripts\launch-released.ps1` / `-Tag v0.1.7`（已有 Release 时） |
| 仅启动稳定 | `.\scripts\launch-stable.ps1` |
| 重试 | 脚本内 build / `gh release` / download 默认最多 3 次 |
| 日志 | `agentdocs/release-logs/publish-*.log`（见该目录 README） |
| 截图 | 发版后更新 [`docs/screenshot-history.md`](../docs/screenshot-history.md)（见 [`dev-loop.md`](dev-loop.md) §3.0.1） |

### 稳定验收路径（用户固定打开）

| 项 | 约定 |
|----|------|
| **路径** | **`X:\code\clash-verge-argus-ui\dist\cvau.exe`** |
| 谁写 | `build-release.ps1` / `publish-release.ps1` / `launch-released.ps1` — **每次覆盖** |
| 谁开 | 用户 / `launch-stable.ps1` — 始终打开同一路径，勿追版本号文件名 |
| 归档 | `dist\released\cvau-vX.Y.Z-windows-x86_64.exe`（版本副本，可选对照） |

### 发版后本机下载 + 覆盖稳定路径 + 启动（必做）

**偏好**：GH Release 完成后，必须在 **Y9 本机**下载 exe、**覆盖**稳定路径并 **启动**，**禁止只回报下载链接**。

| 项 | 约定 |
|----|------|
| 稳定路径 | `dist\cvau.exe`（≡ 上表绝对路径） |
| 版本归档 | `dist\released\cvau-vX.Y.Z-windows-x86_64.exe` |
| 自动 | `publish-release.ps1`：download → **Copy-Item 覆盖 `dist\cvau.exe`** → `Start-Process` 稳定路径 |
| 跳过启动 | 仅自动化/无 GUI 时加 `-SkipLaunch`（仍刷新稳定路径；汇报须说明未启动） |
| 对已有 Release | `.\scripts\launch-released.ps1 -Tag v0.1.7` |
| 验收 | 进程已起；回报 **稳定路径** + Release URL（链接只作辅证） |

```powershell
# 对当前/已有 draft 立刻下载、覆盖稳定路径并启动（Y9）
.\scripts\launch-released.ps1 -Tag v0.1.7
# 之后用户可反复：
.\scripts\launch-stable.ps1
# 或直接打开 X:\code\clash-verge-argus-ui\dist\cvau.exe
```

### 如何召唤本 agent

在 Project「Clash Verge × Argus UI」对协调者说例如：

> 跑一轮 Release 池：对当前 main 打 Windows draft，上传 exe，**本机下载并启动**。

或新建/指派 tracker 任务 **Release 池**，绑定本类 worker。并行约定：

1. **功能 worker** 只改功能分支；合 main 后**不必**自己打包。  
2. **Release worker** 只从 **main tip** 打包发布；用 worktree，不 checkout 掉他人脏分支。  
3. Release 失败 → 看 `agentdocs/release-logs/`，重跑 `publish-release.ps1`（可 `-SkipBuild` 若 exe 已好）。  
4. 上传成功后若未自动启动 → 立刻 `launch-released.ps1`，勿只贴链接。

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

流程：`build-release.ps1` → 命名 `dist\cvau-vX.Y.Z-windows-x86_64.exe` → `gh release create/upload`（默认 draft）→ **`gh release download` → `dist\released\` 归档 → 覆盖 `dist\cvau.exe` → 启动稳定路径**。

产物路径：

| 路径 | 说明 |
|------|------|
| `target\release\cvau.exe` | cargo 原始输出 |
| **`dist\cvau.exe`** | **稳定验收路径**（每次 build/release **覆盖**；用户固定打开） |
| `dist\cvau-vX.Y.Z-windows-x86_64.exe` | 上传用命名产物 |
| `dist\released\cvau-vX.Y.Z-windows-x86_64.exe` | 从 GH 下载的版本归档 |
| `agentdocs/release-logs/publish-*.log` | 本机发布日志 |

## 安装 / 运行 / 联 Mihomo

本阶段**无正式安装器（NSIS 等）**：下载或本地打出的 exe 即用。可选最小本机安装：

```powershell
.\scripts\install-local.ps1                 # 复制到 LOCALAPPDATA\...\bin + 快捷方式
.\scripts\install-local.ps1 -ExePath .\dist\cvau.exe
```

应用内：首次欢迎层 / Settings → **安装 / 首次** — 见 [`installer-first-run.md`](installer-first-run.md)。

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
| push tag `v*` 或 `workflow_dispatch` | `windows-latest` | `build-release.ps1` → 命名 exe → upload-artifact → softprops 草稿 Release |

**主路径是本机 Release 池**（更快、可重试、**本机下载启动**）。推 tag 后 GHA 仍可能跑一轮并更新同一 draft，属备份。  
PR / `main` 的 **`ci`**：fmt / clippy / check / test + **windows release build**。

## Agent 检查清单

- [ ] workspace version 与拟打 tag 一致（或已 patch bump）  
- [ ] 从 **main tip** 构建（worktree OK）  
- [ ] `.\scripts\publish-release.ps1` 成功；日志在 `agentdocs/release-logs/`  
- [ ] **本机已覆盖并启动** 稳定路径 `dist\cvau.exe`（或已跑 `launch-released.ps1` / `launch-stable.ps1`）；**未只报链接**  
- [ ] Release URL / tag / **稳定路径** / 产物名已回报协调者  
- [ ] 截图历史已更新（功能/UI 时）  
- [ ] 未改动并行功能分支工作树  
