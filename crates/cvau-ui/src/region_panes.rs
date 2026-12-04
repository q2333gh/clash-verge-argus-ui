//! GPUI `AnyView::cached` 区域子树：Toolbar / Navigation / Vitals。
//!
//! 脏位见 [`crate::regions::DirtyRegions`]；Page / TableBody / Status 仍在 `Desktop::render`
//! 内全量重建（crates.io gpui 0.2.2 无 Argus AnyView region replay）。

use cvau_host::ProxyMode;
use gpui::{
    div, prelude::*, px, svg, Context, Entity, IntoElement, MouseButton, Render, SharedString,
    StyleRefinement, WeakEntity, Window,
};

use crate::i18n::{t, Locale};
use crate::nav::Page;
use crate::theme::{control, dimension, nav_rail_width, radius, Palette, ThemeMode};
use crate::tray::TrayAction;
use crate::Desktop;

fn rgba_transparent() -> gpui::Rgba {
    gpui::Rgba {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    }
}

/// 缓存布局：definite size（`AnyView::cached` 要求）。
pub fn toolbar_cache_style() -> StyleRefinement {
    StyleRefinement::default()
        .h(dimension("toolbarHeight"))
        .w_full()
        .flex_shrink_0()
}

pub fn nav_cache_style() -> StyleRefinement {
    StyleRefinement::default()
        .w(nav_rail_width())
        .h_full()
        .flex_shrink_0()
}

pub fn vitals_cache_style() -> StyleRefinement {
    StyleRefinement::default()
        .h(dimension("vitalsHeight"))
        .w_full()
        .flex_shrink_0()
}

/// 窗口级区域 Entity 句柄（在 `Desktop::attach_region_panes` 创建）。
pub struct RegionPanes {
    pub toolbar: Entity<ToolbarPane>,
    pub nav: Entity<NavPane>,
    pub vitals: Entity<VitalsPane>,
}

impl RegionPanes {
    pub fn mount(desktop: WeakEntity<Desktop>, cx: &mut Context<Desktop>) -> Self {
        let toolbar = cx.new(|_| ToolbarPane::new(desktop.clone()));
        let nav = cx.new(|_| NavPane::new(desktop.clone()));
        let vitals = cx.new(|_| VitalsPane::new());
        Self {
            toolbar,
            nav,
            vitals,
        }
    }
}

// ── Toolbar ──────────────────────────────────────────────────────────

pub struct ToolbarPane {
    desktop: WeakEntity<Desktop>,
    p: Palette,
    debug: bool,
    non_live: bool,
    src_label: SharedString,
    current_mode: ProxyMode,
    tray_minimized: bool,
    theme: ThemeMode,
}

impl ToolbarPane {
    fn new(desktop: WeakEntity<Desktop>) -> Self {
        Self {
            desktop,
            p: Palette::light(),
            debug: false,
            non_live: false,
            src_label: "live".into(),
            current_mode: ProxyMode::Rule,
            tray_minimized: false,
            theme: ThemeMode::Light,
        }
    }

    pub fn sync(&mut self, s: ToolbarSync) {
        self.p = s.p;
        self.debug = s.debug;
        self.non_live = s.non_live;
        self.src_label = s.src_label;
        self.current_mode = s.current_mode;
        self.tray_minimized = s.tray_minimized;
        self.theme = s.theme;
    }
}

pub struct ToolbarSync {
    pub p: Palette,
    pub debug: bool,
    pub non_live: bool,
    pub src_label: SharedString,
    pub current_mode: ProxyMode,
    pub tray_minimized: bool,
    pub theme: ThemeMode,
}

impl Render for ToolbarPane {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p;
        let debug = self.debug;
        let non_live = self.non_live;
        let src_label = self.src_label.clone();
        let current_mode = self.current_mode;
        let tray_minimized = self.tray_minimized;
        let theme = self.theme;
        let desktop = self.desktop.clone();

