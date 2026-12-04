//! Rust 宿主：统一 Mihomo/业务状态，向 GPUI 提供同一份 `UiSnapshot`。
//!
//! 数据面：Mihomo REST/流（traffic/logs/proxies/rules/connections）+ auto fallback stub；
//! 本机：`settings.json`、Profiles、WinINET 系统代理、TUN 提权探测。

#![cfg_attr(not(windows), allow(dead_code))]

mod config;
mod install;
mod logs;
mod mihomo;
mod profiles;
mod ring_buffer;
mod settings;
mod sys_theme;
#[cfg(windows)]
mod sysproxy;
mod traffic;
#[cfg(windows)]
mod tun_helper;
mod util;

pub use config::{ActiveSource, ConfigLayer, DataSourceKind, HostConfig};
pub use install::{
    copy_current_exe_to_install_dir, create_desktop_shortcut, create_start_menu_shortcut,
    install_bin_dir, install_local_bundle, installed_exe_path, SHORTCUT_NAME,
};
pub(crate) use logs::LogsFeed;
pub use mihomo::MihomoClient;
pub use profiles::{
    activate_profile, add_subscription_from_clipboard, add_subscription_from_url, delete_profile,
    ensure_profiles_dir, import_local_file, import_local_via_dialog, list_profiles,
    open_profile_in_editor, open_profiles_directory, profiles_dir, update_subscription,
    ProfileAddResult, ProfileKind, ProfileRow, ProfileUpdateResult, SubscriptionUserInfo,
};
pub use ring_buffer::RingBuffer;
pub use settings::{
    config_dir, load_settings, mark_first_run_completed, open_config_directory,
    open_settings_in_editor, save_settings, settings_path, should_show_first_run, AppSettings,
};
pub use sys_theme::system_prefers_dark;
#[cfg(windows)]
pub use sysproxy::{disable_system_proxy, enable_system_proxy, DEFAULT_BYPASS as SYSPROXY_BYPASS};
pub(crate) use traffic::TrafficFeed;
pub use util::format_bytes;

/// stub / 无 Mihomo 配置时的默认 HTTP 入站口（Clash 常见 7890）。
pub const DEFAULT_MIXED_PORT: u16 = 7890;

/// Mihomo 代理模式（`/configs` · `mode`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProxyMode {
    Global,
    #[default]
    Rule,
    Direct,
}

impl ProxyMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Global => "Global",
            Self::Rule => "Rule",
            Self::Direct => "Direct",
        }
    }

    /// API / YAML 小写值。
    pub fn as_api(self) -> &'static str {
        match self {
            Self::Global => "global",
            Self::Rule => "rule",
            Self::Direct => "direct",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "global" => Some(Self::Global),
            "rule" => Some(Self::Rule),
            "direct" => Some(Self::Direct),
            _ => None,
        }
    }

    pub const ALL: [ProxyMode; 3] = [Self::Global, Self::Rule, Self::Direct];
}

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use mihomo::{map_proxies, map_proxy_providers, map_rules, ConnectionsPayload};

/// 代理行（stub / 后续真 proxies DTO）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProxyRow {
    pub name: String,
    pub group: String,
    pub delay_ms: Option<u32>,
    pub selected: bool,
}

/// Mihomo 代理集合（`GET /providers/proxies`）；非 Verge enhance 内核。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProxyProviderRow {
    pub name: String,
    /// `HTTP` / `File` / `Compatible` 等。
    pub vehicle_type: String,
    pub proxy_count: u32,
    /// Compatible 集合刷新无意义。
    pub refreshable: bool,
    /// 可选订阅用量摘要（有 subscriptionInfo 时）。
    pub traffic_label: Option<String>,
    pub updated_at: Option<String>,
}

/// 连接行（对齐 Mihomo `/connections` 摘要）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionRow {
    pub id: String,
    /// 目标：host 或 destinationIP:port。
    pub host: String,
    /// 源：sourceIP:sourcePort。
    pub source: String,
    pub network: String,
    pub process: String,
    pub chain: String,
    pub rule: String,
    pub upload: u64,
    pub download: u64,
}

/// 日志行（对齐 Mihomo `/logs`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogRow {
    pub id: String,
    pub level: String,
    pub message: String,
}

/// 规则行（对齐 Mihomo `/rules`；只读，编辑走 D3b）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleRow {
    pub id: String,
    pub typ: String,
    pub payload: String,
    pub proxy: String,
    pub size: Option<u64>,
}

/// Home 迷你曲线：采样点环形缓冲容量（固定；满则覆盖最旧）。
pub const RATE_HISTORY_CAP: usize = 60;

/// `/connections` 快照行硬上限（全量替换后 truncate；非滑动追加窗口）。
pub const CONNECTIONS_CAP: usize = 512;

/// 日志快照 / feed 环形缓冲容量（满则覆盖最旧）。
pub const LOGS_CAP: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateHistory {
    /// Fixed-capacity ring：满后原地覆盖最旧样本，无 `pop_front`/`drain` 搬移。
    samples: RingBuffer<(u64, u64)>,
    /// 单调采样序号（UI 用它判断是否需重建 sparkline）。
    pub sample_seq: u64,
}

impl Default for RateHistory {
    fn default() -> Self {
        Self::new()
    }
}

impl RateHistory {
    pub fn new() -> Self {
        Self {
            samples: RingBuffer::with_capacity(RATE_HISTORY_CAP),
            sample_seq: 0,
        }
    }

    pub fn push(&mut self, up: u64, down: u64) {
        self.samples.push((up, down));
        self.sample_seq = self.sample_seq.wrapping_add(1);
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.samples.capacity()
    }

    pub fn iter(&self) -> impl Iterator<Item = (u64, u64)> + '_ {
        self.samples.iter().copied()
    }

    pub fn max_rate(&self) -> u64 {
        self.samples
            .iter()
            .map(|(u, d)| (*u).max(*d))
            .max()
            .unwrap_or(0)
    }
}

/// 速率来源（概况带 / 诊断用）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RateSource {
    /// Mihomo `/traffic` 推送（HTTP 流或 WS，同 schema）。
    TrafficStream,
    /// `/connections` uploadTotal/downloadTotal 差分。
    TotalsDelta,
    #[default]
    Stub,
}

impl RateSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TrafficStream => "traffic",
            Self::TotalsDelta => "totals-delta",
            Self::Stub => "stub",
        }
    }
}

/// UI→Host 当前页提示：按页节流 Mihomo HTTP 轮询（流式 traffic/logs 始终保留）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum UiPageHint {
    #[default]
    Home,
    Proxies,
    Profiles,
    Connections,
    Rules,
    Logs,
    Settings,
}

impl UiPageHint {
    pub fn parse(id: &str) -> Option<Self> {
        match id.trim() {
            "Home" => Some(Self::Home),
            "Proxies" => Some(Self::Proxies),
            "Profiles" => Some(Self::Profiles),
            "Connections" => Some(Self::Connections),
            "Rules" => Some(Self::Rules),
            "Logs" => Some(Self::Logs),
            "Settings" => Some(Self::Settings),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Proxies => "Proxies",
            Self::Profiles => "Profiles",
            Self::Connections => "Connections",
            Self::Rules => "Rules",
            Self::Logs => "Logs",
            Self::Settings => "Settings",
        }
    }
}

/// `/connections`：Connections 页每 tick；其它页 ~8s 背景探活/总数。
const CONN_POLL_FOCUS_TICKS: u32 = 1;
const CONN_POLL_BG_TICKS: u32 = 16;
/// `/proxies`：Proxies 页 ~2s；其它页 ~12s。
const PROXY_POLL_FOCUS_TICKS: u32 = 4;
const PROXY_POLL_BG_TICKS: u32 = 24;
/// `/rules`：Rules 页 ~4s；其它页 ~20s。
const RULES_POLL_FOCUS_TICKS: u32 = 8;
const RULES_POLL_BG_TICKS: u32 = 40;
/// `/configs` mode+TUN：Home/Settings ~5s；其它页 ~15s（概况带仍要 mode）。
const MODE_POLL_FOCUS_TICKS: u32 = 10;
const MODE_POLL_BG_TICKS: u32 = 30;

fn conn_poll_period(page: UiPageHint) -> u32 {
    if page == UiPageHint::Connections {
        CONN_POLL_FOCUS_TICKS
    } else {
        CONN_POLL_BG_TICKS
    }
}

fn proxy_poll_period(page: UiPageHint) -> u32 {
    if page == UiPageHint::Proxies {
        PROXY_POLL_FOCUS_TICKS
    } else {
        PROXY_POLL_BG_TICKS
    }
}

fn rules_poll_period(page: UiPageHint) -> u32 {
    if page == UiPageHint::Rules {
        RULES_POLL_FOCUS_TICKS
    } else {
        RULES_POLL_BG_TICKS
    }
}

fn mode_poll_period(page: UiPageHint) -> u32 {
    match page {
        UiPageHint::Home | UiPageHint::Settings => MODE_POLL_FOCUS_TICKS,
        _ => MODE_POLL_BG_TICKS,
    }
}

/// 宿主侧 UI 快照（流量 / 连接 / 代理等）——侧栏与概况带读同一份。
///
/// 重列表（proxies / providers / connections / logs / rules）用 `Arc` 持有，
/// 使 `Host::snapshot()` / UI 每 500ms 的 clone 只抬引用计数，避免整表深拷贝。
#[derive(Debug, Clone, PartialEq)]
pub struct UiSnapshot {
    pub traffic_up: u64,
    pub traffic_down: u64,
    /// 瞬时速率（字节/秒），概况带与侧栏共用。
    pub up_rate: u64,
    pub down_rate: u64,
    pub rate_source: RateSource,
    /// 速率历史（采样时钟推进；Home 迷你曲线读此缓冲）。
    pub rate_history: RateHistory,
    pub memory_bytes: u64,
    pub proxies: Arc<Vec<ProxyRow>>,
    /// 代理集合（providers）；Proxies 页条带读此字段。
    pub providers: Arc<Vec<ProxyProviderRow>>,
    pub connections: Arc<Vec<ConnectionRow>>,
    /// 日志行环形缓冲（容量 [`LOGS_CAP`]）。
    pub logs: Arc<RingBuffer<LogRow>>,
    pub rules: Arc<Vec<RuleRow>>,
    /// Home：是否显示简单卡片区（D4c 高级项；由 settings 驱动）。
    pub home_show_cards: bool,
    /// 开发用 Debug overlay（regions / stub 指示）；默认关。
    pub debug_overlay: bool,
    /// Windows 系统代理是否由本应用设为开启（偏好；OS 实际状态以切换结果为准）。
    pub system_proxy: bool,
    /// TUN 是否开启（真核心读/写 `configs.tun.enable`；stub 为本地模拟态）。
    pub tun_enable: bool,
    /// 代理模式（Global / Rule / Direct）。
    pub proxy_mode: ProxyMode,
    /// 最近一次操作结果（选节点 / 切模式）；UI 状态条 / toast 读此字段。
    pub last_action: Option<ActionNotice>,
    /// 生效数据面。
    pub active_source: ActiveSource,
    /// 配置意图（auto/mihomo/stub）。
    pub configured_source: DataSourceKind,
    /// 人类可读：URL / fallback 原因。
    pub source_detail: String,
    /// 兼容旧字段：`active_source.is_stub()`。
    pub stub: bool,
    /// `/connections` 原始条数（截断前）；stub 时等于展示行数。
    pub connections_total: usize,
    /// 是否因 [`CONNECTIONS_CAP`] 截断。
    pub connections_capped: bool,
    /// 最近一次叶节点测速是否因 [`DELAY_TEST_LEAF_CAP`] 截断。
    pub delay_leaf_capped: bool,
    /// 叶测速候选总数（截断前）。
    pub delay_leaf_total: u32,
    /// 叶测速实际执行数（截断后）。
    pub delay_leaf_tested: u32,
    /// `GET /proxies` 最近失败文案；`None` = 成功或未拉。
    pub proxies_fetch_err: Option<String>,
    /// `GET /rules` 最近失败文案。
    pub rules_fetch_err: Option<String>,
    /// `GET /configs`（mode/TUN）最近失败文案。
    pub mode_fetch_err: Option<String>,
    pub tick: u64,
}

/// 用户操作反馈（成功或失败）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionNotice {
    pub ok: bool,
    pub message: String,
}

impl ActionNotice {
    pub fn ok(message: impl Into<String>) -> Self {
        Self {
            ok: true,
            message: message.into(),
        }
    }

    pub fn err(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            message: message.into(),
        }
    }
}

/// TUN 前置条件（跨平台视图；Windows 由 `tun_helper` 填充）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TunPrereqView {
    pub elevated: bool,
    pub wintun_ok: bool,
    pub summary: String,
    pub ready: bool,
}

/// Proxies 测速进度（后台线程更新；UI 轮询）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DelayTestProgress {
    pub running: bool,
    pub done: u32,
    pub total: u32,
    pub message: String,
    /// 用户请求取消（跑完/中止后仍可能短暂为 true，直到下次 start 清零）。
    pub cancel_requested: bool,
    /// 叶节点因 [`DELAY_TEST_LEAF_CAP`] 截断。
    pub leaf_capped: bool,
    pub leaf_total: u32,
    pub leaf_tested: u32,
}

impl DelayTestProgress {
    pub fn label(&self) -> String {
        let base = if self.running {
            if self.total > 0 {
                format!("测速中 {}/{} · {}", self.done, self.total, self.message)
            } else {
                format!("测速中 · {}", self.message)
            }
        } else if self.message.is_empty() {
            String::new()
        } else {
            self.message.clone()
        };
        if self.leaf_capped && !base.is_empty() {
            format!("{base} · 叶截断 {}/{}", self.leaf_tested, self.leaf_total)
        } else {
            base
        }
    }
}

