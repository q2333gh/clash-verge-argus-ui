//! Home 迷你流量曲线（Argus 取向：采样时钟 + 连续 scroll + Δt-EMA）。
//!
//! - 输入：`UiSnapshot.rate_history`（Host tick `push`）
//! - 显示缓冲：`eased_*` 以 Δt-normalized EMA 追 `target_*`
//! - 水平：连续 scroll phase（非 FIFO 整列跳变）；采样 `u + phase`
//! - 路径：Argus **monotone cubic** + 像素距离场 AA（形状语言不变）
//! - 位图在 eased / phase 实质变化时重建

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use cvau_host::RateHistory;
use gpui::RenderImage;
use image::{Frame, RgbaImage};
use tiny_skia::{Color, Paint, PathBuilder, Pixmap, Stroke, Transform};

use crate::motion::{advance_scroll_phase, display_lag_ms, ema_alpha, SAMPLE_INTERVAL_MS};

/// 位图宽高（逻辑像素）。
pub const CHART_W: u32 = 240;
pub const CHART_H: u32 = 56;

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
///
/// `tangents` 须与 `ys` 等长（[`monotone_tangents`]）；`paint_band` 每带预计算一次，
/// 避免按像素重复 `O(n)` 切线分配（旧路径约 3×width 次重建）。
fn sample_monotone(ys: &[f32], tangents: &[f32], u: f32) -> f32 {
    let n = ys.len();
    if n == 0 {
        return 0.0;
    }
    if n == 1 {
        return ys[0];
    }
    debug_assert_eq!(tangents.len(), n);
    let last = (n - 1) as f32;
    let f = (u.clamp(0.0, 1.0) * last).clamp(0.0, last);
    let i = f.floor() as usize;
    let j = (i + 1).min(n - 1);
    let t = f - i as f32;
    if i == j {
        return ys[i];
    }
    let y0 = ys[i];
    let y1 = ys[j];
    let m0 = tangents[i]; // dy/d(index); span=1 → span*m = m
    let m1 = tangents[j];
    let t2 = t * t;
    let t3 = t2 * t;
    let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10 = t3 - 2.0 * t2 + t;
    let h01 = -2.0 * t3 + 3.0 * t2;
    let h11 = t3 - t2;
    (h00 * y0 + h10 * m0 + h01 * y1 + h11 * m1).clamp(0.0, 1.0)
}

/// 浅色图表纸底（历史 sand；非 window-bg，保留曲线区轻微暖调）。
const LIGHT_CHART_BG: [u8; 4] = [0xf7, 0xf5, 0xf0, 0xff];
const LIGHT_MIDLINE: [u8; 4] = [0xc8, 0xc4, 0xbc, 0xff];
/// 深色：对齐 theme.json `window-bg`，避免浅砂底在 Dark Home 露白边。
const DARK_CHART_BG: [u8; 4] = [0x20, 0x20, 0x20, 0xff];
const DARK_MIDLINE: [u8; 4] = [0x5c, 0x5c, 0x5c, 0xff];

/// 按调色板亮度选 sparkline 纸底 / 中线（opaque RGBA8）。
pub fn sparkline_surface_for_palette(p: crate::theme::Palette) -> ([u8; 4], [u8; 4]) {
    let lum = p.window_bg.r + p.window_bg.g + p.window_bg.b;
    if lum < 1.5 {
        (DARK_CHART_BG, DARK_MIDLINE)
    } else {
        (LIGHT_CHART_BG, LIGHT_MIDLINE)
    }
}

