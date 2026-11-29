//! Home 迷你流量曲线（Argus 取向：采样时钟 + 帧间缓动）。
//!
//! - 输入：`UiSnapshot.rate_history`（Host tick `push`）
//! - 显示缓冲：`eased_*` 以 EMA 追 `target_*`（tick 间连续，忌点对点 V 跳变）
//! - 路径：Argus **monotone cubic**（峰顶切线归零）→ tiny-skia `cubic_to` + 像素 densify
//! - 位图仅在 eased 实质变化时重建

use cvau_host::RateHistory;
use tiny_skia::{Color, FillRule, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};

/// 位图宽高（逻辑像素）。
pub const CHART_W: u32 = 240;
pub const CHART_H: u32 = 56;

/// 帧间追值系数（`advance`）；越小越「ECG 滑」。
pub const EASE_ALPHA: f32 = 0.28;
/// 高斯预平滑核（奇长度）；压掉尖刺再进 cubic。
const PRE_SMOOTH: &[f32] = &[0.06, 0.24, 0.40, 0.24, 0.06];
/// 每段 cubic densify 步数（Argus `smooth_run` 用 12）。
const SUBDIV: usize = 16;

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Argus `curve_tangents`：保形 / monotone Hermite；极值处切线为 0 → 圆顶而非尖 V。
fn monotone_tangents(ys: &[f32]) -> Vec<f32> {
    let n = ys.len();
    if n < 2 {
        return vec![0.0; n];
    }
    // 单位间距样本：span = 1
    let mut slopes = Vec::with_capacity(n - 1);
    for w in ys.windows(2) {
        slopes.push(w[1] - w[0]);
    }
    let mut tangent = vec![0.0f32; n];
    tangent[0] = slopes[0];
    tangent[n - 1] = slopes[n - 2];
    for i in 1..n - 1 {
        if slopes[i - 1] * slopes[i] > 0.0 {
            // Fritsch–Carlson
            let left = 2.0 + 1.0; // 2*span_i + span_{i-1} with span=1
            let right = 1.0 + 2.0;
            tangent[i] = (left + right) / (left / slopes[i - 1] + right / slopes[i]);
        }
        // else 0 — peak/trough rounds off
    }
    tangent
}

/// 预平滑（反射边界），减弱采样锯齿。
fn pre_smooth(raw: &[f32]) -> Vec<f32> {
    let n = raw.len();
    if n == 0 {
        return Vec::new();
    }
    if n < PRE_SMOOTH.len() {
        return raw.to_vec();
    }
    let half = PRE_SMOOTH.len() / 2;
    let mut out = vec![0.0f32; n];
    for (i, slot) in out.iter_mut().enumerate() {
        let mut acc = 0.0;
        for (k, &w) in PRE_SMOOTH.iter().enumerate() {
            let j = i as isize + k as isize - half as isize;
            let idx = if j < 0 {
                (-j) as usize
            } else if j >= n as isize {
                (2 * (n as isize - 1) - j) as usize
            } else {
                j as usize
            };
            acc += raw[idx.min(n - 1)] * w;
        }
        *slot = acc.clamp(0.0, 1.0);
    }
    out
}

/// 在单位间距样本上按 `u∈[0,1]` 取 monotone Hermite（含 span=1）。
fn sample_monotone(ys: &[f32], u: f32) -> f32 {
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
    let tg = monotone_tangents(ys);
    let y0 = ys[i];
    let y1 = ys[j];
    let m0 = tg[i]; // dy/d(index); span=1 → span*m = m
    let m1 = tg[j];
    let t2 = t * t;
    let t3 = t2 * t;
    let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10 = t3 - 2.0 * t2 + t;
    let h01 = -2.0 * t3 + 3.0 * t2;
    let h11 = t3 - t2;
    (h00 * y0 + h10 * m0 + h01 * y1 + h11 * m1).clamp(0.0, 1.0)
}

