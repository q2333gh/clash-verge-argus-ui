//! GPUI UI 层：导航、主题 token、区域失效、代理虚拟表取向。
//!
//! 目录约定（对齐 Argus，不抄业务）：
//! - `nav` — 侧栏页面枚举
//! - `theme` — Argus `token` / `theme.json`（D5）
//! - `regions` — 按因失效账本
//! - `tables` — 虚拟表窗口 / 行缓存键
//!
//! 真源参考：`q2333gh/Argus` 的 `src-gpui/`（本仓不整仓 vendoring）。

#![cfg_attr(not(windows), allow(dead_code))]

pub mod nav;
pub mod regions;
pub mod tables;
pub mod theme;

use std::time::Duration;

use cvau_host::{Host, TickOutcome, UiSnapshot, STUB_TICK};
use gpui::{
    div, prelude::*, px, App, Application, Bounds, Context, Entity, InteractiveElement,
    IntoElement, MouseButton, ParentElement, SharedString, Styled, Timer, Window, WindowBounds,
    WindowOptions,
};
use nav::Page;
use regions::{RegionKind, RegionLedger};
use tables::ProxyTableState;
use theme::{Palette, ThemeMode};

/// UI 根状态（对应 Argus `Desktop`）。
pub struct Desktop {
    pub page: Page,
    pub theme: ThemeMode,
    pub snapshot: UiSnapshot,
    pub host: Host,
    pub regions: RegionLedger,
    pub table: ProxyTableState,
    /// 最近一次失效摘要（状态栏演示用）。
    pub status: SharedString,
}

impl Desktop {
    pub fn new(host: Host) -> Self {
        let snapshot = host.snapshot();
        Self {
            page: Page::Home,
            theme: ThemeMode::Dark,
            snapshot,
            host,
            regions: RegionLedger::new(),
            table: ProxyTableState::default(),
            status: "ready".into(),
        }
    }

    pub fn navigate(&mut self, page: Page) {
        if self.page == page {
            return;
        }
        self.page = page;
        self.regions.apply_navigate();
        self.status = format!(
            "navigate → {} | vitals={} nav={} page={} table={}",
            page.label(),
            self.regions.count(RegionKind::Vitals),
            self.regions.count(RegionKind::Navigation),
            self.regions.count(RegionKind::Page),
            self.regions.count(RegionKind::TableBody),
        )
        .into();
    }

    pub fn apply_host_tick(&mut self) -> TickOutcome {
        let outcome = self.host.tick();
        self.snapshot = self.host.snapshot();
        self.regions.apply_tick(
            outcome.traffic_changed,
            outcome.proxy_values_changed,
            outcome.proxy_structure_changed,
        );
        self.status = format!(
            "tick #{} | ↑{} ↓{} B/s | invalidate vitals={} table={} (nav untouched={})",
            self.snapshot.tick,
            self.snapshot.up_rate,
            self.snapshot.down_rate,
            self.regions.count(RegionKind::Vitals),
            self.regions.count(RegionKind::TableBody),
            self.regions.count(RegionKind::Navigation),
        )
        .into();
        outcome
    }

    fn palette(&self) -> Palette {
        Palette::for_mode(self.theme)
    }

    fn format_rate(bps: u64) -> String {
        const KB: f64 = 1024.0;
        const MB: f64 = KB * 1024.0;
        let v = bps as f64;
        if v >= MB {
            format!("{:.1} MB/s", v / MB)
        } else if v >= KB {
            format!("{:.0} KB/s", v / KB)
        } else {
            format!("{bps} B/s")
        }
    }
}

impl Render for Desktop {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette();
        let page = self.page;

        div()
            .id("cvau-root")
            .flex()
            .flex_col()
            .size_full()
            .bg(p.window_bg)
            .text_color(p.ink)
            .font_family("Segoe UI")
            .child(self.render_toolbar(p, cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.render_nav(p, cx))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .child(self.render_vitals(p))
                            .child(self.render_page(p, page, cx)),
                    ),
            )
            .child(self.render_status(p))
    }
}

