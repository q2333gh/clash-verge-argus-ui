//! GPUI UI 层骨架：导航页、主题 token 占位。
//!
//! 目录约定（对齐 Argus，不抄业务）：
//! - `nav` — 侧栏/顶栏页面枚举
//! - `theme` — 沿用 Argus `token` / `theme.json` 思路（D5）
//! - 后续可加 `regions` / `tables` / `charts` 子模块
//!
//! 真源参考：`q2333gh/Argus` 的 `src-gpui/`（本仓不整仓 vendoring）。

#![cfg_attr(not(windows), allow(dead_code))]

pub mod nav;
pub mod theme;

use cvau_host::UiSnapshot;

/// UI 根状态占位（对应 Argus `Desktop` 思路）。
#[derive(Debug)]
pub struct Desktop {
    pub page: nav::Page,
    pub theme: theme::ThemeMode,
    pub snapshot: UiSnapshot,
}

impl Desktop {
    pub fn new(snapshot: UiSnapshot) -> Self {
        Self {
            page: nav::Page::Proxies,
            theme: theme::ThemeMode::System,
            snapshot,
        }
    }

    pub fn navigate(&mut self, page: nav::Page) {
        self.page = page;
    }
}