/// 叶节点测速并行上限（避免压垮 Mihomo / 本机）。
pub const DELAY_TEST_PARALLEL: usize = 6;
/// 叶节点测速最多条数。
pub const DELAY_TEST_LEAF_CAP: usize = 48;

impl Default for UiSnapshot {
    fn default() -> Self {
        Self::placeholder()
    }
}

impl UiSnapshot {
    /// 脚手架占位快照，便于壳层联调。
    pub fn placeholder() -> Self {
        let mut s = Self {
            traffic_up: 0,
            traffic_down: 0,
            up_rate: 0,
            down_rate: 0,
            rate_source: RateSource::Stub,
            rate_history: RateHistory::new(),
            memory_bytes: 64 * 1024 * 1024,
            proxies: Arc::new(Vec::new()),
            providers: Arc::new(Vec::new()),
            connections: Arc::new(Vec::new()),
            logs: Arc::new(RingBuffer::with_capacity(LOGS_CAP)),
            rules: Arc::new(Vec::new()),
            home_show_cards: false,
            debug_overlay: false,
            system_proxy: false,
            tun_enable: false,
            proxy_mode: ProxyMode::Rule,
            last_action: None,
            active_source: ActiveSource::Stub,
            configured_source: DataSourceKind::Stub,
            source_detail: "stub".into(),
            stub: true,
            connections_total: 0,
            connections_capped: false,
            delay_leaf_capped: false,
            delay_leaf_total: 0,
            delay_leaf_tested: 0,
            proxies_fetch_err: None,
            rules_fetch_err: None,
            mode_fetch_err: None,
            tick: 0,
        };
        fill_stub_lists(&mut s);
        s
    }

    /// 紧凑 API 故障串（状态条 / 页眉）。
    pub fn fetch_err_hint(&self) -> Option<String> {
        let mut parts = Vec::new();
        if let Some(e) = &self.proxies_fetch_err {
            parts.push(e.clone());
        }
        if let Some(e) = &self.rules_fetch_err {
            parts.push(e.clone());
        }
        if let Some(e) = &self.mode_fetch_err {
            parts.push(e.clone());
        }
        if parts.is_empty() {
            None
        } else {
            Some(parts.join(" · "))
        }
    }
}

fn fill_stub_lists(snap: &mut UiSnapshot) {
    snap.proxies = Arc::new(stub_proxies(48));
    snap.providers = Arc::new(stub_providers());
    snap.connections = Arc::new(stub_connections(64));
    snap.connections_total = snap.connections.len();
    snap.connections_capped = false;
    let mut logs = RingBuffer::with_capacity(LOGS_CAP);
    logs.replace_from_iter(stub_logs(80));
    snap.logs = Arc::new(logs);
    snap.rules = Arc::new(stub_rules(40));
    snap.proxies_fetch_err = None;
    snap.rules_fetch_err = None;
    snap.mode_fetch_err = None;
}

fn ensure_stub_lists(snap: &mut UiSnapshot) {
    if snap.proxies.is_empty() {
        snap.proxies = Arc::new(stub_proxies(48));
    }
    if snap.providers.is_empty() {
        snap.providers = Arc::new(stub_providers());
    }
    if snap.connections.is_empty() {
        snap.connections = Arc::new(stub_connections(64));
    }
    if snap.logs.is_empty() {
        let mut logs = RingBuffer::with_capacity(LOGS_CAP);
        logs.replace_from_iter(stub_logs(80));
        snap.logs = Arc::new(logs);
    }
    if snap.rules.is_empty() {
        snap.rules = Arc::new(stub_rules(40));
    }
}

fn stub_providers() -> Vec<ProxyProviderRow> {
    vec![
        ProxyProviderRow {
            name: "sub-main".into(),
            vehicle_type: "HTTP".into(),
            proxy_count: 24,
            refreshable: true,
            traffic_label: Some("1.2/50 GB".into()),
            updated_at: Some("stub".into()),
        },
        ProxyProviderRow {
            name: "Proxy".into(),
            vehicle_type: "Compatible".into(),
            proxy_count: 12,
            refreshable: false,
            traffic_label: None,
            updated_at: None,
        },
        ProxyProviderRow {
            name: "default".into(),
            vehicle_type: "Compatible".into(),
            proxy_count: 48,
            refreshable: false,
            traffic_label: None,
            updated_at: None,
        },
    ]
}

fn stub_proxies(n: usize) -> Vec<ProxyRow> {
    const GROUPS: [&str; 3] = ["Proxy", "Auto", "GLOBAL"];
    (0..n)
        .map(|i| ProxyRow {
            name: format!("node-{:02}", i + 1),
            group: GROUPS[if i % 5 == 0 {
                2
            } else if i % 3 == 0 {
                1
            } else {
                0
            }]
            .into(),
            delay_ms: (i % 7 != 0).then_some(20 + (i as u32 * 13) % 400),
            selected: i == 1,
        })
        .collect()
}

fn stub_connections(n: usize) -> Vec<ConnectionRow> {
    const PROCS: [&str; 4] = ["chrome.exe", "Code.exe", "—", "—"];
    (0..n)
        .map(|i| ConnectionRow {
            id: format!("stub-{i:04}"),
            host: format!("host-{}.example:443", i % 17),
            source: format!("127.0.0.1:{}", 40_000 + (i % 200)),
            network: if i % 2 == 0 { "tcp" } else { "udp" }.into(),
            process: PROCS[i % 4].into(),
            chain: if i % 3 == 0 {
                "DIRECT".into()
            } else {
                format!("node-{:02}", (i % 12) + 1)
            },
            rule: if i % 5 == 0 {
                "MATCH".into()
            } else {
                format!("DOMAIN (host-{}.example)", i % 17)
            },
            upload: (i as u64 * 1_337) % 50_000,
            download: (i as u64 * 8_191) % 200_000,
        })
        .collect()
}

fn stub_logs(n: usize) -> Vec<LogRow> {
    const LEVELS: [&str; 5] = ["debug", "info", "warning", "error", "info"];
    (0..n)
        .map(|i| {
            let level = LEVELS[i % 5];
            LogRow {
                id: format!("stub-log-{i:04}"),
                level: level.into(),
                message: format!("stub log line #{i} · level={level}"),
            }
        })
        .collect()
}

fn stub_rules(n: usize) -> Vec<RuleRow> {
    const TYPES: [&str; 4] = ["DOMAIN", "IP-CIDR", "GEOSITE", "MATCH"];
    const PROXIES: [&str; 3] = ["DIRECT", "Proxy", "REJECT"];
    (0..n)
        .map(|i| RuleRow {
            id: format!("stub-rule-{i:04}"),
            typ: TYPES[i % 4].into(),
            payload: if i % 4 == 3 {
                "—".into()
            } else {
                format!("example-{i}.com")
            },
            proxy: PROXIES[i % 3].into(),
            size: None,
        })
        .collect()
}

/// 映射连接表；返回 (rows, raw_total, capped)。
fn map_connections(payload: &ConnectionsPayload) -> (Vec<ConnectionRow>, usize, bool) {
    let raw_total = payload.connections.len();
    let capped = raw_total > CONNECTIONS_CAP;
    let mut rows: Vec<ConnectionRow> = payload
        .connections
        .iter()
        .take(CONNECTIONS_CAP)
        .map(|c| {
            let dest_host = if !c.metadata.host.is_empty() {
                c.metadata.host.clone()
            } else if !c.metadata.destination_ip.is_empty() {
                c.metadata.destination_ip.clone()
            } else {
                String::new()
            };
            let host = if dest_host.is_empty() {
                "—".into()
            } else if c.metadata.destination_port.is_empty() {
                dest_host
            } else {
                format!("{dest_host}:{}", c.metadata.destination_port)
            };
            let source = if c.metadata.source_ip.is_empty() {
                "—".into()
            } else if c.metadata.source_port.is_empty() {
                c.metadata.source_ip.clone()
            } else {
                format!("{}:{}", c.metadata.source_ip, c.metadata.source_port)
            };
            let chain = c.chains.last().cloned().unwrap_or_else(|| "—".into());
            let rule = if c.rule.is_empty() && c.rule_payload.is_empty() {
                "—".into()
            } else if c.rule_payload.is_empty() {
                c.rule.clone()
            } else if c.rule.is_empty() {
                c.rule_payload.clone()
            } else {
                format!("{} ({})", c.rule, c.rule_payload)
            };
            ConnectionRow {
                id: c.id.clone(),
                host,
                source,
                network: if c.metadata.network.is_empty() {
                    c.metadata.typ.clone()
                } else {
                    c.metadata.network.clone()
                },
                process: if c.metadata.process.is_empty() {
                    "—".into()
                } else {
                    c.metadata.process.clone()
                },
                chain,
                rule,
                upload: c.upload,
                download: c.download,
            }
        })
        .collect();
    debug_assert!(rows.len() <= CONNECTIONS_CAP);
    rows.truncate(CONNECTIONS_CAP);
    (rows, raw_total, capped)
}

/// 宿主：持有快照；P1 支持 Mihomo REST / stub / auto-fallback。
#[derive(Debug, Clone)]
pub struct Host {
    inner: Arc<Mutex<HostInner>>,
}

#[derive(Debug)]
struct HostInner {
    config: HostConfig,
    client: Option<MihomoClient>,
    /// `/traffic` 后台订阅；stub 时为 None。
    traffic_feed: Option<TrafficFeed>,
    /// `/logs` 后台订阅；stub 时为 None。
    logs_feed: Option<LogsFeed>,
    snapshot: UiSnapshot,
    started: Instant,
    last_up: u64,
    last_down: u64,
    last_sample: Instant,
    /// Mihomo 累计字节（用于差分速率 fallback）。
    mihomo_last_up: Option<u64>,
    mihomo_last_down: Option<u64>,
    mihomo_last_at: Option<Instant>,
    /// 连续失败次数（auto 用）。
    fail_streak: u32,
    /// UI 当前页（决定 HTTP 轮询频率）。
    ui_page: UiPageHint,
    /// `/connections` 刷新节流（页外背景探活）。
    connections_refresh_countdown: u32,
    /// 代理列表刷新节流（每 N tick）。
    proxy_refresh_countdown: u32,
    /// 规则列表刷新节流。
    rules_refresh_countdown: u32,
    /// 代理模式刷新节流。
    mode_refresh_countdown: u32,
    /// 测速进度（跨线程）。
    delay_progress: Arc<Mutex<DelayTestProgress>>,
    /// 测速是否在跑（防重入）。
    delay_running: Arc<AtomicBool>,
    /// 测速取消请求（组间 / 叶 chunk 间轮询）。
    delay_cancel: Arc<AtomicBool>,
    /// Profiles 上次自动刷新时刻。
    last_profile_auto_refresh: Instant,
}

impl HostInner {
    /// 写入操作反馈（UI 状态条 / toast 同源）。
    fn set_notice(&mut self, ok: bool, message: impl Into<String>) {
        self.snapshot.last_action = Some(if ok {
            ActionNotice::ok(message)
        } else {
            ActionNotice::err(message)
        });
    }
}

impl Default for Host {
    fn default() -> Self {
        Self::new()
    }
}

impl Host {
    pub fn new() -> Self {
        Self::with_config(HostConfig::resolve(None))
    }

    pub fn with_config(config: HostConfig) -> Self {
        let client = match config.source {
            DataSourceKind::Stub => None,
            DataSourceKind::Auto | DataSourceKind::Mihomo => Some(MihomoClient::new(
                config.mihomo_url.clone(),
                config.mihomo_secret.clone(),
            )),
        };

        let mut snapshot = UiSnapshot::placeholder();
        snapshot.configured_source = config.source;
        snapshot.home_show_cards = config.home_show_cards;
        snapshot.debug_overlay = config.debug_overlay;
        snapshot.system_proxy = config.system_proxy;
        snapshot.active_source = match config.source {
            DataSourceKind::Stub => ActiveSource::Stub,
            DataSourceKind::Mihomo => ActiveSource::Mihomo,
            DataSourceKind::Auto => ActiveSource::Mihomo, // 首 tick 再探活
        };
        snapshot.stub = snapshot.active_source.is_stub();
        snapshot.source_detail = match config.source {
            DataSourceKind::Stub => "forced stub (--stub / CVAU_DATA_SOURCE=stub)".into(),
            DataSourceKind::Mihomo => format!("mihomo {}", config.mihomo_url),
            DataSourceKind::Auto => format!("auto → try {}", config.mihomo_url),
        };

        let mut traffic_feed = None;
        let mut logs_feed = None;

        // Auto/Mihomo：启动时轻量探活，失败则立即标明 fallback（Auto）或错误（Mihomo）。
        if let Some(ref c) = client {
            match c.probe() {
                Ok(body) => {
                    let ver = body.chars().take(80).collect::<String>();
                    snapshot.active_source = ActiveSource::Mihomo;
                    snapshot.stub = false;
                    snapshot.source_detail = format!("mihomo {} · {ver}", c.base());
                    snapshot.connections = Arc::new(Vec::new());
                    snapshot.logs = Arc::new(RingBuffer::with_capacity(LOGS_CAP));
                    snapshot.rules = Arc::new(Vec::new());
                    traffic_feed = Some(TrafficFeed::start(
                        config.mihomo_url.clone(),
                        config.mihomo_secret.clone(),
                    ));
                    logs_feed = Some(LogsFeed::start(
                        config.mihomo_url.clone(),
                        config.mihomo_secret.clone(),
                        "info",
                    ));
                }
                Err(e) => match config.source {
                    DataSourceKind::Auto => {
                        snapshot.active_source = ActiveSource::FallbackStub;
                        snapshot.stub = true;
                        snapshot.source_detail =
                            format!("fallback-stub · Mihomo 不可用 ({}): {e}", c.base());
                    }
                    DataSourceKind::Mihomo => {
                        snapshot.active_source = ActiveSource::Mihomo;
                        snapshot.stub = false;
                        snapshot.source_detail = format!("mihomo ERROR · {}: {e}", c.base());
                        snapshot.connections = Arc::new(Vec::new());
                        snapshot.proxies = Arc::new(Vec::new());
                        snapshot.logs = Arc::new(RingBuffer::with_capacity(LOGS_CAP));
                        snapshot.rules = Arc::new(Vec::new());
                        traffic_feed = Some(TrafficFeed::start(
                            config.mihomo_url.clone(),
                            config.mihomo_secret.clone(),
                        ));
                        logs_feed = Some(LogsFeed::start(
                            config.mihomo_url.clone(),
                            config.mihomo_secret.clone(),
                            "info",
                        ));
                    }
                    DataSourceKind::Stub => {}
                },
            }
        }

        let now = Instant::now();
        Self {
            inner: Arc::new(Mutex::new(HostInner {
                config,
                client,
                traffic_feed,
                logs_feed,
                snapshot,
                started: now,
                last_up: 0,
                last_down: 0,
                last_sample: now,
                mihomo_last_up: None,
                mihomo_last_down: None,
                mihomo_last_at: None,
                fail_streak: 0,
                ui_page: UiPageHint::Home,
                connections_refresh_countdown: 0,
                proxy_refresh_countdown: 0,
                rules_refresh_countdown: 0,
                mode_refresh_countdown: 0,
                delay_progress: Arc::new(Mutex::new(DelayTestProgress::default())),
                delay_running: Arc::new(AtomicBool::new(false)),
                delay_cancel: Arc::new(AtomicBool::new(false)),
                last_profile_auto_refresh: now,
            })),
        }
    }

