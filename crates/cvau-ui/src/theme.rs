//! 主题：沿用 Argus `token` / `theme.json` 思路（D5）；废弃 `css_injection`。
//!
//! 数值对照本机 Argus clone：`resources/theme.json`（light/dark）。
//! **默认 light**（非暗色优先）。
//!
//! 布局尺寸经 [`design`] / [`dimension`] 读 `layout.*`；色板经 [`token`] /
//! [`parse_color`] 从同文件 light/dark 解析（不再硬编码 hex）。
//! 圆角/控件面与 Argus Fluent 约定对齐（r4 控件、r6 卡片、r8 飞层），见 [`radius`] / [`control`]。

use gpui::{div, px, rgb, Div, Pixels, Rgba, Styled};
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

/// 运行时调色板（色值从 `resources/theme.json` light/dark 解析）。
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
    pub stroke: Rgba,
    /// Fluent `--stroke-strong`（底边 / 强调描边）。
    pub stroke_strong: Rgba,
    pub control: Rgba,
    /// 选中行：accent @ 15%（Argus `table_active`）。
    pub selected: Rgba,
    pub upload: Rgba,
    pub download: Rgba,
    pub danger: Rgba,
    pub warning: Rgba,
    /// 叠在 1px stroke 底边之上，合成 `--stroke-strong` 观感（Argus `control_edge`）。
    pub control_edge: Rgba,
}

impl Palette {
    /// Argus light：从 theme.json `light` 解析。
    pub fn light() -> Self {
        Self::from_mode(false)
    }

    /// Argus dark：从 theme.json `dark` 解析。
    pub fn dark() -> Self {
        Self::from_mode(true)
    }

    fn from_mode(dark: bool) -> Self {
        let accent = token("accent", dark);
        Self {
            accent,
            on_accent: token("on-accent", dark),
            ink: token("ink", dark),
            ink_2: token("ink-2", dark),
            ink_3: token("ink-3", dark),
            window_bg: token("window-bg", dark),
            layer: token("layer", dark),
            layer_strong: token("layer-strong", dark),
            hover: token("hover", dark),
            stroke: token("stroke", dark),
            stroke_strong: token("stroke-strong", dark),
            control: token("control", dark),
            selected: with_alpha(accent, 0.15),
            upload: token("net", dark),
            download: token("cpu", dark),
            danger: token("danger", dark),
            warning: token("io", dark),
            control_edge: remainder(token("stroke", dark), token("stroke-strong", dark)),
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
            && self.stroke_strong.a > self.stroke.a
            && self.control_edge.a > 0.0
    }
}

/// Fluent 控件底边强化条（对齐 Argus `widgets::control_edge`）。
///
/// 父级需 `.relative()`；叠在 1px `border` 底边之上。
pub fn control_edge(p: &Palette) -> Div {
    div()
        .absolute()
        .left(px(3.))
        .right(px(3.))
        .bottom(px(-1.))
        .h(px(1.))
        .bg(p.control_edge)
}

/// `name` over `under` 的剩余 alpha：两色同通道、不同透明度时合成 stroke-strong。
fn remainder(under: Rgba, over: Rgba) -> Rgba {
    Rgba {
        a: 1. - (1. - over.a) / (1. - under.a).max(1e-6),
        ..over
    }
}

fn with_alpha(c: Rgba, a: f32) -> Rgba {
    Rgba { a, ..c }
}

/// theme.json 色值：`#rrggbb` 或 `rgb(r g b / a)`。
pub fn parse_color(css: &str) -> Rgba {
    if let Some(hex) = css.strip_prefix('#') {
        return rgb(u32::from_str_radix(hex, 16).expect("theme hex color"));
    }
    let components = css
        .strip_prefix("rgb(")
        .and_then(|s| s.strip_suffix(')'))
        .expect("theme RGB color")
        .split_whitespace()
        .filter(|p| *p != "/")
        .map(|p| p.parse::<f32>().expect("theme color component"))
        .collect::<Vec<_>>();
    Rgba {
        r: components[0] / 255.,
        g: components[1] / 255.,
        b: components[2] / 255.,
        a: components.get(3).copied().unwrap_or(1.),
    }
}

/// 当前模式的语义色 token（缺 dark 键时回退 light）。
pub fn token(name: &str, dark: bool) -> Rgba {
    let design = design();
    let css = design[if dark { "dark" } else { "light" }][name]
        .as_str()
        .or_else(|| design["light"][name].as_str())
        .unwrap_or_else(|| panic!("theme token: {name}"));
    parse_color(css)
}

/// 圆角分级（Argus 代码约定；不在 theme.json 内）。
///
/// - **4** Fluent 按钮/控件
/// - **6** 卡片/行壳/导航项
/// - **8** 飞层/菜单/对话框（`radius_lg`）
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

/// 编译期嵌入的 `resources/theme.json`（与 Argus SoT 对齐）。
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

/// `fontSize`（pt 语义；Argus 正文 13）。
pub fn font_size() -> f32 {
    design()["fontSize"].as_f64().unwrap_or(13.) as f32
}

/// `lineHeight` 倍数（Argus 1.4）。
pub fn line_height_factor() -> f32 {
    design()["lineHeight"].as_f64().unwrap_or(1.4) as f32
}

/// `fonts.sans[0]` — 界面主字体。
pub fn font_sans() -> &'static str {
    design()["fonts"]["sans"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(|v| v.as_str())
        .unwrap_or("Segoe UI Variable Text")
}

/// `fonts.mono[0]` — 等宽（日志 / 调试）。
pub fn font_mono() -> &'static str {
    design()["fonts"]["mono"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(|v| v.as_str())
        .unwrap_or("Cascadia Mono")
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
        assert_eq!(Palette::light().window_bg, parse_color("#f3f3f3"));
        assert_eq!(Palette::light().upload, parse_color("#1f9d55"));
        assert_eq!(Palette::dark().upload, parse_color("#4fd18b"));
    }

