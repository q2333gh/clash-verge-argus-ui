//! GPUI UI：Desktop / nav / theme(D5) / regions / 虚拟表 / charts / Settings / Profiles / tray。
//! 真源参考 Argus `src-gpui/`（不整仓 vendoring）；侧栏与概况带读同一 `UiSnapshot`。

#![cfg_attr(not(windows), allow(dead_code))]

pub mod assets;
pub mod charts;
pub mod i18n;
pub mod motion;
pub mod nav;
mod profiles_page;
mod region_panes;
pub mod regions;
mod settings_page;
pub mod tables;
pub mod theme;
pub mod tray;

use std::time::{Duration, Instant};

use assets::Assets;
use charts::{SparklineCache, CHART_H, CHART_W};
use cvau_host::{
    open_settings_in_editor, should_show_first_run, DataSourceKind, Host, ProfileRow, ProxyMode,
    TickOutcome, UiPageHint, UiSnapshot, CONNECTIONS_CAP, UI_TICK,
};
use gpui::{
    canvas, div, img, prelude::*, px, relative, svg, AnyView, App, Application, Bounds, Context,
    InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString, Styled, Timer,
    Window, WindowBounds, WindowHandle, WindowOptions,
};
use i18n::{t, Locale, LocalePref};
use nav::Page;
use region_panes::{
    nav_cache_style, toolbar_cache_style, vitals_cache_style, NavSync, RegionPanes, ToolbarSync,
    VitalsSync,
};
use regions::{DirtyRegions, RegionKind, RegionLedger};
use tables::{RowWindow, VirtualTableState};
use theme::{
    control, control_edge, dimension, font_mono, font_sans, font_size, line_height_factor,
    nav_rail_width, radius, Palette, ThemeMode,
};
use tray::{hwnd_from_window, TrayAction, TrayState};

/// UI 根状态（对应 Argus `Desktop`）。
pub struct Desktop {
    pub page: Page,
    pub theme: ThemeMode,
    pub locale_pref: LocalePref,
    pub snapshot: UiSnapshot,
    pub host: Host,
    pub regions: RegionLedger,
    pub proxy_table: VirtualTableState,
    pub connection_table: VirtualTableState,
    pub log_table: VirtualTableState,
    pub rule_table: VirtualTableState,
    /// 迷你曲线缓存：仅采样序号变化时重建。
    pub sparkline: SparklineCache,
    /// 最近一次失效摘要（状态栏演示用）。
    pub status: SharedString,
    /// 操作失败时状态条用警告色。
    pub status_error: bool,
    /// Windows 托盘（tray-icon；限制见 agentdocs）。
    pub tray: TrayState,
    /// 本地 Profiles 列表（非 Mihomo API）。
    pub profiles: Vec<ProfileRow>,
    /// 首次引导欢迎层（portable / 本机安装助手）。
    pub show_first_run: bool,
    /// 上一拍测速是否在跑（用于检测完成边沿）。
    delay_was_running: bool,
    /// Toolbar / Nav / Vitals 缓存子 Entity（`AnyView::cached`）；headless 为 None。
    region_panes: Option<RegionPanes>,
}

impl Desktop {
    pub fn new(host: Host) -> Self {
        let snapshot = host.snapshot();
        let cfg = host.config();
        let theme = ThemeMode::parse(&cfg.theme).unwrap_or(ThemeMode::Light);
        let locale_pref = LocalePref::parse(&cfg.locale).unwrap_or_default();
        let mut sparkline = SparklineCache::default();
        sparkline.sync_palette(Palette::for_mode(theme));
        sparkline.sync_ex(&snapshot.rate_history, true);
        let profiles = cvau_host::list_profiles().unwrap_or_default();
        let show_first_run = should_show_first_run();
        host.set_ui_page(UiPageHint::Home);
        Self {
            page: Page::Home,
            theme,
            locale_pref,
            snapshot,
            host,
            regions: RegionLedger::new(),
            proxy_table: VirtualTableState::default(),
            connection_table: VirtualTableState::default(),
            log_table: VirtualTableState::default(),
            rule_table: VirtualTableState::default(),
            sparkline,
            status: if show_first_run {
                "首次引导".into()
            } else {
                "ready".into()
            },
            status_error: false,
            tray: TrayState::new(),
            profiles,
            show_first_run,
            delay_was_running: false,
            region_panes: None,
        }
    }

    /// GPUI 窗口挂载后创建可缓存区域子树（须在 `cx.new` 内调用）。
    pub fn attach_region_panes(&mut self, cx: &mut Context<Self>) {
        if self.region_panes.is_some() {
            return;
        }
        let weak = cx.weak_entity();
        self.region_panes = Some(RegionPanes::mount(weak, cx));
        self.sync_region_panes(cx);
        // 首帧：三壳全脏，避免空缓存。
        self.regions.invalidate_many(
            &[
                RegionKind::Toolbar,
                RegionKind::Navigation,
                RegionKind::Vitals,
            ],
            "attach_panes",
        );
    }

    fn sync_region_panes(&mut self, cx: &mut Context<Self>) {
        let Some(panes) = self.region_panes.as_ref() else {
            return;
        };
        let p = self.palette();
        let debug = self.snapshot.debug_overlay;
        let non_live = self.snapshot.active_source.needs_non_live_banner();
        let live_label = self.snapshot.active_source.live_label();
        let src_label: SharedString = if debug {
            format!("{live_label} · click to cycle").into()
        } else {
            live_label.to_string().into()
        };
        let up: SharedString = Self::format_rate(self.snapshot.up_rate).into();
        let down: SharedString = Self::format_rate(self.snapshot.down_rate).into();
        let locale = self.locale();
        let page = self.page;
        let theme = self.theme;
        let mode = self.snapshot.proxy_mode;
        let tray_min = self.tray.minimized;
        let traffic_up = self.snapshot.traffic_up;
        let traffic_down = self.snapshot.traffic_down;
        let vitals_n = self.regions.count(RegionKind::Vitals);
        let table_n = self.regions.count(RegionKind::TableBody);
        let nav_n = self.regions.count(RegionKind::Navigation);
        let src: SharedString = self.snapshot.active_source.as_str().into();
        let rate_src: SharedString = self.snapshot.rate_source.as_str().into();

        panes.toolbar.update(cx, |pane, _| {
            pane.sync(ToolbarSync {
                p,
                debug,
                non_live,
                src_label,
                current_mode: mode,
                tray_minimized: tray_min,
                theme,
            });
        });
        panes.nav.update(cx, |pane, _| {
            pane.sync(NavSync {
                p,
                current: page,
                debug,
                locale,
                up: up.clone(),
                down: down.clone(),
            });
        });
        panes.vitals.update(cx, |pane, _| {
            pane.sync(VitalsSync {
                p,
                up,
                down,
                traffic_up,
                traffic_down,
                debug,
                vitals_n,
                table_n,
                nav_n,
                src,
                rate_src,
            });
        });
    }

    /// 同步缓存壳 → `take_dirty` → 只 notify 脏子 Entity + Desktop 根。
    pub fn notify_paint(&mut self, cx: &mut Context<Self>) {
        self.sync_region_panes(cx);
        let dirty = self.regions.take_dirty();
        self.notify_dirty_panes(dirty, cx);
        cx.notify();
    }

    fn notify_dirty_panes(&self, dirty: DirtyRegions, cx: &mut Context<Self>) {
        let Some(panes) = self.region_panes.as_ref() else {
            return;
        };
        if dirty.toolbar {
            panes.toolbar.update(cx, |_, cx| cx.notify());
        }
        if dirty.navigation {
            panes.nav.update(cx, |_, cx| cx.notify());
        }
        if dirty.vitals {
            panes.vitals.update(cx, |_, cx| cx.notify());
        }
    }

    pub(crate) fn locale(&self) -> Locale {
        self.locale_pref.resolve()
    }

    fn apply_action_notice(&mut self) {
        if let Some(n) = self.snapshot.last_action.clone() {
            self.status = n.message.into();
            self.status_error = !n.ok;
        }
    }

    pub fn set_proxy_mode(&mut self, mode: ProxyMode) {
        let _ = self.host.set_proxy_mode(mode);
        self.snapshot = self.host.snapshot();
        self.apply_action_notice();
        self.regions.invalidate(RegionKind::Toolbar, "mode");
        self.regions.invalidate(RegionKind::Page, "mode");
    }

    pub fn select_proxy_row(&mut self, group: &str, name: &str) {
        let _ = self.host.select_proxy(group, name);
        self.snapshot = self.host.snapshot();
        self.apply_action_notice();
        self.regions.invalidate(RegionKind::TableBody, "select");
        self.regions.invalidate(RegionKind::Page, "select");
    }

    /// 启动测速（后台；进行中态见 `delay_progress`）。
    pub fn test_proxies_delay(&mut self) {
        match self.host.start_proxies_delay_test() {
            Ok(()) => {
                self.snapshot = self.host.snapshot();
                let p = self.host.delay_test_progress();
                self.status = if p.running {
                    p.label().into()
                } else {
                    p.message.into()
                };
                self.status_error = false;
            }
            Err(msg) => {
                self.snapshot = self.host.snapshot();
                self.status = msg.into();
                self.status_error = true;
            }
        }
        self.regions.invalidate(RegionKind::TableBody, "delay");
        self.regions.invalidate(RegionKind::Page, "delay");
    }

