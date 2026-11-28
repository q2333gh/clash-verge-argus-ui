//! Windows GPUI 壳入口脚手架。
//!
//! 当前不拉起真实窗口（未引入 GPUI）；打印宿主快照与导航占位，
//! 证明 workspace 可编译。M1 将接入 Argus 风格 Shell/Nav/Theme。

use cvau_host::Host;
use cvau_ui::nav::Page;
use cvau_ui::Desktop;

fn main() {
    if !cfg!(windows) {
        eprintln!("cvau-shell 仅支持 Windows（D2）。");
        std::process::exit(1);
    }

    let host = Host::new();
    let mut desktop = Desktop::new(host.snapshot().clone());

    println!("clash-verge-argus-ui stub");
    println!("  page   = {}", desktop.page.label());
    println!("  theme  = {:?}", desktop.theme);
    println!("  stub   = {}", desktop.snapshot.stub);
    println!(
        "  up/dn  = {}/{}",
        desktop.snapshot.traffic_up, desktop.snapshot.traffic_down
    );

    for &page in Page::M1_PAGES {
        desktop.navigate(page);
        println!("  navigate -> {}", desktop.page.label());
    }

    println!("OK — scaffold ready (no GPUI window yet)");
}
