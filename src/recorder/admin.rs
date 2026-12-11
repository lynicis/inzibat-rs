use std::sync::Arc;

use axum::Json;
use axum::Router;
use axum::routing::{get, post};

use super::store::Store;

pub fn register_admin_routes(store: Arc<Store>) -> Router {
    let store_entries = store.clone();
    let store_session = store.clone();
    let store_clear = store.clone();

    Router::new()
        .route(
            "/_inzibat/recorder/entries",
            get(move || async move {
                let entries = store_entries.list();
                Json(entries)
            }),
        )
        .route(
            "/_inzibat/recorder/session",
            get(move || async move {
                let session = store_session.session();
                Json(session)
            }),
        )
        .route(
            "/_inzibat/recorder/clear",
            post(move || async move {
                store_clear.clear();
                Json(serde_json::json!({"message": "all recorded entries cleared"}))
            }),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recorder::model::*;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;

    fn make_entry(id: &str) -> RecordedEntry {
        RecordedEntry {
            id: id.into(),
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
            duration_ms: 10,
        }
    }

    #[tokio::test]
    async fn test_admin_entries_empty() {
        let store = Arc::new(Store::new(100));
        let app = register_admin_routes(store);

        let req = Request::builder()
            .uri("/_inzibat/recorder/entries")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_admin_entries_with_data() {
        let store = Arc::new(Store::new(100));
        store.add(make_entry("1"));
        store.add(make_entry("2"));

        let app = register_admin_routes(store);

        let req = Request::builder()
            .uri("/_inzibat/recorder/entries")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_admin_session() {
        let store = Arc::new(Store::new(100));
        store.add(make_entry("1"));

        let app = register_admin_routes(store);

        let req = Request::builder()
            .uri("/_inzibat/recorder/session")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_admin_clear() {
        let store = Arc::new(Store::new(100));
        store.add(make_entry("1"));

        let app = register_admin_routes(store);

        let req = Request::builder()
            .method("POST")
            .uri("/_inzibat/recorder/clear")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_admin_unknown_route() {
        let store = Arc::new(Store::new(100));
        let app = register_admin_routes(store);

        let req = Request::builder()
            .uri("/_inzibat/unknown")
            .body(Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    }
}
