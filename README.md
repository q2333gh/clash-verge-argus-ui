# Clash Verge × Argus UI

**Windows-only**：以 **Argus（GPUI）** 为 UI 真源，重做 Clash Verge Rev 的 Windows UI 层。

本仓是 **docs + scaffold + M1–P3d GPUI 壳**（Rust workspace：实时数据、Settings、模式/选节点、Profiles、真托盘、`/traffic`+Home 曲线+`/proxies`+`/logs`+`/rules`），**不是**上游 [`clash-verge-rev`](https://github.com/clash-verge-rev/clash-verge-rev) 的完整 fork，也不整仓抄 Argus 源码。

| | |
|--|--|
| 远程 | https://github.com/q2333gh/clash-verge-argus-ui |
| 本机常见路径 | `X:\code\clash-verge-argus-ui` |

## 已锁定（btwl）

| ID | 决定 |
|----|------|
| **平台 / D2** | **Windows only** + **Argus GPUI 全套**；否决「模式先行留 Tauri WebView」 |
| **D1a** | 上游 `clash-verge-rev` **≥2.6.0** 为实施基线 |
| **D3b** | **外置编辑器**为主（小场景可辅 GPUI 简易编辑） |
| **D4c** | **混合 Home**：默认概况带，高级可恢复卡片 |
| **D5** | 沿用 **Argus** `token` / `theme.json`；**默认 light**；**废弃 `css_injection`** |
| **WebView** | 现有 Tauri WebView + React/MUI 视为**过渡 / 可废弃**，不作为 UI 真源 |

## 快速开始（Windows）

```powershell
cd X:\code\clash-verge-argus-ui
.\scripts\fmt.ps1
.\scripts\check.ps1           # 对齐 CI：fmt + clippy + check + test
.\scripts\run-stub.ps1        # 打开 GPUI 窗口
.\scripts\run-stub.ps1 -Headless
.\scripts\build-release.ps1   # → dist\cvau.exe
.\scripts\publish-release.ps1 # Release 池：draft + 上传 exe（合 main 后）
```

可选：安装 [`just`](https://github.com/casey/just) 后用 `just check` / `just run` / `just release` / `just publish-release`。

### Release 池（合 main 后）

功能合入 `main` 后另开并行 worker 打 Windows 包（**不阻塞** Profiles 等开发）。流程：**每次 land → CI → `gh` 合 main → publish-release → 覆盖稳定路径并启动 → 截图历史**。

**稳定验收路径（固定打开，每次覆盖）**：`X:\code\clash-verge-argus-ui\dist\cvau.exe`

```powershell
.\scripts\publish-release.ps1          # draft + 上传 + 覆盖 dist\cvau.exe + 启动
.\scripts\launch-released.ps1 -Tag v0.1.7   # 对已有 Release：下载并覆盖稳定路径
.\scripts\launch-stable.ps1            # 只启动稳定路径（不下载）
# just publish-release / just launch-stable
```

**偏好**：发版后必须覆盖稳定路径并启动，**禁止只报下载链接**。召唤 / worktree：[`agentdocs/windows-release.md`](agentdocs/windows-release.md) · [`agentdocs/dev-loop.md`](agentdocs/dev-loop.md) §3.0。

### 安装 / 运行 / 联 Mihomo

本阶段**无安装器**：稳定路径 `dist\cvau.exe` 或 Release 附件直接运行。

1. 启动 Mihomo，开启 external-controller（常见 `http://127.0.0.1:9090`）。  
2. 运行：`.\dist\cvau.exe`（或 `.\scripts\launch-stable.ps1`），或加 `--mihomo-url http://127.0.0.1:9090`（有 secret 再加 `--mihomo-secret`）。  
3. 开发态等价：`.\scripts\run-stub.ps1 -MihomoUrl http://127.0.0.1:9090`。  
4. 默认数据源 `auto`：能连则真源，否则 `fallback-stub`。

细节：[`agentdocs/windows-release.md`](agentdocs/windows-release.md)。

### 版本号约定

| | |
|--|--|
| Cargo | `[workspace.package] version`（当前 **0.1.0**） |
| Tag | **`vX.Y.Z`**，与 workspace version 对齐（例 `v0.1.0`） |
| **稳定路径** | **`X:\code\clash-verge-argus-ui\dist\cvau.exe`**（每次 build/release 覆盖） |
| 产物 | Release 附件 `cvau-vX.Y.Z-windows-x86_64.exe` |
| 主路径 | 本机 **`publish-release.ps1`**（上传 + 覆盖稳定路径 + 启动）；GHA `release-draft` 为 tag 备份 |
| 版本归档 | `dist\released\cvau-vX.Y.Z-windows-x86_64.exe` |

### Demo（M1–P3d）

1. `.\scripts\run-stub.ps1` 打开 GPUI 窗（非 WebView；默认 `auto`，无 Mihomo 则 `fallback-stub`）。  
2. 侧栏：Home / Proxies / Profiles / Connections / Rules / Logs / Settings；速率同源（`rate=traffic|totals-delta|stub`）。  
3. 顶栏：**Global / Rule / Direct** 模式切换（`PATCH /configs`）；Proxies **点行选节点**（失败见底栏）。  
4. Home D4c：概况数字 + **迷你流量曲线** + Mode / TUN；**真 Windows 托盘**（显隐/退出）。  
5. Settings：**系统代理**（WinINET）+ **TUN**（管理员/wintun 探测 · 可 UAC 重启 · 失败可恢复；无核心为演示）+ **Debug overlay**（默认关）。  
6. Connections / Proxies / Logs / Rules 虚拟表；Profiles Verge 级（订阅/导入/启用热加载/删除）；Rules 外置编辑。接真源：`-MihomoUrl http://127.0.0.1:9090`。  

细节：[`agentdocs/ui-polish-debug-overlay.md`](agentdocs/ui-polish-debug-overlay.md) · [`agentdocs/p3h-tun-mode.md`](agentdocs/p3h-tun-mode.md) · [`agentdocs/p3i-tun-helper.md`](agentdocs/p3i-tun-helper.md) · [`agentdocs/windows-release.md`](agentdocs/windows-release.md)。

### UI 截图（latest）

![主页 · Argus light（slim invariants / v0.1.6）](docs/screenshots/latest.png)

历史版本与里程碑截图： **[截图历史](docs/screenshot-history.md)**（含 `v0.1.6.png` 等可浏览条目）。

## 仓库布局

```
crates/cvau-shell   # Windows GPUI 壳入口（bin: cvau）
crates/cvau-host    # UiSnapshot / MihomoClient / Host tick
crates/cvau-ui      # Desktop / nav / theme / regions / tables / settings / profiles / tray
resources/          # Argus theme.json 镜像（D5）
docs/               # 用户可读可执行计划 + screenshots
agentdocs/          # 开发迭代流程 + 分析原稿 + M1–P3d + 浅色主题 + 发布说明
scripts/            # PowerShell 门禁 / run-stub / build-release / publish-release
dist/               # （gitignore）release 拷贝：cvau.exe
agentdocs/release-logs/  # 本机发布日志（*.log gitignore）
.github/workflows/  # ci · release-draft（tag v* → Windows exe，备份）
```

## 文档入口

| 文档 | 说明 |
|------|------|
| **[可执行计划](docs/clash-verge-argus-ui-plan.md)** | 目标、阶段、M1、决策 §6 |
| **[截图历史](docs/screenshot-history.md)** | 各版本 / 里程碑 UI 截图浏览 |
| **[DEV / 迭代全自动](agentdocs/dev-loop.md)** | 本地开发、CI、合 main→**Release 池（本机下载启动）**→截图历史 |
| **[Windows 打包发布](agentdocs/windows-release.md)** | `build-release` / **`publish-release`** / **`launch-released`**、本机启动验收 |
| **[Verge 级 Profiles](agentdocs/verge-profiles.md)** | 远程订阅 / 导入 / 启用 PUT payload / 删除 · userinfo |
| **[UI 打磨 / Debug overlay](agentdocs/ui-polish-debug-overlay.md)** | 默认隐藏调试条 · 已完成 vs 仍缺 |
| **[P3d profiles/tray](agentdocs/p3d-profiles-real-tray.md)** | 真托盘、Profiles 本地目录 |
| **[P3c mode/select/tray](agentdocs/p3c-mode-proxy-tray.md)** | 代理模式、选节点、托盘 stub |
| **[P3b logs/rules/curve](agentdocs/p3b-logs-rules-curve.md)** | `/logs`、`/rules` 只读、Home 迷你曲线 |
| **[P3 traffic/Home/proxies](agentdocs/p3-traffic-home-proxies.md)** | `/traffic` 速率、D4c Home、`/proxies` |
| **[P2 Settings 壳](agentdocs/p2-settings-shell.md)** | 分组、settings.json、CLI/env 优先级、D3b |
| **[P1 实时数据面](agentdocs/p1-realtime-data.md)** | Mihomo 配置、Connections、fallback |
| **[M1 GPUI 壳](agentdocs/m1-gpui-shell.md)** | 壳里程碑范围与跑法 |
| **[Agent 文档索引](agentdocs/README.md)** | agentdocs 总览 |
| [Argus UI 体系](agentdocs/argus-ui-system.md) | 分析原稿 |
| [Verge UI 映射](agentdocs/clash-verge-ui-map.md) | 分析原稿 |

## CI

| Workflow | 作用 |
|----------|------|
| **`ci`** | PR / push `main`：Windows 上 `fmt` + `clippy` + `check` + `test` |
| **`release-draft`** | tag `v*`：Windows exe + Release 草稿（**备份**；主路径为本机 Release 池） |

## 状态

决策齐备（D1a / D2 / D3b / D4c / D5）。**M1→P3h / UI 打磨切片** 已合入；**Windows 打包 + Release 池**（`publish-release.ps1`）已接线。  
Argus vendored `gpui-pre` **未**默认提交；评估许可/维护后再引入。
