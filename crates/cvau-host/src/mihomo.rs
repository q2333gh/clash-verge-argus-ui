//! Mihomo external-controller HTTP：connections / proxies / delay / rules / configs / TUN。
//! `/traffic`·`/logs` 流见 [`crate::traffic`] / [`crate::logs`]。

use std::collections::HashMap;

use serde::Deserialize;

use crate::{ProxyMode, ProxyProviderRow, ProxyRow, RuleRow};

/// Mihomo 连接列表响应（字段子集）。
#[derive(Debug, Clone, Deserialize)]
pub struct ConnectionsPayload {
    #[serde(default, rename = "downloadTotal")]
    pub download_total: u64,
    #[serde(default, rename = "uploadTotal")]
    pub upload_total: u64,
    #[serde(default)]
    pub connections: Vec<ConnectionPayload>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ConnectionPayload {
    pub id: String,
    #[serde(default)]
    pub metadata: ConnectionMeta,
    #[serde(default)]
    pub upload: u64,
    #[serde(default)]
    pub download: u64,
    #[serde(default)]
    pub chains: Vec<String>,
    #[serde(default)]
    pub rule: String,
    #[serde(default, rename = "rulePayload")]
    pub rule_payload: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ConnectionMeta {
    #[serde(default)]
    pub network: String,
    #[serde(default, rename = "type")]
    pub typ: String,
    #[serde(default)]
    pub host: String,
    #[serde(default, rename = "sourceIP")]
    pub source_ip: String,
    #[serde(default, rename = "destinationIP")]
    pub destination_ip: String,
    #[serde(default, rename = "sourcePort")]
    pub source_port: String,
    #[serde(default, rename = "destinationPort")]
    pub destination_port: String,
    #[serde(default)]
    pub process: String,
}

/// 同步 HTTP 客户端。
#[derive(Debug, Clone)]
pub struct MihomoClient {
    base: String,
    secret: Option<String>,
    timeout: std::time::Duration,
}

impl MihomoClient {
    pub fn new(base: impl Into<String>, secret: Option<String>) -> Self {
        let mut base = base.into().trim_end_matches('/').to_string();
        if base.is_empty() {
            base = "http://127.0.0.1:9090".into();
        }
        Self {
            base,
            secret,
            timeout: std::time::Duration::from_millis(800),
        }
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    fn agent(&self) -> ureq::Agent {
        ureq::AgentBuilder::new().timeout(self.timeout).build()
    }

    fn apply_auth(&self, req: ureq::Request) -> ureq::Request {
        match &self.secret {
            Some(s) if !s.is_empty() => req.set("Authorization", &format!("Bearer {s}")),
            _ => req,
        }
    }

    /// `GET /version` 探活。
    pub fn probe(&self) -> Result<String, String> {
        let url = format!("{}/version", self.base);
        let req = self.apply_auth(self.agent().get(&url));
        let body = req
            .call()
            .map_err(|e| format!("probe {url}: {e}"))?
            .into_string()
            .map_err(|e| format!("probe read: {e}"))?;
        Ok(body)
    }

    /// `GET /connections`。
    pub fn fetch_connections(&self) -> Result<ConnectionsPayload, String> {
        let url = format!("{}/connections", self.base);
        let req = self.apply_auth(self.agent().get(&url));
        let body = req
            .call()
            .map_err(|e| format!("GET {url}: {e}"))?
            .into_string()
            .map_err(|e| format!("connections read: {e}"))?;
        serde_json::from_str(&body).map_err(|e| format!("connections json: {e}"))
    }

    /// `GET /proxies`。
    pub fn fetch_proxies(&self) -> Result<ProxiesPayload, String> {
        let url = format!("{}/proxies", self.base);
        let req = self.apply_auth(self.agent().get(&url));
        let body = req
            .call()
            .map_err(|e| format!("GET {url}: {e}"))?
            .into_string()
            .map_err(|e| format!("proxies read: {e}"))?;
        serde_json::from_str(&body).map_err(|e| format!("proxies json: {e}"))
    }

    /// `GET /providers/proxies` — 代理集合列表。
    pub fn fetch_proxy_providers(&self) -> Result<ProxyProvidersPayload, String> {
        let url = format!("{}/providers/proxies", self.base);
        let req = self.apply_auth(self.agent().get(&url));
        let body = req
            .call()
            .map_err(|e| format!("GET {url}: {e}"))?
            .into_string()
            .map_err(|e| format!("providers read: {e}"))?;
        serde_json::from_str(&body).map_err(|e| format!("providers json: {e}"))
    }

    /// `PUT /providers/proxies/{name}` — 立即刷新集合（HTTP/File；Compatible 无意义）。
    pub fn update_proxy_provider(&self, name: &str) -> Result<(), String> {
        let agent = ureq::AgentBuilder::new()
            .timeout(std::time::Duration::from_secs(30))
            .build();
        let url = format!("{}/providers/proxies/{}", self.base, path_encode(name));
        let req = self.apply_auth(agent.put(&url));
        match req.call() {
            Ok(resp) => {
                let status = resp.status();
                let detail = resp.into_string().unwrap_or_default();
                if (200..300).contains(&status) {
                    Ok(())
                } else {
                    Err(format!(
                        "PUT provider {name}: HTTP {status}{}",
                        if detail.is_empty() {
                            String::new()
                        } else {
                            format!(" · {detail}")
                        }
                    ))
                }
            }
            Err(ureq::Error::Status(code, resp)) => {
                let detail = resp.into_string().unwrap_or_default();
                Err(format!(
                    "PUT provider {name}: HTTP {code}{}",
                    if detail.is_empty() {
                        String::new()
                    } else {
                        format!(" · {detail}")
                    }
                ))
            }
            Err(e) => Err(format!("PUT provider {name}: {e}")),
        }
    }

    /// `GET /rules`（只读列表；编辑走外置 D3b）。
    pub fn fetch_rules(&self) -> Result<RulesPayload, String> {
        let url = format!("{}/rules", self.base);
        let req = self.apply_auth(self.agent().get(&url));
        let body = req
            .call()
            .map_err(|e| format!("GET {url}: {e}"))?
            .into_string()
            .map_err(|e| format!("rules read: {e}"))?;
        serde_json::from_str(&body).map_err(|e| format!("rules json: {e}"))
    }

    /// `GET /configs`（仅取 `mode`）。
    pub fn fetch_mode(&self) -> Result<ProxyMode, String> {
        let cfg = self.fetch_configs()?;
        Ok(ProxyMode::parse(&cfg.mode).unwrap_or(ProxyMode::Rule))
    }

    /// `GET /configs` 原始子集。
    pub fn fetch_configs(&self) -> Result<ConfigsPayload, String> {
        let url = format!("{}/configs", self.base);
        let req = self.apply_auth(self.agent().get(&url));
        let body = req
            .call()
            .map_err(|e| format!("GET {url}: {e}"))?
            .into_string()
            .map_err(|e| format!("configs read: {e}"))?;
        serde_json::from_str(&body).map_err(|e| format!("configs json: {e}"))
    }

    /// 系统代理用监听口：优先 `mixed-port`，否则 `port`（HTTP）。
    pub fn fetch_http_proxy_port(&self) -> Result<u16, String> {
        let cfg = self.fetch_configs()?;
        if cfg.mixed_port > 0 {
            Ok(cfg.mixed_port)
        } else if cfg.port > 0 {
            Ok(cfg.port)
        } else {
            Err("configs: mixed-port/port 均为 0".into())
        }
    }

    /// `PATCH /configs` 设置代理模式。
    pub fn patch_mode(&self, mode: ProxyMode) -> Result<(), String> {
        let url = format!("{}/configs", self.base);
        let body = format!(r#"{{"mode":"{}"}}"#, mode.as_api());
        self.patch_configs_body(&url, &body)
    }

    /// `GET /configs` → `tun.enable`（缺省 false）。
    pub fn fetch_tun_enable(&self) -> Result<bool, String> {
        let cfg = self.fetch_configs()?;
        Ok(cfg.tun.enable)
    }

    /// `PATCH /configs` 设置 `{"tun":{"enable":bool}}`。
    pub fn patch_tun_enable(&self, enable: bool) -> Result<(), String> {
        let url = format!("{}/configs", self.base);
        let body = format!(
            r#"{{"tun":{{"enable":{}}}}}"#,
            if enable { "true" } else { "false" }
        );
        self.patch_configs_body(&url, &body)
    }

    /// `PUT /configs?force=` 用配置正文热加载（避开 SAFE_PATHS 对外部 path 的限制）。
    pub fn put_configs_payload(&self, payload: &str, force: bool) -> Result<(), String> {
        let url = if force {
            format!("{}/configs?force=true", self.base)
        } else {
            format!("{}/configs", self.base)
        };
        let body = serde_json::json!({ "path": "", "payload": payload }).to_string();
        self.put_configs_body(&url, &body)
    }

    /// `PUT /configs?force=` 按绝对路径重载（需落在 Mihomo SAFE_PATHS 内）。
    pub fn put_configs_path(&self, path: &str, force: bool) -> Result<(), String> {
        let url = if force {
            format!("{}/configs?force=true", self.base)
        } else {
            format!("{}/configs", self.base)
        };
        let body = serde_json::json!({ "path": path, "payload": "" }).to_string();
        self.put_configs_body(&url, &body)
    }

    fn put_configs_body(&self, url: &str, body: &str) -> Result<(), String> {
        let req = self
            .apply_auth(self.agent().put(url))
            .set("Content-Type", "application/json");
        match req.send_string(body) {
            Ok(resp) => {
                let status = resp.status();
                let detail = resp.into_string().unwrap_or_default();
                if (200..300).contains(&status) {
                    Ok(())
                } else {
                    Err(format!(
                        "PUT {url}: HTTP {status}{}",
                        if detail.is_empty() {
                            String::new()
                        } else {
                            format!(" · {detail}")
                        }
                    ))
                }
            }
            Err(ureq::Error::Status(code, resp)) => {
                let detail = resp.into_string().unwrap_or_default();
                Err(format!(
                    "PUT {url}: HTTP {code}{}",
                    if detail.is_empty() {
                        String::new()
                    } else {
                        format!(" · {detail}")
                    }
                ))
            }
            Err(e) => Err(format!("PUT {url}: {e}")),
        }
    }

    fn patch_configs_body(&self, url: &str, body: &str) -> Result<(), String> {
        let req = self
            .apply_auth(self.agent().patch(url))
            .set("Content-Type", "application/json");
        match req.send_string(body) {
            Ok(resp) => {
                let status = resp.status();
                let detail = resp.into_string().unwrap_or_default();
                if (200..300).contains(&status) {
                    Ok(())
                } else {
                    Err(format!(
                        "PATCH {url}: HTTP {status}{}",
                        if detail.is_empty() {
                            String::new()
                        } else {
                            format!(" · {detail}")
                        }
                    ))
                }
            }
            Err(ureq::Error::Status(code, resp)) => {
                let detail = resp.into_string().unwrap_or_default();
                Err(format!(
                    "PATCH {url}: HTTP {code}{}",
                    if detail.is_empty() {
                        String::new()
                    } else {
                        format!(" · {detail}")
                    }
                ))
            }
            Err(e) => Err(format!("PATCH {url}: {e}")),
        }
    }

    /// `PUT /proxies/{group}` 选节点（body: `{"name":"..."}`）。
    pub fn select_proxy(&self, group: &str, name: &str) -> Result<(), String> {
        let url = format!("{}/proxies/{}", self.base, path_encode(group));
        let body = serde_json::json!({ "name": name }).to_string();
        let req = self
            .apply_auth(self.agent().put(&url))
            .set("Content-Type", "application/json");
        match req.send_string(&body) {
            Ok(resp) => {
                let status = resp.status();
                let _ = resp.into_string();
                if (200..300).contains(&status) {
                    Ok(())
                } else {
                    Err(format!("PUT {url}: HTTP {status}"))
                }
            }
            Err(ureq::Error::Status(code, resp)) => {
                let detail = resp.into_string().unwrap_or_default();
                Err(format!(
                    "PUT {url}: HTTP {code}{}",
                    if detail.is_empty() {
                        String::new()
                    } else {
                        format!(" · {detail}")
                    }
                ))
            }
            Err(e) => Err(format!("PUT {url}: {e}")),
        }
    }

    /// 默认测速 URL（与 Clash / Verge 常见默认一致）。
    pub const DEFAULT_DELAY_URL: &'static str = "http://www.gstatic.com/generate_204";

    /// `GET /proxies/{name}/delay?url=&timeout=` — 单节点测速（ms）。
    ///
    /// `timeout_ms` 传给 Mihomo；HTTP 客户端超时另加缓冲。
    pub fn test_proxy_delay(
        &self,
        name: &str,
        test_url: &str,
        timeout_ms: u32,
    ) -> Result<u32, String> {
        let timeout_ms = timeout_ms.clamp(500, 15_000);
        let agent = ureq::AgentBuilder::new()
            .timeout(std::time::Duration::from_millis(timeout_ms as u64 + 2_000))
            .build();
        let url = format!(
            "{}/proxies/{}/delay?url={}&timeout={}",
            self.base,
            path_encode(name),
            path_encode(test_url),
            timeout_ms
        );
        let req = self.apply_auth(agent.get(&url));
        let body = match req.call() {
            Ok(resp) => resp.into_string().map_err(|e| format!("delay read: {e}"))?,
            Err(ureq::Error::Status(code, resp)) => {
                let detail = resp.into_string().unwrap_or_default();
                return Err(format!(
                    "GET delay {name}: HTTP {code}{}",
                    if detail.is_empty() {
                        String::new()
                    } else {
                        format!(" · {detail}")
                    }
                ));
            }
            Err(e) => return Err(format!("GET delay {name}: {e}")),
        };
        let parsed: DelayPayload =
            serde_json::from_str(&body).map_err(|e| format!("delay json: {e}"))?;
        if parsed.delay == 0 {
            Err(format!("delay {name}: timeout/unreachable"))
        } else {
            Ok(parsed.delay)
        }
    }

    /// `GET /group/{name}/delay?url=&timeout=` — 策略组批量测速。
    ///
    /// 返回 `name → delay_ms`；delay=0 视为失败（不入 map）。
    pub fn test_group_delay(
        &self,
        group: &str,
        test_url: &str,
        timeout_ms: u32,
    ) -> Result<HashMap<String, u32>, String> {
        let timeout_ms = timeout_ms.clamp(500, 15_000);
        let agent = ureq::AgentBuilder::new()
            .timeout(std::time::Duration::from_millis(timeout_ms as u64 + 3_000))
            .build();
        let url = format!(
            "{}/group/{}/delay?url={}&timeout={}",
            self.base,
            path_encode(group),
            path_encode(test_url),
            timeout_ms
        );
        let req = self.apply_auth(agent.get(&url));
        let body = match req.call() {
            Ok(resp) => resp
                .into_string()
                .map_err(|e| format!("group delay read: {e}"))?,
            Err(ureq::Error::Status(code, resp)) => {
                let detail = resp.into_string().unwrap_or_default();
                return Err(format!(
                    "GET group delay {group}: HTTP {code}{}",
                    if detail.is_empty() {
                        String::new()
                    } else {
                        format!(" · {detail}")
                    }
                ));
            }
            Err(e) => return Err(format!("GET group delay {group}: {e}")),
        };
        let map: HashMap<String, u32> =
            serde_json::from_str(&body).map_err(|e| format!("group delay json: {e}"))?;
        Ok(map.into_iter().filter(|(_, d)| *d > 0).collect())
    }
}

/// `GET /proxies/{name}/delay` 响应。
#[derive(Debug, Clone, Deserialize)]
struct DelayPayload {
    #[serde(default)]
    delay: u32,
}

/// `GET /configs` 字段子集。
#[derive(Debug, Clone, Deserialize)]
pub struct ConfigsPayload {
    #[serde(default)]
    pub mode: String,
    /// HTTP 入站口（无 mixed 时用）。
    #[serde(default)]
    pub port: u16,
    /// mixed 入站口（系统代理优先）。
    #[serde(default, rename = "mixed-port")]
    pub mixed_port: u16,
    /// TUN 入站（仅取 enable；栈/设备等由核心配置）。
    #[serde(default)]
    pub tun: TunPayload,
}

/// `configs.tun` 子集。
#[derive(Debug, Clone, Default, Deserialize)]
pub struct TunPayload {
    #[serde(default)]
    pub enable: bool,
}

/// RFC3986 path segment 百分号编码（策略组名可能含空格/中文）。
fn path_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// `GET /rules` 响应（字段子集）。
#[derive(Debug, Clone, Deserialize)]
pub struct RulesPayload {
    #[serde(default)]
    pub rules: Vec<RuleInfo>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RuleInfo {
    #[serde(default, rename = "type")]
    pub typ: String,
    #[serde(default)]
    pub payload: String,
    #[serde(default)]
    pub proxy: String,
    #[serde(default)]
    pub size: i64,
}

/// 映射为虚拟表行。
pub fn map_rules(payload: &RulesPayload) -> Vec<RuleRow> {
    payload
        .rules
        .iter()
        .enumerate()
        .map(|(i, r)| RuleRow {
            id: format!("R{i:04}"),
            typ: if r.typ.is_empty() {
                "—".into()
            } else {
                r.typ.clone()
            },
            payload: if r.payload.is_empty() {
                "—".into()
            } else {
                r.payload.clone()
            },
            proxy: if r.proxy.is_empty() {
                "—".into()
            } else {
                r.proxy.clone()
            },
            size: if r.size < 0 {
                None
            } else {
                Some(r.size as u64)
            },
        })
        .collect()
}

/// `GET /proxies` 响应（字段子集）。
#[derive(Debug, Clone, Deserialize)]
pub struct ProxiesPayload {
    #[serde(default)]
    pub proxies: HashMap<String, ProxyInfo>,
}

/// `GET /providers/proxies` 响应（字段子集）。
#[derive(Debug, Clone, Deserialize)]
pub struct ProxyProvidersPayload {
    #[serde(default)]
    pub providers: HashMap<String, ProxyProviderInfo>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProxyProviderInfo {
    #[serde(default)]
    pub name: String,
    #[serde(default, rename = "vehicleType")]
    pub vehicle_type: String,
    #[serde(default)]
    pub proxies: Vec<ProviderProxyBrief>,
    #[serde(default, rename = "updatedAt")]
    pub updated_at: Option<String>,
    #[serde(default, rename = "subscriptionInfo")]
    pub subscription_info: Option<ProviderSubscriptionInfo>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProviderProxyBrief {
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ProviderSubscriptionInfo {
    #[serde(default, alias = "Upload", alias = "upload")]
    pub upload: u64,
    #[serde(default, alias = "Download", alias = "download")]
    pub download: u64,
    #[serde(default, alias = "Total", alias = "total")]
    pub total: u64,
    #[serde(default, alias = "Expire", alias = "expire")]
    pub expire: u64,
}

fn provider_refreshable(vehicle: &str) -> bool {
    let v = vehicle.trim().to_ascii_lowercase();
    !v.is_empty() && v != "compatible"
}

fn format_provider_traffic(info: &ProviderSubscriptionInfo) -> Option<String> {
    let used = info.upload.saturating_add(info.download);
    if used == 0 && info.total == 0 {
        return None;
    }
    if info.total > 0 {
        Some(format!(
            "{}/{}",
            crate::format_bytes(used),
            crate::format_bytes(info.total)
        ))
    } else {
        Some(crate::format_bytes(used))
    }
}

/// 映射代理集合列表（按名称排序；跳过空名）。
pub fn map_proxy_providers(payload: &ProxyProvidersPayload) -> Vec<ProxyProviderRow> {
    let mut rows: Vec<ProxyProviderRow> = payload
        .providers
        .iter()
        .map(|(key, info)| {
            let name = if info.name.is_empty() {
                key.clone()
            } else {
                info.name.clone()
            };
            let vehicle = if info.vehicle_type.is_empty() {
                "—".into()
            } else {
                info.vehicle_type.clone()
            };
            let traffic = info
                .subscription_info
                .as_ref()
                .and_then(format_provider_traffic);
            ProxyProviderRow {
                refreshable: provider_refreshable(&vehicle),
                name,
                vehicle_type: vehicle,
                proxy_count: info.proxies.len() as u32,
                traffic_label: traffic,
                updated_at: info.updated_at.clone().filter(|s| !s.is_empty()),
            }
        })
        .filter(|r| !r.name.is_empty())
        .collect();
    rows.sort_by(|a, b| a.name.cmp(&b.name));
    rows
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProxyInfo {
    #[serde(default, rename = "type")]
    pub typ: String,
    #[serde(default)]
    pub now: Option<String>,
    #[serde(default)]
    pub all: Vec<String>,
    #[serde(default)]
    pub history: Vec<DelayHistory>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DelayHistory {
    #[serde(default)]
    pub delay: u32,
}

fn is_group_type(typ: &str) -> bool {
    matches!(
        typ,
        "Selector" | "URLTest" | "Fallback" | "LoadBalance" | "Relay"
    )
}

fn latest_delay(info: &ProxyInfo) -> Option<u32> {
    info.history
        .last()
        .and_then(|h| if h.delay == 0 { None } else { Some(h.delay) })
}

/// 把 Mihomo proxies map 展平为虚拟表行（策略组成员优先；空则列 leaf）。
pub fn map_proxies(payload: &ProxiesPayload) -> Vec<ProxyRow> {
    let mut rows = Vec::new();
    let mut groups: Vec<_> = payload
        .proxies
        .iter()
        .filter(|(_, info)| is_group_type(&info.typ) && !info.all.is_empty())
        .collect();
    groups.sort_by(|a, b| a.0.cmp(b.0));

    for (group_name, info) in groups {
        for member in &info.all {
            let delay = payload.proxies.get(member).and_then(latest_delay);
            let selected = info.now.as_deref() == Some(member.as_str());
            rows.push(ProxyRow {
                name: member.clone(),
                group: group_name.clone(),
                delay_ms: delay,
                selected,
            });
        }
    }

    if rows.is_empty() {
        let mut leaves: Vec<_> = payload
            .proxies
            .iter()
            .filter(|(_, info)| !is_group_type(&info.typ))
            .collect();
        leaves.sort_by(|a, b| a.0.cmp(b.0));
        for (name, info) in leaves {
            rows.push(ProxyRow {
                name: name.clone(),
                group: info.typ.clone(),
                delay_ms: latest_delay(info),
                selected: false,
            });
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_connections_payload() {
        let raw = r#"{
            "downloadTotal": 100,
            "uploadTotal": 50,
            "connections": [{
                "id": "abc",
                "metadata": {
                    "network": "tcp",
                    "type": "HTTP",
                    "host": "example.com",
                    "process": "chrome.exe"
                },
                "upload": 1,
                "download": 2,
                "chains": ["Proxy", "node-1"],
                "rule": "DOMAIN",
                "rulePayload": "example.com"
            }]
        }"#;
        let p: ConnectionsPayload = serde_json::from_str(raw).unwrap();
        assert_eq!(p.upload_total, 50);
        assert_eq!(p.connections.len(), 1);
        assert_eq!(p.connections[0].metadata.host, "example.com");
        assert_eq!(
            p.connections[0].chains.last().map(String::as_str),
            Some("node-1")
        );
    }

    #[test]
    fn map_proxies_from_selector_group() {
        let raw = r#"{
            "proxies": {
                "Proxy": {
                    "type": "Selector",
                    "now": "node-a",
                    "all": ["node-a", "node-b"],
                    "history": []
                },
                "node-a": {
                    "type": "Shadowsocks",
                    "history": [{"delay": 42}]
                },
                "node-b": {
                    "type": "Shadowsocks",
                    "history": [{"delay": 0}]
                }
            }
        }"#;
        let p: ProxiesPayload = serde_json::from_str(raw).unwrap();
        let rows = map_proxies(&p);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].name, "node-a");
        assert_eq!(rows[0].group, "Proxy");
        assert!(rows[0].selected);
        assert_eq!(rows[0].delay_ms, Some(42));
        assert_eq!(rows[1].delay_ms, None);
        assert!(!rows[1].selected);
    }

    #[test]
    fn path_encode_spaces_and_unicode() {
        assert_eq!(path_encode("Proxy"), "Proxy");
        assert_eq!(path_encode("My Group"), "My%20Group");
    }

    /// 属性：unreserved 字符原样保留；其余变为 %HH；往返长度 ≥ 输入字节数。
    #[test]
    fn path_encode_unreserved_identity_property() {
        let unreserved = (b'A'..=b'Z')
            .chain(b'a'..=b'z')
            .chain(b'0'..=b'9')
            .chain(b"-_.~".iter().copied())
            .map(|b| b as char)
            .collect::<String>();
        assert_eq!(path_encode(&unreserved), unreserved);
        for s in ["中文", "a b", "a/b", "http://x", ""] {
            let enc = path_encode(s);
            assert!(enc.len() >= s.len() || s.is_empty());
            if s.bytes().all(|b| {
                matches!(b, b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~')
            }) {
                assert_eq!(enc, s);
            } else if !s.is_empty() {
                assert!(enc.contains('%') || enc == s);
            }
        }
    }

    #[test]
    fn parse_delay_payload() {
        let p: DelayPayload = serde_json::from_str(r#"{"delay":88}"#).unwrap();
        assert_eq!(p.delay, 88);
    }

    #[test]
    fn path_encode_url_query_chars() {
        assert!(path_encode("http://www.gstatic.com/generate_204").contains("%3A"));
    }

    #[test]
    fn parse_configs_tun_enable() {
        let raw = r#"{
            "mode": "rule",
            "port": 7890,
            "mixed-port": 7890,
            "tun": {"enable": true, "stack": "system"}
        }"#;
        let p: ConfigsPayload = serde_json::from_str(raw).unwrap();
        assert!(p.tun.enable);
        assert_eq!(p.mode, "rule");
        let bare: ConfigsPayload = serde_json::from_str(r#"{"mode":"direct"}"#).unwrap();
        assert!(!bare.tun.enable);
    }

    #[test]
    fn map_rules_payload() {
        let raw = r#"{
            "rules": [
                {"type":"DOMAIN","payload":"example.com","proxy":"Proxy","size":-1},
                {"type":"MATCH","payload":"","proxy":"DIRECT","size":0}
            ]
        }"#;
        let p: RulesPayload = serde_json::from_str(raw).unwrap();
        let rows = map_rules(&p);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].typ, "DOMAIN");
        assert_eq!(rows[0].payload, "example.com");
        assert_eq!(rows[0].proxy, "Proxy");
        assert!(rows[0].size.is_none());
        assert_eq!(rows[1].proxy, "DIRECT");
        assert_eq!(rows[1].size, Some(0));
    }

    #[test]
    fn map_rules_empty_payload() {
        let p: RulesPayload = serde_json::from_str(r#"{"rules":[]}"#).unwrap();
        assert!(map_rules(&p).is_empty());
    }

    #[test]
    fn map_proxy_providers_marks_compatible() {
        let raw = r#"{
            "providers": {
                "sub": {
                    "name": "sub",
                    "vehicleType": "HTTP",
                    "proxies": [{"name":"a"},{"name":"b"}],
                    "subscriptionInfo": {"Upload":100,"Download":200,"Total":1000,"Expire":0}
                },
                "Proxy": {
                    "name": "Proxy",
                    "vehicleType": "Compatible",
                    "proxies": [{"name":"x"}]
                }
            }
        }"#;
        let p: ProxyProvidersPayload = serde_json::from_str(raw).unwrap();
        let rows = map_proxy_providers(&p);
        assert_eq!(rows.len(), 2);
        let sub = rows.iter().find(|r| r.name == "sub").unwrap();
        assert!(sub.refreshable);
        assert_eq!(sub.proxy_count, 2);
        assert!(sub.traffic_label.is_some());
        let compat = rows.iter().find(|r| r.name == "Proxy").unwrap();
        assert!(!compat.refreshable);
    }
}
