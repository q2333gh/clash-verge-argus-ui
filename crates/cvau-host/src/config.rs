//! 宿主数据源配置：真 Mihomo / stub / auto（探活失败则清晰 fallback）。
//!
//! 合并优先级见 [`crate::settings`] 模块文档与 [`HostConfig::resolve`]。

use std::env;

use crate::settings::{self, AppSettings};

/// 用户选择的数据源模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DataSourceKind {
    /// 优先 Mihomo；不可用则 stub，并在快照里标明 fallback 原因。
    #[default]
    Auto,
    /// 强制 Mihomo（失败时保留上次快照 + 错误信息，不静默切 stub）。
    Mihomo,
    /// 强制本地 stub。
    Stub,
}

impl DataSourceKind {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "mihomo" | "live" | "api" => Some(Self::Mihomo),
            "stub" | "mock" => Some(Self::Stub),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Mihomo => "mihomo",
            Self::Stub => "stub",
        }
    }
}

/// 实际生效的数据面标签（UI 展示）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveSource {
    Mihomo,
    Stub,
    /// Auto 探活/拉取失败后的 stub。
    FallbackStub,
}

impl ActiveSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mihomo => "mihomo",
            Self::Stub => "stub",
            Self::FallbackStub => "fallback-stub",
        }
    }

    /// UI chip / banner：明确非 live，避免 stub 列表被当成真 Mihomo 数据。
    pub fn live_label(self) -> &'static str {
        match self {
            Self::Mihomo => "LIVE",
            Self::Stub => "STUB · demo",
            Self::FallbackStub => "OFFLINE · stub",
        }
    }

    pub fn is_stub(self) -> bool {
        matches!(self, Self::Stub | Self::FallbackStub)
    }

    /// Auto 掉线回退：必须高亮，不能 silently 像 live。
    pub fn needs_non_live_banner(self) -> bool {
        matches!(self, Self::FallbackStub | Self::Stub)
    }
}

/// 某字段的最终取值来源（Settings UI「关于 / 生效说明」用）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigLayer {
    Default,
    SettingsFile,
    Env,
    Cli,
}

impl ConfigLayer {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::SettingsFile => "settings.json",
            Self::Env => "env",
            Self::Cli => "cli",
        }
    }
}

/// `Host` 启动配置。
#[derive(Debug, Clone)]
pub struct HostConfig {
    pub source: DataSourceKind,
    /// 例如 `http://127.0.0.1:9090`
    pub mihomo_url: String,
    pub mihomo_secret: Option<String>,
    /// 外观 theme 字符串（与 `AppSettings.theme` 一致）；UI 解析为 ThemeMode。
    pub theme: String,
    /// 界面语言：`system` | `zh-CN` | `en`。
    pub locale: String,
    /// D4c：Home 简单卡片区开关。
    pub home_show_cards: bool,
    /// 开发用 Debug overlay（默认关）。
    pub debug_overlay: bool,
    /// Windows 系统代理偏好（Settings 开关；OS 侧由 sysproxy 模块施加）。
    pub system_proxy: bool,
    /// Profiles 定时刷新订阅间隔（秒）；0 = 关。
    pub profile_auto_refresh_secs: u64,
    /// 合并后各字段来源（诊断）。
    pub layer_source: ConfigLayer,
    pub layer_url: ConfigLayer,
    pub layer_secret: ConfigLayer,
    pub layer_theme: ConfigLayer,
}

impl Default for HostConfig {
    fn default() -> Self {
        Self::resolve(None)
    }
}

impl HostConfig {
    pub fn stub_only() -> Self {
        Self {
            source: DataSourceKind::Stub,
            mihomo_url: "http://127.0.0.1:9090".into(),
            mihomo_secret: None,
            theme: "light".into(),
            locale: "system".into(),
            home_show_cards: false,
            debug_overlay: false,
            system_proxy: false,
            profile_auto_refresh_secs: 0,
            layer_source: ConfigLayer::Default,
            layer_url: ConfigLayer::Default,
            layer_secret: ConfigLayer::Default,
            layer_theme: ConfigLayer::Default,
        }
    }

    /// 仅环境变量（不含 settings.json）——兼容旧调用；新代码请用 [`Self::resolve`]。
    ///
    /// 环境变量：
    /// - `CVAU_DATA_SOURCE` = `auto` | `mihomo` | `stub`
    /// - `CVAU_MIHOMO_URL`（或 `MIHOMO_API`）默认 `http://127.0.0.1:9090`
    /// - `CVAU_MIHOMO_SECRET`（或 `MIHOMO_SECRET`）
    /// - `CVAU_THEME` = `light` | `dark` | `system`
    pub fn from_env() -> Self {
        Self::resolve(None)
    }

    /// 完整合并：默认 ← settings.json ← env ←（可选）CLI args。
    pub fn resolve(cli_args: Option<&[String]>) -> Self {
        let file = settings::load_settings();
        Self::resolve_with_settings(&file, cli_args)
    }

