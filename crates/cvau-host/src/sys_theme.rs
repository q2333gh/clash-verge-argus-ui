//! OS 外观探测（Windows：AppsUseLightTheme）。

/// 系统是否偏好深色应用主题。
///
/// Windows：读 `HKCU\...\Themes\Personalize\AppsUseLightTheme`（0 = dark）。
/// 其它平台 / 读失败：false（与产品「默认 light」一致）。
pub fn system_prefers_dark() -> bool {
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(key) =
            hkcu.open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        {
            let v: u32 = key.get_value("AppsUseLightTheme").unwrap_or(1);
            return v == 0;
        }
        false
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_prefers_dark_does_not_panic() {
        let _ = system_prefers_dark();
    }
}
