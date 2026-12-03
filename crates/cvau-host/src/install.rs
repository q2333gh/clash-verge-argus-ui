//! 最小「本机安装」：复制 exe 到 LOCALAPPDATA + 桌面/开始菜单快捷方式。
//! 非 NSIS；配合 portable Release / `scripts/install-local.ps1`。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::settings::{config_dir, ensure_config_dir};

/// `%LOCALAPPDATA%\clash-verge-argus-ui\bin`
pub fn install_bin_dir() -> PathBuf {
    config_dir().join("bin")
}

pub fn installed_exe_path() -> PathBuf {
    install_bin_dir().join("cvau.exe")
}

/// 快捷方式显示名。
pub const SHORTCUT_NAME: &str = "Clash Verge Argus UI";

fn desktop_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(|u| PathBuf::from(u).join("Desktop"))
}

fn start_menu_programs_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| {
        PathBuf::from(a)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
    })
}

/// 把当前进程 exe 复制到 install bin（覆盖）。
pub fn copy_current_exe_to_install_dir() -> Result<PathBuf, String> {
    let src = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
    let dir = install_bin_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("mkdir bin: {e}"))?;
    let dst = installed_exe_path();
    fs::copy(&src, &dst).map_err(|e| format!("copy exe: {e}"))?;
    let _ = ensure_config_dir();
    Ok(dst)
}

/// 目标 exe：优先已安装副本，否则当前 exe。
pub fn shortcut_target_exe() -> Result<PathBuf, String> {
    let installed = installed_exe_path();
    if installed.is_file() {
        return Ok(installed);
    }
    std::env::current_exe().map_err(|e| format!("current_exe: {e}"))
}

fn ps_single_quote(s: &str) -> String {
    s.replace('\'', "''")
}

fn create_shortcut_lnk(lnk_path: &Path, target: &Path, work_dir: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        let lnk = ps_single_quote(&lnk_path.to_string_lossy());
        let tgt = ps_single_quote(&target.to_string_lossy());
        let wd = ps_single_quote(&work_dir.to_string_lossy());
        // WScript.Shell COM — 避免引入额外 crate。
        let script = format!(
            "$w=New-Object -ComObject WScript.Shell; $s=$w.CreateShortcut('{lnk}'); $s.TargetPath='{tgt}'; $s.WorkingDirectory='{wd}'; $s.Description='Clash Verge Argus UI'; $s.Save()"
        );
        let out = Command::new("powershell")
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                &script,
            ])
            .output()
            .map_err(|e| format!("powershell shortcut: {e}"))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(format!("shortcut failed: {err}"));
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (lnk_path, target, work_dir);
        Err("shortcuts are Windows-only".into())
    }
}

pub fn create_desktop_shortcut() -> Result<PathBuf, String> {
    let desktop = desktop_dir().ok_or_else(|| "USERPROFILE missing".to_string())?;
    let target = shortcut_target_exe()?;
    let work = target
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(config_dir);
    let lnk = desktop.join(format!("{SHORTCUT_NAME}.lnk"));
    create_shortcut_lnk(&lnk, &target, &work)?;
    Ok(lnk)
}

pub fn create_start_menu_shortcut() -> Result<PathBuf, String> {
    let programs = start_menu_programs_dir().ok_or_else(|| "APPDATA missing".to_string())?;
    fs::create_dir_all(&programs).map_err(|e| format!("mkdir Start Menu: {e}"))?;
    let target = shortcut_target_exe()?;
    let work = target
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(config_dir);
    let lnk = programs.join(format!("{SHORTCUT_NAME}.lnk"));
    create_shortcut_lnk(&lnk, &target, &work)?;
    Ok(lnk)
}

/// 一键：复制到 LOCALAPPDATA\\bin + 桌面 + 开始菜单。
pub fn install_local_bundle() -> Result<String, String> {
    let exe = copy_current_exe_to_install_dir()?;
    let desk = create_desktop_shortcut()?;
    let start = create_start_menu_shortcut()?;
    Ok(format!(
        "已安装 · {} · 桌面={} · 开始菜单={}",
        exe.display(),
        desk.file_name().and_then(|s| s.to_str()).unwrap_or("?"),
        start.file_name().and_then(|s| s.to_str()).unwrap_or("?")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_bin_dir_under_config() {
        let bin = install_bin_dir();
        assert!(bin.ends_with("bin"));
        assert!(bin
            .to_string_lossy()
            .replace('\\', "/")
            .contains("clash-verge-argus-ui"));
    }
}
