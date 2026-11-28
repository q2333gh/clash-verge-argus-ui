//! 主题占位：沿用 Argus `token` / `theme.json`（D5）；废弃 `css_injection`。

/// 主题模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    Light,
    Dark,
    #[default]
    System,
}

/// 语义色 token 键（后续从 Argus theme.json 对齐填充）。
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