    /// UI 导航时写入当前页；切页立刻拉起该页相关 HTTP（countdown=0）。
    pub fn set_ui_page(&self, page: UiPageHint) {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if g.ui_page == page {
            return;
        }
        g.ui_page = page;
        match page {
            UiPageHint::Connections => g.connections_refresh_countdown = 0,
            UiPageHint::Proxies => g.proxy_refresh_countdown = 0,
            UiPageHint::Rules => g.rules_refresh_countdown = 0,
            UiPageHint::Home | UiPageHint::Settings => g.mode_refresh_countdown = 0,
            UiPageHint::Profiles | UiPageHint::Logs => {}
        }
    }

    pub fn ui_page(&self) -> UiPageHint {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).ui_page
    }

    pub fn config(&self) -> HostConfig {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .config
            .clone()
    }

    /// 运行时切换数据源（UI / CLI 热切）。不自动落盘。
    pub fn set_source_kind(&self, kind: DataSourceKind) {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        apply_source_kind(&mut g, kind);
    }

    /// 更新 theme 字符串（`light`/`dark`/`system`）；不落盘。
    pub fn set_theme(&self, theme: &str) {
        let t = theme.trim().to_ascii_lowercase();
        if !matches!(t.as_str(), "light" | "dark" | "system") {
            return;
        }
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.config.theme = t;
        g.config.layer_theme = ConfigLayer::SettingsFile;
    }

    /// 更新界面语言（`system`/`zh-CN`/`en`）；不落盘。
    pub fn set_locale(&self, locale: &str) {
        let loc = locale.trim();
        let normalized = match loc {
            "system" | "auto" => "system",
            "zh-CN" | "zh" | "zh_CN" | "zh-Hans" => "zh-CN",
            "en" | "en-US" | "en_US" => "en",
            _ => return,
        };
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.config.locale = normalized.into();
    }

    /// 用 settings.json 字段热更新连接参数并重建客户端（不读 CLI/env）。
    pub fn apply_persisted_connection(&self, settings: &AppSettings) {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.config.mihomo_url = settings.mihomo_url.clone();
        g.config.mihomo_secret = settings.mihomo_secret.clone();
        g.config.theme = settings.theme.clone();
        g.config.locale = settings.locale.clone();
        g.config.home_show_cards = settings.home_show_cards;
        g.snapshot.home_show_cards = settings.home_show_cards;
        g.config.debug_overlay = settings.debug_overlay;
        g.snapshot.debug_overlay = settings.debug_overlay;
        g.config.system_proxy = settings.system_proxy;
        g.snapshot.system_proxy = settings.system_proxy;
        g.config.profile_auto_refresh_secs = settings.profile_auto_refresh_secs;
        g.config.layer_url = ConfigLayer::SettingsFile;
        g.config.layer_secret = if settings.mihomo_secret.is_some() {
            ConfigLayer::SettingsFile
        } else {
            ConfigLayer::Default
        };
        g.config.layer_theme = ConfigLayer::SettingsFile;
        apply_source_kind(&mut g, settings.data_source_kind());
        g.config.layer_source = ConfigLayer::SettingsFile;
    }

    /// D4c：切换 Home 简单卡片区；不自动落盘。
    pub fn set_home_show_cards(&self, show: bool) {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.config.home_show_cards = show;
        g.snapshot.home_show_cards = show;
    }

    pub fn home_show_cards(&self) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .config
            .home_show_cards
    }

    /// 开发用 Debug overlay；不自动落盘。
    pub fn set_debug_overlay(&self, on: bool) {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.config.debug_overlay = on;
        g.snapshot.debug_overlay = on;
    }

    pub fn debug_overlay(&self) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .config
            .debug_overlay
    }

    pub fn system_proxy_enabled(&self) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .config
            .system_proxy
    }

    /// 开关 Windows 系统代理（WinINET）。失败返回 Err，调用方应钉状态条错误。
    ///
    /// 启用时端口来自 Mihomo `mixed-port`/`port`；stub 用 [`DEFAULT_MIXED_PORT`]。
    pub fn set_system_proxy(&self, enable: bool) -> Result<String, String> {
        let (port, prefer_host) = {
            let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let port = if g.snapshot.stub || g.client.is_none() {
                Ok(DEFAULT_MIXED_PORT)
            } else if let Some(ref c) = g.client {
                c.fetch_http_proxy_port()
            } else {
                Ok(DEFAULT_MIXED_PORT)
            };
            (port, "127.0.0.1".to_string())
        };
        let port = port?;

        #[cfg(windows)]
        let apply_result = if enable {
            enable_system_proxy(&prefer_host, port, SYSPROXY_BYPASS)
                .map(|_| format!("系统代理 ON · {prefer_host}:{port}"))
        } else {
            disable_system_proxy().map(|_| "系统代理 OFF".into())
        };
        #[cfg(not(windows))]
        let apply_result: Result<String, String> = Err("系统代理仅 Windows".into());

        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        match apply_result {
            Ok(msg) => {
                g.config.system_proxy = enable;
                g.snapshot.system_proxy = enable;
                g.set_notice(true, msg.clone());
                Ok(msg)
            }
            Err(e) => {
                // 失败不改偏好开关（保持上次成功态）；通知 UI。
                g.set_notice(false, format!("系统代理失败: {e}"));
                Err(e)
            }
        }
    }

    /// 切换代理模式（Mihomo `PATCH /configs`；stub 仅改本地快照）。
    pub fn set_proxy_mode(&self, mode: ProxyMode) -> Result<(), String> {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if g.snapshot.stub || g.client.is_none() {
            g.snapshot.proxy_mode = mode;
            g.set_notice(true, format!("mode → {} (stub)", mode.as_str()));
            return Ok(());
        }
        let client = g
            .client
            .clone()
            .ok_or_else(|| "no mihomo client".to_string())?;
        match client.patch_mode(mode) {
            Ok(()) => {
                g.snapshot.proxy_mode = mode;
                g.mode_refresh_countdown = 0;
                g.set_notice(true, format!("mode → {} (PATCH /configs)", mode.as_str()));
                Ok(())
            }
            Err(e) => {
                g.set_notice(false, format!("mode 失败: {e}"));
                Err(e)
            }
        }
    }

    pub fn tun_enabled(&self) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .snapshot
            .tun_enable
    }

    /// TUN 前置条件（管理员 / wintun）；Windows 真探测，其它平台恒「未就绪」。
    pub fn tun_prereq(&self) -> TunPrereqView {
        #[cfg(windows)]
        {
            let p = tun_helper::probe();
            TunPrereqView {
                elevated: p.elevated,
                wintun_ok: p.wintun_ok,
                summary: p.summarize(),
                ready: p.ready(),
            }
        }
        #[cfg(not(windows))]
        {
            TunPrereqView {
                elevated: false,
                wintun_ok: false,
                summary: "非 Windows · TUN helper 不可用".into(),
                ready: false,
            }
        }
    }

    /// 以管理员重启本进程（UAC）。Ok(true)=已发起提升启动；Ok(false)=用户取消。
    pub fn request_admin_restart(&self) -> Result<bool, String> {
        #[cfg(windows)]
        {
            match tun_helper::request_admin_restart() {
                Ok(started) => {
                    let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let msg = if started {
                        "已请求管理员重启（UAC）· 确认后请关闭本窗口".to_string()
                    } else {
                        "已取消 UAC · 未改系统，可继续用系统代理".to_string()
                    };
                    g.set_notice(started, msg);
                    Ok(started)
                }
                Err(e) => {
                    let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let msg = format!("提权失败（可恢复）: {e}");
                    g.set_notice(false, msg.clone());
                    Err(msg)
                }
            }
        }
        #[cfg(not(windows))]
        {
            Err("request_admin_restart 仅 Windows".into())
        }
    }

    /// 打开 wintun 官方说明页（浏览器）。
    pub fn open_wintun_help(&self) -> Result<(), String> {
        #[cfg(windows)]
        {
            match tun_helper::open_wintun_help() {
                Ok(()) => {
                    let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    g.set_notice(true, "已打开 wintun 说明页");
                    Ok(())
                }
                Err(e) => {
                    let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                    let msg = format!("打开说明失败（可恢复）: {e}");
                    g.set_notice(false, msg.clone());
                    Err(msg)
                }
            }
        }
        #[cfg(not(windows))]
        {
            Err("open_wintun_help 仅 Windows".into())
        }
    }

    /// 开关 TUN（Mihomo `PATCH /configs` `tun.enable`；stub / 无核心仅改本地模拟态）。
    ///
    /// 真核心开启前做管理员/wintun 预检；失败返回 Err、不翻转开关（可恢复）。
    /// stub 成功文案会提示需管理员权限与 wintun 驱动。
    pub fn set_tun_enable(&self, enable: bool) -> Result<String, String> {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if g.snapshot.stub || g.client.is_none() {
            g.snapshot.tun_enable = enable;
            let msg = if enable {
                "TUN 已开启（演示模式）· 接真核心后可能需管理员与 wintun".to_string()
            } else {
                "TUN 已关闭（演示模式）".to_string()
            };
            g.set_notice(true, msg.clone());
            return Ok(msg);
        }
        // 真核心：开启前预检；关闭不拦。预检失败不 PATCH、不翻开关。
        if enable {
            #[cfg(windows)]
            {
                if let Err(e) = tun_helper::preflight_enable() {
                    g.set_notice(false, e.clone());
                    return Err(e);
                }
            }
        }
        let client = g
            .client
            .clone()
            .ok_or_else(|| "no mihomo client".to_string())?;
        match client.patch_tun_enable(enable) {
            Ok(()) => {
                g.snapshot.tun_enable = enable;
                g.mode_refresh_countdown = 0;
                let msg = if enable {
                    "TUN ON · PATCH /configs tun.enable".to_string()
                } else {
                    "TUN OFF · PATCH /configs tun.enable".to_string()
                };
                g.set_notice(true, msg.clone());
                Ok(msg)
            }
            Err(e) => {
                let msg = format!("TUN 失败（可恢复）: {e}");
                g.set_notice(false, msg.clone());
                Err(msg)
            }
        }
    }

    /// 选节点（Mihomo `PUT /proxies/{group}`；stub 本地标记 selected）。
    pub fn select_proxy(&self, group: &str, name: &str) -> Result<(), String> {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if g.snapshot.stub || g.client.is_none() {
            apply_local_proxy_selection(
                Arc::make_mut(&mut g.snapshot.proxies).as_mut_slice(),
                group,
                name,
            );
            g.set_notice(true, format!("select {group}/{name} (stub)"));
            return Ok(());
        }
        let client = g
            .client
            .clone()
            .ok_or_else(|| "no mihomo client".to_string())?;
        match client.select_proxy(group, name) {
            Ok(()) => {
                apply_local_proxy_selection(
                    Arc::make_mut(&mut g.snapshot.proxies).as_mut_slice(),
                    group,
                    name,
                );
                g.proxy_refresh_countdown = 0;
                g.set_notice(true, format!("select {group}/{name}"));
                Ok(())
            }
            Err(e) => {
                g.set_notice(false, format!("选节点失败: {e}"));
                Err(e)
            }
        }
    }

    /// 当前测速进度（UI 轮询）。
    pub fn delay_test_progress(&self) -> DelayTestProgress {
        let progress = {
            let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            Arc::clone(&g.delay_progress)
        };
        let guard = progress.lock().unwrap_or_else(|e| e.into_inner());
        let out = guard.clone();
        drop(guard);
        out
    }

    pub fn delay_test_running(&self) -> bool {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.delay_running.load(Ordering::SeqCst)
    }

    /// 刷新单个代理集合（`PUT /providers/proxies/{name}`；stub 本地模拟）。
    /// Compatible / 不可刷新集合返回 Err。
    pub fn refresh_proxy_provider(&self, name: &str) -> Result<String, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("provider 名为空".into());
        }
        let (stub, client, refreshable) = {
            let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let refreshable = g
                .snapshot
                .providers
                .iter()
                .find(|p| p.name == name)
                .map(|p| p.refreshable)
                .unwrap_or(true);
            (g.snapshot.stub, g.client.clone(), refreshable)
        };
        if !refreshable {
            return Err(format!("集合 {name} 为 Compatible，无需刷新"));
        }

        if stub || client.is_none() {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if g.snapshot.providers.is_empty() {
                g.snapshot.providers = Arc::new(stub_providers());
            }
            let mut found = false;
            for row in Arc::make_mut(&mut g.snapshot.providers).iter_mut() {
                if row.name == name {
                    row.updated_at = Some("stub-now".into());
                    found = true;
                    break;
                }
            }
            if !found {
                return Err(format!("stub 无集合 {name}"));
            }
            let msg = format!("已刷新集合 (stub) · {name}");
            g.set_notice(true, msg.clone());
            g.proxy_refresh_countdown = 0;
            return Ok(msg);
        }

        let client = client.ok_or_else(|| "no mihomo client".to_string())?;
        client.update_proxy_provider(name)?;
        let proxies_payload = client.fetch_proxies().ok();
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let _ = refresh_providers_now(&mut g, &client);
        g.proxy_refresh_countdown = 0;
        if let Some(payload) = proxies_payload {
            let new_rows = map_proxies(&payload);
            if !new_rows.is_empty() {
                g.snapshot.proxies = Arc::new(new_rows);
            }
        }
        let msg = format!("已刷新集合 · {name}");
        g.set_notice(true, msg.clone());
        Ok(msg)
    }

    /// 请求取消进行中的测速（组间 / 叶 chunk 间生效；在飞 HTTP 仍可能跑完）。
    /// 未在跑时为 no-op。
    pub fn cancel_proxies_delay_test(&self) {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if !g.delay_running.load(Ordering::SeqCst) {
            return;
        }
        g.delay_cancel.store(true, Ordering::SeqCst);
        let progress = Arc::clone(&g.delay_progress);
        drop(g);
        let mut p = progress.lock().unwrap_or_else(|e| e.into_inner());
        p.cancel_requested = true;
        p.message = "取消中…".into();
    }

    /// 启动测速（后台线程；进度见 [`Self::delay_test_progress`]）。
    /// stub 立即同步完成。已在跑则返回 Err。
    pub fn start_proxies_delay_test(&self) -> Result<(), String> {
        let (stub, client, groups, names, progress, running, cancel, host) = {
            let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if g.delay_running.load(Ordering::SeqCst) {
                return Err("测速进行中".into());
            }
            let mut groups: Vec<String> =
                g.snapshot.proxies.iter().map(|p| p.group.clone()).collect();
            groups.sort();
            groups.dedup();
            let mut names: Vec<String> =
                g.snapshot.proxies.iter().map(|p| p.name.clone()).collect();
            names.sort();
            names.dedup();
            (
                g.snapshot.stub,
                g.client.clone(),
                groups,
                names,
                Arc::clone(&g.delay_progress),
                Arc::clone(&g.delay_running),
                Arc::clone(&g.delay_cancel),
                self.clone(),
            )
        };

        if stub || client.is_none() {
            return self.test_proxies_delay_stub().map(|_| ());
        }

        let client = client.ok_or_else(|| "no mihomo client".to_string())?;
        let total = (groups.len() + names.len().min(DELAY_TEST_LEAF_CAP)) as u32;
        cancel.store(false, Ordering::SeqCst);
        running.store(true, Ordering::SeqCst);
        {
            let mut p = progress.lock().unwrap_or_else(|e| e.into_inner());
            *p = DelayTestProgress {
                running: true,
                done: 0,
                total,
                message: format!("并行≤{DELAY_TEST_PARALLEL}"),
                cancel_requested: false,
                leaf_capped: false,
                leaf_total: 0,
                leaf_tested: 0,
            };
        }

        thread::Builder::new()
            .name("cvau-delay".into())
            .spawn(move || {
                let result = run_delay_test(
                    client,
                    groups,
                    names,
                    &progress,
                    &cancel,
                    DELAY_TEST_PARALLEL,
                );
                apply_delay_results(&host, result);
                running.store(false, Ordering::SeqCst);
                cancel.store(false, Ordering::SeqCst);
            })
            .map_err(|e| format!("spawn delay: {e}"))?;
        Ok(())
    }

    /// 同步测速（stub / headless / 测试）。真 Mihomo 时也会阻塞跑完。
    pub fn test_proxies_delay(&self) -> Result<String, String> {
        let (stub, client, groups, names) = {
            let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let mut groups: Vec<String> =
                g.snapshot.proxies.iter().map(|p| p.group.clone()).collect();
            groups.sort();
            groups.dedup();
            let mut names: Vec<String> =
                g.snapshot.proxies.iter().map(|p| p.name.clone()).collect();
            names.sort();
            names.dedup();
            (g.snapshot.stub, g.client.clone(), groups, names)
        };

        if stub || client.is_none() {
            return self.test_proxies_delay_stub();
        }

        let client = client.ok_or_else(|| "no mihomo client".to_string())?;
        let progress = {
            let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            Arc::clone(&g.delay_progress)
        };
        let total = (groups.len() + names.len().min(DELAY_TEST_LEAF_CAP)) as u32;
        let cancel = {
            let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.delay_cancel.store(false, Ordering::SeqCst);
            Arc::clone(&g.delay_cancel)
        };
        {
            let mut p = progress.lock().unwrap_or_else(|e| e.into_inner());
            *p = DelayTestProgress {
                running: true,
                done: 0,
                total,
                message: "sync".into(),
                cancel_requested: false,
                leaf_capped: false,
                leaf_total: 0,
                leaf_tested: 0,
            };
        }
        let result = run_delay_test(
            client,
            groups,
            names,
            &progress,
            &cancel,
            DELAY_TEST_PARALLEL,
        );
        apply_delay_results(self, result);
        let p = self.delay_test_progress();
        if p.message.contains("写入") && !p.message.contains("0 ·") {
            Ok(p.message)
        } else if p.message.is_empty() {
            Err("测速无结果".into())
        } else {
            // 有写入则 Ok
            let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            match &g.snapshot.last_action {
                Some(a) if a.ok => Ok(a.message.clone()),
                Some(a) => Err(a.message.clone()),
                None => Err(p.message),
            }
        }
    }

    fn test_proxies_delay_stub(&self) -> Result<String, String> {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let mut n = 0u32;
        for (i, row) in Arc::make_mut(&mut g.snapshot.proxies)
            .iter_mut()
            .enumerate()
        {
            row.delay_ms = Some(20 + (i as u32 * 17) % 380);
            n += 1;
        }
        let msg = format!("测速完成 (stub) · {n} 行");
        g.snapshot.delay_leaf_capped = false;
        g.snapshot.delay_leaf_total = n;
        g.snapshot.delay_leaf_tested = n;
        g.set_notice(true, msg.clone());
        if let Ok(mut p) = g.delay_progress.lock() {
            *p = DelayTestProgress {
                running: false,
                done: n,
                total: n,
                message: msg.clone(),
                cancel_requested: false,
                leaf_capped: false,
                leaf_total: n,
                leaf_tested: n,
            };
        }
        Ok(msg)
    }

    /// Profiles 定时刷新间隔（秒）；0 = 关。
    pub fn set_profile_auto_refresh_secs(&self, secs: u64) {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.config.profile_auto_refresh_secs = secs;
    }

    pub fn profile_auto_refresh_secs(&self) -> u64 {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .config
            .profile_auto_refresh_secs
    }

    /// 启用 profile：本地标记 + 若有 Mihomo 则 `PUT /configs` payload 热加载。
    pub fn activate_profile(&self, path: &std::path::Path) -> Result<String, String> {
        let (client, stub) = {
            let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            (g.client.clone(), g.snapshot.stub || g.client.is_none())
        };
        let result = if stub {
            profiles::activate_profile(path, None)
        } else {
            profiles::activate_profile(path, client.as_ref())
        };
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        match &result {
            Ok(msg) => {
                g.set_notice(true, msg.clone());
                // 热加载后尽快刷代理/规则
                g.proxy_refresh_countdown = 0;
                g.rules_refresh_countdown = 0;
                g.mode_refresh_countdown = 0;
            }
            Err(e) => {
                // 可能已本地标记但仍热加载失败
                let local_ok = e.contains("已标记启用");
                g.set_notice(local_ok, e.clone());
            }
        }
        result
    }

    /// 把当前 `HostConfig` 中可由 UI 管理的字段写入 `settings.json`。
    pub fn persist_settings(&self) -> std::io::Result<std::path::PathBuf> {
        let cfg = self.config();
        save_settings(&cfg.to_app_settings())
    }

    /// 从磁盘重载 settings.json，并应用到连接（忽略当时的 CLI/env 覆盖——用于「外置编辑后重载」）。
    pub fn reload_settings_file(&self) -> AppSettings {
        let s = load_settings();
        self.apply_persisted_connection(&s);
        s
    }

    pub fn snapshot(&self) -> UiSnapshot {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .snapshot
            .clone()
    }

    /// 推进采样。返回按因失效提示（供 RegionLedger）。
    pub fn tick(&self) -> TickOutcome {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let out = match g.config.source {
            DataSourceKind::Stub => tick_stub(&mut g),
            DataSourceKind::Auto => {
                if g.snapshot.active_source == ActiveSource::FallbackStub && g.fail_streak >= 3 {
                    // 已 fallback：需 fail_streak≥3 且 tick%8==0 才探活（防 thrash）
                    if g.snapshot.tick % 8 == 0 {
                        if let Some(ref client) = g.client.clone() {
                            if client.probe().is_ok() {
                                g.fail_streak = 0;
                                g.snapshot.active_source = ActiveSource::Mihomo;
                                g.snapshot.stub = false;
                                g.snapshot.source_detail =
                                    format!("mihomo recovered · {}", client.base());
                                let out = tick_mihomo(&mut g);
                                maybe_auto_refresh_profiles(&mut g);
                                return out;
                            }
                        }
                    }
                    tick_stub(&mut g)
                } else {
                    tick_mihomo(&mut g)
                }
            }
            DataSourceKind::Mihomo => tick_mihomo(&mut g),
        };
        maybe_auto_refresh_profiles(&mut g);
        out
    }
}

