# UI 截图历史

按版本浏览 Clash Verge × Argus UI 的主界面截图（Windows · Argus light 默认）。

当前主图（README 引用）：[`docs/screenshots/latest.png`](screenshots/latest.png)

## v0.1.23 — Stub / cap / API-err signals（#55）

基线：`4eec42c` · 2026-12-04 · Home（light）· stub · Asia/Taipei

![v0.1.23 Home light](screenshots/v0.1.23.png)

同帧副本：[`latest.png`](screenshots/latest.png)

Axis 3 S1：`STUB · demo` 工具栏 chip + 顶栏非 live banner；`CONNECTIONS_CAP` / `DELAY_TEST_LEAF_CAP` 截断时 warning badge；proxies/rules/mode fetch `Err` → keep-last + 状态串（不再 silent stub 注入）。

## v0.1.20 — Traffic/logs fixed-capacity ring buffer（#50）

基线：`54135c9` · 2026-12-04 · Home（light）· stub · Asia/Taipei

![v0.1.20 Home light](screenshots/v0.1.20.png)

同帧副本：[`latest.png`](screenshots/latest.png)

`RingBuffer` 固定容量覆盖最旧样本：`RATE_HISTORY_CAP=60`、`LOGS_CAP=500`、region reasons=32；`CONNECTIONS_CAP=512` 仍为快照 truncate。无界 `Vec`/`drain` 增长路径收束。

## v0.1.19 — Memory leak fix（sparkline GPUI image/atlas）（#47–#48）

基线：`fff3a4f` · 2026-12-03 · Home（light）· stub · Asia/Taipei

![v0.1.19 Home light](screenshots/v0.1.19.png)

同帧副本：[`latest.png`](screenshots/latest.png)

修复 Home 流量曲线每帧 `Image::from_bytes` + 未 `drop_image` 导致的 GPUI 解码/atlas 无界增长（用户报告 ~3.5GB）。复用 `Arc<Image>`、驱逐 stale、connections/logs 硬上限。

## v0.1.17 — First-run welcome + local install（#45）

基线：`a6268f6` · 2026-12-03 · Home（light）· Asia/Taipei

![v0.1.17 Home light](screenshots/v0.1.17.png)

同帧副本：[`latest.png`](screenshots/latest.png)

首次欢迎层 + LOCALAPPDATA 本机安装 / 桌面·开始菜单快捷方式；`scripts/install-local.ps1`。非 NSIS。

## v0.1.16 — Proxy providers strip（#43）

基线：`9914e44` · 2026-12-03 · Home（light）· stub · Asia/Taipei

![v0.1.16 Home light](screenshots/v0.1.16.png)

同帧副本：[`latest.png`](screenshots/latest.png)

Proxies 页：Mihomo `GET/PUT /providers/proxies` 条带（HTTP/File 可刷新 · Compatible 跳过）。非 Verge enhance 内核。

## v0.1.15 — Proxies delay-test cancel（#41）

基线：`ce2c038` · 2026-12-03 · Home（light）· stub · Asia/Taipei

![v0.1.15 Home light](screenshots/v0.1.15.png)

同帧副本：[`latest.png`](screenshots/latest.png)

Proxies：测速进行中工具栏切「取消」；组间 / 叶 chunk 间停；部分 delay 仍写入。

## v0.1.13 — Argus pixel-AA ECG（#33–#36）

基线：`8841ce5` · 2026-11-29 · Home（light）· fallback-stub

![v0.1.13 Home light](screenshots/v0.1.13.png)

同帧副本：[`latest.png`](screenshots/latest.png)

Traffic：Argus `taskbar_draw` 逐像素距离场 AA + monotone 采样 + 50ms EMA；stub 慢波 `(sin+1)/2`（无 `|sin|` 尖谷）。

## v0.1.9 — first ECG pass（#29+#31）

基线：Hermite cubic densify · 2026-11-29 · Home（light）· Auto→fallback-stub

![v0.1.9 Home light](screenshots/v0.1.9.png)

## v0.1.8 — theme.json palette + Fluent tokens（#28）

基线：`7f99982` · 2026-11-29 · Home（light）· stub 数据源 · Release 池 exe 本机拉起

![v0.1.8 Home light](screenshots/v0.1.8.png)

## v0.1.7 — slim half-push（#25）

基线：`988fda5` · 2026-11-29 · Home（light）· stub 数据源

![v0.1.7 Home light](screenshots/v0.1.7.png)

## v0.1.6 — slim invariants（#22+#23）

基线：`45fd014` · 2026-11-29 · Home（light）· stub 数据源

![v0.1.6 Home light](screenshots/v0.1.6.png)

## v0.1.3 — token tighten（geometry → Argus layout/radius）

基线：`f8e0168` · 2026-11-29 · Home（light）· stub 数据源

![v0.1.3 Home light](screenshots/v0.1.3.png)

## 里程碑截图（未挂版本号）

| 标签 | 说明 | 图 |
|------|------|----|
| Argus light | 浅色主题落地后的侧栏 + 概况带 | [argus-light.png](screenshots/argus-light.png) |
| Dark check | 深色主题核对 | [dark-check.png](screenshots/dark-check.png) |
| M1 stub | 最早 GPUI 壳 stub（侧栏 + 概况带 + 代理表） | [m1-stub.png](screenshots/m1-stub.png) |

### Argus light

![Argus light](screenshots/argus-light.png)

### Dark check

![Dark check](screenshots/dark-check.png)

### M1 stub

![M1 stub](screenshots/m1-stub.png)

## 约定

- 功能合入后抓主窗（`run-stub` / `cvau.exe` + PrintWindow），更新 `latest.png`，并另存 `vX.Y.Z.png`。
- 新版本在本页顶部追加一节；README「UI 截图」链到本页。
