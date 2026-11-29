//! 虚拟表：行窗口（像素行高驱动）。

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
        let max_y = (total as f32 * self.row_height - self.viewport_height).max(0.0);
        self.scroll_y = (self.scroll_y + dy).clamp(0.0, max_y);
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
}