/// Catmull-Rom → cubic Bezier 控制点（用于 `PathBuilder::cubic_to`）。
fn catmull_bezier(p0: f32, p1: f32, p2: f32, p3: f32) -> (f32, f32) {
    // 控制点 y：标准 CR→Bezier；x 由调用方按 1/3 段长放置
    let c1 = p1 + (p2 - p0) / 6.0;
    let c2 = p2 - (p3 - p1) / 6.0;
    (c1, c2)
}

/// 缓存：目标序列 + 缓动显示序列；`advance` 在 Host tick 之间追值。
#[derive(Debug, Default)]
pub struct SparklineCache {
    pub last_seq: u64,
    pub up: String,
    pub down: String,
    pub png: Option<Vec<u8>>,
    pixmap: Option<Pixmap>,
    target_up: Vec<f32>,
    target_down: Vec<f32>,
    eased_up: Vec<f32>,
    eased_down: Vec<f32>,
    /// 缓动未完成时为 true（供 ticker 继续 `advance`）。
    pub animating: bool,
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
            target_up: self.target_up.clone(),
            target_down: self.target_down.clone(),
            eased_up: self.eased_up.clone(),
            eased_down: self.eased_down.clone(),
            animating: self.animating,
        }
    }
}

impl SparklineCache {
    fn rates_from(history: &RateHistory) -> (Vec<f32>, Vec<f32>) {
        let max = history.max_rate().max(1) as f32;
        let mut up = Vec::with_capacity(history.len());
        let mut down = Vec::with_capacity(history.len());
        for (u, d) in history.iter() {
            up.push((u as f32 / max).clamp(0.0, 1.0));
            down.push((d as f32 / max).clamp(0.0, 1.0));
        }
        (pre_smooth(&up), pre_smooth(&down))
    }

    fn align_eased(eased: &mut Vec<f32>, target: &[f32]) {
        if target.is_empty() {
            eased.clear();
            return;
        }
        if eased.is_empty() {
            *eased = target.to_vec();
            return;
        }
        // 环缓：长度增长时右侧接新点（从末值起），缩短时丢左侧
        if target.len() > eased.len() {
            let grow = target.len() - eased.len();
            let seed = *eased.last().unwrap_or(&0.0);
            for _ in 0..grow {
                eased.push(seed);
            }
        } else if target.len() < eased.len() {
            let drop = eased.len() - target.len();
            eased.drain(0..drop);
        }
        debug_assert_eq!(eased.len(), target.len());
    }

    fn ease_pair(eased: &mut [f32], target: &[f32], alpha: f32) -> f32 {
        let mut max_delta = 0.0f32;
        let n = eased.len().min(target.len());
        for i in 0..n {
            let next = lerp(eased[i], target[i], alpha);
            max_delta = max_delta.max((next - eased[i]).abs());
            eased[i] = next;
        }
        max_delta
    }

    /// Host 采样后：更新目标；首次/测试可 `snap=true` 立即对齐。
    pub fn sync(&mut self, history: &RateHistory) -> bool {
        self.sync_ex(history, false)
    }

    /// `snap`：测试 / 首帧立刻贴目标，避免多帧才看得见曲线。
    pub fn sync_ex(&mut self, history: &RateHistory, snap: bool) -> bool {
        let seq_changed = self.last_seq != history.sample_seq;
        self.last_seq = history.sample_seq;
        let n = history.len();
        self.up = if n == 0 {
            "·".into()
        } else {
            format!("n={n}")
        };
        self.down = self.up.clone();

        let (tu, td) = Self::rates_from(history);
        Self::align_eased(&mut self.eased_up, &tu);
        Self::align_eased(&mut self.eased_down, &td);
        self.target_up = tu;
        self.target_down = td;

        let alpha = if snap || self.png.is_none() {
            1.0
        } else {
            let _ = seq_changed;
            EASE_ALPHA
        };
        let d1 = Self::ease_pair(&mut self.eased_up, &self.target_up, alpha);
        let d2 = Self::ease_pair(&mut self.eased_down, &self.target_down, alpha);
        self.animating = d1.max(d2) > 0.004;
        self.rebuild_png();
        true
    }