/// 缓存：目标序列 + 缓动显示序列 + 连续 scroll phase。
///
/// 热路径：tiny-skia `Pixmap` → GPUI `RenderImage`（BGRA 像素直传），**不** `encode_png`。
/// `RenderImage::new` 每次新 `ImageId`；旧帧必须 [`drain_stale_images`] + `App::drop_image`
/// 否则 atlas 仍会无界涨（与 v0.1.19 PNG/`remove_asset` 泄漏同类）。
#[derive(Debug)]
pub struct SparklineCache {
    pub last_seq: u64,
    pub up: String,
    pub down: String,
    /// 当前帧可复用的 GPUI 已解码图（render 禁止每帧新建）。
    image: Option<Arc<RenderImage>>,
    /// 被替换下来的旧图，交给 UI ticker `drop_image`。
    stale_images: Vec<Arc<RenderImage>>,
    /// 上一帧 pixmap 内容指纹；相同则复用 Arc，避免无意义 atlas 上传。
    pixels_hash: Option<u64>,
    pixmap: Option<Pixmap>,
    /// 图表纸底 / 中线（主题感知；默认浅色 sand）。
    bg_rgba: [u8; 4],
    midline_rgba: [u8; 4],
    target_up: Vec<f32>,
    target_down: Vec<f32>,
    eased_up: Vec<f32>,
    eased_down: Vec<f32>,
    /// Scroll phase in sample units (fractional). Advances with wall ms / interval.
    scroll_phase: f64,
    /// 缓动或 scroll 未完成时为 true（供 ticker 继续 `advance_dt`）。
    pub animating: bool,
}

impl Default for SparklineCache {
    fn default() -> Self {
        Self {
            last_seq: 0,
            up: String::new(),
            down: String::new(),
            image: None,
            stale_images: Vec::new(),
            pixels_hash: None,
            pixmap: None,
            bg_rgba: LIGHT_CHART_BG,
            midline_rgba: LIGHT_MIDLINE,
            target_up: Vec::new(),
            target_down: Vec::new(),
            eased_up: Vec::new(),
            eased_down: Vec::new(),
            scroll_phase: 0.0,
            animating: false,
        }
    }
}

impl Clone for SparklineCache {
    fn clone(&self) -> Self {
        Self {
            last_seq: self.last_seq,
            up: self.up.clone(),
            down: self.down.clone(),
            image: self.image.clone(),
            // 不复制 stale：clone 是快照用途，避免双路径重复 drop_image。
            stale_images: Vec::new(),
            pixels_hash: self.pixels_hash,
            pixmap: self.pixmap.as_ref().and_then(|p| {
                let mut n = Pixmap::new(p.width(), p.height())?;
                n.data_mut().copy_from_slice(p.data());
                Some(n)
            }),
            bg_rgba: self.bg_rgba,
            midline_rgba: self.midline_rgba,
            target_up: self.target_up.clone(),
            target_down: self.target_down.clone(),
            eased_up: self.eased_up.clone(),
            eased_down: self.eased_down.clone(),
            scroll_phase: self.scroll_phase,
            animating: self.animating,
        }
    }
}

impl SparklineCache {
    /// Current scroll phase in sample units (for tests / diagnostics).
    pub fn scroll_phase(&self) -> f64 {
        self.scroll_phase
    }

    /// 当前可绘制的 GPUI 图（同一 `Arc` 跨帧复用）。
    pub fn gpui_image(&self) -> Option<Arc<RenderImage>> {
        self.image.clone()
    }

    /// 取出待驱逐的旧 `RenderImage`（须在有 `App`/`Window` 时逐个 `drop_image`）。
    pub fn drain_stale_images(&mut self) -> Vec<Arc<RenderImage>> {
        std::mem::take(&mut self.stale_images)
    }

    /// 测试 / 诊断：当前 `RenderImage` 的 GPUI `ImageId`。
    pub fn gpui_image_id(&self) -> Option<u64> {
        self.image.as_ref().map(|img| img.id.0 as u64)
    }

    /// 测试：是否已有可绘制帧（替代旧 `png.is_some()`）。
    pub fn has_frame(&self) -> bool {
        self.image.is_some()
    }

    /// 测试：pixmap 像素指纹（视觉变化检测）。
    pub fn pixels_hash(&self) -> Option<u64> {
        self.pixels_hash
    }

