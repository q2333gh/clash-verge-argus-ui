# Clash Verge × Argus UI

用 **Argus（GPUI）** 高性能 UI/UX 重做 **Clash Verge Rev** 的 Windows UI 层——本仓库存放**计划与 agent 分析文档**，不是业务代码实现仓。

## 已锁定（btwl）

| ID | 决定 |
|----|------|
| **平台 / D2** | **Windows only** + **Argus GPUI 全套**；否决「模式先行留 Tauri WebView」 |
| **D1** | **(a)** 上游 `clash-verge-rev` ≥2.6.0 为实施基线 |
| **D3** | **(b)** 外置编辑器为主（小场景可辅 GPUI 简易编辑） |
| **D4** | **(c)** 混合 Home：默认概况带，高级可恢复卡片 |
| **D5** | 沿用 **Argus** `token` / `theme.json`；**废弃 `css_injection`**，不另起 Verge 主题 |
| **WebView** | 现有 Tauri WebView + React/MUI 视为**过渡 / 可废弃**，不作为 UI 真源 |

## 文档入口

- **[可执行计划](docs/clash-verge-argus-ui-plan.md)**（决策已全部锁定，可进入实施）
- **[Agent 分析原稿索引](agentdocs/README.md)**（Argus UI 体系、Clash Verge UI 映射）

## 状态

计划决策齐备（Win + Argus/GPUI；D1/D3/D4/D5 已锁）。下一步见计划 §8：契约冻结 → M1 GPUI 壳。  
本仓**不包含** Argus / Clash Verge 业务源码改动。
