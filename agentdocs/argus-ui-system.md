# Argus UI/UX 与高性能界面体系分析

> 只读分析来源：`git clone --depth 1 https://github.com/q2333gh/Argus.git` → `/tmp/Argus`  
> 提交：`217e3f7ffb11aa5228a2ef5740b10ba4ca3bf711`（v0.6.0 文档预览图更新，2026-11-24）  
> 上游声明仓库：`https://github.com/Ray-lea/Argus`（fork 内容完整，无需再 clone 上游）  
> 用途：供后续重做 Clash Verge Rev UI 参考。不改代码、不开 PR。

## 1. 关键技术栈

| 层 | 技术 |
|---|---|
| 桌面 UI | **Rust + GPUI Kit**（`gpui-kit = 0.10.0`），包名 `argus`（`src-gpui`） |
| 渲染 | Windows：Direct3D 11 + DirectComposition；文字 DirectWrite；可关硬件加速改 WARP |
| 曲线 | `TimePlot`（`Plot`）+ **tiny-skia** 栅格化，滚动时平移缓存纹理；`ChartLayer` 合成 |
| 表格 | `gpui-kit` `DataTable` 表头 + Argus 自绘虚拟行（`tables/body.rs` / `TableBody`） |
| 采集 | `argus-core`（NT/Win32，非 WMI）→ `argus-app` 调度 → UI `Desktop` |
| 配置资源 | `resources/theme.json`、`resources/motion.json`、`resources/app.json` |
| Vendored | `vendor/gpui-pre`、`vendor/gpui-pre-windows`（大量 Argus 帧/合成补丁） |
| 验证 | `tools/window-probe`、`scripts/perf-*.mjs`、`scripts/ui-shots.mjs` |

产品定位：**Windows 原生任务管理器**（流畅、美观、信息密度高；卡顿按缺陷处理）。

## 2. 架构总览

```
argus-core (采样/模型) ──► argus-app (调度/偏好) ──► src-gpui Host
                                                      │
                                                      ▼
                                              frontend::Desktop
                                   ┌──────────────┼──────────────┐
                                   │              │              │
                              Region 缓存视图   ChartLayer    Dialogs/Menus
                           (Toolbar/Nav/Page/   (曲线纹理+合成)  (presence 动画)
                            Vitals/Details…)
                                   │
                         pages / tables / charts / widgets
```

- **单一状态根**：`Desktop`（`src-gpui/src/frontend.rs`）持有页面、快照、偏好、拖动、对话框等；采样与系统操作由宿主工作线程完成，UI 线程只接结果。
- **区域视图**：`regions.rs` 把窗口拆成 `RegionKind`（`Toolbar` / `Navigation` / `Header` / `Page` / `Vitals` / `Details` / `HistoryChart`）。动画/滚动只重绘相关区域，其它区域 **replay** 上一帧。
- **采样增量通知**：`Desktop::notify_snapshot` — 新采样只重建“显示该数据”的区域（进程页：列表+概况+状态栏；性能/历史：页面区；服务/连接：往往只状态栏）。标题栏/导航不跟采样重建。
- **平台分离**：窗口、托盘、快捷键、DPI、Mica 在 `platform/`、`shell/`、`window_motion.rs`；前端只依赖 GPUI + 应用数据。

主要文档：`docs/architecture/README.md`、`docs/architecture/frontend.md`、`docs/architecture/tech-stack.md`。

## 3. GPUI / 组件树

### 3.1 顶层

1. `DesktopRoot` → `Desktop::render`
2. 标题栏（`TitleBar` + `caption.rs`：置顶/最小/最大/关闭）
3. 导航（顶栏标签或侧栏 `section_rail`）
4. `page_content`（`pages.rs`）按 `self.page` 分支：
   - `processes` → `vitals` + `table_view` + `details` 滑入条
   - `performance` → `pages/performance/*`（rail、engines、cpu_motion…）
   - `services` / `startup` / `network` → `lists` + `tables`
   - `history` → `pages/history/*`
   - `components` / `settings` / `about`
5. 状态栏、菜单（`menus`）、提示（`tips`）、对话框（`dialogs`）

