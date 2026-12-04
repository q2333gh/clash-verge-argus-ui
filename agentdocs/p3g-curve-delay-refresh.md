# P3g：tiny-skia 曲线 · 测速进度/并行 · 订阅定时刷新

> 基线：P3f `d3e4875` · Windows-only GPUI  
> 非目标：完整 Argus ChartLayer / DirectComposition 合成 · 无限并行测速

## 完成范围

| 项 | 状态 | 说明 |
|----|------|------|
| Home 流量曲线 | ✅ | `tiny-skia` 位图 + 采样缓冲；新采样优先左移缓存列，量程剧变则全量重绘；块字符 sparkline 保留 |
| Proxies 测速进度 | ✅ | 后台线程；按钮/底栏显示 `done/total`；完成后写回 Delay 列 |
| 测速取消 | ✅ | 进行中工具栏切「取消」；组间 / 叶 chunk 间停；部分 delay 仍写入 |
| 并行上限 | ✅ | 叶节点 `DELAY_TEST_PARALLEL=6` · 最多 `DELAY_TEST_LEAF_CAP=48` |
| Profiles 定时刷新 | ✅ | `settings.json` → `profile_auto_refresh_secs`（0/3600/21600/86400）；Host tick 到期更新有 URL 的订阅 |
| 浅色截图 | ✅ | `docs/screenshots/latest.png`（Y9 本机 stub 窗） |

## settings.json 增量

```json
{
  "profile_auto_refresh_secs": 0
}
```

`0` = 关；Settings → Profiles 订阅 可点 1h / 6h / 24h。

## 曲线约定

- 输入仍为 `UiSnapshot.rate_history`（Host tick `push`）
- `SparklineCache::sync`：仅 `sample_seq` 变化重建
- 位图 → `RenderImage`（BGRA 直传）→ `gpui::img`；**不** `encode_png`（v0.1.26）
- 旧帧：`drain_stale_images` + `App::drop_image`（保留 Arc 单槽）
- **忌**每帧重算 path

## 测速约定

- UI：`Host::start_proxies_delay_test`（非阻塞）
- 取消：`Host::cancel_proxies_delay_test`（组间 / 叶 chunk 间；在飞 HTTP 可能仍完成）
- 同步路径：`test_proxies_delay`（stub / headless / 测试）
- 进度：`DelayTestProgress { running, done, total, message, cancel_requested }`

## 门禁

```powershell
cd X:\code\clash-verge-argus-ui
.\scripts\check.ps1
.\scripts\run-stub.ps1 -Headless
```

## Crate 落点

| Crate | 变更 |
|-------|------|
| `cvau-host` | `DelayTestProgress` · 并行测速 · `profile_auto_refresh_secs` + tick |
| `cvau-ui` | `charts` tiny-skia · Proxies 进度态 · Settings 定时刷新 |
| workspace | `tiny-skia = 0.11` |