impl Desktop {
    fn render_toolbar(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let _ = cx;
        div()
            .id("region-toolbar")
            .h(px(44.))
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
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.ink_3)
                            .child(if self.snapshot.stub {
                                "M1 stub · no Mihomo yet"
                            } else {
                                "live"
                            }),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(p.ink_2)
                    .child(format!("theme={:?} · D5 Argus tokens", self.theme)),
            )
    }

    fn render_nav(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.page;
        div()
            .id("region-navigation")
            .w(px(168.))
            .h_full()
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
                let label = page.label();
                div()
                    .id(SharedString::from(format!("nav-{label}")))
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .when(active, |el| el.bg(p.accent).text_color(p.on_accent))
                    .when(!active, |el| {
                        el.text_color(p.ink_2)
                            .hover(|el| el.bg(p.hover).text_color(p.ink))
                    })
                    .child(label)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.navigate(page);
                            cx.notify();
                        }),
                    )
            }))
    }

    /// D4c：默认概况带（上行/下行速率）。
    fn render_vitals(&self, p: Palette) -> impl IntoElement {
        let up = Self::format_rate(self.snapshot.up_rate);
        let down = Self::format_rate(self.snapshot.down_rate);
        div()
            .id("region-vitals")
            .h(px(72.))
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
                        self.snapshot.traffic_up, self.snapshot.traffic_down
                    ))),
            )
            .child(div().flex_1().text_xs().text_color(p.ink_3).child(format!(
                "regions: vitals×{} table×{} nav×{} (traffic ≠ nav)",
                self.regions.count(RegionKind::Vitals),
                self.regions.count(RegionKind::TableBody),
                self.regions.count(RegionKind::Navigation),
            )))
    }

    fn render_page(&self, p: Palette, page: Page, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("region-page")
            .flex_1()
            .min_h_0()
            .p_4()
            .child(match page {
                Page::Home => self.render_home(p).into_any_element(),
                Page::Proxies => self.render_proxies(p, cx).into_any_element(),
                Page::Connections => {
                    placeholder_page("Connections", "占位页 · M1 后接连接虚拟表", p)
                        .into_any_element()
                }
                Page::Settings => placeholder_page(
                    "Settings",
                    "占位页 · 无编辑器（D3b 外置编辑器，M1 不做）",
                    p,
                )
                .into_any_element(),
                other => placeholder_page(other.label(), "未在 M1 侧栏暴露", p).into_any_element(),
            })
    }

    fn render_home(&self, p: Palette) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_lg()
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .child("Home · 混合概况（D4c）"),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(p.ink_2)
                    .child("默认概况带见上方 Vitals；高级卡片墙可后置恢复。当前为 stub 流量。"),
            )
            .child(div().text_xs().text_color(p.ink_3).child(format!(
                "proxies={} · stub={} · tick={}",
                self.snapshot.proxies.len(),
                self.snapshot.stub,
                self.snapshot.tick
            )))
    }

    fn render_proxies(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let total = self.snapshot.proxies.len();
        let window = self.table.window(total);
        let rows: Vec<_> = self
            .snapshot
            .proxies
            .get(window.first..window.end())
            .unwrap_or(&[])
            .to_vec();

        div()
            .flex()
            .flex_col()
            .size_full()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .child("Proxies"),
                    )
                    .child(div().text_xs().text_color(p.ink_3).child(format!(
                        "virtual rows {}–{} / {} · scroll wheel",
                        window.first.saturating_add(1).min(total.max(1)),
                        window.end(),
                        total
                    ))),
            )
            .child(proxy_header(p))
            .child(
                div()
                    .id("region-table-body")
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .border_1()
                    .border_color(p.stroke)
                    .rounded_md()
                    .bg(p.layer)
                    .on_scroll_wheel(cx.listener(|this, event: &gpui::ScrollWheelEvent, _, cx| {
                        let pixel_delta = event.delta.pixel_delta(px(this.table.row_height));
                        let dy: f32 = -f32::from(pixel_delta.y);
                        this.table.scroll_by(dy, this.snapshot.proxies.len());
                        this.regions.invalidate(RegionKind::TableBody, "scroll");
                        // 滚动只记表体，不碰 vitals/nav
                        this.status = format!(
                            "scroll table · nav={} vitals={} (unchanged by scroll intent)",
                            this.regions.count(RegionKind::Navigation),
                            this.regions.count(RegionKind::Vitals),
                        )
                        .into();
                        cx.notify();
                    }))
                    .children(rows.into_iter().enumerate().map(|(i, row)| {
                        let abs = window.first + i;
                        proxy_row(abs, &row, p)
                    })),
            )
    }

    fn render_status(&self, p: Palette) -> impl IntoElement {
        div()
            .id("status-bar")
            .h(px(28.))
            .px_3()
            .flex()
            .items_center()
            .border_t_1()
            .border_color(p.stroke)
            .bg(p.layer)
            .text_xs()
            .text_color(p.ink_3)
            .child(self.status.clone())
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

fn proxy_header(p: Palette) -> impl IntoElement {
    div()
        .flex()
        .h(px(28.))
        .px_3()
        .items_center()
        .text_xs()
        .text_color(p.ink_3)
        .border_1()
        .border_color(p.stroke)
        .rounded_md()
        .bg(p.layer_strong)
        .child(div().w(px(48.)).child("#"))
        .child(div().flex_1().child("Name"))
        .child(div().w(px(88.)).child("Group"))
        .child(div().w(px(72.)).child("Delay"))
}

fn proxy_row(index: usize, row: &cvau_host::ProxyRow, p: Palette) -> impl IntoElement {
    let delay = row
        .delay_ms
        .map(|d| format!("{d} ms"))
        .unwrap_or_else(|| "—".into());
    let delay_color = match row.delay_ms {
        Some(d) if d < 80 => p.upload,
        Some(d) if d < 200 => p.ink_2,
        Some(_) => p.warning,
        None => p.ink_3,
    };
    div()
        .id(SharedString::from(format!("proxy-{}", row.name)))
        .flex()
        .h(px(28.))
        .px_3()
        .items_center()
        .text_sm()
        .border_b_1()
        .border_color(p.stroke)
        .when(row.selected, |el| el.bg(p.hover))
        .child(
            div()
                .w(px(48.))
                .text_color(p.ink_3)
                .child(format!("{index}")),
        )
        .child(div().flex_1().child(row.name.clone()))
        .child(
            div()
                .w(px(88.))
                .text_color(p.ink_2)
                .child(row.group.clone()),
        )
        .child(div().w(px(72.)).text_color(delay_color).child(delay))
}

fn placeholder_page(title: &str, blurb: &str, p: Palette) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .text_lg()
                .font_weight(gpui::FontWeight::MEDIUM)
                .child(title.to_string()),
        )
        .child(div().text_sm().text_color(p.ink_2).child(blurb.to_string()))
}

