//! 主题：沿用 Argus `token` / `theme.json` 思路（D5）；废弃 `css_injection`。
//!
//! 数值对照本机 Argus clone：`resources/theme.json`（light/dark）。
//! **默认 light**（非暗色优先）。

use gpui::{rgb, Rgba};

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
}
