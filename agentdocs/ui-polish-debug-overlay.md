# UI 打磨：Debug overlay + Argus light 空态

> 分支目标：普通用户默认干净；开发调试可开关；TUN 限制说清楚但不吓人。  
> **仍未宣称产品完成**——见下方「已完成 vs 仍缺」。

## 本轮完成

| 项 | 状态 | 说明 |
|----|------|------|
| Debug overlay 默认关 | ✅ | `AppSettings.debug_overlay` / `UiSnapshot.debug_overlay`；Settings 外观区开关 |
| 隐藏 `regions: vitals×…` | ✅ | 概况带仅在 Debug 开时显示 regions / src / rate |
| stub / 技术文案收进 Debug | ✅ | Home tick 明细、曲线 seq、测速 API、virtual 列表源、D3b 字样等 |
| 侧栏视觉层级 | ✅ | 字形锚点 + accent 指示条；Traffic 标签去 jargon |
| 空态文案 | ✅ | Proxies / Profiles 空态面向用户；stub 提示仅 Debug |
| TUN 限制说明 | ✅ | Settings：管理员 + wintun 写清楚；演示模式无网卡；失败=底栏提示色 |
| 截图 / 门禁 / agentdocs | ✅ | `docs/screenshots/latest.png` · `check.ps1` · 本文档 |

## 仍缺（未宣称完成）

| 项 | 说明 |
|----|------|
| 真图标资源 | ✅ 侧栏 SVG 已落地 — 见 [`icons-i18n-dark.md`](icons-i18n-dark.md)；其它页装饰图标未铺 |
| 基础 i18n | ✅ zh-CN / en + Settings/系统 — 见同上；全页文案未尽翻 |
| Dark 快速校对 | ✅ Settings 切 Dark 不破布局 / System OS 探测 — 见同上；产品级暗色精修未做 |
| Verge 级 Profiles | ✅ CRUD/热加载已落地 — 见 [`verge-profiles.md`](verge-profiles.md)；enhance 内核仍无；proxy providers 见 [`providers-proxies.md`](providers-proxies.md) |
| TUN 提权 helper | ✅ 最小路径已落地 — 见 [`p3i-tun-helper.md`](p3i-tun-helper.md)；仍无 Service Mode |
| 安装器体验 | ✅ 最小首次引导 + 本机安装助手（v0.1.17）；正式 NSIS 未做 |
| 测速 UX | 有进度 + **取消**（v0.1.15）；无线程池可视化 |
| 无障碍全面核验 | 未做 |

## Demo

```powershell
cd X:\code\clash-verge-argus-ui
.\scripts\check.ps1
.\scripts\run-stub.ps1
# Settings → 外观 → 开启 Debug overlay → 概况带出现 regions: vitals×…
```

## Crate 落点

| Crate | 变更 |
|-------|------|
| `cvau-host` | `debug_overlay` 持久化 · TUN 演示文案 |
| `cvau-ui` | vitals/侧栏/空态/Settings Debug 开关 · 用户向文案 |