    /// 取消进行中的测速（组间 / 叶 chunk 间生效）。
    pub fn cancel_proxies_delay(&mut self) {
        self.host.cancel_proxies_delay_test();
        let p = self.host.delay_test_progress();
        self.status = if p.cancel_requested {
            "取消测速…".into()
        } else {
            p.label().into()
        };
        self.status_error = false;
        self.regions.invalidate(RegionKind::Page, "delay-cancel");
    }

    /// 关闭首次引导并落盘。
    pub fn dismiss_first_run(&mut self) {
        match cvau_host::mark_first_run_completed() {
            Ok(path) => {
                self.show_first_run = false;
                self.status_error = false;
                self.status = format!("首次引导完成 · {}", path.display()).into();
            }
            Err(e) => {
                self.status_error = true;
                self.status = format!("无法保存首次引导状态: {e}").into();
            }
        }
        self.regions.invalidate(RegionKind::Page, "first-run");
    }

    /// 复制 exe 到 LOCALAPPDATA\\bin 并创建桌面/开始菜单快捷方式。
    pub fn install_local_shortcuts(&mut self) {
        match cvau_host::install_local_bundle() {
            Ok(msg) => {
                self.status = msg.into();
                self.status_error = false;
            }
            Err(e) => {
                self.status = format!("本机安装失败: {e}").into();
                self.status_error = true;
            }
        }
        self.regions.invalidate(RegionKind::Page, "install-local");
    }

    pub fn create_desktop_shortcut_only(&mut self) {
        match cvau_host::create_desktop_shortcut() {
            Ok(p) => {
                self.status = format!("已创建桌面快捷方式 · {}", p.display()).into();
                self.status_error = false;
            }
            Err(e) => {
                self.status = format!("桌面快捷方式失败: {e}").into();
                self.status_error = true;
            }
        }
    }

    pub fn reopen_first_run(&mut self) {
        self.show_first_run = true;
        self.status = "首次引导".into();
        self.status_error = false;
        self.regions
            .invalidate(RegionKind::Page, "first-run-reopen");
    }

    fn render_first_run_overlay(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let cfg_dir = cvau_host::config_dir().display().to_string();
        let bin_dir = cvau_host::install_bin_dir().display().to_string();
        div()
            .id("first-run-overlay")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(p.window_bg)
            .child(
                div()
                    .w(px(440.))
                    .max_w(relative(0.92))
                    .p_5()
                    .rounded(px(radius::CARD))
                    .border_1()
                    .border_color(p.stroke)
                    .bg(p.layer_strong)
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(p.ink)
                            .child("Clash Verge × Argus UI"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(p.ink_2)
                            .child("欢迎。这是便携版首次引导：可选用本机安装（复制到 LOCALAPPDATA 并创建快捷方式），或直接继续使用。"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.ink_3)
                            .child(format!("配置目录 · {cfg_dir}")),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.ink_3)
                            .child(format!("本机 bin · {bin_dir}")),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.ink_3)
                            .child("联 Mihomo：Settings 填写 URL/secret，或启动参数 --mihomo-url"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(toolbar_btn(
                                "btn-first-install",
                                "本机安装 + 快捷方式",
                                p,
                                cx,
                                |this, _cx| {
                                    this.install_local_shortcuts();
                                },
                            ))
                            .child(toolbar_btn(
                                "btn-first-desktop",
                                "仅桌面快捷方式",
                                p,
                                cx,
                                |this, _cx| {
                                    this.create_desktop_shortcut_only();
                                },
                            ))
                            .child(toolbar_btn(
                                "btn-first-continue",
                                "继续",
                                p,
                                cx,
                                |this, _cx| {
                                    this.dismiss_first_run();
                                },
                            )),
                    ),
            )
    }

    /// 刷新单个 Mihomo 代理集合（`PUT /providers/proxies/{name}`）。
    pub fn refresh_proxy_provider(&mut self, name: &str) {
        match self.host.refresh_proxy_provider(name) {
            Ok(msg) => {
                self.snapshot = self.host.snapshot();
                self.status = msg.into();
                self.status_error = false;
            }
            Err(e) => {
                self.snapshot = self.host.snapshot();
                self.status = e.into();
                self.status_error = true;
            }
        }
        self.regions
            .invalidate(RegionKind::Page, "provider-refresh");
        self.regions
            .invalidate(RegionKind::TableBody, "provider-refresh");
    }

    fn poll_delay_progress(&mut self) {
        let p = self.host.delay_test_progress();
        if p.running {
            self.delay_was_running = true;
            self.status = p.label().into();
            self.status_error = false;
            self.regions.invalidate(RegionKind::Page, "delay-progress");
            return;
        }
        if self.delay_was_running {
            self.delay_was_running = false;
            self.snapshot = self.host.snapshot();
            self.status = if p.message.is_empty() {
                "测速完成".into()
            } else {
                p.message.into()
            };
            self.status_error = self
                .snapshot
                .last_action
                .as_ref()
                .map(|a| !a.ok)
                .unwrap_or(false);
            self.regions.invalidate(RegionKind::TableBody, "delay");
            self.regions.invalidate(RegionKind::Page, "delay");
        }
    }

    /// Settings：开关 Windows 系统代理；失败钉状态条错误色。
    pub fn toggle_system_proxy(&mut self, persist: bool) {
        let next = !self.host.system_proxy_enabled();
        match self.host.set_system_proxy(next) {
            Ok(msg) => {
                self.snapshot = self.host.snapshot();
                self.status = msg.into();
                self.status_error = false;
                if persist {
                    let _ = self.host.persist_settings();
                }
            }
            Err(e) => {
                self.snapshot = self.host.snapshot();
                self.status = format!("系统代理失败: {e}").into();
                self.status_error = true;
            }
        }
        self.regions.invalidate(RegionKind::Page, "sysproxy");
        self.regions.invalidate(RegionKind::Toolbar, "sysproxy");
    }

    /// Settings / Home：开关 TUN；失败钉状态条错误色、不翻开关（可恢复）。stub 为本地模拟。
    pub fn toggle_tun(&mut self, _persist: bool) {
        let next = !self.host.tun_enabled();
        match self.host.set_tun_enable(next) {
            Ok(msg) => {
                self.snapshot = self.host.snapshot();
                self.status = msg.into();
                self.status_error = false;
            }
            Err(e) => {
                self.snapshot = self.host.snapshot();
                self.status = e.into();
                self.status_error = true;
            }
        }
        self.regions.invalidate(RegionKind::Page, "tun");
        self.regions.invalidate(RegionKind::Toolbar, "tun");
        self.regions.invalidate(RegionKind::Vitals, "tun");
    }

    /// Settings：UAC 以管理员重启；成功后退出本进程让提升实例接管。
    pub fn request_tun_admin(&mut self, cx: &mut Context<Self>) {
        match self.host.request_admin_restart() {
            Ok(true) => {
                self.snapshot = self.host.snapshot();
                self.status = "已请求管理员重启 · 即将退出本窗口".into();
                self.status_error = false;
                self.regions.invalidate(RegionKind::Page, "tun-admin");
                cx.quit();
            }
            Ok(false) => {
                self.snapshot = self.host.snapshot();
                self.status = "已取消 UAC · 未改系统".into();
                self.status_error = false;
                self.regions.invalidate(RegionKind::Page, "tun-admin");
            }
            Err(e) => {
                self.snapshot = self.host.snapshot();
                self.status = e.into();
                self.status_error = true;
                self.regions.invalidate(RegionKind::Page, "tun-admin");
            }
        }
    }

    /// Settings：打开 wintun 官方说明页。
    pub fn open_wintun_help(&mut self) {
        match self.host.open_wintun_help() {
            Ok(()) => {
                self.snapshot = self.host.snapshot();
                self.status = "已打开 wintun 说明页".into();
                self.status_error = false;
            }
            Err(e) => {
                self.snapshot = self.host.snapshot();
                self.status = e.into();
                self.status_error = true;
            }
        }
        self.regions.invalidate(RegionKind::Page, "tun-wintun");
    }

    /// 处理托盘/工具栏动作：更新状态、Win32 显隐、Exit → `cx.quit()`。
    pub fn tray_action(&mut self, action: TrayAction, window: &mut Window, cx: &mut Context<Self>) {
        let msg = self.tray.apply_logic(action);
        match action {
            TrayAction::MinimizeToTray => {
                if self.tray.hwnd().is_none() {
                    if let Some(hwnd) = hwnd_from_window(window) {
                        self.tray.set_hwnd(hwnd);
                    }
                }
                self.tray.apply_window_visibility(false);
            }
            TrayAction::Show => {
                if self.tray.hwnd().is_none() {
                    if let Some(hwnd) = hwnd_from_window(window) {
                        self.tray.set_hwnd(hwnd);
                    }
                }
                self.tray.apply_window_visibility(true);
                window.activate_window();
            }
            TrayAction::Exit => {
                self.status = msg.clone().into();
                self.status_error = false;
                self.regions.invalidate(RegionKind::Toolbar, "tray");
                cx.quit();
                return;
            }
        }
        self.status = msg.into();
        self.status_error = false;
        self.regions.invalidate(RegionKind::Toolbar, "tray");
    }

    /// 泵送系统托盘菜单/点击 → 动作。
    pub fn poll_tray_events(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let actions = self.tray.drain_actions();
        for action in actions {
            self.tray_action(action, window, cx);
            if self.tray.exit_requested {
                break;
            }
        }
    }

    pub fn navigate(&mut self, page: Page) {
        if self.page == page {
            return;
        }
        self.page = page;
        self.host.set_ui_page(UiPageHint::from(page));
        self.regions.apply_navigate();
        self.status = format!(
            "navigate → {} | vitals={} nav={} page={} table={}",
            page.id(),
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
        // 采样 → 更新 sparkline 目标；位图由 monotone cubic + 帧间 ease 重建。
        let _ = self.sparkline.sync(&self.snapshot.rate_history);
        self.poll_delay_progress();
        self.regions.apply_tick(&outcome);
        // 失败 toast 钉在状态条，直到下一次用户操作覆盖。
        if let Some(n) = &self.snapshot.last_action {
            if !n.ok {
                self.status = n.message.clone().into();
                self.status_error = true;
                return outcome;
            }
        }
        // 非 live / 截断 / API err：钉状态条（失败 toast 优先，见上）。
        if let Some(hint) = self.snapshot.fetch_err_hint() {
            self.status_error = true;
            self.status = format!(
                "{} · {} · {}",
                self.snapshot.active_source.live_label(),
                self.snapshot.source_detail,
                hint
            )
            .into();
            return outcome;
        }
        self.status_error = self.snapshot.active_source.needs_non_live_banner();
        let mut status = format!(
            "tick #{} · {} · mode={} | ↑{} ↓{} B/s · {} conns · {} logs · {} rules",
            self.snapshot.tick,
            self.snapshot.active_source.live_label(),
            self.snapshot.proxy_mode.as_str(),
            self.snapshot.up_rate,
            self.snapshot.down_rate,
            self.snapshot.connections.len(),
            self.snapshot.logs.len(),
            self.snapshot.rules.len(),
        );
        if self.snapshot.connections_capped {
            status.push_str(&format!(
                " · conns capped {}/{}",
                CONNECTIONS_CAP, self.snapshot.connections_total
            ));
        }
        if self.snapshot.delay_leaf_capped {
            status.push_str(&format!(
                " · delay leaf {}/{}",
                self.snapshot.delay_leaf_tested, self.snapshot.delay_leaf_total
            ));
        }
        if self.snapshot.debug_overlay {
            status.push_str(&format!(
                " | vitals={} table={} nav={}",
                self.regions.count(RegionKind::Vitals),
                self.regions.count(RegionKind::TableBody),
                self.regions.count(RegionKind::Navigation),
            ));
        }
        self.status = status.into();
        outcome
    }

    pub fn cycle_data_source(&mut self) {
        let next = match self.snapshot.configured_source {
            DataSourceKind::Auto => DataSourceKind::Mihomo,
            DataSourceKind::Mihomo => DataSourceKind::Stub,
            DataSourceKind::Stub => DataSourceKind::Auto,
        };
        self.host.set_source_kind(next);
        self.snapshot = self.host.snapshot();
        self.regions
            .invalidate(RegionKind::Toolbar, "source_switch");
        self.regions.invalidate(RegionKind::Vitals, "source_switch");
        self.regions.invalidate(RegionKind::Page, "source_switch");
        self.status = format!(
            "data-source → {} · {}",
            next.as_str(),
            self.snapshot.source_detail
        )
        .into();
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
        let show_first_run = self.show_first_run;

        // Toolbar / Nav / Vitals：`AnyView::cached` — 未 dirty 的子 Entity 跳过 render/layout。
        // Page / Status / banner：仍挂在根上全量重建（见 region_panes / internal 天花板）。
        let toolbar = if let Some(panes) = self.region_panes.as_ref() {
            AnyView::from(panes.toolbar.clone())
                .cached(toolbar_cache_style())
                .into_any_element()
        } else {
            self.render_toolbar(p, cx).into_any_element()
        };
        let nav = if let Some(panes) = self.region_panes.as_ref() {
            AnyView::from(panes.nav.clone())
                .cached(nav_cache_style())
                .into_any_element()
        } else {
            self.render_nav(p, cx).into_any_element()
        };
        let vitals = if let Some(panes) = self.region_panes.as_ref() {
            AnyView::from(panes.vitals.clone())
                .cached(vitals_cache_style())
                .into_any_element()
        } else {
            self.render_vitals(p).into_any_element()
        };

        div()
            .id("cvau-root")
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(p.window_bg)
            .text_color(p.ink)
            .font_family(font_sans())
            .text_size(px(font_size()))
            .line_height(relative(line_height_factor()))
            .child(toolbar)
            .when(
                self.snapshot.active_source.needs_non_live_banner()
                    || self.snapshot.fetch_err_hint().is_some(),
                |el| el.child(self.render_data_signal_banner(p)),
            )
            .child(
                div().flex().flex_1().min_h_0().child(nav).child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .child(vitals)
                        .child(self.render_page(p, page, cx)),
                ),
            )
            .child(self.render_status(p))
            .when(show_first_run, |el| {
                el.child(self.render_first_run_overlay(p, cx))
            })
    }
}

