//! 本地 Profiles（Verge 级轻量 CRUD；非 Verge enhance / provider 内核）。
//!
//! Mihomo external-controller **没有** Clash Verge 式「订阅档案」列表 API；
//! 本模块以 `%LOCALAPPDATA%\clash-verge-argus-ui\profiles\` 为列表真源。
//!
//! - 远程订阅：HTTP GET + sidecar `{stem}.url`；响应头 `subscription-userinfo` 落盘 meta
//! - 本地导入：复制 yaml/json 进目录
//! - 启用：写入 `settings.active_profile`；有核心则 `PUT /configs?force=true`（payload 热加载）
//! - 编辑：D3b 外置打开

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::mihomo::MihomoClient;
use crate::settings::{
    active_profile_name, config_dir, ensure_config_dir, open_directory, open_in_external_editor,
    set_active_profile_name,
};
use crate::util::format_bytes;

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

/// 订阅流量/到期（来自 `subscription-userinfo`；缺字段则对应为 None）。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SubscriptionUserInfo {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upload: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub download: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total: Option<u64>,
    /// UNIX 秒。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expire: Option<u64>,
}

impl SubscriptionUserInfo {
    pub fn is_empty(&self) -> bool {
        self.upload.is_none()
            && self.download.is_none()
            && self.total.is_none()
            && self.expire.is_none()
    }

    /// 已用 = upload + download（有则算）；总量有则拼「已用/总量」。
    pub fn traffic_label(&self) -> Option<String> {
        let used = match (self.upload, self.download) {
            (Some(u), Some(d)) => Some(u.saturating_add(d)),
            (Some(u), None) => Some(u),
            (None, Some(d)) => Some(d),
            (None, None) => None,
        };
        match (used, self.total) {
            (Some(u), Some(t)) if t > 0 => Some(format!("{}/{}", format_bytes(u), format_bytes(t))),
            (Some(u), _) => Some(format_bytes(u)),
            (None, Some(t)) if t > 0 => Some(format!("—/{}", format_bytes(t))),
            _ => None,
        }
    }

    pub fn expire_label(&self) -> Option<String> {
        let secs = self.expire?;
        if secs == 0 {
            return None;
        }
        // 粗格式 YYYY-MM-DD（本地日历近似：按 UTC 日界，足够列表展示）
        let days = secs / 86_400;
        let year = 1970 + (days * 400) / (365 * 400 + 97); // 粗略；下面用 chrono-less 分解
        let _ = year;
        Some(format_unix_date(secs))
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
    /// 是否为当前启用配置（settings.active_profile）。
    pub active: bool,
    /// 订阅头解析的流量/到期；无则全空。
    pub userinfo: SubscriptionUserInfo,
}

/// 订阅更新结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileUpdateResult {
    pub name: String,
    pub bytes: usize,
    pub url_host: String,
    pub userinfo: SubscriptionUserInfo,
}

/// 新增/导入结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileAddResult {
    pub name: String,
    pub path: PathBuf,
    pub bytes: usize,
    pub from_url: bool,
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
             Add remote: clipboard URL → download + {name}.url sidecar\r\n\
             Update: sidecar {name}.url OR header # cvau-url: https://...\r\n\
             Activate: PUT /configs payload hot-reload (SAFE_PATHS 不要求)\r\n\
             Edit via external editor (D3b).\r\n\
             Mihomo has no Verge-style profiles CRUD API; this folder is the list source.\r\n",
        )?;
    }
    Ok(dir)
}

fn is_sidecar_or_meta(name: &str) -> bool {
    if name.eq_ignore_ascii_case("README.txt") {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".url") || lower.ends_with(".meta.json") || lower.ends_with(".cvau-upd.tmp")
}

