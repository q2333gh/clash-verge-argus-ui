//! Mihomo `/logs` 实时日志（HTTP NDJSON 流 ≡ WS schema）。
//! stub / 无核心时由 Host 填 stub 行，不启本订阅。

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use serde::Deserialize;

use crate::util::{consume_ndjson_lines, open_bearer_stream, run_reconnect_loop};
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
    run_reconnect_loop(
        &stop,
        || open_bearer_stream(&url, secret.as_deref(), Duration::from_secs(30)),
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
                |trimmed| match serde_json::from_str::<LogPayload>(trimmed) {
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
                },
                |e| {
                    if let Ok(mut g) = state.lock() {
                        g.last_err = Some(format!("logs {e}"));
                    }
                },
            );
        },
    );
}

pub(crate) fn normalize_level(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "debug" | "dbg" => "debug".into(),
        "info" | "information" => "info".into(),
        "warning" | "warn" => "warning".into(),
        "error" | "err" => "error".into(),
        "" => "info".into(),
        other => other.to_string(),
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

    #[test]
    fn normalize_level_table() {
        let cases = [
            ("debug", "debug"),
            ("DBG", "debug"),
            ("info", "info"),
            ("INFORMATION", "info"),
            ("", "info"),
            ("warn", "warning"),
            ("WARNING", "warning"),
            ("err", "error"),
            ("ERROR", "error"),
            ("custom", "custom"),
        ];
        for (raw, want) in cases {
            assert_eq!(normalize_level(raw), want, "raw={raw}");
        }
    }

    /// 不变量：drain 后缓冲不超过 CAP（用手动注入验证上限逻辑）。
    #[test]
    fn drain_respects_cap() {
        let feed = LogsFeed {
            state: Arc::new(Mutex::new(FeedState::default())),
            stop: Arc::new(AtomicBool::new(false)),
            join: Mutex::new(None),
        };
        {
            let mut g = feed.state.lock().unwrap();
            for i in 0..(CAP + 50) {
                g.lines.push_back(LogRow {
                    id: format!("L{i}"),
                    level: "info".into(),
                    message: "x".into(),
                });
            }
        }
        let mut out = Vec::new();
        assert!(feed.drain_into(&mut out));
        assert_eq!(out.len(), CAP);
    }
}