    /// `file_present`：磁盘上是否已有 `settings.json`（缺文件时 `file` 仅为默认，层仍记 Default）。
    pub fn resolve_with_settings(file: &AppSettings, cli_args: Option<&[String]>) -> Self {
        Self::resolve_with_settings_ex(file, settings::settings_path().exists(), cli_args)
    }

    pub fn resolve_with_settings_ex(
        file: &AppSettings,
        file_present: bool,
        cli_args: Option<&[String]>,
    ) -> Self {
        let mut cfg = Self::stub_only();
        cfg.source = DataSourceKind::Auto;
        cfg.theme = "light".into();

        // 3) settings.json
        let mut layer_source = ConfigLayer::Default;
        let mut layer_url = ConfigLayer::Default;
        let mut layer_secret = ConfigLayer::Default;
        let mut layer_theme = ConfigLayer::Default;

        if file_present {
            cfg.source = file.data_source_kind();
            cfg.mihomo_url = file.mihomo_url.clone();
            cfg.mihomo_secret = file.mihomo_secret.clone();
            cfg.theme = file.theme.clone();
            cfg.locale = file.locale.clone();
            cfg.home_show_cards = file.home_show_cards;
            cfg.debug_overlay = file.debug_overlay;
            cfg.system_proxy = file.system_proxy;
            cfg.profile_auto_refresh_secs = file.profile_auto_refresh_secs;
            layer_source = ConfigLayer::SettingsFile;
            layer_url = ConfigLayer::SettingsFile;
            layer_secret = if file.mihomo_secret.is_some() {
                ConfigLayer::SettingsFile
            } else {
                ConfigLayer::Default
            };
            layer_theme = ConfigLayer::SettingsFile;
        }

        // 2) env
        if let Some(v) = env::var("CVAU_DATA_SOURCE")
            .ok()
            .as_deref()
            .and_then(DataSourceKind::parse)
        {
            cfg.source = v;
            layer_source = ConfigLayer::Env;
        }
        if let Ok(v) = env::var("CVAU_MIHOMO_URL").or_else(|_| env::var("MIHOMO_API")) {
            if !v.is_empty() {
                cfg.mihomo_url = v;
                layer_url = ConfigLayer::Env;
            }
        }
        if let Ok(v) = env::var("CVAU_MIHOMO_SECRET").or_else(|_| env::var("MIHOMO_SECRET")) {
            if v.is_empty() {
                cfg.mihomo_secret = None;
            } else {
                cfg.mihomo_secret = Some(v);
            }
            layer_secret = ConfigLayer::Env;
        }
        if let Ok(v) = env::var("CVAU_THEME") {
            let t = v.trim().to_ascii_lowercase();
            if matches!(t.as_str(), "light" | "dark" | "system") {
                cfg.theme = t;
                layer_theme = ConfigLayer::Env;
            }
        }
        if let Ok(v) = env::var("CVAU_LOCALE") {
            let loc = v.trim();
            if matches!(loc, "system" | "zh-CN" | "en" | "zh" | "en-US") {
                cfg.locale = match loc {
                    "zh" => "zh-CN".into(),
                    "en-US" => "en".into(),
                    other => other.to_string(),
                };
            }
        }

        // 1) CLI
        if let Some(args) = cli_args {
            let before = (
                cfg.source,
                cfg.mihomo_url.clone(),
                cfg.mihomo_secret.clone(),
                cfg.theme.clone(),
            );
            cfg.apply_args(args.iter().map(String::as_str));
            if cfg.source != before.0 {
                layer_source = ConfigLayer::Cli;
            }
            if cfg.mihomo_url != before.1 {
                layer_url = ConfigLayer::Cli;
            }
            if cfg.mihomo_secret != before.2 {
                layer_secret = ConfigLayer::Cli;
            }
            if cfg.theme != before.3 {
                layer_theme = ConfigLayer::Cli;
            }
        }

        cfg.layer_source = layer_source;
        cfg.layer_url = layer_url;
        cfg.layer_secret = layer_secret;
        cfg.layer_theme = layer_theme;
        cfg
    }

