//! 宿主数据源配置：真 Mihomo / stub / auto（探活失败则清晰 fallback）。

use std::env;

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

    pub fn is_stub(self) -> bool {
        matches!(self, Self::Stub | Self::FallbackStub)
    }
}

/// `Host` 启动配置。
#[derive(Debug, Clone)]
pub struct HostConfig {
    pub source: DataSourceKind,
    /// 例如 `http://127.0.0.1:9090`
    pub mihomo_url: String,
    pub mihomo_secret: Option<String>,
}

impl Default for HostConfig {
    fn default() -> Self {
        Self::from_env()
    }
}

impl HostConfig {
    pub fn stub_only() -> Self {
        Self {
            source: DataSourceKind::Stub,
            mihomo_url: "http://127.0.0.1:9090".into(),
            mihomo_secret: None,
        }
    }

    /// 环境变量：
    /// - `CVAU_DATA_SOURCE` = `auto` | `mihomo` | `stub`
    /// - `CVAU_MIHOMO_URL`（或 `MIHOMO_API`）默认 `http://127.0.0.1:9090`
    /// - `CVAU_MIHOMO_SECRET`（或 `MIHOMO_SECRET`）
    pub fn from_env() -> Self {
        let source = env::var("CVAU_DATA_SOURCE")
            .ok()
            .as_deref()
            .and_then(DataSourceKind::parse)
            .unwrap_or_default();
        let mihomo_url = env::var("CVAU_MIHOMO_URL")
            .or_else(|_| env::var("MIHOMO_API"))
            .unwrap_or_else(|_| "http://127.0.0.1:9090".into());
        let mihomo_secret = env::var("CVAU_MIHOMO_SECRET")
            .or_else(|_| env::var("MIHOMO_SECRET"))
            .ok()
            .filter(|s| !s.is_empty());
        Self {
            source,
            mihomo_url,
            mihomo_secret,
        }
    }

    /// 叠加 CLI：`--data-source` / `--mihomo-url` / `--mihomo-secret` / `--stub`。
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
                _ => i += 1,
            }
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
        ]);
        assert_eq!(c.source, DataSourceKind::Auto);
        assert_eq!(c.mihomo_url, "http://127.0.0.1:9097");
        assert_eq!(c.mihomo_secret.as_deref(), Some("s3cret"));
    }
}
