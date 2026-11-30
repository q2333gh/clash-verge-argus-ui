//! Home traffic sparkline motion constants (Argus chart timing, slimmed).
//!
//! Single source of truth for sample interval, continuous-scroll lag, EMA τ,
//! and stub wave ω — shared by stub/live display paths in `charts` / ticker.

use std::f64::consts::LN_2;

/// Host sample interval (stub & live) — SPEC Option A.
pub const SAMPLE_INTERVAL_MS: f64 = 500.0;

/// Argus `chartLagIntervals`.
pub const CHART_LAG_INTERVALS: f64 = 2.0;
/// Argus `chartLagSlackMs`.
pub const CHART_LAG_SLACK_MS: f64 = 250.0;

/// EMA half-life (ms). Alpha uses τ = half-life / ln(2) so remaining = ½ at τ_half.
pub const EMA_HALF_LIFE_MS: f64 = 200.0;

/// Stub wave angular rates (rad/s of the elapsed-time argument). Keep across 500 ms sample.
pub const STUB_OMEGA_UP: f64 = 0.55;
pub const STUB_OMEGA_DOWN: f64 = 0.37;

/// Display lag in ms: `chartLagIntervals × interval + chartLagSlackMs`.
pub fn display_lag_ms() -> f64 {
    CHART_LAG_INTERVALS * SAMPLE_INTERVAL_MS + CHART_LAG_SLACK_MS
}

/// Time constant τ (ms) for `alpha = 1 - e^(-Δt/τ)` given half-life.
pub fn ema_tau_ms() -> f64 {
    EMA_HALF_LIFE_MS / LN_2
}

/// Δt-normalized EMA blend factor toward target.
pub fn ema_alpha(dt_ms: f64) -> f32 {
    if dt_ms <= 0.0 {
        return 0.0;
    }
    let tau = ema_tau_ms();
    (1.0 - (-dt_ms / tau).exp()) as f32
}

/// Constant horizontal scroll velocity (px/ms) for N samples across `chart_w`.
/// `v = chart_w / ((N-1) × sample_interval_ms)`.
pub fn scroll_velocity_px_per_ms(chart_w: f32, n: usize) -> f64 {
    if n < 2 {
        return 0.0;
    }
    f64::from(chart_w) / (((n - 1) as f64) * SAMPLE_INTERVAL_MS)
}

/// Advance scroll phase (sample units) by wall Δt; returns new phase (unwrapped).
pub fn advance_scroll_phase(phase: f64, dt_ms: f64) -> f64 {
    if dt_ms <= 0.0 {
        return phase;
    }
    phase + dt_ms / SAMPLE_INTERVAL_MS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lag_matches_argus_formula_at_500ms() {
        assert!((display_lag_ms() - 1250.0).abs() < 1e-9);
    }

    #[test]
    fn ema_alpha_half_life_at_200ms() {
        let a = ema_alpha(EMA_HALF_LIFE_MS);
        // After one half-life, remaining = 1 - alpha ≈ 0.5
        let remaining = 1.0 - a;
        assert!(
            (remaining - 0.5).abs() < 0.02,
            "remaining={remaining} alpha={a}"
        );
    }

    #[test]
    fn ema_alpha_uneven_frames_compose() {
        // Two 25ms steps ≈ one 50ms step (within float tolerance).
        let a50 = ema_alpha(50.0);
        let a25 = ema_alpha(25.0);
        let composed = 1.0 - (1.0 - a25) * (1.0 - a25);
        assert!(
            (composed - a50).abs() < 1e-5,
            "composed={composed} a50={a50}"
        );
    }

    #[test]
    fn scroll_velocity_at_240x60_is_constant() {
        let v = scroll_velocity_px_per_ms(240.0, 60);
        // 240 / (59 * 500) ≈ 0.0081356 px/ms ≈ 8.14 px/s
        assert!((v - 240.0 / (59.0 * 500.0)).abs() < 1e-12);
        let phase = advance_scroll_phase(0.0, 5000.0);
        // 5s / 500ms = 10 sample steps
        assert!((phase - 10.0).abs() < 1e-9);
        let px = phase * (240.0 / 59.0);
        let expected_px = v * 5000.0;
        assert!((px - expected_px).abs() < 1e-6);
    }

    #[test]
    fn stub_omega_locked() {
        assert!((STUB_OMEGA_UP - 0.55).abs() < 1e-12);
        assert!((STUB_OMEGA_DOWN - 0.37).abs() < 1e-12);
    }
}
