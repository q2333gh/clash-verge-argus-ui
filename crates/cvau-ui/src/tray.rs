//! Windows 系统托盘（`tray-icon` + 菜单；Win32 显隐主窗）。
//!
//! ## 能力
//!
//! - 创建通知区图标；右键菜单：**显示主窗口** / **隐藏到托盘** / **退出**
//! - 工具栏按钮与菜单共用 [`TrayAction`]
//! - 隐藏/显示：经 HWND 调 `ShowWindow`（见限制）
//! - 退出：`cx.quit()`（headless/测试不建图标，Exit 只记状态）
//!
//! ## 限制（agentdocs 亦写）
//!
//! 1. GPUI 0.2.2 Windows 上 `App::hide()` 为空实现；不能靠平台 hide。
//! 2. 真隐藏依赖启动时抓到的 **Win32 HWND** + `user32!ShowWindow`；无 HWND 时仅改状态字。
//! 3. 标题栏关闭由 `Window::on_window_should_close` 拦截 → 隐藏到托盘（不销毁）。
//! 4. 菜单/点击事件在 UI tick 里 `try_recv` 泵送，最坏延迟约一个 tick（未接 winit EventLoopProxy）。
//! 5. `--headless` / 单元测试 **不**创建系统图标。
//! 6. 图标为程序生成的 16×16 RGBA 色块，非品牌 ICO。

#![allow(dead_code)]

use std::sync::{Arc, Mutex};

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

/// 托盘运行时状态（可无系统图标，便于 headless）。
pub struct TrayState {
    pub minimized: bool,
    pub exit_requested: bool,
    pub last_action: Option<TrayAction>,
    pub note: String,
    /// 是否已成功创建通知区图标。
    pub system_tray: bool,
    hwnd: Option<isize>,
    pending: Arc<Mutex<Vec<TrayAction>>>,
    #[cfg(windows)]
    _sys: Option<SystemTrayHold>,
}

impl Default for TrayState {
    fn default() -> Self {
        Self::new()
    }
}

impl TrayState {
    pub fn new() -> Self {
        Self {
            minimized: false,
            exit_requested: false,
            last_action: None,
            note: "tray · 未挂系统图标".into(),
            system_tray: false,
            hwnd: None,
            pending: Arc::new(Mutex::new(Vec::new())),
            #[cfg(windows)]
            _sys: None,
        }
    }

    pub fn status_label(&self) -> &'static str {
        if self.exit_requested {
            "exit-req"
        } else if self.minimized {
            "minimized"
        } else if self.system_tray {
            "tray-on"
        } else {
            "visible"
        }
    }

    pub fn set_hwnd(&mut self, hwnd: isize) {
        if hwnd != 0 {
            self.hwnd = Some(hwnd);
        }
    }

    pub fn hwnd(&self) -> Option<isize> {
        self.hwnd
    }

    /// 尝试创建系统托盘；失败则保持无图标（工具栏动作仍可用）。
    pub fn try_attach_system_tray(&mut self) {
        #[cfg(windows)]
        {
            match SystemTrayHold::spawn(self.pending.clone()) {
                Ok(hold) => {
                    self._sys = Some(hold);
                    self.system_tray = true;
                    self.note = "系统托盘已挂 · 右键：显示/隐藏/退出".into();
                }
                Err(e) => {
                    self.system_tray = false;
                    self.note = format!("托盘创建失败: {e}");
                }
            }
        }
        #[cfg(not(windows))]
        {
            self.note = "非 Windows · 无系统托盘".into();
        }
    }

    /// 泵送菜单/点击事件到 pending，再返回本帧动作列表。
    pub fn drain_actions(&mut self) -> Vec<TrayAction> {
        #[cfg(windows)]
        {
            pump_tray_events(&self.pending);
        }
        let mut g = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *g)
    }

    /// 仅更新逻辑状态（hide/show HWND 由调用方做）；返回状态条文案。
    pub fn apply_logic(&mut self, action: TrayAction) -> String {
        self.last_action = Some(action);
        match action {
            TrayAction::MinimizeToTray => {
                self.minimized = true;
                if self.hwnd.is_some() {
                    self.note = "已隐藏到托盘（ShowWindow SW_HIDE）".into();
                } else {
                    self.note = "minimize 已记 · 无 HWND，窗口可能仍可见".into();
                }
                format!("托盘 · {}", self.note)
            }
            TrayAction::Show => {
                self.minimized = false;
                if self.hwnd.is_some() {
                    self.note = "已显示主窗口（ShowWindow + activate）".into();
                } else {
                    self.note = "show 已记 · 无 HWND".into();
                }
                format!("托盘 · {}", self.note)
            }
            TrayAction::Exit => {
                self.exit_requested = true;
                self.note = "退出已请求（cx.quit）".into();
                format!("托盘 · {}", self.note)
            }
        }
    }

    /// Win32 显隐；无 hwnd 则 noop。
    pub fn apply_window_visibility(&self, visible: bool) {
        if let Some(hwnd) = self.hwnd {
            win_show_window(hwnd, visible);
        }
    }
}

