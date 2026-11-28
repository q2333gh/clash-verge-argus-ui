# Clash Verge Rev UI 层映射（只读）

**分析对象**：`q2333gh/clash-verge-rev` shallow clone → `/tmp/clash-verge-rev`  
**Fork 快照**：`c423fe9` · `Release 2.3.1` · `2025-06-18 20:42:13 +0800`（Asia/Taipei）· 分支 `main`  
**上游对照**：`clash-verge-rev/clash-verge-rev` `dev` → `/tmp/clash-verge-rev-upstream`，`2.6.0`（`055dbf5`）。Fork **明显偏旧**；上游已重构路由（`createBrowserRouter` + `_navigation`）、拆出 `layout-sidebar` / `notice-manager` 等。下文以 **fork 2.3.1** 为主映射；差异仅作重做基线风险提示。

**约束**：未改代码、未开 PR。

---

## 1. 技术栈摘要

| 层 | 技术 |
|---|---|
| 壳 | **Tauri 2.5.x**（`@tauri-apps/api` / CLI `2.5.0`，Rust `tauri 2.5.1`） |
| 前端 | **React 19.1** + **Vite**（`root: src`，端口 3000）+ TypeScript |
| 路由 | **react-router-dom 7.6** · `BrowserRouter` + `useRoutes(routers)` |
| UI 组件库 | **MUI 7**（`@mui/material` / `icons-material` / `lab`）+ **Emotion**；表格用 **`@mui/x-data-grid`** |
| 数据 | **SWR 2**（轮询 + mutate）+ **SWR Subscription**（WS）；少量 **zustand**（日志） |
| 实时 | **sockette** → Mihomo `external-controller` 的 `/traffic` `/connections` `/logs` |
| HTTP | **axios** → 同一 Mihomo REST API；另有 Tauri `invoke` 包装代理缓存 |
| 编辑器 | **monaco-editor** + `monaco-yaml` + `react-monaco-editor`（profile / DNS / rules / groups / proxies） |
| 列表/拖拽 | **react-virtuoso**；**@dnd-kit**（profiles / test） |
| 图表 | **chart.js** + **react-chartjs-2**（流量图） |
| i18n | **i18next** + **react-i18next** · `src/locales/{zh,zhtw,en,...}.json` |
| 状态辅助 | **foxact**（`create-context-state` / `ComposeContextProvider` / `use-local-storage`）、**ahooks** |
| 样式 | SCSS（`src/assets/styles/*`）+ MUI `sx` / `ThemeProvider` + 运行时注入 CSS 变量与 `css_injection` |
| 包管理 | **pnpm**；后端 **Cargo**，核心 sidecar `verge-mihomo` / `verge-mihomo-alpha` |

**规模（fork）**：约 104 个 `.tsx`、34 个 `.ts`；`src/components` 下约 89 个组件文件。

---

## 2. 目录结构（UI 相关）

```
/tmp/clash-verge-rev/
├── package.json / vite.config.mts / tsconfig.json
├── src/                          # Vite root = 前端
│   ├── main.tsx                  # 入口：上下文 + BrowserRouter + Layout
│   ├── App.tsx                   # 备用/简化入口（实际主路径是 main.tsx）
│   ├── index.html
│   ├── pages/                    # 页面 + 路由表 + 布局 + 主题默认值
│   │   ├── _routers.tsx
│   │   ├── _layout.tsx           # 壳：侧栏 + 流量 + Theme/SWR/事件/启动握手
│   │   ├── _theme.tsx
│   │   ├── home|proxies|profiles|connections|rules|logs|unlock|settings|test.tsx
│   ├── components/
│   │   ├── base/                 # BasePage / Dialog / Empty / NoticeManager …
│   │   ├── layout/               # 侧栏项、流量图、主题 hook、更新按钮
│   │   ├── home|proxy|profile|connection|rule|log|setting|test|shared/
│   ├── providers/app-data-provider.tsx   # 全局代理/规则/WS 数据
│   ├── hooks/                    # use-verge / use-clash / use-profiles …
│   ├── services/                 # cmds(invoke) · api(axios) · states · i18n · logs
│   ├── locales/
│   ├── assets/{styles,image,fonts}/
│   ├── utils/                    # websocket · uri-parser · parse-traffic …
│   └── polyfills/
└── src-tauri/
    ├── tauri.conf.json           # productName Clash Verge · frontendDist ../dist
    ├── src/cmd/                  # #[tauri::command] 按域拆分
    ├── src/config|core|enhance|feat|…
    └── src/lib.rs                # generate_handler![…]
```

