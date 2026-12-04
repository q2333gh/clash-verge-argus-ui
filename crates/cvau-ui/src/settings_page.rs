//! Settings 页壳（P2）：分组展示 + 持久化动作 + D3b 外置编辑器。
//!
//! 不做内嵌编辑器；URL/secret 深改走「打开 settings.json / 打开配置目录」。

use cvau_host::{config_dir, settings_path, DataSourceKind};
use gpui::{
    div, prelude::FluentBuilder, px, Context, InteractiveElement, IntoElement, MouseButton,
    ParentElement, SharedString, Styled,
};

use crate::i18n::{t, LocalePref};
use crate::theme::{control, radius, Palette, ThemeMode};
use crate::{control_shell, fluent_btn, Desktop};

/// Settings 分组标题。
fn section_title(title: &str, p: Palette) -> impl IntoElement {
    div()
        .text_sm()
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(p.accent)
        .child(title.to_string())
}

fn settings_section(p: Palette) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .rounded(px(radius::CARD))
        .border_1()
        .border_color(p.stroke)
        .bg(p.layer)
}

fn row_label(label: &str, value: String, p: Palette) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .child(div().text_sm().text_color(p.ink_2).child(label.to_string()))
        .child(
            div()
                .text_sm()
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(p.ink)
                .child(value),
        )
}

