# P3 — `/traffic` 速率 · Home D4c · `/proxies` 真列表

> 对应计划 [`docs/clash-verge-argus-ui-plan.md`](../docs/clash-verge-argus-ui-plan.md) §3（Home 混合 / 代理真源 / 流量实时）。  
> 前置：M1 壳、P1 实时数据面、P2 Settings 壳已合入 main。

## 完成范围

| 项 | 状态 |
|----|------|
| `/traffic` 实时速率 | HTTP 流订阅（与 WS **同 schema**）；写入统一 `UiSnapshot.up_rate/down_rate` |
| totals 差分 fallback | `/traffic` 样本过期（>2.5s）或未就绪 → `/connections` uploadTotal/downloadTotal 差分 |
| `RateSource` | 快照字段：`traffic` / `totals-delta` / `stub`；概况带与 source_detail 可见 |
| Home D4c | 默认：Argus 式概况数字带 + 主工作区；可选简单卡片区 |
| 卡片开关 | `settings.json` → `home_show_cards`；Settings → 外观 可切换并落盘 |
| `/proxies` 真列表 | `GET /proxies` 展平策略组成员；失败或空 → stub |
| RegionLedger | 仍按因：traffic → Vitals；proxy 结构/值 → TableBody/Page |

## `/traffic` 契约（文档化）

Mihomo external-controller：

- 路径：`GET /traffic`（**HTTP chunked 流** 或 **WebSocket**；本仓用 HTTP 流，避免额外 WS crate）
- 每秒一条 JSON：`{"up":B/s,"down":B/s,"upTotal":?, "downTotal":?}`
- Secret：HTTP `Authorization: Bearer`；WS 也可用 `?token=`

侧栏迷你速率与概况带 / Home 概况数字 **同一** `UiSnapshot`，无第二路订阅。

## settings.json 增量

```json
{
  "theme": "light",
  "data_source": "auto",
  "mihomo_url": "http://127.0.0.1:9090",
  "mihomo_secret": null,
  "home_show_cards": false
}
```

`home_show_cards` 默认 `false`（仅概况数字 + 主工作区）。

## Demo

```powershell
cd X:\code\clash-verge-argus-ui
.\scripts\check.ps1
.\scripts\run-stub.ps1 -Headless
.\scripts\run-stub.ps1 -MihomoUrl http://127.0.0.1:9090
# Home：概况数字带；Settings → 开启 Home 简单卡片区
# 工具栏 / 概况带看 rate=traffic 或 totals-delta；Proxies 页为真列表（失败仍 stub）
```

## Crate 落点

| Crate | 变更 |
|-------|------|
| `cvau-host` | `traffic` 模块（后台流）；`RateSource`；`tick` 优先 traffic；`GET /proxies` + `map_proxies`；`home_show_cards` |
| `cvau-ui` | Home D4c 布局；Settings 卡片开关；vitals 显示 `rate_source` |
| `cvau-shell` | 无 CLI 增量（卡片走 settings.json） |