        div()
            .id("region-toolbar")
            .size_full()
            .px_4()
            .flex()
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(p.stroke)
            .bg(p.layer_strong)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(p.accent)
                            .child("Clash Verge × Argus"),
                    )
                    .when(non_live || debug, |el| {
                        let desktop = desktop.clone();
                        el.child(
                            div()
                                .id("btn-data-source")
                                .h(px(control::HEIGHT_SMALL))
                                .px(px(control::PAD_X_SMALL))
                                .rounded(px(radius::CONTROL))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_xs()
                                .when(debug, |el| el.cursor_pointer())
                                .bg(if non_live { p.warning } else { p.hover })
                                .text_color(if non_live { p.on_accent } else { p.upload })
                                .border_1()
                                .border_color(if non_live { p.warning } else { p.stroke })
                                .child(src_label)
                                .when(debug, move |el| {
                                    el.on_mouse_down(MouseButton::Left, {
                                        let desktop = desktop.clone();
                                        move |_, _, cx| {
                                            if let Some(d) = desktop.upgrade() {
                                                d.update(cx, |this, cx| {
                                                    this.cycle_data_source();
                                                    this.notify_paint(cx);
                                                });
                                            }
                                        }
                                    })
                                }),
                        )
                    })
                    .child(
                        div()
                            .id("mode-switcher")
                            .flex()
                            .items_center()
                            .gap_1()
                            .children(ProxyMode::ALL.iter().map(|&mode| {
                                let active = mode == current_mode;
                                let desktop = desktop.clone();
                                div()
                                    .id(SharedString::from(format!("mode-{}", mode.as_api())))
                                    .h(px(control::HEIGHT_SMALL))
                                    .px(px(control::PAD_X_SMALL))
                                    .rounded(px(radius::CONTROL))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .text_xs()
                                    .when(active, |el| {
                                        el.bg(p.accent)
                                            .text_color(p.on_accent)
                                            .border_1()
                                            .border_color(p.accent)
                                    })
                                    .when(!active, |el| {
                                        el.bg(p.control)
                                            .border_1()
                                            .border_color(p.stroke)
                                            .text_color(p.ink_2)
                                            .hover(|el| el.bg(p.hover).text_color(p.ink))
                                    })
                                    .child(mode.as_str())
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        if let Some(d) = desktop.upgrade() {
                                            d.update(cx, |this, cx| {
                                                this.set_proxy_mode(mode);
                                                this.notify_paint(cx);
                                            });
                                        }
                                    })
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child({
                        let desktop = desktop.clone();
                        div()
                            .id("btn-tray-minimize")
                            .h(px(control::HEIGHT_SMALL))
                            .px(px(control::PAD_X_SMALL))
                            .rounded(px(radius::CONTROL))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .text_xs()
                            .text_color(p.ink_2)
                            .hover(|el| el.bg(p.hover).text_color(p.ink))
                            .child(if tray_minimized {
                                "托盘·显示"
                            } else {
                                "托盘·最小化"
                            })
                            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                if let Some(d) = desktop.upgrade() {
                                    d.update(cx, |this, cx| {
                                        if this.tray.minimized {
                                            this.tray_action(TrayAction::Show, window, cx);
                                        } else {
                                            this.tray_action(
                                                TrayAction::MinimizeToTray,
                                                window,
                                                cx,
                                            );
                                        }
                                        this.notify_paint(cx);
                                    });
                                }
                            })
                    })
                    .child({
                        let desktop = desktop.clone();
                        div()
                            .id("btn-tray-exit")
                            .h(px(control::HEIGHT_SMALL))
                            .px(px(control::PAD_X_SMALL))
                            .rounded(px(radius::CONTROL))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .text_xs()
                            .text_color(p.warning)
                            .hover(|el| el.bg(p.hover))
                            .child("托盘·退出")
                            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                if let Some(d) = desktop.upgrade() {
                                    d.update(cx, |this, cx| {
                                        this.tray_action(TrayAction::Exit, window, cx);
                                        this.notify_paint(cx);
                                    });
                                }
                            })
                    })
                    .child({
                        let desktop = desktop.clone();
                        div()
                            .id("btn-toolbar-theme")
                            .h(px(control::HEIGHT_SMALL))
                            .px(px(control::PAD_X_SMALL))
                            .rounded(px(radius::CONTROL))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .text_xs()
                            .text_color(p.ink_2)
                            .hover(|el| el.bg(p.hover).text_color(p.ink))
                            .child(if debug {
                                format!("theme={theme:?} · click · D5")
                            } else {
                                format!("{theme:?}")
                            })
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                if let Some(d) = desktop.upgrade() {
                                    d.update(cx, |this, cx| {
                                        this.cycle_theme(true);
                                        this.notify_paint(cx);
                                    });
                                }
                            })
                    }),
            )
    }
}

