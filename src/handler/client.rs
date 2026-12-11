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

        if let Some(key) = route_key
            && !self.circuit_breaker_store.allow(key)
        {
            return Response::builder()
                .status(StatusCode::SERVICE_UNAVAILABLE)
                .body(Body::from("circuit breaker is open"))
                .unwrap();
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::model::RequestTo;
    use std::collections::HashMap;

    fn make_request_to(pass_body: bool, body: Option<crate::config::model::HttpBody>) -> RequestTo {
        RequestTo {
            method: "POST".into(),
            headers: HashMap::new(),
            body,
            host: "http://localhost".into(),
            path: "/api".into(),
            pass_with_request_body: pass_body,
            pass_with_request_headers: false,
            in_error_return_500: false,
            circuit_breaker: None,
        }
    }

    #[test]
    fn test_resolve_body_pass_through() {
        let req_to = make_request_to(true, None);
        let incoming = b"hello world";
        let result = resolve_body(incoming, &req_to);
        assert_eq!(result, Some(b"hello world".to_vec()));
    }

    #[test]
    fn test_resolve_body_pass_through_empty_incoming() {
        let mut body = HashMap::new();
        body.insert("key".into(), serde_json::json!("value"));
        let req_to = make_request_to(true, Some(body));
        let incoming = b"";
        let result = resolve_body(incoming, &req_to);
        assert!(result.is_some());
    }

    #[test]
    fn test_resolve_body_configured() {
        let mut body = HashMap::new();
        body.insert("key".into(), serde_json::json!("value"));
        let req_to = make_request_to(false, Some(body));
        let result = resolve_body(b"", &req_to);
        assert!(result.is_some());
        let parsed: serde_json::Value = serde_json::from_slice(&result.unwrap()).unwrap();
        assert_eq!(parsed["key"], "value");
    }

    #[test]
    fn test_resolve_body_none() {
        let req_to = make_request_to(false, None);
        let result = resolve_body(b"", &req_to);
        assert!(result.is_none());
    }

    #[test]
    fn test_resolve_body_pass_through_not_enabled() {
        let mut body = HashMap::new();
        body.insert("configured".into(), serde_json::json!(true));
        let req_to = make_request_to(false, Some(body));
        let incoming = b"should be ignored";
        let result = resolve_body(incoming, &req_to);
        let parsed: serde_json::Value = serde_json::from_slice(&result.unwrap()).unwrap();
        assert_eq!(parsed["configured"], true);
    }
}
