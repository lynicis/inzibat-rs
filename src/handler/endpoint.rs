use axum::body::Body;
use axum::http::StatusCode;
use axum::response::Response;

use crate::config::model::Route;

pub struct EndpointHandler {
    pub routes: Vec<Route>,
}

impl EndpointHandler {
    pub fn handle(&self, route_index: usize) -> Response {
        let route = &self.routes[route_index];
        let resp = route.fake_response.as_ref().unwrap();

        let mut builder = Response::builder().status(
            StatusCode::from_u16(resp.status_code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
        );

        for (key, values) in &resp.headers {
            for value in values {
                builder = builder.header(key.as_str(), value.as_str());
            }
        }

        if let Some(ref body_string) = resp.body_string {
            if !body_string.is_empty() {
                return builder
                    .header("content-type", "text/plain")
                    .body(Body::from(body_string.clone()))
                    .unwrap();
            }
        }

        if let Some(ref body) = resp.body {
            let json = serde_json::to_string(body).unwrap_or_default();
            return builder
                .header("content-type", "application/json")
                .body(Body::from(json))
                .unwrap();
        }

        builder.body(Body::empty()).unwrap()
    }
}
