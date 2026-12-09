use std::collections::HashMap;
use std::sync::Arc;

use axum::Router;
use tokio::net::TcpListener;
use tokio::signal;
use tracing::info;

use crate::client::http_client::HttpClient;
use crate::config::config;
use crate::config::model::Cfg;
use crate::handler::circuit_breaker::{self, CircuitBreakerStore};
use crate::handler::client::ClientHandler;
use crate::handler::endpoint::EndpointHandler;
use crate::recorder;
use crate::router::router as router_mod;

pub async fn start_server(
    config_file: &str,
    is_global: bool,
    record_enabled: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let resolved_path = if !config_file.is_empty() {
        Some(
            crate::config::path::resolve_absolute_path(config_file)?
                .to_string_lossy()
                .to_string(),
        )
    } else {
        None
    };

    let cfg = load_config(resolved_path.as_deref(), is_global)?;
    let app = setup_server(&cfg, record_enabled)?;

    run_server(app, &cfg).await
}

fn load_config(
    explicit_path: Option<&str>,
    is_global: bool,
) -> Result<Cfg, Box<dyn std::error::Error>> {
    let loader = config::new_loader(is_global, explicit_path.unwrap_or(""))?;
    let cfg = loader.read()?;
    Ok(cfg)
}

fn seed_circuit_breakers(
    cfg: &Cfg,
    store: &CircuitBreakerStore,
) -> HashMap<usize, String> {
    let mut route_keys = HashMap::new();

    for (idx, route) in cfg.routes.iter().enumerate() {
        if let Some(ref req_to) = route.request_to {
            if let Some(ref cb_cfg) = req_to.circuit_breaker {
                if cb_cfg.enabled.unwrap_or(false) {
                    let route_key = circuit_breaker::build_route_key(route);
                    let merged = crate::config::model::merge_circuit_breaker(
                        None,
                        Some(cb_cfg),
                    )
                    .unwrap();
                    store.seed(&route_key, merged);
                    route_keys.insert(idx, route_key);
                }
            }
        }
    }

    route_keys
}

fn setup_server(
    cfg: &Cfg,
    record_enabled: bool,
) -> Result<Router, Box<dyn std::error::Error>> {
    let endpoint_handler = Arc::new(EndpointHandler {
        routes: cfg.routes.clone(),
    });

    let http_client = HttpClient::new();
    let cb_store = CircuitBreakerStore::new();
    let cb_route_keys = seed_circuit_breakers(cfg, &cb_store);

    let client_handler = Arc::new(ClientHandler {
        client: http_client,
        routes: cfg.routes.clone(),
        circuit_breaker_store: cb_store,
        circuit_breaker_route_keys: cb_route_keys,
    });

    let mut app = router_mod::create_routes(cfg, endpoint_handler, client_handler);

    if record_enabled {
        let record_store = Arc::new(recorder::store::Store::new(
            recorder::model::DEFAULT_STORE_CAPACITY,
        ));

        let store_for_middleware = record_store.clone();
        app = app.layer(axum::middleware::from_fn(move |req, next| {
            let store = store_for_middleware.clone();
            recorder::middleware::recorder_middleware(store, req, next)
        }));

        app = app.merge(recorder::admin::register_admin_routes(record_store));
        info!("Request recording enabled");
    }

    info!(
        open_routes = cfg.routes.len(),
        server_port = cfg.server_port,
        "INZIBAT"
    );

    Ok(app)
}

async fn run_server(
    app: Router,
    cfg: &Cfg,
) -> Result<(), Box<dyn std::error::Error>> {
    let addr = cfg.server_addr();
    let listener = TcpListener::bind(&addr).await?;

    info!("Listening on {}", addr);

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c().await.expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }

    info!("Shutdown signal received, starting graceful shutdown");
}
