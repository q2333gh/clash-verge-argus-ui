//! Windows GPUI 壳入口（P3c）。
//!
//! 默认拉起 Argus 风格 GPUI 窗口；`--headless` 仅冒烟打印后退出。
//!
//! 配置优先级（高→低）：CLI → env(`CVAU_*`) → `%LOCALAPPDATA%\clash-verge-argus-ui\settings.json` → 默认。
//!
//! - `--stub` / `--data-source stub|mihomo|auto`
//! - `--mihomo-url http://127.0.0.1:9090` · `--mihomo-secret <token>`
//! - `--theme light|dark|system`
//! - 环境变量：`CVAU_DATA_SOURCE` · `CVAU_MIHOMO_URL` / `MIHOMO_API` · `CVAU_MIHOMO_SECRET` / `MIHOMO_SECRET` · `CVAU_THEME`
//! - P3c：顶栏 Global/Rule/Direct · Proxies 选节点 · 托盘 stub（见 agentdocs）

use cvau_host::{settings_path, Host, HostConfig};
use cvau_ui::{run_gpui_app, run_headless_smoke};

fn main() {
    if !cfg!(windows) {
        eprintln!("cvau-shell 仅支持 Windows（D2）。");
        std::process::exit(1);
    }

    let raw: Vec<String> = std::env::args().collect();
    let headless = raw.iter().any(|a| a == "--headless");
    let cfg = HostConfig::resolve(Some(&raw));
    let host = Host::with_config(cfg);
    let snap = host.snapshot();
    let hc = host.config();

    if headless {
        let report = run_headless_smoke(&host, 4);
        println!("clash-verge-argus-ui P3c headless");
        println!(
            "  configured={} active={} theme={} mode={}",
            snap.configured_source.as_str(),
            snap.active_source.as_str(),
            hc.theme,
            snap.proxy_mode.as_str()
        );
        println!(
            "  layers source={} url={} secret={} theme={}",
            hc.layer_source.as_str(),
            hc.layer_url.as_str(),
            hc.layer_secret.as_str(),
            hc.layer_theme.as_str()
        );
        println!("  settings={}", settings_path().display());
        println!("  detail={}", snap.source_detail);
        println!("  {report}");
        println!("OK — headless smoke");
        return;
    }

    println!("clash-verge-argus-ui P3c — starting GPUI window…");
    println!(
        "  data-source={} · theme={} · mode={} · {}",
        snap.configured_source.as_str(),
        hc.theme,
        snap.proxy_mode.as_str(),
        snap.source_detail
    );
    println!("  settings.json → {}", settings_path().display());
    run_gpui_app(host);
}
