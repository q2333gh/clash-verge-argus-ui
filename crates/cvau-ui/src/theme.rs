//! 主题：沿用 Argus `token` / `theme.json` 思路（D5）；废弃 `css_injection`。

use gpui::{rgb, Rgba};

/// 主题模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    Light,
    Dark,
    #[default]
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
            Self::Dark => Self::Light,
            Self::Light => Self::System,
            Self::System => Self::Dark,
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
    pub stroke: Rgba,
    pub upload: Rgba,
    pub download: Rgba,
    pub danger: Rgba,
    pub warning: Rgba,
}

impl Palette {
    /// Argus light 语义色（upload≈net 绿，download≈cpu 青，accent 系统蓝）。
    pub fn light() -> Self {
        Self {
            accent: rgb(0x0067c0),
            on_accent: rgb(0xffffff),
            ink: rgb(0x1b1c22),
            ink_2: rgb(0x5b5f6d),
            ink_3: rgb(0x8e92a0),
            window_bg: rgb(0xf3f3f3),
            layer: rgba(255, 255, 255, 0.78),
            layer_strong: rgba(255, 255, 255, 0.92),
            hover: rgba(0, 0, 0, 0.04),
            stroke: rgba(0, 0, 0, 0.075),
            upload: rgb(0x1f9d55),
            download: rgb(0x0a8bbd),
            danger: rgb(0xc42b1c),
            warning: rgb(0xc27a00),
        }
    }

    pub fn dark() -> Self {
        Self {
            accent: rgb(0x4cc2ff),
            on_accent: rgb(0x00213b),
            ink: rgb(0xf1f2f6),
            ink_2: rgb(0xa9adbb),
            ink_3: rgb(0x6f7384),
            window_bg: rgb(0x202020),
            layer: rgba(255, 255, 255, 0.06),
            layer_strong: rgba(255, 255, 255, 0.1),
            hover: rgba(255, 255, 255, 0.045),
            stroke: rgba(255, 255, 255, 0.07),
            upload: rgb(0x3dd68c),
            download: rgb(0x4cc2ff),
            danger: rgb(0xff99a4),
            warning: rgb(0xf0c36a),
        }
    }

    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Self::light(),
            ThemeMode::Dark | ThemeMode::System => Self::dark(),
        }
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
    }

    #[test]
    fn theme_mode_cycle_and_parse() {
        assert_eq!(ThemeMode::parse("LIGHT"), Some(ThemeMode::Light));
        assert_eq!(ThemeMode::Dark.cycle(), ThemeMode::Light);
        assert_eq!(ThemeMode::Light.cycle(), ThemeMode::System);
        assert_eq!(ThemeMode::System.cycle(), ThemeMode::Dark);
        assert_eq!(ThemeMode::System.as_str(), "system");
    }
}