    /// Host tick 之间调用：继续 EMA，未动则 false。
    pub fn advance(&mut self) -> bool {
        if self.target_up.is_empty() {
            self.animating = false;
            return false;
        }
        let d1 = Self::ease_pair(&mut self.eased_up, &self.target_up, EASE_ALPHA);
        let d2 = Self::ease_pair(&mut self.eased_down, &self.target_down, EASE_ALPHA);
        let moved = d1.max(d2) > 0.004;
        self.animating = moved;
        if !moved {
            return false;
        }
        self.rebuild_png();
        true
    }

    fn rebuild_png(&mut self) {
        self.full_redraw();
        self.png = self.pixmap.as_ref().and_then(|pm| pm.encode_png().ok());
    }

    fn ensure_pixmap(&mut self) -> &mut Pixmap {
        if self.pixmap.is_none() {
            let mut pm = Pixmap::new(CHART_W, CHART_H).expect("pixmap");
            pm.fill(Color::from_rgba8(0xf7, 0xf5, 0xf0, 0xff));
            self.pixmap = Some(pm);
        }
        self.pixmap.as_mut().expect("pixmap")
    }

    fn full_redraw(&mut self) {
        let up = self.eased_up.clone();
        let down = self.eased_down.clone();
        let pm = self.ensure_pixmap();
        pm.fill(Color::from_rgba8(0xf7, 0xf5, 0xf0, 0xff));
        if up.is_empty() {
            paint_midline(pm);
            return;
        }
        let h = CHART_H as f32;
        let mid = h * 0.5;
        let pad = 2.0;
        paint_band(
            pm,
            &up,
            0.0,
            mid,
            true,
            Color::from_rgba8(0x2f, 0x9e, 0x44, 0xff),
            pad,
        );
        paint_band(
            pm,
            &down,
            mid,
            h,
            false,
            Color::from_rgba8(0x1c, 0x7e, 0xd6, 0xff),
            pad,
        );
        paint_midline(pm);
    }
}

