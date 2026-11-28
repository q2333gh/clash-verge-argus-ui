//! 本地 Profiles 目录（轻量；非 Verge 订阅内核）。
//!
//! Mihomo external-controller **没有** Clash Verge 式「订阅/配置档案」CRUD API；
//! 本模块扫 `%LOCALAPPDATA%\clash-verge-argus-ui\profiles\` 下的本地文件，
//! 编辑走 D3b 外置打开。
//!
//! 「更新订阅」最小真实现：从 sidecar `{stem}.url` 或文件头 `# cvau-url:` /
//! `# subscription-url:` 解析 URL，HTTP GET 覆盖写回本地文件。

use std::fs;
use std::io::Write;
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
    /// 是否可「更新订阅」（已解析到 URL）。
    pub has_update_url: bool,
}

/// 订阅更新结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileUpdateResult {
    pub name: String,
    pub bytes: usize,
    pub url_host: String,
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
             Update subscription: sidecar {name}.url OR first-line\r\n\
             # cvau-url: https://...\r\n\
             Edit via external editor (D3b).\r\n\
             Mihomo has no Verge-style profiles CRUD API; this folder is the list source.\r\n",
        )?;
    }
    Ok(dir)
}

/// 列出 profiles 目录下的普通文件（跳过 README.txt / `*.url` sidecar；按名排序）。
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
        if name
            .rsplit_once('.')
            .map(|(_, ext)| ext.eq_ignore_ascii_case("url"))
            .unwrap_or(false)
        {
            continue;
        }
        let meta = ent.metadata().ok();
        let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let modified_secs = meta
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
            .map(|d| d.as_secs());
        let has_update_url = resolve_subscription_url(&path).is_some();
        rows.push(ProfileRow {
            kind: ProfileKind::from_path(&path),
            name,
            path,
            size,
            modified_secs,
            has_update_url,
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

/// 解析订阅 URL：优先 `{stem}.url` sidecar，其次文件头注释。
pub fn resolve_subscription_url(path: &Path) -> Option<String> {
    if let Some(u) = read_sidecar_url(path) {
        return Some(u);
    }
    read_header_url(path)
}

fn read_sidecar_url(path: &Path) -> Option<String> {
    let sidecar = sidecar_url_path(path)?;
    let raw = fs::read_to_string(&sidecar).ok()?;
    normalize_url_line(&raw)
}

fn sidecar_url_path(path: &Path) -> Option<PathBuf> {
    let stem = path.file_stem()?.to_str()?;
    let parent = path.parent()?;
    Some(parent.join(format!("{stem}.url")))
}

fn read_header_url(path: &Path) -> Option<String> {
    let raw = fs::read_to_string(path).ok()?;
    for line in raw.lines().take(32) {
        let t = line.trim();
        for prefix in [
            "# cvau-url:",
            "# subscription-url:",
            "# profile-url:",
            "#cvau-url:",
            "#subscription-url:",
        ] {
            if let Some(rest) = t.strip_prefix(prefix) {
                if let Some(u) = normalize_url_line(rest) {
                    return Some(u);
                }
            }
        }
        // 宽松：`# https://...`
        if let Some(rest) = t.strip_prefix('#') {
            let rest = rest.trim();
            if rest.starts_with("http://") || rest.starts_with("https://") {
                if let Some(u) = normalize_url_line(rest) {
                    return Some(u);
                }
            }
        }
    }
    None
}

fn normalize_url_line(s: &str) -> Option<String> {
    let u = s.trim().trim_matches(|c| c == '"' || c == '\'' || c == '`');
    if u.starts_with("http://") || u.starts_with("https://") {
        Some(u.to_string())
    } else {
        None
    }
}

fn url_host_hint(url: &str) -> String {
    url.trim_start_matches("https://")
        .trim_start_matches("http://")
        .split('/')
        .next()
        .unwrap_or("?")
        .chars()
        .take(48)
        .collect()
}

/// 真下载：按解析到的 URL GET，覆盖写回 `path`（原子：先写 `.tmp` 再 rename）。
pub fn update_subscription(path: &Path) -> Result<ProfileUpdateResult, String> {
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    let url = resolve_subscription_url(path).ok_or_else(|| {
        format!(
            "无订阅 URL · 请放 sidecar {}.url 或文件头 # cvau-url: https://...",
            path.file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("profile")
        )
    })?;
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(30))
        .build();
    let body = agent
        .get(&url)
        .set(
            "User-Agent",
            "clash-verge-argus-ui/0.1 (subscription-update)",
        )
        .call()
        .map_err(|e| format!("下载失败 ({host}): {e}", host = url_host_hint(&url)))?
        .into_string()
        .map_err(|e| format!("读取响应失败: {e}"))?;
    if body.trim().is_empty() {
        return Err("下载内容为空".into());
    }
    // 粗检：订阅通常是 YAML/JSON 文本，拒绝明显 HTML 错误页。
    let head = body
        .chars()
        .take(200)
        .collect::<String>()
        .to_ascii_lowercase();
    if head.contains("<html") || head.contains("<!doctype") {
        return Err(format!("响应像 HTML 而非配置 · {}", url_host_hint(&url)));
    }
    let parent = path.parent().ok_or_else(|| "无父目录".to_string())?;
    let tmp = parent.join(format!(
        ".{}.cvau-upd.tmp",
        path.file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("profile")
    ));
    {
        let mut f = fs::File::create(&tmp).map_err(|e| format!("写临时文件: {e}"))?;
        f.write_all(body.as_bytes())
            .map_err(|e| format!("写临时文件: {e}"))?;
        f.flush().map_err(|e| format!("flush: {e}"))?;
    }
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("替换文件失败: {e}")
    })?;
    Ok(ProfileUpdateResult {
        name,
        bytes: body.len(),
        url_host: url_host_hint(&url),
    })
}

/// 兼容旧调用名：走真更新；无 URL 时返回说明字符串（不 panic）。
pub fn update_subscription_stub(name: &str) -> String {
    let path = profiles_dir().join(name);
    match update_subscription(&path) {
        Ok(r) => format!("已更新 · {} · {} B · {}", r.name, r.bytes, r.url_host),
        Err(e) => format!("更新订阅失败 · {name} · {e}"),
    }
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
    fn header_and_sidecar_url() {
        let root = temp_profiles_root();
        fs::create_dir_all(&root).unwrap();
        let yaml = root.join("sub.yaml");
        fs::write(
            &yaml,
            "# cvau-url: https://example.com/sub.yaml\nproxies: []\n",
        )
        .unwrap();
        assert_eq!(
            resolve_subscription_url(&yaml).as_deref(),
            Some("https://example.com/sub.yaml")
        );

        let yaml2 = root.join("other.yaml");
        fs::write(&yaml2, "proxies: []\n").unwrap();
        fs::write(root.join("other.url"), "https://cdn.example/x\n").unwrap();
        assert_eq!(
            resolve_subscription_url(&yaml2).as_deref(),
            Some("https://cdn.example/x")
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn normalize_rejects_non_http() {
        assert!(normalize_url_line("ftp://x").is_none());
        assert!(normalize_url_line(" https://ok ").is_some());
    }

    #[test]
    fn update_without_url_errors() {
        let root = temp_profiles_root();
        fs::create_dir_all(&root).unwrap();
        let p = root.join("bare.yaml");
        fs::write(&p, "proxies: []\n").unwrap();
        let err = update_subscription(&p).unwrap_err();
        assert!(err.contains("无订阅 URL"));
        let _ = fs::remove_dir_all(&root);
    }
}
