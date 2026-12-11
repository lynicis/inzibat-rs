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
