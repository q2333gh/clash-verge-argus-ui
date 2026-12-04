//! 虚拟表：行窗口（像素行高驱动）+ scroll_y spacer / 分数偏移。

/// 表体可见窗口。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowWindow {
    pub first: usize,
    pub count: usize,
    pub total: usize,
}

impl RowWindow {
    pub fn compute(scroll_y: f32, viewport_h: f32, row_h: f32, total: usize) -> Self {
        let row_h = row_h.max(1.0);
        let first = (scroll_y / row_h).floor().max(0.0) as usize;
        let visible = (viewport_h / row_h).ceil() as usize + 2; // overscan
        let first = if total == 0 { 0 } else { first.min(total - 1) };
        let count = visible.min(total.saturating_sub(first));
        Self {
            first,
            count,
            total,
        }
    }

    pub fn end(self) -> usize {
        self.first.saturating_add(self.count).min(self.total)
    }
}

/// 通用虚拟表滚动状态。
#[derive(Debug, Clone)]
pub struct VirtualTableState {
    pub scroll_y: f32,
    pub row_height: f32,
    pub viewport_height: f32,
}

impl Default for VirtualTableState {
    fn default() -> Self {
        Self {
            scroll_y: 0.0,
            row_height: 24.0,
            viewport_height: 360.0,
        }
    }
}

impl VirtualTableState {
    pub fn window(&self, total: usize) -> RowWindow {
        RowWindow::compute(self.scroll_y, self.viewport_height, self.row_height, total)
    }

    pub fn scroll_by(&mut self, dy: f32, total: usize) {
        let max_y = self.max_scroll_y(total);
        self.scroll_y = (self.scroll_y + dy).clamp(0.0, max_y);
    }

    pub fn max_scroll_y(&self, total: usize) -> f32 {
        (total as f32 * self.row_height.max(1.0) - self.viewport_height).max(0.0)
    }

    /// 整数行已滚出视口的占位高度（`first * row_height`）。
    pub fn top_spacer_px(&self, window: RowWindow) -> f32 {
        window.first as f32 * self.row_height.max(1.0)
    }

    /// 窗口下方未绘制行的占位高度。
    pub fn bottom_spacer_px(&self, window: RowWindow) -> f32 {
        window.total.saturating_sub(window.end()) as f32 * self.row_height.max(1.0)
    }

    /// 整列内容相对视口的 Y 平移（`-scroll_y`）：配合 top/bottom spacer 对齐分数滚动。
    pub fn content_offset_y(&self) -> f32 {
        -self.scroll_y
    }

    /// 同步实测视口高度；有意义变化时返回 true（并夹紧 scroll_y）。
    pub fn sync_viewport_height(&mut self, height: f32, total: usize) -> bool {
        if !(height.is_finite() && height > 1.0) {
            return false;
        }
        if (self.viewport_height - height).abs() < 0.5 {
            return false;
        }
        self.viewport_height = height;
        let max_y = self.max_scroll_y(total);
        if self.scroll_y > max_y {
            self.scroll_y = max_y;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_overscan_stays_in_bounds() {
        let st = VirtualTableState::default();
        let w = st.window(100);
        assert_eq!(w.first, 0);
        assert!(w.count <= 100);
        assert!(w.end() <= 100);
    }

    /// 属性：任意 scroll/viewport/row_h/total，窗口不越界。
    #[test]
    fn row_window_bounds_property() {
        let cases: &[(f32, f32, f32, usize)] = &[
            (0.0, 360.0, 24.0, 0),
            (0.0, 360.0, 24.0, 1),
            (-10.0, 100.0, 20.0, 50),
            (9999.0, 200.0, 16.0, 30),
            (40.0, 1.0, 0.5, 10),
            (0.0, 0.0, 24.0, 5),
        ];
        for &(sy, vh, rh, total) in cases {
            let w = RowWindow::compute(sy, vh, rh, total);
            assert!(w.end() <= w.total);
            assert_eq!(w.count, w.end().saturating_sub(w.first));
            if total == 0 {
                assert_eq!(w.first, 0);
                assert_eq!(w.count, 0);
            } else {
                assert!(w.first < total);
            }
        }
    }

    #[test]
    fn scroll_by_clamps_to_content() {
        let mut st = VirtualTableState::default();
        st.scroll_by(10_000.0, 10);
        let max_y = (10.0 * st.row_height - st.viewport_height).max(0.0);
        assert!((st.scroll_y - max_y).abs() < 0.01);
        st.scroll_by(-10_000.0, 10);
        assert!((st.scroll_y - 0.0).abs() < 0.01);
    }

    #[test]
    fn spacers_cover_unpainted_rows() {
        let st = VirtualTableState {
            scroll_y: 130.0, // first=5 at rh=24
            viewport_height: 96.0,
            ..Default::default()
        };
        let w = st.window(40);
        assert_eq!(w.first, 5);
        assert!((st.top_spacer_px(w) - 120.0).abs() < 0.01);
        assert!((st.content_offset_y() - (-130.0)).abs() < 0.01);
        // first painted row visual Y = offset + top_spacer = -10 (分数偏移)
        let first_row_y = st.content_offset_y() + st.top_spacer_px(w);
        assert!((first_row_y - (-10.0)).abs() < 0.01);
        let bottom = st.bottom_spacer_px(w);
        let painted = w.count as f32 * st.row_height;
        assert!((st.top_spacer_px(w) + painted + bottom - 40.0 * st.row_height).abs() < 0.01);
    }

    #[test]
    fn sync_viewport_height_clamps_scroll() {
        let mut st = VirtualTableState {
            scroll_y: 200.0,
            ..Default::default()
        };
        assert!(st.sync_viewport_height(480.0, 20));
        assert!((st.viewport_height - 480.0).abs() < 0.01);
        let max_y = st.max_scroll_y(20);
        assert!(st.scroll_y <= max_y + 0.01);
        assert!(!st.sync_viewport_height(480.2, 20)); // <0.5px → no-op
    }
}
