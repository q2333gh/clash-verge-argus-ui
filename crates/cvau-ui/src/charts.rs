//! Home 迷你流量曲线（Argus 取向：采样时钟 + 缓冲，忌每帧重绘 path）。
//!
//! - 输入：`UiSnapshot.rate_history`（Host tick 才 `push`）
//! - 输出：tiny-skia PNG 位图（cubic 平滑 ECG 曲线 + 面积）；仅当 `sample_seq` 变化时重建
//! - 位图：样本点 → monotone-ish cubic → 像素 densify（lerp），**不是**分列柱 / 块字符跳动
//! - 无 WS / 无 `/traffic` 时：仍读同一缓冲（stub 或 totals-delta 采样）

use cvau_host::RateHistory;
use tiny_skia::{Color, FillRule, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};

/// 位图宽高（逻辑像素）。
pub const CHART_W: u32 = 240;
pub const CHART_H: u32 = 56;

/// 相邻点切线（有限差分，供 cubic 控制点）。
fn tangents(ys: &[f32]) -> Vec<f32> {
    let n = ys.len();
    if n == 0 {
        return Vec::new();
    }
    let mut t = vec![0.0f32; n];
    if n == 1 {
        return t;
    }
    t[0] = ys[1] - ys[0];
    t[n - 1] = ys[n - 1] - ys[n - 2];
    for i in 1..n - 1 {
        t[i] = (ys[i + 1] - ys[i - 1]) * 0.5;
    }
    t
}

/// 在归一化样本上按参数 `u∈[0,1]` 取 cubic 插值高度。
fn sample_smooth(ys: &[f32], u: f32) -> f32 {
    let n = ys.len();
    if n == 0 {
        return 0.0;
    }
    if n == 1 {
        return ys[0];
    }
    let last = (n - 1) as f32;
    let f = (u.clamp(0.0, 1.0) * last).clamp(0.0, last);
    let i = f.floor() as usize;
    let j = (i + 1).min(n - 1);
    let t = f - i as f32;
    if i == j {
        return ys[i];
    }
    let tg = tangents(ys);
    // Hermite → cubic Bezier 等价采样
    let y0 = ys[i];
    let y1 = ys[j];
    let m0 = tg[i];
    let m1 = tg[j];
    let t2 = t * t;
    let t3 = t2 * t;
    let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10 = t3 - 2.0 * t2 + t;
    let h01 = -2.0 * t3 + 3.0 * t2;
    let h11 = t3 - t2;
    h00 * y0 + h10 * m0 + h01 * y1 + h11 * m1
}

/// 缓存：仅 `sample_seq` 变化时重建位图（对齐 Argus「采样才重绘」）。
#[derive(Debug, Default)]
pub struct SparklineCache {
    pub last_seq: u64,
    /// 兼容旧字段：样本数文案（UI 不再画块字符条）。
    pub up: String,
    pub down: String,
    /// PNG 字节（供 `gpui::img(Image::from_bytes(...))`）。
    pub png: Option<Vec<u8>>,
    /// 内部 pixmap。
    pixmap: Option<Pixmap>,
}

