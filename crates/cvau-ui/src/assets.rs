//! 侧栏真图标：嵌入 Lucide 取向 SVG（`resources/icons/`），经 GPUI `AssetSource` 供 `svg()` 着色。
//!
//! 加载时把 stroke-width 收成 Argus 界面线宽（1.875 @ 24 栅格），贴 light/dark 的 `currentColor`。

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

/// Argus 界面线宽：Lucide 默认 2 → 1.875。
const STROKE_WIDTH: &str = "1.875";

macro_rules! icon_bytes {
    ($file:literal) => {
        include_bytes!(concat!("../../../resources/icons/", $file))
    };
}

const ICONS: &[(&str, &[u8])] = &[
    ("icons/home.svg", icon_bytes!("home.svg")),
    ("icons/proxies.svg", icon_bytes!("proxies.svg")),
    ("icons/profiles.svg", icon_bytes!("profiles.svg")),
    ("icons/connections.svg", icon_bytes!("connections.svg")),
    ("icons/rules.svg", icon_bytes!("rules.svg")),
    ("icons/logs.svg", icon_bytes!("logs.svg")),
    ("icons/settings.svg", icon_bytes!("settings.svg")),
];

fn restyle(svg: &[u8]) -> Vec<u8> {
    String::from_utf8_lossy(svg)
        .replacen(
            "stroke-width=\"2\"",
            &format!("stroke-width=\"{STROKE_WIDTH}\""),
            1,
        )
        .into_bytes()
}

/// 嵌入式图标源（`Application::with_assets`）。
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        for (name, bytes) in ICONS {
            if path == *name {
                return Ok(Some(Cow::Owned(restyle(bytes))));
            }
        }
        Ok(None)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let prefix = path.trim_end_matches('/');
        Ok(ICONS
            .iter()
            .map(|(name, _)| SharedString::from(*name))
            .filter(|name| prefix.is_empty() || name.starts_with(prefix))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_all_sidebar_icons() {
        let a = Assets;
        for (name, _) in ICONS {
            let bytes = a.load(name).unwrap().expect("icon present");
            let s = String::from_utf8_lossy(&bytes);
            assert!(s.contains("svg"), "{name}");
            assert!(
                s.contains(&format!("stroke-width=\"{STROKE_WIDTH}\"")),
                "{name}"
            );
        }
        assert!(a.load("icons/missing.svg").unwrap().is_none());
    }
}
