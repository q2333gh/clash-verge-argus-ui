# DEV / 迭代全自动流程

> Agent 与人类共用：按本文**无脑执行**，勿跳过门禁。  
> 仓定位：**docs + scaffold + M1 GPUI 壳**，不是上游 `clash-verge-rev` 完整 fork。

## 0. 前置

| 项 | 要求 |
|----|------|
| OS | **Windows**（D2；壳二进制非 Win 会 exit 1） |
| Rust | stable + `rustfmt` + `clippy`（见根目录 `rust-toolchain.toml`） |
| 工具 | `cargo`；可选 `just`；交付用本机 **`gh`**（Daily Invo GitHub API Key / keyring） |
| 本地路径 | 多为 `X:\code\clash-verge-argus-ui` |
| 远程 | https://github.com/q2333gh/clash-verge-argus-ui |

```powershell
cd X:\code\clash-verge-argus-ui
rustc --version
cargo --version
```

## 1. 本地开发一口令

| 目的 | 命令 |
|------|------|
| 格式化 | `.\scripts\fmt.ps1` 或 `just fmt` 或 `cargo fmt --all` |
| 门禁（对齐 CI） | `.\scripts\check.ps1` 或 `just check` |
| 跑 GPUI 窗 | `.\scripts\run-stub.ps1` 或 `just run` |
| 无窗冒烟 | `.\scripts\run-stub.ps1 -Headless` 或 `cargo run -p cvau-shell -- --headless` |
| 接真 Mihomo | `.\scripts\run-stub.ps1 -MihomoUrl http://127.0.0.1:9090`（见 [`p1-realtime-data.md`](p1-realtime-data.md)） |
| release 打包 | `.\scripts\build-release.ps1` 或 `just release` → **覆盖** `dist\cvau.exe` |
| **Release 池发布** | `.\scripts\publish-release.ps1` 或 `just publish-release` → draft + 上传 + **覆盖稳定路径并启动** |
| 仅下载刷新 | `.\scripts\launch-released.ps1`（`-Tag vX.Y.Z`）→ 覆盖 `dist\cvau.exe` |
| 打开稳定 exe | `.\scripts\launch-stable.ps1` 或直接打开下方稳定路径 |
| 仅 clippy | `just clippy` / `cargo clippy --workspace --all-targets -- -D warnings` |
| 仅 test | `just test` / `cargo test --workspace` |

**稳定验收路径（用户固定打开，每次 build/release 覆盖）**：

`X:\code\clash-verge-argus-ui\dist\cvau.exe`

**合并前必须**：`.\scripts\check.ps1` 全绿。

## 2. CI 门禁（GitHub Actions）

| Workflow 文件 | 名 | 触发 | Runner | 做什么 |
|---------------|-----|------|--------|--------|
| `.github/workflows/ci.yml` | **ci** | `push`/`pull_request` → `main` | `windows-latest` | **check**：`fmt` → `clippy -D warnings` → `check` → `test`；**build**：`build-release.ps1`（main 另传 artifact） |
| `.github/workflows/release-draft.yml` | **release-draft** | tag `v*` / `workflow_dispatch` | `windows-latest` | `build-release.ps1` → 上传 `cvau-<tag>-windows-x86_64.exe` + Release **草稿**（备份） |

版本 / 安装 / 联 Mihomo / **Release 池** / **本机下载启动**：见 [`windows-release.md`](windows-release.md)。  
Agent 改完代码后：本地 `check.ps1` → push → 等 **ci** 绿 → **`gh pr merge`** → **每次合 main 后必跑 CI/CD（已由 push 触发）+ Release 池 + 截图历史**（可另开 worker）。

## 3. 迭代循环（计划 → 实现 → 检查 → 合入 main → CI/CD + Release → 截图）

每一切片严格按序：

```
① 计划     读 docs/clash-verge-argus-ui-plan.md + 本目录决策/架构稿
           写清本切片目标、非目标、验收（可贴 issue / 分支说明）
② 实现     只改本切片；不整仓抄 Argus；依赖/目录约定见 crate LAYOUT
③ 检查     .\scripts\check.ps1（失败则修到绿）
④ 集成     commit → 本机 gh PR / 自动合入 main → 等 CI ci（含 release build）通过
⑤ Release  功能合 main 后 → **Release 池**（上传 + 覆盖稳定路径 + 启动）
⑥ 截图     新版本 → docs/screenshots/vX.Y.Z.png + latest.png → 更新 screenshot-history.md
```