impl Clone for SparklineCache {
    fn clone(&self) -> Self {
        Self {
            last_seq: self.last_seq,
            up: self.up.clone(),
            down: self.down.clone(),
            png: self.png.clone(),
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
        if self.last_seq == history.sample_seq && self.png.is_some() {
            return false;
        }
        self.last_seq = history.sample_seq;
        let n = history.len();
        self.up = if n == 0 {
            "·".into()
        } else {
            format!("n={n}")
        };
        self.down = self.up.clone();

        let max = history.max_rate().max(1);
        self.full_redraw(history, max);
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

    /// 全量重绘：上半区上行、下半区下行，连续 polyline + area（Argus sparkline 取向）。
    fn full_redraw(&mut self, history: &RateHistory, max: u64) {
        let pm = self.ensure_pixmap();
        pm.fill(Color::from_rgba8(0xf7, 0xf5, 0xf0, 0xff));
        let samples: Vec<(u64, u64)> = history.iter().collect();
        if samples.is_empty() {
            paint_midline(pm);
            return;
        }

        let h = CHART_H as f32;
        let mid = h * 0.5;
        let pad = 2.0;
        let up_vals: Vec<f32> = samples
            .iter()
            .map(|(u, _)| ((*u as f64 / max as f64) as f32).clamp(0.0, 1.0))
            .collect();
        let down_vals: Vec<f32> = samples
            .iter()
            .map(|(_, d)| ((*d as f64 / max as f64) as f32).clamp(0.0, 1.0))
            .collect();

        // ↑ upload：中线向上（ECG 上半）
        paint_band(
            pm,
            &up_vals,
            0.0,
            mid,
            true,
            Color::from_rgba8(0x2f, 0x9e, 0x44, 0xff),
            pad,
        );
        // ↓ download：中线向下（ECG 下半）
        paint_band(
            pm,
            &down_vals,
            mid,
            h,
            false,
            Color::from_rgba8(0x1c, 0x7e, 0xd6, 0xff),
            pad,
        );
        paint_midline(pm);
    }
}

/// 在 `[top, bottom]` 带内画连续面积 + 描边。
/// `grow_up`：true = 自底边向上生长（上行）；false = 自顶边向下生长（下行）。
///
/// 曲线按像素列 **lerp** 相邻采样（对齐 Argus `taskbar_draw::sparkline`），
/// 再走 tiny-skia 抗锯齿 polyline/area——避免旧版 `COL_W` 柱状跳动。
fn paint_band(
    pm: &mut Pixmap,
    values: &[f32],
    top: f32,
    bottom: f32,
    grow_up: bool,
    color: Color,
    pad: f32,
) {
    let n = values.len();
    if n == 0 {
        return;
    }
    let w = pm.width() as f32;
    let band = (bottom - top - pad * 2.0).max(1.0);
    let baseline = if grow_up { bottom - pad } else { top + pad };

    let y_at = |v: f32| -> f32 {
        let amp = band * v.clamp(0.0, 1.0);
        if grow_up {
            baseline - amp
        } else {
            baseline + amp
        }
    };

    // 像素级 densify：cubic Hermite 平滑后再映射到带宽（Argus ECG 感）
    let sample_y = |x: f32| -> f32 {
        let u = if w <= 1.0 {
            0.0
        } else {
            (x / (w - 1.0)).clamp(0.0, 1.0)
        };
        y_at(sample_smooth(values, u).clamp(0.0, 1.0))
    };

    // 每列一个点 → 连续 polyline（比「每采样一柱」密得多）
    let cols = pm.width().max(2) as usize;
    let mut area = PathBuilder::new();
    let mut line = PathBuilder::new();
    let y0 = sample_y(0.0);
    area.move_to(0.0, baseline);
    area.line_to(0.0, y0);
    line.move_to(0.0, y0);
    for c in 1..cols {
        let x = c as f32;
        let y = sample_y(x);
        area.line_to(x, y);
        line.line_to(x, y);
    }
    area.line_to(w - 1.0, baseline);
    area.close();

    let mut fill_paint = Paint::default();
    fill_paint.set_color(with_alpha(color, 0.18));
    fill_paint.anti_alias = true;
    if let Some(path) = area.finish() {
        pm.fill_path(
            &path,
            &fill_paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }

    let mut stroke_paint = Paint::default();
    stroke_paint.set_color(with_alpha(color, 0.92));
    stroke_paint.anti_alias = true;
    if let Some(path) = line.finish() {
        let stroke = Stroke {
            width: 1.4,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        pm.stroke_path(&path, &stroke_paint, &stroke, Transform::identity(), None);
    }
}

fn with_alpha(c: Color, a: f32) -> Color {
    Color::from_rgba(c.red(), c.green(), c.blue(), a.clamp(0.0, 1.0)).unwrap_or(c)
}

fn paint_midline(pm: &mut Pixmap) {
    let mid = pm.height() as f32 * 0.5;
    let mut paint = Paint::default();
    paint.set_color(Color::from_rgba8(0xc8, 0xc4, 0xbc, 0xff));
    paint.anti_alias = true;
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
        assert!(c.png.is_some());
        assert!(!c.sync(&h));
        assert_eq!(c.up, up1);
        h.push(300, 400);
        assert!(c.sync(&h));
        assert_ne!(c.up, up1);
        assert!(c.png.as_ref().map(|p| p.len() > 32).unwrap_or(false));
    }

    #[test]
    fn empty_history_sync_marks_dot() {
        let h = RateHistory::new();
        let mut c = SparklineCache::default();
        assert!(c.sync(&h));
        assert_eq!(c.up, "·");
        assert!(c.png.is_some());
    }

    #[test]
    fn sample_smooth_endpoints() {
        let ys = [0.0f32, 1.0, 0.5];
        assert!((sample_smooth(&ys, 0.0) - 0.0).abs() < 1e-5);
        assert!((sample_smooth(&ys, 1.0) - 0.5).abs() < 1e-5);
        let mid = sample_smooth(&ys, 0.5);
        assert!(mid > 0.4 && mid < 1.1);
    }

    #[test]
    fn continuous_path_keeps_png() {
        let mut h = RateHistory::new();
        let mut c = SparklineCache::default();
        for i in 0..5u64 {
            h.push(1_000 * i, 2_000 * i);
            assert!(c.sync(&h));
        }
        assert!(c.png.is_some());
    }

    /// 量程剧变仍产出 PNG（全量连续曲线重绘）。
    #[test]
    fn sparkline_full_redraw_on_scale_jump() {
        let mut h = RateHistory::new();
        let mut c = SparklineCache::default();
        for _ in 0..16 {
            h.push(100, 100);
            assert!(c.sync(&h));
        }
        let before = c.png.clone();
        h.push(10_000, 10_000);
        assert!(c.sync(&h));
        assert!(c.png.as_ref().map(|p| p.len() > 32).unwrap_or(false));
        assert_ne!(c.png, before);
    }

    #[test]
    fn hermite_mid_between_neighbors() {
        let ys = [0.0f32, 1.0];
        let mid = sample_smooth(&ys, 0.5);
        assert!(mid > 0.4 && mid < 0.6);
    }
}
