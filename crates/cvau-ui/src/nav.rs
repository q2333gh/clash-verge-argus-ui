//! 导航页枚举（侧栏：Home / Proxies / Connections / Rules / Logs / Settings）。

use crate::i18n::{t, Locale};
use cvau_host::UiPageHint;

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

impl From<Page> for UiPageHint {
    fn from(page: Page) -> Self {
        match page {
            Page::Home => UiPageHint::Home,
            Page::Proxies => UiPageHint::Proxies,
            Page::Profiles => UiPageHint::Profiles,
            Page::Connections => UiPageHint::Connections,
            Page::Rules => UiPageHint::Rules,
            Page::Logs => UiPageHint::Logs,
            Page::Settings => UiPageHint::Settings,
        }
    }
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

    /// 英文稳定 id（元素 id / 调试）。
    pub fn id(self) -> &'static str {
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

    /// 侧栏文案（i18n）。
    pub fn label(self, locale: Locale) -> &'static str {
        let key = match self {
            Page::Home => "nav.home",
            Page::Proxies => "nav.proxies",
            Page::Profiles => "nav.profiles",
            Page::Connections => "nav.connections",
            Page::Rules => "nav.rules",
            Page::Logs => "nav.logs",
            Page::Settings => "nav.settings",
        };
        t(locale, key)
    }

    /// GPUI AssetSource 路径（`resources/icons/*.svg`）。
    pub fn icon_path(self) -> &'static str {
        match self {
            Page::Home => "icons/home.svg",
            Page::Proxies => "icons/proxies.svg",
            Page::Profiles => "icons/profiles.svg",
            Page::Connections => "icons/connections.svg",
            Page::Rules => "icons/rules.svg",
            Page::Logs => "icons/logs.svg",
            Page::Settings => "icons/settings.svg",
        }
    }

    /// 侧栏短标（无 AssetSource 时的回退字形）。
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