后端 UI 相关能力还在：`core/tray`、`feat/window`、`module/lightweight`、`cmd/media_unlock_checker.rs` 等——托盘 / 轻量模式 / 解锁检测不在 WebView 内完成。

---

## 3. 主要页面与路由

定义于 `src/pages/_routers.tsx`，侧栏由 `_layout.tsx` 的 `List` + `LayoutItem` 渲染。

| path | 页面组件 | 功能概要 |
|------|----------|----------|
| `/home` | `HomePage` | 可配置卡片墙：配置、当前代理、模式、TUN、流量、系统/Clash 信息、测速、IP |
| `/` | `ProxiesPage` | 代理组 / 模式切换（默认首页） |
| `/profile` | `ProfilesPage` | 订阅/本地配置 CRUD、拖拽排序、增强 merge/script、Monaco 编辑 |
| `/connections` | `ConnectionsPage` | 实时连接表/列表（Virtuoso / DataGrid） |
| `/rules` | `RulesPage` | 规则列表 + provider 刷新 |
| `/logs` | `LogsPage` | 全局日志 WS + 过滤 |
| `/unlock` | `UnlockPage` | 流媒体解锁检测（`get_unlock_items` / `check_media_unlock`） |
| `/settings` | `SettingsPage` | System / Clash / Verge Basic / Verge Advanced 四块 |
| （无独立路由） | `test.tsx` 仍在 `pages/` | 测速页；路由表 **未挂** `TestPage`，测速主要在 Home 的 `TestCard` |

导航图标：MUI 圆角图标 + `assets/image/itemicon/*.svg` 双套。  
`IVergeConfig.start_page` 可在布局里 `navigate(start_page, { replace: true })`。

**上游差异**：`2.6.0` 改为 `createBrowserRouter` + `navItems`（`_navigation.tsx`），Layout 子路由；无独立 `test` 导航项结构也不同。重做若对齐最新上游，勿死绑 fork 的 `useRoutes` 表。

---

## 4. 状态与 IPC 边界

### 4.1 前端状态分层

1. **foxact Context**（`services/states.ts`）：`ThemeMode` / `LoadingCache` / `UpdateState`；`localStorage`：`enable-log`、`connections-setting`。
2. **SWR keys**：`getVergeConfig`、`getClashInfo`、`getRuntimeConfig`、`getProxies`、`getClashConfig`、`getRules`、providers、`getSystemProxy`、`appUptime` 等；`mutate(...)` 与 Tauri 事件联动刷新。
3. **`AppDataProvider`**：聚合 proxies / rules / config / sysproxy / providers；**WS** 推送 connections / traffic / memory；暴露 `refresh*` / `refreshAll`。
4. **zustand**：`global-log-service` / `use-log-data` 管日志环形缓冲。
5. **页面局部**：大量 `useState` + `useLocalStorage`（解锁结果、日志级别、首页卡片开关等）。

### 4.2 双通道数据面（核心架构）

```
┌──────────── WebView (React) ────────────┐
│  cmds.ts  ──invoke──► Tauri commands    │  配置/Profile/系统代理/服务/备份…
│  api.ts   ──HTTP/WS─► Mihomo controller │  /configs /proxies /rules /traffic…
└─────────────────────────────────────────┘
```

- **Tauri IPC**（`services/cmds.ts` ↔ `src-tauri/src/cmd/*` ↔ `lib.rs` `generate_handler!`）：  
  profiles、verge/clash 配置 patch、core 启停与换核、系统代理、服务安装、WebDAV、UWP、轻量模式、UI 就绪握手（`notify_ui_ready` / `update_ui_stage`）、解锁检测等。
- **Clash/Mihomo API**（`services/api.ts`）：axios 基址来自 `get_clash_info` 的 `server` + `secret`；代理选择、规则、geo、连接关闭等多走 REST；延迟测试可走 `clash_api_get_proxy_delay`（IPC）或 REST。
- **代理列表混合**：`getProxies()` 同时 `invoke("get_proxies")` + `invoke("get_providers_proxies")` 再在前端拼装 groups/records——**缓存与拼装逻辑在前端**。

