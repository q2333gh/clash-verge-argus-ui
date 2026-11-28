//! Rust 宿主：统一 Mihomo/业务状态，向 GPUI 提供快照切片。
//!
//! 阶段 1 目标见 `docs/clash-verge-argus-ui-plan.md`。
//! 当前为可 `cargo check` 的空壳；不接真实 Mihomo。

#![cfg_attr(not(windows), allow(dead_code))]

/// 宿主侧 UI 快照（流量 / 连接 / 代理等）。后续由 Mihomo 客户端填充。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UiSnapshot {
    pub traffic_up: u64,
    pub traffic_down: u64,
    pub memory_bytes: u64,
    pub stub: bool,
}

impl UiSnapshot {
    /// 脚手架占位快照，便于壳层联调。
    pub fn placeholder() -> Self {
        Self {
            traffic_up: 0,
            traffic_down: 0,
            memory_bytes: 0,
            stub: true,
        }
    }
}

/// 宿主入口占位：后续负责 Mihomo 连接与 `notify_snapshot`。
#[derive(Debug, Default)]
pub struct Host {
    snapshot: UiSnapshot,
}

impl Host {
    pub fn new() -> Self {
        Self {
            snapshot: UiSnapshot::placeholder(),
        }
    }

    pub fn snapshot(&self) -> &UiSnapshot {
        &self.snapshot
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_is_stub() {
        assert!(UiSnapshot::placeholder().stub);
    }
}
