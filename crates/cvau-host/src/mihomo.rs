//! Mihomo external-controller HTTP 客户端（P1：`/connections` 拉连接与累计流量）。
//!
//! `/traffic` 为 WebSocket；本切片用 `/connections` 的 uploadTotal/downloadTotal
//! 差分得到速率，避免再引入 WS 依赖。契约对齐上游 Clash Meta / Mihomo REST。

use serde::Deserialize;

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
}
