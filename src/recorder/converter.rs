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
