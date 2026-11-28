//! 虚拟表取向：行窗口 + 行缓存键（代理 / 连接 / 日志 / 规则共用窗口逻辑）。

use cvau_host::{ConnectionRow, LogRow, ProxyRow, RuleRow};

/// 表体可见窗口（像素行高驱动）。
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

/// 代理行缓存键：traffic tick 改 delay 时键稳定（name），避免整表身份重建。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ProxyCacheKey {
    pub name: String,
    pub group: String,
}

impl ProxyCacheKey {
    pub fn from_row(row: &ProxyRow) -> Self {
        Self {
            name: row.name.clone(),
            group: row.group.clone(),
        }
    }
}

/// 连接行缓存键：以 Mihomo connection id 为稳定身份。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ConnectionCacheKey {
    pub id: String,
}

impl ConnectionCacheKey {
    pub fn from_row(row: &ConnectionRow) -> Self {
        Self { id: row.id.clone() }
    }
}

/// 日志行缓存键。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LogCacheKey {
    pub id: String,
}

impl LogCacheKey {
    pub fn from_row(row: &LogRow) -> Self {
        Self { id: row.id.clone() }
    }
}

/// 规则行缓存键。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RuleCacheKey {
    pub id: String,
}

impl RuleCacheKey {
    pub fn from_row(row: &RuleRow) -> Self {
        Self { id: row.id.clone() }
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
            // Argus light 列表密度：略紧于 28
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

    pub fn visible_proxy_keys(&self, rows: &[ProxyRow]) -> Vec<ProxyCacheKey> {
        let w = self.window(rows.len());
        rows.get(w.first..w.end())
            .unwrap_or(&[])
            .iter()
            .map(ProxyCacheKey::from_row)
            .collect()
    }

    pub fn visible_connection_keys(&self, rows: &[ConnectionRow]) -> Vec<ConnectionCacheKey> {
        let w = self.window(rows.len());
        rows.get(w.first..w.end())
            .unwrap_or(&[])
            .iter()
            .map(ConnectionCacheKey::from_row)
            .collect()
    }

    pub fn visible_log_keys(&self, rows: &[LogRow]) -> Vec<LogCacheKey> {
        let w = self.window(rows.len());
        rows.get(w.first..w.end())
            .unwrap_or(&[])
            .iter()
            .map(LogCacheKey::from_row)
            .collect()
    }

    pub fn visible_rule_keys(&self, rows: &[RuleRow]) -> Vec<RuleCacheKey> {
        let w = self.window(rows.len());
        rows.get(w.first..w.end())
            .unwrap_or(&[])
            .iter()
            .map(RuleCacheKey::from_row)
            .collect()
    }
}

/// 兼容旧名。
pub type ProxyTableState = VirtualTableState;

#[cfg(test)]
mod tests {
    use super::*;
    use cvau_host::UiSnapshot;

    #[test]
    fn window_overscan_stays_in_bounds() {
        let st = VirtualTableState::default();
        let w = st.window(100);
        assert_eq!(w.first, 0);
        assert!(w.count <= 100);
        assert!(w.end() <= 100);
    }

    #[test]
    fn proxy_cache_keys_stable_across_delay_jitter() {
        let snap = UiSnapshot::placeholder();
        let st = VirtualTableState::default();
        let a = st.visible_proxy_keys(&snap.proxies);
        let mut snap2 = snap.clone();
        for p in &mut snap2.proxies {
            if let Some(d) = p.delay_ms.as_mut() {
                *d += 1;
            }
        }
        let b = st.visible_proxy_keys(&snap2.proxies);
        assert_eq!(a, b);
    }

    #[test]
    fn connection_cache_keys_use_id() {
        let snap = UiSnapshot::placeholder();
        let st = VirtualTableState::default();
        let a = st.visible_connection_keys(&snap.connections);
        let mut snap2 = snap.clone();
        for c in &mut snap2.connections {
            c.download = c.download.saturating_add(10);
        }
        let b = st.visible_connection_keys(&snap2.connections);
        assert_eq!(a, b);
        assert!(!a.is_empty());
    }
}
