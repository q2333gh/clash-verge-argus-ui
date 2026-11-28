# Clash Verge × Argus UI

用 **Argus（GPUI）** 高性能 UI/UX 重做 **Clash Verge Rev** 的 Windows UI 层——本仓库存放**计划与 agent 分析文档**，不是业务代码实现仓。

## 已锁定

| 项 | 决定 |
|----|------|
| **平台** | **Windows only**；近端不做 macOS / Linux UI 对等 |
| **UI** | **全套复用 Argus GPUI**（区域缓存、自绘虚拟表、曲线纹理+合成、语义 token、动效体系） |
| **WebView** | 现有 Tauri WebView + React/MUI 视为**过渡 / 可废弃**，不作为 UI 真源 |

## 文档入口

- **[可执行计划](docs/clash-verge-argus-ui-plan.md)**（草稿；按已锁定决策编写）
- **[Agent 分析原稿索引](agentdocs/README.md)**（Argus UI 体系、Clash Verge UI 映射）

## 仍待拍板

见计划 §6：

| ID | 议题 |
|----|------|
| **D1** | 产品基线仓（上游 ≥2.6.0 / fork 2.3.1 / 变基） |
| **D3** | 配置/YAML 编辑器策略（外置编辑器推荐） |
| **D4** | Home 信息架构 |
| **D5** | 主题扩展（废弃 `css_injection`） |

## 状态

计划为**草稿**：方向已锁（Win + Argus/GPUI 全套），里程碑与决策项仍可能随拍板调整。  
本仓**不包含** Argus / Clash Verge 业务源码改动。