fn stop_traffic_feed(g: &mut HostInner) {
    if let Some(feed) = g.traffic_feed.take() {
        feed.stop();
    }
}

fn stop_logs_feed(g: &mut HostInner) {
    if let Some(feed) = g.logs_feed.take() {
        feed.stop();
    }
}

fn stop_live_feeds(g: &mut HostInner) {
    stop_traffic_feed(g);
    stop_logs_feed(g);
}

fn restart_live_feeds(g: &mut HostInner) {
    stop_live_feeds(g);
    g.traffic_feed = Some(TrafficFeed::start(
        g.config.mihomo_url.clone(),
        g.config.mihomo_secret.clone(),
    ));
    g.logs_feed = Some(LogsFeed::start(
        g.config.mihomo_url.clone(),
        g.config.mihomo_secret.clone(),
        "info",
    ));
}

fn apply_local_proxy_selection(rows: &mut [ProxyRow], group: &str, name: &str) {
    for row in rows.iter_mut() {
        if row.group == group {
            row.selected = row.name == name;
        }
    }
}

fn apply_source_kind(g: &mut HostInner, kind: DataSourceKind) {
    g.config.source = kind;
    g.snapshot.configured_source = kind;
    g.snapshot.home_show_cards = g.config.home_show_cards;
    g.snapshot.debug_overlay = g.config.debug_overlay;
    g.snapshot.system_proxy = g.config.system_proxy;
    g.fail_streak = 0;
    g.proxy_refresh_countdown = 0;
    g.rules_refresh_countdown = 0;
    g.mode_refresh_countdown = 0;
    match kind {
        DataSourceKind::Stub => {
            stop_live_feeds(g);
            g.client = None;
            g.snapshot.active_source = ActiveSource::Stub;
            g.snapshot.stub = true;
            g.snapshot.rate_source = RateSource::Stub;
            g.snapshot.source_detail = "forced stub".into();
            fill_stub_lists(&mut g.snapshot);
            g.mihomo_last_up = None;
            g.mihomo_last_down = None;
            g.mihomo_last_at = None;
        }
        DataSourceKind::Auto | DataSourceKind::Mihomo => {
            let client =
                MihomoClient::new(g.config.mihomo_url.clone(), g.config.mihomo_secret.clone());
            match client.probe() {
                Ok(body) => {
                    let ver = body.chars().take(80).collect::<String>();
                    g.snapshot.active_source = ActiveSource::Mihomo;
                    g.snapshot.stub = false;
                    g.snapshot.source_detail = format!("mihomo {} · {ver}", client.base());
                    g.snapshot.connections = Arc::new(Vec::new());
                    g.snapshot.logs = Arc::new(RingBuffer::with_capacity(LOGS_CAP));
                    g.snapshot.rules = Arc::new(Vec::new());
                    restart_live_feeds(g);
                }
                Err(e) => {
                    if kind == DataSourceKind::Auto {
                        stop_live_feeds(g);
                        g.snapshot.active_source = ActiveSource::FallbackStub;
                        g.snapshot.stub = true;
                        g.snapshot.rate_source = RateSource::Stub;
                        g.snapshot.source_detail =
                            format!("fallback-stub · Mihomo 不可用 ({}): {e}", client.base());
                        fill_stub_lists(&mut g.snapshot);
                    } else {
                        g.snapshot.active_source = ActiveSource::Mihomo;
                        g.snapshot.stub = false;
                        g.snapshot.source_detail = format!("mihomo ERROR · {}: {e}", client.base());
                        restart_live_feeds(g);
                    }
                }
            }
            g.client = Some(client);
        }
    }
}