/// 兼容旧测试名。
pub type TrayStub = TrayState;

#[cfg(windows)]
struct SystemTrayHold {
    _tray: tray_icon::TrayIcon,
    _show: tray_icon::menu::MenuItem,
    _hide: tray_icon::menu::MenuItem,
    _exit: tray_icon::menu::MenuItem,
}

#[cfg(windows)]
impl SystemTrayHold {
    fn spawn(pending: Arc<Mutex<Vec<TrayAction>>>) -> Result<Self, String> {
        use tray_icon::menu::{Menu, MenuItem, PredefinedMenuItem};
        use tray_icon::TrayIconBuilder;

        let show = MenuItem::with_id("cvau.show", "显示主窗口", true, None);
        let hide = MenuItem::with_id("cvau.hide", "隐藏到托盘", true, None);
        let exit = MenuItem::with_id("cvau.exit", "退出", true, None);
        let show_id = show.id().clone();
        let hide_id = hide.id().clone();
        let exit_id = exit.id().clone();

        let menu = Menu::new();
        menu.append(&show)
            .map_err(|e| format!("menu append show: {e}"))?;
        menu.append(&hide)
            .map_err(|e| format!("menu append hide: {e}"))?;
        menu.append(&PredefinedMenuItem::separator())
            .map_err(|e| format!("menu sep: {e}"))?;
        menu.append(&exit)
            .map_err(|e| format!("menu append exit: {e}"))?;

        let icon = make_tray_icon().map_err(|e| format!("icon: {e}"))?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Clash Verge × Argus UI")
            .with_icon(icon)
            .build()
            .map_err(|e| format!("TrayIconBuilder: {e}"))?;

        // MenuId 对照（本进程仅一个托盘）；事件在 tick 中 try_recv。
        TRAY_IDS.with(|cell| {
            *cell.borrow_mut() = Some(TrayIds {
                show: show_id,
                hide: hide_id,
                exit: exit_id,
                pending,
            });
        });

        Ok(Self {
            _tray: tray,
            _show: show,
            _hide: hide,
            _exit: exit,
        })
    }
}

#[cfg(windows)]
struct TrayIds {
    show: tray_icon::menu::MenuId,
    hide: tray_icon::menu::MenuId,
    exit: tray_icon::menu::MenuId,
    pending: Arc<Mutex<Vec<TrayAction>>>,
}

#[cfg(windows)]
thread_local! {
    static TRAY_IDS: std::cell::RefCell<Option<TrayIds>> = const { std::cell::RefCell::new(None) };
}

#[cfg(windows)]
fn push_pending(pending: &Arc<Mutex<Vec<TrayAction>>>, action: TrayAction) {
    if let Ok(mut g) = pending.lock() {
        g.push(action);
    }
}

