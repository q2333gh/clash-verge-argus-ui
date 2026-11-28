# P3b — Logs `/logs` · Rules `/rules` · Home 迷你流量曲线

> 对应计划 [`docs/clash-verge-argus-ui-plan.md`](../docs/clash-verge-argus-ui-plan.md) §3（Logs / Rules / 流量曲线）。  
> 前置：P3 `/traffic` · Home D4c · `/proxies` 已合入 main（`bcc7350`）。

## 完成范围

| 项 | 状态 |
|----|------|
| `/logs` HTTP 流（≡ WS schema） | 后台订阅 → `UiSnapshot.logs`；无核心 / stub → stub 行 |
| Logs 虚拟列表 | 侧栏可点；滚动只失效 TableBody |
| `GET /rules` 只读列表 | 展平为 `RuleRow`；失败/空 → stub |
| Rules 外置编辑 | 页内「外置编辑 D3b」→ `open_settings_in_editor`（已有 D3b） |
| Home 迷你流量曲线 | `RateHistory` 环形缓冲 + `SparklineCache`（仅 `sample_seq` 重建） |
| 无 WS 时 | 仍用 Host tick 的 stub / totals-delta / traffic 采样写入缓冲 |
| RegionLedger | logs/rules 行变 → TableBody；traffic → Vitals |

## `/logs` 契约

- `GET /logs?level=info`：NDJSON 流
- 每行：`{"type":"info","payload":"..."}`（`type` = 级别）
- Secret：`Authorization: Bearer`（与 `/traffic` 相同）

## `/rules` 契约

- `GET /rules` → `{ "rules": [ { "type","payload","proxy","size" }, … ] }`
- UI **只读**；YAML 编辑不走本页，走 D3b 外置编辑器

## 迷你曲线（Argus 取向）

- Host 每 tick `rate_history.push(up, down)`（采样时钟）
- UI `SparklineCache::sync`：仅当 `sample_seq` 变化才重建块字符 sparkline
- **忌**每帧重算 path；当前无 tiny-skia，用 Unicode 块字符表达量级

## Demo

```powershell
cd X:\code\clash-verge-argus-ui
.\scripts\check.ps1
.\scripts\run-stub.ps1 -Headless
.\scripts\run-stub.ps1
# 侧栏：Logs / Rules；Home 见迷你曲线
.\scripts\run-stub.ps1 -MihomoUrl http://127.0.0.1:9090
```

## Crate 落点

| Crate | 变更 |
|-------|------|
| `cvau-host` | `logs` 模块；`GET /rules` + `map_rules`；`LogRow`/`RuleRow`/`RateHistory`；tick 合并 |
| `cvau-ui` | `charts`；Logs/Rules 页；侧栏；sparkline；Region 按因 |
| `cvau-shell` | headless 文案 P3b |
