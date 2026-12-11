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

#[cfg(test)]
mod tests {
    use super::*;

    fn minimal_cfg() -> Cfg {
        Cfg {
            schema: None,
            server_port: 8080,
            routes: vec![],
            health_check_route: false,
            circuit_breaker: None,
        }
    }

    #[test]
    fn test_server_addr() {
        let cfg = minimal_cfg();
        assert_eq!(cfg.server_addr(), "0.0.0.0:8080");
    }

    #[test]
    fn test_server_addr_custom_port() {
        let mut cfg = minimal_cfg();
        cfg.server_port = 3000;
        assert_eq!(cfg.server_addr(), "0.0.0.0:3000");
    }

    #[test]
    fn test_parsed_url_valid_http() {
        let req = RequestTo {
            method: "GET".into(),
            headers: HashMap::new(),
            body: None,
            host: "http://localhost:8081".into(),
            path: "/api/users".into(),
            pass_with_request_body: false,
            pass_with_request_headers: false,
            in_error_return_500: false,
            circuit_breaker: None,
        };
        assert_eq!(req.parsed_url().unwrap(), "http://localhost:8081/api/users");
    }

    #[test]
    fn test_parsed_url_valid_https() {
        let req = RequestTo {
            method: "GET".into(),
            headers: HashMap::new(),
            body: None,
            host: "https://api.example.com".into(),
            path: "/v1/data".into(),
            pass_with_request_body: false,
            pass_with_request_headers: false,
            in_error_return_500: false,
            circuit_breaker: None,
        };
        assert_eq!(req.parsed_url().unwrap(), "https://api.example.com/v1/data");
    }

    #[test]
    fn test_parsed_url_invalid() {
        let req = RequestTo {
            method: "GET".into(),
            headers: HashMap::new(),
            body: None,
            host: "localhost:8081".into(),
            path: "/api".into(),
            pass_with_request_body: false,
            pass_with_request_headers: false,
            in_error_return_500: false,
            circuit_breaker: None,
        };
        assert!(req.parsed_url().is_err());
    }

    #[test]
    fn test_merge_circuit_breaker_both_none() {
        assert!(merge_circuit_breaker(None, None).is_none());
    }

    #[test]
    fn test_merge_circuit_breaker_base_only() {
        let base = CircuitBreakerConfig {
            enabled: Some(true),
            failure_threshold: Some(10),
            minimum_requests: None,
            open_timeout_ms: None,
            half_open_max_requests: None,
            success_threshold: None,
        };
        let merged = merge_circuit_breaker(Some(&base), None).unwrap();
        assert_eq!(merged.enabled, Some(true));
        assert_eq!(merged.failure_threshold, Some(10));
        assert_eq!(merged.minimum_requests, Some(10));
        assert_eq!(merged.open_timeout_ms, Some(30000));
    }

    #[test]
    fn test_merge_circuit_breaker_override_only() {
        let over = CircuitBreakerConfig {
            enabled: Some(true),
            failure_threshold: Some(3),
            minimum_requests: Some(5),
            open_timeout_ms: Some(10000),
            half_open_max_requests: Some(1),
            success_threshold: Some(1),
        };
        let merged = merge_circuit_breaker(None, Some(&over)).unwrap();
        assert_eq!(merged.enabled, Some(true));
        assert_eq!(merged.failure_threshold, Some(3));
        assert_eq!(merged.minimum_requests, Some(5));
        assert_eq!(merged.open_timeout_ms, Some(10000));
        assert_eq!(merged.half_open_max_requests, Some(1));
        assert_eq!(merged.success_threshold, Some(1));
    }

    #[test]
    fn test_merge_circuit_breaker_override_wins() {
        let base = CircuitBreakerConfig {
            enabled: Some(false),
            failure_threshold: Some(10),
            minimum_requests: Some(20),
            open_timeout_ms: None,
            half_open_max_requests: None,
            success_threshold: None,
        };
        let over = CircuitBreakerConfig {
            enabled: Some(true),
            failure_threshold: Some(3),
            minimum_requests: None,
            open_timeout_ms: None,
            half_open_max_requests: None,
            success_threshold: None,
        };
        let merged = merge_circuit_breaker(Some(&base), Some(&over)).unwrap();
        assert_eq!(merged.enabled, Some(true));
        assert_eq!(merged.failure_threshold, Some(3));
        assert_eq!(merged.minimum_requests, Some(20));
    }

