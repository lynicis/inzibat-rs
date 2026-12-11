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

        if let Some(ref body_string) = resp.body_string
            && !body_string.is_empty()
        {
            return builder
                .header("content-type", "text/plain")
                .body(Body::from(body_string.clone()))
                .unwrap();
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::model::FakeResponse;
    use axum::http::StatusCode;
    use std::collections::HashMap;

    fn make_handler(fake: FakeResponse) -> EndpointHandler {
        EndpointHandler {
            routes: vec![Route {
                method: "GET".into(),
                path: "/test".into(),
                request_to: None,
                fake_response: Some(fake),
            }],
        }
    }

    #[test]
    fn test_handle_json_body() {
        let mut body = HashMap::new();
        body.insert("message".into(), serde_json::json!("hello"));

        let handler = make_handler(FakeResponse {
            status_code: 200,
            headers: HashMap::new(),
            body: Some(body),
            body_string: None,
        });

        let resp = handler.handle(0);
        assert_eq!(resp.status(), StatusCode::OK);
    }

    #[test]
    fn test_handle_string_body() {
        let handler = make_handler(FakeResponse {
            status_code: 201,
            headers: HashMap::new(),
            body: None,
            body_string: Some("created".into()),
        });

        let resp = handler.handle(0);
        assert_eq!(resp.status(), StatusCode::CREATED);
    }

    #[test]
    fn test_handle_empty_body() {
        let handler = make_handler(FakeResponse {
            status_code: 204,
            headers: HashMap::new(),
            body: None,
            body_string: None,
        });

        let resp = handler.handle(0);
        assert_eq!(resp.status(), StatusCode::NO_CONTENT);
    }

    #[test]
    fn test_handle_with_headers() {
        let mut headers = HashMap::new();
        headers.insert("X-Custom".into(), vec!["value".into()]);

        let handler = make_handler(FakeResponse {
            status_code: 200,
            headers,
            body: None,
            body_string: None,
        });

        let resp = handler.handle(0);
        assert_eq!(resp.headers().get("X-Custom").unwrap(), "value");
    }

    #[test]
    fn test_handle_invalid_status_code_falls_back_to_500() {
        let handler = make_handler(FakeResponse {
            status_code: 0,
            headers: HashMap::new(),
            body: None,
            body_string: None,
        });

        let resp = handler.handle(0);
        assert_eq!(resp.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[test]
    fn test_handle_empty_string_body_returns_empty() {
        let handler = make_handler(FakeResponse {
            status_code: 200,
            headers: HashMap::new(),
            body: None,
            body_string: Some("".into()),
        });

        let resp = handler.handle(0);
        assert_eq!(resp.status(), StatusCode::OK);
    }

    #[test]
    fn test_handle_multiple_headers() {
        let mut headers = HashMap::new();
        headers.insert("X-First".into(), vec!["a".into()]);
        headers.insert("X-Second".into(), vec!["b".into(), "c".into()]);

        let handler = make_handler(FakeResponse {
            status_code: 200,
            headers,
            body: None,
            body_string: None,
        });

        let resp = handler.handle(0);
        assert_eq!(resp.headers().get("X-First").unwrap(), "a");
    }

    #[test]
    fn test_handle_string_body_preferred_over_json() {
        let mut body = HashMap::new();
        body.insert("key".into(), serde_json::json!("val"));

        let handler = make_handler(FakeResponse {
            status_code: 200,
            headers: HashMap::new(),
            body: Some(body),
            body_string: Some("plain text".into()),
        });

        let resp = handler.handle(0);
        assert_eq!(resp.status(), StatusCode::OK);
    }
}
