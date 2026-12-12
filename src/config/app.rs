use anyhow::{Context, Result};
use serde::Deserialize;
use std::{fs, path::Path};

use super::{dispatcher::DispatcherConfig, server::ServerConfig, storage::StorageConfig};

#[derive(Debug, Clone, Deserialize)]
pub struct ConfigPaths {
    pub ai: String,
    pub personas: String,
    pub account_personas: String,
    pub instagram_accounts: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AppConfig {
    pub server: ServerConfig,
    pub storage: StorageConfig,
    pub dispatcher: DispatcherConfig,
    pub paths: ConfigPaths,
}

impl AppConfig {
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let content = fs::read_to_string(path)
            .with_context(|| format!("Failed to read app config: {}", path.display()))?;

        let mut config: Self = toml::from_str(&content)
            .with_context(|| format!("Failed to parse app config: {}", path.display()))?;

        config.apply_environment_overrides()?;
        config.validate()?;
        Ok(config)
    }

    fn apply_environment_overrides(&mut self) -> Result<()> {
        if let Ok(value) = std::env::var("SERVER_HOST") {
            self.server.host = value;
        }
        if let Ok(value) = std::env::var("SERVER_PORT") {
            self.server.port = value.parse().context("Invalid SERVER_PORT")?;
        }
        if let Ok(value) = std::env::var("MOCK_WEBHOOK_ENABLED") {
            self.server.mock_webhook_enabled = value
                .parse::<bool>()
                .context("Invalid MOCK_WEBHOOK_ENABLED: expected true or false")?;
        }
        if let Ok(value) = std::env::var("STORAGE_DATABASE_PATH") {
            self.storage.database_path = value;
        }
        if let Ok(value) = std::env::var("OUTBOX_POLL_INTERVAL_SECONDS") {
            self.dispatcher.poll_interval_seconds = value
                .parse()
                .context("Invalid OUTBOX_POLL_INTERVAL_SECONDS")?;
        }
        if let Ok(value) = std::env::var("OUTBOX_HEARTBEAT_INTERVAL_SECONDS") {
            self.dispatcher.heartbeat_interval_seconds = value
                .parse()
                .context("Invalid OUTBOX_HEARTBEAT_INTERVAL_SECONDS")?;
        }
        if let Ok(value) = std::env::var("DISPATCHER_SHUTDOWN_TIMEOUT_SECONDS") {
            self.dispatcher.shutdown_timeout_seconds = value
                .parse()
                .context("Invalid DISPATCHER_SHUTDOWN_TIMEOUT_SECONDS")?;
        }
        Ok(())
    }

    fn validate(&self) -> Result<()> {
        anyhow::ensure!(
            !self.server.host.trim().is_empty(),
            "Server host cannot be empty"
        );
        anyhow::ensure!(
            self.server.port > 0,
            "Server port must be greater than zero"
        );
        anyhow::ensure!(
            !self.storage.database_path.trim().is_empty(),
            "Database path cannot be empty"
        );

        self.dispatcher.validate()?;

        for (name, value) in [
            ("AI config", &self.paths.ai),
            ("Persona config", &self.paths.personas),
            ("Account persona config", &self.paths.account_personas),
            ("Instagram accounts config", &self.paths.instagram_accounts),
        ] {
            anyhow::ensure!(!value.trim().is_empty(), "{} path cannot be empty", name);
        }

        Ok(())
    }
}
