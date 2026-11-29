//! Profiles Verge 级页：远程订阅 / 本地导入 / 启用热加载 / 删除 · D3b 外置编辑。

use cvau_host::{
    add_subscription_from_clipboard, delete_profile, import_local_via_dialog,
    open_profile_in_editor, open_profiles_directory, update_subscription, ProfileRow,
};
use gpui::{
    div, prelude::FluentBuilder, px, Context, InteractiveElement, IntoElement, MouseButton,
    ParentElement, SharedString, Styled,
};

use crate::regions::RegionKind;
use crate::theme::{control, radius, Palette};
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
                let traffic = r
                    .userinfo
                    .traffic_label()
                    .map(|t| format!(" · {t}"))
                    .unwrap_or_default();
                self.status = format!(
                    "已更新订阅 · {} · {} B · {}{traffic}",
                    r.name, r.bytes, r.url_host
                )
                .into();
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

    pub(crate) fn add_profile_from_clipboard(&mut self) {
        match add_subscription_from_clipboard() {
            Ok(r) => {
                self.status_error = false;
                self.status = format!("已添加订阅 · {} · {} B", r.name, r.bytes).into();
                self.refresh_profiles();
            }
            Err(e) => {
                self.status_error = true;
                self.status = format!("添加订阅失败 · {e}").into();
                self.regions
                    .invalidate(RegionKind::Page, "profile_add_fail");
            }
        }
    }

    pub(crate) fn import_profile_local(&mut self) {
        match import_local_via_dialog() {
            Ok(r) => {
                self.status_error = false;
                self.status = format!("已导入 · {} · {} B", r.name, r.bytes).into();
                self.refresh_profiles();
            }
            Err(e) => {
                // 取消不当作硬错误色
                let cancel = e.contains("取消");
                self.status_error = !cancel;
                self.status = if cancel {
                    "已取消导入".into()
                } else {
                    format!("导入失败 · {e}").into()
                };
                self.regions.invalidate(RegionKind::Page, "profile_import");
            }
        }
    }

    pub(crate) fn activate_profile_row(&mut self, path: std::path::PathBuf, name: String) {
        match self.host.activate_profile(&path) {
            Ok(msg) => {
                self.status_error = false;
                self.status = msg.into();
                self.refresh_profiles();
            }
            Err(e) => {
                // 可能已本地标记
                let soft = e.contains("已标记启用");
                self.status_error = !soft;
                self.status = e.into();
                self.refresh_profiles();
                let _ = name;
            }
        }
    }

    pub(crate) fn delete_profile_row(&mut self, path: std::path::PathBuf, name: String) {
        match delete_profile(&path) {
            Ok(n) => {
                self.status_error = false;
                self.status = format!("已删除 · {n}").into();
                self.refresh_profiles();
            }
            Err(e) => {
                self.status_error = true;
                self.status = format!("删除失败 · {name} · {e}").into();
                self.regions
                    .invalidate(RegionKind::Page, "profile_del_fail");
            }
        }
    }

    pub(crate) fn render_profiles(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let total = self.profiles.len();
        let dir = cvau_host::profiles_dir().display().to_string();
        let active_n = self.profiles.iter().filter(|r| r.active).count();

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
                    .child(div().text_xs().text_color(p.ink_3).child(if self
                        .snapshot
                        .debug_overlay
                    {
                        format!("{total} files · active={active_n} · PUT /configs payload")
                    } else {
                        format!("{total} 个 · 启用 {active_n}")
                    })),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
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
                        "btn-profiles-add-url",
                        "添加订阅",
                        p,
                        cx,
                        |this, _cx| {
                            this.add_profile_from_clipboard();
                        },
                    ))
                    .child(profile_btn(
                        "btn-profiles-import",
                        "导入",
                        p,
                        cx,
                        |this, _cx| {
                            this.import_profile_local();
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
                                    format!("已打开 profiles 目录 · {}", path.display()).into();
                                this.regions.invalidate(RegionKind::Page, "profiles_dir");
                            }
                            Err(e) => {
                                this.status_error = true;
                                this.status = format!("打开目录失败: {e}").into();
                            }
                        },
                    )),
            )
            .child(div().text_xs().text_color(p.ink_3).child(if self.snapshot.debug_overlay {
                format!(
                    "{dir} · 添加=剪贴板 URL · 点名 D3b · 启用=PUT payload · sidecar .url / userinfo meta"
                )
            } else {
                format!("{dir} · 添加订阅请先复制 URL · 点击名称可外置编辑")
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
        .rounded(px(radius::CARD))
        .bg(p.layer_strong)
        .child(div().w(px(24.)).child("#"))
        .child(div().w(px(16.)).child(""))
        .child(div().w(px(168.)).child("Name"))
        .child(div().w(px(40.)).child("Kind"))
        .child(div().w(px(52.)).child("Size"))
        .child(div().w(px(88.)).child("Traffic"))
        .child(div().w(px(76.)).child("Expire"))
        .child(div().w(px(168.)).child("Actions"))
}

fn profile_row(
    index: usize,
    row: &ProfileRow,
    p: Palette,
    cx: &mut Context<Desktop>,
) -> impl IntoElement {
    let path = row.path.clone();
    let path_upd = row.path.clone();
    let path_act = row.path.clone();
    let path_del = row.path.clone();
    let name = row.name.clone();
    let name_open = name.clone();
    let name_upd = name.clone();
    let name_act = name.clone();
    let name_del = name.clone();
    let size = format_size(row.size);
    let kind = row.kind.as_str().to_string();
    let can_upd = row.has_update_url;
    let is_active = row.active;
    let traffic = row.userinfo.traffic_label().unwrap_or_else(|| "—".into());
    let expire = row.userinfo.expire_label().unwrap_or_else(|| "—".into());

    div()
        .id(SharedString::from(format!("profile-{name}")))
        .flex()
        .h(px(24.))
        .px_2()
        .items_center()
        .text_xs()
        .border_b_1()
        .border_color(p.stroke)
        .when(is_active, |el| el.bg(p.selected))
        .hover(|el| el.bg(p.hover))
        .child(
            div()
                .w(px(24.))
                .text_color(p.ink_3)
                .child(format!("{index}")),
        )
        .child(
            div()
                .w(px(16.))
                .text_color(if is_active { p.accent } else { p.ink_3 })
                .child(if is_active { "●" } else { "○" }),
        )
        .child(
            div()
                .w(px(168.))
                .cursor_pointer()
                .text_color(if is_active { p.accent } else { p.ink })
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
        .child(div().w(px(40.)).text_color(p.accent).child(kind))
        .child(div().w(px(52.)).text_color(p.ink_2).child(size))
        .child(
            div()
                .w(px(88.))
                .text_xs()
                .text_color(p.ink_2)
                .child(traffic),
        )
        .child(div().w(px(76.)).text_xs().text_color(p.ink_2).child(expire))
        .child(
            div()
                .w(px(168.))
                .flex()
                .items_center()
                .gap_1()
                .child(action_chip(
                    format!("profile-act-{name}"),
                    if is_active { "当前" } else { "启用" },
                    !is_active,
                    p,
                    cx,
                    move |this, _cx| {
                        this.activate_profile_row(path_act.clone(), name_act.clone());
                    },
                ))
                .child(action_chip(
                    format!("profile-upd-{name}"),
                    if can_upd { "更新" } else { "—" },
                    can_upd,
                    p,
                    cx,
                    move |this, _cx| {
                        this.update_profile_subscription(path_upd.clone(), name_upd.clone());
                    },
                ))
                .child(action_chip(
                    format!("profile-del-{name}"),
                    "删",
                    true,
                    p,
                    cx,
                    move |this, _cx| {
                        this.delete_profile_row(path_del.clone(), name_del.clone());
                    },
                )),
        )
}

fn action_chip(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    enabled: bool,
    p: Palette,
    cx: &mut Context<Desktop>,
    on_click: impl Fn(&mut Desktop, &mut Context<Desktop>) + 'static,
) -> impl IntoElement {
    let id = id.into();
    let label = label.into();
    // Fluent small chip：与 toolbar 控件同 pad / r4 / 盒内居中
    div()
        .id(id)
        .h(px(control::HEIGHT_SMALL))
        .px(px(control::PAD_X_SMALL))
        .rounded(px(radius::CONTROL))
        .flex()
        .items_center()
        .justify_center()
        .text_xs()
        .when(enabled, |el| {
            el.cursor_pointer()
                .text_color(p.ink)
                .hover(|el| el.bg(p.hover).text_color(p.accent))
        })
        .when(!enabled, |el| el.text_color(p.ink_3))
        .child(label)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| {
                if enabled {
                    on_click(this, cx);
                }
                cx.notify();
            }),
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
