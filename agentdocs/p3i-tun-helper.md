# P3i：TUN 提权 helper（Windows）

> 基线：Profiles 合 main · P3h TUN 开关已落地  
> 非目标：Service Mode 安装/IPC · 签名/捆绑 wintun · 静默提权 · 完整 TunViewer 字段

## 完成范围

| 项 | 状态 | 说明 |
|----|------|------|
| 管理员探测 | ✅ | `shell32!IsUserAnAdmin` |
| wintun 探测 | ✅ | exe 旁 / System32 / 配置目录 / PATH 的 `wintun.dll` |
| 以管理员重启 | ✅ | `ShellExecuteW(runas)` + UAC；成功后 UI `cx.quit()` |
| 打开 wintun 说明 | ✅ | 浏览器打开 https://www.wintun.net/ |
| Settings 联动 | ✅ | 前置条件行 + 开关文案随 elevated/wintun 变化 + 两个按钮 |
| 开启预检 | ✅ | 真核心 `set_tun_enable(true)` 前 `preflight_enable`；失败不 PATCH、不翻开关 |
| 失败可恢复 | ✅ | 取消 UAC / 缺 dll / PATCH 失败 → 状态条提示色；系统代理仍可用 |
| stub | ✅ | 演示开关仍不拦；前置条件仍显示本机真实探测 |

## 约定

- **不装 Service**：本轮只做「请求管理员 / 提示安装 wintun」最小路径。
- **不静默提权**：用户必须点「以管理员重启」才弹 UAC。
- **不捆绑驱动**：只探测与打开说明页；dll 可由用户放到程序目录或 System32。
- **关闭 TUN** 不做前置检查。

## 门禁

```powershell
cd X:\code\clash-verge-argus-ui
.\scripts\check.ps1
.\scripts\run-stub.ps1 -Headless
```

## Crate 落点

| Crate | 变更 |
|-------|------|
| `cvau-host` | `tun_helper` · `TunPrereqView` · `Host::tun_prereq` / `request_admin_restart` / `open_wintun_help` · `set_tun_enable` 预检 |
| `cvau-ui` | Settings TUN 前置条件/按钮 · `request_tun_admin` · `open_wintun_help` |
