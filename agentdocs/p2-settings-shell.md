# P2 — Settings 壳（分组 · 持久化 · D3b）

> 对应计划 [`docs/clash-verge-argus-ui-plan.md`](../docs/clash-verge-argus-ui-plan.md) §3 P2 Settings。  
> 前置：M1 壳、P1 实时数据面已合入 main。

## 完成范围

| 项 | 状态 |
|----|------|
| Settings 分组壳 | 通用 / 外观（theme tokens）/ Mihomo 连接 / 关于 |
| 本地持久化 | `%LOCALAPPDATA%\clash-verge-argus-ui\settings.json` |
| 优先级写清 | **CLI > env(`CVAU_*`) > settings.json > 默认** |
| D3b | 「打开 settings.json（外置编辑器）」+「打开配置目录」；无内嵌编辑器 |
| D5 | 外观切换 `light/dark/system`；Palette 仍走 Argus tokens；**无 css_injection** |
| 热重载 | 「从磁盘重载」读回 json 并 `apply_persisted_connection` |
| 落盘 | 「保存当前到 json」/ 切换主题或 Settings 内切数据源时写入 |

## 配置优先级

```
CLI  (--stub / --data-source / --mihomo-url / --mihomo-secret / --theme)
  >  env  (CVAU_DATA_SOURCE · CVAU_MIHOMO_URL|MIHOMO_API · CVAU_MIHOMO_SECRET|MIHOMO_SECRET · CVAU_THEME)
  >  settings.json
  >  内置默认 (auto · http://127.0.0.1:9090 · theme=light)
```

- CLI / env **不会**写回 `settings.json`。  
- Settings UI 改动只持久化到 json；关于页展示各字段的 `ConfigLayer`（`cli` / `env` / `settings.json` / `default`）。  
- 改 URL / secret：外置编辑 `settings.json` →「从磁盘重载」（P2 壳不做内嵌文本框）。  
- 外观默认 **light**（Argus 浅色）；Settings 可切 Light/Dark/System。详见 [`argus-light-theme.md`](argus-light-theme.md)。

## settings.json 字段

```json
{
  "theme": "light",
  "data_source": "auto",
  "mihomo_url": "http://127.0.0.1:9090",
  "mihomo_secret": null,
  "home_show_cards": false
}
```

`home_show_cards`（P3 / D4c）：默认关；Settings → 外观可切换。详见 [`p3-traffic-home-proxies.md`](p3-traffic-home-proxies.md)。

路径：`cvau_host::settings_path()` → `%LOCALAPPDATA%\clash-verge-argus-ui\settings.json`。

## Demo

```powershell
cd X:\code\clash-verge-argus-ui
.\scripts\check.ps1
.\scripts\run-stub.ps1 -Headless
.\scripts\run-stub.ps1
# Settings 页：切 theme / 数据源 → 保存；打开 json / 目录；外置改完后「从磁盘重载」
```

## Crate 落点

| Crate | 变更 |
|-------|------|
| `cvau-host` | `settings` 模块：`AppSettings` / load·save / open editor·dir；`HostConfig::resolve` + `ConfigLayer`；`persist_settings` / `reload_settings_file` |
| `cvau-ui` | `settings_page`：四分组壳；`ThemeMode::cycle`；工具栏可点切 theme |
| `cvau-shell` | `HostConfig::resolve(Some(args))`；headless 打印 layers + settings 路径 |