    #[test]
    fn test_circuit_breaker_defaults() {
        let d = CircuitBreakerConfig::defaults();
        assert_eq!(d.enabled, Some(false));
        assert_eq!(d.failure_threshold, Some(5));
        assert_eq!(d.minimum_requests, Some(10));
        assert_eq!(d.open_timeout_ms, Some(30000));
        assert_eq!(d.half_open_max_requests, Some(2));
        assert_eq!(d.success_threshold, Some(2));
    }

    #[test]
    fn test_default_header_map_is_empty() {
        assert!(default_header_map().is_empty());
    }

    #[test]
    fn test_header_map_deserialize_single_string() {
        let route_json = r#"{"method":"GET","path":"/test","requestTo":{"host":"http://localhost","path":"/api","headers":{"X-Custom":"value"}}}"#;
        let route: Route = serde_json::from_str(route_json).unwrap();
        let headers = &route.request_to.unwrap().headers;
        assert_eq!(headers.get("X-Custom").unwrap(), &vec!["value".to_string()]);
    }

    #[test]
    fn test_header_map_deserialize_array() {
        let route_json = r#"{"method":"GET","path":"/test","requestTo":{"host":"http://localhost","path":"/api","headers":{"X-Custom":["v1","v2"]}}}"#;
        let route: Route = serde_json::from_str(route_json).unwrap();
        let headers = &route.request_to.unwrap().headers;
        assert_eq!(
            headers.get("X-Custom").unwrap(),
            &vec!["v1".to_string(), "v2".to_string()]
        );
    }

    #[test]
    fn test_cfg_serialize_skip_schema() {
        let cfg = minimal_cfg();
        let json = serde_json::to_string(&cfg).unwrap();
        assert!(!json.contains("$schema"));
    }

    #[test]
    fn test_cfg_serialize_with_schema() {
        let mut cfg = minimal_cfg();
        cfg.schema = Some("https://example.com/schema.json".into());
        let json = serde_json::to_string(&cfg).unwrap();
        assert!(json.contains("$schema"));
    }

    #[test]
    fn test_cfg_deserialize_minimal() {
        let json = r#"{"serverPort":3000,"routes":[]}"#;
        let cfg: Cfg = serde_json::from_str(json).unwrap();
        assert_eq!(cfg.server_port, 3000);
        assert!(cfg.routes.is_empty());
        assert!(!cfg.health_check_route);
        assert!(cfg.circuit_breaker.is_none());
    }

    #[test]
    fn test_route_deserialize_mock() {
        let json = r#"{"method":"GET","path":"/test","fakeResponse":{"statusCode":200,"headers":{},"body":{"msg":"ok"}}}"#;
        let route: Route = serde_json::from_str(json).unwrap();
        assert_eq!(route.method, "GET");
        assert!(route.fake_response.is_some());
        assert!(route.request_to.is_none());
    }

    #[test]
    fn test_route_deserialize_proxy() {
        let json = r#"{"method":"POST","path":"/proxy","requestTo":{"host":"http://upstream","path":"/target"}}"#;
        let route: Route = serde_json::from_str(json).unwrap();
        assert!(route.request_to.is_some());
        assert!(route.fake_response.is_none());
        let req_to = route.request_to.unwrap();
        assert_eq!(req_to.method, "GET");
        assert!(!req_to.pass_with_request_body);
    }

    #[test]
    fn test_fake_response_body_string() {
        let json = r#"{"statusCode":200,"headers":{},"bodyString":"hello"}"#;
        let resp: FakeResponse = serde_json::from_str(json).unwrap();
        assert_eq!(resp.body_string, Some("hello".into()));
        assert!(resp.body.is_none());
    }

    #[test]
    fn test_constants() {
        assert_eq!(ENV_CONFIG_FILE, "INZIBAT_CONFIG_FILE");
        assert_eq!(DEFAULT_CONFIG_FILE, "inzibat.json");
        assert_eq!(GLOBAL_CONFIG_FILE, ".inzibat.config.json");
    }
}
