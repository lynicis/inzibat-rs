use std::sync::Arc;

use axum::Router;
use axum::routing::{delete, get, patch, post, put};

use crate::config::model::Cfg;
use crate::handler::client::ClientHandler;
use crate::handler::endpoint::EndpointHandler;

pub fn create_routes(
    cfg: &Cfg,
    endpoint_handler: Arc<EndpointHandler>,
    client_handler: Arc<ClientHandler>,
) -> Router {
    let mut app = Router::new();

    for (idx, route) in cfg.routes.iter().enumerate() {
        let method = route.method.to_uppercase();

        if route.request_to.is_some() {
            let handler = client_handler.clone();
            let route_idx = idx;
            let axum_handler = move |req: axum::extract::Request| async move {
                handler.handle(route_idx, req).await
            };

            app = match method.as_str() {
                "GET" => app.route(&route.path, get(axum_handler)),
                "POST" => app.route(&route.path, post(axum_handler)),
                "PUT" => app.route(&route.path, put(axum_handler)),
                "PATCH" => app.route(&route.path, patch(axum_handler)),
                "DELETE" => app.route(&route.path, delete(axum_handler)),
                _ => app,
            };
        } else if let Some(ref fake) = route.fake_response {
            if fake.status_code > 0 {
                let handler = endpoint_handler.clone();
                let route_idx = idx;
                let axum_handler = move || async move { handler.handle(route_idx) };

                app = match method.as_str() {
                    "GET" => app.route(&route.path, get(axum_handler)),
                    "POST" => app.route(&route.path, post(axum_handler)),
                    "PUT" => app.route(&route.path, put(axum_handler)),
                    "PATCH" => app.route(&route.path, patch(axum_handler)),
                    "DELETE" => app.route(&route.path, delete(axum_handler)),
                    _ => app,
                };
            }
        }
    }

    app
}