/// 启动 GPUI 窗口（M1 主路径）。
pub fn run_gpui_app(host: Host) {
    Application::new().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, gpui::size(px(1100.), px(720.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("Clash Verge × Argus UI".into()),
                    appears_transparent: false,
                    traffic_light_position: None,
                }),
                ..Default::default()
            },
            move |_window, cx| {
                let desktop = cx.new(|_cx| Desktop::new(host.clone()));
                spawn_traffic_ticker(desktop.clone(), cx);
                desktop
            },
        )
        .expect("open window");
    });
}

fn spawn_traffic_ticker(desktop: Entity<Desktop>, cx: &mut App) {
    cx.spawn(async move |cx| loop {
        Timer::after(STUB_TICK).await;
        let ok = desktop
            .update(cx, |desktop, cx| {
                desktop.apply_host_tick();
                cx.notify();
            })
            .is_ok();
        if !ok {
            break;
        }
    })
    .detach();
}

/// 无窗冒烟：推进若干 tick 并打印区域账本（CI / `--headless`）。
pub fn run_headless_smoke(host: &Host, ticks: u32) -> String {
    let mut desktop = Desktop::new(host.clone());
    for _ in 0..ticks {
        std::thread::sleep(Duration::from_millis(5));
        desktop.apply_host_tick();
    }
    for &page in Page::M1_PAGES {
        desktop.navigate(page);
    }
    format!(
        "headless ok page={} vitals={} nav={} table={} up_rate={}",
        desktop.page.label(),
        desktop.regions.count(RegionKind::Vitals),
        desktop.regions.count(RegionKind::Navigation),
        desktop.regions.count(RegionKind::TableBody),
        desktop.snapshot.up_rate,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headless_smoke_separates_nav_from_traffic() {
        let host = Host::new();
        let mut d = Desktop::new(host);
        d.apply_host_tick();
        let nav_before = d.regions.count(RegionKind::Navigation);
        d.apply_host_tick();
        assert_eq!(d.regions.count(RegionKind::Navigation), nav_before);
        assert!(d.regions.count(RegionKind::Vitals) >= 2);
        d.navigate(Page::Settings);
        assert!(d.regions.count(RegionKind::Navigation) > nav_before);
    }
}
