use std::collections::HashMap;
use std::fs;
use std::path::Path;

use super::error::ConfigError;
use super::model::*;
use super::path::resolve_absolute_path;
use super::reader::{FileFormatReader, ReaderStrategy};
use tracing::warn;

const HEALTH_CHECK_PATH: &str = "/health";

pub struct ConfigReader {
    pub strategy: Box<dyn ReaderStrategy>,
    pub filepath: String,
}

pub fn resolve_config_path(
    is_global: bool,
    explicit_path: &str,
) -> Result<(String, String), ConfigError> {
    if !explicit_path.is_empty() {
        let ext = Path::new(explicit_path)
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_else(|| ".json".to_string());
        return Ok((explicit_path.to_string(), ext));
    }

    if is_global {
        let home = std::env::var("HOME").map_err(|_| ConfigError::HomeDir)?;
        let path = format!("{}/{}", home, GLOBAL_CONFIG_FILE);
        return Ok((path, ".json".to_string()));
    }

    let config_file =
        std::env::var(ENV_CONFIG_FILE).unwrap_or_else(|_| DEFAULT_CONFIG_FILE.to_string());

    let ext = Path::new(&config_file)
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_else(|| ".json".to_string());

    let cwd = std::env::current_dir().map_err(|e| ConfigError::PathResolve(e.to_string()))?;
    let full_path = cwd.join(&config_file);

    Ok((full_path.to_string_lossy().to_string(), ext))
}

pub fn resolve_config_path_public(
    is_global: bool,
    explicit_path: &str,
) -> Result<String, ConfigError> {
    let (path, _) = resolve_config_path(is_global, explicit_path)?;
    Ok(path)
}

pub fn new_loader(is_global: bool, explicit_path: &str) -> Result<ConfigReader, ConfigError> {
    let (filepath, ext) = resolve_config_path(is_global, explicit_path)?;
    let strategy = FileFormatReader::new(&ext)?;

    Ok(ConfigReader {
        strategy: Box::new(strategy),
        filepath,
    })
}

impl ConfigReader {
    pub fn read(&self) -> Result<Cfg, ConfigError> {
        let mut cfg = self.strategy.read(&self.filepath)?;

        if cfg.circuit_breaker.is_some() {
            cfg.circuit_breaker = merge_circuit_breaker(None, cfg.circuit_breaker.as_ref());
        }

        normalize_routes(&mut cfg)?;

        if cfg.health_check_route {
            add_health_check_route(&mut cfg);
        }

        Ok(cfg)
    }
}

fn add_health_check_route(cfg: &mut Cfg) {
    for route in &cfg.routes {
        if route.method == "GET" && route.path == HEALTH_CHECK_PATH {
            return;
        }
    }

    cfg.routes.push(Route {
        method: "GET".to_string(),
        path: HEALTH_CHECK_PATH.to_string(),
        request_to: None,
        fake_response: Some(FakeResponse {
            status_code: 200,
            headers: HashMap::new(),
            body: None,
            body_string: None,
        }),
    });
}

fn normalize_routes(cfg: &mut Cfg) -> Result<(), ConfigError> {
    for route in &mut cfg.routes {
        if route.request_to.is_some() && route.fake_response.is_some() {
            warn!(
                "route defines requestTo and fakeResponse; using requestTo, path={}",
                route.path
            );
        }

        if let Some(ref mut req_to) = route.request_to {
            req_to.circuit_breaker = merge_circuit_breaker(
                cfg.circuit_breaker.as_ref(),
                req_to.circuit_breaker.as_ref(),
            );

            if req_to.method.is_empty() {
                req_to.method = "GET".to_string();
            }

            if req_to.method == "GET" && req_to.body.is_some() {
                return Err(ConfigError::GetSendBody);
            }
        }
    }

    Ok(())
}

pub fn write_config(cfg: &Cfg, file_path: &str) -> Result<(), ConfigError> {
    let mut cfg = cfg.clone();
    if cfg.schema.is_none() {
        cfg.schema = Some(DEFAULT_SCHEMA_URL.to_string());
    }

    let abs_path =
        resolve_absolute_path(file_path).map_err(|e| ConfigError::Write(e.to_string()))?;

    let json = serde_json::to_string_pretty(&cfg).map_err(|e| ConfigError::Write(e.to_string()))?;

    fs::write(&abs_path, json).map_err(|e| ConfigError::Write(e.to_string()))?;

    Ok(())
}

