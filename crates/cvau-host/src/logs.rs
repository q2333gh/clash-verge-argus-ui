//! Mihomo `/logs` 实时日志（HTTP 流 ≡ WS schema）。
//!
//! 契约（MetaCubeX Mihomo / Clash Meta external-controller）：
//! - `GET /logs?level=<debug|info|warning|error|silent>`：NDJSON 流
//! - 每行：`{"type":"info","payload":"..."}`（`type` = 级别）
//! - Secret：`Authorization: Bearer`（与 `/traffic` 相同）
//!
//! 无核心 / stub：由 Host 填 stub 行，不启本订阅。

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use serde::Deserialize;

use crate::LogRow;

/// `/logs` 单条推送。
#[derive(Debug, Clone, Deserialize)]
pub struct LogPayload {
    #[serde(default, rename = "type")]
    pub typ: String,
    #[serde(default)]
    pub payload: String,
}

const CAP: usize = 500;

#[derive(Debug, Default)]
struct FeedState {
    lines: VecDeque<LogRow>,
    seq: u64,
    last_err: Option<String>,
}

/// 后台订阅 `/logs`；Host 经 [`LogsFeed::drain_into`] 合并进快照。
#[derive(Debug)]
pub struct LogsFeed {
    state: Arc<Mutex<FeedState>>,
    stop: Arc<AtomicBool>,
    join: Mutex<Option<JoinHandle<()>>>,
}

impl LogsFeed {
    pub fn start(base: impl Into<String>, secret: Option<String>, level: &str) -> Self {
        let base = base.into().trim_end_matches('/').to_string();
        let level = level.to_string();
        let state = Arc::new(Mutex::new(FeedState::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let state_t = Arc::clone(&state);
        let stop_t = Arc::clone(&stop);
        let join = thread::Builder::new()
            .name("cvau-logs".into())
            .spawn(move || logs_loop(base, secret, level, state_t, stop_t))
            .ok();
        Self {
            state,
            stop,
            join: Mutex::new(join),
        }
    }

    /// 把新行追加到 `out`（保留既有；总量上限 CAP）。返回是否有新增。
    pub fn drain_into(&self, out: &mut Vec<LogRow>) -> bool {
        let Ok(mut g) = self.state.lock() else {
            return false;
        };
        if g.lines.is_empty() {
            return false;
        }
        let mut changed = false;
        while let Some(row) = g.lines.pop_front() {
            out.push(row);
            changed = true;
        }
        if out.len() > CAP {
            let drain = out.len() - CAP;
            out.drain(0..drain);
        }
        changed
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

impl Drop for LogsFeed {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

fn logs_loop(
    base: String,
    secret: Option<String>,
    level: String,
    state: Arc<Mutex<FeedState>>,
    stop: Arc<AtomicBool>,
) {
    let url = format!("{base}/logs?level={level}");
    while !stop.load(Ordering::SeqCst) {
        match open_logs_stream(&url, secret.as_deref()) {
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

fn open_logs_stream(url: &str, secret: Option<&str>) -> Result<Box<dyn Read + Send>, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_millis(800))
        .timeout_read(Duration::from_secs(30))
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
            Ok(0) => break,
            Ok(_) => {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                match serde_json::from_str::<LogPayload>(trimmed) {
                    Ok(p) => {
                        if let Ok(mut g) = state.lock() {
                            g.seq = g.seq.wrapping_add(1);
                            let id = format!("L{}", g.seq);
                            g.lines.push_back(LogRow {
                                id,
                                level: normalize_level(&p.typ),
                                message: p.payload,
                            });
                            while g.lines.len() > CAP {
                                g.lines.pop_front();
                            }
                            g.last_err = None;
                        }
                    }
                    Err(e) => {
                        if let Ok(mut g) = state.lock() {
                            g.last_err = Some(format!("logs json: {e}"));
                        }
                    }
                }
            }
            Err(e) => {
                if let Ok(mut g) = state.lock() {
                    g.last_err = Some(format!("logs read: {e}"));
                }
                break;
            }
        }
    }
}

fn normalize_level(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "debug" | "dbg" => "debug".into(),
        "info" | "information" => "info".into(),
        "warning" | "warn" => "warning".into(),
        "error" | "err" => "error".into(),
        "" => "info".into(),
        other => other.to_string(),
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
    fn parse_log_payload() {
        let p: LogPayload =
            serde_json::from_str(r#"{"type":"warning","payload":"hello"}"#).unwrap();
        assert_eq!(p.typ, "warning");
        assert_eq!(p.payload, "hello");
        assert_eq!(normalize_level("WARN"), "warning");
    }
}
