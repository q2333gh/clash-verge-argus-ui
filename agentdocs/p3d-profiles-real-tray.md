# P3d — 真 Windows 托盘 · Profiles 轻量页

> 对应计划 [`docs/clash-verge-argus-ui-plan.md`](../docs/clash-verge-argus-ui-plan.md)。  
> 前置：P3c 已合 main（`18a0521` / PR #6）。

## 完成范围

| 项 | 状态 |
|----|------|
| 系统托盘 `tray-icon` | 通知区图标 + 右键：显示 / 隐藏到托盘 / 退出 |
| 主窗显隐 | Win32 `ShowWindow(SW_HIDE/SHOW)` + `activate_window` |
| 工具栏托盘按钮 | 与菜单共用 `TrayAction`；Exit → `cx.quit()` |
| Profiles 侧栏页 | 本地 `%LOCALAPPDATA%\clash-verge-argus-ui\profiles\` 列表 |
| D3b | 打开目录 / 点行外置编辑；刷新按钮 |
| 更新订阅 | **stub 按钮**（未接 Verge enhance / provider） |

## 为何 Profiles 用本地目录

Mihomo external-controller **没有** Clash Verge 式「订阅档案 CRUD」API（`/proxies` / `/providers/proxies` 是运行时代理/提供者，不是 Verge Profiles 订阅列表）。  
本切片以本地 `profiles/` 目录为列表真源；订阅拉取/增强留给后续。

## 托盘限制（必读）

1. **GPUI 0.2.2 Windows**：`App::hide()` 为空实现；不能靠 GPUI 平台 hide。
2. **真隐藏**依赖启动时从 `raw_window_handle` 抓到的 **HWND** + `user32!ShowWindow`；无 HWND 时仅改状态字。
3. **未拦截标题栏关闭**：点 × 仍销毁窗口，不是「关到托盘」。后续可加 close 钩子。
4. 菜单/点击在 UI **tick** 里 `try_recv` 泵送，最坏延迟约一个 tick（未接 winit `EventLoopProxy` 唤醒）。
5. `--headless` / 单元测试 **不**创建系统图标；Exit 在无窗路径只记 `exit_requested`。
6. 托盘图标为程序生成的 16×16 RGBA 色块，**非**品牌 ICO 资源。

## Demo

```powershell
cd X:\code\clash-verge-argus-ui
.\scripts\check.ps1
.\scripts\run-stub.ps1 -Headless
.\scripts\run-stub.ps1
# 侧栏 Profiles：刷新 / 打开目录 / 点行编辑 / 更新订阅 stub
# 托盘：右键菜单或顶栏「托盘·最小化」
```

## Crate 落点

| Crate | 变更 |
|-------|------|
| `cvau-host` | `profiles` 模块：`list_profiles` / D3b 打开 / 更新 stub |
| `cvau-ui` | `tray` 真托盘；`profiles_page`；侧栏 Profiles；`WindowHandle` tick 泵事件 |
| `cvau-shell` | 启动文案 P3d |

## 依赖

- `tray-icon` 0.27（含 `muda` 菜单）
- `raw-window-handle` 0.6（取 HWND）
