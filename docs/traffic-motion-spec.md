# Traffic motion timing SPEC

> Status: **IMPLEMENTED** (v0.1.14) — continuous scroll + Δt-EMA landed in `cvau-ui` motion/charts.  
> Symptom: curves look right, but motion feels uneven（一快一慢）.  
> Asia/Taipei · 2026-11-29 · tip reference `8841ce5` / v0.1.13 stack (#33–#36)

## Goal

Make Home traffic sparkline **horizontal and vertical motion feel constant** across stub and live, matching Argus taskbar/chart timing principles — without changing the pixel-AA / monotone shape language already landed.

## Non-goals (this SPEC)

- No `charts.rs` / stub-wave / ticker code in the accepting PR for this document.
- No Argus ChartLayer / DirectComposition port.
- No new Home layout or theme work.

---

## 1. Current CVAU timing (as shipped)

| Layer | Constant / behavior | Source |
|-------|---------------------|--------|
| Host sample interval | `UI_TICK = LIVE_TICK = STUB_TICK = 500 ms` | `cvau-host` `UI_TICK` |
| History length | `RATE_HISTORY_CAP = 60` | `cvau-host` |
| Display frame | `FRAME = 50 ms` ticker | `cvau-ui` `spawn_traffic_ticker` |
| Display EMA | `EASE_ALPHA = 0.18` per frame on every sample index | `charts.rs` |
| EMA schedule | Host tick frame: `sync` one EMA step; other frames: `advance` only (mutually exclusive with host tick) | `lib.rs` ticker |
| Horizontal motion | **Discrete FIFO**: new sample drops oldest → whole series shifts left by **1 column** instantly | `RateHistory::push` + full redraw |
| Vertical motion | Continuous EMA toward `target_*` between ticks | `SparklineCache::advance` |
| Path / AA | Monotone cubic sample per column + Argus `taskbar_draw::sparkline` distance-field AA | `charts.rs` |
| Pre-smooth | 9-tap Gaussian on normalized rates before cubic | `PRE_SMOOTH` |
| Stub wave | `(sin(t·0.55)+1)/2` and `(cos(t·0.37+0.8)+1)/2` | `tick_stub` |
| Stub periods | \(T_1 = 2\pi/0.55 \approx 11.4\,\mathrm{s}\), \(T_2 = 2\pi/0.37 \approx 17.0\,\mathrm{s}\) | derived |
| Live rates | `/traffic` stream preferred; stale after `TRAFFIC_FRESH = 2500 ms` → totals delta | `cvau-host` |

### Perceived scroll (current)

- Chart width `CHART_W = 240` → ~`240 / 59 ≈ 4.07 px` per sample step.
- At 500 ms: **mean** ~`8.1 px/s`, but as a **step every 500 ms then pause** — not continuous.
- Y eases on a 50 ms clock (~half-life ≈ 3.5 frames ≈ 175 ms; ~95% settle ≈ 770 ms) while X jumps on a 500 ms clock → **axis mismatch = 一快一慢**.

---

## 2. Argus reference (taskbar sparkline + chart motion)

### 2.1 Taskbar sparkline (shape source of truth for CVAU AA)

| Item | Argus | Notes |
|------|-------|-------|
| Drawing | `taskbar_draw::sparkline` — per-pixel distance-field fill + stroke; **linear** lerp between history samples | No cubic on taskbar path |
| History | Last `CURVE_SAMPLES = 60` values, 0–1, oldest first | Same cap as CVAU |
| Display EMA | **None** on taskbar values | Redraw when sampler pushes |
| Horizontal scroll clock | **None** on taskbar | Discrete history replace each sample |
| Sample cadence | Sampler `DEFAULT_INTERVAL = 1000 ms`, `MIN_SAMPLE_GAP = 250 ms` | Visible window keeps this refresh |

Taskbar alone is already “stepped” in X — but at **1 Hz**, and without a competing Y-EMA morph, so the step is less “breathing”.

### 2.2 Performance / live charts (motion source of truth for even speed)

From `resources/motion.json` + `frontend/motion.rs` + `frontend/charts.rs`:

| Item | Value | Role |
|------|-------|------|
| `chartSamples` | **60** | Visible sample count |
| Sample interval (default) | **1000 ms** | Source clock `interval` |
| `chartLagIntervals` | **2** | Display lag = `2 × interval` |
| `chartLagSlackMs` | **250** | Extra lag slack |
| Effective display lag | `2×1000 + 250 = 2250 ms` (at 1 s interval) | Keeps scroll ahead of newest sample |
| Scroll | **Continuous**: `Clock::end` advances with wall time (Fluid); frames only paint | X velocity ≈ constant px/s |
| Rescale ease | `RESCALE = 420 ms`, cubic ease-out on Y top | Scale changes don’t pop |
| Frame period | Display refresh (Fluid); Balanced floors to `balancedTargetHz=60` | Paint cadence ≠ sample cadence |
| Curve math | Monotone cubic (`curve_tangents`) for live plots | Matches CVAU shape intent |

**Key principle:** source timestamps drive a **scroll clock**; native frames choose **when to paint**, not how far time jumps. Receipt bursts must not compress capture time (`motion.rs` tests).

---

## 3. Gap analysis → root of 一快一慢

| # | Gap | Effect |
|---|-----|--------|
| G1 | CVAU X = discrete column snap @ 500 ms; Argus charts X = continuous scroll | Stop–go horizontal motion |
| G2 | CVAU Y-EMA @ 50 ms fights X snaps; Argus taskbar has no Y-EMA | Curve “breathes” between jumps |
| G3 | Stub ω chosen for shape (slow wave) but sampled at 2 Hz → few points/lobe still OK for shape, not for constant *visual* speed under EMA | Fast/slow lobes feel uneven after EMA lag |
| G4 | Live `/traffic` can arrive irregularly; Host still pushes history only on `UI_TICK`, but rate magnitude can step hard → EMA catch-up looks like speed change | Live ≠ stub feel |
| G5 | `EASE_ALPHA` is **per frame**, not **per ms** | Frame jitter → uneven settle |
| G6 | Host tick frame skips `advance` (only `sync`) | One frame every 500 ms has different ease path |

Shape (monotone + pixel-AA) can look “right” while **timing** still fails evenness. This SPEC only targets timing.

---

## 4. Target contracts (accept before coding)

### 4.1 Sample interval

| Mode | Target | Rationale |
|------|--------|-----------|
| Stub & live Host push into `rate_history` | **Keep 500 ms** *or* move both to **1000 ms** as one decision | Must stay **identical** for stub/live parity |
| Decision lock (pick one in implement turn) | **Option A (preferred):** keep 500 ms sample, add continuous X scroll (below) · **Option B:** 1000 ms sample to match Argus default, still add continuous X if Home chart should feel Fluid | Do not mix 500 ms stub with 1000 ms live |

### 4.2 Display lerp / EMA

| Rule | Spec |
|------|------|
| Time base | EMA (or lerp) **must be Δt-normalized**: e.g. `alpha = 1 - e^(-Δt/τ)` with fixed τ |
| Suggested τ | **180–220 ms** half-life equivalent (today’s ~175 ms @ 50 ms/0.18 is OK **if** Δt-normalized) |
| Apply to | **Y values only** if using continuous scroll; **do not** use per-index EMA as a substitute for X motion |
| Frame | Paint ≤ display refresh; logical step may stay 50 ms **or** use real `Instant` Δt |
| Host tick frame | Same ease formula as inter-tick frames (no special-case skip) |

### 4.3 Scroll velocity

| Rule | Spec |
|------|------|
| Model | Continuous scroll clock (Argus `motion::Clock` idea, slimmed): `x` advances with wall ms between samples |
| Velocity | `v = CHART_W / ((N-1) × sample_interval)` px/ms → **constant** |
| At 240 px, N=60, 500 ms | `v ≈ 8.14 px/s` smooth (not stepped) |
| At 240 px, N=60, 1000 ms | `v ≈ 4.07 px/s` smooth |
| Lag | Optional: `lag = chartLagIntervals × interval + chartLagSlackMs` (start with Argus **2** and **250 ms**) so newest point is not glued to the right edge |
| Texture | Prefer shift/reuse where cheap; full redraw OK initially if velocity stays constant |

### 4.4 Stub wave period

| Rule | Spec |
|------|------|
| Waveform | Keep smooth `(sin+1)/2` / `(cos+1)/2` — **no** `|sin|` |
| Period vs sample | ≥ **16 samples per primary lobe** (today ~23 @ 11.4 s / 500 ms — OK) |
| Angular rates | Keep current `0.55` / `0.37` **unless** sample interval changes; if interval → 1000 ms, halve ω so samples/lobe stay ≥ 16 |
| Amplitude | Unchanged; motion evenness is clock/EMA, not amplitude |

### 4.5 Live vs stub parity

| Rule | Spec |
|------|------|
| Same clocks | Identical `sample_interval`, scroll `v`, EMA τ, lag, frame path for stub and live |
| Live irregularity | Host **bins** rates into fixed sample slots (500 or 1000 ms); UI never scrolls at stream jitter rate |
| Freshness | Keep `TRAFFIC_FRESH`; on fallback to totals-delta or stub, **do not** reset scroll phase abruptly (rebase clock like Argus stale-source handling) |
| Acceptance | Side-by-side: stub slow-wave and live traffic must not be distinguishable by “step vs glide” — only by data shape |

---

## 5. Acceptance tests (implement turn)

1. **Constant velocity:** with frozen Y (constant rates), X phase advances linearly vs wall time (±5% over 5 s); no 500 ms staircase.
2. **Δt EMA:** force uneven frame delays in unit test; eased series matches `1 - e^(-Δt/τ)` within tolerance.
3. **Stub period:** primary wave zero-crossing spacing stable under scroll (no bunching).
4. **Live binning:** burst of `/traffic` updates inside one sample slot → single history push; scroll rate unchanged.
5. **Parity:** stub and live share the same motion constants module (one source of truth).
6. **No shape regression:** pixel-AA + monotone path unchanged except as required to sample at fractional scroll phase.

---

## 6. Suggested code map (future PR only)

| Area | Touch |
|------|-------|
| New | `cvau-ui` motion helpers (interval, lag, τ, scroll phase) — mirror Argus `motion.json` numbers as consts |
| `SparklineCache` | Store scroll phase; sample monotone at `u + phase`; stop treating FIFO snap as the only X motion |
| Ticker | Pass real Δt into `advance`; always ease with same law |
| Host | Optional: expose sample timestamps; keep fixed bin interval for stub/live |
| Tests | Velocity + Δt EMA + binning unit tests in `charts` / host |

---

## 7. Decision checklist (fill in implement turn)

- [x] Sample interval: **500 ms** (Option A)
- [x] Continuous scroll: **yes** (required for even speed)
- [x] Lag: Argus **2 × interval + 250 ms** (= 1250 ms @ 500 ms)
- [x] EMA τ: **200 ms** half-life, Δt-normalized (`alpha = 1 - e^(-Δt/τ)`, τ = half-life / ln(2))
- [x] Stub ω: **keep** 0.55 / 0.37
- [x] Shared constants module path: `crates/cvau-ui/src/motion.rs`

---

## 8. References

| Artifact | Path |
|----------|------|
| CVAU charts | `crates/cvau-ui/src/charts.rs` |
| CVAU ticker | `crates/cvau-ui/src/lib.rs` (`spawn_traffic_ticker`) |
| CVAU host ticks / stub wave | `crates/cvau-host/src/lib.rs` (`UI_TICK`, `tick_stub`) |
| Argus motion config | `Argus/resources/motion.json` |
| Argus scroll clock | `Argus/src-gpui/src/frontend/motion.rs` |
| Argus taskbar sparkline | `Argus/src-gpui/src/shell/taskbar_draw.rs` |
| Argus sampler | `Argus/crates/argus-app/src/sampler.rs` (`DEFAULT_INTERVAL`, `MIN_SAMPLE_GAP`) |
| Prior curve work | `#33`–`#36`, `docs/screenshot-history.md` v0.1.13 |
