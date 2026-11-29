//! Mihomo `/traffic` 实时速率（HTTP NDJSON 流 ≡ WS schema）。
//! 读不到新鲜样本时，由 `Host::tick` 回退到 `/connections` totals 差分。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::util::{consume_ndjson_lines, open_bearer_stream, run_reconnect_loop};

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
    run_reconnect_loop(
        &stop,
        || open_bearer_stream(&url, secret.as_deref(), Duration::from_secs(5)),
        || {
            if let Ok(mut g) = state.lock() {
                g.last_err = None;
            }
        },
        |e| {
            if let Ok(mut g) = state.lock() {
                g.last_err = Some(e);
            }
        },
        |reader| {
            consume_ndjson_lines(
                reader,
                &stop,
                |trimmed| match serde_json::from_str::<TrafficPayload>(trimmed) {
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
                },
                |e| {
                    if let Ok(mut g) = state.lock() {
                        g.last_err = Some(format!("traffic {e}"));
                    }
                },
            );
        },
    );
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