pub fn default_cfg() -> Cfg {
    Cfg {
        schema: Some(DEFAULT_SCHEMA_URL.to_string()),
        server_port: 8080,
        health_check_route: false,
        routes: Vec::new(),
        circuit_breaker: None,
    }
}

pub fn read_or_create_config(config_path: &str) -> Result<Cfg, ConfigError> {
    if !Path::new(config_path).exists() {
        return Ok(default_cfg());
    }

    let (_, ext) = resolve_config_path(false, config_path)?;
    let reader = FileFormatReader::new(&ext)?;
    let mut cfg = reader.read(config_path)?;

    if cfg.schema.is_none() {
        cfg.schema = Some(DEFAULT_SCHEMA_URL.to_string());
    }

    Ok(cfg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn test_resolve_config_path_explicit() {
        let (path, ext) = resolve_config_path(false, "/tmp/config.json").unwrap();
        assert_eq!(path, "/tmp/config.json");
        assert_eq!(ext, ".json");
    }

    #[test]
    fn test_resolve_config_path_explicit_yaml() {
        let (path, ext) = resolve_config_path(false, "/tmp/config.yaml").unwrap();
        assert_eq!(path, "/tmp/config.yaml");
        assert_eq!(ext, ".yaml");
    }

    #[test]
    fn test_resolve_config_path_explicit_no_ext() {
        let (path, ext) = resolve_config_path(false, "/tmp/config").unwrap();
        assert_eq!(path, "/tmp/config");
        assert_eq!(ext, ".json");
    }

    #[test]
    fn test_resolve_config_path_default() {
        // SAFETY: test-only, no other threads access this env var
        unsafe { std::env::remove_var("INZIBAT_CONFIG_FILE") };
        let (path, ext) = resolve_config_path(false, "").unwrap();
        // Path should end with the default config file name
        assert!(path.contains("inzibat.json") || path.contains("inzibat"));
        assert_eq!(ext, ".json");
    }

    #[test]
    fn test_resolve_config_path_env_var() {
        // SAFETY: test-only, no other threads access this env var
        unsafe { std::env::set_var("INZIBAT_CONFIG_FILE", "custom.yaml") };
        let (path, ext) = resolve_config_path(false, "").unwrap();
        assert!(path.ends_with("custom.yaml"));
        assert_eq!(ext, ".yaml");
        unsafe { std::env::remove_var("INZIBAT_CONFIG_FILE") };
    }

    #[test]
    fn test_resolve_config_path_global() {
        let (path, ext) = resolve_config_path(true, "").unwrap();
        assert!(path.contains(".inzibat.config.json"));
        assert_eq!(ext, ".json");
    }

    #[test]
    fn test_resolve_config_path_public() {
        let path = resolve_config_path_public(false, "/tmp/test.json").unwrap();
        assert_eq!(path, "/tmp/test.json");
    }

    #[test]
    fn test_new_loader_json() {
        let loader = new_loader(false, "/tmp/test.json").unwrap();
        assert_eq!(loader.filepath, "/tmp/test.json");
    }

    #[test]
    fn test_new_loader_yaml() {
        let loader = new_loader(false, "/tmp/test.yaml").unwrap();
        assert_eq!(loader.filepath, "/tmp/test.yaml");
    }

    #[test]
    fn test_new_loader_toml() {
        let loader = new_loader(false, "/tmp/test.toml").unwrap();
        assert_eq!(loader.filepath, "/tmp/test.toml");
    }

    #[test]
    fn test_new_loader_unknown_ext() {
        let result = new_loader(false, "/tmp/test.xml");
        assert!(result.is_err());
    }

    #[test]
    fn test_config_reader_read_json() {
        let mut f = tempfile::NamedTempFile::with_suffix(".json").unwrap();
        write!(f, r#"{{"serverPort": 9090, "routes": []}}"#).unwrap();

        let loader = new_loader(false, f.path().to_str().unwrap()).unwrap();
        let cfg = loader.read().unwrap();
        assert_eq!(cfg.server_port, 9090);
    }

    #[test]
    fn test_config_reader_read_with_health_check() {
        let mut f = tempfile::NamedTempFile::with_suffix(".json").unwrap();
        write!(
            f,
            r#"{{"serverPort": 8080, "routes": [], "healthCheckRoute": true}}"#
        )
        .unwrap();

        let loader = new_loader(false, f.path().to_str().unwrap()).unwrap();
        let cfg = loader.read().unwrap();
        assert!(
            cfg.routes
                .iter()
                .any(|r| r.method == "GET" && r.path == "/health")
        );
    }

    #[test]
    fn test_config_reader_health_check_not_duplicated() {
        let mut f = tempfile::NamedTempFile::with_suffix(".json").unwrap();
        write!(
            f,
            r#"{{"serverPort": 8080, "routes": [{{"method": "GET", "path": "/health", "fakeResponse": {{"statusCode": 200, "headers": {{}}}}}}], "healthCheckRoute": true}}"#
        )
        .unwrap();

        let loader = new_loader(false, f.path().to_str().unwrap()).unwrap();
        let cfg = loader.read().unwrap();
        let health_count = cfg
            .routes
            .iter()
            .filter(|r| r.method == "GET" && r.path == "/health")
            .count();
        assert_eq!(health_count, 1);
    }

    #[test]
    fn test_normalize_routes_get_with_body_error() {
        let mut f = tempfile::NamedTempFile::with_suffix(".json").unwrap();
        write!(
            f,
            r#"{{"serverPort": 8080, "routes": [{{"method": "GET", "path": "/test", "requestTo": {{"host": "http://localhost", "path": "/api", "body": {{"key": "val"}}}}}}]}}"#
        )
        .unwrap();

        let loader = new_loader(false, f.path().to_str().unwrap()).unwrap();
        let result = loader.read();
        assert!(result.is_err());
    }

    #[test]
    fn test_normalize_routes_empty_method_defaults_get() {
        let mut f = tempfile::NamedTempFile::with_suffix(".json").unwrap();
        write!(
            f,
            r#"{{"serverPort": 8080, "routes": [{{"method": "GET", "path": "/test", "requestTo": {{"method": "", "host": "http://localhost", "path": "/api"}}}}]}}"#
        )
        .unwrap();

        let loader = new_loader(false, f.path().to_str().unwrap()).unwrap();
        let cfg = loader.read().unwrap();
        assert_eq!(cfg.routes[0].request_to.as_ref().unwrap().method, "GET");
    }

    #[test]
    fn test_config_reader_merges_circuit_breaker() {
        let mut f = tempfile::NamedTempFile::with_suffix(".json").unwrap();
        write!(
            f,
            r#"{{
                "serverPort": 8080,
                "circuitBreaker": {{"enabled": true, "failureThreshold": 10}},
                "routes": [{{
                    "method": "GET",
                    "path": "/proxy",
                    "requestTo": {{"host": "http://upstream", "path": "/api", "circuitBreaker": {{"failureThreshold": 3}}}}
                }}]
            }}"#
        )
        .unwrap();

        let loader = new_loader(false, f.path().to_str().unwrap()).unwrap();
        let cfg = loader.read().unwrap();
        let cb = cfg.routes[0]
            .request_to
            .as_ref()
            .unwrap()
            .circuit_breaker
            .as_ref()
            .unwrap();
        assert_eq!(cb.failure_threshold, Some(3));
        assert_eq!(cb.enabled, Some(true));
    }

    #[test]
    fn test_write_config() {
        let f = tempfile::NamedTempFile::with_suffix(".json").unwrap();
        let cfg = default_cfg();
        write_config(&cfg, f.path().to_str().unwrap()).unwrap();

        let content = std::fs::read_to_string(f.path()).unwrap();
        assert!(content.contains("\"$schema\""));
        assert!(content.contains("\"serverPort\": 8080"));
    }

    #[test]
    fn test_default_cfg() {
        let cfg = default_cfg();
        assert_eq!(cfg.server_port, 8080);
        assert!(cfg.routes.is_empty());
        assert!(!cfg.health_check_route);
        assert!(cfg.circuit_breaker.is_none());
        assert!(cfg.schema.is_some());
    }

    #[test]
    fn test_read_or_create_config_nonexistent() {
        let cfg = read_or_create_config("/tmp/inzibat_test_nonexistent_99999.json").unwrap();
        assert_eq!(cfg.server_port, 8080);
        assert!(cfg.schema.is_some());
    }

    #[test]
    fn test_read_or_create_config_existing() {
        let mut f = tempfile::NamedTempFile::with_suffix(".json").unwrap();
        write!(f, r#"{{"serverPort": 7070, "routes": []}}"#).unwrap();

        let cfg = read_or_create_config(f.path().to_str().unwrap()).unwrap();
        assert_eq!(cfg.server_port, 7070);
        assert!(cfg.schema.is_some());
    }
}