**合入锁**：每次 land → `main` 的 **ci**（fmt/clippy/check/test + windows release build）自动跑；功能合入后**必须**再跑 **Release 池**（GH draft/tag 上传），并覆盖稳定本地 exe。

### 3.0 Release 池（合 main 后必跑）

功能合入 `main` 后，**必须**触发一轮 Windows 包发布（可与下一功能切片并行）：

| 项 | 做法 |
|----|------|
| 命令 | `.\scripts\publish-release.ps1`（默认 **draft**；正式加 `-Publish`） |
| just | `just publish-release` |
| 产物 | `cvau-vX.Y.Z-windows-x86_64.exe` 上传到 GitHub Release |
| **稳定路径（必覆盖）** | `X:\code\clash-verge-argus-ui\dist\cvau.exe` — 用户固定打开此文件验收 |
| **本机验收（必做）** | `gh release download` → `dist\released\` 归档 → **覆盖** `dist\cvau.exe` → **Start-Process 稳定路径**；**禁止只报下载链接** |
| 仅下载刷新 | `.\scripts\launch-released.ps1`（`-Tag vX.Y.Z`） |
| 仅启动稳定 | `.\scripts\launch-stable.ps1` |
| 日志 | `agentdocs/release-logs/publish-*.log` |
| 并行 | 用 **worktree** 从 `origin/main` 打包；**勿**打断 Profiles 等脏分支 |
| 召唤 | Project 对协调者：「跑 Release 池」或指派任务 **Release 池** / 本类 worker |

细节与召唤话术：[`windows-release.md`](windows-release.md) § Release 池。纯文档/chore 合入可跳过 Release；CI 仍随 push 跑。

### 3.0.1 截图历史（合 main / 发版后）

每次功能 Release（或显著 UI 变更）后：

1. 抓主窗 → `docs/screenshots/latest.png`，并另存 `docs/screenshots/vX.Y.Z.png`  
2. 在 [`docs/screenshot-history.md`](../docs/screenshot-history.md) **顶部**追加一节  
3. README「UI 截图」保持链到该历史页  

可与 Release 池并行；纯 docs/chore 可跳过。

### 3.1 交付默认（直推 / 自动合 main）

**默认全自动合入 `main`，不依赖 Cursor `ManagePullRequest`。**

| 路径 | 何时 | 做法 |
|------|------|------|
| **直推 main** | 小改、文档、已绿门禁、维护者偏好全自动 | `git checkout main && git merge <branch> && git push origin main`（本机 `gh`/凭据） |
| **分支 + `gh` 自动合** | 需要 PR 记录或 CI 再合 | `gh pr create` → `gh pr merge`（本机 `gh`，Daily Invo / keyring API Key） |
| **禁止默认** | — | Cursor Cloud `ManagePullRequest` 不当作交付主路径 |

说明：Windows 自托管机上用本机 `gh`；若 `git` HTTPS 443 不通，可用 `gh api` / `gh pr merge` 走 API。

### 3.2 建议分支命名

`feat/<short>` · `fix/<short>` · `docs/<short>` · `chore/<short>`

### 3.3 Commit 约定

- 中文或英文均可；一句说清「做什么」
- 示例：`feat(host): UiSnapshot placeholder` · `ci: add windows gates` · `docs: lock D1-D5`

### 3.4 切片优先级（摘自计划）

1. 阶段 0 契约冻结 → `internal`/`agentdocs` 契约稿  
2. **M1（已落地）**：GPUI Shell + Nav + stub 流量/代理虚拟表 + Argus theme token — [`m1-gpui-shell.md`](m1-gpui-shell.md)  
3. **P1（已落地）**：真 Mihomo `/connections` + fallback/stub 可切换；Connections 虚拟表；侧栏与概况带同源 — [`p1-realtime-data.md`](p1-realtime-data.md)  
4. **P2（已落地）**：Settings 分组壳 + `settings.json` 持久化 + D3b 外置编辑 — [`p2-settings-shell.md`](p2-settings-shell.md)  
5. **P3（已落地）**：`/traffic` 实时速率 + totals 差分 fallback；Home D4c 混合；`/proxies` 真列表 — [`p3-traffic-home-proxies.md`](p3-traffic-home-proxies.md)  
6. **P3b（已落地）**：`/logs` 流 + Logs 虚拟表；`GET /rules` 只读 + D3b；Home 迷你曲线（采样时钟）— [`p3b-logs-rules-curve.md`](p3b-logs-rules-curve.md)  
7. **P3c（已落地）**：代理模式 Global/Rule/Direct；Proxies 选节点；Windows 托盘 stub — [`p3c-mode-proxy-tray.md`](p3c-mode-proxy-tray.md)  
8. **P3d（已落地）**：真 Windows 托盘（tray-icon + HWND 显隐）；Profiles 本地目录轻量页 — [`p3d-profiles-real-tray.md`](p3d-profiles-real-tray.md)  
9. **Windows 打包发布（已落地）**：`build-release.ps1` → `dist/`；**Release 池** `publish-release.ps1` + tag `v*` 草稿 — [`windows-release.md`](windows-release.md)  
10. **P3e（已落地）**：Proxies delay 测速 · Profiles 订阅真下载 · 系统代理 disabled 说明 · 列表密度 — [`p3e-delay-profiles-sysproxy.md`](p3e-delay-profiles-sysproxy.md)  
11. **P3f（已落地）**：真 WinINET 系统代理 · 关窗到托盘 · Connections 源/目标/规则列 — [`p3f-sysproxy-close-tray.md`](p3f-sysproxy-close-tray.md)  
12. **P3g（已落地）**：tiny-skia 曲线位图 · 测速进度/并行≤6 · Profiles 定时刷新 — [`p3g-curve-delay-refresh.md`](p3g-curve-delay-refresh.md)  
13. **P3h（已落地）**：TUN Settings/Home 开关 · `PATCH /configs` tun.enable · stub 模拟 + 管理员/驱动说明 — [`p3h-tun-mode.md`](p3h-tun-mode.md)  
14. **UI 打磨（进行中，未宣称完成）**：Debug overlay 默认关 · 侧栏/空态 · TUN 说明 — [`ui-polish-debug-overlay.md`](ui-polish-debug-overlay.md)  
15. **图标 / i18n / Dark（已落地切片）**：侧栏 SVG · zh-CN/en · Dark 快速校对 — [`icons-i18n-dark.md`](icons-i18n-dark.md)  
16. **Verge 级 Profiles（已落地）**：远程订阅 / 导入 / 启用 `PUT /configs` payload / 删除 · userinfo — [`verge-profiles.md`](verge-profiles.md)  
17. **P3i（已落地）**：TUN 提权 helper · 管理员/wintun 探测 · UAC 重启 · Settings 开关联动 · 失败可恢复 — [`p3i-tun-helper.md`](p3i-tun-helper.md)  
18. **测速取消（已落地）**：Proxies 工具栏进行中可取消 · 部分 delay 写入 — 见 [`p3g-curve-delay-refresh.md`](p3g-curve-delay-refresh.md)  
19. **Proxy providers（已落地）**：`GET/PUT /providers/proxies` · Proxies 条带刷新 — [`providers-proxies.md`](providers-proxies.md)  
20. **首次引导 / 本机安装（已落地）**：欢迎层 · LOCALAPPDATA bin · 快捷方式 — [`installer-first-run.md`](installer-first-run.md)  
21. 下一步：全页 i18n / 暗色精修 · Service Mode（可选）· Verge enhance 内核（可选）· rule providers · NSIS 正式安装器（可选）· 虚拟表性能护栏

## 4. Crate / 目录约定（勿乱扩）

```
crates/
  cvau-shell/   # bin：Windows GPUI 壳（--headless / --mihomo-url / --stub）
  cvau-host/    # lib：UiSnapshot / MihomoClient / Host::tick（auto|mihomo|stub）
  cvau-ui/      # lib：Desktop / nav / theme / regions / tables / charts / settings_page / profiles_page / tray
