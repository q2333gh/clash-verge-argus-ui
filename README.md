# Clash Verge × Argus UI

**Windows-only**：以 **Argus（GPUI）** 为 UI 真源，重做 Clash Verge Rev 的 Windows UI 层。

本仓是 **docs + scaffold** 主仓（Rust workspace 空壳 / 计划 / agent 流程），**不是**上游 [`clash-verge-rev`](https://github.com/clash-verge-rev/clash-verge-rev) 的完整 fork，也不整仓抄 Argus 源码。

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
.\scripts\check.ps1      # 对齐 CI：fmt + clippy + check + test
.\scripts\run-stub.ps1   # 跑 cvau stub（尚无真 GPUI 窗）
```

可选：安装 [`just`](https://github.com/casey/just) 后用 `just check` / `just run`。

## 仓库布局

```
crates/cvau-shell   # Windows 壳入口 stub（bin: cvau）
crates/cvau-host    # UiSnapshot / 宿主骨架
crates/cvau-ui      # nav / theme 占位（Argus 目录约定）
docs/               # 用户可读可执行计划
agentdocs/          # 开发迭代流程 + 分析原稿
scripts/            # PowerShell 门禁
.github/workflows/  # ci · release-draft
```

## 文档入口

| 文档 | 说明 |
|------|------|
| **[可执行计划](docs/clash-verge-argus-ui-plan.md)** | 目标、阶段、M1、决策 §6 |
| **[DEV / 迭代全自动](agentdocs/dev-loop.md)** | 本地开发、CI、计划→实现→检查→PR |
| **[Agent 文档索引](agentdocs/README.md)** | agentdocs 总览 |
| [Argus UI 体系](agentdocs/argus-ui-system.md) | 分析原稿 |
| [Verge UI 映射](agentdocs/clash-verge-ui-map.md) | 分析原稿 |

## CI

| Workflow | 作用 |
|----------|------|
| **`ci`** | PR / push `main`：Windows 上 `fmt` + `clippy` + `check` + `test` |
| **`release-draft`** | tag `v*`：创建 Release 草稿骨架 |

## 状态

决策齐备（D1a / D2 / D3b / D4c / D5）。脚手架可 `cargo check`；下一步见计划 §8：契约冻结 → M1 GPUI 壳。  
引入 GPUI 时声明依赖或 `vendor/`，**勿**把 Argus / Verge 整树打进默认提交。
