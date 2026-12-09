use std::collections::HashMap;

use axum::body::Body;
use axum::http::StatusCode;
use axum::response::Response;

use crate::client::http_client::HttpClient;
use crate::config::model::Route;
use crate::handler::circuit_breaker::CircuitBreakerStore;

pub struct ClientHandler {
    pub client: HttpClient,
    pub routes: Vec<Route>,
    pub circuit_breaker_store: CircuitBreakerStore,
    pub circuit_breaker_route_keys: HashMap<usize, String>,
}

impl ClientHandler {
    pub async fn handle(&self, route_index: usize, req: axum::extract::Request) -> Response {
        let route = &self.routes[route_index];
        let request_to = route.request_to.as_ref().unwrap();

        let route_key = self.circuit_breaker_route_keys.get(&route_index);
        let has_cb = route_key.is_some();

        if let Some(key) = route_key {
            if !self.circuit_breaker_store.allow(key) {
                return Response::builder()
                    .status(StatusCode::SERVICE_UNAVAILABLE)
                    .body(Body::from("circuit breaker is open"))
                    .unwrap();
            }
        }

        let parsed_url = match request_to.parsed_url() {
            Ok(u) => u,
            Err(e) => {
                return Response::builder()
                    .status(StatusCode::INTERNAL_SERVER_ERROR)
                    .body(Body::from(e))
                    .unwrap();
            }
        };

        // Read incoming body
        let incoming_body = match axum::body::to_bytes(req.into_body(), 4 * 1024 * 1024).await {
            Ok(b) => b.to_vec(),
            Err(e) => {
                return Response::builder()
                    .status(StatusCode::BAD_REQUEST)
                    .body(Body::from(e.to_string()))
                    .unwrap();
            }
        };

        // Resolve headers
        let request_headers = request_to.headers.clone();
        if request_to.pass_with_request_headers {
            // In a real implementation, we'd merge incoming headers here
            // For now, configured headers take precedence
        }

        // Resolve body
        let body = resolve_body(&incoming_body, request_to);

        match self
            .client
            .do_request(&request_to.method, &parsed_url, request_headers, body)
            .await
        {
            Ok(resp) => {
                if has_cb {
                    self.circuit_breaker_store.on_success(route_key.unwrap());
                }

                Response::builder()
                    .status(StatusCode::from_u16(resp.status).unwrap_or(StatusCode::OK))
                    .body(Body::from(resp.body))
                    .unwrap()
            }
            Err(e) => {
                if has_cb {
                    self.circuit_breaker_store.on_failure(route_key.unwrap());
                }

                if request_to.in_error_return_500 {
                    Response::builder()
                        .status(StatusCode::INTERNAL_SERVER_ERROR)
                        .body(Body::empty())
                        .unwrap()
                } else {
                    Response::builder()
                        .status(StatusCode::INTERNAL_SERVER_ERROR)
                        .body(Body::from(e.to_string()))
                        .unwrap()
                }
            }
        }
    }
}

fn resolve_body(incoming: &[u8], request_to: &crate::config::model::RequestTo) -> Option<Vec<u8>> {
    if request_to.pass_with_request_body && !incoming.is_empty() {
        return Some(incoming.to_vec());
    }

    if let Some(ref body) = request_to.body {
        return serde_json::to_vec(body).ok();
    }

    None
}
