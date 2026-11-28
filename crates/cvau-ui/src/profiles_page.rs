//! Profiles 轻量页：本地 profiles 目录列表 + D3b 外置打开/刷新 + 订阅真下载。

use cvau_host::{open_profile_in_editor, open_profiles_directory, update_subscription, ProfileRow};
use gpui::{
    div, prelude::FluentBuilder, px, Context, InteractiveElement, IntoElement, MouseButton,
    ParentElement, SharedString, Styled,
};

use crate::regions::RegionKind;
use crate::theme::Palette;
use crate::Desktop;

impl Desktop {
    pub(crate) fn refresh_profiles(&mut self) {
        match cvau_host::list_profiles() {
            Ok(rows) => {
                let n = rows.len();
                self.profiles = rows;
                self.status_error = false;
                self.status = format!(
                    "Profiles 已刷新 · {n} 项 · {}",
                    cvau_host::profiles_dir().display()
                )
                .into();
            }
            Err(e) => {
                self.status_error = true;
                self.status = format!("Profiles 刷新失败: {e}").into();
            }
        }
        self.regions
            .invalidate(RegionKind::Page, "profiles_refresh");
        self.regions
            .invalidate(RegionKind::TableBody, "profiles_refresh");
    }

    pub(crate) fn update_profile_subscription(&mut self, path: std::path::PathBuf, name: String) {
        match update_subscription(&path) {
            Ok(r) => {
                self.status_error = false;
                self.status =
                    format!("已更新订阅 · {} · {} B · {}", r.name, r.bytes, r.url_host).into();
                self.refresh_profiles();
            }
            Err(e) => {
                self.status_error = true;
                self.status = format!("更新订阅失败 · {name} · {e}").into();
                self.regions
                    .invalidate(RegionKind::Page, "profile_upd_fail");
            }
        }
    }

    pub(crate) fn render_profiles(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let total = self.profiles.len();
        let dir = cvau_host::profiles_dir().display().to_string();

        div()
            .id("profiles-page")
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
                            .child("Profiles"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().text_xs().text_color(p.ink_3).child(if self
                                .snapshot
                                .debug_overlay
                            {
                                format!("{total} files · 本地目录（无 Mihomo profiles API）")
                            } else {
                                format!("{total} 个文件")
                            }))
                            .child(profile_btn(
                                "btn-profiles-refresh",
                                "刷新",
                                p,
                                cx,
                                |this, _cx| {
                                    this.refresh_profiles();
                                },
                            ))
                            .child(profile_btn(
                                "btn-profiles-open-dir",
                                if self.snapshot.debug_overlay {
                                    "打开目录 D3b"
                                } else {
                                    "打开目录"
                                },
                                p,
                                cx,
                                |this, _cx| match open_profiles_directory() {
                                    Ok(path) => {
                                        this.status_error = false;
                                        this.status =
                                            format!("已打开 profiles 目录 · {}", path.display())
                                                .into();
                                        this.regions.invalidate(RegionKind::Page, "profiles_dir");
                                    }
                                    Err(e) => {
                                        this.status_error = true;
                                        this.status = format!("打开目录失败: {e}").into();
                                    }
                                },
                            )),
                    ),
            )
            .child(div().text_xs().text_color(p.ink_3).child(if self.snapshot.debug_overlay {
                format!("{dir} · 点行外置编辑 · 更新：sidecar {{stem}}.url 或头注释 # cvau-url:")
            } else {
                format!("{dir} · 点击行可外置编辑")
            }))
            .child(profile_header(p))
            .child(
                div()
                    .id("region-table-body-profiles")
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .border_1()
                    .border_color(p.stroke)
                    .rounded_md()
                    .bg(p.layer)
                    .children(if total == 0 {
                        vec![empty_profiles_hint(p, self.locale()).into_any_element()]
                    } else {
                        self.profiles
                            .iter()
                            .enumerate()
                            .map(|(i, row)| profile_row(i, row, p, cx).into_any_element())
                            .collect()
                    }),
            )
    }
}

