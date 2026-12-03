//! 本地持久化设置（`settings.json`）与配置目录。
//!
//! # 优先级（高 → 低）
//!
//! 1. **CLI**：`--stub` / `--data-source` / `--mihomo-url` / `--mihomo-secret`
//! 2. **环境变量**：`CVAU_*`（及 `MIHOMO_API` / `MIHOMO_SECRET` 别名）
//! 3. **`settings.json`**（本模块读写）
//! 4. **内置默认**：`auto` · `http://127.0.0.1:9090` · theme `light`
//!
//! CLI / env **不写回** json；Settings UI 改动只持久化到 json。
//! 进程内生效值 = 上述合并结果（见 [`crate::HostConfig::resolve`]）。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::config::DataSourceKind;

/// 可序列化的用户偏好（落盘字段）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSettings {
    /// `light` | `dark` | `system`
    #[serde(default = "default_theme")]
    pub theme: String,
    /// `system` | `zh-CN` | `en`
    #[serde(default = "default_locale")]
    pub locale: String,
    /// `auto` | `mihomo` | `stub`
    #[serde(default = "default_data_source")]
    pub data_source: String,
    #[serde(default = "default_mihomo_url")]
    pub mihomo_url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mihomo_secret: Option<String>,
    /// D4c：Home 是否显示简单卡片区（默认关 = 仅概况数字 + 主工作区）。
    #[serde(default)]
    pub home_show_cards: bool,
    /// 开发用 Debug overlay（regions 计数、stub 指示、技术文案）；默认关。
    #[serde(default)]
    pub debug_overlay: bool,
    /// 是否启用 Windows 系统代理（WinINET）；失败时 UI 状态条报错，不静默。
    #[serde(default)]
    pub system_proxy: bool,
    /// Profiles 定时刷新订阅间隔（秒）。`0` = 关闭；常见 3600 / 21600 / 86400。
    #[serde(default)]
    pub profile_auto_refresh_secs: u64,
    /// 当前启用的 profile 文件名（`profiles/` 下相对名）；无则 None。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_profile: Option<String>,
    /// 首次引导是否已完成（欢迎层 / 本机安装助手）。
    #[serde(default)]
    pub first_run_completed: bool,
}

fn default_theme() -> String {
    "light".into()
}

fn default_locale() -> String {
    "system".into()
}

fn default_data_source() -> String {
    "auto".into()
}

fn default_mihomo_url() -> String {
    "http://127.0.0.1:9090".into()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: default_theme(),
            locale: default_locale(),
            data_source: default_data_source(),
            mihomo_url: default_mihomo_url(),
            mihomo_secret: None,
            home_show_cards: false,
            debug_overlay: false,
            system_proxy: false,
            profile_auto_refresh_secs: 0,
            active_profile: None,
            first_run_completed: false,
        }
    }
}

impl AppSettings {
    pub fn data_source_kind(&self) -> DataSourceKind {
        DataSourceKind::parse(&self.data_source).unwrap_or_default()
    }

    pub fn set_data_source_kind(&mut self, kind: DataSourceKind) {
        self.data_source = kind.as_str().to_string();
    }

    /// 规范化 theme / locale 字段。
    pub fn normalize(&mut self) {
        let t = self.theme.trim().to_ascii_lowercase();
        self.theme = match t.as_str() {
            "light" | "dark" | "system" => t,
            _ => default_theme(),
        };
        let loc = self.locale.trim();
        self.locale = match loc {
            "system" | "auto" => "system".into(),
            "zh-CN" | "zh" | "zh_CN" | "zh-Hans" => "zh-CN".into(),
            "en" | "en-US" | "en_US" => "en".into(),
            _ => default_locale(),
        };
        if DataSourceKind::parse(&self.data_source).is_none() {
            self.data_source = default_data_source();
        }
        if self.mihomo_url.trim().is_empty() {
            self.mihomo_url = default_mihomo_url();
        }
        if let Some(s) = &self.mihomo_secret {
            if s.is_empty() {
                self.mihomo_secret = None;
            }
        }
        if let Some(p) = &self.active_profile {
            let t = p.trim();
            if t.is_empty() {
                self.active_profile = None;
            } else if t != p.as_str() {
                self.active_profile = Some(t.to_string());
            }
        }
    }
}

/// 当前启用 profile 文件名（settings.json）。
pub fn active_profile_name() -> Option<String> {
    load_settings().active_profile.filter(|s| !s.is_empty())
}

/// 写入当前启用 profile；`None` 清空。
pub fn set_active_profile_name(name: Option<&str>) -> std::io::Result<()> {
    let mut s = load_settings();
    s.active_profile = name
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| t.to_string());
    save_settings(&s)?;
    Ok(())
}

/// `%LOCALAPPDATA%\clash-verge-argus-ui`（无 LOCALAPPDATA 时回退到当前目录下 `.cvau`）。
pub fn config_dir() -> PathBuf {
    if let Ok(base) = std::env::var("LOCALAPPDATA") {
        PathBuf::from(base).join("clash-verge-argus-ui")
    } else {
        PathBuf::from(".cvau")
    }
}

pub fn settings_path() -> PathBuf {
    config_dir().join("settings.json")
}