impl Desktop {
    fn render_toolbar(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let debug = self.snapshot.debug_overlay;
        let non_live = self.snapshot.active_source.needs_non_live_banner();
        let live_label = self.snapshot.active_source.live_label();
        let src_label = if debug {
            format!("{live_label} · click to cycle")
        } else {
            live_label.to_string()
        };
        let current_mode = self.snapshot.proxy_mode;
        div()
            .id("region-toolbar")
            .h(dimension("toolbarHeight"))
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
                    // 非 live（stub / Auto→fallback）始终显示；debug 时可点击切换数据源。
                    .when(non_live || debug, |el| {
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
                                .when(debug, |el| {
                                    el.on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.cycle_data_source();
                                            cx.notify();
                                        }),
                                    )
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
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.set_proxy_mode(mode);
                                            cx.notify();
                                        }),
                                    )
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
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
                            .child(if self.tray.minimized {
                                "托盘·显示"
                            } else {
                                "托盘·最小化"
                            })
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, window, cx| {
                                    if this.tray.minimized {
                                        this.tray_action(TrayAction::Show, window, cx);
                                    } else {
                                        this.tray_action(TrayAction::MinimizeToTray, window, cx);
                                    }
                                    cx.notify();
                                }),
                            ),
                    )
                    .child(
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
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, window, cx| {
                                    this.tray_action(TrayAction::Exit, window, cx);
                                    cx.notify();
                                }),
                            ),
                    )
                    .child(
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
                                format!("theme={:?} · click · D5", self.theme)
                            } else {
                                format!("{:?}", self.theme)
                            })
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.cycle_theme(true);
                                    cx.notify();
                                }),
                            ),
                    ),
            )
    }

    fn render_nav(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.page;
        let debug = self.snapshot.debug_overlay;
        let locale = self.locale();
        // 侧栏迷你速率：与概况带同一 snapshot 字段（消灭重复订阅）。
        let up = Self::format_rate(self.snapshot.up_rate);
        let down = Self::format_rate(self.snapshot.down_rate);
        div()
            .id("region-navigation")
            .w(nav_rail_width())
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
                let label = page.label(locale);
                let id = page.id();
                let icon = page.icon_path();
                let icon_color = if active { p.accent } else { p.ink_3 };
                // Argus 侧栏：选中 = accent 指示条 + selected(15%) + 嵌入 SVG。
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
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.navigate(page);
                            cx.notify();
                        }),
                    )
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

    /// Auto→fallback / forced stub / API err：顶栏下方一条非 live 信号，避免 stub 列表像真数据。
    fn render_data_signal_banner(&self, p: Palette) -> impl IntoElement {
        let non_live = self.snapshot.active_source.needs_non_live_banner();
        let fetch = self.snapshot.fetch_err_hint();
        let text = if let Some(err) = fetch {
            if non_live {
                format!(
                    "{} · {} · {err}",
                    self.snapshot.active_source.live_label(),
                    self.snapshot.source_detail
                )
            } else {
                format!("API · {err}")
            }
        } else if self.snapshot.active_source == cvau_host::ActiveSource::FallbackStub {
            format!(
                "OFFLINE · fallback stub（非 live Mihomo）· {}",
                self.snapshot.source_detail
            )
        } else {
            format!(
                "STUB · demo data（非 live）· {}",
                self.snapshot.source_detail
            )
        };
        div()
            .id("data-signal-banner")
            .w_full()
            .px_3()
            .py_1()
            .flex()
            .items_center()
            .bg(p.layer_strong)
            .border_b_1()
            .border_color(p.warning)
            .text_xs()
            .text_color(p.warning)
            .child(text)
    }

    /// D4c：默认概况带（上行/下行速率）——与侧栏读同一 snapshot。
    fn render_vitals(&self, p: Palette) -> impl IntoElement {
        let up = Self::format_rate(self.snapshot.up_rate);
        let down = Self::format_rate(self.snapshot.down_rate);
        let debug = self.snapshot.debug_overlay;
        div()
            .id("region-vitals")
            .h(dimension("vitalsHeight"))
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
                        cvau_host::format_bytes(self.snapshot.traffic_up),
                        cvau_host::format_bytes(self.snapshot.traffic_down)
                    ))),
            )
            .when(debug, |el| {
                el.child(div().flex_1().text_xs().text_color(p.ink_3).child(format!(
                    "regions: vitals×{} table×{} nav×{} · src={} · rate={}",
                    self.regions.count(RegionKind::Vitals),
                    self.regions.count(RegionKind::TableBody),
                    self.regions.count(RegionKind::Navigation),
                    self.snapshot.active_source.as_str(),
                    self.snapshot.rate_source.as_str(),
                )))
            })
    }

    fn render_page(&self, p: Palette, page: Page, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("region-page")
            .flex_1()
            .min_h_0()
            .p_4()
            .child(match page {
                Page::Home => self.render_home(p, cx).into_any_element(),
                Page::Proxies => self.render_proxies(p, cx).into_any_element(),
                Page::Profiles => self.render_profiles(p, cx).into_any_element(),
                Page::Connections => self.render_connections(p, cx).into_any_element(),
                Page::Rules => self.render_rules(p, cx).into_any_element(),
                Page::Logs => self.render_logs(p, cx).into_any_element(),
                Page::Settings => self.render_settings(p, cx).into_any_element(),
            })
    }

    fn render_home(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let up = Self::format_rate(self.snapshot.up_rate);
        let down = Self::format_rate(self.snapshot.down_rate);
        let show_cards = self.snapshot.home_show_cards;
        let debug = self.snapshot.debug_overlay;

        div()
            .flex()
            .flex_col()
            .gap_3()
            .size_full()
            .child(
                div()
                    .text_lg()
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .child(if debug {
                        "Home · 混合概况（D4c）"
                    } else {
                        "Home"
                    }),
            )
            // Argus 式概况数字带（与顶栏 vitals 同源字段，放大主工作区入口）
            .child(
                div()
                    .id("home-overview-strip")
                    .flex()
                    .items_center()
                    .gap_4()
                    .p_3()
                    .rounded(px(radius::CARD))
                    .border_1()
                    .border_color(p.stroke)
                    .bg(p.layer_strong)
                    .child(home_stat("↑ Upload", &up, p.upload, p))
                    .child(home_stat("↓ Download", &down, p.download, p))
                    .child(home_stat(
                        "Connections",
                        &format!("{}", self.snapshot.connections.len()),
                        p.accent,
                        p,
                    ))
                    .child(home_stat(
                        "Proxies",
                        &format!("{}", self.snapshot.proxies.len()),
                        p.ink_2,
                        p,
                    ))
                    .child(home_stat(
                        "Mode",
                        self.snapshot.proxy_mode.as_str(),
                        p.accent,
                        p,
                    ))
                    .child(home_stat(
                        "TUN",
                        if self.snapshot.tun_enable {
                            "ON"
                        } else {
                            "OFF"
                        },
                        if self.snapshot.tun_enable {
                            p.accent
                        } else {
                            p.ink_2
                        },
                        p,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .justify_center()
                            .flex_1()
                            .when(debug, |el| {
                                el.child(div().text_xs().text_color(p.ink_3).child(format!(
                                    "rate={} · {} · mode={} · tun={}",
                                    self.snapshot.rate_source.as_str(),
                                    self.snapshot.active_source.as_str(),
                                    self.snapshot.proxy_mode.as_api(),
                                    if self.snapshot.tun_enable {
                                        "on"
                                    } else {
                                        "off"
                                    }
                                )))
                            })
                            .child(div().text_xs().text_color(p.ink_3).child(format!(
                                "Σ ↑{} ↓{}",
                                cvau_host::format_bytes(self.snapshot.traffic_up),
                                cvau_host::format_bytes(self.snapshot.traffic_down)
                            ))),
                    ),
            )
            // 可选简单卡片区（Settings 开关）
            .when(show_cards, |el| {
                el.child(
                    div()
                        .id("home-cards")
                        .flex()
                        .gap_3()
                        .child(home_card(
                            "Traffic",
                            &format!("↑{up} · ↓{down}"),
                            "同源 UiSnapshot",
                            p,
                        ))
                        .child(home_card(
                            "Active",
                            self.snapshot.active_source.as_str(),
                            &self.snapshot.source_detail,
                            p,
                        ))
                        .child(home_card(
                            "Memory",
                            &cvau_host::format_bytes(self.snapshot.memory_bytes),
                            if debug {
                                "stub/后续 /memory"
                            } else {
                                "进程内存"
                            },
                            p,
                        ))
                        .child(home_card(
                            "TUN",
                            if self.snapshot.tun_enable {
                                "ON"
                            } else {
                                "OFF"
                            },
                            if debug {
                                if self.snapshot.stub {
                                    "stub 模拟 · Settings 可切换"
                                } else {
                                    "PATCH /configs tun.enable"
                                }
                            } else {
                                "Settings 可切换"
                            },
                            p,
                        )),
                )
            })
            // 迷你流量曲线（采样时钟 + 缓冲；无 WS 时用 stub/totals-delta 采样）
            .child(self.render_mini_traffic_chart(p))
            // 主工作区
            .child(
                div()
                    .id("home-workspace")
                    .flex_1()
                    .min_h(px(80.))
                    .p_3()
                    .rounded(px(radius::CARD))
                    .border_1()
                    .border_color(p.stroke)
                    .bg(p.layer)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(p.accent)
                            .child("快捷操作"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(p.ink_2)
                            .child("顶栏可切换 Global / Rule / Direct；下方可开关 TUN。"),
                    )
                    .when(debug, |el| {
                        el.child(div().text_xs().text_color(p.ink_3).child(format!(
                            "tick={} · mode={} · tun={} · cards={} · spark#{} · tray={} · {}",
                            self.snapshot.tick,
                            self.snapshot.proxy_mode.as_str(),
                            if self.snapshot.tun_enable {
                                "on"
                            } else {
                                "off"
                            },
                            if show_cards { "on" } else { "off" },
                            self.sparkline.last_seq,
                            self.tray.status_label(),
                            self.snapshot.source_detail
                        )))
                    })
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .items_center()
                            .child(
                                div()
                                    .id("btn-home-tun-toggle")
                                    .h(px(control::HEIGHT_SMALL))
                                    .px(px(control::PAD_X_SMALL))
                                    .rounded(px(radius::CONTROL))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .bg(p.control)
                                    .border_1()
                                    .border_color(p.stroke)
                                    .text_xs()
                                    .text_color(p.ink)
                                    .hover(|el| el.bg(p.accent).text_color(p.on_accent))
                                    .child(if self.snapshot.tun_enable {
                                        "关闭 TUN"
                                    } else {
                                        "启用 TUN"
                                    })
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.toggle_tun(true);
                                            cx.notify();
                                        }),
                                    ),
                            )
                            .child(div().text_xs().text_color(p.ink_3).child(if debug {
                                "与 Settings 同源 · stub 仅模拟 · 真核心见 TUN 提权按钮"
                            } else {
                                "详情见 Settings · TUN（管理员 / wintun）"
                            })),
                    ),
            )
    }

    /// Argus 取向迷你曲线：采样缓冲 + tiny-skia → `RenderImage`（无 PNG encode）。
    /// 使用 `SparklineCache::gpui_image` 复用 Arc；旧帧经 ticker `drop_image` 驱逐。
    fn render_mini_traffic_chart(&self, p: Palette) -> impl IntoElement {
        let debug = self.snapshot.debug_overlay;
        let chart_img = self.sparkline.gpui_image().map(|image| {
            img(image)
                .w(px(CHART_W as f32))
                .h(px(CHART_H as f32))
                .into_any_element()
        });

        div()
            .id("home-mini-traffic")
            .p_3()
            .rounded(px(radius::CARD))
            .border_1()
            .border_color(p.stroke)
            .bg(p.layer_strong)
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(p.accent)
                            .child("Traffic"),
                    )
                    .when(debug, |el| {
                        el.child(div().text_xs().text_color(p.ink_3).child(format!(
                            "seq={} · n={} · rate={} · monotone+ease{}",
                            self.sparkline.last_seq,
                            self.snapshot.rate_history.len(),
                            self.snapshot.rate_source.as_str(),
                            if self.sparkline.animating {
                                "·anim"
                            } else {
                                ""
                            }
                        )))
                    }),
            )
            .when_some(chart_img, |el, img_el| el.child(img_el))
            .child(
                div()
                    .flex()
                    .gap_4()
                    .font_family(font_mono())
                    .text_sm()
                    .child(
                        div()
                            .text_color(p.upload)
                            .child(format!("↑ {}", Self::format_rate(self.snapshot.up_rate))),
                    )
                    .child(
                        div()
                            .text_color(p.download)
                            .child(format!("↓ {}", Self::format_rate(self.snapshot.down_rate))),
                    ),
            )
    }

    fn render_providers_strip(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let providers = &self.snapshot.providers;
        if providers.is_empty() {
            return div()
                .text_xs()
                .text_color(p.ink_3)
                .child("Providers · 无集合（stub/核心未返回）")
                .into_any_element();
        }
        let n = providers.len();
        div()
            .flex()
            .flex_col()
            .gap_1()
            .border_1()
            .border_color(p.stroke)
            .rounded(px(radius::CARD))
            .bg(p.layer)
            .px_2()
            .py_1()
            .child(div().text_xs().text_color(p.ink_3).child(format!(
                "Providers · {n} · HTTP/File 可刷新 · Compatible 跳过"
            )))
            .children(providers.iter().take(6).map(|row| {
                let name = row.name.clone();
                let vehicle = row.vehicle_type.clone();
                let count = row.proxy_count;
                let traffic = row.traffic_label.clone().unwrap_or_default();
                let refreshable = row.refreshable;
                let meta = if traffic.is_empty() {
                    format!("{vehicle} · {count} 节点")
                } else {
                    format!("{vehicle} · {count} 节点 · {traffic}")
                };
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .min_w_0()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(p.ink)
                                    .child(name.clone()),
                            )
                            .child(div().text_xs().text_color(p.ink_3).child(meta)),
                    )
                    .child(if refreshable {
                        toolbar_btn(
                            format!("btn-provider-refresh-{name}"),
                            "刷新",
                            p,
                            cx,
                            move |this, _cx| {
                                this.refresh_proxy_provider(&name);
                            },
                        )
                        .into_any_element()
                    } else {
                        div()
                            .text_xs()
                            .text_color(p.ink_3)
                            .child("—")
                            .into_any_element()
                    })
            }))
            .into_any_element()
    }

    fn render_proxies(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let total = self.snapshot.proxies.len();
        let window = self.proxy_table.window(total);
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
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().text_xs().text_color(p.ink_3).child(format!(
                                "{}–{} / {} · mode={}",
                                window.first.saturating_add(1).min(total.max(1)),
                                window.end(),
                                total,
                                self.snapshot.proxy_mode.as_str()
                            )))
                            .when(self.snapshot.delay_leaf_capped, |el| {
                                el.child(
                                    control_shell(control::HEIGHT_SMALL, control::PAD_X_SMALL)
                                        .id("badge-delay-leaf-capped")
                                        .bg(p.warning)
                                        .text_color(p.on_accent)
                                        .child(format!(
                                            "叶截断 {}/{}",
                                            self.snapshot.delay_leaf_tested,
                                            self.snapshot.delay_leaf_total
                                        )),
                                )
                            })
                            .child({
                                let delay = self.host.delay_test_progress();
                                let running = delay.running;
                                let label = if running {
                                    if delay.cancel_requested {
                                        format!("取消中 {}/{}", delay.done, delay.total.max(1))
                                    } else {
                                        format!("取消 {}/{}", delay.done, delay.total.max(1))
                                    }
                                } else {
                                    "测速".into()
                                };
                                toolbar_btn("btn-proxy-delay", label, p, cx, move |this, _cx| {
                                    if this.host.delay_test_running() {
                                        this.cancel_proxies_delay();
                                    } else {
                                        this.test_proxies_delay();
                                    }
                                })
                            }),
                    ),
            )
            .when_some(self.snapshot.proxies_fetch_err.clone(), |el, err| {
                el.child(
                    div()
                        .text_xs()
                        .text_color(p.warning)
                        .child(format!("proxies keep-last · {err}")),
                )
            })
            .when_some(self.snapshot.mode_fetch_err.clone(), |el, err| {
                el.child(div().text_xs().text_color(p.warning).child(err))
            })
            .child({
                let delay = self.host.delay_test_progress();
                div()
                    .text_xs()
                    .text_color(if delay.running {
                        p.accent
                    } else if delay.leaf_capped || self.snapshot.delay_leaf_capped {
                        p.warning
                    } else {
                        p.ink_3
                    })
                    .child(if delay.running {
                        if delay.cancel_requested {
                            format!("{} · 点取消后组间停止", delay.label())
                        } else {
                            format!("{} · 再点可取消", delay.label())
                        }
                    } else if self.snapshot.delay_leaf_capped {
                        format!(
                            "上次测速叶节点已截断 {}/{} · 点击行选节点",
                            self.snapshot.delay_leaf_tested, self.snapshot.delay_leaf_total
                        )
                    } else if self.snapshot.debug_overlay {
                        "点击行选节点 · 测速后台并行（≤6）· GET /group|proxies/.../delay".into()
                    } else {
                        "点击行选择节点 · 工具栏测速，进行中可取消".into()
                    })
            })
            .child(self.render_providers_strip(p, cx))
            .child(proxy_header(p))
            .child(
                div()
                    .id("region-table-body-proxies")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .border_1()
                    .border_color(p.stroke)
                    .rounded(px(radius::CARD))
                    .bg(p.layer)
                    .on_scroll_wheel(cx.listener(|this, event: &gpui::ScrollWheelEvent, _, cx| {
                        let pixel_delta = event.delta.pixel_delta(px(this.proxy_table.row_height));
                        let dy: f32 = -f32::from(pixel_delta.y);
                        this.proxy_table.scroll_by(dy, this.snapshot.proxies.len());
                        this.regions.invalidate(RegionKind::TableBody, "scroll");
                        this.status_error = false;
                        this.status = if this.snapshot.debug_overlay {
                            format!(
                                "scroll proxies · nav={} vitals={}",
                                this.regions.count(RegionKind::Navigation),
                                this.regions.count(RegionKind::Vitals),
                            )
                            .into()
                        } else {
                            "已滚动代理列表".into()
                        };
                        this.notify_paint(cx);
                    }))
                    .child(virtual_table_measure(cx, VirtualTableKind::Proxies))
                    .child(if total == 0 {
                        let loc = self.locale();
                        empty_table_hint(
                            p,
                            t(loc, "empty.proxies.title"),
                            if self.snapshot.debug_overlay {
                                t(loc, "empty.proxies.hint_debug")
                            } else {
                                t(loc, "empty.proxies.hint")
                            },
                        )
                        .into_any_element()
                    } else {
                        let row_els = rows
                            .into_iter()
                            .enumerate()
                            .map(|(i, row)| {
                                let abs = window.first + i;
                                let group = row.group.clone();
                                let name = row.name.clone();
                                proxy_row(abs, &row, p)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.select_proxy_row(&group, &name);
                                            this.notify_paint(cx);
                                        }),
                                    )
                                    .into_any_element()
                            })
                            .collect();
                        virtual_table_column(&self.proxy_table, window, row_els).into_any_element()
                    }),
            )
    }

    fn render_connections(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let total = self.snapshot.connections.len();
        let window = self.connection_table.window(total);
        let rows: Vec<_> = self
            .snapshot
            .connections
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
                            .child("Connections"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.ink_3)
                                    .child(window_range_label(
                                        window.first,
                                        window.end(),
                                        total,
                                        self.snapshot
                                            .debug_overlay
                                            .then_some(self.snapshot.active_source.live_label()),
                                    )),
                            )
                            .when(self.snapshot.connections_capped, |el| {
                                el.child(
                                    control_shell(control::HEIGHT_SMALL, control::PAD_X_SMALL)
                                        .id("badge-conns-capped")
                                        .bg(p.warning)
                                        .text_color(p.on_accent)
                                        .child(format!(
                                            "截断 {CONNECTIONS_CAP}/{}",
                                            self.snapshot.connections_total
                                        )),
                                )
                            }),
                    ),
            )
            .child(connection_header(p))
            .child(
                div()
                    .id("region-table-body-connections")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .border_1()
                    .border_color(p.stroke)
                    .rounded(px(radius::CARD))
                    .bg(p.layer)
                    .on_scroll_wheel(cx.listener(|this, event: &gpui::ScrollWheelEvent, _, cx| {
                        let pixel_delta = event
                            .delta
                            .pixel_delta(px(this.connection_table.row_height));
                        let dy: f32 = -f32::from(pixel_delta.y);
                        this.connection_table
                            .scroll_by(dy, this.snapshot.connections.len());
                        this.regions.invalidate(RegionKind::TableBody, "scroll");
                        this.status = scroll_region_status(
                            "connections",
                            &this.regions,
                            " (scroll ≠ traffic)",
                        );
                        this.notify_paint(cx);
                    }))
                    .child(virtual_table_measure(cx, VirtualTableKind::Connections))
                    .child({
                        let row_els = rows
                            .into_iter()
                            .enumerate()
                            .map(|(i, row)| {
                                let abs = window.first + i;
                                connection_row(abs, &row, p).into_any_element()
                            })
                            .collect();
                        virtual_table_column(&self.connection_table, window, row_els)
                            .into_any_element()
                    }),
            )
    }

    fn render_logs(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let total = self.snapshot.logs.len();
        let window = self.log_table.window(total);
        let rows = self.snapshot.logs.window_vec(window.first, window.end());
        let logs_extra = self
            .snapshot
            .debug_overlay
            .then_some(if self.snapshot.stub {
                "stub · 按因刷新"
            } else {
                "mihomo /logs · 按因刷新"
            });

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
                            .child("Logs"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.ink_3)
                            .child(window_range_label(
                                window.first,
                                window.end(),
                                total,
                                logs_extra,
                            )),
                    ),
            )
            .child(log_header(p))
            .child(
                div()
                    .id("region-table-body-logs")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .border_1()
                    .border_color(p.stroke)
                    .rounded(px(radius::CARD))
                    .bg(p.layer)
                    .on_scroll_wheel(cx.listener(|this, event: &gpui::ScrollWheelEvent, _, cx| {
                        let pixel_delta = event.delta.pixel_delta(px(this.log_table.row_height));
                        let dy: f32 = -f32::from(pixel_delta.y);
                        this.log_table.scroll_by(dy, this.snapshot.logs.len());
                        this.regions.invalidate(RegionKind::TableBody, "scroll");
                        this.status = scroll_region_status("logs", &this.regions, "");
                        this.notify_paint(cx);
                    }))
                    .child(virtual_table_measure(cx, VirtualTableKind::Logs))
                    .child({
                        let row_els = rows
                            .into_iter()
                            .enumerate()
                            .map(|(i, row)| {
                                let abs = window.first + i;
                                log_row(abs, &row, p).into_any_element()
                            })
                            .collect();
                        virtual_table_column(&self.log_table, window, row_els).into_any_element()
                    }),
            )
    }

    fn render_rules(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let total = self.snapshot.rules.len();
        let window = self.rule_table.window(total);
        let rows: Vec<_> = self
            .snapshot
            .rules
            .get(window.first..window.end())
            .unwrap_or(&[])
            .to_vec();
        let rules_extra = self
            .snapshot
            .debug_overlay
            .then_some(if self.snapshot.stub {
                "stub"
            } else {
                "GET /rules"
            });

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
                    .child(div().text_lg().font_weight(gpui::FontWeight::MEDIUM).child(
                        if self.snapshot.debug_overlay {
                            "Rules · 只读"
                        } else {
                            "Rules"
                        },
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.ink_3)
                                    .child(window_range_label(
                                        window.first,
                                        window.end(),
                                        total,
                                        rules_extra,
                                    )),
                            )
                            .when_some(self.snapshot.rules_fetch_err.clone(), |el, err| {
                                el.child(
                                    div()
                                        .text_xs()
                                        .text_color(p.warning)
                                        .child(format!("keep-last · {err}")),
                                )
                            })
                            .child(
                                control_shell(control::HEIGHT_SMALL, control::PAD_X_SMALL)
                                    .id("btn-rules-external-edit")
                                    .cursor_pointer()
                                    .bg(p.hover)
                                    .border_1()
                                    .border_color(p.stroke)
                                    .text_color(p.ink)
                                    .child(if self.snapshot.debug_overlay {
                                        "外置编辑 D3b"
                                    } else {
                                        "外置编辑"
                                    })
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            match open_settings_in_editor() {
                                                Ok(path) => {
                                                    this.status = format!(
                                                        "已打开外置编辑器 · {}",
                                                        path.display()
                                                    )
                                                    .into();
                                                }
                                                Err(e) => {
                                                    this.status = format!("打开失败: {e}").into();
                                                }
                                            }
                                            this.regions
                                                .invalidate(RegionKind::Page, "external_edit");
                                            cx.notify();
                                        }),
                                    ),
                            ),
                    ),
            )
            .when(self.snapshot.debug_overlay, |el| {
                el.child(
                    div()
                        .text_xs()
                        .text_color(p.ink_3)
                        .child("列表只读 · 规则 YAML 编辑走 Settings/配置外置编辑器（D3b）"),
                )
            })
            .child(rule_header(p))
            .child(
                div()
                    .id("region-table-body-rules")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .border_1()
                    .border_color(p.stroke)
                    .rounded(px(radius::CARD))
                    .bg(p.layer)
                    .on_scroll_wheel(cx.listener(|this, event: &gpui::ScrollWheelEvent, _, cx| {
                        let pixel_delta = event.delta.pixel_delta(px(this.rule_table.row_height));
                        let dy: f32 = -f32::from(pixel_delta.y);
                        this.rule_table.scroll_by(dy, this.snapshot.rules.len());
                        this.regions.invalidate(RegionKind::TableBody, "scroll");
                        this.status = scroll_region_status("rules", &this.regions, "");
                        this.notify_paint(cx);
                    }))
                    .child(virtual_table_measure(cx, VirtualTableKind::Rules))
                    .child({
                        let row_els = rows
                            .into_iter()
                            .enumerate()
                            .map(|(i, row)| {
                                let abs = window.first + i;
                                rule_row(abs, &row, p).into_any_element()
                            })
                            .collect();
                        virtual_table_column(&self.rule_table, window, row_els).into_any_element()
                    }),
            )
    }

    fn render_status(&self, p: Palette) -> impl IntoElement {
        let color = if self.status_error {
            p.warning
        } else {
            p.ink_3
        };
        div()
            .id("status-bar")
            .h(px(28.))
            .px_3()
            .flex()
            .items_center()
            .border_t_1()
            .border_color(p.stroke)
            .bg(if self.status_error {
                p.layer_strong
            } else {
                p.layer
            })
            .text_xs()
            .text_color(color)
            .child(self.status.clone())
    }
}

