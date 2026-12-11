use serde::{Deserialize, Deserializer, Serialize};
use std::collections::HashMap;

pub const ENV_CONFIG_FILE: &str = "INZIBAT_CONFIG_FILE";
pub const DEFAULT_CONFIG_FILE: &str = "inzibat.json";
pub const GLOBAL_CONFIG_FILE: &str = ".inzibat.config.json";
pub const DEFAULT_SCHEMA_URL: &str = "https://raw.githubusercontent.com/lynicis/inzibat/refs/heads/master/examples/inzibat.schema.json";

// Custom deserializer: accepts either a single string or an array of strings per header key
mod header_map {
    use super::*;

    pub fn deserialize<'de, D>(deserializer: D) -> Result<HashMap<String, Vec<String>>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw: HashMap<String, StringOrVec> = HashMap::deserialize(deserializer)?;
        Ok(raw
            .into_iter()
            .map(|(k, v)| match v {
                StringOrVec::String(s) => (k, vec![s]),
                StringOrVec::Vec(v) => (k, v),
            })
            .collect())
    }

    pub fn serialize<S>(
        headers: &HashMap<String, Vec<String>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        headers.serialize(serializer)
    }

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum StringOrVec {
        String(String),
        Vec(Vec<String>),
    }
}

pub fn default_header_map() -> HashMap<String, Vec<String>> {
    HashMap::new()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cfg {
    #[serde(default, rename = "$schema", skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,

    pub server_port: u16,

    pub routes: Vec<Route>,

    #[serde(default)]
    pub health_check_route: bool,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub circuit_breaker: Option<CircuitBreakerConfig>,
}

impl Cfg {
    pub fn server_addr(&self) -> String {
        format!("0.0.0.0:{}", self.server_port)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Route {
    pub method: String,
    pub path: String,

    #[serde(default, rename = "requestTo", skip_serializing_if = "Option::is_none")]
    pub request_to: Option<RequestTo>,

    #[serde(
        default,
        rename = "fakeResponse",
        skip_serializing_if = "Option::is_none"
    )]
    pub fake_response: Option<FakeResponse>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestTo {
    #[serde(default = "default_get")]
    pub method: String,

    #[serde(
        default = "default_header_map",
        deserialize_with = "header_map::deserialize",
        serialize_with = "header_map::serialize"
    )]
    pub headers: HashMap<String, Vec<String>>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<HttpBody>,

    pub host: String,
    pub path: String,

    #[serde(default)]
    pub pass_with_request_body: bool,

    #[serde(default)]
    pub pass_with_request_headers: bool,

    #[serde(default)]
    pub in_error_return_500: bool,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub circuit_breaker: Option<CircuitBreakerConfig>,
}

fn default_get() -> String {
    "GET".to_string()
}

impl RequestTo {
    pub fn parsed_url(&self) -> Result<String, String> {
        let url_str = format!("{}{}", self.host, self.path);
        if url_str.starts_with("http://") || url_str.starts_with("https://") {
            Ok(url_str)
        } else {
            Err("failed to parse url".to_string())
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CircuitBreakerConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure_threshold: Option<u32>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum_requests: Option<u32>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_timeout_ms: Option<u64>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub half_open_max_requests: Option<u32>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub success_threshold: Option<u32>,
}

impl CircuitBreakerConfig {
    pub fn defaults() -> Self {
        Self {
            enabled: Some(false),
            failure_threshold: Some(5),
            minimum_requests: Some(10),
            open_timeout_ms: Some(30000),
            half_open_max_requests: Some(2),
            success_threshold: Some(2),
        }
    }
}

pub fn merge_circuit_breaker(
    base: Option<&CircuitBreakerConfig>,
    override_cfg: Option<&CircuitBreakerConfig>,
) -> Option<CircuitBreakerConfig> {
    if base.is_none() && override_cfg.is_none() {
        return None;
    }

    let mut merged = CircuitBreakerConfig::defaults();

    if let Some(b) = base {
        apply_circuit_breaker(&mut merged, b);
    }
    if let Some(o) = override_cfg {
        apply_circuit_breaker(&mut merged, o);
    }

    Some(merged)
}

fn apply_circuit_breaker(dst: &mut CircuitBreakerConfig, src: &CircuitBreakerConfig) {
    if let Some(e) = src.enabled {
        dst.enabled = Some(e);
    }
    if let Some(v) = src.failure_threshold {
        dst.failure_threshold = Some(v);
    }
    if let Some(v) = src.minimum_requests {
        dst.minimum_requests = Some(v);
    }
    if let Some(v) = src.open_timeout_ms {
        dst.open_timeout_ms = Some(v);
    }
    if let Some(v) = src.half_open_max_requests {
        dst.half_open_max_requests = Some(v);
    }
    if let Some(v) = src.success_threshold {
        dst.success_threshold = Some(v);
    }
}

pub type HttpBody = HashMap<String, serde_json::Value>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FakeResponse {
    #[serde(
        default = "default_header_map",
        deserialize_with = "header_map::deserialize",
        serialize_with = "header_map::serialize"
    )]
    pub headers: HashMap<String, Vec<String>>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<HttpBody>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_string: Option<String>,

    pub status_code: u16,
}
