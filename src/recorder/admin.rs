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
