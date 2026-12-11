use std::collections::HashMap;

use super::model::*;
use crate::config::model::{Cfg, FakeResponse, Route};

pub fn convert_to_inzibat_config(session: RecordedSession, server_port: u16) -> Cfg {
    let port = if server_port == 0 { 8080 } else { server_port };

    let mut route_map: HashMap<String, Route> = HashMap::new();
    let mut route_order: Vec<String> = Vec::new();

    let mockable_methods = ["GET", "POST", "PUT", "PATCH", "DELETE"];

    for entry in &session.entries {
        if !mockable_methods.contains(&entry.request.method.as_str()) {
            continue;
        }

        let key = format!("{} {}", entry.request.method, entry.request.path);

        let route = Route {
            method: entry.request.method.clone(),
            path: entry.request.path.clone(),
            request_to: None,
            fake_response: Some(build_fake_response(&entry.response)),
        };

        if !route_map.contains_key(&key) {
            route_order.push(key.clone());
        }

        route_map.insert(key, route);
    }

    let routes: Vec<Route> = route_order
        .iter()
        .filter_map(|k| route_map.get(k).cloned())
        .collect();

    Cfg {
        schema: None,
        server_port: port,
        routes,
        health_check_route: false,
        circuit_breaker: None,
    }
}

fn build_fake_response(resp: &RecordedResponse) -> FakeResponse {
    let headers = resp.headers.clone().unwrap_or_default();

    if let Some(ref body) = resp.body {
        if let Some(map) = body.as_object() {
            let http_body: HashMap<String, serde_json::Value> = map.clone().into_iter().collect();
            return FakeResponse {
                status_code: resp.status_code,
                headers,
                body: Some(http_body),
                body_string: None,
            };
        }

        if let Some(s) = body.as_str() {
            return FakeResponse {
                status_code: resp.status_code,
                headers,
                body: None,
                body_string: Some(s.to_string()),
            };
        }

        return FakeResponse {
            status_code: resp.status_code,
            headers,
            body: None,
            body_string: Some(body.to_string()),
        };
    }

    FakeResponse {
        status_code: resp.status_code,
        headers,
        body: None,
        body_string: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_entry(
        method: &str,
        path: &str,
        status: u16,
        body: Option<serde_json::Value>,
    ) -> RecordedEntry {
        RecordedEntry {
            id: "test-id".into(),
            timestamp: "2024-01-01T00:00:00Z".into(),
            request: RecordedRequest {
                method: method.into(),
                path: path.into(),
                headers: None,
                body: None,
            },
            response: RecordedResponse {
                status_code: status,
                headers: None,
                body,
            },
            duration_ms: 10,
        }
    }

    fn make_session(entries: Vec<RecordedEntry>) -> RecordedSession {
        RecordedSession {
            started_at: "2024-01-01T00:00:00Z".into(),
            entry_count: entries.len(),
            entries,
        }
    }

    #[test]
    fn test_convert_empty_session() {
        let session = make_session(vec![]);
        let cfg = convert_to_inzibat_config(session, 8080);
        assert!(cfg.routes.is_empty());
        assert_eq!(cfg.server_port, 8080);
    }

    #[test]
    fn test_convert_single_entry() {
        let session = make_session(vec![make_entry("GET", "/api", 200, None)]);
        let cfg = convert_to_inzibat_config(session, 3000);
        assert_eq!(cfg.routes.len(), 1);
        assert_eq!(cfg.routes[0].method, "GET");
        assert_eq!(cfg.routes[0].path, "/api");
        assert!(cfg.routes[0].fake_response.is_some());
        assert_eq!(
            cfg.routes[0].fake_response.as_ref().unwrap().status_code,
            200
        );
    }

    #[test]
    fn test_convert_deduplicates_last_wins() {
        let session = make_session(vec![
            make_entry("GET", "/api", 200, Some(serde_json::json!("first"))),
            make_entry("GET", "/api", 404, Some(serde_json::json!("second"))),
        ]);
        let cfg = convert_to_inzibat_config(session, 8080);
        assert_eq!(cfg.routes.len(), 1);
        assert_eq!(
            cfg.routes[0].fake_response.as_ref().unwrap().status_code,
            404
        );
    }

    #[test]
    fn test_convert_preserves_order() {
        let session = make_session(vec![
            make_entry("GET", "/first", 200, None),
            make_entry("POST", "/second", 201, None),
            make_entry("GET", "/third", 200, None),
        ]);
        let cfg = convert_to_inzibat_config(session, 8080);
        assert_eq!(cfg.routes.len(), 3);
        assert_eq!(cfg.routes[0].path, "/first");
        assert_eq!(cfg.routes[1].path, "/second");
        assert_eq!(cfg.routes[2].path, "/third");
    }

    #[test]
    fn test_convert_port_zero_defaults_8080() {
        let session = make_session(vec![]);
        let cfg = convert_to_inzibat_config(session, 0);
        assert_eq!(cfg.server_port, 8080);
    }

    #[test]
    fn test_convert_with_json_body() {
        let body = serde_json::json!({"key": "value"});
        let session = make_session(vec![make_entry("GET", "/api", 200, Some(body))]);
        let cfg = convert_to_inzibat_config(session, 8080);
        let fake = cfg.routes[0].fake_response.as_ref().unwrap();
        assert!(fake.body.is_some());
        assert!(fake.body_string.is_none());
    }

    #[test]
    fn test_convert_with_string_body() {
        let body = serde_json::json!("plain text");
        let session = make_session(vec![make_entry("GET", "/api", 200, Some(body))]);
        let cfg = convert_to_inzibat_config(session, 8080);
        let fake = cfg.routes[0].fake_response.as_ref().unwrap();
        assert!(fake.body_string.is_some());
        assert!(fake.body.is_none());
    }

    #[test]
    fn test_convert_with_no_body() {
        let session = make_session(vec![make_entry("GET", "/api", 204, None)]);
        let cfg = convert_to_inzibat_config(session, 8080);
        let fake = cfg.routes[0].fake_response.as_ref().unwrap();
        assert!(fake.body.is_none());
        assert!(fake.body_string.is_none());
    }

    #[test]
    fn test_convert_skips_unsupported_methods() {
        let session = make_session(vec![
            make_entry("GET", "/ok", 200, None),
            make_entry("OPTIONS", "/skip", 200, None),
            make_entry("HEAD", "/skip", 200, None),
        ]);
        let cfg = convert_to_inzibat_config(session, 8080);
        assert_eq!(cfg.routes.len(), 1);
        assert_eq!(cfg.routes[0].method, "GET");
    }

    #[test]
    fn test_convert_with_numeric_body() {
        let body = serde_json::json!(42);
        let session = make_session(vec![make_entry("GET", "/api", 200, Some(body))]);
        let cfg = convert_to_inzibat_config(session, 8080);
        let fake = cfg.routes[0].fake_response.as_ref().unwrap();
        assert!(fake.body_string.is_some());
    }

    #[test]
    fn test_convert_with_headers() {
        let mut entry = make_entry("GET", "/api", 200, None);
        let mut headers = HashMap::new();
        headers.insert("X-Custom".into(), vec!["value".into()]);
        entry.response.headers = Some(headers);

        let session = make_session(vec![entry]);
        let cfg = convert_to_inzibat_config(session, 8080);
        let fake = cfg.routes[0].fake_response.as_ref().unwrap();
        assert!(fake.headers.contains_key("X-Custom"));
    }
}
