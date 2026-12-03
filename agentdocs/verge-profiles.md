# Verge 级 Profiles

> 基线：图标/i18n `24d78a5`（PR #15）· Windows-only GPUI  
> 非目标：Verge enhance / provider 商店 / 内嵌 YAML 编辑 / 订阅规则合并管线

## 完成范围

| 项 | 状态 | 说明 |
|----|------|------|
| 远程订阅 URL | ✅ | 「添加订阅」= 剪贴板 URL → HTTP GET → `{stem}.yaml` + `{stem}.url` |
| 本地导入 | ✅ | 「导入」= Windows 文件对话框 → 复制进 `profiles/` |
| 启用 / 切换 | ✅ | `settings.active_profile`；有核心则 `PUT /configs?force=true` **payload** 热加载 |
| 删除 | ✅ | 删文件 + `.url` / `.meta.json`；若为当前启用则清空 active |
| 流量 / 到期 | ✅ | 响应头 `subscription-userinfo` → `{stem}.meta.json`；无则列显示 `—` |
| D3b 外置编辑 | ✅ | 点名称 / 打开目录（保留） |
| 更新订阅 | ✅ | 既有 sidecar / 头注释 URL；更新时同步写 meta |

## Mihomo 热加载

- API：`PUT /configs?force=true` body `{"path":"","payload":"<yaml>"}`
- **优先 payload**（不依赖 Mihomo `SAFE_PATHS`；外部 controller 常见限制）
- 可选：`put_configs_path` 绝对路径（需 SAFE_PATHS）
- stub / 无核心：仅本地标记启用，状态条文案标明「无 Mihomo 热加载」

## 订阅头约定

```
subscription-userinfo: upload=…; download=…; total=…; expire=…
```

- `upload`/`download`/`total`：字节；列表「Traffic」= 已用(/总量)
- `expire`：UNIX 秒 → `YYYY-MM-DD`；缺省省略为 `—`
- 落盘：`{stem}.meta.json`（与 `.url` 同级；列表跳过）

## UI

| 控件 | 行为 |
|------|------|
| 添加订阅 | 读剪贴板首个非空行作 URL |
| 导入 | OpenFileDialog yaml/yml/json |
| 启用 | 当前行 ● + selected 底；再点其它行切换 |
| 更新 | 有 URL 才可点 |
| 删除 | 立即删本地文件（无二次确认；后续可加） |
| 点名称 | D3b 外置编辑器 |

## 门禁

```powershell
cd X:\code\clash-verge-argus-ui
.\scripts\check.ps1
.\scripts\run-stub.ps1 -Headless
.\scripts\run-stub.ps1
# Profiles：复制 https://… → 添加订阅 · 导入 · 启用 · 更新 · 删除 · 点名编辑
```

## Crate 落点

| Crate | 变更 |
|-------|------|
| `cvau-host` | `profiles` CRUD · `SubscriptionUserInfo` · `MihomoClient::put_configs_*` · `AppSettings.active_profile` · `Host::activate_profile` |
| `cvau-ui` | `profiles_page` 工具栏 + Traffic/Expire/启用/删除 |
| `locales/` | 空态 hint |

## 已完成 vs 仍缺（更新后）

| 项 | 状态 |
|----|------|
| Verge 级 Profiles CRUD / 热加载 | ✅ 本轮 |
| 订阅头流量/到期 | ✅ 有则显示 |
| D3b 外置编辑 | ✅ 保留 |
| Verge enhance 内核 / 商店 | ❌（订阅合并管线仍不做） |
| Mihomo proxy providers UI | ✅ 见 [`providers-proxies.md`](providers-proxies.md) |
| TUN 提权 helper | ✅ 最小路径 — [`p3i-tun-helper.md`](p3i-tun-helper.md)；无 Service Mode |
| 安装器 / 首次引导 | ✅ 最小路径 — [`installer-first-run.md`](installer-first-run.md) |
| 测速取消 UX | ✅ v0.1.15 |
| 全页 i18n / 暗色精修 | ❌ |
| 无障碍全面核验 | ❌ |
