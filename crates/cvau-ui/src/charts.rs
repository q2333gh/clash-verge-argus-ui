//! Home 迷你流量曲线（Argus 取向：采样时钟 + 缓冲，忌每帧重绘 path）。
//!
//! - 输入：`UiSnapshot.rate_history`（Host tick 才 `push`）
//! - 输出：sparkline 字符串；仅当 `sample_seq` 变化时重建（见 [`SparklineCache`]）
//! - 无 WS / 无 `/traffic` 时：仍读同一缓冲（stub 或 totals-delta 采样）

use cvau_host::RateHistory;

/// 块字符阶梯（低→高）。
const BARS: &[char] = &['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];

/// 按采样缓冲生成下行速率 sparkline（采样驱动，非帧驱动）。
pub fn sparkline_down(history: &RateHistory) -> String {
    sparkline_of(history, |(_, d)| d)
}

pub fn sparkline_up(history: &RateHistory) -> String {
    sparkline_of(history, |(u, _)| u)
}

fn sparkline_of(history: &RateHistory, pick: impl Fn((u64, u64)) -> u64) -> String {
    let max = history.max_rate().max(1);
    let mut out = String::with_capacity(history.len());
    for sample in history.iter() {
        let v = pick(sample);
        let idx = ((v as f64 / max as f64) * (BARS.len() - 1) as f64).round() as usize;
        out.push(BARS[idx.min(BARS.len() - 1)]);
    }
    if out.is_empty() {
        "·".into()
    } else {
        out
    }
}

/// 缓存：仅 `sample_seq` 变化时重建字符串（对齐 Argus「帧只平移 / 采样才重绘」）。
#[derive(Debug, Clone, Default)]
pub struct SparklineCache {
    pub last_seq: u64,
    pub up: String,
    pub down: String,
}

impl SparklineCache {
    pub fn sync(&mut self, history: &RateHistory) -> bool {
        if self.last_seq == history.sample_seq && !self.up.is_empty() {
            return false;
        }
        self.last_seq = history.sample_seq;
        self.up = sparkline_up(history);
        self.down = sparkline_down(history);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cvau_host::RateHistory;

    #[test]
    fn cache_rebuilds_only_on_new_sample() {
        let mut h = RateHistory::new();
        h.push(100, 200);
        let mut c = SparklineCache::default();
        assert!(c.sync(&h));
        let up1 = c.up.clone();
        assert!(!c.sync(&h));
        assert_eq!(c.up, up1);
        h.push(300, 400);
        assert!(c.sync(&h));
        assert_ne!(c.up, up1);
    }

    #[test]
    fn empty_history_is_dot() {
        let h = RateHistory::new();
        assert_eq!(sparkline_down(&h), "·");
    }
}
