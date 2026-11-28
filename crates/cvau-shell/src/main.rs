//! Windows GPUI 壳入口（M1）。
//!
//! 默认拉起 Argus 风格 GPUI 窗口；`--headless` 仅冒烟打印后退出。

use cvau_host::Host;
use cvau_ui::{run_gpui_app, run_headless_smoke};

fn main() {
    if !cfg!(windows) {
        eprintln!("cvau-shell 仅支持 Windows（D2）。");
        std::process::exit(1);
    }

    let headless = std::env::args().any(|a| a == "--headless");
    let host = Host::new();

    if headless {
        let report = run_headless_smoke(&host, 4);
        println!("clash-verge-argus-ui M1 headless");
        println!("  {report}");
        println!("OK — headless smoke");
        return;
    }

    println!("clash-verge-argus-ui M1 — starting GPUI window…");
    run_gpui_app(host);
}
