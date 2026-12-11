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