fn profile_btn(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    p: Palette,
    cx: &mut Context<Desktop>,
    on_click: impl Fn(&mut Desktop, &mut Context<Desktop>) + 'static,
) -> impl IntoElement {
    let id = id.into();
    let label = label.into();
    div()
        .id(id)
        .px_2()
        .py_1()
        .rounded_md()
        .cursor_pointer()
        .bg(p.control)
        .border_1()
        .border_color(p.stroke)
        .text_xs()
        .text_color(p.ink)
        .hover(|el| el.bg(p.accent).text_color(p.on_accent))
        .child(label)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| {
                on_click(this, cx);
                cx.notify();
            }),
        )
}

fn empty_profiles_hint(p: Palette, locale: crate::i18n::Locale) -> impl IntoElement {
    use crate::i18n::t;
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
                .child(t(locale, "empty.profiles.title")),
        )
        .child(
            div()
                .text_xs()
                .text_color(p.ink_3)
                .child(t(locale, "empty.profiles.hint")),
        )
}

fn profile_header(p: Palette) -> impl IntoElement {
    div()
        .flex()
        .h(px(24.))
        .px_2()
        .items_center()
        .text_xs()
        .text_color(p.ink_3)
        .border_1()
        .border_color(p.stroke)
        .rounded_md()
        .bg(p.layer_strong)
        .child(div().w(px(36.)).child("#"))
        .child(div().flex_1().child("Name"))
        .child(div().w(px(56.)).child("Kind"))
        .child(div().w(px(72.)).child("Size"))
        .child(div().w(px(88.)).child("Actions"))
}

fn profile_row(
    index: usize,
    row: &ProfileRow,
    p: Palette,
    cx: &mut Context<Desktop>,
) -> impl IntoElement {
    let path = row.path.clone();
    let path_upd = row.path.clone();
    let name = row.name.clone();
    let name_open = name.clone();
    let name_upd = name.clone();
    let size = format_size(row.size);
    let kind = row.kind.as_str().to_string();
    let can_upd = row.has_update_url;

    div()
        .id(SharedString::from(format!("profile-{name}")))
        .flex()
        .h(px(24.))
        .px_2()
        .items_center()
        .text_sm()
        .border_b_1()
        .border_color(p.stroke)
        .hover(|el| el.bg(p.hover))
        .child(
            div()
                .w(px(36.))
                .text_color(p.ink_3)
                .child(format!("{index}")),
        )
        .child(
            div()
                .flex_1()
                .cursor_pointer()
                .child(name.clone())
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        match open_profile_in_editor(&path) {
                            Ok(()) => {
                                this.status_error = false;
                                this.status = format!("D3b 已打开 · {name_open}").into();
                            }
                            Err(e) => {
                                this.status_error = true;
                                this.status = format!("打开失败: {e}").into();
                            }
                        }
                        this.regions.invalidate(RegionKind::Page, "profile_open");
                        cx.notify();
                    }),
                ),
        )
        .child(div().w(px(56.)).text_color(p.accent).child(kind))
        .child(div().w(px(72.)).text_color(p.ink_2).child(size))
        .child(
            div().w(px(88.)).flex().items_center().gap_1().child(
                div()
                    .id(SharedString::from(format!("profile-upd-{name}")))
                    .px_2()
                    .py_0()
                    .rounded_md()
                    .text_xs()
                    .when(can_upd, |el| {
                        el.cursor_pointer()
                            .text_color(p.ink)
                            .hover(|el| el.bg(p.hover).text_color(p.accent))
                    })
                    .when(!can_upd, |el| el.text_color(p.ink_3))
                    .child(if can_upd { "更新订阅" } else { "无 URL" })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.update_profile_subscription(path_upd.clone(), name_upd.clone());
                            cx.notify();
                        }),
                    ),
            ),
        )
}

fn format_size(n: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    let v = n as f64;
    if v >= MB {
        format!("{:.1} MB", v / MB)
    } else if v >= KB {
        format!("{:.0} KB", v / KB)
    } else {
        format!("{n} B")
    }
}