fn rgba_transparent() -> gpui::Rgba {
    gpui::Rgba {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    }
}

fn vital_chip(label: &str, value: &str, color: gpui::Rgba, p: Palette) -> impl IntoElement {
    metric_block(label, value, color, p, false)
}

fn home_stat(label: &str, value: &str, color: gpui::Rgba, p: Palette) -> impl IntoElement {
    metric_block(label, value, color, p, true)
}

fn metric_block(
    label: &str,
    value: &str,
    color: gpui::Rgba,
    p: Palette,
    home: bool,
) -> impl IntoElement {
    let mut el = div().flex().flex_col();
    if home {
        el = el.gap_1().min_w(px(96.));
    }
    el.child(div().text_xs().text_color(p.ink_3).child(label.to_string()))
        .child(
            div()
                .when(home, |d| d.text_lg())
                .when(!home, |d| d.text_xl())
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(color)
                .child(value.to_string()),
        )
}

fn home_card(title: &str, value: &str, hint: &str, p: Palette) -> impl IntoElement {
    div()
        .flex_1()
        .p_3()
        .rounded(px(radius::CARD))
        .border_1()
        .border_color(p.stroke)
        .bg(p.layer_strong)
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_xs().text_color(p.ink_3).child(title.to_string()))
        .child(
            div()
                .text_sm()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(p.ink)
                .child(value.to_string()),
        )
        .child(div().text_xs().text_color(p.ink_3).child(hint.to_string()))
}

