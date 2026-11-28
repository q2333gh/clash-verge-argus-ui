# P3h：TUN 模式开关

> 基线：P3g `7d94aab` · Windows-only GPUI  
> 非目标：安装/签名 wintun · 服务模式提权 · 完整 Verge TunViewer 字段编辑  
> 后续：P3i 最小提权 helper — [`p3i-tun-helper.md`](p3i-tun-helper.md)

## 完成范围

| 项 | 状态 | 说明 |
|----|------|------|
| Settings TUN 开关 | ✅ | `btn-tun-toggle` → `Host::set_tun_enable` |
| Home TUN | ✅ | 概况带 TUN 统计；主工作区快捷按钮；可选卡片 |
| Mihomo API | ✅ | `PATCH /configs` `{"tun":{"enable":bool}}`；`GET /configs` 同步 |
| stub 模拟 | ✅ | 无核心仅改 `UiSnapshot.tun_enable` + 温和「演示模式」文案（管理员/wintun 见 Settings） |
| 失败状态条 | ✅ | `last_action.ok=false` → 底栏错误色 |
| 周期同步 | ✅ | 与 mode 同节流：`fetch_configs` 写回 mode + tun |

## 约定

- **真核心**：成功/失败均走 `ActionNotice`；失败不翻转开关。
- **stub / fallback-stub**：本地模拟 ON/OFF；提示「真核心需管理员权限与 wintun/驱动」。
- **不持久化** `settings.json`（与 `proxy_mode` 一致；真源以核心为准）。

## 门禁

```powershell
cd X:\code\clash-verge-argus-ui
.\scripts\check.ps1
.\scripts\run-stub.ps1 -Headless
```

## Crate 落点

| Crate | 变更 |
|-------|------|
| `cvau-host` | `ConfigsPayload.tun` · `patch_tun_enable` · `UiSnapshot.tun_enable` · `set_tun_enable` |
| `cvau-ui` | Settings TUN 分组 · Home 概况/按钮 · `toggle_tun` |
