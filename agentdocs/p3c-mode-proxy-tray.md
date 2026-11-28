# P3c — 代理模式 · 选节点 · Windows 托盘 stub

> 对应计划 [`docs/clash-verge-argus-ui-plan.md`](../docs/clash-verge-argus-ui-plan.md) 壳层 / Mihomo 控制面。  
> 前置：P3b `/logs` · `/rules` · 迷你曲线已合入 main（`3dc1bd8`）。

## 完成范围

| 项 | 状态 |
|----|------|
| 代理模式 Global / Rule / Direct | 顶栏三段按钮 → `PATCH /configs` `{mode}`；stub 仅改快照 |
| 读回模式 | tick 节流 `GET /configs` → `UiSnapshot.proxy_mode` |
| Proxies 选节点 | 行点击 → `PUT /proxies/{group}` `{"name"}`；stub 本地 `selected` |
| 失败反馈 | `ActionNotice` → 底栏状态条警告色（失败钉住直至下次操作） |
| Windows 托盘 | **清晰 stub**：工具栏 最小化/显示/退出；无系统图标 |
| RegionLedger | `mode_changed` → Toolbar |

## Mihomo 契约

```http
PATCH /configs
{"mode":"rule"|"global"|"direct"}

GET /configs
→ { "mode": "rule", ... }

PUT /proxies/{group}
{"name":"<member>"}
```

- `group` 路径段百分号编码（空格/中文）。
- Secret：`Authorization: Bearer`（与现有客户端相同）。

## 托盘 stub 说明

**为何不做真托盘（本切片）**

1. 真系统托盘常用 `tray-icon` + `muda`，但需与 GPUI **WindowHandle** 的 hide/show、关闭拦截绑定。
2. 本仓尚未引入 Argus 式 `platform/` 窗口钩子；硬接 crate 无法完成「最小化到托盘后窗口真正消失」。
3. 因此交付 **动作通道 + 状态字**（`cvau_ui::tray::TrayStub`），工具栏可演示语义；Exit **不** `process::exit`（保护 headless/测试）。

**下一步（真托盘）**

1. 壳层保存 `WindowHandle`；`MinimizeToTray` → hide；菜单 `Show` → show。
2. 引入 `tray-icon`，在 ticker / 后台泵 `TrayIconEvent`。
3. Exit → `cx.quit()` + 停 Host feeds。

## Demo

```powershell
cd X:\code\clash-verge-argus-ui
.\scripts\check.ps1
.\scripts\run-stub.ps1 -Headless
.\scripts\run-stub.ps1
# 顶栏：Global / Rule / Direct；Proxies 点行选节点；托盘按钮看底栏 stub 文案
.\scripts\run-stub.ps1 -MihomoUrl http://127.0.0.1:9090
```

## Crate 落点

| Crate | 变更 |
|-------|------|
| `cvau-host` | `ProxyMode` · `ActionNotice` · `patch_mode` / `select_proxy` / `fetch_mode` |
| `cvau-ui` | 顶栏模式切换 · Proxies 点击 · `tray` stub · 状态条 toast |
| `cvau-shell` | headless / 启动文案 P3c |
