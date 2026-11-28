# P3f：真系统代理 · 关窗到托盘 · Connections 列增强

> 基线：P3e `1c267d2`+ · Windows-only GPUI  
> 非目标：完整 Verge sysproxy-rs（PAC / RAS 枚举）· TUN · tiny-skia 曲线纹理

## 完成范围

| 项 | 状态 | 说明 |
|----|------|------|
| 真系统代理 | ✅ | WinINET：写 `HKCU\...\Internet Settings` + `InternetSetOption` 刷新 |
| Settings 开关 | ✅ | 启用/关闭；失败 → 状态条错误色；偏好落 `settings.json` `system_proxy` |
| 关窗到托盘 | ✅ | `Window::on_window_should_close` → MinimizeToTray（不销毁）；托盘显示/退出保持 |
| Connections 列 | ✅ | Source / Destination / Rule / Net / Process / Chain / ↓ / ↑（API 字段已有） |

## 系统代理细节

- 端口：Mihomo `GET /configs` → `mixed-port` 优先，否则 `port`；stub / 不可用 → `7890`
- 主机：`127.0.0.1`
- Bypass：本机 + 私网常见段（见 `cvau_host::SYSPROXY_BYPASS`）
- **不是**完整 Verge helper：无 PAC、无按 RAS 连接逐个设置

## 关窗到托盘

- 点标题栏关闭 / Alt+F4 → `should_close=false` + `ShowWindow(SW_HIDE)`
- 托盘菜单「显示主窗口」/ 左键 → Show
- 托盘「退出」→ `cx.quit()`（真正退出）

## 门禁

```powershell
cd X:\code\clash-verge-argus-ui
.\scripts\check.ps1
.\scripts\run-stub.ps1 -Headless
```

## Crate 落点

| Crate | 变更 |
|-------|------|
| `cvau-host` | `sysproxy` 模块 · `Host::set_system_proxy` · `ConnectionRow.source` · configs `mixed-port` |
| `cvau-ui` | Settings 开关 · `on_window_should_close` · Connections 列 · tray 文档 |