/// 哪张虚拟表：用于视口测高回调。
#[derive(Clone, Copy)]
enum VirtualTableKind {
    Proxies,
    Connections,
    Logs,
    Rules,
}

/// 绝对铺满的测高 canvas（无命中盒），把 flex 视口高度写回 `VirtualTableState`。
fn virtual_table_measure(cx: &mut Context<Desktop>, kind: VirtualTableKind) -> impl IntoElement {
    let weak = cx.weak_entity();
    canvas(
        move |bounds, _, app| {
            let h: f32 = bounds.size.height.into();
            let Some(entity) = weak.upgrade() else {
                return;
            };
            entity.update(app, |this, _cx| {
                let (table, total) = match kind {
                    VirtualTableKind::Proxies => {
                        (&mut this.proxy_table, this.snapshot.proxies.len())
                    }
                    VirtualTableKind::Connections => {
                        (&mut this.connection_table, this.snapshot.connections.len())
                    }
                    VirtualTableKind::Logs => (&mut this.log_table, this.snapshot.logs.len()),
                    VirtualTableKind::Rules => (&mut this.rule_table, this.snapshot.rules.len()),
                };
                let _ = table.sync_viewport_height(h, total);
            });
        },
        |_bounds, (), _window, _app| {},
    )
    .absolute()
    .size_full()
}

