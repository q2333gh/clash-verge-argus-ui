# Clash Verge Rev × Argus：UI 层重做可执行计划

> 依据：`agentdocs/argus-ui-system.md`、`agentdocs/clash-verge-ui-map.md`  
> 交付：用户可读计划（本文）。脚手架与迭代流程见仓根 [`README.md`](../README.md)、[`agentdocs/dev-loop.md`](../agentdocs/dev-loop.md)。  
> 实施基线：上游 `clash-verge-rev/clash-verge-rev` ≥2.6.0（**D1a**）· UI 真源：`q2333gh/Argus` / `Ray-lea/Argus`（GPUI）· 历史对照：fork `q2333gh/clash-verge-rev` 2.3.1  
> 仓定位：**docs + scaffold + M1 GPUI 壳**（`crates/cvau-*`），不是上游完整 fork。

---

## 0. 一句话推荐（已按拍板修正）

**Windows-only：以 Argus（GPUI）高性能 UI/UX 为真源，重做 Clash Verge 的 Windows UI 层；Rust 宿主统一 Mihomo/业务状态，现有 Tauri WebView + React/MUI 前端视为过渡并可废弃。**

### 已锁定（btwl 拍板）

| ID | 决定 |
|----|------|
| **平台 / D2** | **Windows only** + **Argus GPUI 全套**（原 C / 接近 B）；否决「模式先行留 Tauri WebView」 |
| **D1a** | 上游 `clash-verge-rev` ≥2.6.0 为实施基线 |
| **D3b** | 外置编辑器为主（系统默认编辑器 + 监视写回；小场景可辅以 GPUI 简易编辑） |
| **D4c** | 混合 Home：默认概况带，高级可恢复卡片 |
| **D5** | 沿用 **Argus 主题**（`token` / `theme.json` 体系）；**废弃 `css_injection`**，不另起 Verge 主题 |
| **WebView** | **过渡 / 可废弃**；不作为 UI 真源 |

完整决策表见 §6。

---

## 1. 目标与非目标

### 1.1 目标

| # | 目标 | 成功判据 |
|---|------|----------|
| G1 | 在 Windows 上用 **Argus GPUI 全套**（区域缓存、自绘虚拟表、曲线纹理+合成、语义 token、动效体系）承载 Clash Verge 主界面 | 代理/连接/流量首屏观感与流畅度对齐 Argus 原则；按因失效，非整窗因 traffic tick 重建 |
| G2 | 保留 Clash Verge 产品能力面（代理、配置、连接、规则、日志、设置、解锁等） | 功能清单对等；编辑器按 GPUI 约束用替代策略（见 D3） |
| G3 | 双通道（原 Tauri IPC + Mihomo HTTP/WS）收束为 **Rust 宿主单一状态流**，GPUI 只订快照切片 | 无 WebView 侧重复 socket；对齐 `notify_snapshot` |
| G4 | 可验证分阶段交付；WebView UI 可并行过渡直至 GPUI 覆盖后废弃 | 每阶段有 Windows demo；M1 即可展示 GPUI 壳 |

### 1.2 非目标

- **不做**近端 macOS/Linux UI 对等或「三端同构 Web 前端」优先。
- **不做**「模式先行、长期保留 Tauri WebView 为主 UI」——WebView 仅为过渡/对照，目标是废弃。
- **不做**一次删光 React 的无壳大爆炸：允许短期双前端，但 **GPUI 是唯一前进方向**。
- **不做**把 Argus 的 NT 任务管理器业务（进程/服务采样页）搬进 Verge——只复用 UI 架构与组件模式。
- **不做**在本阶段重写 enhance / 托盘 / 服务模式 / WebDAV 等业务内核——只动 UI 边界与状态汇聚。
- **不做**保留 `css_injection` 任意 CSS（GPUI 无对等；见 D5）。
- **不做**以 fork 2.3.1 过时路由表为长期产品真相——基线见 D1。

### 1.3 UI 技术路径（D2 — 已锁定）