    /// 当前纸底 RGBA8（测试 / 诊断）。
    pub fn bg_rgba(&self) -> [u8; 4] {
        self.bg_rgba
    }

    /// 同步主题纸底 / 中线；有变化则强制重绘并返回 true。
    pub fn set_surface_colors(&mut self, bg: [u8; 4], midline: [u8; 4]) -> bool {
        if self.bg_rgba == bg && self.midline_rgba == midline {
            return false;
        }
        self.bg_rgba = bg;
        self.midline_rgba = midline;
        self.rebuild_image();
        true
    }

    /// 从 [`Palette`] 同步表面色（Dark 用 window-bg，Light 保留 sand）。
    pub fn sync_palette(&mut self, p: crate::theme::Palette) -> bool {
        let (bg, mid) = sparkline_surface_for_palette(p);
        self.set_surface_colors(bg, mid)
    }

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

    fn max_scroll_lead() -> f64 {
        (display_lag_ms() / SAMPLE_INTERVAL_MS).max(1.0)
    }

    /// Host 采样后：更新目标并 rebase scroll；首次/测试可 `snap=true` 立即对齐。
    pub fn sync(&mut self, history: &RateHistory) -> bool {
        self.sync_ex(history, false)
    }

    /// `snap`：测试 / 首帧立刻贴目标，避免多帧才看得见曲线。
    pub fn sync_ex(&mut self, history: &RateHistory, snap: bool) -> bool {
        let prev_seq = self.last_seq;
        let seq_changed = history.sample_seq != prev_seq;
        if seq_changed {
            let delta = history.sample_seq.wrapping_sub(prev_seq);
            // FIFO 前进 δ 列：消费等量 scroll phase，保持水平连续。
            self.scroll_phase = (self.scroll_phase - delta as f64).max(0.0);
        }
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

        if snap || self.image.is_none() {
            self.eased_up = self.target_up.clone();
            self.eased_down = self.target_down.clone();
            self.animating = false;
            self.rebuild_image();
            return true;
        }
        if !seq_changed {
            // Host idle 跳过重复 0/0 采样：勿重启 animating / notify 风暴。
            return false;
        }
        // Ease + scroll 交给 advance_dt（与中间帧同一律）。
        self.animating = true;
        true
    }

    /// 固定 50ms 帧的兼容入口（测试）。
    pub fn advance(&mut self) -> bool {
        self.advance_dt(50.0)
    }

    /// 用真实 Δt（ms）推进 Y-EMA 与连续 scroll；未动则 false。
    pub fn advance_dt(&mut self, dt_ms: f64) -> bool {
        if self.target_up.is_empty() {
            self.animating = false;
            return false;
        }
        let phase_before = self.scroll_phase;
        self.scroll_phase =
            advance_scroll_phase(self.scroll_phase, dt_ms).min(Self::max_scroll_lead());
        let alpha = ema_alpha(dt_ms);
        let d1 = Self::ease_pair(&mut self.eased_up, &self.target_up, alpha);
        let d2 = Self::ease_pair(&mut self.eased_down, &self.target_down, alpha);
        let y_moved = d1.max(d2) > 0.004;
        let x_moved = (self.scroll_phase - phase_before).abs() > 1e-9;
        let moved = y_moved || x_moved;
        self.animating = y_moved || self.scroll_phase + 1e-9 < Self::max_scroll_lead();
        if !moved {
            return false;
        }
        self.rebuild_image();
        true
    }

    fn rebuild_image(&mut self) {
        self.full_redraw();
        let Some(pm) = self.pixmap.as_ref() else {
            return;
        };
        let hash = hash_bytes(pm.data());
        if self.pixels_hash == Some(hash) && self.image.is_some() {
            // 像素未变：复用 Arc，不分配新 ImageId / 不进 stale。
            return;
        }
        self.pixels_hash = Some(hash);
        let new_image = pixmap_to_render_image(pm);
        if let Some(old) = self.image.take() {
            self.stale_images.push(old);
        }
        self.image = Some(new_image);
    }

