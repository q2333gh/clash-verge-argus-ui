//! Rust 宿主：统一 Mihomo/业务状态，向 GPUI 提供快照切片。
//!
//! M1：契约占位 + stub 流量/代理；尚未接真实 Mihomo（D1a 上游基线契约可后接）。

#![cfg_attr(not(windows), allow(dead_code))]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// 代理行（stub DTO；对齐上游 proxies 摘要，非完整契约）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProxyRow {
    pub name: String,
    pub group: String,
    pub delay_ms: Option<u32>,
    pub selected: bool,
}

/// 宿主侧 UI 快照（流量 / 连接 / 代理等）。
#[derive(Debug, Clone, PartialEq)]
pub struct UiSnapshot {
    pub traffic_up: u64,
    pub traffic_down: u64,
    /// 瞬时速率（字节/秒），概况带用。
    pub up_rate: u64,
    pub down_rate: u64,
    pub memory_bytes: u64,
    pub proxies: Vec<ProxyRow>,
    pub stub: bool,
    pub tick: u64,
}

impl Default for UiSnapshot {
    fn default() -> Self {
        Self::placeholder()
    }
}

impl UiSnapshot {
    /// 脚手架占位快照，便于壳层联调。
    pub fn placeholder() -> Self {
        Self {
            traffic_up: 0,
            traffic_down: 0,
            up_rate: 0,
            down_rate: 0,
            memory_bytes: 64 * 1024 * 1024,
            proxies: stub_proxies(48),
            stub: true,
            tick: 0,
        }
    }
}

fn stub_proxies(n: usize) -> Vec<ProxyRow> {
    (0..n)
        .map(|i| ProxyRow {
            name: format!("node-{:02}", i + 1),
            group: if i % 5 == 0 {
                "GLOBAL".into()
            } else if i % 3 == 0 {
                "Auto".into()
            } else {
                "Proxy".into()
            },
            delay_ms: if i % 7 == 0 {
                None
            } else {
                Some(20 + (i as u32 * 13) % 400)
            },
            selected: i == 1,
        })
        .collect()
}

/// 宿主：持有快照；M1 用本地时钟驱动 stub 流量。
#[derive(Debug, Clone)]
pub struct Host {
    inner: Arc<Mutex<HostInner>>,
}

#[derive(Debug)]
struct HostInner {
    snapshot: UiSnapshot,
    started: Instant,
    last_up: u64,
    last_down: u64,
    last_sample: Instant,
}

impl Default for Host {
    fn default() -> Self {
        Self::new()
    }
}

impl Host {
    pub fn new() -> Self {
        let now = Instant::now();
        Self {
            inner: Arc::new(Mutex::new(HostInner {
                snapshot: UiSnapshot::placeholder(),
                started: now,
                last_up: 0,
                last_down: 0,
                last_sample: now,
            })),
        }
    }

    pub fn snapshot(&self) -> UiSnapshot {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .snapshot
            .clone()
    }

    /// 推进 stub 采样：模拟上下行字节与速率；代理 delay 轻微抖动。
    /// 返回是否发生了「流量类」变更（供区域失效演示）。
    pub fn tick(&self) -> TickOutcome {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let elapsed = g.started.elapsed().as_secs_f64();
        let wave = (elapsed * 1.7).sin().abs();
        let wave2 = (elapsed * 1.1 + 0.8).cos().abs();

        let up_rate = (12_000.0 + wave * 180_000.0) as u64;
        let down_rate = (40_000.0 + wave2 * 520_000.0) as u64;

        let dt = g.last_sample.elapsed().as_secs_f64().max(0.001);
        g.snapshot.traffic_up = g.last_up.saturating_add((up_rate as f64 * dt) as u64);
        g.snapshot.traffic_down = g.last_down.saturating_add((down_rate as f64 * dt) as u64);
        g.snapshot.up_rate = up_rate;
        g.snapshot.down_rate = down_rate;
        g.snapshot.tick = g.snapshot.tick.wrapping_add(1);
        g.last_up = g.snapshot.traffic_up;
        g.last_down = g.snapshot.traffic_down;
        g.last_sample = Instant::now();

        // 代理表：仅 delay 抖动，行集合不变——traffic tick 不重建整表结构。
        let t = g.snapshot.tick;
        for (i, row) in g.snapshot.proxies.iter_mut().enumerate() {
            if let Some(d) = row.delay_ms.as_mut() {
                let jitter = ((t as u32 + i as u32 * 3) % 11) as i32 - 5;
                let next = (*d as i32 + jitter).clamp(10, 800) as u32;
                *d = next;
            }
        }

        TickOutcome {
            traffic_changed: true,
            proxy_values_changed: true,
            proxy_structure_changed: false,
        }
    }
}

/// 一次 tick 的失效提示（对齐 Argus `notify_snapshot` 按因失效）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TickOutcome {
    pub traffic_changed: bool,
    pub proxy_values_changed: bool,
    /// 行增删/排序键变化；M1 stub 恒为 false。
    pub proxy_structure_changed: bool,
}

/// 建议的采样间隔（UI 定时器用）。
pub const STUB_TICK: Duration = Duration::from_millis(500);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_is_stub() {
        assert!(UiSnapshot::placeholder().stub);
        assert!(!UiSnapshot::placeholder().proxies.is_empty());
    }

    #[test]
    fn tick_advances_traffic_without_restructuring_proxies() {
        let host = Host::new();
        let before = host.snapshot();
        let n = before.proxies.len();
        let names: Vec<_> = before.proxies.iter().map(|p| p.name.clone()).collect();
        std::thread::sleep(Duration::from_millis(20));
        let out = host.tick();
        let after = host.snapshot();
        assert!(out.traffic_changed);
        assert!(!out.proxy_structure_changed);
        assert_eq!(after.proxies.len(), n);
        assert_eq!(
            after
                .proxies
                .iter()
                .map(|p| p.name.clone())
                .collect::<Vec<_>>(),
            names
        );
        assert!(after.tick > before.tick);
        assert!(after.traffic_up >= before.traffic_up || after.up_rate > 0);
    }
}
