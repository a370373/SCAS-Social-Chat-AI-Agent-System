use std::{collections::HashMap, sync::Arc};

use axum::{
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
};
use serde_json::{Value, json};

use crate::{platforms::instagram::signature::verify_signature, server::state::AppState};

pub async fn verify(
    State(state): State<Arc<AppState>>,
    Query(params): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    let mode = params.get("hub.mode").map(String::as_str);
    let token = params.get("hub.verify_token").map(String::as_str);
    let challenge = params.get("hub.challenge");

    let expected = state.instagram_runtime_config().webhook_verify_token();

    if mode == Some("subscribe") && token == Some(expected) && challenge.is_some() {
        tracing::info!("Instagram webhook GET verification succeeded");
        return (StatusCode::OK, challenge.cloned().unwrap_or_default());
    }

    tracing::warn!("Instagram webhook GET verification rejected");
    (StatusCode::FORBIDDEN, String::new())
}

pub async fn receive(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> impl IntoResponse {
    tracing::info!("Instagram webhook POST received");

    let config = state.instagram_runtime_config();

    let signature = match headers
        .get("X-Hub-Signature-256")
        .and_then(|value| value.to_str().ok())
    {
        Some(value) => value,
        None => {
            tracing::warn!("Instagram webhook signature missing");
            return (StatusCode::UNAUTHORIZED, String::new());
        }
    };

    if !verify_signature(config.app_secret(), signature, body.as_ref()) {
        tracing::warn!("Instagram webhook signature invalid");
        return (StatusCode::UNAUTHORIZED, String::new());
    }

    tracing::info!("Instagram webhook signature verified");

    let payload: Value = match serde_json::from_slice(&body) {
        Ok(value) => value,
        Err(error) => {
            tracing::warn!("Instagram webhook JSON parsing failed: {error}");
            return (StatusCode::BAD_REQUEST, String::new());
        }
    };

    tracing::info!("Instagram webhook JSON parsed successfully");

    match state.process_payload("instagram", &payload).await {
        Ok(replies) => {
            tracing::info!(
                "Instagram webhook processing completed: {} messages processed",
                replies.len()
            );

            (
                StatusCode::OK,
                json!({
                    "success": true,
                    "processed": replies.len()
                })
                .to_string(),
            )
        }
        Err(error) => {
            tracing::error!("Instagram webhook processing failed: {error:#}");
            (StatusCode::INTERNAL_SERVER_ERROR, String::new())
        }
    }
}