/// top/bottom spacer + `-scroll_y` 偏移，避免只切片行导致空白缝/窗口错位。
fn virtual_table_column(
    table: &VirtualTableState,
    window: RowWindow,
    rows: Vec<gpui::AnyElement>,
) -> impl IntoElement {
    let top = table.top_spacer_px(window);
    let bottom = table.bottom_spacer_px(window);
    let offset = table.content_offset_y();
    div()
        .flex()
        .flex_col()
        .w_full()
        .mt(px(offset))
        .child(div().w_full().h(px(top)).flex_none())
        .children(rows)
        .child(div().w_full().h(px(bottom)).flex_none())
}

/// Fluent 控件壳（h / pad / r4 / 居中 / text_xs）— Settings chip、toolbar、行内 badge 共用。
pub(crate) fn control_shell(height: f32, pad_x: f32) -> gpui::Div {
    div()
        .h(px(height))
        .px(px(pad_x))
        .rounded(px(radius::CONTROL))
        .flex()
        .items_center()
        .justify_center()
        .text_xs()
}

/// 小控件按钮（h24 · pad-x 8）。
pub(crate) fn toolbar_btn(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    p: Palette,
    cx: &mut Context<Desktop>,
    on_click: impl Fn(&mut Desktop, &mut Context<Desktop>) + 'static,
) -> impl IntoElement {
    fluent_btn(
        id,
        label,
        p,
        control::HEIGHT_SMALL,
        control::PAD_X_SMALL,
        cx,
        on_click,
    )
}

/// Fluent 控件按钮；Settings 用 Normal（h32），工具条用 Small。
///
/// 含 Argus 式 `control_edge` 底边强化（父级 `relative`）。
pub(crate) fn fluent_btn(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    p: Palette,
    height: f32,
    pad_x: f32,
    cx: &mut Context<Desktop>,
    on_click: impl Fn(&mut Desktop, &mut Context<Desktop>) + 'static,
) -> impl IntoElement {
    let id = id.into();
    let label = label.into();
    control_shell(height, pad_x)
        .id(id)
        .relative()
        .cursor_pointer()
        .bg(p.control)
        .border_1()
        .border_color(p.stroke)
        .text_color(p.ink)
        .hover(|el| el.bg(p.accent).text_color(p.on_accent))
        .child(label)
        .child(control_edge(&p))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| {
                on_click(this, cx);
                this.notify_paint(cx);
            }),
        )
}