页面注册常量（`PAGES`）：processes / performance / services / startup / network / history / components / settings / about（Ctrl+1–9）。

### 3.2 表格子系统（核心复杂度）

| 模块 | 职责 |
|---|---|
| `tables.rs` + `tables/header.rs` | 表头、列拖宽、列换位 `flip` |
| `tables/body.rs` | **自绘虚拟行** `TableBody`（`following` 缓存） |
| `tables/cell_text.rs` / `cells.rs` | 单行文字格、按行缓存 `CellValues` / `NameFacts` |
| `tables/widths.rs` | 自动列宽（envelope、四分位、8px 取整、`WidthGlide`） |
| `tables/groups.rs` | 固定分组标题、组色带 |
| `plain.rs` | 无交互态的轻量 `div`/`PlainText`，减节点 |
| `scrollbar.rs` | 自定义滚动条；`isolate_glides` 隔离滑动帧 |
| `tips.rs` | 指针停稳 250ms 才重建行提示；500ms 显示 tip |

要点：组件 `DataTable` 只画表头；行由 Argus 画，几何复现 `VirtualList`；a11y / 列换位动画期间可回退组件画行。发布构建下滑动作耗约 **4.5ms → 2.3ms**（文档数据）。

### 3.3 图表子系统

- `charts.rs` / `charts/raster.rs` / `charts/rate.rs`：后台栅格、显存预算、量程
- 页面上的 `ChartLayer`：曲线在页面文字之上；需压在曲线上的内容走 `charts::Overlay`
- 历史页：`HistoryChart` 独立 Region，时钟平移纹理，页面其余 replay

### 3.4 控件约定（`src-gpui/AGENTS.md`）

- 文案：`locales/`；图标：仅 Lucide，经 `assets.rs` `product_icons!` + `theme::icon`
- 输入：`widgets::input`（本地化右键菜单）
- 浮层：菜单/下拉/tip **关默认投影**，用背景+边框分层；对话框保留遮罩+投影
- 图标动效：`icon_motion.rs` 一次性整体变换，结束回静止（避免循环糊栅格）

## 4. 主题与视觉语言

### 4.1 令牌来源

`resources/theme.json` → `theme.rs` `Palette`（按 mode/accent 线程本地缓存）。

- **字体**：Segoe UI Variable Text/Display + 微软雅黑 UI（日文/繁中另有回退）；等宽 Cascadia；统一 `tnum`
- **字号基准** 13px，行高 1.4；`LABEL_WEIGHT` = Medium(500)
- **布局常量**：toolbar 48、vitals 128、deviceRail 248、details 348、unit 16 等

### 4.2 语义色（设计原则 `docs/design/README.md`）

| 资源 | 色相意图 |
|---|---|
| CPU | 青 `#0a8bbd` |
| E-core | 长春花蓝 |
| LP E-core | 绿（避免紫与 E-core 在红绿色觉下混淆） |
| 内存 | 紫 |
| 磁盘/IO | 琥珀 |
| 网络 | 绿 |
| GPU | 玫红 |
| 电池 | 黄绿 |
| 危险 | 珊瑚红 |
| 强调 | 系统 accent（亮 `#0067c0` / 暗 `#4cc2ff`） |

分组：`group-apps` / `group-background` / `group-windows` / `group-user-*`。  
热力：`heat` 按 percent/memory/rate 映射半透明底色。

### 4.3 材质与窗口

- Win11 22H2+ **Mica**；失败或不支持 → 不透明 `window-bg`
- `--opaque-window`：HWND 不透明交换链 + 主题底色
- 标题栏极简：标识 + 搜索（宽约 30%，≤480）+ 系统按钮；页面控件下沉到页面栏 → **大块拖动区**
- 浅/深层：`layer` / `layer-strong` / `control` / `flyout` 半透明叠云母
- 文字：亮度自适应对比度（参考 Terminal DirectWrite HLSL）；云母下灰阶抗锯齿

### 4.4 信息架构 UX

- **概况与详情**：概况带大号 Display 数字；表等宽数字；性能页先占读数/规格再填曲线
- **暂停排序**：指针停列表或开菜单时行位冻结，数值仍刷新
- **紧凑级别**：窄窗按实测宽度降级控件；未测级别用 `defer_presentation_until_layout` 防闪跳
- **减少动画**偏好：对话框/页面/网格直接切，无过渡