    /// 叠加 CLI：`--data-source` / `--mihomo-url` / `--mihomo-secret` / `--stub` / `--theme`。
    pub fn apply_args<'a>(&mut self, args: impl IntoIterator<Item = &'a str>) {
        let args: Vec<&str> = args.into_iter().collect();
        let mut i = 0;
        while i < args.len() {
            match args[i] {
                "--stub" => {
                    self.source = DataSourceKind::Stub;
                    i += 1;
                }
                "--data-source" => {
                    if let Some(v) = args.get(i + 1).copied().and_then(DataSourceKind::parse) {
                        self.source = v;
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
                "--mihomo-url" => {
                    if let Some(v) = args.get(i + 1) {
                        self.mihomo_url = (*v).to_string();
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
                "--mihomo-secret" => {
                    if let Some(v) = args.get(i + 1) {
                        self.mihomo_secret = Some((*v).to_string());
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
                "--theme" => {
                    if let Some(v) = args.get(i + 1) {
                        let t = v.trim().to_ascii_lowercase();
                        if matches!(t.as_str(), "light" | "dark" | "system") {
                            self.theme = t;
                        }
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
                _ => i += 1,
            }
        }
    }

    /// 从当前 HostConfig 抽出可落盘的 AppSettings（不含 CLI/env 覆盖意图——UI 应用层写入）。
    pub fn to_app_settings(&self) -> AppSettings {
        // 保留仅由 Profiles 页维护的 active_profile，避免 persist 其它设置时抹掉。
        let existing = settings::load_settings();
        AppSettings {
            theme: self.theme.clone(),
            locale: self.locale.clone(),
            data_source: self.source.as_str().to_string(),
            mihomo_url: self.mihomo_url.clone(),
            mihomo_secret: self.mihomo_secret.clone(),
            home_show_cards: self.home_show_cards,
            debug_overlay: self.debug_overlay,
            system_proxy: self.system_proxy,
            profile_auto_refresh_secs: self.profile_auto_refresh_secs,
            active_profile: existing.active_profile,
            first_run_completed: existing.first_run_completed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_source_aliases() {
        assert_eq!(DataSourceKind::parse("AUTO"), Some(DataSourceKind::Auto));
        assert_eq!(DataSourceKind::parse("live"), Some(DataSourceKind::Mihomo));
        assert_eq!(DataSourceKind::parse("mock"), Some(DataSourceKind::Stub));
        assert_eq!(DataSourceKind::parse("nope"), None);
    }

    /// 属性：as_str ∘ parse 对规范名幂等；别名收敛到同一 kind。
    #[test]
    fn data_source_kind_roundtrip_table() {
        for kind in [
            DataSourceKind::Auto,
            DataSourceKind::Mihomo,
            DataSourceKind::Stub,
        ] {
            assert_eq!(DataSourceKind::parse(kind.as_str()), Some(kind));
        }
        assert_eq!(DataSourceKind::parse("api"), Some(DataSourceKind::Mihomo));
        assert!(ActiveSource::Stub.is_stub());
        assert!(ActiveSource::FallbackStub.is_stub());
        assert!(!ActiveSource::Mihomo.is_stub());
        assert_eq!(ActiveSource::Mihomo.live_label(), "LIVE");
        assert_eq!(ActiveSource::Stub.live_label(), "STUB · demo");
        assert_eq!(ActiveSource::FallbackStub.live_label(), "OFFLINE · stub");
        assert!(ActiveSource::FallbackStub.needs_non_live_banner());
        assert!(!ActiveSource::Mihomo.needs_non_live_banner());
    }

    #[test]
    fn apply_cli_overrides() {
        let mut c = HostConfig::stub_only();
        c.apply_args([
            "--data-source",
            "auto",
            "--mihomo-url",
            "http://127.0.0.1:9097",
            "--mihomo-secret",
            "s3cret",
            "--theme",
            "light",
        ]);
        assert_eq!(c.source, DataSourceKind::Auto);
        assert_eq!(c.mihomo_url, "http://127.0.0.1:9097");
        assert_eq!(c.mihomo_secret.as_deref(), Some("s3cret"));
        assert_eq!(c.theme, "light");
    }

    #[test]
    fn resolve_with_settings_then_cli() {
        let file = AppSettings {
            theme: "system".into(),
            locale: "zh-CN".into(),
            data_source: "stub".into(),
            mihomo_url: "http://127.0.0.1:1".into(),
            mihomo_secret: Some("from-file".into()),
            home_show_cards: true,
            debug_overlay: false,
            system_proxy: false,
            profile_auto_refresh_secs: 0,
            active_profile: None,
            first_run_completed: true,
        };
        let args = vec![
            "cvau".into(),
            "--data-source".into(),
            "mihomo".into(),
            "--mihomo-url".into(),
            "http://127.0.0.1:9090".into(),
        ];
        let cfg = HostConfig::resolve_with_settings_ex(&file, true, Some(&args));
        assert_eq!(cfg.source, DataSourceKind::Mihomo);
        assert_eq!(cfg.layer_source, ConfigLayer::Cli);
        assert_eq!(cfg.mihomo_url, "http://127.0.0.1:9090");
        assert_eq!(cfg.layer_url, ConfigLayer::Cli);
        assert_eq!(cfg.mihomo_secret.as_deref(), Some("from-file"));
        assert_eq!(cfg.layer_secret, ConfigLayer::SettingsFile);
        assert_eq!(cfg.theme, "system");
        assert_eq!(cfg.layer_theme, ConfigLayer::SettingsFile);
    }

    #[test]
    fn resolve_without_file_keeps_default_layers() {
        let file = AppSettings::default();
        let cfg = HostConfig::resolve_with_settings_ex(&file, false, None);
        assert_eq!(cfg.source, DataSourceKind::Auto);
        assert_eq!(cfg.theme, "light");
        assert_eq!(cfg.layer_source, ConfigLayer::Default);
        assert_eq!(cfg.layer_theme, ConfigLayer::Default);
    }
}
