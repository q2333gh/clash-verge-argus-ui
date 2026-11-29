//! 主题：沿用 Argus `token` / `theme.json` 思路（D5）；废弃 `css_injection`。
//!
//! 数值对照本机 Argus clone：`resources/theme.json`（light/dark）。
//! **默认 light**（非暗色优先）。
//!
//! 布局尺寸经 [`design`] / [`dimension`] 读 `layout.*`；圆角/控件面与 Argus
//! Fluent 约定对齐（r4 控件、r6 卡片、r8 飞层），见 [`radius`] / [`control`]。

use gpui::{px, rgb, Pixels, Rgba};
use serde_json::Value;

/// 主题模式。默认 [`ThemeMode::Light`]（Argus 浅色观感）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    #[default]
    Light,
    Dark,
    System,
}

impl ThemeMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::System => "system",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            "system" => Some(Self::System),
            _ => None,
        }
    }

    pub fn cycle(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::System,
            Self::System => Self::Light,
        }
    }
}

/// 语义色 token 键。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SemanticToken {
    Accent,
    Upload,
    Download,
    Danger,
    Warning,
}

impl SemanticToken {
    pub fn name(self) -> &'static str {
        match self {
            SemanticToken::Accent => "accent",
            SemanticToken::Upload => "upload",
            SemanticToken::Download => "download",
            SemanticToken::Danger => "danger",
            SemanticToken::Warning => "warning",
        }
    }
}

/// 运行时调色板（数值对齐 Argus `resources/theme.json` light/dark）。
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub accent: Rgba,
    pub on_accent: Rgba,
    pub ink: Rgba,
    pub ink_2: Rgba,
    pub ink_3: Rgba,
    pub window_bg: Rgba,
    pub layer: Rgba,
    pub layer_strong: Rgba,
    pub hover: Rgba,
    pub press: Rgba,
    pub stroke: Rgba,
    pub stroke_strong: Rgba,
    pub control: Rgba,
    /// 选中行：accent @ 15%（Argus `table_active`）。
    pub selected: Rgba,
    pub upload: Rgba,
    pub download: Rgba,
    pub danger: Rgba,
    pub warning: Rgba,
}

impl Palette {
    /// Argus light：`accent` 系统蓝 · `upload`≈net 绿 · `download`≈cpu 青。
    pub fn light() -> Self {
        Self {
            accent: rgb(0x0067c0),
            on_accent: rgb(0xffffff),
            ink: rgb(0x1b1c22),
            ink_2: rgb(0x5b5f6d),
            ink_3: rgb(0x8e92a0),
            window_bg: rgb(0xf3f3f3),
            // theme.json: layer 0.5 / layer-strong 0.78（无 Mica 时叠在 window-bg 上）
            layer: rgba(255, 255, 255, 0.5),
            layer_strong: rgba(255, 255, 255, 0.78),
            hover: rgba(0, 0, 0, 0.04),
            press: rgba(0, 0, 0, 0.07),
            stroke: rgba(0, 0, 0, 0.075),
            stroke_strong: rgba(0, 0, 0, 0.14),
            control: rgba(255, 255, 255, 0.72),
            selected: rgba(0x00, 0x67, 0xc0, 0.15),
            upload: rgb(0x1f9d55),   // net
            download: rgb(0x0a8bbd), // cpu
            danger: rgb(0xc42b1c),
            warning: rgb(0xc27a00), // io
        }
    }

    /// Argus dark 对照。
    pub fn dark() -> Self {
        Self {
            accent: rgb(0x4cc2ff),
            on_accent: rgb(0x00213b),
            ink: rgb(0xf1f2f6),
            ink_2: rgb(0xa9adbb),
            ink_3: rgb(0x6f7384),
            window_bg: rgb(0x202020),
            layer: rgba(255, 255, 255, 0.035),
            layer_strong: rgba(255, 255, 255, 0.06),
            hover: rgba(255, 255, 255, 0.045),
            press: rgba(255, 255, 255, 0.03),
            stroke: rgba(255, 255, 255, 0.07),
            stroke_strong: rgba(255, 255, 255, 0.12),
            control: rgba(255, 255, 255, 0.06),
            selected: rgba(0x4c, 0xc2, 0xff, 0.15),
            upload: rgb(0x4fd18b),   // net
            download: rgb(0x46cff4), // cpu
            danger: rgb(0xff6a5c),
            warning: rgb(0xf4b446), // io
        }
    }

    /// 解析 `system` → OS 深色偏好（Windows AppsUseLightTheme）；否则 light/dark。
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Self::light(),
            ThemeMode::Dark => Self::dark(),
            ThemeMode::System => {
                if cvau_host::system_prefers_dark() {
                    Self::dark()
                } else {
                    Self::light()
                }
            }
        }
    }

    /// Dark 快速校对用：关键对比不塌（ink 亮于 window_bg 通道、accent 与 light 不同）。
    pub fn dark_contrast_ok(self) -> bool {
        self.ink.r + self.ink.g + self.ink.b
            > self.window_bg.r + self.window_bg.g + self.window_bg.b
            && self.stroke.a > 0.0
            && self.layer_strong.a > 0.0
    }

    pub fn token(self, key: SemanticToken) -> Rgba {
        match key {
            SemanticToken::Accent => self.accent,
            SemanticToken::Upload => self.upload,
            SemanticToken::Download => self.download,
            SemanticToken::Danger => self.danger,
            SemanticToken::Warning => self.warning,
        }
    }
}