    fn ensure_pixmap(&mut self) -> &mut Pixmap {
        if self.pixmap.is_none() {
            let mut pm = Pixmap::new(CHART_W, CHART_H).expect("pixmap");
            let [r, g, b, a] = self.bg_rgba;
            pm.fill(Color::from_rgba8(r, g, b, a));
            self.pixmap = Some(pm);
        }
        self.pixmap.as_mut().expect("pixmap")
    }

    fn full_redraw(&mut self) {
        let up = self.eased_up.clone();
        let down = self.eased_down.clone();
        let phase = self.scroll_phase;
        let bg = self.bg_rgba;
        let midline = self.midline_rgba;
        let pm = self.ensure_pixmap();
        let [r, g, b, a] = bg;
        pm.fill(Color::from_rgba8(r, g, b, a));
        if up.is_empty() {
            paint_midline(pm, midline);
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
            phase,
        );
        paint_band(
            pm,
            &down,
            mid,
            h,
            false,
            Color::from_rgba8(0x1c, 0x7e, 0xd6, 0xff),
            pad,
            phase,
        );
        paint_midline(pm, midline);
    }
}

/// Argus taskbar_draw::sparkline: per-pixel distance-field AA (fill + stroke).
/// Curve Y from monotone sample across columns — fractional scroll phase only.
#[allow(clippy::too_many_arguments)]
fn paint_band(
    pm: &mut Pixmap,
    values: &[f32],
    top: f32,
    bottom: f32,
    grow_up: bool,
    color: Color,
    pad: f32,
    scroll_phase: f64,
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
    let phase_u = if n < 2 {
        0.0
    } else {
        (scroll_phase as f32) / (n - 1) as f32
    };
    let lag_u = if n < 2 {
        0.0
    } else {
        (display_lag_ms() / SAMPLE_INTERVAL_MS) as f32 / (n - 1) as f32
    };

    let y_at = |v: f32| -> f32 {
        let amp = band * v.clamp(0.0, 1.0);
        if grow_up {
            baseline - amp
        } else {
            baseline + amp
        }
    };

    // Once per band — paint samples this hundreds of times per frame.
    let tangents = monotone_tangents(values);

    let curve_y = |x: f32| -> f32 {
        let u = if w <= 1.0 {
            0.0
        } else {
            (x / (w - 1.0)).clamp(0.0, 1.0)
        };
        // Continuous scroll: sample at u + phase, with Argus lag so newest isn't glued right.
        let sample_u = (u + phase_u - lag_u).clamp(0.0, 1.0);
        y_at(sample_monotone(values, tangents.as_slice(), sample_u))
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

fn paint_midline(pm: &mut Pixmap, rgba: [u8; 4]) {
    let mid = pm.height() as f32 * 0.5;
    let mut paint = Paint::default();
    paint.set_color(Color::from_rgba8(rgba[0], rgba[1], rgba[2], rgba[3]));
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

fn hash_bytes(data: &[u8]) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    data.hash(&mut hasher);
    hasher.finish()
}

/// tiny-skia 预乘 RGBA → GPUI `RenderImage` 期望的直通 BGRA（对齐 gpui SVG 路径）。
fn pixmap_to_render_image(pm: &Pixmap) -> Arc<RenderImage> {
    let w = pm.width();
    let h = pm.height();
    let mut data = pm.data().to_vec();
    for px in data.chunks_exact_mut(4) {
        // swap_rgba_pa_to_bgra（gpui `color.rs`，非 pub）
        px.swap(0, 2);
        if px[3] > 0 {
            let a = px[3] as f32 / 255.0;
            px[0] = (px[0] as f32 / a) as u8;
            px[1] = (px[1] as f32 / a) as u8;
            px[2] = (px[2] as f32 / a) as u8;
        }
    }
    let buf = RgbaImage::from_raw(w, h, data).expect("sparkline pixmap size");
    Arc::new(RenderImage::new([Frame::new(buf)]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::{ema_alpha, scroll_velocity_px_per_ms, STUB_OMEGA_DOWN, STUB_OMEGA_UP};
    use cvau_host::RateHistory;

    #[test]
    fn cache_rebuilds_only_on_new_sample() {
        let mut h = RateHistory::new();
        h.push(100, 200);
        let mut c = SparklineCache::default();
        assert!(c.sync_ex(&h, true));
        let up1 = c.up.clone();
        assert!(c.has_frame());
        // same seq：再 sync 仍可 redraw（缓动），但 up 文案不变
        let _ = c.sync_ex(&h, true);
        assert_eq!(c.up, up1);
        h.push(300, 400);
        assert!(c.sync_ex(&h, true));
        assert_ne!(c.up, up1);
        assert!(c.has_frame());
        assert!(c.pixels_hash().is_some());
    }

    #[test]
    fn empty_history_sync_marks_dot() {
        let h = RateHistory::new();
        let mut c = SparklineCache::default();
        assert!(c.sync_ex(&h, true));
        assert_eq!(c.up, "·");
        assert!(c.has_frame());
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
        let tg = monotone_tangents(&ys);
        assert!((sample_monotone(&ys, &tg, 0.0) - 0.0).abs() < 1e-5);
        assert!((sample_monotone(&ys, &tg, 1.0) - 0.5).abs() < 1e-5);
    }

    #[test]
    fn advance_eases_toward_target() {
        let mut h = RateHistory::new();
        h.push(0, 0);
        let mut c = SparklineCache::default();
        c.sync_ex(&h, true);
        h.push(10_000, 10_000);
        c.sync_ex(&h, false); // targets only; ease via advance_dt
        let before = c.eased_up.last().copied().unwrap_or(0.0);
        assert!(c.advance_dt(50.0) || before > 0.0);
        let after = c.eased_up.last().copied().unwrap_or(0.0);
        assert!(after >= before);
    }

    #[test]
    fn continuous_path_keeps_frame() {
        let mut h = RateHistory::new();
        let mut c = SparklineCache::default();
        for i in 0..5u64 {
            h.push(1_000 * i, 2_000 * i);
            assert!(c.sync_ex(&h, true));
        }
        assert!(c.has_frame());
    }

    #[test]
    fn sparkline_full_redraw_on_scale_jump() {
        let mut h = RateHistory::new();
        let mut c = SparklineCache::default();
        for _ in 0..16 {
            h.push(100, 100);
            assert!(c.sync_ex(&h, true));
        }
        let before = c.pixels_hash();
        h.push(10_000, 10_000);
        assert!(c.sync_ex(&h, true));
        assert!(c.has_frame());
        assert_ne!(c.pixels_hash(), before);
    }

    #[test]
    fn hermite_mid_between_neighbors() {
        let ys = [0.0f32, 1.0];
        let tg = monotone_tangents(&ys);
        let mid = sample_monotone(&ys, &tg, 0.5);
        assert!(mid > 0.4 && mid < 0.6);
    }

    /// SPEC §5.1: frozen Y → scroll phase advances linearly vs wall time (±5% / 5s).
    #[test]
    fn constant_scroll_velocity_no_staircase() {
        let mut h = RateHistory::new();
        for _ in 0..60 {
            h.push(1_000, 1_000);
        }
        let mut c = SparklineCache::default();
        c.sync_ex(&h, true);
        assert!((c.scroll_phase() - 0.0).abs() < 1e-12);

        let v = scroll_velocity_px_per_ms(CHART_W as f32, 60);
        let mut t_ms = 0.0;
        // Uneven frame lengths — must NOT produce 500ms staircase in phase.
        let frames: [f64; 8] = [30.0, 70.0, 40.0, 60.0, 55.0, 45.0, 80.0, 20.0];
        let mut i = 0;
        while t_ms < 5000.0 {
            let dt = frames[i % frames.len()].min(5000.0 - t_ms);
            i += 1;
            c.advance_dt(dt);
            t_ms += dt;
            let expected_phase = t_ms / SAMPLE_INTERVAL_MS;
            let expected_capped = expected_phase.min(SparklineCache::max_scroll_lead());
            let got = c.scroll_phase();
            let err = (got - expected_capped).abs() / expected_capped.max(1e-9);
            assert!(
                err <= 0.05 || (got - expected_capped).abs() < 1e-9,
                "t={t_ms} got={got} expected={expected_capped} err={err}"
            );
        }
        // Over 5s at 500ms interval → 10 sample units if uncapped; lead cap is 2.5.
        assert!((c.scroll_phase() - SparklineCache::max_scroll_lead()).abs() < 1e-9);
        let _ = v; // velocity helper is the source of truth for px/ms
    }

    /// SPEC §5.2: uneven frame delays → eased series matches `1 - e^(-Δt/τ)`.
    #[test]
    fn dt_normalized_ema_matches_formula() {
        let mut h = RateHistory::new();
        h.push(0, 0);
        let mut c = SparklineCache::default();
        c.sync_ex(&h, true);
        h.push(10_000, 0);
        c.sync_ex(&h, false);
        // After sync without snap, eased still at old target (0).
        let start = c.eased_up.last().copied().unwrap_or(-1.0);
        assert!(start < 0.05, "start={start}");

        let target = *c.target_up.last().unwrap_or(&1.0);
        let delays = [17.0, 83.0, 40.0, 11.0, 99.0];
        let mut remaining = 1.0f32;
        for dt in delays {
            c.advance_dt(dt);
            remaining *= 1.0 - ema_alpha(dt);
            let got = c.eased_up.last().copied().unwrap_or(0.0);
            let expected = target * (1.0 - remaining);
            assert!(
                (got - expected).abs() < 0.02,
                "got={got} expected={expected} remaining={remaining}"
            );
        }
    }

    /// SPEC §5.3: stub primary lobe spacing stable under scroll (no bunching of phase).
    #[test]
    fn stub_period_phase_spacing_stable() {
        // Primary T ≈ 2π/0.55 ≈ 11.42s → samples at 500ms ≈ 22.8 / lobe.
        let samples_per_lobe =
            std::f64::consts::TAU / STUB_OMEGA_UP / (SAMPLE_INTERVAL_MS / 1000.0);
        assert!(
            samples_per_lobe >= 16.0,
            "samples_per_lobe={samples_per_lobe}"
        );
        let mut phase = 0.0;
        let mut deltas = Vec::new();
        for _ in 0..40 {
            let before = phase;
            phase = advance_scroll_phase(phase, 50.0);
            deltas.push(phase - before);
        }
        let mean = deltas.iter().sum::<f64>() / deltas.len() as f64;
        for d in &deltas {
            assert!(
                (d - mean).abs() / mean < 0.01,
                "phase step bunched: d={d} mean={mean}"
            );
        }
        let _ = STUB_OMEGA_DOWN;
    }

    /// SPEC §5.5: motion constants module is the shared source of truth.
    #[test]
    fn motion_constants_shared() {
        assert!((SAMPLE_INTERVAL_MS - 500.0).abs() < 1e-12);
        assert!((display_lag_ms() - 1250.0).abs() < 1e-12);
        assert!((STUB_OMEGA_UP - 0.55).abs() < 1e-12);
        assert!((STUB_OMEGA_DOWN - 0.37).abs() < 1e-12);
    }

    /// SPEC §5.6: monotone peak tangent still zero under fractional phase sampling.
    #[test]
    fn fractional_phase_preserves_monotone_peak() {
        let ys = [0.2f32, 1.0, 0.3];
        let t = monotone_tangents(&ys);
        assert!(t[1].abs() < f32::EPSILON);
        // Sampling near the peak with phase offset still uses same tangents.
        let mid = sample_monotone(&ys, &t, 0.5);
        assert!(mid > 0.9, "peak sample {mid}");
    }

    #[test]
    fn sync_rebases_scroll_phase_on_new_sample() {
        let mut h = RateHistory::new();
        for _ in 0..8 {
            h.push(500, 500);
        }
        let mut c = SparklineCache::default();
        c.sync_ex(&h, true);
        c.advance_dt(250.0); // phase → 0.5
        assert!((c.scroll_phase() - 0.5).abs() < 1e-9);
        h.push(500, 500);
        c.sync_ex(&h, false);
        assert!(
            c.scroll_phase() < 1e-9,
            "phase should consume 1.0 on sample, got {}",
            c.scroll_phase()
        );
    }

    /// 不变量：多次重建后 cache 仅持有 1 份当前 RenderImage；旧图进入 stale 待 drop_image。
    #[test]
    fn sparkline_image_arc_single_live_slot() {
        let mut h = RateHistory::new();
        let mut c = SparklineCache::default();
        for i in 0..40u64 {
            h.push(100 + i * 17, 200 + i * 13);
            c.sync_ex(&h, true);
            // 动画帧也会重建
            let _ = c.advance_dt(50.0);
        }
        assert!(c.gpui_image().is_some());
        assert!(c.has_frame());
        let stale = c.drain_stale_images();
        assert!(
            !stale.is_empty(),
            "expected replaced frames in stale, got {}",
            stale.len()
        );
        // 再 drain 应为空；live 槽仍恰好一份
        assert!(c.drain_stale_images().is_empty());
        assert_eq!(c.gpui_image().iter().count(), 1);
        let id = c.gpui_image_id().expect("image id");
        let hash = c.pixels_hash();
        // 同像素重建不应再堆 stale / 换 ImageId
        c.rebuild_image();
        assert_eq!(c.pixels_hash(), hash);
        assert!(c.drain_stale_images().is_empty());
        assert_eq!(c.gpui_image_id(), Some(id));
    }

    #[test]
    fn rebuild_skips_png_encode() {
        // 回归：热路径不得再持有 / 依赖 PNG 缓冲。
        let mut h = RateHistory::new();
        h.push(1_000, 2_000);
        let mut c = SparklineCache::default();
        c.sync_ex(&h, true);
        assert!(c.has_frame());
        assert!(c.gpui_image().is_some());
        // 字段级：无 png；仅 RenderImage + pixmap hash
        assert!(c.pixels_hash().is_some());
    }

    #[test]
    fn sparkline_surface_follows_dark_palette() {
        use crate::theme::Palette;
        let light = sparkline_surface_for_palette(Palette::light());
        let dark = sparkline_surface_for_palette(Palette::dark());
        assert_eq!(light.0, LIGHT_CHART_BG);
        assert_eq!(dark.0, DARK_CHART_BG);
        assert_ne!(light.0, dark.0);

        let mut c = SparklineCache::default();
        assert_eq!(c.bg_rgba(), LIGHT_CHART_BG);
        assert!(c.sync_palette(Palette::dark()));
        assert_eq!(c.bg_rgba(), DARK_CHART_BG);
        // 空历史仍重绘纸底；角像素应贴近 dark bg（中线不在角上）。
        c.sync_ex(&RateHistory::new(), true);
        let pm = c.pixmap.as_ref().expect("pixmap after sync");
        let px = pm.pixel(0, 0).expect("corner");
        assert_eq!([px.red(), px.green(), px.blue(), px.alpha()], DARK_CHART_BG);
        assert!(!c.sync_palette(Palette::dark())); // idempotent
    }
}