    #[test]
    fn palette_matches_theme_json_tokens() {
        let light = Palette::light();
        assert_eq!(light.accent, token("accent", false));
        assert_eq!(light.ink, token("ink", false));
        assert_eq!(light.stroke_strong, token("stroke-strong", false));
        assert_eq!(light.download, token("cpu", false));
        let dark = Palette::dark();
        assert_eq!(dark.accent, token("accent", true));
        assert_eq!(dark.danger, token("danger", true));
        assert!(dark.control_edge.a > 0.0);
        assert!(dark.stroke_strong.a > dark.stroke.a);
    }

    #[test]
    fn parse_color_hex_and_rgb() {
        assert_eq!(parse_color("#0067c0"), rgb(0x0067c0));
        let layer = parse_color("rgb(255 255 255 / 0.5)");
        assert!((layer.r - 1.0).abs() < 1e-6);
        assert!((layer.a - 0.5).abs() < 1e-6);
    }

    #[test]
    fn theme_mode_as_str_roundtrip() {
        for m in [ThemeMode::Light, ThemeMode::Dark, ThemeMode::System] {
            assert_eq!(ThemeMode::parse(m.as_str()), Some(m));
        }
        assert_eq!(ThemeMode::parse("nope"), None);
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
        assert_eq!(font_size(), 13.);
        assert!((line_height_factor() - 1.4).abs() < 1e-6);
        assert_eq!(font_sans(), "Segoe UI Variable Text");
        assert_eq!(font_mono(), "Cascadia Mono");
        assert_eq!(f32::from(nav_rail_width()), NAV_RAIL_WIDTH);
        assert_eq!(radius::CONTROL, 4.);
        assert_eq!(radius::CARD, 6.);
        assert_eq!(radius::LG, 8.);
        assert_eq!(control::HEIGHT, 32.);
        assert_eq!(control::HEIGHT_SMALL, 24.);
        assert_eq!(control::PAD_X, 12.);
        assert_eq!(control::PAD_X_SMALL, 8.);
    }

    #[test]
    #[should_panic(expected = "missing layout token")]
    fn dimension_panics_on_missing_key() {
        let _ = dimension("nope");
    }

    #[test]
    fn control_edge_element_builds() {
        let _: Div = control_edge(&Palette::light());
    }
}
