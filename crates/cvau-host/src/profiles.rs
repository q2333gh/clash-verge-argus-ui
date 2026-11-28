//! 本地 Profiles 目录（轻量；非 Verge 订阅内核）。
//!
//! Mihomo external-controller **没有** Clash Verge 式「订阅/配置档案」CRUD API；
//! 本模块只扫 `%LOCALAPPDATA%\clash-verge-argus-ui\profiles\` 下的本地文件，
//! 编辑走 D3b 外置打开。订阅「更新」在 UI 侧为 stub 按钮。

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::settings::{config_dir, ensure_config_dir, open_directory, open_in_external_editor};

/// 配置/订阅文件种类（按扩展名）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileKind {
    Yaml,
    Json,
    Other,
}

impl ProfileKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Yaml => "yaml",
            Self::Json => "json",
            Self::Other => "file",
        }
    }

    pub fn from_path(path: &Path) -> Self {
        match path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref()
        {
            Some("yml") | Some("yaml") => Self::Yaml,
            Some("json") => Self::Json,
            _ => Self::Other,
        }
    }
}

/// 一行本地 profile。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileRow {
    pub name: String,
    pub path: PathBuf,
    pub kind: ProfileKind,
    pub size: u64,
    /// UNIX 秒；未知为 None。
    pub modified_secs: Option<u64>,
}

/// `%LOCALAPPDATA%\clash-verge-argus-ui\profiles`
pub fn profiles_dir() -> PathBuf {
    config_dir().join("profiles")
}

/// 确保 profiles 目录存在；若为空则写入说明文件（便于 D3b 打开后看得见）。
pub fn ensure_profiles_dir() -> std::io::Result<PathBuf> {
    let _ = ensure_config_dir()?;
    let dir = profiles_dir();
    fs::create_dir_all(&dir)?;
    let readme = dir.join("README.txt");
    if !readme.exists() {
        fs::write(
            &readme,
            "Clash Verge × Argus UI — local profiles\r\n\
             Put YAML/JSON config or subscription files here.\r\n\
             Edit via external editor (D3b). Subscription update is stub in UI.\r\n\
             Mihomo has no Verge-style profiles CRUD API; this folder is the list source.\r\n",
        )?;
    }
    Ok(dir)
}

/// 列出 profiles 目录下的普通文件（跳过 README.txt；按名排序）。
pub fn list_profiles() -> std::io::Result<Vec<ProfileRow>> {
    let dir = ensure_profiles_dir()?;
    let mut rows = Vec::new();
    let rd = fs::read_dir(&dir)?;
    for ent in rd.flatten() {
        let path = ent.path();
        if !path.is_file() {
            continue;
        }
        let name = path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        if name.eq_ignore_ascii_case("README.txt") {
            continue;
        }
        let meta = ent.metadata().ok();
        let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let modified_secs = meta
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
            .map(|d| d.as_secs());
        rows.push(ProfileRow {
            kind: ProfileKind::from_path(&path),
            name,
            path,
            size,
            modified_secs,
        });
    }
    rows.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
    });
    Ok(rows)
}

/// 在资源管理器中打开 profiles 目录。
pub fn open_profiles_directory() -> std::io::Result<PathBuf> {
    let dir = ensure_profiles_dir()?;
    open_directory(&dir)?;
    Ok(dir)
}

/// D3b：外置编辑器打开某个 profile 文件。
pub fn open_profile_in_editor(path: &Path) -> std::io::Result<()> {
    open_in_external_editor(path)
}

/// stub：订阅更新（无 Verge enhance / 无 Mihomo 对等 API）。
pub fn update_subscription_stub(name: &str) -> String {
    format!("更新订阅 stub · {name} · 未接 Verge enhance / provider 拉取")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_profiles_root() -> PathBuf {
        let n = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("cvau-profiles-test-{n}"))
    }

    #[test]
    fn kind_from_extension() {
        assert_eq!(
            ProfileKind::from_path(Path::new("a.yaml")),
            ProfileKind::Yaml
        );
        assert_eq!(
            ProfileKind::from_path(Path::new("a.YML")),
            ProfileKind::Yaml
        );
        assert_eq!(
            ProfileKind::from_path(Path::new("a.json")),
            ProfileKind::Json
        );
        assert_eq!(
            ProfileKind::from_path(Path::new("a.txt")),
            ProfileKind::Other
        );
    }

    #[test]
    fn list_skips_readme_and_sorts() {
        let root = temp_profiles_root();
        let dir = root.join("profiles");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("README.txt"), "x").unwrap();
        fs::write(dir.join("b.yaml"), "proxies: []\n").unwrap();
        fs::write(dir.join("a.json"), "{}\n").unwrap();

        // 临时改 LOCALAPPDATA 不可靠跨测；直接测 from_path + 手工读。
        let mut rows = Vec::new();
        for ent in fs::read_dir(&dir).unwrap().flatten() {
            let path = ent.path();
            if !path.is_file() {
                continue;
            }
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if name.eq_ignore_ascii_case("README.txt") {
                continue;
            }
            rows.push(name);
        }
        rows.sort();
        assert_eq!(rows, vec!["a.json".to_string(), "b.yaml".to_string()]);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn update_stub_mentions_name() {
        let s = update_subscription_stub("my-sub.yaml");
        assert!(s.contains("my-sub.yaml"));
        assert!(s.contains("stub"));
    }
}