vendor/         # （gitignore）可选：Argus vendored GPUI，不默认提交整树
docs/           # 用户可读计划
agentdocs/      # agent 执行与分析原稿
scripts/        # PowerShell 门禁 / 跑壳 / build-release / publish-release
dist/           # （gitignore）稳定验收 cvau.exe + 命名产物 + released/ 归档
agentdocs/release-logs/  # 本机发布日志（*.log gitignore）
```

**稳定 exe**：`dist/cvau.exe` ≡ `X:\code\clash-verge-argus-ui\dist\cvau.exe`（build / publish / launch-released 均覆盖）。

- **禁止**把 `clash-verge-rev` 整仓打进本仓。  
- **禁止**未评估许可/维护成本就 vendoring 整份 Argus。  
- **M1 GPUI**：workspace 依赖 crates.io `gpui` 0.2.2；Argus `gpui-pre` 补丁集仍走 `vendor/` 评估路径（见 [`m1-gpui-shell.md`](m1-gpui-shell.md)）。

## 5. 已锁定决策（实现时不得回退）

| ID | 决定 |
|----|------|
| **D1a** | 上游 `clash-verge-rev` **≥2.6.0** 为实施基线 |
| **D2** | **Windows only** + **Argus GPUI 全套**；否决「模式先行留 Tauri WebView」 |
| **D3b** | **外置编辑器**为主；小场景可辅 GPUI 简易编辑 |
| **D4c** | **混合 Home**：默认概况带，高级可恢复卡片 |
| **D5** | 沿用 **Argus** `token`/`theme.json`；**废弃 `css_injection`** |
| **WebView** | 过渡/可废弃，非 UI 真源 |

详情：[`docs/clash-verge-argus-ui-plan.md`](../docs/clash-verge-argus-ui-plan.md) §6 · 索引见 [`README.md`](README.md)。

## 6. Agent 检查清单（每轮结束前勾）

- [ ] 改动范围与本切片目标一致  
- [ ] `.\scripts\check.ps1` 通过  
- [ ] 未引入整仓 Argus / 完整 Verge fork  
- [ ] 文档若触及决策，与 D1–D5 一致  
- [ ] 已 commit；已用本机 `gh` 直推或 **`gh pr merge`** 合入 **main**（非 Cursor ManagePullRequest）；CI **ci**（含 build）已触发或已绿  
- [ ] **功能合 main 后**：已触发 **Release 池**（或已另开 Release worker）；见 [`windows-release.md`](windows-release.md)  
- [ ] **Release 后**：已覆盖稳定路径 `dist\cvau.exe` 并 **启动**（`publish-release.ps1` 默认做；或 `launch-released.ps1` / `launch-stable.ps1`）— **勿只报链接**  
- [ ] **截图历史**：已更新 `docs/screenshots/` + [`docs/screenshot-history.md`](../docs/screenshot-history.md)（功能/UI 变更时）

## 7. 交叉链接

| 文档 | 用途 |
|------|------|
| [README.md](README.md) | agentdocs 索引 |
| [../README.md](../README.md) | 仓入口 + 决策表 |
| [../docs/clash-verge-argus-ui-plan.md](../docs/clash-verge-argus-ui-plan.md) | 可执行计划 |
| [windows-release.md](windows-release.md) | Windows 打包与发布 |
| [p3f-sysproxy-close-tray.md](p3f-sysproxy-close-tray.md) | P3f 系统代理 / 关窗托盘 / Connections |
| [ui-polish-debug-overlay.md](ui-polish-debug-overlay.md) | Debug overlay / 空态 / 已完成 vs 仍缺 |
| [icons-i18n-dark.md](icons-i18n-dark.md) | 侧栏 SVG / i18n / Dark 校对 |
| [p3h-tun-mode.md](p3h-tun-mode.md) | P3h TUN 开关 / stub 模拟 |
| [p3i-tun-helper.md](p3i-tun-helper.md) | P3i TUN 提权 helper / UAC / wintun |
| [p3g-curve-delay-refresh.md](p3g-curve-delay-refresh.md) | P3g 曲线 / 测速进度 / 订阅定时刷新 |
| [p3e-delay-profiles-sysproxy.md](p3e-delay-profiles-sysproxy.md) | P3e 测速 / 订阅 / sysproxy |
| [p2-settings-shell.md](p2-settings-shell.md) | P2 Settings 壳 |
| [p1-realtime-data.md](p1-realtime-data.md) | P1 Mihomo + Connections |
| [m1-gpui-shell.md](m1-gpui-shell.md) | M1 GPUI 壳 |
| [argus-ui-system.md](argus-ui-system.md) | Argus UI 体系分析 |
| [clash-verge-ui-map.md](clash-verge-ui-map.md) | Verge UI 映射 |