/// 确保配置目录存在。
pub fn ensure_config_dir() -> std::io::Result<PathBuf> {
    let dir = config_dir();
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// 读取 `settings.json`；缺失或损坏时返回默认并（尽量）不 panic。
pub fn load_settings() -> AppSettings {
    let path = settings_path();
    load_settings_from(&path)
}

pub fn load_settings_from(path: &Path) -> AppSettings {
    match fs::read_to_string(path) {
        Ok(raw) => {
            // PowerShell Set-Content -Encoding UTF8 常带 BOM；剥掉再解析。
            let raw = raw.trim_start_matches('\u{feff}');
            // 旧版 settings.json 无此字段 → 视为已完成，避免升级弹欢迎。
            let legacy_has_no_first_run = !raw.contains("first_run_completed");
            match serde_json::from_str::<AppSettings>(raw) {
                Ok(mut s) => {
                    if legacy_has_no_first_run {
                        s.first_run_completed = true;
                    }
                    s.normalize();
                    s
                }
                Err(_) => AppSettings::default(),
            }
        }
        Err(_) => AppSettings::default(),
    }
}

/// 无 settings 文件，或 `first_run_completed == false` 时显示首次引导。
pub fn should_show_first_run() -> bool {
    let path = settings_path();
    if !path.exists() {
        return true;
    }
    !load_settings_from(&path).first_run_completed
}

/// 标记首次引导完成并落盘（保留其它字段）。
pub fn mark_first_run_completed() -> std::io::Result<PathBuf> {
    let mut s = load_settings();
    s.first_run_completed = true;
    save_settings(&s)
}

/// 原子性较差的整文件写入（P2 壳足够）；先写临时文件再 rename。
pub fn save_settings(settings: &AppSettings) -> std::io::Result<PathBuf> {
    let path = settings_path();
    save_settings_to(&path, settings)?;
    Ok(path)
}

pub fn save_settings_to(path: &Path, settings: &AppSettings) -> std::io::Result<()> {
    let mut s = settings.clone();
    s.normalize();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(&s)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

/// D3b：用系统关联打开文件（外置编辑器）。
pub fn open_in_external_editor(path: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        // `start "" <path>` — 空标题避免把路径当成窗口标题。
        Command::new("cmd")
            .args(["/C", "start", "", &path.to_string_lossy()])
            .spawn()?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "open_in_external_editor is Windows-only",
        ))
    }
}

/// D3b：在资源管理器中打开目录。
pub fn open_config_directory() -> std::io::Result<()> {
    let dir = ensure_config_dir()?;
    open_directory(&dir)
}

pub fn open_directory(path: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        Command::new("explorer").arg(path).spawn()?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "open_directory is Windows-only",
        ))
    }
}

/// 确保 settings.json 存在（缺则写默认），再交给外置编辑器。
pub fn open_settings_in_editor() -> std::io::Result<PathBuf> {
    let path = settings_path();
    if !path.exists() {
        save_settings(&AppSettings::default())?;
    }
    open_in_external_editor(&path)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_settings_path() -> PathBuf {
        let n = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("cvau-settings-test-{n}.json"))
    }

    #[test]
    fn roundtrip_settings_json() {
        let path = temp_settings_path();
        let mut s = AppSettings {
            theme: "light".into(),
            mihomo_url: "http://127.0.0.1:9097".into(),
            mihomo_secret: Some("tok".into()),
            ..Default::default()
        };
        s.set_data_source_kind(DataSourceKind::Stub);
        save_settings_to(&path, &s).expect("save");
        let loaded = load_settings_from(&path);
        assert_eq!(loaded.theme, "light");
        assert_eq!(loaded.data_source_kind(), DataSourceKind::Stub);
        assert_eq!(loaded.mihomo_url, "http://127.0.0.1:9097");
        assert_eq!(loaded.mihomo_secret.as_deref(), Some("tok"));
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn normalize_bad_theme() {
        let mut s = AppSettings {
            theme: "neon".into(),
            ..Default::default()
        };
        s.normalize();
        assert_eq!(s.theme, "light");
    }

    #[test]
    fn default_theme_is_light() {
        assert_eq!(AppSettings::default().theme, "light");
    }

    #[test]
    fn default_debug_overlay_off() {
        assert!(!AppSettings::default().debug_overlay);
    }

    #[test]
    fn missing_file_yields_defaults() {
        let path = std::env::temp_dir().join("cvau-settings-missing-never.json");
        let _ = fs::remove_file(&path);
        let s = load_settings_from(&path);
        assert_eq!(s, AppSettings::default());
    }

    #[test]
    fn load_strips_utf8_bom() {
        let path = temp_settings_path();
        let body = "\u{feff}{\"theme\":\"dark\",\"active_profile\":\"a.yaml\"}\n";
        fs::write(&path, body).unwrap();
        let s = load_settings_from(&path);
        assert_eq!(s.theme, "dark");
        assert_eq!(s.active_profile.as_deref(), Some("a.yaml"));
        // 旧文件无 first_run_completed → 视为已完成
        assert!(s.first_run_completed);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn explicit_first_run_false_preserved() {
        let path = temp_settings_path();
        fs::write(&path, r#"{"theme":"light","first_run_completed":false}"#).unwrap();
        let s = load_settings_from(&path);
        assert!(!s.first_run_completed);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn default_first_run_not_completed() {
        assert!(!AppSettings::default().first_run_completed);
    }

    #[test]
    fn normalize_locale_url_secret_and_source() {
        let mut s = AppSettings {
            locale: "zh_CN".into(),
            mihomo_url: "   ".into(),
            mihomo_secret: Some(String::new()),
            data_source: "bogus".into(),
            active_profile: Some("  ".into()),
            ..Default::default()
        };
        s.normalize();
        assert_eq!(s.locale, "zh-CN");
        assert_eq!(s.mihomo_url, "http://127.0.0.1:9090");
        assert!(s.mihomo_secret.is_none());
        assert_eq!(s.data_source, "auto");
        assert!(s.active_profile.is_none());
        s.locale = "en_US".into();
        s.normalize();
        assert_eq!(s.locale, "en");
    }
}
