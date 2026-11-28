# Argus 浅色主题（默认 light）

> 对照本机 Argus：`X:\code\argus01\Argus\resources\theme.json`  
> 本仓镜像：[`resources/theme.json`](../resources/theme.json)  
> 偏好：UI 默认 Argus light；不暗色优先。

## 完成范围

| 项 | 状态 |
|----|------|
| 默认 `theme=light` | `AppSettings` / `HostConfig` / `ThemeMode::default` |
| Palette 对齐 Argus light/dark | accent / ink / window-bg / layer / net↑ / cpu↓ / danger / io warning |
| System 回退 | Windows 读 `AppsUseLightTheme`；失败 → **light** |
| Settings 外观 | Light / Dark / System 显式按钮 + 循环 |
| 侧栏 / 概况 / 表 / 按钮 | 选中条 + selected@15%、control 面、toolbar 48 |

## Token 对照（light）

| Token | Argus | 用途 |
|-------|-------|------|
| `accent` | `#0067c0` | 强调 / 选中条 |
| `window-bg` | `#f3f3f3` | 窗底 |
| `ink` / `ink-2` / `ink-3` | `#1b1c22` / `#5b5f6d` / `#8e92a0` | 文字阶 |
| `layer` / `layer-strong` | 白 0.5 / 0.78 | 侧栏·卡片·表头 |
| `upload`（net） | `#1f9d55` | 上行 |
| `download`（cpu） | `#0a8bbd` | 下行 |
| `danger` / `warning`(io) | `#c42b1c` / `#c27a00` | 错误 / 警告 |
| `selected` | accent@15% | 行/侧栏选中底 |

## Demo

```powershell
cd X:\code\clash-verge-argus-ui
.\scripts\check.ps1
.\scripts\run-stub.ps1 -- --theme light
# Settings → 外观：Light / Dark；默认应为浅灰窗底 + 蓝 accent
```

## 截图

![Argus light](../docs/screenshots/argus-light.png)

## Crate 落点

| Crate | 变更 |
|-------|------|
| `cvau-ui` | `theme::Palette` / `ThemeMode` 默认 Light；侧栏指示条；Settings 三按钮 |
| `cvau-host` | `default_theme=light`；`HostConfig` 默认 light |
| `resources/` | Argus `theme.json` 镜像 |
