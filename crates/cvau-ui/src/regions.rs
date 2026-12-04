//! 区域失效：对齐 Argus `regions` / `notify_snapshot` —— 按因刷新，非整窗重建。
//!
//! GPUI 0.2.2 无 Argus vendored compositor replay；本模块提供：
//! 1) 账本计数（debug overlay）
//! 2) **dirty 位** → `take_dirty()` 驱动子 Entity `cx.notify`（`AnyView::cached` 跳过干净子树）
//!
//! Page / TableBody / Status 仍挂在 `Desktop::render` 内（全树重建）；真正 paint isolation
//! 需 gpui-pre vendor，见 internal 天花板说明。

use std::collections::HashMap;

use cvau_host::{RingBuffer, TickOutcome};

/// Debug overlay 最近失效原因条数上限。
const LAST_REASONS_CAP: usize = 32;

/// 桌面可独立失效的区域。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RegionKind {
    Toolbar,
    Navigation,
    Vitals,
    Page,
    /// 表体（滚动/行值）；与 Vitals 分离。代理与连接共用（同时仅一页可见）。
    TableBody,
}

impl RegionKind {
    pub fn label(self) -> &'static str {
        match self {
            RegionKind::Toolbar => "toolbar",
            RegionKind::Navigation => "navigation",
            RegionKind::Vitals => "vitals",
            RegionKind::Page => "page",
            RegionKind::TableBody => "table_body",
        }
    }

    const ALL: [RegionKind; 5] = [
        RegionKind::Toolbar,
        RegionKind::Navigation,
        RegionKind::Vitals,
        RegionKind::Page,
        RegionKind::TableBody,
    ];
}

/// 自上次 `take_dirty` 以来待绘制的区域集合。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DirtyRegions {
    pub toolbar: bool,
    pub navigation: bool,
    pub vitals: bool,
    pub page: bool,
    pub table_body: bool,
}

impl DirtyRegions {
    pub fn any(self) -> bool {
        self.toolbar || self.navigation || self.vitals || self.page || self.table_body
    }

    /// 缓存子 Entity（Toolbar / Nav / Vitals）是否需要 `cx.notify`。
    pub fn cached_pane(self, kind: RegionKind) -> bool {
        match kind {
            RegionKind::Toolbar => self.toolbar,
            RegionKind::Navigation => self.navigation,
            RegionKind::Vitals => self.vitals,
            // Page/TableBody 仍在 Desktop 内渲染，不走子 Entity cache。
            RegionKind::Page | RegionKind::TableBody => false,
        }
    }

    /// Desktop 根是否需要 notify（任意脏，或仅 TableBody/Page 时根负责重画页体）。
    pub fn needs_desktop(self) -> bool {
        self.any()
    }

    /// Page 内容是否必须重建（结构 / 行值 / 显式 Page）。
    pub fn needs_page_content(self) -> bool {
        self.page || self.table_body
    }
}

/// 失效计数器 + dirty 位：traffic tick 不碰 Navigation/Toolbar。
#[derive(Debug, Clone)]
pub struct RegionLedger {
    counts: HashMap<RegionKind, u64>,
    last_reasons: RingBuffer<String>,
    dirty: DirtyRegions,
}

impl Default for RegionLedger {
    fn default() -> Self {
        Self {
            counts: HashMap::new(),
            last_reasons: RingBuffer::with_capacity(LAST_REASONS_CAP),
            dirty: DirtyRegions::default(),
        }
    }
}

