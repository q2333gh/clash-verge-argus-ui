//! 导航页枚举（M1：至少 Proxies / Connections / Settings 可切换）。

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
    /// M1 验收：至少三个可切换占位页。
    pub const M1_PAGES: &'static [Page] = &[Page::Proxies, Page::Connections, Page::Settings];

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
}