impl Desktop {
    pub(crate) fn render_settings(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let cfg = self.host.config();
        let loc = self.locale();
        let secret_disp = match &cfg.mihomo_secret {
            Some(s) if !s.is_empty() => format!("•••••••• ({} chars)", s.len()),
            _ => "(none)".into(),
        };
        let path_disp = settings_path().display().to_string();
        let dir_disp = config_dir().display().to_string();
        let resolved = self.locale().as_str();

        div()
            .id("settings-shell")
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .text_lg()
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .child(t(loc, "settings.title")),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(p.ink_3)
                    .child(if self.snapshot.debug_overlay {
                        t(loc, "settings.intro_debug")
                    } else {
                        t(loc, "settings.intro")
                    }),
            )
            // —— 通用 ——
            .child(
                settings_section(p)
                    .child(section_title(t(loc, "settings.general"), p))
                    .child(row_label(
                        "配置目录",
                        dir_disp,
                        p,
                    ))
                    .child(row_label("settings.json", path_disp, p))
                    .child(row_label(
                        t(loc, "settings.language"),
                        format!("{} → {resolved}", self.locale_pref.as_str()),
                        p,
                    ))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .flex_wrap()
                            .child(pref_chip(
                                "btn-locale-system",
                                t(loc, "lang.system"),
                                LocalePref::System,
                                self.locale_pref,
                                p,
                                cx,
                                Desktop::set_locale_pref,
                            ))
                            .child(pref_chip(
                                "btn-locale-zh",
                                t(loc, "lang.zh-CN"),
                                LocalePref::ZhCn,
                                self.locale_pref,
                                p,
                                cx,
                                Desktop::set_locale_pref,
                            ))
                            .child(pref_chip(
                                "btn-locale-en",
                                t(loc, "lang.en"),
                                LocalePref::En,
                                self.locale_pref,
                                p,
                                cx,
                                Desktop::set_locale_pref,
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .flex_wrap()
                            .child(fluent_btn(
                                "btn-open-settings-json",
                                "打开 settings.json（外置编辑器）",
                                p,
                                control::HEIGHT,
                                control::PAD_X,
                                cx,
                                |this, _cx| {
                                    this.open_settings_editor();
                                },
                            ))
                            .child(fluent_btn(
                                "btn-open-config-dir",
                                "打开配置目录",
                                p,
                                control::HEIGHT,
                                control::PAD_X,
                                cx,
                                |this, _cx| {
                                    this.open_config_dir();
                                },
                            ))
                            .child(fluent_btn(
                                "btn-reload-settings",
                                "从磁盘重载",
                                p,
                                control::HEIGHT,
                                control::PAD_X,
                                cx,
                                |this, _cx| {
                                    this.reload_settings_from_disk();
                                },
                            ))
                            .child(fluent_btn(
                                "btn-persist-settings",
                                "保存当前到 json",
                                p,
                                control::HEIGHT,
                                control::PAD_X,
                                cx,
                                |this, _cx| {
                                    this.persist_current_settings();
                                },
                            )),
                    ),
            )
            // —— 安装 / 首次 ——
            .child(
                settings_section(p)
                    .child(section_title("安装 / 首次", p))
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.ink_3)
                            .child(format!(
                                "便携版可一键复制到 {} 并创建快捷方式（非 NSIS）。",
                                cvau_host::install_bin_dir().display()
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .flex_wrap()
                            .child(fluent_btn(
                                "btn-install-local",
                                "本机安装 + 快捷方式",
                                p,
                                control::HEIGHT,
                                control::PAD_X,
                                cx,
                                |this, _cx| {
                                    this.install_local_shortcuts();
                                },
                            ))
                            .child(fluent_btn(
                                "btn-desktop-shortcut",
                                "仅桌面快捷方式",
                                p,
                                control::HEIGHT,
                                control::PAD_X,
                                cx,
                                |this, _cx| {
                                    this.create_desktop_shortcut_only();
                                },
                            ))
                            .child(fluent_btn(
                                "btn-reopen-first-run",
                                "再次显示欢迎",
                                p,
                                control::HEIGHT,
                                control::PAD_X,
                                cx,
                                |this, _cx| {
                                    this.reopen_first_run();
                                },
                            )),
                    ),
            )
            // —— 外观 ——
            .child(
                settings_section(p)
                    .child(section_title(t(loc, "settings.appearance"), p))
                    .child(row_label(
                        t(loc, "settings.theme"),
                        format!("{:?} · layer={} · 默认 light", self.theme, cfg.layer_theme.as_str()),
                        p,
                    ))
                    .child(
                        div().text_xs().text_color(p.ink_3).child(
                            t(loc, "settings.theme_hint"),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .items_center()
                            .flex_wrap()
                            .child(pref_chip(
                                "btn-theme-light",
                                t(loc, "theme.light"),
                                ThemeMode::Light,
                                self.theme,
                                p,
                                cx,
                                Desktop::set_theme_mode,
                            ))
                            .child(pref_chip(
                                "btn-theme-dark",
                                t(loc, "theme.dark"),
                                ThemeMode::Dark,
                                self.theme,
                                p,
                                cx,
                                Desktop::set_theme_mode,
                            ))
                            .child(pref_chip(
                                "btn-theme-system",
                                t(loc, "theme.system"),
                                ThemeMode::System,
                                self.theme,
                                p,
                                cx,
                                Desktop::set_theme_mode,
                            ))
                            .child(fluent_btn(
                                "btn-cycle-theme",
                                format!("循环 → {:?}", self.theme.cycle()),
                                p,
                                control::HEIGHT,
                                control::PAD_X,
                                cx,
                                |this, _cx| {
                                    this.cycle_theme(true);
                                },
                            ))
                            .child(
                                div()
                                    .flex()
                                    .gap_1()
                                    .child(token_swatch("accent", p.accent, p))
                                    .child(token_swatch("↑", p.upload, p))
                                    .child(token_swatch("↓", p.download, p))
                                    .child(token_swatch("!", p.warning, p))
                                    .child(token_swatch("×", p.danger, p)),
                            ),
                    )
                    .child(row_label(
                        "Home 卡片区（D4c）",
                        if self.snapshot.home_show_cards {
                            "on · 概况数字 + 卡片 + 主工作区".into()
                        } else {
                            "off · 默认概况数字 + 主工作区".into()
                        },
                        p,
                    ))
                    .child(fluent_btn(
                        "btn-toggle-home-cards",
                        if self.snapshot.home_show_cards {
                            "关闭 Home 简单卡片区"
                        } else {
                            "开启 Home 简单卡片区"
                        },
                        p,
                        control::HEIGHT,
                        control::PAD_X,
                        cx,
                        |this, _cx| {
                            this.toggle_home_cards(true);
                        },
                    ))
                    .child(row_label(
                        "Debug overlay",
                        if self.snapshot.debug_overlay {
                            "on · regions / stub 指示 / 技术文案".into()
                        } else {
                            "off · 默认隐藏开发调试信息".into()
                        },
                        p,
                    ))
                    .child(
                        div().text_xs().text_color(p.ink_3).child(
                            "开启后显示概况带 regions 计数、stub 字样与 API 细节；普通使用请保持关闭。",
                        ),
                    )
                    .child(fluent_btn(
                        "btn-toggle-debug-overlay",
                        if self.snapshot.debug_overlay {
                            "关闭 Debug overlay"
                        } else {
                            "开启 Debug overlay"
                        },
                        p,
                        control::HEIGHT,
                        control::PAD_X,
                        cx,
                        |this, _cx| {
                            this.toggle_debug_overlay(true);
                        },
                    )),
            )
            // —— Mihomo ——
            .child(
                settings_section(p)
                    .child(section_title("Mihomo 连接", p))
                    .child(row_label(
                        "数据源",
                        format!(
                            "{} (active={}) · layer={}",
                            cfg.source.as_str(),
                            self.snapshot.active_source.as_str(),
                            cfg.layer_source.as_str()
                        ),
                        p,
                    ))
                    .child(row_label(
                        "URL",
                        format!("{} · layer={}", cfg.mihomo_url, cfg.layer_url.as_str()),
                        p,
                    ))
                    .child(row_label(
                        "Secret",
                        format!("{secret_disp} · layer={}", cfg.layer_secret.as_str()),
                        p,
                    ))
                    .child(
                        div().text_xs().text_color(p.ink_3).child(
                            "改 URL/secret：外置编辑 settings.json 后点「从磁盘重载」。优先级 CLI > env > json > 默认。",
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .flex_wrap()
                            .child(fluent_btn(
                                "btn-cycle-source-settings",
                                format!(
                                    "切换数据源 → {}",
                                    next_source(cfg.source).as_str()
                                ),
                                p,
                                control::HEIGHT,
                                control::PAD_X,
                                cx,
                                |this, _cx| {
                                    this.cycle_data_source();
                                    let _ = this.host.persist_settings();
                                },
                            )),
                    ),
            )
            // —— Profiles 定时刷新 ——
            .child(
                settings_section(p)
                    .child(section_title("Profiles 订阅", p))
                    .child(row_label(
                        "定时刷新",
                        {
                            let s = self.host.profile_auto_refresh_secs();
                            if s == 0 {
                                "关".into()
                            } else {
                                format!("每 {s} 秒")
                            }
                        },
                        p,
                    ))
                    .child(
                        div().text_xs().text_color(p.ink_3).child(
                            "后台 tick 到期后对有 URL 的本地 profile 执行订阅更新（与手动「更新」同源）",
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .flex_wrap()
                            .child(fluent_btn(
                                "btn-profile-refresh-off",
                                "关闭",
                                p,
                                control::HEIGHT,
                                control::PAD_X,
                                cx,
                                |this, _cx| {
                                    this.set_profile_auto_refresh(0, true);
                                },
                            ))
                            .child(fluent_btn(
                                "btn-profile-refresh-1h",
                                "1 小时",
                                p,
                                control::HEIGHT,
                                control::PAD_X,
                                cx,
                                |this, _cx| {
                                    this.set_profile_auto_refresh(3600, true);
                                },
                            ))
                            .child(fluent_btn(
                                "btn-profile-refresh-6h",
                                "6 小时",
                                p,
                                control::HEIGHT,
                                control::PAD_X,
                                cx,
                                |this, _cx| {
                                    this.set_profile_auto_refresh(21600, true);
                                },
                            ))
                            .child(fluent_btn(
                                "btn-profile-refresh-24h",
                                "24 小时",
                                p,
                                control::HEIGHT,
                                control::PAD_X,
                                cx,
                                |this, _cx| {
                                    this.set_profile_auto_refresh(86400, true);
                                },
                            )),
                    ),
            )
            // —— 系统代理（WinINET）——
            .child(
                settings_section(p)
                    .child(section_title("系统代理", p))
                    .child(row_label(
                        "状态",
                        if self.snapshot.system_proxy {
                            "ON · WinINET ProxyEnable".into()
                        } else {
                            "OFF".into()
                        },
                        p,
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .flex_wrap()
                            .child(fluent_btn(
                                "btn-sysproxy-toggle",
                                if self.snapshot.system_proxy {
                                    "关闭系统代理"
                                } else {
                                    "启用系统代理"
                                },
                                p,
                                control::HEIGHT,
                                control::PAD_X,
                                cx,
                                |this, _cx| {
                                    this.toggle_system_proxy(true);
                                },
                            ))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(if self.snapshot.system_proxy {
                                        p.accent
                                    } else {
                                        p.ink_3
                                    })
                                    .child(if self.snapshot.system_proxy {
                                        "已写入 HKCU Internet Settings + 通知刷新"
                                    } else {
                                        "点击启用 → 127.0.0.1:mixed-port（失败则状态条报错）"
                                    }),
                            ),
                    )
                    .child(
                        div().text_xs().text_color(p.ink_3).child(
                            "写入当前用户 Internet 设置（ProxyEnable / ProxyServer），并通知系统刷新。\
                             端口取自 Mihomo mixed-port（无核心时默认 7890）。不含 PAC。\
                             代理模式仍用顶栏 Global / Rule / Direct；TUN 见下方。",
                        ),
                    ),
            )
            // —— TUN ——
            .child({
                let prereq = self.host.tun_prereq();
                let tun_on = self.snapshot.tun_enable;
                let status_label = if tun_on {
                    if self.snapshot.stub && self.snapshot.debug_overlay {
                        "ON · 演示模式".into()
                    } else if self.snapshot.stub {
                        "ON · 演示".into()
                    } else {
                        "ON".into()
                    }
                } else if self.snapshot.stub && self.snapshot.debug_overlay {
                    "OFF · 演示模式".into()
                } else {
                    "OFF".into()
                };
                let switch_hint: SharedString = if self.snapshot.stub {
                    if tun_on {
                        "演示已开 · 未改系统网卡".into()
                    } else {
                        "演示模式 · 点击只改本地状态".into()
                    }
                } else if tun_on {
                    "已通知核心开启 TUN".into()
                } else if prereq.ready {
                    "前置条件就绪 · 点击由 Mihomo 开关 TUN".into()
                } else if !prereq.elevated && !prereq.wintun_ok {
                    "需管理员 + wintun · 见下方按钮".into()
                } else if !prereq.elevated {
                    "需管理员 · 可点「以管理员重启」".into()
                } else {
                    "需 wintun · 可点「打开 wintun 说明」".into()
                };
                settings_section(p)
                    .child(section_title("TUN 模式", p))
                    .child(row_label("状态", status_label, p))
                    .child(row_label(
                        "前置条件",
                        prereq.summary.clone(),
                        p,
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .flex_wrap()
                            .child(fluent_btn(
                                "btn-tun-toggle",
                                if tun_on { "关闭 TUN" } else { "启用 TUN" },
                                p,
                                control::HEIGHT,
                                control::PAD_X,
                                cx,
                                |this, _cx| {
                                    this.toggle_tun(true);
                                },
                            ))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(if tun_on { p.accent } else { p.ink_3 })
                                    .child(switch_hint),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .flex_wrap()
                            .child(fluent_btn(
                                "btn-tun-request-admin",
                                if prereq.elevated {
                                    "已是管理员"
                                } else {
                                    "以管理员重启"
                                },
                                p,
                                control::HEIGHT,
                                control::PAD_X,
                                cx,
                                |this, cx| {
                                    this.request_tun_admin(cx);
                                },
                            ))
                            .child(fluent_btn(
                                "btn-tun-wintun-help",
                                if prereq.wintun_ok {
                                    "wintun 已找到"
                                } else {
                                    "打开 wintun 说明"
                                },
                                p,
                                control::HEIGHT,
                                control::PAD_X,
                                cx,
                                |this, _cx| {
                                    this.open_wintun_help();
                                },
                            )),
                    )
                    .child(
                        div().text_xs().text_color(p.ink_3).child(
                            "说明：TUN 会让核心接管本机流量。Windows 上开启前会检查管理员与 wintun.dll；\
                             不满足时开关保持关闭，底栏提示原因——可点上方按钮补齐后再试，也可继续用系统代理。\
                             未接核心时仅为界面演示，不会创建虚拟网卡。取消 UAC 或装驱动失败都不会改坏系统。",
                        ),
                    )
                    .when(self.snapshot.debug_overlay, |el| {
                        el.child(
                            div().text_xs().text_color(p.ink_3).child(
                                "Debug：preflight → PATCH {\"tun\":{\"enable\":bool}} · GET /configs 同步 · 无 Service Mode。",
                            ),
                        )
                    })
            })
            // —— 关于 ——
            .child(
                settings_section(p)
                    .child(section_title("关于", p))
                    .child(row_label("产品", "Clash Verge × Argus UI".into(), p))
                    .child(row_label("平台", "Windows-only (D2) · GPUI".into(), p))
                    .child(row_label(
                        "决策",
                        "D1a≥2.6 · D3b 外置编辑 · D4c 混合 Home · D5 Argus tokens".into(),
                        p,
                    ))
                    .child(row_label(
                        "生效明细",
                        format!(
                            "source={} url={} secret={} theme={}",
                            cfg.layer_source.as_str(),
                            cfg.layer_url.as_str(),
                            cfg.layer_secret.as_str(),
                            cfg.layer_theme.as_str()
                        ),
                        p,
                    ))
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.ink_3)
                            .child(self.snapshot.source_detail.clone()),
                    ),
            )
    }

    pub(crate) fn set_profile_auto_refresh(&mut self, secs: u64, persist: bool) {
        self.host.set_profile_auto_refresh_secs(secs);
        if persist {
            let _ = self.host.persist_settings();
        }
        self.status = if secs == 0 {
            "Profiles 定时刷新：关".into()
        } else {
            format!("Profiles 定时刷新：每 {secs} 秒").into()
        };
        self.status_error = false;
        self.regions
            .invalidate(crate::regions::RegionKind::Page, "profile-auto-refresh");
    }

    pub(crate) fn cycle_theme(&mut self, persist: bool) {
        self.set_theme_mode(self.theme.cycle(), persist);
    }

    pub(crate) fn set_theme_mode(&mut self, mode: ThemeMode, persist: bool) {
        self.theme = mode;
        self.host.set_theme(self.theme.as_str());
        if persist {
            let _ = self.host.persist_settings();
        }
        // Home sparkline 纸底随主题切换（Dark 不再硬编码浅砂底）。
        let _ = self.sparkline.sync_palette(self.palette());
        self.regions
            .invalidate(crate::regions::RegionKind::Page, "theme");
        self.regions
            .invalidate(crate::regions::RegionKind::Toolbar, "theme");
        self.regions
            .invalidate(crate::regions::RegionKind::Navigation, "theme");
        self.regions
            .invalidate(crate::regions::RegionKind::Vitals, "theme");
        self.status = format!("theme → {:?} (persisted={persist})", self.theme).into();
        self.status_error = false;
    }

    pub(crate) fn set_locale_pref(&mut self, pref: LocalePref, persist: bool) {
        self.locale_pref = pref;
        self.host.set_locale(pref.as_str());
        if persist {
            let _ = self.host.persist_settings();
        }
        self.regions
            .invalidate(crate::regions::RegionKind::Page, "locale");
        self.regions
            .invalidate(crate::regions::RegionKind::Navigation, "locale");
        self.regions
            .invalidate(crate::regions::RegionKind::Toolbar, "locale");
        self.regions
            .invalidate(crate::regions::RegionKind::Vitals, "locale");
        self.status = format!(
            "locale → {} ({}) persisted={persist}",
            pref.as_str(),
            pref.resolve().as_str()
        )
        .into();
        self.status_error = false;
    }

    pub(crate) fn toggle_home_cards(&mut self, persist: bool) {
        let next = !self.host.home_show_cards();
        self.host.set_home_show_cards(next);
        self.snapshot = self.host.snapshot();
        if persist {
            let _ = self.host.persist_settings();
        }
        self.regions
            .invalidate(crate::regions::RegionKind::Page, "home_cards");
        self.status = format!("home_show_cards → {next} (persisted={persist})").into();
    }

    pub(crate) fn toggle_debug_overlay(&mut self, persist: bool) {
        let next = !self.host.debug_overlay();
        self.host.set_debug_overlay(next);
        self.snapshot = self.host.snapshot();
        if persist {
            let _ = self.host.persist_settings();
        }
        self.regions
            .invalidate(crate::regions::RegionKind::Page, "debug_overlay");
        self.regions
            .invalidate(crate::regions::RegionKind::Vitals, "debug_overlay");
        self.regions
            .invalidate(crate::regions::RegionKind::Navigation, "debug_overlay");
        self.regions
            .invalidate(crate::regions::RegionKind::Toolbar, "debug_overlay");
        self.status = if next {
            "Debug overlay：开".into()
        } else {
            "Debug overlay：关".into()
        };
        self.status_error = false;
    }

    pub(crate) fn open_settings_editor(&mut self) {
        match cvau_host::open_settings_in_editor() {
            Ok(path) => {
                self.status = format!("opened editor · {}", path.display()).into();
            }
            Err(e) => {
                self.status = format!("open settings.json failed: {e}").into();
            }
        }
    }

    pub(crate) fn open_config_dir(&mut self) {
        match cvau_host::open_config_directory() {
            Ok(()) => {
                self.status = format!("opened dir · {}", config_dir().display()).into();
            }
            Err(e) => {
                self.status = format!("open config dir failed: {e}").into();
            }
        }
    }

    pub(crate) fn reload_settings_from_disk(&mut self) {
        let s = self.host.reload_settings_file();
        self.snapshot = self.host.snapshot();
        if let Some(mode) = ThemeMode::parse(&s.theme) {
            self.theme = mode;
        }
        if let Some(pref) = LocalePref::parse(&s.locale) {
            self.locale_pref = pref;
        }
        self.regions
            .invalidate(crate::regions::RegionKind::Page, "reload_settings");
        self.regions
            .invalidate(crate::regions::RegionKind::Vitals, "reload_settings");
        self.regions
            .invalidate(crate::regions::RegionKind::Navigation, "reload_settings");
        self.status = format!(
            "reloaded settings.json · theme={} locale={} source={}",
            s.theme, s.locale, s.data_source
        )
        .into();
    }

    pub(crate) fn persist_current_settings(&mut self) {
        self.host.set_theme(self.theme.as_str());
        self.host.set_locale(self.locale_pref.as_str());
        match self.host.persist_settings() {
            Ok(path) => {
                self.status = format!("saved · {}", path.display()).into();
            }
            Err(e) => {
                self.status = format!("save failed: {e}").into();
            }
        }
    }
}

fn next_source(kind: DataSourceKind) -> DataSourceKind {
    match kind {
        DataSourceKind::Auto => DataSourceKind::Mihomo,
        DataSourceKind::Mihomo => DataSourceKind::Stub,
        DataSourceKind::Stub => DataSourceKind::Auto,
    }
}

fn pref_chip<T: Copy + PartialEq + 'static>(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    value: T,
    current: T,
    p: Palette,
    cx: &mut Context<Desktop>,
    set: fn(&mut Desktop, T, bool),
) -> impl IntoElement {
    choice_chip(id, label, value == current, p, cx, move |this, cx| {
        set(this, value, true);
        cx.notify();
    })
}

fn choice_chip(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    active: bool,
    p: Palette,
    cx: &mut Context<Desktop>,
    on_click: impl Fn(&mut Desktop, &mut Context<Desktop>) + 'static,
) -> impl IntoElement {
    let id = id.into();
    let label = label.into();
    control_shell(control::HEIGHT_SMALL, control::PAD_X_SMALL)
        .id(id)
        .cursor_pointer()
        .border_1()
        .when(active, |el| {
            el.bg(p.accent)
                .border_color(p.accent)
                .text_color(p.on_accent)
        })
        .when(!active, |el| {
            el.bg(p.control)
                .border_color(p.stroke)
                .text_color(p.ink)
                .hover(|el| el.bg(p.hover))
        })
        .child(label)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| on_click(this, cx)),
        )
}

fn token_swatch(label: &str, color: gpui::Rgba, p: Palette) -> impl IntoElement {
    control_shell(control::HEIGHT_SMALL, control::PAD_X_SMALL)
        .bg(color)
        .text_color(p.on_accent)
        .child(label.to_string())
}