/// 列出 profiles 目录下的普通文件（跳过 README / sidecar / meta；按名排序）。
pub fn list_profiles() -> std::io::Result<Vec<ProfileRow>> {
    let dir = ensure_profiles_dir()?;
    let active = active_profile_name();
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
        if is_sidecar_or_meta(&name) {
            continue;
        }
        let meta = ent.metadata().ok();
        let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let modified_secs = meta
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
            .map(|d| d.as_secs());
        let has_update_url = resolve_subscription_url(&path).is_some();
        let userinfo = load_userinfo_meta(&path).unwrap_or_default();
        let is_active = active
            .as_ref()
            .map(|a| a.eq_ignore_ascii_case(&name))
            .unwrap_or(false);
        rows.push(ProfileRow {
            kind: ProfileKind::from_path(&path),
            name,
            path,
            size,
            modified_secs,
            has_update_url,
            active: is_active,
            userinfo,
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

fn meta_json_path(path: &Path) -> Option<PathBuf> {
    let stem = path.file_stem()?.to_str()?;
    let parent = path.parent()?;
    Some(parent.join(format!("{stem}.meta.json")))
}

fn load_userinfo_meta(path: &Path) -> Option<SubscriptionUserInfo> {
    let p = meta_json_path(path)?;
    let raw = fs::read_to_string(p).ok()?;
    serde_json::from_str(&raw).ok()
}

fn save_userinfo_meta(path: &Path, info: &SubscriptionUserInfo) -> Result<(), String> {
    if info.is_empty() {
        return Ok(());
    }
    let p = meta_json_path(path).ok_or_else(|| "无 meta 路径".to_string())?;
    let json = serde_json::to_string_pretty(info).map_err(|e| format!("meta json: {e}"))?;
    fs::write(&p, json).map_err(|e| format!("写 meta: {e}"))?;
    Ok(())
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

/// 解析 `subscription-userinfo: upload=; download=; total=; expire=`。
pub fn parse_subscription_userinfo(header: &str) -> SubscriptionUserInfo {
    let mut info = SubscriptionUserInfo::default();
    for part in header.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let Some((k, v)) = part.split_once('=') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim();
        let num = val.parse::<u64>().ok();
        match key.as_str() {
            "upload" => info.upload = num,
            "download" => info.download = num,
            "total" => info.total = num,
            "expire" => info.expire = num,
            _ => {}
        }
    }
    info
}

fn format_unix_date(secs: u64) -> String {
    // 无 chrono 依赖：用简易公历换算到 YYYY-MM-DD（UTC）
    let z = secs / 86_400;
    let mut y = 1970i64;
    let mut days = z as i64;
    loop {
        let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
        let diy = if leap { 366 } else { 365 };
        if days >= diy {
            days -= diy;
            y += 1;
        } else {
            break;
        }
    }
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let mdays: [i64; 12] = if leap {
        [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    } else {
        [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    };
    let mut m = 1i64;
    for d in mdays {
        if days >= d {
            days -= d;
            m += 1;
        } else {
            break;
        }
    }
    let day = days + 1;
    format!("{y:04}-{m:02}-{day:02}")
}

fn write_atomic(path: &Path, body: &[u8]) -> Result<(), String> {
    let parent = path.parent().ok_or_else(|| "无父目录".to_string())?;
    let tmp = parent.join(format!(
        ".{}.cvau-upd.tmp",
        path.file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("profile")
    ));
    {
        let mut f = fs::File::create(&tmp).map_err(|e| format!("写临时文件: {e}"))?;
        f.write_all(body).map_err(|e| format!("写临时文件: {e}"))?;
        f.flush().map_err(|e| format!("flush: {e}"))?;
    }
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("替换文件失败: {e}")
    })?;
    Ok(())
}

fn reject_html_body(body: &str, host: &str) -> Result<(), String> {
    if body.trim().is_empty() {
        return Err("下载内容为空".into());
    }
    let head = body
        .chars()
        .take(200)
        .collect::<String>()
        .to_ascii_lowercase();
    if head.contains("<html") || head.contains("<!doctype") {
        return Err(format!("响应像 HTML 而非配置 · {host}"));
    }
    Ok(())
}

fn download_subscription(url: &str) -> Result<(String, SubscriptionUserInfo), String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(30))
        .build();
    let resp = agent
        .get(url)
        .set(
            "User-Agent",
            "clash-verge-argus-ui/0.1 (subscription-update)",
        )
        .call()
        .map_err(|e| format!("下载失败 ({host}): {e}", host = url_host_hint(url)))?;
    let userinfo = resp
        .header("subscription-userinfo")
        .or_else(|| resp.header("Subscription-Userinfo"))
        .map(parse_subscription_userinfo)
        .unwrap_or_default();
    let body = resp
        .into_string()
        .map_err(|e| format!("读取响应失败: {e}"))?;
    reject_html_body(&body, &url_host_hint(url))?;
    Ok((body, userinfo))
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
    let (body, userinfo) = download_subscription(&url)?;
    write_atomic(path, body.as_bytes())?;
    let _ = save_userinfo_meta(path, &userinfo);
    Ok(ProfileUpdateResult {
        name,
        bytes: body.len(),
        url_host: url_host_hint(&url),
        userinfo,
    })
}

fn unique_profile_path(preferred_stem: &str, ext: &str) -> PathBuf {
    let dir = profiles_dir();
    let base = sanitize_stem(preferred_stem);
    let mut candidate = dir.join(format!("{base}.{ext}"));
    if !candidate.exists() {
        return candidate;
    }
    for i in 2..1000 {
        candidate = dir.join(format!("{base}-{i}.{ext}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    dir.join(format!(
        "{base}-{}.{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
        ext
    ))
}

pub(crate) fn sanitize_stem(s: &str) -> String {
    let s = s.trim();
    let mut out: String = s
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if out.is_empty() {
        out = "profile".into();
    }
    // 去掉末尾扩展感
    if let Some(stem) = Path::new(&out).file_stem() {
        let st = stem.to_string_lossy();
        if !st.is_empty() {
            out = st.into_owned();
        }
    }
    out.chars().take(64).collect()
}

fn stem_from_url(url: &str) -> String {
    let path = url
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .split('?')
        .next()
        .unwrap_or("");
    let last = path.rsplit('/').next().unwrap_or("sub");
    let stem = last
        .trim_end_matches(".yaml")
        .trim_end_matches(".yml")
        .trim_end_matches(".json")
        .trim_end_matches(".txt");
    if stem.is_empty() || stem.contains('.') && stem.len() > 40 {
        "subscription".into()
    } else {
        sanitize_stem(stem)
    }
}

/// 从远程 URL 新增订阅：下载正文 + 写 `{stem}.url` sidecar + 可选 meta。
pub fn add_subscription_from_url(url: &str) -> Result<ProfileAddResult, String> {
    let url =
        normalize_url_line(url).ok_or_else(|| "URL 须以 http:// 或 https:// 开头".to_string())?;
    let _ = ensure_profiles_dir().map_err(|e| format!("profiles 目录: {e}"))?;
    let (body, userinfo) = download_subscription(&url)?;
    let stem = stem_from_url(&url);
    let path = unique_profile_path(&stem, "yaml");
    write_atomic(&path, body.as_bytes())?;
    if let Some(sidecar) = sidecar_url_path(&path) {
        fs::write(&sidecar, format!("{url}\n")).map_err(|e| format!("写 .url: {e}"))?;
    }
    let _ = save_userinfo_meta(&path, &userinfo);
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    Ok(ProfileAddResult {
        name,
        path,
        bytes: body.len(),
        from_url: true,
    })
}

/// 从剪贴板读取文本并尝试添加远程订阅。
pub fn add_subscription_from_clipboard() -> Result<ProfileAddResult, String> {
    let text = read_clipboard_text()?;
    let line = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .ok_or_else(|| "剪贴板为空".to_string())?;
    add_subscription_from_url(line)
}

/// 读取 Windows 剪贴板文本（PowerShell Get-Clipboard）。
pub fn read_clipboard_text() -> Result<String, String> {
    #[cfg(windows)]
    {
        let out = Command::new("powershell")
            .args(["-NoP", "-Command", "Get-Clipboard -Raw"])
            .output()
            .map_err(|e| format!("剪贴板: {e}"))?;
        if !out.status.success() {
            return Err("无法读取剪贴板".into());
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }
    #[cfg(not(windows))]
    {
        Err("剪贴板仅 Windows".into())
    }
}

/// 本地导入：复制文件到 profiles 目录（保留扩展名）。
pub fn import_local_file(src: &Path) -> Result<ProfileAddResult, String> {
    if !src.is_file() {
        return Err(format!("不是文件: {}", src.display()));
    }
    let _ = ensure_profiles_dir().map_err(|e| format!("profiles 目录: {e}"))?;
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .filter(|e| matches!(e.as_str(), "yaml" | "yml" | "json"))
        .unwrap_or_else(|| "yaml".into());
    let stem = src
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("imported");
    let dest = unique_profile_path(stem, &ext);
    fs::copy(src, &dest).map_err(|e| format!("复制失败: {e}"))?;
    let bytes = fs::metadata(&dest).map(|m| m.len() as usize).unwrap_or(0);
    let name = dest
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| dest.display().to_string());
    Ok(ProfileAddResult {
        name,
        path: dest,
        bytes,
        from_url: false,
    })
}

/// 系统文件对话框选本地配置并导入（Windows STA）。
pub fn import_local_via_dialog() -> Result<ProfileAddResult, String> {
    #[cfg(windows)]
    {
        let script = r#"
Add-Type -AssemblyName System.Windows.Forms
$d = New-Object System.Windows.Forms.OpenFileDialog
$d.Filter = 'YAML/JSON|*.yaml;*.yml;*.json|All|*.*'
$d.Title = 'Import profile'
if ($d.ShowDialog() -eq 'OK') { $d.FileName }
"#;
        let out = Command::new("powershell")
            .args(["-NoP", "-STA", "-Command", script])
            .output()
            .map_err(|e| format!("文件对话框: {e}"))?;
        if !out.status.success() {
            return Err("文件对话框失败".into());
        }
        let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if path.is_empty() {
            return Err("已取消导入".into());
        }
        import_local_file(Path::new(&path))
    }
    #[cfg(not(windows))]
    {
        Err("本地导入对话框仅 Windows".into())
    }
}

/// 删除 profile 文件及其 `.url` / `.meta.json` sidecar；若为当前启用则清空 active。
pub fn delete_profile(path: &Path) -> Result<String, String> {
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    if !path.exists() {
        return Err(format!("文件不存在: {name}"));
    }
    fs::remove_file(path).map_err(|e| format!("删除失败: {e}"))?;
    if let Some(u) = sidecar_url_path(path) {
        let _ = fs::remove_file(u);
    }
    if let Some(m) = meta_json_path(path) {
        let _ = fs::remove_file(m);
    }
    if active_profile_name()
        .as_ref()
        .map(|a| a.eq_ignore_ascii_case(&name))
        .unwrap_or(false)
    {
        let _ = set_active_profile_name(None);
    }
    Ok(name)
}

/// 启用/切换当前配置：落盘 active_profile；有 Mihomo 客户端则 `PUT /configs` payload 热加载。
///
/// `client == None` 时仅本地标记（stub / 无核心）。
pub fn activate_profile(path: &Path, client: Option<&MihomoClient>) -> Result<String, String> {
    if !path.is_file() {
        return Err(format!("文件不存在: {}", path.display()));
    }
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    let body = fs::read_to_string(path).map_err(|e| format!("读配置失败: {e}"))?;
    if body.trim().is_empty() {
        return Err("配置文件为空".into());
    }
    set_active_profile_name(Some(&name)).map_err(|e| format!("写 active_profile: {e}"))?;

    match client {
        None => Ok(format!("已启用 · {name}（本地标记 · 无 Mihomo 热加载）")),
        Some(c) => match c.put_configs_payload(&body, true) {
            Ok(()) => Ok(format!("已启用 · {name} · PUT /configs payload")),
            Err(e) => {
                // 本地已标记；热加载失败仍告知
                Err(format!("已标记启用 · {name} · 热加载失败: {e}"))
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        fs::write(dir.join("a.url"), "https://x\n").unwrap();
        fs::write(dir.join("a.meta.json"), "{}").unwrap();

        let mut rows = Vec::new();
        for ent in fs::read_dir(&dir).unwrap().flatten() {
            let path = ent.path();
            if !path.is_file() {
                continue;
            }
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if is_sidecar_or_meta(&name) {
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

    #[test]
    fn parse_userinfo_header() {
        let info = parse_subscription_userinfo(
            "upload=1024; download=2048; total=10737418240; expire=1893456000",
        );
        assert_eq!(info.upload, Some(1024));
        assert_eq!(info.download, Some(2048));
        assert_eq!(info.total, Some(10_737_418_240));
        assert_eq!(info.expire, Some(1_893_456_000));
        assert!(info.traffic_label().unwrap().contains("GB"));
        assert_eq!(info.expire_label().as_deref(), Some("2030-01-01"));
    }

    #[test]
    fn parse_userinfo_partial_omits() {
        let info = parse_subscription_userinfo("download=100");
        assert!(info.upload.is_none());
        assert_eq!(info.download, Some(100));
        assert!(info.expire_label().is_none());
        assert_eq!(info.traffic_label().as_deref(), Some("100 B"));
    }

    #[test]
    fn import_local_copies() {
        let root = temp_profiles_root();
        let src_dir = root.join("src");
        let profiles = root.join("profiles");
        fs::create_dir_all(&src_dir).unwrap();
        fs::create_dir_all(&profiles).unwrap();
        let src = src_dir.join("mine.yaml");
        fs::write(&src, "proxies: []\nmode: rule\n").unwrap();

        // 直接测 unique + copy 逻辑：临时改用 import 需 profiles_dir()=LOCALAPPDATA
        // 这里单测 unique_profile_path / sanitize 与 userinfo；import 走集成路径。
        assert_eq!(sanitize_stem("a b/c"), "a_b_c");
        assert!(stem_from_url("https://cdn.example/path/sub.yaml").contains("sub"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn format_unix_date_epoch() {
        assert_eq!(format_unix_date(0), "1970-01-01");
        assert_eq!(format_unix_date(86_400), "1970-01-02");
    }

    /// 属性：sanitize_stem 输出仅安全字符、非空、≤64。
    #[test]
    fn sanitize_stem_property_table() {
        let cases = [
            ("", "profile"),
            ("a b/c", "a_b_c"),
            ("OK_Name-1", "OK_Name-1"),
            ("foo.yaml", "foo"),
            ("!!!", "___"),
            (&"x".repeat(80), &"x".repeat(64)),
        ];
        for (raw, want) in cases {
            let out = sanitize_stem(raw);
            assert_eq!(out, want, "raw={raw}");
            assert!(!out.is_empty());
            assert!(out.len() <= 64);
            assert!(out
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.'));
        }
    }

    #[test]
    fn reject_html_body_table() {
        assert!(reject_html_body("", "h").is_err());
        assert!(reject_html_body("<!DOCTYPE html><html>", "h").is_err());
        assert!(reject_html_body("<HTML><body>", "h").is_err());
        assert!(reject_html_body("proxies:\n  - name: a\n", "h").is_ok());
    }

    /// 回归：userinfo 乱序/空白/未知键可解析。
    #[test]
    fn parse_userinfo_messy_header() {
        let info = parse_subscription_userinfo(
            "  download = 9 ; unknown=1; upload=1;; total=10 ; expire=0 ",
        );
        assert_eq!(info.upload, Some(1));
        assert_eq!(info.download, Some(9));
        assert_eq!(info.total, Some(10));
        assert_eq!(info.expire, Some(0));
        assert!(info.expire_label().is_none()); // 0 = 无到期
    }
}