/// 虚拟表窗口文案：`1–20 / 100`；debug 时前缀 `virtual` 并附带 ` · {extra}`。
fn window_range_label(first: usize, end: usize, total: usize, debug_extra: Option<&str>) -> String {
    let start = first.saturating_add(1).min(total.max(1));
    match debug_extra {
        Some(extra) => format!("virtual {start}–{end} / {total} · {extra}"),
        None => format!("{start}–{end} / {total}"),
    }
}

/// 滚动状态条（debug regions 计数）。
fn scroll_region_status(kind: &str, regions: &RegionLedger, note: &str) -> SharedString {
    format!(
        "scroll {kind} · table={} vitals={}{note}",
        regions.count(RegionKind::TableBody),
        regions.count(RegionKind::Vitals),
    )
    .into()
}

pub(crate) fn empty_table_hint(p: Palette, title: &str, hint: &str) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .size_full()
        .gap_2()
        .p_8()
        .child(
            div()
                .text_sm()
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(p.ink_2)
                .child(title.to_string()),
        )
        .child(div().text_xs().text_color(p.ink_3).child(hint.to_string()))
}

/// 列宽：`None` = flex_1。
pub(crate) fn table_header(p: Palette, cols: &[(Option<f32>, &str)]) -> impl IntoElement {
    let mut el = div()
        .flex()
        .h(px(24.))
        .px_2()
        .items_center()
        .text_xs()
        .text_color(p.ink_3)
        .border_1()
        .border_color(p.stroke)
        .rounded(px(radius::CARD))
        .bg(p.layer_strong);
    for &(w, label) in cols {
        el = match w {
            Some(w) => el.child(div().w(px(w)).child(label.to_string())),
            None => el.child(div().flex_1().child(label.to_string())),
        };
    }
    el
}

fn table_row_base(id: SharedString, p: Palette) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex()
        .h(px(24.))
        .px_2()
        .items_center()
        .text_xs()
        .border_b_1()
        .border_color(p.stroke)
        .hover(|el| el.bg(p.hover))
}

fn proxy_header(p: Palette) -> impl IntoElement {
    table_header(
        p,
        &[
            (Some(3.), ""),
            (Some(40.), "#"),
            (None, "Name"),
            (Some(88.), "Group"),
            (Some(72.), "Delay"),
        ],
    )
}

fn proxy_row(index: usize, row: &cvau_host::ProxyRow, p: Palette) -> gpui::Stateful<gpui::Div> {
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
    table_row_base(
        SharedString::from(format!("proxy-{}-{}", row.group, row.name)),
        p,
    )
    .cursor_pointer()
    .when(row.selected, |el| el.bg(p.selected))
    .child(
        div()
            .w(px(3.))
            .h_full()
            .rounded_sm()
            .when(row.selected, |el| el.bg(p.accent)),
    )
    .child(
        div()
            .w(px(40.))
            .text_color(p.ink_3)
            .child(format!("{index}")),
    )
    .child(
        div()
            .flex_1()
            .when(row.selected, |el| {
                el.font_weight(gpui::FontWeight::MEDIUM).text_color(p.ink)
            })
            .child(row.name.clone()),
    )
    .child(
        div()
            .w(px(88.))
            .text_color(p.ink_2)
            .child(row.group.clone()),
    )
    .child(div().w(px(72.)).text_color(delay_color).child(delay))
}

fn connection_header(p: Palette) -> impl IntoElement {
    table_header(
        p,
        &[
            (Some(36.), "#"),
            (Some(120.), "Source"),
            (None, "Destination"),
            (Some(48.), "Net"),
            (Some(120.), "Rule"),
            (Some(80.), "Process"),
            (Some(80.), "Chain"),
            (Some(64.), "↓"),
            (Some(64.), "↑"),
        ],
    )
}

fn connection_row(index: usize, row: &cvau_host::ConnectionRow, p: Palette) -> impl IntoElement {
    table_row_base(SharedString::from(format!("conn-{}", row.id)), p)
        .child(
            div()
                .w(px(36.))
                .text_color(p.ink_3)
                .child(format!("{index}")),
        )
        .child(
            div()
                .w(px(120.))
                .text_color(p.ink_2)
                .child(row.source.clone()),
        )
        .child(div().flex_1().child(row.host.clone()))
        .child(
            div()
                .w(px(48.))
                .text_color(p.ink_2)
                .child(row.network.clone()),
        )
        .child(
            div()
                .w(px(120.))
                .text_color(p.warning)
                .child(row.rule.clone()),
        )
        .child(
            div()
                .w(px(80.))
                .text_color(p.ink_2)
                .child(row.process.clone()),
        )
        .child(
            div()
                .w(px(80.))
                .text_color(p.accent)
                .child(row.chain.clone()),
        )
        .child(
            div()
                .w(px(64.))
                .text_color(p.download)
                .child(cvau_host::format_bytes(row.download)),
        )
        .child(
            div()
                .w(px(64.))
                .text_color(p.upload)
                .child(cvau_host::format_bytes(row.upload)),
        )
}

fn log_header(p: Palette) -> impl IntoElement {
    table_header(
        p,
        &[(Some(36.), "#"), (Some(72.), "Level"), (None, "Message")],
    )
}

fn log_row(index: usize, row: &cvau_host::LogRow, p: Palette) -> impl IntoElement {
    let level_color = match row.level.as_str() {
        "error" => p.danger,
        "warning" => p.warning,
        "debug" => p.ink_3,
        _ => p.upload,
    };
    table_row_base(SharedString::from(format!("log-{}", row.id)), p)
        .child(
            div()
                .w(px(36.))
                .text_color(p.ink_3)
                .child(format!("{index}")),
        )
        .child(
            div()
                .w(px(72.))
                .text_color(level_color)
                .child(row.level.clone()),
        )
        .child(div().flex_1().text_color(p.ink).child(row.message.clone()))
}

fn rule_header(p: Palette) -> impl IntoElement {
    table_header(
        p,
        &[
            (Some(36.), "#"),
            (Some(96.), "Type"),
            (None, "Payload"),
            (Some(100.), "Proxy"),
        ],
    )
}

fn rule_row(index: usize, row: &cvau_host::RuleRow, p: Palette) -> impl IntoElement {
    table_row_base(SharedString::from(format!("rule-{}", row.id)), p)
        .child(
            div()
                .w(px(36.))
                .text_color(p.ink_3)
                .child(format!("{index}")),
        )
        .child(div().w(px(96.)).text_color(p.accent).child(row.typ.clone()))
        .child(div().flex_1().child(row.payload.clone()))
        .child(
            div()
                .w(px(100.))
                .text_color(p.ink_2)
                .child(row.proxy.clone()),
        )
}

/// 启动 GPUI 窗口（挂系统托盘；tick 泵送托盘事件）。
pub fn run_gpui_app(host: Host) {
    Application::new()
        .with_assets(Assets)
        .run(move |cx: &mut App| {
            let bounds = Bounds::centered(None, gpui::size(px(1100.), px(720.)), cx);
            let handle = cx
                .open_window(
                    WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(bounds)),
                        titlebar: Some(gpui::TitlebarOptions {
                            title: Some("Clash Verge × Argus UI".into()),
                            appears_transparent: false,
                            traffic_light_position: None,
                        }),
                        ..Default::default()
                    },
                    move |window, cx| {
                        // Argus ProductSurface：rem = layout.unit（16）。
                        window.set_rem_size(dimension("unit"));
                        let entity = cx.new(|cx| {
                            let mut desktop = Desktop::new(host.clone());
                            if let Some(hwnd) = hwnd_from_window(window) {
                                desktop.tray.set_hwnd(hwnd);
                            }
                            desktop.tray.try_attach_system_tray();
                            let _ = cvau_host::ensure_profiles_dir();
                            desktop.profiles = cvau_host::list_profiles().unwrap_or_default();
                            desktop.attach_region_panes(cx);
                            desktop
                        });
                        // 标题栏关闭 → 隐藏到托盘（不销毁窗口）；托盘「退出」仍 quit。
                        window.on_window_should_close(cx, {
                            let entity = entity.clone();
                            move |window, cx| {
                                entity.update(cx, |desktop, cx| {
                                    desktop.tray_action(TrayAction::MinimizeToTray, window, cx);
                                });
                                false
                            }
                        });
                        entity
                    },
                )
                .expect("open window");
            spawn_traffic_ticker(handle, cx);
        });
}

