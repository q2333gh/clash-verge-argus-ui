# Proxy Providers（Mihomo 代理集合）

> 基线：v0.1.15 delay-cancel · Windows-only GPUI  
> **本切片不是** Verge `enhance/*` 订阅合并内核；只接运行时 `/providers/proxies`。

## 完成范围

| 项 | 状态 | 说明 |
|----|------|------|
| `GET /providers/proxies` | ✅ | Host → `UiSnapshot.providers` |
| `PUT /providers/proxies/{name}` | ✅ | Proxies 页「刷新」；成功后拉 proxies |
| Compatible 跳过 | ✅ | `vehicleType=Compatible` 不可刷新 |
| stub 演示 | ✅ | `sub-main`(HTTP) + Compatible 行 |
| Proxies 条带 UI | ✅ | 名 / vehicle / 节点数 / 可选流量 |

## 非目标（仍缺）

| 项 | 说明 |
|----|------|
| Verge enhance 管线 | 脚本合并 / 规则注入 |
| Rule providers | `GET /providers/rules` |
| Provider healthcheck 可视化 | API 有；本轮未做 |
| 独立 Providers 导航页 | 嵌在 Proxies |

## 门禁

```powershell
cd X:\code\clash-verge-argus-ui
.\scripts\check.ps1
.\scripts\run-stub.ps1
# Proxies → Providers 条带 → 对 HTTP 行点「刷新」
```

## Crate 落点

| Crate | 变更 |
|-------|------|
| `cvau-host` | `ProxyProviderRow` · `MihomoClient::{fetch,update}_proxy_provider*` · `Host::refresh_proxy_provider` |
| `cvau-ui` | Proxies `render_providers_strip` |
