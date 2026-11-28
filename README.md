# Clash Verge × Argus UI

**Windows-only**：以 **Argus（GPUI）** 为 UI 真源，重做 Clash Verge Rev 的 Windows UI 层。

本仓是 **docs + scaffold + M1–P3c GPUI 壳**（Rust workspace：实时数据、Settings、模式/选节点、`/traffic`+Home 曲线+`/proxies`+`/logs`+`/rules`、托盘 stub），**不是**上游 [`clash-verge-rev`](https://github.com/clash-verge-rev/clash-verge-rev) 的完整 fork，也不整仓抄 Argus 源码。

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
| **D5** | 沿用 **Argus** `token` / `theme.json`；**废弃 `css_injection`**，不另起 Verge 主题 |
| **WebView** | 现有 Tauri WebView + React/MUI 视为**过渡 / 可废弃**，不作为 UI 真源 |

## 快速开始（Windows）

```powershell
cd X:\code\clash-verge-argus-ui
.\scripts\fmt.ps1
.\scripts\check.ps1           # 对齐 CI：fmt + clippy + check + test
.\scripts\run-stub.ps1        # M1：打开 GPUI 窗口
.\scripts\run-stub.ps1 -Headless
```

可选：安装 [`just`](https://github.com/casey/just) 后用 `just check` / `just run`。

### Demo（M1–P3c）

1. `.\scripts\run-stub.ps1` 打开 GPUI 窗（非 WebView；默认 `auto`，无 Mihomo 则 `fallback-stub`）。  
2. 侧栏：Home / Proxies / Connections / Rules / Logs / Settings；速率同源（`rate=traffic|totals-delta|stub`）。  
3. 顶栏：**Global / Rule / Direct** 模式切换（`PATCH /configs`）；Proxies **点行选节点**（失败见底栏）。  
4. Home D4c：概况数字 + **迷你流量曲线** + Mode；托盘按钮为 **stub**（见 agentdocs）。  
5. Connections / Proxies / Logs / Rules 虚拟表；Rules 外置编辑 D3b。接真源：`-MihomoUrl http://127.0.0.1:9090`。  

细节：[`agentdocs/p3c-mode-proxy-tray.md`](agentdocs/p3c-mode-proxy-tray.md) · [`agentdocs/p3b-logs-rules-curve.md`](agentdocs/p3b-logs-rules-curve.md) · [`agentdocs/p2-settings-shell.md`](agentdocs/p2-settings-shell.md)。

### M1 截图

![M1 stub — 侧栏 + 概况带 + 代理表](docs/screenshots/m1-stub.png)

## 仓库布局

```
crates/cvau-shell   # Windows GPUI 壳入口（bin: cvau）
crates/cvau-host    # UiSnapshot / MihomoClient / Host tick
crates/cvau-ui      # Desktop / nav / theme / regions / tables / settings_page
docs/               # 用户可读可执行计划
agentdocs/          # 开发迭代流程 + 分析原稿 + M1–P3c 说明
scripts/            # PowerShell 门禁
.github/workflows/  # ci · release-draft
```

## 文档入口

| 文档 | 说明 |
|------|------|
| **[可执行计划](docs/clash-verge-argus-ui-plan.md)** | 目标、阶段、M1、决策 §6 |
| **[DEV / 迭代全自动](agentdocs/dev-loop.md)** | 本地开发、CI、计划→实现→检查→合 main |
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
| **`release-draft`** | tag `v*`：创建 Release 草稿骨架 |

## 状态

决策齐备（D1a / D2 / D3b / D4c / D5）。**M1** 壳、**P1** 实时数据面、**P2** Settings 壳（分组 + `settings.json` + D3b 外置编辑）已合入。下一步：Logs / 代理真源 / 流量曲线 / Profiles。  
Argus vendored `gpui-pre` **未**默认提交；评估许可/维护后再引入。
