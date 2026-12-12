pub mod adapter;
pub mod instagram;
pub mod mock;
pub mod registry;
pub mod sender;
pub mod sender_registry;

use std::sync::Arc;

use axum::{Router, routing::get};

use crate::server::state::AppState;

pub fn router(state: Arc<AppState>, mock_enabled: bool) -> Router {
    let router = Router::new()
        .route(
            "/webhook",
            get(instagram::webhook::verify).post(instagram::webhook::receive),
        )
        .route(
            "/webhook/",
            get(instagram::webhook::verify).post(instagram::webhook::receive),
        );

    let router = if mock_enabled {
        router.nest("/mock", mock::webhook::router())
    } else {
        router
    };

    router.with_state(state)
}
