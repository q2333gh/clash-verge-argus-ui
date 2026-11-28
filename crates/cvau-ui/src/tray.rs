//! Windows 系统托盘 — P3c **清晰 stub**。
//!
//! ## 为何 stub
//!
//! - 真托盘可用 `tray-icon` + `muda`，但需与 GPUI `WindowHandle` 的 hide/show /
//!   关闭拦截绑定；本仓尚未引入 Argus 式 `platform/` 窗口钩子。
//! - 本模块先提供 **动作通道 + 状态字**，工具栏可演示「最小化到托盘 / 显示 / 退出」
//!   语义；Exit 仅记录意图（不 `process::exit`，避免误杀 `--headless`/测试）。
//!
//! ## 下一步（见 `agentdocs/p3c-mode-proxy-tray.md`）
//!
//! 1. 壳层持有 `WindowHandle`，`MinimizeToTray` → hide；托盘菜单 `Show` → show。
//! 2. 引入 `tray-icon`，在 ticker / 后台线程泵 `TrayIconEvent`。
//! 3. 退出路径：托盘 Exit → `cx.quit()` / 优雅停 Host feeds。

#![allow(dead_code)]

/// 托盘菜单 / 工具栏动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    MinimizeToTray,
    Show,
    Exit,
}

impl TrayAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MinimizeToTray => "minimize",
            Self::Show => "show",
            Self::Exit => "exit",
        }
    }
}

/// 托盘 stub 状态（无系统图标；仅 UI / 状态条可见）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayStub {
    pub minimized: bool,
    pub exit_requested: bool,
    pub last_action: Option<TrayAction>,
    pub note: String,
}

impl Default for TrayStub {
    fn default() -> Self {
        Self::new()
    }
}

impl TrayStub {
    pub fn new() -> Self {
        Self {
            minimized: false,
            exit_requested: false,
            last_action: None,
            note: "tray stub · 无系统图标（见 agentdocs）".into(),
        }
    }

    pub fn status_label(&self) -> &'static str {
        if self.exit_requested {
            "exit-req"
        } else if self.minimized {
            "minimized*"
        } else {
            "visible"
        }
    }

    /// 应用动作；返回写入状态条的文案。
    pub fn apply(&mut self, action: TrayAction) -> String {
        self.last_action = Some(action);
        match action {
            TrayAction::MinimizeToTray => {
                self.minimized = true;
                self.note = "stub: 已记 minimize；窗口仍可见（待 GPUI WindowHandle hide）".into();
                format!("托盘 stub · {}", self.note)
            }
            TrayAction::Show => {
                self.minimized = false;
                self.note = "stub: show · 窗口始终可见".into();
                format!("托盘 stub · {}", self.note)
            }
            TrayAction::Exit => {
                self.exit_requested = true;
                self.note = "stub: exit 已请求（未杀进程；后续接 cx.quit）".into();
                format!("托盘 stub · {}", self.note)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimize_show_exit_cycle() {
        let mut t = TrayStub::new();
        assert!(!t.minimized);
        let _ = t.apply(TrayAction::MinimizeToTray);
        assert!(t.minimized);
        let _ = t.apply(TrayAction::Show);
        assert!(!t.minimized);
        let _ = t.apply(TrayAction::Exit);
        assert!(t.exit_requested);
    }
}
