# 侧栏真图标 · 基础 i18n · Dark 快速校对

> 承接 [`ui-polish-debug-overlay.md`](ui-polish-debug-overlay.md) 仍缺项中的可交付切片。  
> **仍未宣称产品完成**——见下方「已完成 vs 仍缺」。

## 本轮完成

| 项 | 状态 | 说明 |
|----|------|------|
| 侧栏真图标 SVG | ✅ | Lucide 取向嵌入 `resources/icons/*.svg`；`AssetSource` + `svg()`；stroke 1.875 贴 Argus |
| 基础 i18n | ✅ | `locales/zh-CN.json` · `locales/en.json`；Settings 语言：跟随系统 / 简中 / English |
| Dark 快速校对 | ✅ | Settings 切 Dark 走同一 Palette；System 读 `AppsUseLightTheme`；对比单测 |
| 门禁 / 文档 / 截图 | ✅ | `check.ps1` · 本文档 · `latest.png`（light）· `dark-check.png` |

## 用法

```powershell
cd X:\code\clash-verge-argus-ui
.\scripts\check.ps1
.\scripts\run-stub.ps1
# Settings → 语言：跟随系统 / 简体中文 / English
# Settings → 主题：浅色 / 深色 / 跟随系统
```

环境变量：`CVAU_LOCALE=zh-CN|en|system` · `CVAU_THEME=light|dark|system`

## Crate / 资源落点

| 路径 | 变更 |
|------|------|
| `resources/icons/` | home / proxies / profiles / connections / rules / logs / settings.svg |
| `locales/` | zh-CN.json · en.json |
| `cvau-ui` | `assets` · `i18n` · 侧栏 `svg()` · Settings 语言按钮 |
| `cvau-host` | `AppSettings.locale` · `system_prefers_dark` · `set_locale` |

## 已完成 vs 仍缺（更新后）

| 项 | 状态 |
|----|------|
| 真图标资源 | ✅ 本轮（侧栏）；其它页面装饰图标未铺 |
| 基础 i18n zh-CN / en | ✅ 本轮（侧栏 + Settings 壳 + 空态）；全页文案未尽翻 |
| Dark 快速校对 | ✅ 本轮（不破布局 / token 对比）；未做产品级暗色视觉精修 |
| Verge 级 Profiles | ✅ 见 [`verge-profiles.md`](verge-profiles.md) |
| TUN 提权 helper | ✅ 最小路径 — [`p3i-tun-helper.md`](p3i-tun-helper.md) |
| 安装器 / 首次引导 | ✅ 最小欢迎+本机安装（v0.1.17）— 非 NSIS；见 [`installer-first-run.md`](installer-first-run.md) |
| 测速取消 UX | ✅ 组间/叶 chunk 取消 · 工具栏切换（v0.1.15） |
| Proxy providers UI | ✅ Mihomo 集合列表/刷新（v0.1.16）— 非 enhance 内核 |
| 无障碍全面核验 | ❌ |
