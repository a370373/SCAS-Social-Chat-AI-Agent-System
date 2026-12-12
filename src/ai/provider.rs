use anyhow::{Result, bail};
use async_trait::async_trait;

use super::request::AIRequest;
use super::response::AIResponse;

#[async_trait]
pub trait AIProvider: Send + Sync {
    fn provider_name(&self) -> &'static str;

    /// Check whether this provider is currently available.
    ///
    /// Providers that do not implement health checks return an error
    /// rather than reporting an unverified healthy status.
    async fn health_check(&self) -> Result<()> {
        bail!(
            "Health check is not implemented for provider: {}",
            self.provider_name()
        )
    }

    async fn generate(&self, request: AIRequest) -> Result<AIResponse>;
}