fn push_rate_sample(g: &mut HostInner) {
    let up = g.snapshot.up_rate;
    let down = g.snapshot.down_rate;
    // Idle 0/0：勿重复 push，避免 sparkline 每 tick 强制 scroll/notify。
    // 非零稳态速率仍每拍采样，曲线保持滚动。
    if up == 0 && down == 0 {
        if let Some((lu, ld)) = g.snapshot.rate_history.iter().last() {
            if lu == 0 && ld == 0 {
                return;
            }
        }
    }
    g.snapshot.rate_history.push(up, down);
}

/// 连接行 id 序列是否变化（增删/重排）。
fn connections_structure_changed(prev: &[ConnectionRow], next: &[ConnectionRow]) -> bool {
    if prev.len() != next.len() {
        return true;
    }
    prev.iter().zip(next.iter()).any(|(a, b)| a.id != b.id)
}

/// 概况带速率字段是否变化（不含 rate_history 采样）。
fn traffic_vitals_changed(
    before: (u64, u64, u64, u64, RateSource),
    after: (u64, u64, u64, u64, RateSource),
) -> bool {
    before != after
}

struct DelayTestResult {
    delay_map: HashMap<String, u32>,
    group_ok: u32,
    group_fail: u32,
    leaf_ok: u32,
    leaf_fail: u32,
    cancelled: bool,
    leaf_capped: bool,
    leaf_total: u32,
    leaf_tested: u32,
}

fn set_delay_progress(
    progress: &Mutex<DelayTestProgress>,
    mut update: impl FnMut(&mut DelayTestProgress),
) {
    if let Ok(mut p) = progress.lock() {
        update(&mut p);
    }
}

fn delay_cancel_requested(cancel: &AtomicBool) -> bool {
    cancel.load(Ordering::SeqCst)
}

fn run_delay_test(
    client: MihomoClient,
    groups: Vec<String>,
    names: Vec<String>,
    progress: &Mutex<DelayTestProgress>,
    cancel: &AtomicBool,
    parallel: usize,
) -> DelayTestResult {
    const TIMEOUT_MS: u32 = 5_000;
    let test_url = MihomoClient::DEFAULT_DELAY_URL;
    let mut delay_map: HashMap<String, u32> = HashMap::new();
    let mut group_ok = 0u32;
    let mut group_fail = 0u32;
    let mut done = 0u32;
    let mut cancelled = false;

    for group in &groups {
        if delay_cancel_requested(cancel) {
            cancelled = true;
            break;
        }
        set_delay_progress(progress, |p| {
            p.message = format!("group {group}");
        });
        match client.test_group_delay(group, test_url, TIMEOUT_MS) {
            Ok(map) => {
                if map.is_empty() {
                    group_fail += 1;
                } else {
                    group_ok += 1;
                    for (k, v) in map {
                        delay_map.insert(k, v);
                    }
                }
            }
            Err(_) => {
                group_fail += 1;
            }
        }
        done += 1;
        set_delay_progress(progress, |p| {
            p.done = done;
        });
    }

    let mut leaf_ok = 0u32;
    let mut leaf_fail = 0u32;
    let parallel = parallel.max(1);
    let mut leaf_capped = false;
    let mut leaf_total = 0u32;
    let mut leaf_tested = 0u32;

    if !cancelled {
        let missing_all: Vec<String> = names
            .into_iter()
            .filter(|n| !delay_map.contains_key(n))
            .collect();
        leaf_total = missing_all.len() as u32;
        leaf_capped = missing_all.len() > DELAY_TEST_LEAF_CAP;
        let missing: Vec<String> = missing_all.into_iter().take(DELAY_TEST_LEAF_CAP).collect();
        leaf_tested = missing.len() as u32;
        set_delay_progress(progress, |p| {
            p.leaf_capped = leaf_capped;
            p.leaf_total = leaf_total;
            p.leaf_tested = leaf_tested;
            if leaf_capped {
                p.message = format!("叶截断 {leaf_tested}/{leaf_total}");
            }
        });

        for chunk in missing.chunks(parallel) {
            if delay_cancel_requested(cancel) {
                cancelled = true;
                break;
            }
            let mut handles = Vec::with_capacity(chunk.len());
            for name in chunk {
                let client = client.clone();
                let name = name.clone();
                handles.push(thread::spawn(move || {
                    let r = client.test_proxy_delay(&name, test_url, TIMEOUT_MS);
                    (name, r)
                }));
            }
            for h in handles {
                match h.join() {
                    Ok((name, Ok(d))) => {
                        delay_map.insert(name, d);
                        leaf_ok += 1;
                    }
                    Ok((_, Err(_))) => {
                        leaf_fail += 1;
                    }
                    Err(_) => {
                        leaf_fail += 1;
                    }
                }
                done += 1;
                set_delay_progress(progress, |p| {
                    p.done = done;
                    p.message = if delay_cancel_requested(cancel) {
                        "取消中…".into()
                    } else if leaf_capped {
                        format!("leaf parallel≤{parallel} · 叶截断 {leaf_tested}/{leaf_total}")
                    } else {
                        format!("leaf parallel≤{parallel}")
                    };
                });
            }
        }
    }

    if cancelled {
        set_delay_progress(progress, |p| {
            p.cancel_requested = true;
            p.message = "取消中…".into();
        });
    }

    DelayTestResult {
        delay_map,
        group_ok,
        group_fail,
        leaf_ok,
        leaf_fail,
        cancelled,
        leaf_capped,
        leaf_total,
        leaf_tested,
    }
}

fn apply_delay_results(host: &Host, result: DelayTestResult) {
    let (progress, msg, applied) = {
        let mut g = host.inner.lock().unwrap_or_else(|e| e.into_inner());
        let mut applied = 0u32;
        for row in Arc::make_mut(&mut g.snapshot.proxies).iter_mut() {
            if let Some(d) = result.delay_map.get(&row.name) {
                row.delay_ms = Some(*d);
                applied += 1;
            }
        }
        g.proxy_refresh_countdown = 0;
        g.snapshot.delay_leaf_capped = result.leaf_capped;
        g.snapshot.delay_leaf_total = result.leaf_total;
        g.snapshot.delay_leaf_tested = result.leaf_tested;
        let verb = if result.cancelled {
            "测速已取消"
        } else {
            "测速完成"
        };
        let mut msg = format!(
            "{verb} · 写入 {applied} · group ok/fail={}/{} · leaf ok/fail={}/{} · 并行≤{}",
            result.group_ok,
            result.group_fail,
            result.leaf_ok,
            result.leaf_fail,
            DELAY_TEST_PARALLEL
        );
        if result.leaf_capped {
            msg.push_str(&format!(
                " · 叶截断 {}/{}",
                result.leaf_tested, result.leaf_total
            ));
        }
        // 取消是用户意图，不当错误；无结果的完成仍标失败色。
        let ok = result.cancelled || applied > 0;
        g.set_notice(ok, msg.clone());
        (Arc::clone(&g.delay_progress), msg, applied)
    };
    {
        let mut p = progress.lock().unwrap_or_else(|e| e.into_inner());
        let total = p.total.max(p.done).max(applied);
        *p = DelayTestProgress {
            running: false,
            done: p.done.max(applied),
            total,
            message: msg,
            cancel_requested: result.cancelled,
            leaf_capped: result.leaf_capped,
            leaf_total: result.leaf_total,
            leaf_tested: result.leaf_tested,
        };
    }
}

fn maybe_auto_refresh_profiles(g: &mut HostInner) {
    let secs = g.config.profile_auto_refresh_secs;
    if secs == 0 {
        return;
    }
    if g.last_profile_auto_refresh.elapsed() < Duration::from_secs(secs) {
        return;
    }
    g.last_profile_auto_refresh = Instant::now();
    let Ok(rows) = list_profiles() else {
        return;
    };
    let mut ok_n = 0u32;
    let mut fail_n = 0u32;
    for row in rows.iter().filter(|r| r.has_update_url) {
        match update_subscription(&row.path) {
            Ok(_) => ok_n += 1,
            Err(_) => fail_n += 1,
        }
    }
    if ok_n + fail_n > 0 {
        g.set_notice(
            fail_n == 0,
            format!("订阅定时刷新 · ok={ok_n} fail={fail_n} · 间隔 {secs}s"),
        );
    }
}

/// Stub wave ω (rad/s of elapsed arg). Keep in lockstep with `cvau_ui::motion`.
pub const STUB_OMEGA_UP: f64 = 0.55;
pub const STUB_OMEGA_DOWN: f64 = 0.37;

fn tick_stub(g: &mut HostInner) -> TickOutcome {
    let elapsed = g.started.elapsed().as_secs_f64();
    // 光滑慢波 ECG（忌 |sin| 尖谷）；低频 → 每瓣更多采样点
    let wave = (elapsed * STUB_OMEGA_UP).sin().mul_add(0.5, 0.5);
    let wave2 = (elapsed * STUB_OMEGA_DOWN + 0.8).cos().mul_add(0.5, 0.5);

    let up_rate = (12_000.0 + wave * 180_000.0) as u64;
    let down_rate = (40_000.0 + wave2 * 520_000.0) as u64;

    let dt = g.last_sample.elapsed().as_secs_f64().max(0.001);
    g.snapshot.traffic_up = g.last_up.saturating_add((up_rate as f64 * dt) as u64);
    g.snapshot.traffic_down = g.last_down.saturating_add((down_rate as f64 * dt) as u64);
    g.snapshot.up_rate = up_rate;
    g.snapshot.down_rate = down_rate;
    g.snapshot.rate_source = RateSource::Stub;
    g.snapshot.home_show_cards = g.config.home_show_cards;
    g.snapshot.debug_overlay = g.config.debug_overlay;
    g.snapshot.system_proxy = g.config.system_proxy;
    g.snapshot.tick = g.snapshot.tick.wrapping_add(1);
    push_rate_sample(g);
    g.last_up = g.snapshot.traffic_up;
    g.last_down = g.snapshot.traffic_down;
    g.last_sample = Instant::now();

    ensure_stub_lists(&mut g.snapshot);
    g.snapshot.connections_total = g.snapshot.connections.len();
    g.snapshot.connections_capped = false;
    // stub / fallback 路径：fetch err 不适用，清掉以免误报。
    g.snapshot.proxies_fetch_err = None;
    g.snapshot.rules_fetch_err = None;
    g.snapshot.mode_fetch_err = None;

    let t = g.snapshot.tick;
    for (i, row) in Arc::make_mut(&mut g.snapshot.proxies)
        .iter_mut()
        .enumerate()
    {
        if let Some(d) = row.delay_ms.as_mut() {
            let jitter = ((t as u32 + i as u32 * 3) % 11) as i32 - 5;
            *d = (*d as i32 + jitter).clamp(10, 800) as u32;
        }
    }
    for (i, row) in Arc::make_mut(&mut g.snapshot.connections)
        .iter_mut()
        .enumerate()
    {
        row.upload = row.upload.saturating_add(((t + i as u64) % 97) * 16);
        row.download = row.download.saturating_add(((t + i as u64) % 131) * 48);
    }
    // stub 日志：偶发追加一行（按因刷新）
    let mut logs_changed = false;
    if t % 3 == 0 {
        let id = format!("stub-log-live-{t}");
        Arc::make_mut(&mut g.snapshot.logs).push(LogRow {
            id,
            level: if t % 6 == 0 { "warning" } else { "info" }.into(),
            message: format!("stub tick #{t} heartbeat"),
        });
        logs_changed = true;
    }

    if g.snapshot.active_source != ActiveSource::FallbackStub {
        g.snapshot.active_source = ActiveSource::Stub;
        g.snapshot.stub = true;
    }

    TickOutcome {
        traffic_changed: true,
        proxy_values_changed: true,
        proxy_structure_changed: false,
        connections_values_changed: true,
        connections_structure_changed: false,
        logs_changed,
        rules_changed: false,
        mode_changed: false,
        providers_changed: false,
    }
}

/// `/traffic` 样本新鲜度上限；超过则改用 connections totals 差分。
pub const TRAFFIC_FRESH: Duration = Duration::from_millis(2500);

/// `/traffic` 新鲜样本优先；否则用 connections totals 差分。
fn apply_rates_from_traffic_or_delta(
    g: &mut HostInner,
    upload_total: u64,
    download_total: u64,
    now: Instant,
) {
    if let Some(feed) = g.traffic_feed.as_ref() {
        if let Some(sample) = feed.latest(TRAFFIC_FRESH) {
            g.snapshot.up_rate = sample.up_rate;
            g.snapshot.down_rate = sample.down_rate;
            g.snapshot.rate_source = RateSource::TrafficStream;
            if let (Some(ut), Some(dt)) = (sample.up_total, sample.down_total) {
                g.snapshot.traffic_up = ut;
                g.snapshot.traffic_down = dt;
            } else {
                g.snapshot.traffic_up = upload_total;
                g.snapshot.traffic_down = download_total;
            }
            g.mihomo_last_up = Some(upload_total);
            g.mihomo_last_down = Some(download_total);
            g.mihomo_last_at = Some(now);
            return;
        }
    }

    let (up_rate, down_rate) = match (g.mihomo_last_up, g.mihomo_last_down, g.mihomo_last_at) {
        (Some(lu), Some(ld), Some(at)) => {
            let dt = now.duration_since(at).as_secs_f64().max(0.001);
            let du = upload_total.saturating_sub(lu) as f64 / dt;
            let dd = download_total.saturating_sub(ld) as f64 / dt;
            (du as u64, dd as u64)
        }
        _ => (0, 0),
    };
    g.mihomo_last_up = Some(upload_total);
    g.mihomo_last_down = Some(download_total);
    g.mihomo_last_at = Some(now);
    g.snapshot.traffic_up = upload_total;
    g.snapshot.traffic_down = download_total;
    g.snapshot.up_rate = up_rate;
    g.snapshot.down_rate = down_rate;
    g.snapshot.rate_source = RateSource::TotalsDelta;
}

