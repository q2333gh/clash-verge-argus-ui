//! Windows GPUI 壳入口（P1）。
//!
//! 默认拉起 Argus 风格 GPUI 窗口；`--headless` 仅冒烟打印后退出。
//!
//! 数据源：
//! - 默认 `auto`：优先 Mihomo REST，不可用则清晰 fallback-stub
//! - `--stub` / `--data-source stub|mihomo|auto`
//! - `--mihomo-url http://127.0.0.1:9090` · `--mihomo-secret <token>`
//! - 环境变量：`CVAU_DATA_SOURCE` · `CVAU_MIHOMO_URL` / `MIHOMO_API` · `CVAU_MIHOMO_SECRET` / `MIHOMO_SECRET`

use cvau_host::{Host, HostConfig};
use cvau_ui::{run_gpui_app, run_headless_smoke};

fn main() {
    if !cfg!(windows) {
        eprintln!("cvau-shell 仅支持 Windows（D2）。");
        std::process::exit(1);
    }

    let raw: Vec<String> = std::env::args().collect();
    let headless = raw.iter().any(|a| a == "--headless");
    let mut cfg = HostConfig::from_env();
    cfg.apply_args(raw.iter().map(String::as_str));
    let host = Host::with_config(cfg);
    let snap = host.snapshot();

    if headless {
        let report = run_headless_smoke(&host, 4);
        println!("clash-verge-argus-ui P1 headless");
        println!(
            "  configured={} active={}",
            snap.configured_source.as_str(),
            snap.active_source.as_str()
        );
        println!("  detail={}", snap.source_detail);
        println!("  {report}");
        println!("OK — headless smoke");
        return;
    }

    println!("clash-verge-argus-ui P1 — starting GPUI window…");
    println!(
        "  data-source={} · {}",
        snap.configured_source.as_str(),
        snap.source_detail
    );
    run_gpui_app(host);
}
