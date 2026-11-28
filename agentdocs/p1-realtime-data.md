# P1 — 统一实时数据面：Mihomo + Connections 虚拟表

> 对应计划 [`docs/clash-verge-argus-ui-plan.md`](../docs/clash-verge-argus-ui-plan.md) §3 P1。  
> 前置：M1 已合入 main（GPUI 壳 + stub 流量/代理表）。

## 完成范围

| 项 | 状态 |
|----|------|
| 真 Mihomo REST | `GET /connections`（累计流量差分 → 速率）；`GET /version` 探活 |
| 清晰 fallback | `auto` 不可用 → `fallback-stub` + `source_detail` 写明原因 |
| 可切换 stub | CLI/`CVAU_DATA_SOURCE` / 工具栏点击 cycle：`auto → mihomo → stub` |
| Connections 虚拟表 | `VirtualTableState` + id 缓存键；滚动只记 `TableBody` |
| RegionLedger 按因 | traffic → Vitals；row values → TableBody；structure → Page；scroll ≠ traffic |
| 侧栏 = 概况带同源 | 均读 `Desktop.snapshot.up_rate/down_rate`；无第二路 Host 订阅 |
| 代理真源 | P1 仍 stub；**P3 已接** `/proxies`（失败 stub）— 见 [`p3-traffic-home-proxies.md`](p3-traffic-home-proxies.md) |

## 如何配置 Mihomo 地址

| 方式 | 示例 |
|------|------|
| 环境变量 | `CVAU_MIHOMO_URL=http://127.0.0.1:9090`（或 `MIHOMO_API`） |
| Secret | `CVAU_MIHOMO_SECRET=<token>`（或 `MIHOMO_SECRET`）；对应 external-controller secret |
| 数据源 | `CVAU_DATA_SOURCE=auto`（默认）\| `mihomo` \| `stub` |
| CLI | `cargo run -p cvau-shell -- --mihomo-url http://127.0.0.1:9090 --mihomo-secret xxx` |
| 脚本 | `.\scripts\run-stub.ps1 -MihomoUrl http://127.0.0.1:9090 -DataSource auto` |
| 强制 stub | `--stub` 或 `-DataSource stub` |

Clash Verge / Mihomo 的 **external-controller**（常见 `127.0.0.1:9090`）需已开启；有 secret 时必须带上。

**速率说明（历史）**：P1 不接 `/traffic`，用 `/connections` totals 差分估算 B/s。  
**现状**：P3 已接 `/traffic` HTTP 流（≡ WS schema），totals 差分仅作 fallback — 见 [`p3-traffic-home-proxies.md`](p3-traffic-home-proxies.md)。

## Demo

```powershell
cd X:\code\clash-verge-argus-ui
.\scripts\check.ps1
.\scripts\run-stub.ps1 -Headless
.\scripts\run-stub.ps1                                    # auto → 无 Mihomo 则 fallback-stub
.\scripts\run-stub.ps1 -MihomoUrl http://127.0.0.1:9090   # 有控制器时走真源
```

话术：工具栏看 `mihomo` / `fallback-stub` → 侧栏底部与概况带速率一致 → Connections 滚轮虚拟表 → 状态栏 table 计数增、traffic tick 不抬高 nav（navigate 除外）。

## Crate 落点

| Crate | 变更 |
|-------|------|
| `cvau-host` | `HostConfig` / `MihomoClient` / `ConnectionRow` / `ActiveSource`；`tick` 接 REST |
| `cvau-ui` | Connections 虚拟表；侧栏 traffic；工具栏 cycle source；`RegionLedger::apply_tick(&TickOutcome)` |
| `cvau-shell` | CLI/env 解析 |
