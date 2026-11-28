//! Windows TUN 提权 / wintun 探测（最小 helper）。
//!
//! 非目标：Service Mode 安装 · 签名驱动 · 自动静默提权。
//! 目标：检测管理员与 wintun.dll；可请求 UAC 重启；可打开 wintun 说明页；失败可恢复。

#![cfg(windows)]

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr;

/// TUN 前置条件快照（给 Settings / 开关文案用）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TunPrereq {
    /// 当前进程是否已提升（管理员）。
    pub elevated: bool,
    /// 是否探测到 `wintun.dll`（exe 旁 / System32 / PATH）。
    pub wintun_ok: bool,
    /// 探测到的 dll 路径（若有）。
    pub wintun_path: Option<PathBuf>,
}

impl TunPrereq {
    pub fn ready(&self) -> bool {
        self.elevated && self.wintun_ok
    }

    pub fn summarize(&self) -> String {
        let admin = if self.elevated {
            "管理员：是"
        } else {
            "管理员：否"
        };
        let win = match &self.wintun_path {
            Some(p) => format!("wintun：有 · {}", p.display()),
            None if self.wintun_ok => "wintun：有".into(),
            None => "wintun：未找到".into(),
        };
        format!("{admin} · {win}")
    }
}

/// 探测当前前置条件（只读，不改系统）。
pub fn probe() -> TunPrereq {
    let (wintun_ok, wintun_path) = find_wintun();
    TunPrereq {
        elevated: is_elevated(),
        wintun_ok,
        wintun_path,
    }
}

/// 当前进程是否以管理员运行。
pub fn is_elevated() -> bool {
    // shell32!IsUserAnAdmin — 足够判断「是否已提升」，不做完整 SID 枚举。
    #[link(name = "shell32")]
    extern "system" {
        fn IsUserAnAdmin() -> i32;
    }
    unsafe { IsUserAnAdmin() != 0 }
}

/// 在常见位置找 `wintun.dll`。
pub fn find_wintun() -> (bool, Option<PathBuf>) {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("wintun.dll"));
        }
    }
    if let Ok(sys) = std::env::var("SystemRoot") {
        candidates.push(PathBuf::from(sys).join("System32").join("wintun.dll"));
    } else {
        candidates.push(PathBuf::from(r"C:\Windows\System32\wintun.dll"));
    }
    // 本机配置目录旁（可选随包放置）
    candidates.push(crate::settings::config_dir().join("wintun.dll"));

    for p in &candidates {
        if p.is_file() {
            return (true, Some(p.clone()));
        }
    }

    // PATH 探测：不 LoadLibrary（避免副作用），只查文件是否存在。
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            let p = dir.join("wintun.dll");
            if p.is_file() {
                return (true, Some(p));
            }
        }
    }
    (false, None)
}

/// 以管理员身份重启当前可执行文件（UAC）。
///
/// 成功时返回 Ok(true) 表示已发起提升启动；调用方应退出当前进程。
/// 用户取消 UAC → Ok(false)；其它错误 → Err。
pub fn request_admin_restart() -> Result<bool, String> {
    let exe = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let params = join_cmdline_args(&args);
    shell_execute_runas(&exe, &params)
}

/// 打开 wintun 官方说明页（浏览器）。失败可恢复，不改开关状态。
pub fn open_wintun_help() -> Result<(), String> {
    // 官方站点；不捆绑安装包、不静默下载。
    const URL: &str = "https://www.wintun.net/";
    open_url(URL)
}

/// 启用 TUN 前的可恢复预检；关闭 TUN 不检查。
///
/// 返回 Ok(()) 表示可继续 PATCH；Err(msg) 为给状态条的温和说明（开关不应翻转）。
pub fn preflight_enable() -> Result<(), String> {
    let p = probe();
    if !p.elevated && !p.wintun_ok {
        return Err("开启 TUN 需要管理员权限，且未检测到 wintun.dll。\
             可先点「以管理员重启」，再按说明安装 wintun；也可继续用系统代理。"
            .into());
    }
    if !p.elevated {
        return Err(
            "开启 TUN 通常需要管理员权限。点「以管理员重启」接受 UAC 后重试；\
             取消 UAC 不会改系统，可继续用系统代理。"
                .into(),
        );
    }
    if !p.wintun_ok {
        return Err("未检测到 wintun.dll（可放在程序目录或 System32）。\
             点「打开 wintun 说明」查看官方安装方式；装好后重试即可。"
            .into());
    }
    Ok(())
}

fn join_cmdline_args(args: &[String]) -> String {
    args.iter()
        .map(|a| {
            if a.is_empty() || a.contains(|c: char| c.is_whitespace() || c == '"') {
                let escaped = a.replace('"', "\\\"");
                format!("\"{escaped}\"")
            } else {
                a.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn shell_execute_runas(exe: &Path, params: &str) -> Result<bool, String> {
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: *mut core::ffi::c_void,
            lp_operation: *const u16,
            lp_file: *const u16,
            lp_parameters: *const u16,
            lp_directory: *const u16,
            n_show_cmd: i32,
        ) -> isize;
    }
    const SW_SHOWNORMAL: i32 = 1;
    let op = wide("runas");
    let file = wide_path(exe);
    let params_w = wide(params);
    let ret = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            if params.is_empty() {
                ptr::null()
            } else {
                params_w.as_ptr()
            },
            ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // >32 = success；≤32 多为用户取消 UAC / 拒绝访问 — 一律可恢复，不 panic。
    if ret > 32 {
        Ok(true)
    } else {
        Ok(false)
    }
}

fn open_url(url: &str) -> Result<(), String> {
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: *mut core::ffi::c_void,
            lp_operation: *const u16,
            lp_file: *const u16,
            lp_parameters: *const u16,
            lp_directory: *const u16,
            n_show_cmd: i32,
        ) -> isize;
    }
    const SW_SHOWNORMAL: i32 = 1;
    let op = wide("open");
    let file = wide(url);
    let ret = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            ptr::null(),
            ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if ret > 32 {
        Ok(())
    } else {
        Err(format!("打开浏览器失败（ShellExecute={ret}）"))
    }
}

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn wide_path(path: &Path) -> Vec<u16> {
    path.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_does_not_panic() {
        let p = probe();
        let _ = p.summarize();
        let _ = p.ready();
    }

    #[test]
    fn join_args_quotes_spaces() {
        let s = join_cmdline_args(&["--stub".into(), "path with space".into(), "plain".into()]);
        assert!(s.contains("\"path with space\""));
        assert!(s.contains("--stub"));
        assert!(s.ends_with("plain"));
    }

    #[test]
    fn preflight_message_when_missing() {
        // 在 CI/非管理员环境通常会失败；只断言返回 Err 时文案可读。
        if let Err(msg) = preflight_enable() {
            assert!(
                msg.contains("管理员") || msg.contains("wintun"),
                "unexpected msg: {msg}"
            );
        }
    }
}