| 选项 | 含义 | 状态 |
|------|------|------|
| A. 模式先行留 WebView | Tauri + 高性能 Web，GPUI 可选 | **否决** |
| B. Windows GPUI 试点（双壳过渡） | Win 上 GPUI 为主交付面；旧 WebView 可短暂并存 | **接近采纳**（过渡期允许） |
| C. GPUI 整栈（本计划范围 = Windows） | 以 Argus GPUI 为 UI 真源重做；废弃 WebView UI | **采纳（Windows-only）** |

**结论**：按 **Windows + Argus/GPUI 全套复用** 写阶段与里程碑；过渡期内可保留 WebView 仅作对照/回退，**不新增 Web 侧功能面**。

### 1.4 平台影响（已锁定 Win-only）

- 可直接借鉴 Argus 的 **vendored GPUI**、DirectComposition 曲线、Mica、区域缓存等 Windows 深度优化。
- 近端 **不承诺** macOS/Linux GPUI 或 WebView 体验对齐；其它平台若仍用旧包，属存量，不在本计划交付范围。
- 窗口/托盘/轻量模式/启动握手须从 WebView 假设改绑到 GPUI + Rust 壳（可参考 Argus `platform/` / `shell/` / `caption.rs`）。

---

## 2. 架构对比与推荐迁移路径

### 2.1 现状 → 目标

```
现状 Clash Verge                         目标（Windows）
─────────────────                        ────────────────
WebView: React + MUI + SWR               GPUI Desktop（Argus 架构）
  cmds invoke ──┐                          ┌─ regions / tables / charts / theme
  api HTTP/WS ──┼─► 分散前端状态            │
                ┘                          ▼
src-tauri 业务内核                       Rust 宿主：UiSnapshot + Mihomo 客户端
                                         + 既有 cmd/enhance/tray（尽量复用）

Tauri WebView 前端 ──过渡──► 可废弃
Monaco 编辑器集群 ──► 外置编辑器 / 原生简易编辑（D3）
```

Argus 对照（复用，非照搬任务管理器业务）：

| Argus | Clash Verge GPUI 对应 |
|-------|----------------------|
| `Desktop` 单一状态根 | Verge `Desktop`：持有 page、快照、偏好、对话框 |
| `regions.rs` 按因失效 | traffic / 滚动 / 悬停 / 切页分 Region |
| `tables/` 自绘虚拟行 + `CellValues` | 代理 / 连接 / 规则 / 日志表 |
| `charts/` + `motion::Clock` | 流量/延迟曲线 |
| `theme.json` / `motion.json` | 沿用 Argus token 体系（D5）；语义色 + 动效档位 |
| `vendor/gpui-pre` 补丁 | Windows 性能上限依赖；评估引入或对齐补丁集 |

### 2.2 分阶段路径（GPUI 主路径）

#### 阶段 0 — 基线选仓与契约冻结

1. **定基线仓**（D1 已锁）：上游 `clash-verge-rev` ≥2.6.0 为实施基线。
2. **冻结契约**（只读抽取）：
   - `cmds.ts` ↔ `src-tauri/src/cmd/*` / `lib.rs` `generate_handler!`
   - Mihomo `/traffic` `/connections` `/logs` `/proxies` …
   - 事件：`verge://refresh-*`、`profile-changed`、`verge://notice-message` …
   - `types.d.ts` DTO
3. 输出：契约冻结文档（本仓或实施仓 `docs/` / `agentdocs/`）。
4. 明确：**新 UI 代码落在 GPUI crate**；`src/` React 树进入维护/废弃通道。

#### 阶段 1 — 宿主统一实时状态（给 GPUI 喂数）

1. Rust 侧建立 `UiSnapshot`（traffic / connections / memory / logs / proxies DTO）。
2. Mihomo HTTP/WS **只在宿主**连接；代理 provider 合并、GLOBAL 展开、delay 摘要在宿主完成。
3. GPUI 通过 `notify_snapshot` 风格按因失效相关 Region。
4. 保留语义：`force_refresh_proxies`、`profile-changed`、notice status。
5. 过渡：旧 WebView 可临时读同一快照或保留旧路径，但 **M1 验收以 GPUI 为准**。

