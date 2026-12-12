use std::sync::Arc;

use axum::{Json, Router, extract::State, http::StatusCode, routing::post};
use serde_json::{Value, json};

use crate::server::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/messages", post(receive))
}

async fn receive(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let replies = state
        .process_payload("mock", &payload)
        .await
        .map_err(|error| {
            tracing::error!("Mock processing failed: {error:#}");
            StatusCode::BAD_REQUEST
        })?;

    let result: Vec<Value> = replies
        .into_iter()
        .map(|processed| {
            json!({
                "persona": processed.persona_name,
                "platform": processed.reply.platform,
                "account_id": processed.reply.account_id,
                "conversation_id": processed.reply.conversation_id,
                "recipient_id": processed.reply.recipient_id,
                "text": processed.reply.text
            })
        })
        .collect();

    Ok(Json(json!({
        "success": true,
        "count": result.len(),
        "replies": result
    })))
}
