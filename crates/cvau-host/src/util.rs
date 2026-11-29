//! 宿主侧小工具：字节格式化、可中断 sleep、Bearer NDJSON 流。

use std::io::{BufRead, BufReader, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

/// 人类可读字节量（B / KB / MB / GB）。
pub fn format_bytes(n: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let v = n as f64;
    if v >= GB {
        format!("{:.2} GB", v / GB)
    } else if v >= MB {
        format!("{:.1} MB", v / MB)
    } else if v >= KB {
        format!("{:.0} KB", v / KB)
    } else {
        format!("{n} B")
    }
}

/// 分段 sleep，便于后台 feed 在 `stop` 置位后尽快退出。
pub(crate) fn sleep_interruptible(dur: Duration, stop: &AtomicBool) {
    let step = Duration::from_millis(100);
    let mut left = dur;
    while !stop.load(Ordering::SeqCst) && !left.is_zero() {
        let slice = left.min(step);
        thread::sleep(slice);
        left = left.saturating_sub(slice);
    }
}

/// `GET url` + 可选 `Authorization: Bearer`，返回可读 body（NDJSON 流）。
pub(crate) fn open_bearer_stream(
    url: &str,
    secret: Option<&str>,
    read_timeout: Duration,
) -> Result<Box<dyn Read + Send>, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_millis(800))
        .timeout_read(read_timeout)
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

/// 读 NDJSON 行直到 EOF / stop / 读错误；`on_line` 处理非空行。
pub(crate) fn consume_ndjson_lines(
    reader: Box<dyn Read + Send>,
    stop: &AtomicBool,
    mut on_line: impl FnMut(&str),
    mut on_read_err: impl FnMut(String),
) {
    let mut buf = BufReader::new(reader);
    let mut line = String::new();
    while !stop.load(Ordering::SeqCst) {
        line.clear();
        match buf.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {
                let trimmed = line.trim();
                if !trimmed.is_empty() {
                    on_line(trimmed);
                }
            }
            Err(e) => {
                on_read_err(format!("read: {e}"));
                break;
            }
        }
    }
}

/// 连接循环：打开流 → 消费 → 失败则 sleep 重试，直到 stop。
pub(crate) fn run_reconnect_loop(
    stop: &AtomicBool,
    mut connect: impl FnMut() -> Result<Box<dyn Read + Send>, String>,
    mut on_connected: impl FnMut(),
    mut on_connect_err: impl FnMut(String),
    mut on_stream: impl FnMut(Box<dyn Read + Send>),
) {
    while !stop.load(Ordering::SeqCst) {
        match connect() {
            Ok(reader) => {
                on_connected();
                on_stream(reader);
            }
            Err(e) => {
                on_connect_err(e);
                sleep_interruptible(Duration::from_secs(2), stop);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_bytes_thresholds() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1 KB");
        assert_eq!(format_bytes(1536), "2 KB");
        assert_eq!(format_bytes(1024 * 1024), "1.0 MB");
        assert_eq!(format_bytes(1024 * 1024 * 1024), "1.00 GB");
    }

    /// 属性：格式串必带单位后缀。
    #[test]
    fn format_bytes_always_mentions_unit() {
        for n in [
            0u64,
            1,
            1023,
            1024,
            1024 * 1024 - 1,
            1024 * 1024,
            u64::MAX / 2,
        ] {
            let s = format_bytes(n);
            assert!(
                s.ends_with(" B") || s.ends_with(" KB") || s.ends_with(" MB") || s.ends_with(" GB"),
                "unexpected unit in {s}"
            );
        }
    }
}