**退出条件**：宿主单连接；GPUI 能订阅至少一类实时切片。

#### 阶段 2 — Windows GPUI 壳（Shell / Nav / Theme）— **M1 核心**

对齐 Argus `frontend.rs` / `layout.rs` / `caption.rs` / `theme.rs`：

| 子模块 | 职责 |
|--------|------|
| Shell | Win 窗口、标题栏、Mica/不透明回退、托盘入口衔接 |
| Nav | 侧栏或顶栏：Proxies / Profiles / Connections / Rules / Logs / Settings / … |
| Theme | 自 `theme.json` 思路的 `Palette`；上传/下载/延迟/危险/accent |
| Motion | Fluid / Balanced / Pixel / Off；尊重减少动画 |
| Ready | 取代 WebView `notify_ui_ready` 阶段机：GPUI 首帧或宿主超时即 ready |

视觉原则：概况带 + 主工作区 + 可选详情；浮层背景+边框、慎用大阴影半透明淡入；动效 `t-med`≈167ms / `t-slow`≈250ms。

**退出条件（含入 M1）**：GPUI 窗口可导航；主题 token 生效；无 WebView 亦可独立打开（或 WebView 未加载）。

#### 阶段 3 — 列表与实时图（Argus tables/charts）

1. 自绘虚拟表 + 行缓存：Proxies → Connections → Logs → Rules。
2. 流量曲线：tiny-skia（或同等）纹理 + 合成器/时钟平移；采样驱动，帧只平移。
3. 滚动隔离：对齐 `isolate_glides` 思想——纵滑只重绘表体 Region。

**退出条件**：连接表 ≥1k 行可流畅滚动；流量 Region 与表 Region 失效分离可演示。

#### 阶段 4 — 编辑器（GPUI 约束下的替代）

**GPUI 无法嵌入 Monaco**（无 DOM/Web Worker）。WebView「编辑岛」与「废弃 WebView」目标冲突，**不作为长期方案**。

| 策略 | 说明 | 与 Win GPUI 主路径 |
|------|------|-------------------|
| E1 Monaco/WebView 编辑岛 | 为编辑单独拉起 WebView 或残留 React | 仅可作极短期过渡；**不建议锁定** |
| E2 外置编辑器 | 系统默认编辑器打开文件 + 监视写回 / 校验 | **已锁定为主（D3）** |
| E3 GPUI 原生简易编辑 | `widgets::input` 多行 + 有限高亮，无完整 YAML schema | 小场景辅用 |

Profile CRUD、订阅更新可先做；深度 YAML/DNS/PAC 按 **D3=E2 为主** 接入。本阶段 **不阻塞 M1**。

#### 阶段 5 — Settings / Profiles 余页 / 废弃 WebView

- Settings 四块 + Viewer 对话框：用 GPUI dialogs/menus（Argus `dialogs/presence` 动效）。
- Profiles 列表、Unlock、Test；i18n → `locales/` 风格键表。
- 主题：沿用 Argus `token`/`theme.json`，废弃 `css_injection`（**D5 已锁**）。
- **正式宣布 Tauri WebView 前端废弃**：停止维护 `src/pages` / MUI；构建可裁掉前端 dist。
- 护栏：借鉴 Argus `perf-*.mjs` / `ui-shots.mjs` / `window-probe`。

---

## 3. 页面/模块优先级与工作量粗估

相对点（1 ≈ 熟悉栈的数日级切片）。**以 GPUI 交付为准**。

