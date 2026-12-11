use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use axum::body::Body;
use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;

use super::model::*;
use super::store::Store;

pub async fn recorder_middleware(store: Arc<Store>, req: Request, next: Next) -> Response {
    let path = req.uri().path().to_string();

    if path.starts_with("/_inzibat/") {
        return next.run(req).await;
    }

    let method = req.method().to_string();
    let start = Instant::now();

    // Capture request body
    let (parts, body) = req.into_parts();
    let req_body_bytes = match axum::body::to_bytes(body, MAX_BODY_CAPTURE_BYTES).await {
        Ok(b) => b.to_vec(),
        Err(_) => Vec::new(),
    };

    let req_headers = capture_header_map(&parts.headers);
    let req_body = capture_body(&req_body_bytes);

    // Reconstruct request for the next handler
    let req = Request::from_parts(parts, Body::from(req_body_bytes));

    let response = next.run(req).await;

    let duration_ms = start.elapsed().as_millis() as i64;

    let resp_headers = capture_header_map(response.headers());
    let status = response.status().as_u16();

    // Capture response body
    let (parts, body) = response.into_parts();
    let resp_body_bytes = match axum::body::to_bytes(body, MAX_BODY_CAPTURE_BYTES).await {
        Ok(b) => b.to_vec(),
        Err(_) => Vec::new(),
    };
    let resp_body = capture_body(&resp_body_bytes);

    let entry = RecordedEntry {
        id: uuid::Uuid::new_v4().to_string(),
        timestamp: chrono::Utc::now().to_rfc3339(),
        request: RecordedRequest {
            method,
            path,
            headers: if req_headers.is_empty() {
                None
            } else {
                Some(req_headers)
            },
            body: req_body,
        },
        response: RecordedResponse {
            status_code: status,
            headers: if resp_headers.is_empty() {
                None
            } else {
                Some(resp_headers)
            },
            body: resp_body,
        },
        duration_ms,
    };

    store.add(entry);

    Response::from_parts(parts, Body::from(resp_body_bytes))
}

fn capture_body(body: &[u8]) -> Option<serde_json::Value> {
    if body.is_empty() {
        return None;
    }

    if serde_json::from_slice::<serde_json::Value>(body).is_ok() {
        return serde_json::from_slice(body).ok();
    }

    serde_json::to_value(String::from_utf8_lossy(body).as_ref()).ok()
}

fn capture_header_map(headers: &axum::http::HeaderMap) -> HashMap<String, Vec<String>> {
    let mut result = HashMap::new();
    for (name, value) in headers.iter() {
        let key = name.as_str().to_string();
        let val = value.to_str().unwrap_or("").to_string();
        result.entry(key).or_insert_with(Vec::new).push(val);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_capture_body_empty() {
        assert!(capture_body(&[]).is_none());
    }

    #[test]
    fn test_capture_body_json_object() {
        let body = br#"{"key": "value"}"#;
        let result = capture_body(body);
        assert!(result.is_some());
        assert_eq!(result.unwrap()["key"], "value");
    }

    #[test]
    fn test_capture_body_json_array() {
        let body = br#"[1, 2, 3]"#;
        let result = capture_body(body);
        assert!(result.is_some());
        assert!(result.unwrap().is_array());
    }

    #[test]
    fn test_capture_body_text() {
        let body = b"hello world";
        let result = capture_body(body);
        assert!(result.is_some());
        assert_eq!(result.unwrap(), "hello world");
    }

    #[test]
    fn test_capture_body_json_string() {
        let body = br#""just a string""#;
        let result = capture_body(body);
        assert!(result.is_some());
        assert_eq!(result.unwrap(), "just a string");
    }

    #[test]
    fn test_capture_header_map_empty() {
        let headers = axum::http::HeaderMap::new();
        let result = capture_header_map(&headers);
        assert!(result.is_empty());
    }

    #[test]
    fn test_capture_header_map_single() {
        let mut headers = axum::http::HeaderMap::new();
        headers.insert("x-custom", "value".parse().unwrap());
        let result = capture_header_map(&headers);
        assert_eq!(result.get("x-custom").unwrap(), &vec!["value".to_string()]);
    }

    #[test]
    fn test_capture_header_map_multiple_values() {
        let mut headers = axum::http::HeaderMap::new();
        headers.append("x-custom", "value1".parse().unwrap());
        headers.append("x-custom", "value2".parse().unwrap());
        let result = capture_header_map(&headers);
        assert_eq!(
            result.get("x-custom").unwrap(),
            &vec!["value1".to_string(), "value2".to_string()]
        );
    }

    #[test]
    fn test_capture_header_map_multiple_headers() {
        let mut headers = axum::http::HeaderMap::new();
        headers.insert("x-first", "a".parse().unwrap());
        headers.insert("x-second", "b".parse().unwrap());
        let result = capture_header_map(&headers);
        assert_eq!(result.len(), 2);
        assert!(result.contains_key("x-first"));
        assert!(result.contains_key("x-second"));
    }

    #[tokio::test]
    async fn test_recorder_middleware_records_request() {
        use axum::Router;
        use axum::routing::get;
        use tower::ServiceExt;

        let store = Arc::new(Store::new(100));
        let store_clone = store.clone();

        let app = Router::new()
            .route("/test", get(|| async { "hello" }))
            .layer(axum::middleware::from_fn(move |req, next| {
                let store = store_clone.clone();
                recorder_middleware(store, req, next)
            }));

        let req = Request::builder().uri("/test").body(Body::empty()).unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), axum::http::StatusCode::OK);

        let entries = store.list();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].request.method, "GET");
        assert_eq!(entries[0].request.path, "/test");
        assert_eq!(entries[0].response.status_code, 200);
    }

    #[tokio::test]
    async fn test_recorder_middleware_skips_inzibat_paths() {
        use axum::Router;
        use axum::routing::get;
        use tower::ServiceExt;

        let store = Arc::new(Store::new(100));
        let store_clone = store.clone();

        let app = Router::new()
            .route("/_inzibat/test", get(|| async { "admin" }))
            .layer(axum::middleware::from_fn(move |req, next| {
                let store = store_clone.clone();
                recorder_middleware(store, req, next)
            }));

        let req = Request::builder()
            .uri("/_inzibat/test")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), axum::http::StatusCode::OK);

        let entries = store.list();
        assert_eq!(entries.len(), 0);
    }
}