impl RegionLedger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn invalidate(&mut self, kind: RegionKind, reason: &str) {
        *self.counts.entry(kind).or_insert(0) += 1;
        self.last_reasons
            .push(format!("{}:{}", kind.label(), reason));
        match kind {
            RegionKind::Toolbar => self.dirty.toolbar = true,
            RegionKind::Navigation => self.dirty.navigation = true,
            RegionKind::Vitals => self.dirty.vitals = true,
            RegionKind::Page => self.dirty.page = true,
            RegionKind::TableBody => self.dirty.table_body = true,
        }
    }

    pub fn invalidate_many(&mut self, kinds: &[RegionKind], reason: &str) {
        for &k in kinds {
            self.invalidate(k, reason);
        }
    }

    /// 主题 / 语言等：所有区域整窗失效。
    pub fn invalidate_all(&mut self, reason: &str) {
        self.invalidate_many(&RegionKind::ALL, reason);
    }

    pub fn count(&self, kind: RegionKind) -> u64 {
        self.counts.get(&kind).copied().unwrap_or(0)
    }

    pub fn last_reasons(&self) -> impl Iterator<Item = &String> {
        self.last_reasons.iter()
    }

    pub fn peek_dirty(&self) -> DirtyRegions {
        self.dirty
    }

    pub fn any_dirty(&self) -> bool {
        self.dirty.any()
    }

    /// 取出并清零 dirty 位（每帧 notify 前调用一次）。
    pub fn take_dirty(&mut self) -> DirtyRegions {
        let d = self.dirty;
        self.dirty = DirtyRegions::default();
        d
    }

    /// 应用 tick 的按因失效（对齐 Argus RegionLedger）。
    ///
    /// Soft arch invariants（测于 `traffic_tick_skips_navigation_and_toolbar` 等）：
    /// - traffic → Vitals（侧栏迷你速率与概况带读同一 `UiSnapshot`，无第二路订阅；
    ///   账本仍只记 Vitals，避免 traffic 误伤 Navigation）
    /// - proxy / connections / logs / rules 行值 → TableBody
    /// - 结构变化 → Page
    /// - mode → Toolbar only（不误伤 Navigation）
    pub fn apply_tick(&mut self, outcome: &TickOutcome) {
        if outcome.traffic_changed {
            self.invalidate(RegionKind::Vitals, "traffic");
        }
        if outcome.mode_changed {
            self.invalidate(RegionKind::Toolbar, "mode");
        }
        if outcome.proxy_values_changed
            || outcome.connections_values_changed
            || outcome.logs_changed
            || outcome.rules_changed
        {
            self.invalidate(RegionKind::TableBody, "row_values");
        }
        if outcome.proxy_structure_changed
            || outcome.connections_structure_changed
            || outcome.providers_changed
        {
            self.invalidate(RegionKind::Page, "row_structure");
        }
    }

    pub fn apply_navigate(&mut self) {
        self.invalidate_many(
            &[RegionKind::Navigation, RegionKind::Page, RegionKind::Vitals],
            "navigate",
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traffic_tick_skips_navigation_and_toolbar() {
        let mut ledger = RegionLedger::new();
        ledger.apply_tick(&TickOutcome {
            traffic_changed: true,
            proxy_values_changed: true,
            proxy_structure_changed: false,
            connections_values_changed: true,
            connections_structure_changed: false,
            logs_changed: false,
            rules_changed: false,
            mode_changed: false,
            providers_changed: false,
        });
        assert!(ledger.count(RegionKind::Vitals) >= 1);
        assert!(ledger.count(RegionKind::TableBody) >= 1);
        assert_eq!(ledger.count(RegionKind::Navigation), 0);
        assert_eq!(ledger.count(RegionKind::Toolbar), 0);
        let d = ledger.take_dirty();
        assert!(d.vitals);
        assert!(d.table_body);
        assert!(!d.navigation);
        assert!(!d.toolbar);
        assert!(!d.cached_pane(RegionKind::Navigation));
        assert!(d.cached_pane(RegionKind::Vitals));
        assert!(d.needs_page_content());
        assert!(!ledger.any_dirty());
    }

    #[test]
    fn connection_structure_invalidates_page() {
        let mut ledger = RegionLedger::new();
        ledger.apply_tick(&TickOutcome {
            traffic_changed: false,
            proxy_values_changed: false,
            proxy_structure_changed: false,
            connections_values_changed: true,
            connections_structure_changed: true,
            logs_changed: false,
            rules_changed: false,
            mode_changed: false,
            providers_changed: false,
        });
        assert!(ledger.count(RegionKind::TableBody) >= 1);
        assert!(ledger.count(RegionKind::Page) >= 1);
        assert_eq!(ledger.count(RegionKind::Vitals), 0);
        let d = ledger.take_dirty();
        assert!(d.page && d.table_body);
        assert!(!d.vitals);
        assert!(!d.cached_pane(RegionKind::Vitals));
        assert!(d.needs_desktop());
    }

    #[test]
    fn logs_or_rules_invalidate_table_only() {
        let mut ledger = RegionLedger::new();
        ledger.apply_tick(&TickOutcome {
            traffic_changed: false,
            proxy_values_changed: false,
            proxy_structure_changed: false,
            connections_values_changed: false,
            connections_structure_changed: false,
            logs_changed: true,
            rules_changed: true,
            mode_changed: false,
            providers_changed: false,
        });
        assert!(ledger.count(RegionKind::TableBody) >= 1);
        assert_eq!(ledger.count(RegionKind::Vitals), 0);
        assert_eq!(ledger.count(RegionKind::Navigation), 0);
    }

    #[test]
    fn mode_changed_invalidates_toolbar() {
        let mut ledger = RegionLedger::new();
        ledger.apply_tick(&TickOutcome {
            traffic_changed: false,
            proxy_values_changed: false,
            proxy_structure_changed: false,
            connections_values_changed: false,
            connections_structure_changed: false,
            logs_changed: false,
            rules_changed: false,
            mode_changed: true,
            providers_changed: false,
        });
        assert!(ledger.count(RegionKind::Toolbar) >= 1);
        assert_eq!(ledger.count(RegionKind::Navigation), 0);
        let d = ledger.take_dirty();
        assert!(d.cached_pane(RegionKind::Toolbar));
        assert!(!d.cached_pane(RegionKind::Navigation));
        assert!(!d.needs_page_content());
    }

    #[test]
    fn traffic_only_skips_cached_nav_toolbar() {
        let mut ledger = RegionLedger::new();
        ledger.apply_tick(&TickOutcome {
            traffic_changed: true,
            proxy_values_changed: false,
            proxy_structure_changed: false,
            connections_values_changed: false,
            connections_structure_changed: false,
            logs_changed: false,
            rules_changed: false,
            mode_changed: false,
            providers_changed: false,
        });
        let d = ledger.take_dirty();
        assert!(d.vitals);
        assert!(!d.navigation && !d.toolbar && !d.page && !d.table_body);
        assert!(!d.needs_page_content());
    }

    #[test]
    fn invalidate_all_marks_every_region() {
        let mut ledger = RegionLedger::new();
        ledger.invalidate_all("theme");
        let d = ledger.take_dirty();
        assert!(d.toolbar && d.navigation && d.vitals && d.page && d.table_body);
    }

    #[test]
    fn reasons_cap_at_32() {
        let mut ledger = RegionLedger::new();
        for i in 0..40 {
            ledger.invalidate(RegionKind::Vitals, &format!("r{i}"));
        }
        let reasons: Vec<_> = ledger.last_reasons().cloned().collect();
        assert_eq!(reasons.len(), 32);
        assert!(reasons[0].contains("r8"));
        assert!(reasons.last().unwrap().contains("r39"));
    }
}
