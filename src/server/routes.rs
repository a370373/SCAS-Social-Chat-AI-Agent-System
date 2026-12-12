use std::sync::Arc;

use axum::{Json, Router, extract::State, http::StatusCode, response::IntoResponse, routing::get};
use serde_json::json;

use super::state::AppState;

pub fn create_router(state: Arc<AppState>, mock_enabled: bool) -> anyhow::Result<Router> {
    // AI health routes
    let health_routes = Router::new()
        .route("/", get(health_check))
        .route("/health", get(health_check))
        .route("/health/ai", get(ai_health_check))
        .with_state(Arc::clone(&state));

    // Platform routes already have their state injected.
    let platform_routes = crate::platforms::router(state, mock_enabled);

    Ok(health_routes.merge(platform_routes))
}

async fn health_check() -> &'static str {
    "Local AI Social Bot is running."
}

async fn ai_health_check(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let provider = state.provider_name();

    match state.check_ai_health().await {
        Ok(()) => (
            StatusCode::OK,
            Json(json!({
                "status": "healthy",
                "provider": provider
            })),
        ),
        Err(error) => {
            tracing::warn!(
                provider = provider,
                error = %error,
                "AI provider health check failed"
            );

            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({
                    "status": "unavailable",
                    "provider": provider,
                    "error": error.to_string()
                })),
            )
        }
    }
}