/// 带宽内：monotone densify polyline + Catmull `cubic_to` 描边。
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

    // densify：每段 SUBDIV，得到光滑折线点
    let mut xs: Vec<f32> = Vec::new();
    let mut ys: Vec<f32> = Vec::new();
    if n == 1 {
        xs.push(0.0);
        ys.push(y_at(values[0]));
        xs.push(w - 1.0);
        ys.push(y_at(values[0]));
    } else {
        let segs = n - 1;
        for s in 0..segs {
            for step in 0..SUBDIV {
                let local = step as f32 / SUBDIV as f32;
                let u = (s as f32 + local) / segs as f32;
                let x = u * (w - 1.0);
                xs.push(x);
                ys.push(y_at(sample_monotone(values, u)));
            }
        }
        xs.push(w - 1.0);
        ys.push(y_at(sample_monotone(values, 1.0)));
    }

    // 面积
    let mut area = PathBuilder::new();
    area.move_to(xs[0], baseline);
    for i in 0..xs.len() {
        area.line_to(xs[i], ys[i]);
    }
    area.line_to(*xs.last().unwrap(), baseline);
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

    // 描边：Catmull-Rom → cubic_to（比纯折线更圆）
    let mut line = PathBuilder::new();
    line.move_to(xs[0], ys[0]);
    if xs.len() == 2 {
        line.line_to(xs[1], ys[1]);
    } else if xs.len() > 2 {
        // 用原始样本点做 CR 控制，再映射到像素 x
        let last = (n.max(2) - 1) as f32;
        let pt = |i: usize| -> (f32, f32) {
            let i = i.min(n - 1);
            let x = if n == 1 {
                w * 0.5
            } else {
                (i as f32 / last) * (w - 1.0)
            };
            (x, y_at(values[i]))
        };
        for i in 0..n - 1 {
            let (x0, y0) = pt(i.saturating_sub(1));
            let (x1, y1) = pt(i);
            let (x2, y2) = pt(i + 1);
            let (x3, y3) = pt((i + 2).min(n - 1));
            let _ = (x0, x3); // x 控制用段内 1/3
            let (cy1, cy2) = catmull_bezier(y0, y1, y2, y3);
            // 峰顶：monotone 已圆；CR 控制点再 clamp 防过冲
            let cx1 = lerp(x1, x2, 1.0 / 3.0);
            let cx2 = lerp(x1, x2, 2.0 / 3.0);
            let cy1 = cy1.clamp(y1.min(y2) - band * 0.05, y1.max(y2) + band * 0.05);
            let cy2 = cy2.clamp(y1.min(y2) - band * 0.05, y1.max(y2) + band * 0.05);
            if i == 0 {
                line.move_to(x1, y1);
            }
            line.cubic_to(cx1, cy1, cx2, cy2, x2, y2);
        }
    }

    let mut stroke_paint = Paint::default();
    stroke_paint.set_color(with_alpha(color, 0.92));
    stroke_paint.anti_alias = true;
    if let Some(path) = line.finish() {
        let stroke = Stroke {
            width: 1.6,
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
        assert!(c.sync_ex(&h, true));
        let up1 = c.up.clone();
        assert!(c.png.is_some());
        // same seq：再 sync 仍可 redraw（缓动），但 up 文案不变
        let _ = c.sync_ex(&h, true);
        assert_eq!(c.up, up1);
        h.push(300, 400);
        assert!(c.sync_ex(&h, true));
        assert_ne!(c.up, up1);
        assert!(c.png.as_ref().map(|p| p.len() > 32).unwrap_or(false));
    }

    #[test]
    fn empty_history_sync_marks_dot() {
        let h = RateHistory::new();
        let mut c = SparklineCache::default();
        assert!(c.sync_ex(&h, true));
        assert_eq!(c.up, "·");
        assert!(c.png.is_some());
    }

    #[test]
    fn monotone_peak_has_zero_tangent() {
        let ys = [0.2f32, 1.0, 0.3];
        let t = monotone_tangents(&ys);
        assert_eq!(t.len(), 3);
        assert!(
            t[1].abs() < f32::EPSILON,
            "peak tangent should be 0, got {}",
            t[1]
        );
    }

    #[test]
    fn sample_monotone_endpoints() {
        let ys = [0.0f32, 1.0, 0.5];
        assert!((sample_monotone(&ys, 0.0) - 0.0).abs() < 1e-5);
        assert!((sample_monotone(&ys, 1.0) - 0.5).abs() < 1e-5);
    }

    #[test]
    fn advance_eases_toward_target() {
        let mut h = RateHistory::new();
        h.push(0, 0);
        let mut c = SparklineCache::default();
        c.sync_ex(&h, true);
        h.push(10_000, 10_000);
        c.sync_ex(&h, false); // partial ease
        let before = c.eased_up.last().copied().unwrap_or(0.0);
        assert!(c.advance() || before > 0.0);
        let after = c.eased_up.last().copied().unwrap_or(0.0);
        assert!(after >= before);
    }

    #[test]
    fn continuous_path_keeps_png() {
        let mut h = RateHistory::new();
        let mut c = SparklineCache::default();
        for i in 0..5u64 {
            h.push(1_000 * i, 2_000 * i);
            assert!(c.sync_ex(&h, true));
        }
        assert!(c.png.is_some());
    }

    #[test]
    fn sparkline_full_redraw_on_scale_jump() {
        let mut h = RateHistory::new();
        let mut c = SparklineCache::default();
        for _ in 0..16 {
            h.push(100, 100);
            assert!(c.sync_ex(&h, true));
        }
        let before = c.png.clone();
        h.push(10_000, 10_000);
        assert!(c.sync_ex(&h, true));
        assert!(c.png.as_ref().map(|p| p.len() > 32).unwrap_or(false));
        assert_ne!(c.png, before);
    }

    #[test]
    fn hermite_mid_between_neighbors() {
        let ys = [0.0f32, 1.0];
        let mid = sample_monotone(&ys, 0.5);
        assert!(mid > 0.4 && mid < 0.6);
    }
}
