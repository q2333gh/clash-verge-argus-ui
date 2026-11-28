# M1 — Windows GPUI 壳与一类实时数据

> 对应计划 [`docs/clash-verge-argus-ui-plan.md`](../docs/clash-verge-argus-ui-plan.md) §5。  
> 决策：D1a / D2 / D3b（本里程碑不做编辑器）/ D4c（概况带）/ D5。

## 完成范围

| 项 | 状态 |
|----|------|
| GPUI 真窗（非 WebView） | `cvau-shell` → `cvau_ui::run_gpui_app`（`gpui` 0.2.2 crates.io） |
| 导航 ≥3 页 | Home / Proxies / Connections / Settings（侧栏）；M1 最小三页仍为 Proxies/Connections/Settings |
| 一类实时 | stub 流量（概况带 ↑↓）+ 代理虚拟表行窗口；宿主 `Host::tick` |
| 区域失效 | `regions::RegionLedger`：traffic → Vitals；proxy 值 → TableBody；navigate → Nav/Page；scroll 只记 TableBody |
| Theme token | `theme::Palette` 对齐 Argus light/dark；**默认 light**（见 [`argus-light-theme.md`](argus-light-theme.md)） |
| 外置编辑器 | **不做**（D3b） |
| 真 Mihomo | M1 **不做**；已由 **P1** 接 `/connections` — 见 [`p1-realtime-data.md`](p1-realtime-data.md) |

## 截图

![M1 stub](../docs/screenshots/m1-stub.png)

## 如何跑 Demo

```powershell
cd X:\code\clash-verge-argus-ui
.\scripts\check.ps1
.\scripts\run-stub.ps1              # GPUI 窗
.\scripts\run-stub.ps1 -Headless    # 无窗冒烟
# 或：cargo run -p cvau-shell -- --headless
```

**话术**：启动窗 → 点侧栏切换 → 见概况带速率跳动 → Proxies 滚轮滚动表体 → 状态栏显示 vitals/table 计数增加而 nav 在 traffic tick 下不变。

## Crate 落点

| Crate | 职责 |
|-------|------|
| `cvau-host` | `UiSnapshot` / `ProxyRow` / `Host::tick` stub |
| `cvau-ui` | `Desktop` Render、nav、theme、regions、tables |
| `cvau-shell` | bin `cvau`：GPUI 或 `--headless` |

## GPUI 依赖说明

- M1 使用 **crates.io `gpui` 0.2.2**（Windows 原生后端），证明 UI 真源切换成立。  
- Argus **vendored `gpui-pre` 补丁**未引入（计划风险表：许可/维护评估后再做）；目录约定与区域/主题思路对齐 Argus，不整仓抄源码。