#[cfg(windows)]
fn pump_tray_events(fallback_pending: &Arc<Mutex<Vec<TrayAction>>>) {
    use tray_icon::menu::MenuEvent;
    use tray_icon::{MouseButton, MouseButtonState, TrayIconEvent};

    TRAY_IDS.with(|cell| {
        let ids = cell.borrow();
        let Some(ids) = ids.as_ref() else {
            return;
        };
        while let Ok(ev) = MenuEvent::receiver().try_recv() {
            if ev.id == ids.show {
                push_pending(&ids.pending, TrayAction::Show);
            } else if ev.id == ids.hide {
                push_pending(&ids.pending, TrayAction::MinimizeToTray);
            } else if ev.id == ids.exit {
                push_pending(&ids.pending, TrayAction::Exit);
            }
        }
        while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
            match ev {
                TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                } => push_pending(&ids.pending, TrayAction::Show),
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } => {
                    // 左键单击：若已隐藏则显示
                    push_pending(&ids.pending, TrayAction::Show);
                }
                _ => {}
            }
        }
        let _ = fallback_pending;
    });
}

#[cfg(windows)]
fn make_tray_icon() -> Result<tray_icon::Icon, String> {
    // 16×16 蓝紫块（非品牌资源）
    const W: u32 = 16;
    const H: u32 = 16;
    let mut rgba = vec![0u8; (W * H * 4) as usize];
    for y in 0..H {
        for x in 0..W {
            let i = ((y * W + x) * 4) as usize;
            let edge = x == 0 || y == 0 || x == W - 1 || y == H - 1;
            if edge {
                rgba[i] = 0x1e;
                rgba[i + 1] = 0x3a;
                rgba[i + 2] = 0x5f;
                rgba[i + 3] = 0xff;
            } else {
                rgba[i] = 0x3b;
                rgba[i + 1] = 0x82;
                rgba[i + 2] = 0xf6;
                rgba[i + 3] = 0xff;
            }
        }
    }
    tray_icon::Icon::from_rgba(rgba, W, H).map_err(|e| e.to_string())
}

fn win_show_window(hwnd: isize, visible: bool) {
    #[cfg(windows)]
    {
        // 避免强依赖 windows-sys feature 矩阵；直接链 user32。
        #[link(name = "user32")]
        extern "system" {
            fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
            fn SetForegroundWindow(hwnd: isize) -> i32;
        }
        const SW_HIDE: i32 = 0;
        const SW_SHOW: i32 = 5;
        const SW_RESTORE: i32 = 9;
        unsafe {
            if visible {
                ShowWindow(hwnd, SW_RESTORE);
                ShowWindow(hwnd, SW_SHOW);
                SetForegroundWindow(hwnd);
            } else {
                ShowWindow(hwnd, SW_HIDE);
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (hwnd, visible);
    }
}

/// 从 GPUI [`Window`] 取 Win32 HWND。
pub fn hwnd_from_window(window: &gpui::Window) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    // 勿用 `window.window_handle()`：那是 GPUI 的 AnyWindowHandle。
    let handle = HasWindowHandle::window_handle(window).ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(w) => {
            let hwnd = w.hwnd.get();
            if hwnd == 0 {
                None
            } else {
                Some(hwnd)
            }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimize_show_exit_cycle() {
        let mut t = TrayState::new();
        assert!(!t.minimized);
        let _ = t.apply_logic(TrayAction::MinimizeToTray);
        assert!(t.minimized);
        let _ = t.apply_logic(TrayAction::Show);
        assert!(!t.minimized);
        let _ = t.apply_logic(TrayAction::Exit);
        assert!(t.exit_requested);
    }

    #[test]
    fn status_labels() {
        let mut t = TrayState::new();
        assert_eq!(t.status_label(), "visible");
        t.system_tray = true;
        assert_eq!(t.status_label(), "tray-on");
        let _ = t.apply_logic(TrayAction::MinimizeToTray);
        assert_eq!(t.status_label(), "minimized");
    }
}
