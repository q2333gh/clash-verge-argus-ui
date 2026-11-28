//! Mihomo `/traffic` 实时速率（HTTP 流或 WebSocket 等价推送）。
//!
//! 契约（MetaCubeX Mihomo API）：
//! - `GET /traffic`：每秒一条 JSON（HTTP chunked **或** WebSocket）
//! - 字段：`up`/`down` = B/s；可选 `upTotal`/`downTotal` = 累计字节
//! - Secret：HTTP 用 `Authorization: Bearer`；WS 也可用 `?token=`
//!
//! 本实现优先用 **HTTP 流**（与 WS 同 schema，无需额外 WS crate）。
//! 读不到新鲜样本时，由 `Host::tick` 回退到 `/connections` totals 差分。

use std::io::{BufRead, BufReader, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::Deserialize;

/// `/traffic` 单条推送。
#[derive(Debug, Clone, Deserialize)]
pub struct TrafficPayload {
    #[serde(default)]
    pub up: u64,
    #[serde(default)]
    pub down: u64,
    #[serde(default, rename = "upTotal")]
    pub up_total: Option<u64>,
    #[serde(default, rename = "downTotal")]
    pub down_total: Option<u64>,
}

/// 最近一次成功样本。
#[derive(Debug, Clone)]
pub struct TrafficSample {
    pub up_rate: u64,
    pub down_rate: u64,
    pub up_total: Option<u64>,
    pub down_total: Option<u64>,
    pub at: Instant,
}

#[derive(Debug, Default)]
struct FeedState {
    sample: Option<TrafficSample>,
    last_err: Option<String>,
}

/// 后台订阅 `/traffic`；UI/Host 只读 [`TrafficFeed::latest`]。
#[derive(Debug)]
pub struct TrafficFeed {
    state: Arc<Mutex<FeedState>>,
    stop: Arc<AtomicBool>,
    join: Mutex<Option<JoinHandle<()>>>,
}

impl TrafficFeed {
    /// 启动后台线程；`base` 形如 `http://127.0.0.1:9090`。
    pub fn start(base: impl Into<String>, secret: Option<String>) -> Self {
        let base = base.into().trim_end_matches('/').to_string();
        let state = Arc::new(Mutex::new(FeedState::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let state_t = Arc::clone(&state);
        let stop_t = Arc::clone(&stop);
        let join = thread::Builder::new()
            .name("cvau-traffic".into())
            .spawn(move || traffic_loop(base, secret, state_t, stop_t))
            .ok();
        Self {
            state,
            stop,
            join: Mutex::new(join),
        }
    }

    /// 若样本年龄 ≤ `max_age` 则返回。
    pub fn latest(&self, max_age: Duration) -> Option<TrafficSample> {
        let g = self.state.lock().ok()?;
        let s = g.sample.as_ref()?;
        if s.at.elapsed() <= max_age {
            Some(s.clone())
        } else {
            None
        }
    }

    pub fn last_error(&self) -> Option<String> {
        self.state.lock().ok().and_then(|g| g.last_err.clone())
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Ok(mut g) = self.join.lock() {
            if let Some(h) = g.take() {
                let _ = h.join();
            }
        }
    }
}

impl Drop for TrafficFeed {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

fn traffic_loop(
    base: String,
    secret: Option<String>,
    state: Arc<Mutex<FeedState>>,
    stop: Arc<AtomicBool>,
) {
    let url = format!("{base}/traffic");
    while !stop.load(Ordering::SeqCst) {
        match open_traffic_stream(&url, secret.as_deref()) {
            Ok(reader) => {
                if let Ok(mut g) = state.lock() {
                    g.last_err = None;
                }
                consume_stream(reader, &state, &stop);
            }
            Err(e) => {
                if let Ok(mut g) = state.lock() {
                    g.last_err = Some(e);
                }
                sleep_interruptible(Duration::from_secs(2), &stop);
            }
        }
    }
}

fn open_traffic_stream(url: &str, secret: Option<&str>) -> Result<Box<dyn Read + Send>, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_millis(800))
        // 流式：单次读超时略长于推送间隔；整体不设过短 timeout。
        .timeout_read(Duration::from_secs(5))
        .build();
    let mut req = agent.get(url);
    if let Some(s) = secret {
        if !s.is_empty() {
            req = req.set("Authorization", &format!("Bearer {s}"));
        }
    }
    let resp = req.call().map_err(|e| format!("GET {url}: {e}"))?;
    Ok(Box::new(resp.into_reader()))
}

fn consume_stream(reader: Box<dyn Read + Send>, state: &Mutex<FeedState>, stop: &AtomicBool) {
    let mut buf = BufReader::new(reader);
    let mut line = String::new();
    while !stop.load(Ordering::SeqCst) {
        line.clear();
        match buf.read_line(&mut line) {
            Ok(0) => break, // EOF → 重连
            Ok(_) => {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                match serde_json::from_str::<TrafficPayload>(trimmed) {
                    Ok(p) => {
                        if let Ok(mut g) = state.lock() {
                            g.sample = Some(TrafficSample {
                                up_rate: p.up,
                                down_rate: p.down,
                                up_total: p.up_total,
                                down_total: p.down_total,
                                at: Instant::now(),
                            });
                            g.last_err = None;
                        }
                    }
                    Err(e) => {
                        if let Ok(mut g) = state.lock() {
                            g.last_err = Some(format!("traffic json: {e}"));
                        }
                    }
                }
            }
            Err(e) => {
                if let Ok(mut g) = state.lock() {
                    g.last_err = Some(format!("traffic read: {e}"));
                }
                break;
            }
        }
    }
}

fn sleep_interruptible(dur: Duration, stop: &AtomicBool) {
    let step = Duration::from_millis(100);
    let mut left = dur;
    while !stop.load(Ordering::SeqCst) && !left.is_zero() {
        let slice = left.min(step);
        thread::sleep(slice);
        left = left.saturating_sub(slice);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_traffic_payload_minimal() {
        let p: TrafficPayload = serde_json::from_str(r#"{"up":100,"down":200}"#).unwrap();
        assert_eq!(p.up, 100);
        assert_eq!(p.down, 200);
        assert!(p.up_total.is_none());
    }

    #[test]
    fn parse_traffic_payload_with_totals() {
        let p: TrafficPayload =
            serde_json::from_str(r#"{"up":1,"down":2,"upTotal":10,"downTotal":20}"#).unwrap();
        assert_eq!(p.up_total, Some(10));
        assert_eq!(p.down_total, Some(20));
    }
}