fn spawn_traffic_ticker(window: WindowHandle<Desktop>, cx: &mut App) {
    // Host 按 UI_TICK 采样；每帧用真实 Δt 做 Δt-EMA + 连续 scroll（含 Host tick 帧）。
    const FRAME: Duration = Duration::from_millis(50);
    cx.spawn(async move |cx| {
        let mut since_host = Duration::ZERO;
        let mut last = Instant::now();
        loop {
            Timer::after(FRAME).await;
            let now = Instant::now();
            let dt = now.saturating_duration_since(last);
            last = now;
            since_host = since_host.saturating_add(dt);
            let dt_ms = dt.as_secs_f64() * 1000.0;
            let ok = window
                .update(cx, |desktop, win, cx| {
                    desktop.poll_tray_events(win, cx);
                    if desktop.tray.exit_requested {
                        return;
                    }
                    let mut host_frame = false;
                    let mut spark_frame = false;
                    if since_host >= UI_TICK {
                        since_host -= UI_TICK;
                        let outcome = desktop.apply_host_tick();
                        // P0-B + P1：按因 dirty → 只 notify 脏缓存壳；sparkline 动画可单独刷根。
                        if outcome.any_dirty() || desktop.regions.any_dirty() {
                            host_frame = true;
                        }
                    }
                    // Host tick 与中间帧共用同一 advance_dt 律（不再互斥跳过 ease）。
                    if desktop.sparkline.advance_dt(dt_ms) {
                        spark_frame = true;
                    }
                    // 驱逐旧 sparkline atlas 纹理（RenderImage 直传，无 Image 解码 asset 槽）。
                    for stale in desktop.sparkline.drain_stale_images() {
                        cx.drop_image(stale, Some(win));
                    }
                    if host_frame {
                        desktop.notify_paint(cx);
                    } else if spark_frame {
                        // 仅曲线帧：不 take_dirty / 不碰壳 Entity → Toolbar/Nav/Vitals cache hit。
                        cx.notify();
                    }
                })
                .is_ok();
            if !ok {
                break;
            }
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
    desktop.navigate(Page::Connections);
    for &page in Page::M1_PAGES {
        desktop.navigate(page);
    }
    desktop.set_proxy_mode(ProxyMode::Global);
    let group = desktop
        .snapshot
        .proxies
        .first()
        .map(|p| p.group.clone())
        .unwrap_or_else(|| "Proxy".into());
    let name = desktop
        .snapshot
        .proxies
        .first()
        .map(|p| p.name.clone())
        .unwrap_or_else(|| "node".into());
    desktop.select_proxy_row(&group, &name);
    desktop.test_proxies_delay();
    let _ = desktop.tray.apply_logic(TrayAction::MinimizeToTray);
    desktop.navigate(Page::Profiles);
    format!(
        "headless ok page={} src={} mode={} vitals={} nav={} table={} up_rate={} conns={} logs={} rules={} profiles={} spark#{} tray={}",
        desktop.page.id(),
        desktop.snapshot.active_source.as_str(),
        desktop.snapshot.proxy_mode.as_str(),
        desktop.regions.count(RegionKind::Vitals),
        desktop.regions.count(RegionKind::Navigation),
        desktop.regions.count(RegionKind::TableBody),
        desktop.snapshot.up_rate,
        desktop.snapshot.connections.len(),
        desktop.snapshot.logs.len(),
        desktop.snapshot.rules.len(),
        desktop.profiles.len(),
        desktop.sparkline.last_seq,
        desktop.tray.status_label(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use cvau_host::HostConfig;

    #[test]
    fn headless_smoke_separates_nav_from_traffic() {
        let host = Host::with_config(HostConfig::stub_only());
        let mut d = Desktop::new(host);
        d.apply_host_tick();
        let nav_before = d.regions.count(RegionKind::Navigation);
        d.apply_host_tick();
        assert_eq!(d.regions.count(RegionKind::Navigation), nav_before);
        assert!(d.regions.count(RegionKind::Vitals) >= 2);
        d.navigate(Page::Settings);
        assert!(d.regions.count(RegionKind::Navigation) > nav_before);
    }

    #[test]
    fn connections_page_scroll_invalidates_table_only() {
        let host = Host::with_config(HostConfig::stub_only());
        let mut d = Desktop::new(host);
        d.navigate(Page::Connections);
        let vitals = d.regions.count(RegionKind::Vitals);
        d.connection_table
            .scroll_by(40.0, d.snapshot.connections.len());
        d.regions.invalidate(RegionKind::TableBody, "scroll");
        assert!(d.regions.count(RegionKind::TableBody) >= 1);
        assert_eq!(d.regions.count(RegionKind::Vitals), vitals);
    }

    #[test]
    fn connection_scroll_spacer_matches_fractional_offset() {
        let host = Host::with_config(HostConfig::stub_only());
        let mut d = Desktop::new(host);
        let total = d.snapshot.connections.len().max(30);
        d.connection_table.sync_viewport_height(120.0, total);
        d.connection_table.scroll_by(40.0, total); // mid-row when rh=24
        let w = d.connection_table.window(total);
        let first_row_y =
            d.connection_table.content_offset_y() + d.connection_table.top_spacer_px(w);
        assert!(first_row_y < 0.0);
        assert!(first_row_y > -d.connection_table.row_height);
        let span = d.connection_table.top_spacer_px(w)
            + w.count as f32 * d.connection_table.row_height
            + d.connection_table.bottom_spacer_px(w);
        assert!((span - total as f32 * d.connection_table.row_height).abs() < 0.01);
    }

    #[test]
    fn cycle_data_source_updates_snapshot() {
        let host = Host::with_config(HostConfig::stub_only());
        let mut d = Desktop::new(host);
        assert_eq!(d.snapshot.configured_source, DataSourceKind::Stub);
        d.cycle_data_source();
        assert_eq!(d.snapshot.configured_source, DataSourceKind::Auto);
    }

    #[test]
    fn settings_page_theme_cycles() {
        let host = Host::with_config(HostConfig::stub_only());
        let mut d = Desktop::new(host);
        d.navigate(Page::Settings);
        let before = d.theme;
        d.cycle_theme(false);
        assert_ne!(d.theme, before);
        assert_eq!(d.host.config().theme, d.theme.as_str());
    }

    #[test]
    fn locale_pref_switches_nav_label() {
        let host = Host::with_config(HostConfig::stub_only());
        let mut d = Desktop::new(host);
        d.set_locale_pref(LocalePref::En, false);
        assert_eq!(Page::Home.label(d.locale()), "Home");
        d.set_locale_pref(LocalePref::ZhCn, false);
        assert_eq!(Page::Home.label(d.locale()), "主页");
        assert_eq!(d.host.config().locale, "zh-CN");
    }

    #[test]
    fn dark_theme_palette_keeps_layout_tokens() {
        let host = Host::with_config(HostConfig::stub_only());
        let mut d = Desktop::new(host);
        d.set_theme_mode(ThemeMode::Dark, false);
        let p = d.palette();
        assert!(p.dark_contrast_ok());
        assert_eq!(d.host.config().theme, "dark");
        // Dark sparkline 纸底不再停留在浅砂底。
        assert_eq!(
            d.sparkline.bg_rgba(),
            charts::sparkline_surface_for_palette(p).0
        );
        assert_ne!(d.sparkline.bg_rgba(), [0xf7, 0xf5, 0xf0, 0xff]);
    }

    #[test]
    fn home_cards_toggle_updates_snapshot() {
        let host = Host::with_config(HostConfig::stub_only());
        let mut d = Desktop::new(host);
        assert!(!d.snapshot.home_show_cards);
        d.toggle_home_cards(false);
        assert!(d.snapshot.home_show_cards);
        d.toggle_home_cards(false);
        assert!(!d.snapshot.home_show_cards);
    }

    #[test]
    fn sparkline_advances_with_tick() {
        let host = Host::with_config(HostConfig::stub_only());
        let mut d = Desktop::new(host);
        let before = d.sparkline.last_seq;
        d.apply_host_tick();
        assert!(d.sparkline.last_seq > before);
        assert!(!d.sparkline.down.is_empty());
    }

    #[test]
    fn logs_and_rules_pages_scroll_isolate() {
        let host = Host::with_config(HostConfig::stub_only());
        let mut d = Desktop::new(host);
        d.navigate(Page::Logs);
        let vitals = d.regions.count(RegionKind::Vitals);
        d.log_table.scroll_by(40.0, d.snapshot.logs.len());
        d.regions.invalidate(RegionKind::TableBody, "scroll");
        assert_eq!(d.regions.count(RegionKind::Vitals), vitals);
        d.navigate(Page::Rules);
        assert!(!d.snapshot.rules.is_empty());
    }

    #[test]
    fn mode_and_select_proxy_update_status() {
        let host = Host::with_config(HostConfig::stub_only());
        let mut d = Desktop::new(host);
        d.set_proxy_mode(ProxyMode::Direct);
        assert_eq!(d.snapshot.proxy_mode, ProxyMode::Direct);
        assert!(!d.status_error);
        let g = d.snapshot.proxies[2].group.clone();
        let n = d.snapshot.proxies[2].name.clone();
        d.select_proxy_row(&g, &n);
        assert!(d.snapshot.proxies.iter().any(|p| p.name == n && p.selected));
    }

    #[test]
    fn tun_toggle_stub_updates_status() {
        let host = Host::with_config(HostConfig::stub_only());
        let mut d = Desktop::new(host);
        assert!(!d.snapshot.tun_enable);
        d.toggle_tun(false);
        assert!(d.snapshot.tun_enable);
        assert!(!d.status_error);
        assert!(d.status.to_string().contains("TUN"));
        d.toggle_tun(false);
        assert!(!d.snapshot.tun_enable);
    }

    #[test]
    fn tray_logic_minimize() {
        let host = Host::with_config(HostConfig::stub_only());
        let mut d = Desktop::new(host);
        let msg = d.tray.apply_logic(TrayAction::MinimizeToTray);
        assert!(d.tray.minimized);
        assert!(msg.contains("托盘"));
    }

    #[test]
    fn profiles_page_refresh() {
        let host = Host::with_config(HostConfig::stub_only());
        let mut d = Desktop::new(host);
        d.navigate(Page::Profiles);
        d.refresh_profiles();
        assert!(!d.status_error);
        assert!(d.status.to_string().contains("Profiles"));
    }
}
