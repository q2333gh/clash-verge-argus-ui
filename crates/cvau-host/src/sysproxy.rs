//! Windows 系统代理（最小 WinINET helper）。
//!
//! 写 `HKCU\...\Internet Settings` 的 ProxyEnable / ProxyServer / ProxyOverride，
//! 再 `InternetSetOption` 通知刷新。非完整 Verge sysproxy-rs（无 RAS 枚举 / PAC）。

#![cfg(windows)]

use winreg::enums::{HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE};
use winreg::RegKey;

const INTERNET_SETTINGS: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";

/// 默认绕过列表（本机与常见私网）。
pub const DEFAULT_BYPASS: &str =
    "localhost;127.*;10.*;172.16.*;172.17.*;172.18.*;172.19.*;172.20.*;172.21.*;172.22.*;172.23.*;172.24.*;172.25.*;172.26.*;172.27.*;172.28.*;172.29.*;172.30.*;172.31.*;192.168.*;<local>";

/// 读当前系统代理开关与 server 字符串。
pub fn get_system_proxy() -> Result<(bool, String, String), String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu
        .open_subkey_with_flags(INTERNET_SETTINGS, KEY_QUERY_VALUE)
        .map_err(|e| format!("open Internet Settings: {e}"))?;
    let enable = key.get_value::<u32, _>("ProxyEnable").unwrap_or(0) == 1;
    let server = key
        .get_value::<String, _>("ProxyServer")
        .unwrap_or_default();
    let bypass = key
        .get_value::<String, _>("ProxyOverride")
        .unwrap_or_default();
    Ok((enable, server, bypass))
}

/// 启用系统代理：`host:port` + bypass。
pub fn enable_system_proxy(host: &str, port: u16, bypass: &str) -> Result<(), String> {
    let server = format!("{host}:{port}");
    let bypass = if bypass.trim().is_empty() {
        DEFAULT_BYPASS
    } else {
        bypass
    };
    write_proxy(true, Some(&server), Some(bypass))?;
    notify_wininet()?;
    Ok(())
}

/// 关闭系统代理（保留 ProxyServer 字符串，仅 ProxyEnable=0）。
pub fn disable_system_proxy() -> Result<(), String> {
    write_proxy(false, None, None)?;
    notify_wininet()?;
    Ok(())
}

fn write_proxy(enable: bool, server: Option<&str>, bypass: Option<&str>) -> Result<(), String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu
        .open_subkey_with_flags(INTERNET_SETTINGS, KEY_SET_VALUE)
        .or_else(|_| hkcu.create_subkey(INTERNET_SETTINGS).map(|(k, _)| k))
        .map_err(|e| format!("open Internet Settings: {e}"))?;
    key.set_value("ProxyEnable", &(if enable { 1u32 } else { 0u32 }))
        .map_err(|e| format!("ProxyEnable: {e}"))?;
    if let Some(s) = server {
        key.set_value("ProxyServer", &s)
            .map_err(|e| format!("ProxyServer: {e}"))?;
    }
    if let Some(b) = bypass {
        key.set_value("ProxyOverride", &b)
            .map_err(|e| format!("ProxyOverride: {e}"))?;
    }
    Ok(())
}

fn notify_wininet() -> Result<(), String> {
    // INTERNET_OPTION_SETTINGS_CHANGED = 39, INTERNET_OPTION_REFRESH = 37
    const INTERNET_OPTION_REFRESH: u32 = 37;
    const INTERNET_OPTION_SETTINGS_CHANGED: u32 = 39;

    #[link(name = "wininet")]
    extern "system" {
        fn InternetSetOptionW(
            h_internet: *mut core::ffi::c_void,
            dw_option: u32,
            lp_buffer: *mut core::ffi::c_void,
            dw_buffer_length: u32,
        ) -> i32;
    }

    unsafe {
        let ok1 = InternetSetOptionW(
            core::ptr::null_mut(),
            INTERNET_OPTION_SETTINGS_CHANGED,
            core::ptr::null_mut(),
            0,
        );
        let ok2 = InternetSetOptionW(
            core::ptr::null_mut(),
            INTERNET_OPTION_REFRESH,
            core::ptr::null_mut(),
            0,
        );
        if ok1 == 0 || ok2 == 0 {
            return Err("InternetSetOptionW notify failed".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_system_proxy_readable() {
        // 只读：不改系统设置。失败时（极罕见）也只报错不 panic。
        let _ = get_system_proxy();
    }

    #[test]
    fn default_bypass_nonempty() {
        assert!(DEFAULT_BYPASS.contains("localhost"));
        assert!(DEFAULT_BYPASS.contains("<local>"));
    }
}