## 5. 动效体系

### 5.1 曲线时钟（`motion.rs` + `resources/motion.json`）

| Mode | 行为 |
|---|---|
| `Fluid` | 跟随显示器刷新 |
| `Balanced` | 目标 ~60Hz，按整数显示周期 |
| `Pixel`（文档“省电”） | 按物理像素推进 |
| `Off` | 新采样才更新 |

显示时间由**采样时间戳**驱动，帧只决定何时绘制；`chartLagIntervals`×采样间隔 + `chartLagSlackMs` 形成显示延迟，避免末端抖动。

### 5.2 界面过渡（主题 token）

- `t-med` 167ms、`t-slow` 250ms；`ease-out` ≈ `cubic-bezier(0.1, 0.9, 0.2, 1)`
- 页面滑入 250ms ease-out cubic（**不淡入**，Fluent 入场位移靠曲线收尾）
- 对话框：96%→100% 放大 + 前 83ms 淡入；关闭 167ms 缩到 96% + 100ms 淡出（`dialogs/presence.rs`）
- 下拉：裁剪展开/收起（167/83ms），**不做半透明淡入淡出**（避免 NVIDIA 半透明叠加闪白）
- 列换位 `flip`、详情宽度 `transition`、设备列表显隐、内核时间层淡入等均受“界面动画”总开关约束
- 图标：一次性 `Motion::of`，非循环

### 5.3 合成器级曲线动画

符合条件时曲线交给 DirectComposition 平移，静态内容进前景层；避免 `paint_path`（会破坏静态缓存）。历史跟随：纹理每秒重绘一次，帧间只平移（文档：~6fps → ~150fps 量级改善）。

## 6. 性能策略（可迁移思想）

1. **区域缓存 + 按因失效**  
   滚动/动画 → 单 Region；采样 → `notify_snapshot`；悬停底色 → `hover_fills_in_place` 改 scene quad，不重建树。

2. **隔离滑动帧**  
   `ScrollHandle::isolate_glides` + `Window::request_isolated_animation_frame`：纵滑只重绘 `TableBody`，外层 replay。

3. **减元素节点**  
   `plain` / `PlainText` / `cell_text` 合并布局节点；单元格值按行缓存，滚动不读进程快照。

4. **后台准备、前台轻量**  
   列宽测量、连接行、图标、曲线栅格在后台；界面接结果；图标/纹理过期从图集回收。

5. **曲线纹理 + 合成器**  
   可见窗裁剪、显存预算（图集页、192MiB 在途等）、量程用高度变换代替重栅格；关闭动画时整窗可休眠帧时钟。

6. **空闲与隐藏**  
   无失效请求时帧时钟休眠（约每秒查设备）；托盘隐藏不空转 `WM_PAINT`；隐藏满设定分钟可归还内存。

7. **测量门禁**  
   `perf-ab.mjs` 交替 A/B、性能核亲和、WGC 实测 FPS；改绘制/动画必须有测量依据（`docs/development/performance.md`）。

8. **Vendored GPUI 补丁**  
   交互局部重绘、静态前缀缓存、Present1 dirty rect、resize 在 `WM_NCCALCSIZE` 预绘等 — 高性能依赖补丁层，不只是应用代码。

## 7. 对 Clash Verge Rev 最值得搬的 UI 决策（5）

Clash Verge 多为 WebView/Tauri 栈，不宜照搬 GPUI API，但下列**产品与工程决策**可直接指导重做：

### ① 按“失效原因”分层刷新，而不是整页响应式重渲

Argus：采样 / 滚动 / 悬停 / 切页四条路径，重绘范围不同。  
→ Verge：代理列表、流量图、日志、设置面板应订阅不同 store 切片；滚动虚拟列表时不要因流量 tick 重建行；悬停高亮尽量 CSS/canvas 局部，不触发整表 React/Vue reconcile。

### ② 虚拟列表 + 单元格/行级值缓存