// ── Navigation ───────────────────────────────────────────────────────

pub struct NavPane {
    desktop: WeakEntity<Desktop>,
    p: Palette,
    current: Page,
    debug: bool,
    locale: Locale,
    up: SharedString,
    down: SharedString,
}

impl NavPane {
    fn new(desktop: WeakEntity<Desktop>) -> Self {
        Self {
            desktop,
            p: Palette::light(),
            current: Page::Home,
            debug: false,
            locale: Locale::ZhCn,
            up: "0 B/s".into(),
            down: "0 B/s".into(),
        }
    }

    pub fn sync(&mut self, s: NavSync) {
        self.p = s.p;
        self.current = s.current;
        self.debug = s.debug;
        self.locale = s.locale;
        self.up = s.up;
        self.down = s.down;
    }
}

pub struct NavSync {
    pub p: Palette,
    pub current: Page,
    pub debug: bool,
    pub locale: Locale,
    pub up: SharedString,
    pub down: SharedString,
}

impl Render for NavPane {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p;
        let current = self.current;
        let debug = self.debug;
        let locale = self.locale;
        let up = self.up.clone();
        let down = self.down.clone();
        let desktop = self.desktop.clone();

        div()
            .id("region-navigation")
            .size_full()
            .py_2()
            .px_2()
            .border_r_1()
            .border_color(p.stroke)
            .bg(p.layer)
            .flex()
            .flex_col()
            .gap_1()
            .children(Page::SIDEBAR.iter().map(|&page| {
                let active = page == current;
                let label = page.label(locale);
                let id = page.id();
                let icon = page.icon_path();
                let icon_color = if active { p.accent } else { p.ink_3 };
                let desktop = desktop.clone();
                div()
                    .id(SharedString::from(format!("nav-{id}")))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_2()
                    .rounded(px(radius::CARD))
                    .cursor_pointer()
                    .when(active, |el| {
                        el.bg(p.selected)
                            .text_color(p.accent)
                            .font_weight(gpui::FontWeight::MEDIUM)
                    })
                    .when(!active, |el| {
                        el.text_color(p.ink_2)
                            .hover(|el| el.bg(p.hover).text_color(p.ink))
                    })
                    .child(div().w(px(3.)).h(px(16.)).rounded_sm().bg(if active {
                        p.accent
                    } else {
                        rgba_transparent()
                    }))
                    .child(
                        svg()
                            .path(SharedString::from(icon))
                            .size(px(16.))
                            .flex_shrink_0()
                            .text_color(icon_color),
                    )
                    .child(label)
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        if let Some(d) = desktop.upgrade() {
                            d.update(cx, |this, cx| {
                                this.navigate(page);
                                this.notify_paint(cx);
                            });
                        }
                    })
            }))
            .child(div().flex_1())
            .child(
                div()
                    .id("nav-traffic-same-source")
                    .px_3()
                    .py_2()
                    .rounded(px(radius::CARD))
                    .border_1()
                    .border_color(p.stroke)
                    .bg(p.layer_strong)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_xs().text_color(p.ink_3).child(if debug {
                        "traffic (same snap)"
                    } else {
                        t(locale, "traffic")
                    }))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(p.upload)
                            .child(format!("↑ {up}")),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(p.download)
                            .child(format!("↓ {down}")),
                    ),
            )
    }
}

