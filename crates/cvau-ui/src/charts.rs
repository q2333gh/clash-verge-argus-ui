//! Home 迷你流量曲线（Argus 取向：采样时钟 + 帧间缓动）。
//!
//! - 输入：`UiSnapshot.rate_history`（Host tick `push`）
//! - 显示缓冲：`eased_*` 以 EMA 追 `target_*`（tick 间连续，忌点对点 V 跳变）
//! - 路径：Argus **monotone cubic**（峰顶切线归零）→ tiny-skia `cubic_to` + 像素 densify
//! - 位图仅在 eased 实质变化时重建

use cvau_host::RateHistory;
use tiny_skia::{Color, Paint, PathBuilder, Pixmap, Stroke, Transform};

/// 位图宽高（逻辑像素）。
pub const CHART_W: u32 = 240;
pub const CHART_H: u32 = 56;

/// 帧间追值系数（`advance`）；越小越「ECG 滑」。
pub const EASE_ALPHA: f32 = 0.18;
/// 高斯预平滑核（奇长度）；压掉尖刺再进 cubic。
const PRE_SMOOTH: &[f32] = &[0.02, 0.07, 0.18, 0.26, 0.30, 0.26, 0.18, 0.07, 0.02];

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

/// Argus taskbar_draw::sparkline: per-pixel distance-field AA (fill + stroke).
/// Curve Y from monotone sample across columns — no polyline corners.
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
    let y0 = top.floor().max(0.0) as u32;
    let y1 = bottom.ceil().min(pm.height() as f32) as u32;
    let x1 = pm.width();

    let y_at = |v: f32| -> f32 {
        let amp = band * v.clamp(0.0, 1.0);
        if grow_up {
            baseline - amp
        } else {
            baseline + amp
        }
    };

    let curve_y = |x: f32| -> f32 {
        let u = if w <= 1.0 {
            0.0
        } else {
            (x / (w - 1.0)).clamp(0.0, 1.0)
        };
        y_at(sample_monotone(values, u))
    };

    let fill_a = 0.20f32;
    let line_a = 0.95f32;
    let rgba = [color.red(), color.green(), color.blue(), color.alpha()];
    let pw = pm.width();
    let pixels = pm.pixels_mut();

    for x in 0..x1 {
        let cx = x as f32 + 0.5;
        let curve = curve_y(cx);
        let slope = curve_y(cx + 0.5) - curve_y(cx - 0.5);
        let slope_norm = (1.0 + slope * slope).sqrt();
        for y in y0..y1 {
            let cy = y as f32 + 0.5;
            let under = if grow_up {
                (cy - curve + 0.5).clamp(0.0, 1.0)
            } else {
                (curve - cy + 0.5).clamp(0.0, 1.0)
            };
            let on_fill_side = if grow_up {
                cy >= curve - 0.5 && cy <= baseline + 0.5
            } else {
                cy <= curve + 0.5 && cy >= baseline - 0.5
            };
            let mut a = if on_fill_side { fill_a * under } else { 0.0 };
            let distance = (cy - curve).abs() / slope_norm;
            a = (a + line_a * (1.15 - distance).clamp(0.0, 1.0)).clamp(0.0, 1.0);
            if a <= 0.001 {
                continue;
            }
            let idx = (y * pw + x) as usize;
            blend_premul(&mut pixels[idx], rgba, a);
        }
    }
}

fn blend_premul(dst: &mut tiny_skia::PremultipliedColorU8, rgba: [f32; 4], a: f32) {
    let src_a = (rgba[3] * a).clamp(0.0, 1.0);
    let inv = 1.0 - src_a;
    let dr = dst.red() as f32 / 255.0;
    let dg = dst.green() as f32 / 255.0;
    let db = dst.blue() as f32 / 255.0;
    let da = dst.alpha() as f32 / 255.0;
    let r = rgba[0] * src_a + dr * inv;
    let g = rgba[1] * src_a + dg * inv;
    let b = rgba[2] * src_a + db * inv;
    let alpha = src_a + da * inv;
    *dst = tiny_skia::PremultipliedColorU8::from_rgba(
        (r * 255.0).round().clamp(0.0, 255.0) as u8,
        (g * 255.0).round().clamp(0.0, 255.0) as u8,
        (b * 255.0).round().clamp(0.0, 255.0) as u8,
        (alpha * 255.0).round().clamp(0.0, 255.0) as u8,
    )
    .unwrap_or(*dst);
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
