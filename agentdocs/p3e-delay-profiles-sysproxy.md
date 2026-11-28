# P3e：延迟测速 · 订阅真下载 · 系统代理说明 · 列表密度

> 基线：Argus light `6c2048b`+ · Windows-only GPUI  
> 非目标：完整 Verge sysproxy helper / enhance 订阅内核 / 关窗到托盘

## 完成范围

| 项 | 状态 | 说明 |
|----|------|------|
| Proxies 测速 | ✅ | `GET /group/{g}/delay` 优先，缺漏再 `GET /proxies/{n}/delay`；stub 填伪延迟 |
| Delay 列展示 | ✅ | 既有列 + 测速写回 `delay_ms`；色阶绿/墨/警告 |
| Profiles 更新订阅 | ✅ 最小真实现 | sidecar `{stem}.url` 或头注释 `# cvau-url:` → HTTP GET 覆盖本地文件 |
| 系统代理开关 | ✅ disabled + 说明 | Mihomo REST 无 OS API；Settings 明确不可用 |
| 列表密度 / 选中 / 空态 | ✅ | 行高 24、选中 accent 条 + selected@15%、空态居中提示 |

## 订阅 URL 约定

1. 同目录 sidecar：`my.yaml` → `my.url`（单行 `https://...`）
2. 文件头（前 32 行）：`# cvau-url: https://...` / `# subscription-url:` / `# https://...`
3. 无 URL → 行显示「无 URL」，点击仍给错误说明

## 系统代理

不接 WinINET/注册表 helper。用户可继续用工具栏 **Global/Rule/Direct**（Mihomo `PATCH /configs`）。

## 门禁

```powershell
cd X:\code\clash-verge-argus-ui
.\scripts\check.ps1
.\scripts\run-stub.ps1 -Headless
```

## Crate 落点

| Crate | 变更 |
|-------|------|
| `cvau-host` | `mihomo::test_*_delay` · `Host::test_proxies_delay` · `profiles::update_subscription` |
| `cvau-ui` | Proxies「测速」· Profiles 真更新 · Settings 系统代理 disabled · 行高/选中/空态 |