// ── Vitals ───────────────────────────────────────────────────────────

pub struct VitalsPane {
    p: Palette,
    up: SharedString,
    down: SharedString,
    traffic_up: u64,
    traffic_down: u64,
    debug: bool,
    vitals_n: u64,
    table_n: u64,
    nav_n: u64,
    src: SharedString,
    rate_src: SharedString,
}

impl VitalsPane {
    fn new() -> Self {
        Self {
            p: Palette::light(),
            up: "0 B/s".into(),
            down: "0 B/s".into(),
            traffic_up: 0,
            traffic_down: 0,
            debug: false,
            vitals_n: 0,
            table_n: 0,
            nav_n: 0,
            src: "".into(),
            rate_src: "".into(),
        }
    }

    pub fn sync(&mut self, s: VitalsSync) {
        self.p = s.p;
        self.up = s.up;
        self.down = s.down;
        self.traffic_up = s.traffic_up;
        self.traffic_down = s.traffic_down;
        self.debug = s.debug;
        self.vitals_n = s.vitals_n;
        self.table_n = s.table_n;
        self.nav_n = s.nav_n;
        self.src = s.src;
        self.rate_src = s.rate_src;
    }
}

pub struct VitalsSync {
    pub p: Palette,
    pub up: SharedString,
    pub down: SharedString,
    pub traffic_up: u64,
    pub traffic_down: u64,
    pub debug: bool,
    pub vitals_n: u64,
    pub table_n: u64,
    pub nav_n: u64,
    pub src: SharedString,
    pub rate_src: SharedString,
}

impl Render for VitalsPane {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p;
        let up = self.up.clone();
        let down = self.down.clone();
        let debug = self.debug;
        div()
            .id("region-vitals")
            .size_full()
            .px_4()
            .flex()
            .items_center()
            .gap_6()
            .border_b_1()
            .border_color(p.stroke)
            .bg(p.layer_strong)
            .child(vital_chip("Upload", &up, p.upload, p))
            .child(vital_chip("Download", &down, p.download, p))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(div().text_xs().text_color(p.ink_3).child("Σ bytes"))
                    .child(div().text_sm().text_color(p.ink_2).child(format!(
                        "↑{}  ↓{}",
                        cvau_host::format_bytes(self.traffic_up),
                        cvau_host::format_bytes(self.traffic_down)
                    ))),
            )
            .when(debug, |el| {
                el.child(div().flex_1().text_xs().text_color(p.ink_3).child(format!(
                    "regions: vitals×{} table×{} nav×{} · src={} · rate={}",
                    self.vitals_n, self.table_n, self.nav_n, self.src, self.rate_src,
                )))
            })
    }
}

fn vital_chip(label: &str, value: &str, color: gpui::Rgba, p: Palette) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .child(div().text_xs().text_color(p.ink_3).child(label.to_string()))
        .child(
            div()
                .text_xl()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(color)
                .child(value.to_string()),
        )
}

/// 测试/调试：确认 RegionKind → 缓存 pane 映射。
#[cfg(test)]
mod tests {
    use crate::regions::{DirtyRegions, RegionKind};

    #[test]
    fn dirty_maps_only_shell_panes_to_cache_notify() {
        let d = DirtyRegions {
            toolbar: true,
            navigation: false,
            vitals: true,
            page: false,
            table_body: true,
        };
        assert!(d.cached_pane(RegionKind::Toolbar));
        assert!(!d.cached_pane(RegionKind::Navigation));
        assert!(d.cached_pane(RegionKind::Vitals));
        assert!(!d.cached_pane(RegionKind::Page));
        assert!(!d.cached_pane(RegionKind::TableBody));
        assert!(d.needs_page_content());
    }
}