### 4.3 事件总线（Tauri `listen` / `emit`）

常见事件名：

| 事件 | 作用 |
|------|------|
| `verge://refresh-clash-config` | 重建 axios、mutate 代理/配置 |
| `verge://refresh-verge-config` | mutate verge / sysproxy |
| `verge://notice-message` | 导入订阅、配置校验等通知 → `NoticeManager` |
| `verge://hide-window` / `show-window` | 窗口显隐 |
| `verge://startup-completed` | 触发 UI 初始化握手 |
| `profile-changed` | `AppDataProvider` 强制 `force_refresh_proxies` |
| `verge://timer-updated` | profile 定时更新 UI |
| `verge://test-all` | 批量延迟测试 |

布局内还有冗长的 `handleNoticeMessage` status 字符串协议（`import_sub_url::*`、`config_validate::*`、`config_core::*` 等）。

### 4.4 UI 就绪握手（壳耦合）

`_layout.tsx` 启动流程：监听 `startup-completed` → 阶段 `Loading` / `DomReady` / `ResourcesLoaded` → `notify_ui_ready`；含 1.5s / 5s 兜底超时。这是 **WebView 与 Rust 窗口生命周期** 的硬耦合，Argus/GPUI 重做时必须重新设计等价握手或去掉该协议。

---

## 5. 主题 / 样式

- **默认色板**：`pages/_theme.tsx` → `defaultTheme` / `defaultDarkTheme`（类 iOS：`#007AFF` / 深色 `#2E303D`）。
- **运行时主题**：`components/layout/use-custom-theme.ts`  
  - 读 `verge.theme_mode`（`light|dark|system`）与 `theme_setting`  
  - `createTheme`（MUI）+ DataGrid 语言包  
  - 写 CSS 变量：`--primary-main`、`--background-color`、`--divider-color`、滚动条等  
  - 注入 `<style#verge-theme>`：全局滚动条 / Dialog / **`theme_setting.css_injection` 用户自定义 CSS**  
  - 同步 `appWindow.setTheme` / `onThemeChanged`
- **布局样式**：`assets/styles/layout.scss`（`.layout` 左右分栏）、`page.scss`（`.base-page`）、`font.scss`（Twemoji on Windows）。
- **硬编码色**：多处组件直接写 `#282a36` / `#1e1f27` / `#ffffff`（如 `settings.tsx`、`BasePage`），与主题系统并存——重做时需统一 token，否则 GPUI 主题层会分裂。

侧栏结构（CSS 类）：`layout__left`（logo / `the-menu` / `the-traffic`）+ `layout__right`（`the-bar` + `the-content`）。Linux 额外圆角边框。

---

## 6. 设置页与 Profile 编辑面（功能密度）

**Settings** 四块组件：

- `setting-system.tsx` — 系统代理、TUN、自启、服务模式等  
- `setting-clash.tsx` — 端口、控制器、DNS、内核等  
- `setting-verge-basic.tsx` / `setting-verge-advanced.tsx` — 外观、热键、备份、杂项  

**`components/setting/mods/`** 大量 Viewer 对话框：`theme-viewer`、`sysproxy-viewer`、`tun-viewer`、`dns-viewer`（Monaco）、`hotkey-viewer`、`backup-*`、`clash-core-viewer`、`layout-viewer`、`web-ui-viewer` 等——几乎每个开关背后一个模态。

**Profile**：`editor-viewer`（YAML/JS + monaco-yaml schema）、`rules/proxies/groups-editor-viewer`、`profile-item`（订阅流量/更新计时）、`enhance_profiles` 链路对应 Rust `enhance/*`。

---

## 7. 用 Argus（GPUI）重做时：最难拆的耦合点

按风险从高到低：

1. **MUI + Emotion 整棵组件树**  
   几乎所有页面用 `sx`、`Grid`、`Dialog`、`ThemeProvider`、DataGrid。GPUI 无 DOM/CSS，需 **彻底重写** UI 原语；不能“换皮”。

