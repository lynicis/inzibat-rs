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
        } else if let Some(ref fake) = route.fake_response
            && fake.status_code > 0
        {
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

    app
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::http_client::HttpClient;
    use crate::config::model::*;
    use crate::handler::circuit_breaker::CircuitBreakerStore;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use std::collections::HashMap;
    use tower::ServiceExt;

    fn make_endpoint_handler(routes: Vec<Route>) -> Arc<EndpointHandler> {
        Arc::new(EndpointHandler { routes })
    }

    fn make_client_handler(routes: Vec<Route>) -> Arc<ClientHandler> {
        Arc::new(ClientHandler {
            client: HttpClient::new(),
            routes,
            circuit_breaker_store: CircuitBreakerStore::new(),
            circuit_breaker_route_keys: HashMap::new(),
        })
    }

    #[tokio::test]
    async fn test_create_routes_mock_get() {
        let routes = vec![Route {
            method: "GET".into(),
            path: "/test".into(),
            request_to: None,
            fake_response: Some(FakeResponse {
                status_code: 200,
                headers: HashMap::new(),
                body: None,
                body_string: Some("ok".into()),
            }),
        }];

        let cfg = Cfg {
            schema: None,
            server_port: 8080,
            routes: routes.clone(),
            health_check_route: false,
            circuit_breaker: None,
        };

        let app = create_routes(
            &cfg,
            make_endpoint_handler(routes.clone()),
            make_client_handler(routes),
        );

        let req = Request::builder().uri("/test").body(Body::empty()).unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_create_routes_mock_post() {
        let routes = vec![Route {
            method: "POST".into(),
            path: "/create".into(),
            request_to: None,
            fake_response: Some(FakeResponse {
                status_code: 201,
                headers: HashMap::new(),
                body: None,
                body_string: Some("created".into()),
            }),
        }];

        let cfg = Cfg {
            schema: None,
            server_port: 8080,
            routes: routes.clone(),
            health_check_route: false,
            circuit_breaker: None,
        };

        let app = create_routes(
            &cfg,
            make_endpoint_handler(routes.clone()),
            make_client_handler(routes),
        );

        let req = Request::builder()
            .method("POST")
            .uri("/create")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::CREATED);
    }

    #[tokio::test]
    async fn test_create_routes_unknown_method_not_registered() {
        let routes = vec![Route {
            method: "OPTIONS".into(),
            path: "/test".into(),
            request_to: None,
            fake_response: Some(FakeResponse {
                status_code: 200,
                headers: HashMap::new(),
                body: None,
                body_string: None,
            }),
        }];

        let cfg = Cfg {
            schema: None,
            server_port: 8080,
            routes: routes.clone(),
            health_check_route: false,
            circuit_breaker: None,
        };

        let app = create_routes(
            &cfg,
            make_endpoint_handler(routes.clone()),
            make_client_handler(routes),
        );

        let req = Request::builder().uri("/test").body(Body::empty()).unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn test_create_routes_zero_status_not_registered() {
        let routes = vec![Route {
            method: "GET".into(),
            path: "/test".into(),
            request_to: None,
            fake_response: Some(FakeResponse {
                status_code: 0,
                headers: HashMap::new(),
                body: None,
                body_string: None,
            }),
        }];

        let cfg = Cfg {
            schema: None,
            server_port: 8080,
            routes: routes.clone(),
            health_check_route: false,
            circuit_breaker: None,
        };

        let app = create_routes(
            &cfg,
            make_endpoint_handler(routes.clone()),
            make_client_handler(routes),
        );

        let req = Request::builder().uri("/test").body(Body::empty()).unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn test_create_routes_multiple() {
        let routes = vec![
            Route {
                method: "GET".into(),
                path: "/a".into(),
                request_to: None,
                fake_response: Some(FakeResponse {
                    status_code: 200,
                    headers: HashMap::new(),
                    body: None,
                    body_string: Some("a".into()),
                }),
            },
            Route {
                method: "POST".into(),
                path: "/b".into(),
                request_to: None,
                fake_response: Some(FakeResponse {
                    status_code: 201,
                    headers: HashMap::new(),
                    body: None,
                    body_string: Some("b".into()),
                }),
            },
        ];

        let cfg = Cfg {
            schema: None,
            server_port: 8080,
            routes: routes.clone(),
            health_check_route: false,
            circuit_breaker: None,
        };

        let app = create_routes(
            &cfg,
            make_endpoint_handler(routes.clone()),
            make_client_handler(routes),
        );

        let req = Request::builder().uri("/a").body(Body::empty()).unwrap();
        let resp = app.clone().oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        let req = Request::builder()
            .method("POST")
            .uri("/b")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::CREATED);
    }

    #[tokio::test]
    async fn test_create_routes_empty() {
        let cfg = Cfg {
            schema: None,
            server_port: 8080,
            routes: vec![],
            health_check_route: false,
            circuit_breaker: None,
        };

        let routes: Vec<Route> = vec![];
        let app = create_routes(
            &cfg,
            make_endpoint_handler(routes.clone()),
            make_client_handler(routes),
        );

        let req = Request::builder()
            .uri("/anything")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    }
}
