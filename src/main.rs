mod ai;
mod bootstrap;
mod config;
mod core;
mod platforms;
mod server;
mod storage;

use anyhow::Result;
use std::sync::Arc;
use tokio::{net::TcpListener, sync::watch, time};
use tracing_subscriber::EnvFilter;

use config::app::AppConfig;
use server::outbox_dispatcher::OutboxDispatcher;

#[tokio::main]
async fn main() -> Result<()> {
    dotenvy::dotenv().ok();

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let config = AppConfig::load("config/app.toml")?;
    let state = Arc::new(bootstrap::build_app_state(&config)?);

    let app = server::create_router(Arc::clone(&state), config.server.mock_webhook_enabled)?;
    let address = config.server.address();
    let listener = TcpListener::bind(&address).await?;

    let dispatcher = OutboxDispatcher::new(
        Arc::clone(&state.store),
        Arc::clone(&state.sender_registry),
        config.dispatcher.clone(),
    );

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let mut dispatcher_task = tokio::spawn(dispatcher.run(shutdown_rx));

    tracing::info!("Server listening on http://{}", address);

    let server_result = axum::serve(listener, app)
        .with_graceful_shutdown(async {
            if let Err(error) = tokio::signal::ctrl_c().await {
                tracing::error!(%error, "Failed to listen for Ctrl+C");
            }
        })
        .await;

    tracing::info!("HTTP server stopped; shutting down Outbox Dispatcher");
    let _ = shutdown_tx.send(true);

    match time::timeout(config.dispatcher.shutdown_timeout(), &mut dispatcher_task).await {
        Ok(Ok(())) => tracing::info!("Outbox Dispatcher stopped"),
        Ok(Err(error)) => {
            tracing::error!(%error, "Outbox Dispatcher task failed");
        }
        Err(_) => {
            tracing::warn!("Outbox Dispatcher shutdown timed out; aborting task");
            dispatcher_task.abort();
            let _ = dispatcher_task.await;
        }
    }

    server_result?;
    Ok(())
}