fn refresh_rules_if_due(g: &mut HostInner, client: &MihomoClient) -> bool {
    if g.rules_refresh_countdown == 0 {
        g.rules_refresh_countdown = rules_poll_period(g.ui_page);
        match client.fetch_rules() {
            Ok(payload) => {
                g.snapshot.rules_fetch_err = None;
                let new_rows = map_rules(&payload);
                if new_rows.is_empty() {
                    // live 空表保持空，勿用 stub 伪装成 Mihomo 规则。
                    let changed = !g.snapshot.rules.is_empty();
                    if changed {
                        g.snapshot.rules = Arc::new(Vec::new());
                    }
                    return changed;
                }
                let changed = g.snapshot.rules.as_ref() != &new_rows;
                g.snapshot.rules = Arc::new(new_rows);
                changed
            }
            Err(e) => {
                g.snapshot.rules_fetch_err = Some(short_err("rules", &e));
                // keep-last；不注入 stub。
                false
            }
        }
    } else {
        g.rules_refresh_countdown = g.rules_refresh_countdown.saturating_sub(1);
        false
    }
}

fn drain_logs_feed(g: &mut HostInner) -> bool {
    if let Some(feed) = g.logs_feed.as_ref() {
        feed.drain_into(Arc::make_mut(&mut g.snapshot.logs))
    } else {
        false
    }
}

fn refresh_mode_if_due(g: &mut HostInner, client: &MihomoClient) -> bool {
    if g.mode_refresh_countdown == 0 {
        g.mode_refresh_countdown = mode_poll_period(g.ui_page);
        match client.fetch_configs() {
            Ok(cfg) => {
                g.snapshot.mode_fetch_err = None;
                let mode = ProxyMode::parse(&cfg.mode).unwrap_or(ProxyMode::Rule);
                let tun = cfg.tun.enable;
                let changed = g.snapshot.proxy_mode != mode || g.snapshot.tun_enable != tun;
                g.snapshot.proxy_mode = mode;
                g.snapshot.tun_enable = tun;
                changed
            }
            Err(e) => {
                g.snapshot.mode_fetch_err = Some(short_err("mode", &e));
                false
            }
        }
    } else {
        g.mode_refresh_countdown = g.mode_refresh_countdown.saturating_sub(1);
        false
    }
}

fn refresh_proxies_if_due(g: &mut HostInner, client: &MihomoClient) -> (bool, bool, bool) {
    // 值变化默认 true（delay）；结构变化仅当名单变。
    let mut values = false;
    let mut structure = false;
    let mut providers_changed = false;
    if g.proxy_refresh_countdown == 0 {
        g.proxy_refresh_countdown = proxy_poll_period(g.ui_page);
        match client.fetch_proxies() {
            Ok(payload) => {
                g.snapshot.proxies_fetch_err = None;
                let new_rows = map_proxies(&payload);
                if new_rows.is_empty() {
                    // live 空表保持空，勿 stub 伪装。
                    if !g.snapshot.proxies.is_empty() {
                        g.snapshot.proxies = Arc::new(Vec::new());
                        structure = true;
                    }
                    values = true;
                } else {
                    let prev_names: Vec<_> =
                        g.snapshot.proxies.iter().map(|p| p.name.clone()).collect();
                    let new_names: Vec<_> = new_rows.iter().map(|p| p.name.clone()).collect();
                    structure = prev_names != new_names;
                    values = true;
                    g.snapshot.proxies = Arc::new(new_rows);
                }
            }
            Err(e) => {
                g.snapshot.proxies_fetch_err = Some(short_err("proxies", &e));
                // keep-last；不注入 stub。
            }
        }
        providers_changed = refresh_providers_now(g, client);
    } else {
        g.proxy_refresh_countdown = g.proxy_refresh_countdown.saturating_sub(1);
    }
    (values, structure, providers_changed)
}

fn short_err(tag: &str, e: &impl std::fmt::Display) -> String {
    let s = e.to_string();
    let trimmed = if s.len() > 96 {
        format!("{}…", &s[..93])
    } else {
        s
    };
    format!("{tag}: {trimmed}")
}

fn refresh_providers_now(g: &mut HostInner, client: &MihomoClient) -> bool {
    match client.fetch_proxy_providers() {
        Ok(payload) => {
            let new_rows = map_proxy_providers(&payload);
            let prev: Vec<_> = g
                .snapshot
                .providers
                .iter()
                .map(|p| {
                    (
                        p.name.clone(),
                        p.proxy_count,
                        p.vehicle_type.clone(),
                        p.traffic_label.clone(),
                    )
                })
                .collect();
            let next: Vec<_> = new_rows
                .iter()
                .map(|p| {
                    (
                        p.name.clone(),
                        p.proxy_count,
                        p.vehicle_type.clone(),
                        p.traffic_label.clone(),
                    )
                })
                .collect();
            let changed = prev != next;
            if new_rows.is_empty() {
                if !g.snapshot.providers.is_empty() {
                    g.snapshot.providers = Arc::new(Vec::new());
                    return true;
                }
                return changed;
            }
            g.snapshot.providers = Arc::new(new_rows);
            changed
        }
        Err(e) => {
            // providers 失败并入 proxies 状态串（无单独 banner）。
            let msg = short_err("providers", &e);
            match &mut g.snapshot.proxies_fetch_err {
                Some(existing) if !existing.contains("providers:") => {
                    existing.push_str(" · ");
                    existing.push_str(&msg);
                }
                None => g.snapshot.proxies_fetch_err = Some(msg),
                _ => {}
            }
            false
        }
    }
}

/// 页外且 traffic 新鲜时跳过 `/connections`；倒计时到点或 Connections 页必拉。
fn connections_poll_due(g: &HostInner) -> bool {
    if g.ui_page == UiPageHint::Connections || g.connections_refresh_countdown == 0 {
        return true;
    }
    // traffic 不新鲜时仍拉 connections 做 totals 差分速率。
    let traffic_fresh = g
        .traffic_feed
        .as_ref()
        .and_then(|f| f.latest(TRAFFIC_FRESH))
        .is_some();
    !traffic_fresh
}

fn apply_rates_from_traffic_only(g: &mut HostInner, now: Instant) -> bool {
    let prev_traffic = (
        g.snapshot.up_rate,
        g.snapshot.down_rate,
        g.snapshot.traffic_up,
        g.snapshot.traffic_down,
        g.snapshot.rate_source,
    );
    if let Some(feed) = g.traffic_feed.as_ref() {
        if let Some(sample) = feed.latest(TRAFFIC_FRESH) {
            g.snapshot.up_rate = sample.up_rate;
            g.snapshot.down_rate = sample.down_rate;
            g.snapshot.rate_source = RateSource::TrafficStream;
            if let (Some(ut), Some(dt)) = (sample.up_total, sample.down_total) {
                g.snapshot.traffic_up = ut;
                g.snapshot.traffic_down = dt;
            }
            g.mihomo_last_at = Some(now);
            return traffic_vitals_changed(
                prev_traffic,
                (
                    g.snapshot.up_rate,
                    g.snapshot.down_rate,
                    g.snapshot.traffic_up,
                    g.snapshot.traffic_down,
                    g.snapshot.rate_source,
                ),
            );
        }
    }
    false
}

/// 跳过 `/connections` 的轻量 tick：保留 traffic/logs 流 + 页外慢轮询 proxies/rules/mode。
fn tick_mihomo_without_connections(g: &mut HostInner, client: &MihomoClient) -> TickOutcome {
    g.connections_refresh_countdown = g.connections_refresh_countdown.saturating_sub(1);
    let now = Instant::now();
    let traffic_changed = apply_rates_from_traffic_only(g, now);
    g.fail_streak = 0;
    g.snapshot.active_source = ActiveSource::Mihomo;
    g.snapshot.stub = false;
    g.snapshot.home_show_cards = g.config.home_show_cards;
    g.snapshot.debug_overlay = g.config.debug_overlay;
    g.snapshot.system_proxy = g.config.system_proxy;
    g.snapshot.source_detail = format!(
        "mihomo {} · page={} · conns deferred · rate={}",
        client.base(),
        g.ui_page.as_str(),
        g.snapshot.rate_source.as_str()
    );
    g.snapshot.tick = g.snapshot.tick.wrapping_add(1);
    push_rate_sample(g);
    g.last_sample = now;

    let (proxy_values_changed, proxy_structure_changed, providers_changed) =
        refresh_proxies_if_due(g, client);
    let rules_changed = refresh_rules_if_due(g, client);
    let mode_changed = refresh_mode_if_due(g, client);
    let logs_changed = drain_logs_feed(g);

    TickOutcome {
        traffic_changed,
        proxy_values_changed,
        proxy_structure_changed,
        connections_values_changed: false,
        connections_structure_changed: false,
        logs_changed,
        rules_changed,
        mode_changed,
        providers_changed,
    }
}

fn tick_mihomo(g: &mut HostInner) -> TickOutcome {
    let client = match g.client.clone() {
        Some(c) => c,
        None => {
            g.snapshot.source_detail = "mihomo client missing".into();
            return tick_stub(g);
        }
    };

    // 确保 /traffic + /logs 订阅在跑（探活恢复 / 强制 mihomo 路径）。
    if g.traffic_feed.is_none() || g.logs_feed.is_none() {
        restart_live_feeds(g);
    }

    if !connections_poll_due(g) {
        return tick_mihomo_without_connections(g, &client);
    }

    g.connections_refresh_countdown = conn_poll_period(g.ui_page);

    match client.fetch_connections() {
        Ok(payload) => {
            g.fail_streak = 0;
            let (new_rows, raw_total, capped) = map_connections(&payload);
            let structure_changed =
                connections_structure_changed(g.snapshot.connections.as_ref(), &new_rows);
            let connections_values_changed = g.snapshot.connections.as_ref() != &new_rows
                || g.snapshot.connections_total != raw_total
                || g.snapshot.connections_capped != capped;

            let prev_traffic = (
                g.snapshot.up_rate,
                g.snapshot.down_rate,
                g.snapshot.traffic_up,
                g.snapshot.traffic_down,
                g.snapshot.rate_source,
            );
            let now = Instant::now();
            apply_rates_from_traffic_or_delta(g, payload.upload_total, payload.download_total, now);
            let traffic_changed = traffic_vitals_changed(
                prev_traffic,
                (
                    g.snapshot.up_rate,
                    g.snapshot.down_rate,
                    g.snapshot.traffic_up,
                    g.snapshot.traffic_down,
                    g.snapshot.rate_source,
                ),
            );

            if connections_values_changed {
                g.snapshot.connections = Arc::new(new_rows);
            }
            g.snapshot.connections_total = raw_total;
            g.snapshot.connections_capped = capped;
            g.snapshot.active_source = ActiveSource::Mihomo;
            g.snapshot.stub = false;
            g.snapshot.home_show_cards = g.config.home_show_cards;
            g.snapshot.debug_overlay = g.config.debug_overlay;
            g.snapshot.system_proxy = g.config.system_proxy;
            let cap_note = if capped {
                format!(" · capped {CONNECTIONS_CAP}/{raw_total}")
            } else {
                String::new()
            };
            g.snapshot.source_detail = format!(
                "mihomo {} · {} conns{cap_note} · page={} · rate={}",
                client.base(),
                g.snapshot.connections.len(),
                g.ui_page.as_str(),
                g.snapshot.rate_source.as_str()
            );
            g.snapshot.tick = g.snapshot.tick.wrapping_add(1);
            push_rate_sample(g);
            g.last_sample = now;

            let (proxy_values_changed, proxy_structure_changed, providers_changed) =
                refresh_proxies_if_due(g, &client);
            let rules_changed = refresh_rules_if_due(g, &client);
            let mode_changed = refresh_mode_if_due(g, &client);
            let logs_changed = drain_logs_feed(g);

            TickOutcome {
                traffic_changed,
                proxy_values_changed,
                proxy_structure_changed,
                connections_values_changed,
                connections_structure_changed: structure_changed,
                logs_changed,
                rules_changed,
                mode_changed,
                providers_changed,
            }
        }
        Err(e) => {
            g.fail_streak = g.fail_streak.saturating_add(1);
            match g.config.source {
                DataSourceKind::Auto => {
                    stop_live_feeds(g);
                    g.snapshot.active_source = ActiveSource::FallbackStub;
                    g.snapshot.stub = true;
                    g.snapshot.source_detail =
                        format!("fallback-stub · Mihomo 不可用 ({}): {e}", client.base());
                    tick_stub(g)
                }
                DataSourceKind::Mihomo => {
                    // connections 失败时仍尽量用 /traffic 速率 + /logs。
                    let now = Instant::now();
                    let logs_changed = drain_logs_feed(g);
                    if let Some(feed) = g.traffic_feed.as_ref() {
                        if let Some(sample) = feed.latest(Duration::from_millis(2500)) {
                            let prev_traffic = (
                                g.snapshot.up_rate,
                                g.snapshot.down_rate,
                                g.snapshot.traffic_up,
                                g.snapshot.traffic_down,
                                g.snapshot.rate_source,
                            );
                            g.snapshot.up_rate = sample.up_rate;
                            g.snapshot.down_rate = sample.down_rate;
                            g.snapshot.rate_source = RateSource::TrafficStream;
                            if let (Some(ut), Some(dt)) = (sample.up_total, sample.down_total) {
                                g.snapshot.traffic_up = ut;
                                g.snapshot.traffic_down = dt;
                            }
                            let traffic_changed = traffic_vitals_changed(
                                prev_traffic,
                                (
                                    g.snapshot.up_rate,
                                    g.snapshot.down_rate,
                                    g.snapshot.traffic_up,
                                    g.snapshot.traffic_down,
                                    g.snapshot.rate_source,
                                ),
                            );
                            g.snapshot.tick = g.snapshot.tick.wrapping_add(1);
                            push_rate_sample(g);
                            g.last_sample = now;
                            g.snapshot.source_detail = format!(
                                "mihomo ERROR connections · {}: {e} · rate=traffic",
                                client.base()
                            );
                            return TickOutcome {
                                traffic_changed,
                                proxy_values_changed: false,
                                proxy_structure_changed: false,
                                connections_values_changed: false,
                                connections_structure_changed: false,
                                logs_changed,
                                rules_changed: false,
                                mode_changed: false,
                                providers_changed: false,
                            };
                        }
                    }
                    g.snapshot.source_detail = format!("mihomo ERROR · {}: {e}", client.base());
                    g.snapshot.tick = g.snapshot.tick.wrapping_add(1);
                    TickOutcome {
                        traffic_changed: false,
                        proxy_values_changed: false,
                        proxy_structure_changed: false,
                        connections_values_changed: false,
                        connections_structure_changed: false,
                        logs_changed,
                        rules_changed: false,
                        mode_changed: false,
                        providers_changed: false,
                    }
                }
                DataSourceKind::Stub => tick_stub(g),
            }
        }
    }
}

