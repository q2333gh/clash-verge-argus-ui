# 首次引导 · 本机安装助手

> 基线：v0.1.16 providers · Windows-only  
> **非** NSIS / Inno / MSI；portable exe + LOCALAPPDATA 复制 + 快捷方式。

## 完成范围

| 项 | 状态 | 说明 |
|----|------|------|
| 首次欢迎层 | ✅ | 无 `settings.json` 或 `first_run_completed=false` |
| 旧用户迁移 | ✅ | 已有 json 且无字段 → 视为已完成 |
| 本机安装 | ✅ | 复制到 `%LOCALAPPDATA%\clash-verge-argus-ui\bin\cvau.exe` |
| 桌面 / 开始菜单快捷方式 | ✅ | WScript.Shell COM |
| Settings 重入 | ✅ | 「安装 / 首次」分组 |
| `scripts/install-local.ps1` | ✅ | 脚本路径（Release 后可用） |

## 用法

```powershell
cd X:\code\clash-verge-argus-ui
.\scripts\check.ps1
.\scripts\run-stub.ps1
# 首次：欢迎层 →「本机安装 + 快捷方式」或「继续」
.\scripts\install-local.ps1                    # 或对 dist\cvau.exe
.\scripts\install-local.ps1 -ExePath .\dist\cvau.exe
```

Settings → **安装 / 首次** 可再次打开欢迎或重装快捷方式。

## Crate / 脚本

| 路径 | 变更 |
|------|------|
| `cvau-host` | `install` · `AppSettings.first_run_completed` · `should_show_first_run` |
| `cvau-ui` | 欢迎 overlay · Settings 安装分组 |
| `scripts/install-local.ps1` | 无窗脚本安装 |

## 仍缺

| 项 | 说明 |
|----|------|
| 正式安装器（NSIS 等） | 未做 |
| 自动更新 / 安装器静默 | 未做 |
| 协议关联 / 卸载项 ARP | 未做 |
