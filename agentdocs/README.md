# Agent 文档索引

本目录供 **agent 无脑执行** 与 **只读分析原稿** 共用。产品计划在 [`docs/`](../docs/clash-verge-argus-ui-plan.md)。

## 必读（执行）

| 文档 | 内容 |
|------|------|
| **[dev-loop.md](dev-loop.md)** | 本地开发、CI、迭代循环（计划→实现→检查→合 main→**Release 池**）、crate 约定、决策表 |
| **[slim-ceiling.md](slim-ceiling.md)** | 删半诚实上限：无功能阉割约 3–6% prod；50% 需砍页 |
| **[windows-release.md](windows-release.md)** | Windows 打包 / **Release 池**：`publish-release.ps1` · 召唤话术 · tag `v*` · 安装运行 |
| **[release-logs/](release-logs/)** | 本机 `publish-release` 日志目录（`*.log` 不入库） |
| **[verge-profiles.md](verge-profiles.md)** | Verge 级 Profiles：远程订阅 / 导入 / 启用热加载 / 删除 · userinfo · **已完成 vs 仍缺** |
| **[providers-proxies.md](providers-proxies.md)** | Mihomo 代理集合：`GET/PUT /providers/proxies` · Proxies 条带 · Compatible 跳过 |
| **[installer-first-run.md](installer-first-run.md)** | 首次欢迎 · LOCALAPPDATA 本机安装 · 桌面/开始菜单快捷方式 · `install-local.ps1` |
| **[icons-i18n-dark.md](icons-i18n-dark.md)** | 侧栏真图标 SVG · zh-CN/en i18n · Dark 快速校对 · **已完成 vs 仍缺** |
| **[ui-polish-debug-overlay.md](ui-polish-debug-overlay.md)** | UI 打磨：Debug overlay 默认关 · 空态/侧栏 · TUN 说明 · **已完成 vs 仍缺** |
| **[p3i-tun-helper.md](p3i-tun-helper.md)** | P3i：TUN 提权 helper · 管理员/wintun 探测 · UAC 重启 · Settings 联动 |
| **[p3h-tun-mode.md](p3h-tun-mode.md)** | P3h：TUN Settings/Home 开关 · PATCH tun.enable · stub 模拟 |
| **[traffic-motion-spec.md](../docs/traffic-motion-spec.md)** | **SPEC ONLY**：流量曲线运动时序（采样 / EMA / scroll / stub 波 / live 对齐）；一快一慢根因与验收 |
| **[p3g-curve-delay-refresh.md](p3g-curve-delay-refresh.md)** | P3g：tiny-skia 曲线 · 测速进度/并行 · Profiles 定时刷新 |
| **[p3f-sysproxy-close-tray.md](p3f-sysproxy-close-tray.md)** | P3f：真 WinINET 系统代理 · 关窗到托盘 · Connections 源/目标/规则列 |
| **[p3e-delay-profiles-sysproxy.md](p3e-delay-profiles-sysproxy.md)** | P3e：Proxies 测速 · 订阅真下载 · 系统代理 disabled · 列表密度 |
| **[p3d-profiles-real-tray.md](p3d-profiles-real-tray.md)** | P3d：真 Windows 托盘 · Profiles 本地目录轻量页 |
| **[p3c-mode-proxy-tray.md](p3c-mode-proxy-tray.md)** | P3c：代理模式 · 选节点 · Windows 托盘 stub |
| **[p3b-logs-rules-curve.md](p3b-logs-rules-curve.md)** | P3b：`/logs` · `/rules` 只读 · Home 迷你流量曲线 |
| **[p3-traffic-home-proxies.md](p3-traffic-home-proxies.md)** | P3：`/traffic` 速率 · Home D4c · `/proxies` 真列表 |
| **[p2-settings-shell.md](p2-settings-shell.md)** | P2：Settings 分组壳 / settings.json / CLI·env 优先级 / D3b |
| **[p1-realtime-data.md](p1-realtime-data.md)** | P1：Mihomo 真源 / fallback / Connections 虚拟表 / 配置 |
| **[m1-gpui-shell.md](m1-gpui-shell.md)** | M1 完成范围、Demo 跑法、GPUI 依赖说明 |
| **[argus-light-theme.md](argus-light-theme.md)** | 默认 light · Argus theme.json tokens · Settings 外观切换 |
| [Argus light 截图](../docs/screenshots/argus-light.png) | 浅色侧栏 + 概况带 |
| [M1 stub 截图](../docs/screenshots/m1-stub.png) | 侧栏 + 概况带 + 代理表 |

一口令：`.\scripts\check.ps1`（或 `just check`）。

## 分析原稿（只读参考）

| 文档 | 内容 |
|------|------|
| [argus-ui-system.md](argus-ui-system.md) | Argus（GPUI）UI/UX 与高性能界面体系 |
| [clash-verge-ui-map.md](clash-verge-ui-map.md) | Clash Verge Rev UI 层映射 |

## 已锁定决策（摘要）

| ID | 决定 |
|----|------|
| **D1a** | 上游 ≥2.6.0 |
| **D2** | Win-only + Argus GPUI |
| **D3b** | 外置编辑器为主 |
| **D4c** | 混合 Home |
| **D5** | Argus 主题；**默认 light**；废弃 css_injection |

完整表与阶段见 [`docs/clash-verge-argus-ui-plan.md`](../docs/clash-verge-argus-ui-plan.md)。仓根 [`README.md`](../README.md) 同步同一决策。

## CI / Release / 截图

- **每次 land → CI**：Workflow **`ci`**（fmt / clippy / check / test + **release build**）  
- Workflow **`release-draft`**：`v*` tag / `workflow_dispatch` → Windows exe + Release 草稿（备份）  
- **Release 池（主路径）**：合 main 后 `.\scripts\publish-release.ps1` → 上传 → **覆盖稳定路径并启动**（禁止只报链接）  
- **稳定验收路径**：`X:\code\clash-verge-argus-ui\dist\cvau.exe`（`build` / `publish` / `launch-released` 覆盖；`launch-stable.ps1` 打开）  
- 已有 Release：`.\scripts\launch-released.ps1`  
- **截图历史**：[`docs/screenshot-history.md`](../docs/screenshot-history.md)  

详见 [dev-loop.md §3.0](dev-loop.md) · [windows-release.md](windows-release.md)。