/// 一次 tick 的失效提示（对齐 Argus `notify_snapshot` 按因失效）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TickOutcome {
    pub traffic_changed: bool,
    pub proxy_values_changed: bool,
    /// 行增删/排序键变化。
    pub proxy_structure_changed: bool,
    pub connections_values_changed: bool,
    pub connections_structure_changed: bool,
    pub logs_changed: bool,
    pub rules_changed: bool,
    /// 代理模式变化（toolbar 刷新）。
    pub mode_changed: bool,
    /// 代理集合（providers）列表变化。
    pub providers_changed: bool,
}

impl TickOutcome {
    /// 任一按因失效为真（供 UI 门控 `cx.notify`）。
    pub fn any_dirty(self) -> bool {
        self.traffic_changed
            || self.proxy_values_changed
            || self.proxy_structure_changed
            || self.connections_values_changed
            || self.connections_structure_changed
            || self.logs_changed
            || self.rules_changed
            || self.mode_changed
            || self.providers_changed
    }
}

/// stub / 真源概况带刷新间隔（同源，避免 UI 双时钟漂移）。
/// UI / Host 共用 tick 间隔（stub 与 live 相同，避免双常量漂移）。
pub const UI_TICK: Duration = Duration::from_millis(500);
/// 兼容别名。
pub const STUB_TICK: Duration = UI_TICK;
pub const LIVE_TICK: Duration = UI_TICK;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_is_stub() {
        assert!(UiSnapshot::placeholder().stub);
        assert!(!UiSnapshot::placeholder().proxies.is_empty());
        assert!(!UiSnapshot::placeholder().providers.is_empty());
        assert!(!UiSnapshot::placeholder().connections.is_empty());
    }

    #[test]
    fn stub_refresh_proxy_provider_updates_notice() {
        let host = Host::with_config(HostConfig::stub_only());
        let _ = host.tick();
        let msg = host.refresh_proxy_provider("sub-main").unwrap();
        assert!(msg.contains("stub"));
        assert!(host
            .snapshot()
            .providers
            .iter()
            .any(|p| p.name == "sub-main" && p.updated_at.as_deref() == Some("stub-now")));
        let err = host.refresh_proxy_provider("Proxy").unwrap_err();
        assert!(err.contains("Compatible"));
    }

    #[test]
    fn stub_tick_advances_traffic_without_restructuring() {
        let host = Host::with_config(HostConfig::stub_only());
        let before = host.snapshot();
        let n = before.proxies.len();
        let cn = before.connections.len();
        let names: Vec<_> = before.proxies.iter().map(|p| p.name.clone()).collect();
        let ids: Vec<_> = before.connections.iter().map(|c| c.id.clone()).collect();
        std::thread::sleep(Duration::from_millis(20));
        let out = host.tick();
        let after = host.snapshot();
        assert!(out.traffic_changed);
        assert!(!out.proxy_structure_changed);
        assert!(!out.connections_structure_changed);
        assert_eq!(after.proxies.len(), n);
        assert_eq!(after.connections.len(), cn);
        assert_eq!(
            after
                .proxies
                .iter()
                .map(|p| p.name.clone())
                .collect::<Vec<_>>(),
            names
        );
        assert_eq!(
            after
                .connections
                .iter()
                .map(|c| c.id.clone())
                .collect::<Vec<_>>(),
            ids
        );
        assert!(after.tick > before.tick);
        assert!(after.traffic_up >= before.traffic_up || after.up_rate > 0);
        assert_eq!(after.active_source, ActiveSource::Stub);
    }

    #[test]
    fn auto_fallback_when_mihomo_unreachable() {
        let mut cfg = HostConfig::stub_only();
        cfg.source = DataSourceKind::Auto;
        cfg.mihomo_url = "http://127.0.0.1:1".into(); // 必失败
        let host = Host::with_config(cfg);
        let snap = host.snapshot();
        assert!(snap.stub);
        assert_eq!(snap.active_source, ActiveSource::FallbackStub);
        assert!(snap.source_detail.contains("fallback-stub"));
        let out = host.tick();
        assert!(out.traffic_changed);
        assert!(!host.snapshot().connections.is_empty());
    }

    #[test]
    fn set_source_kind_to_stub() {
        let host = Host::with_config(HostConfig::stub_only());
        host.set_source_kind(DataSourceKind::Stub);
        assert_eq!(host.snapshot().active_source, ActiveSource::Stub);
        host.tick();
        assert!(host.snapshot().stub);
    }

    #[test]
    fn stub_tick_fills_logs_rules_and_rate_history() {
        let host = Host::with_config(HostConfig::stub_only());
        let before = host.snapshot().rate_history.sample_seq;
        let out = host.tick();
        let snap = host.snapshot();
        assert!(!snap.logs.is_empty());
        assert!(!snap.rules.is_empty());
        assert!(snap.rate_history.sample_seq > before);
        assert!(!snap.rate_history.is_empty());
        assert!(out.traffic_changed);
    }

    #[test]
    fn rate_history_caps() {
        let mut h = RateHistory::new();
        assert_eq!(h.capacity(), RATE_HISTORY_CAP);
        for i in 0..(RATE_HISTORY_CAP + 10) {
            h.push(i as u64, i as u64 * 2);
        }
        assert_eq!(h.len(), RATE_HISTORY_CAP);
        assert_eq!(h.capacity(), RATE_HISTORY_CAP);
        assert_eq!(h.sample_seq, (RATE_HISTORY_CAP + 10) as u64);
        // Overwrite semantics: oldest dropped; newest retained.
        assert_eq!(h.iter().next().map(|(u, _)| u), Some(10));
    }

    #[test]
    fn connections_map_respects_cap() {
        let mut payload = mihomo::ConnectionsPayload {
            download_total: 0,
            upload_total: 0,
            connections: Vec::new(),
        };
        for i in 0..(CONNECTIONS_CAP + 80) {
            payload.connections.push(mihomo::ConnectionPayload {
                id: format!("c{i}"),
                metadata: mihomo::ConnectionMeta {
                    host: format!("h{i}.example"),
                    destination_port: "443".into(),
                    ..Default::default()
                },
                upload: 0,
                download: 0,
                chains: vec!["Proxy".into()],
                rule: "MATCH".into(),
                rule_payload: String::new(),
            });
        }
        let (rows, raw_total, capped) = map_connections(&payload);
        assert_eq!(rows.len(), CONNECTIONS_CAP);
        assert_eq!(raw_total, CONNECTIONS_CAP + 80);
        assert!(capped);
        assert_eq!(rows[0].id, "c0");
        assert_eq!(
            rows[CONNECTIONS_CAP - 1].id,
            format!("c{}", CONNECTIONS_CAP - 1)
        );
    }

    #[test]
    fn stub_logs_respect_logs_cap() {
        let host = Host::with_config(HostConfig::stub_only());
        for _ in 0..(LOGS_CAP * 2) {
            host.tick();
        }
        assert!(host.snapshot().logs.len() <= LOGS_CAP);
    }

    #[test]
    fn proxy_mode_parse_and_api() {
        assert_eq!(ProxyMode::parse("GLOBAL"), Some(ProxyMode::Global));
        assert_eq!(ProxyMode::parse("rule"), Some(ProxyMode::Rule));
        assert_eq!(ProxyMode::Direct.as_api(), "direct");
    }

    #[test]
    fn stub_set_mode_and_select_proxy() {
        let host = Host::with_config(HostConfig::stub_only());
        host.set_proxy_mode(ProxyMode::Global).unwrap();
        assert_eq!(host.snapshot().proxy_mode, ProxyMode::Global);
        assert!(host.snapshot().last_action.as_ref().unwrap().ok);
        let group = host.snapshot().proxies[1].group.clone();
        let name = host.snapshot().proxies[1].name.clone();
        host.select_proxy(&group, &name).unwrap();
        let snap = host.snapshot();
        assert!(snap
            .proxies
            .iter()
            .filter(|p| p.group == group)
            .any(|p| p.name == name && p.selected));
        assert!(snap.last_action.as_ref().unwrap().ok);
    }

    #[test]
    fn stub_set_tun_enable_simulates() {
        let host = Host::with_config(HostConfig::stub_only());
        assert!(!host.tun_enabled());
        let msg = host.set_tun_enable(true).unwrap();
        assert!(msg.contains("演示"));
        assert!(host.tun_enabled());
        assert!(host.snapshot().last_action.as_ref().unwrap().ok);
        let msg = host.set_tun_enable(false).unwrap();
        assert!(msg.contains("关闭"));
        assert!(!host.tun_enabled());
    }

    #[test]
    fn tun_prereq_probe_readable() {
        let host = Host::with_config(HostConfig::stub_only());
        let p = host.tun_prereq();
        assert!(!p.summary.is_empty());
        // stub 开启不依赖前置条件
        host.set_tun_enable(true).unwrap();
        assert!(host.tun_enabled());
    }

    #[test]
    fn stub_test_proxies_delay_fills_rows() {
        let host = Host::with_config(HostConfig::stub_only());
        let msg = host.test_proxies_delay().unwrap();
        assert!(msg.contains("stub"));
        assert!(host.snapshot().proxies.iter().all(|p| p.delay_ms.is_some()));
    }

    /// 未在跑时取消为 no-op；进度无 cancel_requested。
    #[test]
    fn cancel_delay_when_idle_is_noop() {
        let host = Host::with_config(HostConfig::stub_only());
        assert!(!host.delay_test_running());
        host.cancel_proxies_delay_test();
        let p = host.delay_test_progress();
        assert!(!p.running);
        assert!(!p.cancel_requested);
    }

    /// 取消语义：cancelled 文案 + notice 不当错误。
    #[test]
    fn apply_delay_results_cancelled_notice() {
        let host = Host::with_config(HostConfig::stub_only());
        let mut map = HashMap::new();
        if let Some(name) = host.snapshot().proxies.first().map(|r| r.name.clone()) {
            map.insert(name, 42u32);
        }
        apply_delay_results(
            &host,
            DelayTestResult {
                delay_map: map,
                group_ok: 0,
                group_fail: 0,
                leaf_ok: 1,
                leaf_fail: 0,
                cancelled: true,
                leaf_capped: false,
                leaf_total: 1,
                leaf_tested: 1,
            },
        );
        let p = host.delay_test_progress();
        assert!(!p.running);
        assert!(p.cancel_requested);
        assert!(p.message.contains("测速已取消"));
        let snap = host.snapshot();
        let notice = snap.last_action.expect("notice");
        assert!(notice.ok);
        assert!(notice.message.contains("测速已取消"));
    }

    /// 回归：ProxyMode 全表 roundtrip（parse ∘ as_api / as_str）。
    #[test]
    fn proxy_mode_roundtrip_table() {
        for m in ProxyMode::ALL {
            assert_eq!(ProxyMode::parse(m.as_api()), Some(m));
            assert_eq!(ProxyMode::parse(m.as_str()), Some(m));
            assert_eq!(ProxyMode::parse(&m.as_api().to_ascii_uppercase()), Some(m));
        }
        assert_eq!(ProxyMode::parse(""), None);
        assert_eq!(ProxyMode::parse("bogus"), None);
    }

    /// 不变量：RateHistory 容量恒 ≤ CAP；seq 单调（wrapping 前）。
    #[test]
    fn rate_history_cap_and_seq_monotonic() {
        let mut h = RateHistory::new();
        let mut prev = 0u64;
        for i in 0..200u64 {
            h.push(i, i * 3);
            assert!(h.len() <= RATE_HISTORY_CAP);
            assert!(h.sample_seq > prev || prev == u64::MAX);
            prev = h.sample_seq;
        }
        assert_eq!(h.len(), RATE_HISTORY_CAP);
        assert_eq!(h.max_rate(), 199 * 3);
    }

    /// FIFO：溢出后保留最新 CAP 个样本。
    #[test]
    fn rate_history_fifo_keeps_newest() {
        let mut h = RateHistory::new();
        let n = RATE_HISTORY_CAP + 7;
        for i in 0..n {
            h.push(i as u64, 0);
        }
        let samples: Vec<_> = h.iter().collect();
        assert_eq!(samples.len(), RATE_HISTORY_CAP);
        assert_eq!(samples[0].0, 7);
        assert_eq!(samples[RATE_HISTORY_CAP - 1].0, (n - 1) as u64);
    }

    #[test]
    fn placeholder_debug_overlay_off() {
        assert!(!UiSnapshot::placeholder().debug_overlay);
    }

    /// 叶节点测速：take(LEAF_CAP) 后长度 ≤ 48；chunks 步长 = PARALLEL。
    #[test]
    fn delay_leaf_cap_chunking_property() {
        let names: Vec<String> = (0..100).map(|i| format!("n{i}")).collect();
        let capped: Vec<_> = names.iter().take(DELAY_TEST_LEAF_CAP).collect();
        assert_eq!(capped.len(), DELAY_TEST_LEAF_CAP);
        let mut chunks = 0usize;
        for chunk in capped.chunks(DELAY_TEST_PARALLEL) {
            assert!(chunk.len() <= DELAY_TEST_PARALLEL);
            assert!(!chunk.is_empty());
            chunks += 1;
        }
        assert_eq!(chunks, DELAY_TEST_LEAF_CAP.div_ceil(DELAY_TEST_PARALLEL));
    }

    /// 文档化：Auto 探活门控 = FallbackStub ∧ fail_streak≥3 ∧ tick%8==0。
    #[test]
    fn fail_streak_reprobe_gate_predicate() {
        fn should_reprobe(fallback: bool, fail_streak: u32, tick: u64) -> bool {
            fallback && fail_streak >= 3 && tick % 8 == 0
        }
        assert!(!should_reprobe(true, 2, 8));
        assert!(!should_reprobe(true, 3, 7));
        assert!(!should_reprobe(false, 9, 8));
        assert!(should_reprobe(true, 3, 8));
        assert!(should_reprobe(true, 9, 16));
    }

    /// totals 回退时用 saturating_sub，计数器重置不会 underflow。
    #[test]
    fn totals_delta_saturating_on_reset() {
        let prev = 1_000u64;
        let reset = 10u64;
        assert_eq!(reset.saturating_sub(prev), 0);
        assert_eq!(prev.saturating_sub(prev), 0);
        assert_eq!(2_000u64.saturating_sub(prev), 1_000);
    }

    #[test]
    fn rate_source_labels() {
        assert_eq!(RateSource::TrafficStream.as_str(), "traffic");
        assert_eq!(RateSource::TotalsDelta.as_str(), "totals-delta");
        assert_eq!(RateSource::Stub.as_str(), "stub");
    }

    /// 不变量：测速并行/叶上限为正且并行 ≤ 叶上限。
    #[test]
    fn delay_test_limits_sane() {
        const {
            assert!(DELAY_TEST_PARALLEL > 0);
            assert!(DELAY_TEST_LEAF_CAP > 0);
            assert!(DELAY_TEST_PARALLEL <= DELAY_TEST_LEAF_CAP);
        }
    }

    /// 回归：tick 间隔 stub/live 同源（避免 UI 双时钟漂移）。
    #[test]
    fn stub_and_live_tick_equal() {
        assert_eq!(UI_TICK, Duration::from_millis(500));
        assert_eq!(STUB_TICK, UI_TICK);
        assert_eq!(LIVE_TICK, UI_TICK);
        assert_eq!(TRAFFIC_FRESH, Duration::from_millis(2500));
    }

    #[test]
    fn page_poll_periods_focus_vs_background() {
        assert_eq!(
            conn_poll_period(UiPageHint::Connections),
            CONN_POLL_FOCUS_TICKS
        );
        assert_eq!(conn_poll_period(UiPageHint::Home), CONN_POLL_BG_TICKS);
        assert_eq!(
            proxy_poll_period(UiPageHint::Proxies),
            PROXY_POLL_FOCUS_TICKS
        );
        assert_eq!(proxy_poll_period(UiPageHint::Rules), PROXY_POLL_BG_TICKS);
        assert_eq!(rules_poll_period(UiPageHint::Rules), RULES_POLL_FOCUS_TICKS);
        assert_eq!(rules_poll_period(UiPageHint::Home), RULES_POLL_BG_TICKS);
        assert_eq!(mode_poll_period(UiPageHint::Home), MODE_POLL_FOCUS_TICKS);
        assert_eq!(
            mode_poll_period(UiPageHint::Settings),
            MODE_POLL_FOCUS_TICKS
        );
        assert_eq!(mode_poll_period(UiPageHint::Proxies), MODE_POLL_BG_TICKS);
        const {
            assert!(CONN_POLL_BG_TICKS > CONN_POLL_FOCUS_TICKS);
            assert!(PROXY_POLL_BG_TICKS > PROXY_POLL_FOCUS_TICKS);
            assert!(RULES_POLL_BG_TICKS > RULES_POLL_FOCUS_TICKS);
        }
    }

    #[test]
    fn set_ui_page_forces_focused_countdown() {
        let host = Host::with_config(HostConfig::stub_only());
        {
            let mut g = host.inner.lock().unwrap();
            g.connections_refresh_countdown = 9;
            g.proxy_refresh_countdown = 9;
            g.rules_refresh_countdown = 9;
            g.mode_refresh_countdown = 9;
            g.ui_page = UiPageHint::Home;
        }
        host.set_ui_page(UiPageHint::Connections);
        assert_eq!(host.ui_page(), UiPageHint::Connections);
        assert_eq!(host.inner.lock().unwrap().connections_refresh_countdown, 0);
        host.set_ui_page(UiPageHint::Proxies);
        assert_eq!(host.inner.lock().unwrap().proxy_refresh_countdown, 0);
        host.set_ui_page(UiPageHint::Rules);
        assert_eq!(host.inner.lock().unwrap().rules_refresh_countdown, 0);
        host.set_ui_page(UiPageHint::Settings);
        assert_eq!(host.inner.lock().unwrap().mode_refresh_countdown, 0);
    }

    #[test]
    fn ui_page_hint_parse_roundtrip() {
        for page in [
            UiPageHint::Home,
            UiPageHint::Proxies,
            UiPageHint::Profiles,
            UiPageHint::Connections,
            UiPageHint::Rules,
            UiPageHint::Logs,
            UiPageHint::Settings,
        ] {
            assert_eq!(UiPageHint::parse(page.as_str()), Some(page));
        }
        assert_eq!(UiPageHint::parse("Nope"), None);
    }

    /// SPEC §5.4: `/traffic` 突发只反映在最新 rate；每个 Host tick 仅一次 history push。
    #[test]
    fn traffic_burst_bins_to_single_history_push_per_tick() {
        let host = Host::with_config(HostConfig::stub_only());
        let before = host.snapshot().rate_history.sample_seq;
        // Simulate a burst of rate updates between ticks (stream jitter).
        {
            let mut g = host.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.snapshot.up_rate = 11;
            g.snapshot.down_rate = 22;
            g.snapshot.up_rate = 33;
            g.snapshot.down_rate = 44;
            g.snapshot.up_rate = 55;
            g.snapshot.down_rate = 66;
            // No push yet — seq unchanged.
            assert_eq!(g.snapshot.rate_history.sample_seq, before);
            push_rate_sample(&mut g);
        }
        let mid = host.snapshot().rate_history.sample_seq;
        assert_eq!(mid, before.wrapping_add(1));
        let (up, down) = host.snapshot().rate_history.iter().last().expect("sample");
        assert_eq!((up, down), (55, 66));
        // Second tick → one more push only.
        host.tick();
        assert_eq!(host.snapshot().rate_history.sample_seq, mid.wrapping_add(1));
        assert_eq!(STUB_OMEGA_UP, 0.55);
        assert_eq!(STUB_OMEGA_DOWN, 0.37);
    }

    #[test]
    fn rate_source_as_str_labels() {
        assert_eq!(RateSource::TrafficStream.as_str(), "traffic");
        assert_eq!(RateSource::TotalsDelta.as_str(), "totals-delta");
        assert_eq!(RateSource::Stub.as_str(), "stub");
    }

    /// 回归：map_connections 空 host/port/source 不 panic，填 "—"。
    #[test]
    fn map_connections_empty_fields_safe() {
        let raw = r#"{
            "downloadTotal": 0,
            "uploadTotal": 0,
            "connections": [{
                "id": "c1",
                "metadata": {
                    "network": "",
                    "type": "HTTPS",
                    "host": "",
                    "destinationIP": "",
                    "destinationPort": "",
                    "sourceIP": "",
                    "sourcePort": "",
                    "process": ""
                },
                "upload": 0,
                "download": 0,
                "chains": [],
                "rule": "",
                "rulePayload": ""
            }]
        }"#;
        let p: ConnectionsPayload = serde_json::from_str(raw).unwrap();
        let (rows, raw_total, capped) = map_connections(&p);
        assert_eq!(rows.len(), 1);
        assert_eq!(raw_total, 1);
        assert!(!capped);
        assert_eq!(rows[0].host, "—");
        assert_eq!(rows[0].source, "—");
        assert_eq!(rows[0].chain, "—");
        assert_eq!(rows[0].rule, "—");
        assert_eq!(rows[0].process, "—");
        assert_eq!(rows[0].network, "HTTPS");
    }

    /// Soft arch：stub TUN 开启不要求提升（UAC / wintun 仅真核心路径）。
    #[test]
    fn soft_stub_tun_enable_without_elevation() {
        let host = Host::with_config(HostConfig::stub_only());
        let prereq = host.tun_prereq();
        // 即便前置未就绪，stub 仍可翻开关
        let _ = prereq.ready;
        host.set_tun_enable(true).unwrap();
        assert!(host.tun_enabled());
        assert!(host.snapshot().last_action.as_ref().unwrap().ok);
    }

    /// Soft arch：单份 `UiSnapshot` — tick 推进 traffic/tick 同源字段。
    #[test]
    fn soft_single_uisnapshot_tick_advances_vitals_fields() {
        let host = Host::with_config(HostConfig::stub_only());
        let before = host.snapshot();
        let t0 = before.tick;
        let _ = host.tick();
        let after = host.snapshot();
        assert_eq!(after.tick, t0.wrapping_add(1));
        // 侧栏 vitals 与 Home 概况带读同一结构体字段（非第二路订阅）
        assert!(after.up_rate > 0 || after.down_rate > 0 || after.tick > 0);
        assert_eq!(after.active_source, before.active_source);
    }

    #[test]
    fn set_notice_ok_and_err() {
        let host = Host::with_config(HostConfig::stub_only());
        {
            let mut g = host.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.set_notice(true, "hello");
            assert_eq!(
                g.snapshot.last_action.as_ref().unwrap(),
                &ActionNotice::ok("hello")
            );
            g.set_notice(false, "boom");
            assert_eq!(
                g.snapshot.last_action.as_ref().unwrap(),
                &ActionNotice::err("boom")
            );
        }
    }

    #[test]
    fn snapshot_clone_shares_heavy_arcs() {
        let s = UiSnapshot::placeholder();
        let c = s.clone();
        assert!(Arc::ptr_eq(&s.connections, &c.connections));
        assert!(Arc::ptr_eq(&s.proxies, &c.proxies));
        assert!(Arc::ptr_eq(&s.providers, &c.providers));
        assert!(Arc::ptr_eq(&s.rules, &c.rules));
        assert!(Arc::ptr_eq(&s.logs, &c.logs));
    }

    #[test]
    fn connections_structure_and_values_diff() {
        let a = stub_connections(2);
        let mut b = a.clone();
        assert!(!connections_structure_changed(&a, &b));
        assert_eq!(a, b);
        b[0].upload = b[0].upload.saturating_add(1);
        assert!(!connections_structure_changed(&a, &b));
        assert_ne!(a, b);
        b[0].id = "other-id".into();
        assert!(connections_structure_changed(&a, &b));
    }

    #[test]
    fn push_rate_sample_skips_duplicate_idle_zero() {
        let host = Host::with_config(HostConfig::stub_only());
        {
            let mut g = host.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.snapshot.up_rate = 0;
            g.snapshot.down_rate = 0;
            g.snapshot.rate_history = RateHistory::new();
            push_rate_sample(&mut g);
            let seq1 = g.snapshot.rate_history.sample_seq;
            assert_eq!(seq1, 1);
            push_rate_sample(&mut g);
            assert_eq!(g.snapshot.rate_history.sample_seq, seq1);
            g.snapshot.up_rate = 128;
            push_rate_sample(&mut g);
            assert_eq!(g.snapshot.rate_history.sample_seq, seq1.wrapping_add(1));
        }
    }

    #[test]
    fn tick_outcome_any_dirty_false_when_quiet() {
        let quiet = TickOutcome {
            traffic_changed: false,
            proxy_values_changed: false,
            proxy_structure_changed: false,
            connections_values_changed: false,
            connections_structure_changed: false,
            logs_changed: false,
            rules_changed: false,
            mode_changed: false,
            providers_changed: false,
        };
        assert!(!quiet.any_dirty());
        let noisy = TickOutcome {
            traffic_changed: true,
            ..quiet
        };
        assert!(noisy.any_dirty());
    }
}