| 优先级 | 模块 | 对照 | 点 | 备注 |
|--------|------|------|----|------|
| P0 | 契约冻结 + `UiSnapshot` | cmds/api/事件 | 5 | 横切 |
| P0 | **GPUI Shell + Nav + Theme** | Argus `Desktop` / layout / theme | 13 | **M1** |
| P0 | **一类实时数据**（流量 **或** 代理虚拟表） | charts **或** tables | 8 | **M1 二选一必达，二者都做更佳** |
| P1 | 另一类实时（补全流量+代理） | | 5–8 | M1 后立刻 |
| P1 | Connections 虚拟表 | Argus `TableBody` | 5 | |
| P1 | Logs | | 3 | |
| P2 | Rules | | 3 | |
| P2 | Home 概况带 | Argus vitals；**D4=混合** | 5 | 默认概况带，高级可恢复卡片 |
| P2 | Settings 对话框矩阵 | | 13 | |
| P3 | Profiles CRUD/订阅 | | 8 | 不含深度编辑 |
| P3 | 编辑器策略落地 | E2 为主 / E3 辅 | 8–13 | **D3 已锁**；无 Monaco |
| P3 | Unlock / Test | | 3 | |
| P4 | i18n + 废弃 WebView 构建裁剪 | | 5 | |
| P4 | 性能/截图护栏 | Argus scripts | 3 | |

**实施序**：阶段 0 → 1 → **M1（壳+一类实时）** → 补全列表/曲线 → Settings/Profiles → 编辑器 → 废弃 WebView。

---

## 4. 关键风险

| 风险 | 等级 | 说明 | 缓解 |
|------|------|------|------|
| **Monaco 不可用** | 高 | GPUI 无嵌入式 IDE | **D3 已锁** E2（主）/ E3 辅；E1 仅短期且与废弃 WebView 冲突 |
| **MUI 整树废弃成本** | 高 | 全部页面须 GPUI 重写 | 按页迁移；WebView 冻结功能；不双写新特性 |
| **双通道竞态** | 高 | 旧前端仍可能私开 WS | 阶段 1 宿主独占；过渡期禁用 Web 侧新 socket |
| **Fork 2.3.1 vs 上游 2.6.0** | 高 | 导航/layout 已变 | **D1 已锁**上游 ≥2.6.0 |
| 代理 DTO 前端拼装迁宿主 | 中高 | 行为回归 | fixture 契约测试 |
| WebView 启动握手 | 中 | `notify_ui_ready` 绑 WebView | GPUI ready 语义替换 |
| Argus vendored 补丁引入 | 中 | 许可/维护/与 Verge Cargo 集成 | 评估 submodule / 抽取补丁集；Win-only 可接受 |
| `css_injection` 破坏性 | 中 | 用户自定义 CSS 失效 | **D5 已锁**废弃注入；沿用 Argus token/`theme.json`；迁移说明 |
| 业务内核与 GPUI 进程模型 | 中 | 原 Tauri 窗口生命周期假设 | 壳层重绑 tray/lightweight；内核 cmd 尽量复用 |
| i18n 键散落 | 低中 | | 抽键表进 GPUI locales |

---

## 5. 第一个可验证里程碑 M1（已按拍板调整）

**名称**：M1 —「Windows GPUI 壳：导航 + 一类实时数据」

**目标**：在 Windows 上跑起来的 **Argus 风格 GPUI 窗口**，证明 UI 真源切换成立——不是 WebView 换皮。

**范围（必须）**：

1. 阶段 0 最小契约 + 阶段 1 能使 GPUI 读到实时源（哪怕先 mock 后接真 Mihomo）。
2. **GPUI Shell**：标题栏/窗口 + **导航**（至少 Proxies / Connections / Settings 占位页可切换）。
3. **至少一类实时数据**（满足其一即可，优先做满更好）：
   - **流量**：侧栏或概况区数字/迷你曲线，采样驱动、按 Region 失效；或
   - **代理列表**：Argus 式虚拟表 + 行缓存；traffic tick **不**重建整表。
4. **Theme token**：light/dark 语义色（上传/下载/accent），对齐 Argus token 思路。
5. 区域失效可演示：切页 / 采样 /（若有表）滚动 路径分离。

**范围（明确不做）**：Monaco/深度编辑、Settings 全量重画、Home 高级卡片恢复（D4 高级项可后置）、废弃 WebView 构建裁剪、macOS/Linux。

**Demo 话术**：启动 Windows GPUI 窗口 → 点导航切换 → 见流量跳动 **或** 滚动代理列表仍流畅 → 说明数据来自宿主快照而非 WebView。

