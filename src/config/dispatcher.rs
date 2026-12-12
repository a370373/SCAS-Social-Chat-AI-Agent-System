use serde::Deserialize;
use std::time::Duration;

#[derive(Debug, Clone, Deserialize)]
pub struct DispatcherConfig {
    pub poll_interval_seconds: u64,
    pub heartbeat_interval_seconds: u64,
    pub shutdown_timeout_seconds: u64,
}

impl DispatcherConfig {
    pub fn poll_interval(&self) -> Duration {
        Duration::from_secs(self.poll_interval_seconds)
    }

    pub fn heartbeat_interval(&self) -> Duration {
        Duration::from_secs(self.heartbeat_interval_seconds)
    }

    pub fn shutdown_timeout(&self) -> Duration {
        Duration::from_secs(self.shutdown_timeout_seconds)
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.poll_interval_seconds > 0,
            "Dispatcher poll interval must be greater than zero"
        );
        anyhow::ensure!(
            self.heartbeat_interval_seconds > 0,
            "Dispatcher heartbeat interval must be greater than zero"
        );
        anyhow::ensure!(
            self.shutdown_timeout_seconds > 0,
            "Dispatcher shutdown timeout must be greater than zero"
        );
        Ok(())
    }
}