Argus：行虚拟化 + `CellValues`，主题/单位/语言才失效。  
→ Verge：节点/规则/连接大表用虚拟滚动；格式化后的展示串按行缓存；列宽策略学 `widths`（数值列 envelope、文本列分位数、手动宽 overrides）。

### ③ 实时曲线：采样时钟驱动 + 纹理/位图平移，忌每帧重绘 SVG path

Argus：`motion::Clock` + tiny-skia 纹理 + 合成器平移。  
→ Verge：流量/延迟图用 canvas/WebGL 位图或离屏层，新采样才重绘曲线，动画帧只平移；提供 Fluid/60Hz/省电/关闭四档；尊重“减少动态效果”。

### ④ 语义色板 + 令牌化主题（资源色 ≠ 装饰色）

Argus：CPU/内存/磁盘/网络/GPU 固定色相，accent 跟系统，light/dark 成对 token。  
→ Verge：上传/下载、延迟、规则命中、连接状态用稳定语义色；Mica/亚克力或半透明层用 `layer`/`stroke` 分层；浮层慎用大面积阴影/半透明淡入（Argus 已踩过闪白）。

### ⑤ 概况带 + 主工作区的信息密度模型

Argus：Vitals 大数字概况 → 可排序虚拟表 → 可滑入详情；窄窗分级压缩。  
→ Verge 首页：系统/代理概览数字带 + 主列表/配置工作区 + 侧详情；首屏避免堆叠多卡片仪表盘；控件随宽度降级（图标化、下拉合并），用测量防布局闪烁。

**附加可复用工程习惯**：UI 变更用截图/像素 diff 与性能 A/B 脚本护栏；动效参数进配置文件（`theme.json` / `motion.json`）而非散落 magic number。

## 8. 关键文件路径索引

| 路径 | 说明 |
|---|---|
| `/tmp/Argus/src-gpui/src/frontend.rs` | `Desktop` 根状态与入口 |
| `/tmp/Argus/src-gpui/src/frontend/regions.rs` | 区域缓存视图 |
| `/tmp/Argus/src-gpui/src/frontend/layout.rs` | 窗口布局、导航、缩放级别 |
| `/tmp/Argus/src-gpui/src/frontend/theme.rs` | `Palette`、字体、token |
| `/tmp/Argus/src-gpui/src/frontend/motion.rs` | 曲线显示时钟与 Mode |
| `/tmp/Argus/src-gpui/src/frontend/tables/` | 虚拟表、列宽、分组、自绘行 |
| `/tmp/Argus/src-gpui/src/frontend/charts/` | 曲线栅格与速率量程 |
| `/tmp/Argus/src-gpui/src/frontend/pages/` | 各页面 UI |
| `/tmp/Argus/src-gpui/src/frontend/dialogs/presence.rs` | 对话框进出场 |
| `/tmp/Argus/src-gpui/src/frontend/appearance.rs` | content zoom / DPI |
| `/tmp/Argus/src-gpui/src/frontend/caption.rs` | 标题栏按钮与拖动区 |
| `/tmp/Argus/src-gpui/AGENTS.md` | 前端硬约束与性能注意 |
| `/tmp/Argus/resources/theme.json` | 视觉令牌 |
| `/tmp/Argus/resources/motion.json` | 曲线动画参数 |
| `/tmp/Argus/docs/architecture/frontend.md` | 界面架构长文 |
| `/tmp/Argus/docs/design/README.md` | 设计原则 |
| `/tmp/Argus/docs/design/charts.md` | 曲线与合成 |
| `/tmp/Argus/docs/design/window.md` | Mica、帧时钟、浮层 |
| `/tmp/Argus/docs/development/performance.md` | 测量方法 |
| `/tmp/Argus/vendor/gpui-pre/ARGUS-PATCHES.md` | GPUI 补丁清单 |
| `/tmp/Argus/docs/guide/README.md` | 面向用户的信息架构 |

## 9. Clone 结论

- `https://github.com/q2333gh/Argus.git` **公开 HTTPS shallow clone 成功**，工作区非空，含完整 `src-gpui` / `docs` / `vendor`。
- 与上游 `Ray-lea/Argus` 声明一致（workspace `repository` 字段）；本分析基于 fork 当前 tip，**未再 clone 上游**。
