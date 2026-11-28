//! 导航页枚举（侧栏：Home / Proxies / Connections / Rules / Logs / Settings）。

/// 主界面页面。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Page {
    #[default]
    Home,
    Proxies,
    Profiles,
    Connections,
    Rules,
    Logs,
    Settings,
}

impl Page {
    /// 冒烟：至少三个可切换页；侧栏另含 Home / Rules / Logs。
    pub const M1_PAGES: &'static [Page] = &[
        Page::Proxies,
        Page::Connections,
        Page::Rules,
        Page::Logs,
        Page::Settings,
    ];

    /// 侧栏完整顺序。
    pub const SIDEBAR: &'static [Page] = &[
        Page::Home,
        Page::Proxies,
        Page::Profiles,
        Page::Connections,
        Page::Rules,
        Page::Logs,
        Page::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Page::Home => "Home",
            Page::Proxies => "Proxies",
            Page::Profiles => "Profiles",
            Page::Connections => "Connections",
            Page::Rules => "Rules",
            Page::Logs => "Logs",
            Page::Settings => "Settings",
        }
    }

    /// 侧栏短标（Argus 式视觉锚点；无图标资源时用字形）。
    pub fn glyph(self) -> &'static str {
        match self {
            Page::Home => "⌂",
            Page::Proxies => "◇",
            Page::Profiles => "▤",
            Page::Connections => "⇄",
            Page::Rules => "≡",
            Page::Logs => "☰",
            Page::Settings => "⚙",
        }
    }
}
