//! Home 迷你流量曲线（Argus 取向：采样时钟 + 缓冲，忌每帧重绘 path）。
//!
//! - 输入：`UiSnapshot.rate_history`（Host tick 才 `push`）
//! - 输出：块字符 sparkline + tiny-skia PNG 位图；仅当 `sample_seq` 变化时重建
//! - 位图：新采样优先「左移缓存 + 只画右缘新列」（平移取向）；量程剧变则全量重绘
//! - 无 WS / 无 `/traffic` 时：仍读同一缓冲（stub 或 totals-delta 采样）

use cvau_host::RateHistory;
use tiny_skia::{Color, Paint, PathBuilder, Pixmap, Stroke, Transform};

/// 块字符阶梯（低→高）。
const BARS: &[char] = &['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];

/// 位图宽高（逻辑像素）。
pub const CHART_W: u32 = 240;
pub const CHART_H: u32 = 56;
/// 每个采样占的列宽（像素）。
const COL_W: u32 = 4;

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

/// 缓存：仅 `sample_seq` 变化时重建字符串与位图（对齐 Argus「帧只平移 / 采样才重绘」）。
#[derive(Debug, Default)]
pub struct SparklineCache {
    pub last_seq: u64,
    pub up: String,
    pub down: String,
    /// PNG 字节（供 `gpui::img(Image::from_bytes(...))`）。
    pub png: Option<Vec<u8>>,
    /// 上次量程（用于判断是否需全量重绘）。
    last_max: u64,
    /// 内部 pixmap（滚动平移用）。
    pixmap: Option<Pixmap>,
}

impl Clone for SparklineCache {
    fn clone(&self) -> Self {
        Self {
            last_seq: self.last_seq,
            up: self.up.clone(),
            down: self.down.clone(),
            png: self.png.clone(),
            last_max: self.last_max,
            pixmap: self.pixmap.as_ref().and_then(|p| {
                let mut n = Pixmap::new(p.width(), p.height())?;
                n.data_mut().copy_from_slice(p.data());
                Some(n)
            }),
        }
    }
}

impl SparklineCache {
    /// 若 `sample_seq` 未变则返回 false；否则重建并返回 true。
    pub fn sync(&mut self, history: &RateHistory) -> bool {
        if self.last_seq == history.sample_seq && self.png.is_some() && !self.up.is_empty() {
            return false;
        }
        let prev_seq = self.last_seq;
        self.last_seq = history.sample_seq;
        self.up = sparkline_up(history);
        self.down = sparkline_down(history);

        let max = history.max_rate().max(1);
        let seq_delta = history.sample_seq.wrapping_sub(prev_seq);
        let cols = (CHART_W / COL_W) as usize;
        // 样本未铺满整幅时全量重绘（避免左移把左侧列冲掉）；铺满后才「左移 + 右缘新列」。
        let filled = history.len() >= cols;
        let can_scroll = self.pixmap.is_some()
            && filled
            && seq_delta == 1
            && scale_compatible(self.last_max, max);

        if can_scroll {
            if let Some(sample) = history.iter().last() {
                self.scroll_paint_column(sample, max);
            }
        } else {
            self.full_redraw(history, max);
        }
        self.last_max = max;
        self.png = self.pixmap.as_ref().and_then(|pm| pm.encode_png().ok());
        true
    }

    fn ensure_pixmap(&mut self) -> &mut Pixmap {
        if self.pixmap.is_none() {
            let mut pm = Pixmap::new(CHART_W, CHART_H).expect("pixmap");
            pm.fill(Color::from_rgba8(0xf7, 0xf5, 0xf0, 0xff));
            self.pixmap = Some(pm);
        }
        self.pixmap.as_mut().expect("pixmap")
    }

    fn full_redraw(&mut self, history: &RateHistory, max: u64) {
        let pm = self.ensure_pixmap();
        pm.fill(Color::from_rgba8(0xf7, 0xf5, 0xf0, 0xff));
        let samples: Vec<_> = history.iter().collect();
        if samples.is_empty() {
            return;
        }
        let cols = (CHART_W / COL_W) as usize;
        let start = samples.len().saturating_sub(cols);
        for (i, sample) in samples[start..].iter().enumerate() {
            let x = (i as u32) * COL_W;
            paint_column(pm, x, *sample, max);
        }
    }

    /// 左移 COL_W，右侧画最新采样列。
    fn scroll_paint_column(&mut self, sample: (u64, u64), max: u64) {
        let pm = self.ensure_pixmap();
        let w = pm.width();
        let h = pm.height();
        let shift = COL_W;
        // 逐行 memmove 左移
        let stride = (w * 4) as usize;
        let data = pm.data_mut();
        for y in 0..h as usize {
            let row = y * stride;
            let src = row + (shift as usize) * 4;
            let dst = row;
            let len = (w.saturating_sub(shift) as usize) * 4;
            if src + len <= data.len() && dst + len <= data.len() {
                data.copy_within(src..src + len, dst);
            }
        }
        // 清空右缘
        let x0 = w.saturating_sub(shift);
        fill_rect(
            pm,
            x0,
            0,
            shift,
            h,
            Color::from_rgba8(0xf7, 0xf5, 0xf0, 0xff),
        );
        paint_column(pm, x0, sample, max);
    }
}

fn scale_compatible(old: u64, new: u64) -> bool {
    if old == 0 || new == 0 {
        return false;
    }
    let lo = old.min(new) as f64;
    let hi = old.max(new) as f64;
    hi / lo < 1.8
}

fn paint_column(pm: &mut Pixmap, x: u32, sample: (u64, u64), max: u64) {
    let (up, down) = sample;
    let h = pm.height() as f32;
    let mid = h * 0.5;
    let up_h = ((up as f64 / max as f64) * (mid as f64 - 2.0)).max(1.0) as f32;
    let down_h = ((down as f64 / max as f64) * (mid as f64 - 2.0)).max(1.0) as f32;

    // ↑ upload：上半区，自中线向上
    let up_y = (mid - up_h).max(0.0);
    fill_rect(
        pm,
        x,
        up_y as u32,
        COL_W.saturating_sub(1).max(1),
        up_h.ceil() as u32,
        Color::from_rgba8(0x2f, 0x9e, 0x44, 0xff), // Argus-ish upload green
    );
    // ↓ download：下半区，自中线向下
    fill_rect(
        pm,
        x,
        mid as u32,
        COL_W.saturating_sub(1).max(1),
        down_h.ceil() as u32,
        Color::from_rgba8(0x1c, 0x7e, 0xd6, 0xff), // download blue
    );

    // 中线
    let mut paint = Paint::default();
    paint.set_color(Color::from_rgba8(0xc8, 0xc4, 0xbc, 0xff));
    paint.anti_alias = false;
    let mut pb = PathBuilder::new();
    pb.move_to(0.0, mid);
    pb.line_to(pm.width() as f32, mid);
    if let Some(path) = pb.finish() {
        let stroke = Stroke {
            width: 1.0,
            ..Stroke::default()
        };
        pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}

fn fill_rect(pm: &mut Pixmap, x: u32, y: u32, w: u32, h: u32, color: Color) {
    if w == 0 || h == 0 {
        return;
    }
    let pw = pm.width();
    let ph = pm.height();
    let x1 = (x + w).min(pw);
    let y1 = (y + h).min(ph);
    let x0 = x.min(pw);
    let y0 = y.min(ph);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let pixel = color.premultiply().to_color_u8();
    let pixels = pm.pixels_mut();
    for yy in y0..y1 {
        for xx in x0..x1 {
            pixels[(yy * pw + xx) as usize] = pixel;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cvau_host::RateHistory;

    #[test]
    fn scale_compatible_table() {
        assert!(!scale_compatible(0, 10));
        assert!(!scale_compatible(10, 0));
        assert!(scale_compatible(100, 100));
        assert!(scale_compatible(100, 179));
        assert!(!scale_compatible(100, 180));
        assert!(!scale_compatible(100, 200));
    }

    #[test]
    fn cache_rebuilds_only_on_new_sample() {
        let mut h = RateHistory::new();
        h.push(100, 200);
        let mut c = SparklineCache::default();
        assert!(c.sync(&h));
        let up1 = c.up.clone();
        assert!(c.png.is_some());
        assert!(!c.sync(&h));
        assert_eq!(c.up, up1);
        h.push(300, 400);
        assert!(c.sync(&h));
        assert_ne!(c.up, up1);
        assert!(c.png.as_ref().map(|p| p.len() > 32).unwrap_or(false));
    }

    #[test]
    fn empty_history_is_dot() {
        let h = RateHistory::new();
        assert_eq!(sparkline_down(&h), "·");
    }

    #[test]
    fn scroll_path_keeps_png() {
        let mut h = RateHistory::new();
        let mut c = SparklineCache::default();
        for i in 0..5u64 {
            h.push(1_000 * i, 2_000 * i);
            assert!(c.sync(&h));
        }
        assert!(c.png.is_some());
    }

    /// 量程剧变（≥1.8×）强制全量重绘路径，仍产出 PNG。
    #[test]
    fn sparkline_full_redraw_on_scale_jump() {
        let cols = (CHART_W / COL_W) as usize;
        let mut h = RateHistory::new();
        let mut c = SparklineCache::default();
        for _ in 0..=cols {
            h.push(100, 100);
            assert!(c.sync(&h));
        }
        let before = c.png.clone();
        h.push(10_000, 10_000); // 100× jump → scale_compatible false
        assert!(c.sync(&h));
        assert!(c.png.as_ref().map(|p| p.len() > 32).unwrap_or(false));
        assert_ne!(c.png, before);
    }
}