**验收**：

- [x] 主 UI 进程为 GPUI 窗口（非依赖 WebView 首屏）。（`gpui` 0.2.2；见 `agentdocs/m1-gpui-shell.md`）
- [x] 导航可切换 ≥3 个页面占位。（Home / Proxies / Connections / Settings）
- [x] 流量 **或** 代理列表实时更新；失效范围可说明（Region / 表体）。（二者均有 stub；`RegionLedger`）
- [ ] 录屏可展示。（交给评审/维护者本地录）

---

## 6. 决策状态（全部已锁定 · btwl）

| ID | 选项 | 决定 |
|----|------|------|
| **平台 / D2** | Win-only + Argus GPUI 全套 | **已锁定**；否决「模式先行留 Tauri WebView」 |
| **D1a** | 产品基线仓 | 上游 `clash-verge-rev/clash-verge-rev` ≥2.6.0 为实施基线 |
| **D3b** | 配置/YAML 编辑器 | 外置编辑器为主（E2）；小场景可辅 E3；不长期依赖 Monaco/WebView 编辑岛 |
| **D4c** | Home 信息架构 | 混合：默认概况带，高级可恢复卡片 |
| **D5** | 主题扩展 | 沿用 **Argus** `token` / `theme.json` 体系；**废弃 `css_injection`**；不另起 Verge 主题 |
| **WebView** | 旧前端命运 | **过渡 / 可废弃**；不作为 UI 真源 |

备选曾考虑、现已否决或降级：

| ID | 未采纳 |
|----|--------|
| D1 (b)/(c) | 继续 fork 2.3.1 / 先变基再开 UI — 不作为实施基线 |
| D3 (a) | Monaco/WebView 编辑岛 — 仅可极短期过渡，不锁定 |
| D4 (a)/(b) | 纯概况带 / 纯卡片墙 — 采用混合 (c) |
| D5 另起 Verge 主题或保留注入 | 否决；与 Argus token 体系对齐 |

---

## 7. 参考材料

| 文档 | 路径 |
|------|------|
| DEV / 迭代全自动 | [agentdocs/dev-loop.md](../agentdocs/dev-loop.md) |
| Agent 文档索引 | [agentdocs/README.md](../agentdocs/README.md) |
| M1 GPUI 壳 | [agentdocs/m1-gpui-shell.md](../agentdocs/m1-gpui-shell.md) |
| Argus UI 体系分析 | [agentdocs/argus-ui-system.md](../agentdocs/argus-ui-system.md) |
| Clash Verge UI 映射 | [agentdocs/clash-verge-ui-map.md](../agentdocs/clash-verge-ui-map.md) |
| 仓根 / 脚手架 | [README.md](../README.md) · crates/cvau-* |
| Argus 前端入口（外仓） | src-gpui/src/frontend.rs · 
egions.rs · 	ables/ · charts/ · 	heme.rs · motion.rs |
| Argus 文档（外仓） | docs/architecture/frontend.md · docs/design/README.md · docs/development/performance.md |
| Verge 契约入口（冻结用，外仓） | services/cmds.ts · pi.ts · pp-data-provider.tsx · src-tauri/src/cmd/ |

---

## 8. 下一步（决策已齐 · M1 已落地）

1. ~~实施 M1 GPUI 壳~~ → 见 [agentdocs/m1-gpui-shell.md](../agentdocs/m1-gpui-shell.md)（crates.io gpui 0.2.2；stub 流量 + 代理虚拟表）。  
2. 深化阶段 0 契约冻结 + 阶段 1 **真接 Mihomo**（替换 Host::tick stub）。  
3. 按锁定项排期：Home 混合高级卡片（**D4c**）→ 外置编辑器（**D3b**）→ 废弃 css_injection / WebView；评估 Argus gpui-pre 补丁。  
4. 日常迭代按 [agentdocs/dev-loop.md](../agentdocs/dev-loop.md) 执行；CI workflow：**ci**、**release-draft**。
