//! 区域失效：对齐 Argus `regions` / `notify_snapshot` —— 按因刷新，非整窗重建。

use std::collections::HashMap;

/// 桌面可独立失效的区域。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RegionKind {
    Toolbar,
    Navigation,
    Vitals,
    Page,
    /// 表体（滚动/行值）；与 Vitals 分离。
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
}

/// 失效计数器：演示 traffic tick 不碰 Navigation/Toolbar。
#[derive(Debug, Default, Clone)]
pub struct RegionLedger {
    counts: HashMap<RegionKind, u64>,
    last_reasons: Vec<String>,
}

impl RegionLedger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn invalidate(&mut self, kind: RegionKind, reason: &str) {
        *self.counts.entry(kind).or_insert(0) += 1;
        self.last_reasons
            .push(format!("{}:{}", kind.label(), reason));
        if self.last_reasons.len() > 32 {
            let drain = self.last_reasons.len() - 32;
            self.last_reasons.drain(0..drain);
        }
    }

    pub fn invalidate_many(&mut self, kinds: &[RegionKind], reason: &str) {
        for &k in kinds {
            self.invalidate(k, reason);
        }
    }

    pub fn count(&self, kind: RegionKind) -> u64 {
        self.counts.get(&kind).copied().unwrap_or(0)
    }

    pub fn last_reasons(&self) -> &[String] {
        &self.last_reasons
    }

    /// 应用 stub tick 的按因失效（流量 → Vitals；代理值 → TableBody；结构 → Page）。
    pub fn apply_tick(&mut self, traffic: bool, proxy_values: bool, proxy_structure: bool) {
        if traffic {
            self.invalidate(RegionKind::Vitals, "traffic");
        }
        if proxy_values {
            self.invalidate(RegionKind::TableBody, "proxy_values");
        }
        if proxy_structure {
            self.invalidate(RegionKind::Page, "proxy_structure");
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
    fn traffic_tick_skips_navigation() {
        let mut ledger = RegionLedger::new();
        ledger.apply_tick(true, true, false);
        assert!(ledger.count(RegionKind::Vitals) >= 1);
        assert!(ledger.count(RegionKind::TableBody) >= 1);
        assert_eq!(ledger.count(RegionKind::Navigation), 0);
        assert_eq!(ledger.count(RegionKind::Toolbar), 0);
    }
}
