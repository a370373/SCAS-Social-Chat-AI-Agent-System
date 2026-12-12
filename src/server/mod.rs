use std::sync::Arc;

pub(crate) mod outbox_dispatcher;
mod routes;
pub mod state;

pub fn create_router(
    state: Arc<state::AppState>,
    mock_enabled: bool,
) -> anyhow::Result<axum::Router> {
    routes::create_router(state, mock_enabled)
}
