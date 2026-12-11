use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const MAX_BODY_CAPTURE_BYTES: usize = 1 << 20; // 1 MB
pub const DEFAULT_STORE_CAPACITY: usize = 10_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordedEntry {
    pub id: String,
    pub timestamp: String,
    pub request: RecordedRequest,
    pub response: RecordedResponse,
    pub duration_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordedRequest {
    pub method: String,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headers: Option<HashMap<String, Vec<String>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordedResponse {
    pub status_code: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headers: Option<HashMap<String, Vec<String>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordedSession {
    pub started_at: String,
    pub entry_count: usize,
    pub entries: Vec<RecordedEntry>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_constants() {
        assert_eq!(MAX_BODY_CAPTURE_BYTES, 1 << 20);
        assert_eq!(MAX_BODY_CAPTURE_BYTES, 1_048_576);
        assert_eq!(DEFAULT_STORE_CAPACITY, 10_000);
    }

    #[test]
    fn test_recorded_entry_serialize() {
        let entry = RecordedEntry {
            id: "test-id".into(),
            timestamp: "2024-01-01T00:00:00Z".into(),
            request: RecordedRequest {
                method: "GET".into(),
                path: "/test".into(),
                headers: None,
                body: None,
            },
            response: RecordedResponse {
                status_code: 200,
                headers: None,
                body: None,
            },
            duration_ms: 42,
        };

        let json = serde_json::to_string(&entry).unwrap();
        assert!(json.contains("\"id\":\"test-id\""));
        assert!(json.contains("\"durationMs\":42"));
        assert!(json.contains("\"statusCode\":200"));
    }

    #[test]
    fn test_recorded_entry_deserialize() {
        let json = r#"{
            "id": "abc",
            "timestamp": "2024-01-01T00:00:00Z",
            "request": {"method": "POST", "path": "/api"},
            "response": {"statusCode": 201},
            "durationMs": 100
        }"#;

        let entry: RecordedEntry = serde_json::from_str(json).unwrap();
        assert_eq!(entry.id, "abc");
        assert_eq!(entry.request.method, "POST");
        assert_eq!(entry.response.status_code, 201);
        assert_eq!(entry.duration_ms, 100);
    }

    #[test]
    fn test_recorded_session_serialize() {
        let session = RecordedSession {
            started_at: "2024-01-01T00:00:00Z".into(),
            entry_count: 0,
            entries: vec![],
        };

        let json = serde_json::to_string(&session).unwrap();
        assert!(json.contains("\"startedAt\""));
        assert!(json.contains("\"entryCount\":0"));
    }

    #[test]
    fn test_recorded_request_with_optional_fields() {
        let req = RecordedRequest {
            method: "POST".into(),
            path: "/api".into(),
            headers: Some(HashMap::new()),
            body: Some(serde_json::json!({"key": "value"})),
        };

        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains("\"headers\""));
        assert!(json.contains("\"body\""));
    }

    #[test]
    fn test_recorded_request_without_optional_fields() {
        let req = RecordedRequest {
            method: "GET".into(),
            path: "/test".into(),
            headers: None,
            body: None,
        };

        let json = serde_json::to_string(&req).unwrap();
        assert!(!json.contains("\"headers\""));
        assert!(!json.contains("\"body\""));
    }
}