fn rgba(r: u8, g: u8, b: u8, a: f32) -> Rgba {
    Rgba {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a,
    }
}

/// 动效档位时长（Argus token：`t-med` / `t-slow`）。
pub mod motion {
    pub const T_MED_MS: u64 = 167;
    pub const T_SLOW_MS: u64 = 250;
}

/// 圆角分级（Argus 代码约定；不在 theme.json 内）。
///
/// - **4** Fluent 按钮/控件
/// - **6** 卡片/行壳/导航项
/// - **8** 菜单/对话框（`radius_lg`）
pub mod radius {
    pub const CONTROL: f32 = 4.;
    pub const CARD: f32 = 6.;
    pub const LG: f32 = 8.;
}

/// Fluent 控件面（对齐 Argus `button_face` / `.btn` / `.btn.small`）。
pub mod control {
    /// `.btn` 高度。
    pub const HEIGHT: f32 = 32.;
    /// `.btn.small` 高度。
    pub const HEIGHT_SMALL: f32 = 24.;
    /// `.btn` 水平内边距。
    pub const PAD_X: f32 = 12.;
    /// `.btn.small` 水平内边距。
    pub const PAD_X_SMALL: f32 = 8.;
}

/// CVAU 侧栏宽度（产品选型；Argus 的 `deviceRailWidth`=248 是另一条轨）。
pub const NAV_RAIL_WIDTH: f32 = 176.;

/// 编译期嵌入的 `resources/theme.json`（与 Argus SoT 镜像）。
pub fn design() -> &'static Value {
    static DESIGN: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DESIGN.get_or_init(|| {
        serde_json::from_str(include_str!("../../../resources/theme.json"))
            .expect("product theme.json")
    })
}

/// `layout.<key>` → [`Pixels`]（Argus `theme::dimension`）。
pub fn dimension(key: &str) -> Pixels {
    let n = design()["layout"][key]
        .as_f64()
        .unwrap_or_else(|| panic!("missing layout token: {key}")) as f32;
    px(n)
}

/// 主题基础字号（theme.json `fontSize`，默认 13）。
pub fn base_font_size() -> f32 {
    design()["fontSize"].as_f64().unwrap_or(13.) as f32
}

/// 侧栏宽度 token（CVAU 常量，非 Argus layout 键）。
pub fn nav_rail_width() -> Pixels {
    px(NAV_RAIL_WIDTH)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_and_dark_differ_on_accent() {
        assert_ne!(Palette::light().accent, Palette::dark().accent);
        assert_eq!(SemanticToken::Upload.name(), "upload");
        assert_eq!(Palette::light().window_bg, rgb(0xf3f3f3));
        assert_eq!(Palette::light().upload, rgb(0x1f9d55));
        assert_eq!(Palette::dark().upload, rgb(0x4fd18b));
    }

    #[test]
    fn default_mode_is_light() {
        assert_eq!(ThemeMode::default(), ThemeMode::Light);
        // System 跟随 OS；显式 Light 仍为 Argus light。
        assert_eq!(
            Palette::for_mode(ThemeMode::Light).accent,
            Palette::light().accent
        );
    }

    #[test]
    fn dark_palette_keeps_contrast() {
        let d = Palette::dark();
        assert!(d.dark_contrast_ok());
        assert_ne!(d.window_bg, Palette::light().window_bg);
        assert_ne!(d.ink, Palette::light().ink);
        assert_ne!(d.accent, Palette::light().accent);
    }

    #[test]
    fn theme_mode_cycle_and_parse() {
        assert_eq!(ThemeMode::parse("LIGHT"), Some(ThemeMode::Light));
        assert_eq!(ThemeMode::Light.cycle(), ThemeMode::Dark);
        assert_eq!(ThemeMode::Dark.cycle(), ThemeMode::System);
        assert_eq!(ThemeMode::System.cycle(), ThemeMode::Light);
        assert_eq!(ThemeMode::System.as_str(), "system");
    }

    #[test]
    fn layout_dimensions_match_theme_json() {
        assert_eq!(f32::from(dimension("unit")), 16.);
        assert_eq!(f32::from(dimension("toolbarHeight")), 48.);
        assert_eq!(f32::from(dimension("vitalsHeight")), 128.);
        assert_eq!(base_font_size(), 13.);
        assert_eq!(f32::from(nav_rail_width()), NAV_RAIL_WIDTH);
        assert_eq!(radius::CONTROL, 4.);
        assert_eq!(radius::CARD, 6.);
        assert_eq!(radius::LG, 8.);
        assert_eq!(control::HEIGHT, 32.);
        assert_eq!(control::HEIGHT_SMALL, 24.);
    }
}