2. **Monaco 编辑器集群**  
   Profile / DNS / rules / groups / proxies 依赖 Web Worker、YAML schema、TS extraLib（PAC）。GPUI 侧没有等价嵌入式 IDE——需原生文本控件降级、外置编辑器，或另嵌引擎；这是功能对等难度最高的一块。

3. **双通道实时数据（IPC + Mihomo HTTP/WS）**  
   `AppDataProvider` + 多处重复 traffic socket（`layout-traffic`、`enhanced-traffic-stats`、provider）造成 **重复连接与竞态**。Argus 应把 Mihomo 客户端收进 Rust/宿主，UI 只订单一状态流；同时保留 `force_refresh_proxies` 与 `profile-changed` 语义。

4. **`_layout.tsx` 巨型壳**  
   主题、SWR、通知协议、窗口事件、启动握手、侧栏、流量、路由出口全揉在 ~580 行。重做应拆：Shell / Nav / Session / Notice / Theme。

5. **前端拼装的代理模型**  
   `getProxies()` 的 provider 合并、GLOBAL 组展开、delay 状态（`services/delay.ts`）与 `proxy-groups` / `use-render-list` 紧耦合。若后端不先给出稳定 DTO，GPUI 会重踩同一复杂逻辑。

6. **用户可注入 CSS（`css_injection`）与主题自定义**  
   WebView 特有能力；GPUI 需重新定义主题扩展模型（色板 token，而非任意 CSS）。

7. **平台特化**  
   Windows 托盘图标 / UWP / WebView2、macOS 菜单、Linux 圆角窗、`data-tauri-drag-region`、轻量模式进出、服务安装权限流——都绑在 Tauri WebView 假设上。

8. **i18n 体量**  
   十余语言、键名散落在 MUI `t("...")` 字符串中；迁移时需键表抽取，避免硬编码中文/英文。

9. **Fork 落后上游 ~2.3.1 → 2.6.0**  
   上游已改导航架构与部分 connection/layout 组件。若目标是「长期可维护的 Clash Verge 体验」，应以 **上游 dev** 为产品基线，fork 仅作仓库可达性备份；否则重做成果会与社区主线再分叉。

10. **Virtuoso / dnd-kit / Chart.js**  
    长列表与拖拽、流量图在 GPUI 需自建虚拟列表与手势；不是逻辑难，但是工作量面。

---

## 8. 重做建议切面（仅映射结论，非实施）

| 可先抽象复用（与 UI 框架无关） | 必须随 UI 重写 |
|-------------------------------|----------------|
| `cmds`/`api` 契约与 Rust command 面 | 全部 React/MUI 页面与组件 |
| `types.d.ts` 中的配置/代理 DTO | 路由与侧栏呈现 |
| Mihomo REST/WS 协议 | Monaco 编辑体验 |
| Profile enhance / 校验 / 通知 status 协议 | 主题 CSS 注入 |
| 解锁检测 command | WebView 拖拽区 / 启动 overlay |

优先顺序建议：**冻结 IPC + Mihomo 契约 → 宿主侧统一实时状态 → GPUI Shell/导航 → 代理/连接/日志列表 → Settings 对话框矩阵 → Profile 编辑器策略**。

---

## 9. 关键路径速查

| 用途 | 路径 |
|------|------|
| 本报告 | `agentdocs/clash-verge-ui-map.md` |
| Fork clone | `/tmp/clash-verge-rev` |
| 上游对照 clone | `/tmp/clash-verge-rev-upstream` |
| 路由表 | `/tmp/clash-verge-rev/src/pages/_routers.tsx` |
| 布局壳 | `/tmp/clash-verge-rev/src/pages/_layout.tsx` |
| 主题默认/hook | `/tmp/clash-verge-rev/src/pages/_theme.tsx` · `.../components/layout/use-custom-theme.ts` |
| IPC 封装 | `/tmp/clash-verge-rev/src/services/cmds.ts` |
| Mihomo API | `/tmp/clash-verge-rev/src/services/api.ts` |
| 全局数据 | `/tmp/clash-verge-rev/src/providers/app-data-provider.tsx` |
| 类型 | `/tmp/clash-verge-rev/src/services/types.d.ts` |
| Command 注册 | `/tmp/clash-verge-rev/src-tauri/src/lib.rs` |
| Command 实现 | `/tmp/clash-verge-rev/src-tauri/src/cmd/` |
